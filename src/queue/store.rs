use super::validate::validate_output;
use super::*;

pub(super) fn recover_published(jobs: &mut [Job]) {
    for job in jobs.iter_mut() {
        if job.status != Status::Running || job.output.is_some() {
            continue;
        }
        if !job.settings.outputs.is_absolute()
            || job.id.is_empty()
            || !job
                .id
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'-')
        {
            continue;
        }
        let output = job.published_path();
        // The result is published first; a poster is optional (including for RefMod).
        if fs::symlink_metadata(&output).is_ok_and(|m| m.is_file() && m.len() > 0)
            && validate_output(&job.request, &output, None, false).is_ok()
        {
            job.status = Status::Done;
            job.output = Some(output);
            job.message = tr!("queue.recovered").into();
        }
    }
}

pub(super) fn save(sh: &Shared, jobs: &[Job]) -> Result<(), String> {
    crate::storage::write_json(&sh.dir, "queue", jobs)
}

/// Called with queue.lock held. The caller commits the recovered queue before
/// spawning the worker, including on restart after a partial settings migration.
pub(super) fn startup_settings(
    home: &Path,
    dir: &Path,
    jobs: &mut [Job],
) -> Result<(Settings, String), String> {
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
            Ok(Migration::Missing) => return Ok((settings, String::new())),
            outcome => {
                settings.models = legacy;
                let mut warning = tr!("main.models_conflict", settings.models.display());
                if let Err(error) = outcome {
                    warning.push_str(&format!(" ({error})"));
                }
                return Ok((settings, warning));
            }
        }
    }
    // Also repair queued snapshots left by versions that only updated settings.
    if settings.models == target
        && fs::symlink_metadata(&target).is_ok_and(|m| m.is_dir())
        && matches!(fs::symlink_metadata(&legacy), Err(e) if e.kind() == std::io::ErrorKind::NotFound)
    {
        for job in jobs {
            if job.status == Status::Queued && job.settings.models == legacy {
                job.settings.models.clone_from(&target);
            }
        }
    }
    Ok((settings, String::new()))
}
