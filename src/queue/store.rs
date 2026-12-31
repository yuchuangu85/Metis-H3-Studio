use super::validate::validate_output;
use super::*;

/// Restore under queue.lock, before any worker can see the jobs. An existing
/// clean history is already committed; do not reserialize it on every launch.
pub(super) fn restore(
    dir: &Path,
    home: &Path,
) -> Result<(Vec<Arc<Job>>, Settings, String), String> {
    let history = crate::storage::read_json::<Vec<Arc<Job>>>(&dir.join("queue.json"))?;
    super::delete::recover_delete(dir, history.as_deref())?;
    let first_run = history.is_none();
    let mut jobs = history.unwrap_or_default();
    let (settings, warning, migrated) = startup_settings(home, dir, &mut jobs)?;
    let mut changed = first_run || migrated;
    for job in &mut jobs {
        if job.status != Status::Running {
            continue;
        }
        changed = true;
        let job = Arc::make_mut(job);
        job.output = published_output(job);
        if job.output.is_some() {
            job.status = Status::Done;
            job.message = tr!("queue.recovered").into();
        } else {
            job.status = Status::Interrupted;
            job.message = tr!("queue.interrupted").into();
        }
    }
    if changed {
        crate::storage::write_json(dir, "queue", &jobs)?;
    }
    Ok((jobs, settings, warning))
}

fn published_output(job: &Job) -> Option<PathBuf> {
    if job.output.is_some()
        || !job.settings.outputs.is_absolute()
        || job.id.is_empty()
        || !job
            .id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-')
    {
        return None;
    }
    let output = job.published_path();
    // The result is published first; a poster is optional (including for RefMod).
    (fs::symlink_metadata(&output).is_ok_and(|m| m.is_file() && m.len() > 0)
        && validate_output(&job.request, &output, None, false).is_ok())
    .then_some(output)
}

pub(super) fn save(sh: &Shared, jobs: &[Arc<Job>]) -> Result<(), String> {
    crate::storage::write_json(&sh.dir, "queue", jobs)
}

/// Report changes to queued snapshots separately from settings-only migration.
fn startup_settings(
    home: &Path,
    dir: &Path,
    jobs: &mut [Arc<Job>],
) -> Result<(Settings, String, bool), String> {
    use crate::config::{self, Migration};
    let saved = crate::storage::read_json::<Settings>(&dir.join("settings.json"))?;
    let legacy = dir.join("models");
    let target = config::models_dir(home);
    let migrate = saved.as_ref().map_or_else(
        || std::env::var_os("MMH3_MODELS").is_none(),
        |settings| settings.models == legacy,
    );
    let has_saved_settings = saved.is_some();
    let mut settings = saved.unwrap_or_else(|| config::defaults(home, dir));
    if migrate {
        match config::migrate_legacy_models(home, dir) {
            Ok(Migration::Moved | Migration::AlreadyMoved) => {
                settings.models = target.clone();
                if has_saved_settings {
                    crate::storage::save_settings(dir, &settings)?;
                }
            }
            Ok(Migration::Missing) => return Ok((settings, String::new(), false)),
            outcome => {
                settings.models = legacy;
                let mut warning = tr!("main.models_conflict", settings.models.display());
                if let Err(error) = outcome {
                    warning.push_str(&format!(" ({error})"));
                }
                return Ok((settings, warning, false));
            }
        }
    }
    let mut migrated = false;
    // Also repair queued snapshots left by versions that only updated settings.
    if settings.models == target
        && fs::symlink_metadata(&target).is_ok_and(|m| m.is_dir())
        && matches!(fs::symlink_metadata(&legacy), Err(e) if e.kind() == std::io::ErrorKind::NotFound)
    {
        for job in jobs {
            if job.status == Status::Queued && job.settings.models == legacy {
                Arc::make_mut(job).settings.models.clone_from(&target);
                migrated = true;
            }
        }
    }
    Ok((settings, String::new(), migrated))
}
