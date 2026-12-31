use super::*;
use crate::json::{Durability, commit_json};

// A single durable intent, protected by the queue lock. The presence of the
// job in queue.json is the commit decision when recovering an interrupted delete.
pub(super) const DELETION: &str = "pending-delete";

pub(super) struct WorkFiles {
    pub(super) root: PathBuf,
    pub(super) output: PathBuf,
    pub(super) poster: PathBuf,
    pub(super) stage: PathBuf,
}
impl WorkFiles {
    pub(super) fn from_job(j: &Job) -> Result<Self, String> {
        if j.status != Status::Done
            || !j.settings.outputs.is_absolute()
            || j.output.as_ref() != Some(&j.published_path())
            || j.id.is_empty()
            || !j.id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
        {
            return Err(tr!("queue.delete_invalid").into());
        }
        Ok(Self {
            root: j.settings.outputs.clone(),
            output: j.published_path(),
            poster: j.poster_path(),
            stage: j.settings.outputs.join(format!(".metis-delete-{}", j.id)),
        })
    }

    fn reversible_paths(&self) -> [(PathBuf, &Path); 2] {
        [
            (self.stage.join("output"), &self.output),
            (self.stage.join("poster"), &self.poster),
        ]
    }

    fn check(&self) -> Result<(), String> {
        directory(&self.root, false)?;
        directory(self.poster.parent().unwrap(), true)?;
        regular(&self.output)?;
        regular(&self.poster)?;
        Ok(())
    }

    pub(super) fn stage(&self) -> Result<(), String> {
        for (staged, original) in self.reversible_paths() {
            if regular(original)? {
                fs::rename(original, staged).map_err(err)?;
            }
        }
        Ok(())
    }

    fn finish(&self, restore: bool) -> Result<(), String> {
        // If files have moved, never operate through a symlink or missing volume.
        directory(&self.root, false)?;
        if !directory(&self.stage, true)? {
            return Ok(());
        }
        directory(self.poster.parent().unwrap(), true)?;
        for (staged, original) in self.reversible_paths() {
            if !regular(&staged)? {
                continue;
            }
            if restore {
                // A work saved externally since staging must not be overwritten.
                match fs::hard_link(&staged, original) {
                    Ok(()) => {}
                    Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                        let a = fs::symlink_metadata(&staged).map_err(err)?;
                        let b = fs::symlink_metadata(original).map_err(err)?;
                        if !b.is_file() || (a.dev(), a.ino()) != (b.dev(), b.ino()) {
                            return Err(tr!("queue.delete_unsafe_path", original.display()));
                        }
                    }
                    Err(e) => return Err(err(e)),
                }
            }
            fs::remove_file(staged).map_err(err)?;
        }
        fs::remove_dir(&self.stage).map_err(err)
    }
}

fn matches_type(path: &Path, valid: impl FnOnce(&fs::Metadata) -> bool) -> Result<bool, String> {
    match fs::symlink_metadata(path) {
        Ok(meta) if valid(&meta) => Ok(true),
        Ok(_) => Err(tr!("queue.delete_unsafe_path", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(err(e)),
    }
}

fn regular(path: &Path) -> Result<bool, String> {
    matches_type(path, fs::Metadata::is_file)
}

fn directory(path: &Path, optional: bool) -> Result<bool, String> {
    let exists = matches_type(path, fs::Metadata::is_dir)?;
    if !exists && !optional {
        return Err(tr!("queue.delete_unsafe_path", path.display()));
    }
    Ok(exists)
}

fn finish_delete(dir: &Path, files: &WorkFiles, restore: bool) -> Result<(), String> {
    files.finish(restore)?;
    fs::remove_file(dir.join(format!("{DELETION}.json"))).map_err(err)
}

pub(super) fn recover_delete(dir: &Path, history: Option<&[Arc<Job>]>) -> Result<(), String> {
    if let Some(job) = crate::storage::read_json::<Job>(&dir.join(format!("{DELETION}.json")))? {
        // Only an existing, readable queue can prove that removal committed.
        // A missing queue is not an empty queue: keep the intent and both files.
        let jobs = history.ok_or_else(|| {
            tr!(
                "queue.delete_missing_history",
                dir.join("queue.json").display()
            )
        })?;
        let files = WorkFiles::from_job(&job)?;
        let existing = jobs.iter().find(|j| j.id == job.id);
        if existing.is_some_and(|j| j.status != Status::Done || j.output != job.output) {
            return Err(tr!("queue.delete_invalid").into());
        }
        // A previous delete may have committed without a confirmed directory sync.
        File::open(dir).and_then(|d| d.sync_all()).map_err(err)?;
        finish_delete(dir, &files, existing.is_some())?;
    }
    Ok(())
}

impl Queue {
    pub fn delete_work(&self, id: &str) -> Result<(), String> {
        let sh = &self.0.shared;
        let mut s = lock(&sh.state);
        if s.stop {
            return Err(tr!("queue.exiting").into());
        }
        if let Some(e) = &s.fault {
            return Err(e.clone());
        }
        recover_delete(&sh.dir, Some(&s.jobs))?;
        let index = s
            .jobs
            .iter()
            .position(|j| j.id == id)
            .ok_or(tr!("queue.missing"))?;
        let job = &s.jobs[index];
        let files = WorkFiles::from_job(job)?;
        files.check()?;
        // Do not delete source material from a job that is still active.
        let canonical = fs::canonicalize(&files.output).ok();
        if s.jobs[s.cursor..]
            .iter()
            .filter(|j| matches!(j.status, Status::Queued | Status::Running))
            .any(|j| {
                let r = &j.request;
                r.advanced
                    .source
                    .iter()
                    .chain(r.advanced.mask.iter())
                    .chain(r.first.iter())
                    .chain(r.last.iter())
                    .chain(&r.references)
                    .chain(r.lora.iter())
                    .chain(r.advanced.extra_modules.iter().map(|(p, _)| p))
                    .any(|p| {
                        p == &files.output
                            || canonical
                                .as_ref()
                                .is_some_and(|out| fs::canonicalize(p).is_ok_and(|p| &p == out))
                    })
            })
        {
            return Err(tr!("queue.delete_in_use").into());
        }
        // Refuse to use an existing staging directory rather than overwrite its contents.
        if directory(&files.stage, true)? {
            return Err(tr!("queue.delete_unsafe_path", files.stage.display()));
        }
        if let Durability::Unconfirmed(e) = commit_json(&sh.dir, DELETION, job)? {
            // No file has moved yet. Recovery can safely discard this intent.
            return Err(err(e));
        }
        if let Err(e) = fs::create_dir(&files.stage) {
            fs::remove_file(sh.dir.join(format!("{DELETION}.json"))).map_err(err)?;
            return Err(err(e));
        }
        let result = files.stage().and_then(|()| {
            let job = s.jobs.remove(index);
            commit_json(&sh.dir, "queue", &s.jobs).inspect_err(|_| s.jobs.insert(index, job))
        });
        let durability = match result {
            Ok(durability) => durability,
            Err(e) => {
                finish_delete(&sh.dir, &files, true)
                    .map_err(|restore| tr!("queue.delete_restore_error", e, restore))?;
                return Err(e);
            }
        };
        s.cursor -= usize::from(index < s.cursor);
        sh.changes.mark(JOBS | GALLERY);
        if let Durability::Unconfirmed(e) = durability {
            // Keep both the intent and staged files for recovery. Do not undo a visible commit.
            return Err(tr!("queue.delete_cleanup_error", @e = e));
        }
        finish_delete(&sh.dir, &files, false).map_err(|e| tr!("queue.delete_cleanup_error", @e = e))
    }

    /// Remove any queue entry regardless of status. Finished works keep the
    /// recoverable file deletion above; other records are dropped directly,
    /// and a running task is cancelled before its record disappears.
    pub fn delete_job(&self, id: &str) -> Result<(), String> {
        let sh = &self.0.shared;
        let mut s = lock(&sh.state);
        if s.stop {
            return Err(tr!("queue.exiting").into());
        }
        if let Some(e) = &s.fault {
            return Err(e.clone());
        }
        let index = s
            .jobs
            .iter()
            .position(|j| j.id == id)
            .ok_or(tr!("queue.missing"))?;
        if s.jobs[index].status == Status::Done {
            drop(s);
            return self.delete_work(id);
        }
        let previous_cancel = s.cancel.clone();
        let running = s.jobs[index].status == Status::Running;
        if running {
            s.cancel = Some(id.to_owned());
        }
        let job = s.jobs.remove(index);
        if let Err(e) = save(sh, &s.jobs) {
            s.jobs.insert(index, job);
            s.cancel = previous_cancel;
            return Err(e);
        }
        s.cursor -= usize::from(index < s.cursor);
        if running {
            sh.wake.notify_all();
        }
        sh.changes.mark(JOBS | GALLERY);
        Ok(())
    }
}
