use crate::backend;
use crate::changes::{Changes, GALLERY, JOBS};
use crate::model::{Mode, Request, Settings};
use crate::runtime;
use crate::storage::lock;
use std::os::unix::{fs::MetadataExt, process::CommandExt};
use std::{
    collections::VecDeque,
    fs::{self, File},
    io::Read,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{Arc, Condvar, Mutex},
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
mod delete;
mod job;
mod store;
#[cfg(test)]
mod tests;
mod validate;
mod worker;

use delete::recover_delete;
pub use job::{Job, Status};
use job::{STATUS_ORDER, status_index};
use store::{recover_published, save};
use validate::generated_video;
use worker::worker;

type Build = fn(&Settings, &Request, &Path) -> Result<Command, String>;
struct State {
    jobs: Vec<Job>,
    cancel: Option<String>,
    stop: bool,
    fault: Option<String>,
}
struct Shared {
    dir: PathBuf,
    state: Mutex<State>,
    wake: Condvar,
    changes: Changes,
    _lock: File,
    build: Build,
}
struct Owner {
    shared: Arc<Shared>,
    worker: Mutex<Option<thread::JoinHandle<()>>>,
}
#[derive(Clone)]
pub struct Queue(Arc<Owner>);
fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}
impl Owner {
    fn stop(&self) {
        {
            lock(&self.shared.state).stop = true;
            self.shared.wake.notify_all();
        }
        if let Some(h) = lock(&self.worker).take() {
            let _ = h.join();
        }
    }
}
impl Drop for Owner {
    fn drop(&mut self) {
        self.stop();
        // Release our open-file-description lock after joining the worker; do not
        // rely on close timing if a concurrent spawn temporarily inherited the fd.
        let _ = self.shared._lock.unlock();
    }
}
impl Queue {
    pub fn open(dir: PathBuf) -> Result<Self, String> {
        Self::open_with(dir, |s, r, p| {
            runtime::preflight(s, r)?;
            runtime::command(s, r, p)
        })
    }
    fn open_with(dir: PathBuf, build: Build) -> Result<Self, String> {
        fs::create_dir_all(&dir).map_err(err)?;
        let guard = File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(dir.join("queue.lock"))
            .map_err(err)?;
        guard.try_lock().map_err(|e| tr!("queue.locked", @e = e))?;
        let mut jobs: Vec<Job> =
            crate::storage::read_json(&dir.join("queue.json"))?.unwrap_or_default();
        recover_delete(&dir, &jobs)?;
        recover_published(&mut jobs);
        for j in &mut jobs {
            if j.status == Status::Running {
                j.status = Status::Interrupted;
                j.output = None;
                j.message = tr!("queue.interrupted").into()
            }
        }
        let sh = Arc::new(Shared {
            dir,
            state: Mutex::new(State {
                jobs,
                cancel: None,
                stop: false,
                fault: None,
            }),
            _lock: guard,
            build,
            wake: Condvar::new(),
            changes: Changes::default(),
        });
        save(&sh, &lock(&sh.state).jobs)?;
        let w = sh.clone();
        let h = thread::Builder::new()
            .name("metis-render".into())
            .spawn(move || worker(&w))
            .map_err(err)?;
        Ok(Self(Arc::new(Owner {
            shared: sh,
            worker: Mutex::new(Some(h)),
        })))
    }
    pub fn submit(&self, s: Settings, r: Request) -> Result<String, String> {
        self.submit_batch(s, vec![r]).map(|mut ids| ids.remove(0))
    }
    pub fn submit_batch(
        &self,
        settings: Settings,
        requests: Vec<Request>,
    ) -> Result<Vec<String>, String> {
        if requests.is_empty() || requests.len() > 64 {
            return Err(tr!("queue.batch_size").into());
        }
        for (i, r) in requests.iter().enumerate() {
            runtime::preflight(&settings, r).map_err(|e| tr!("queue.shot_error", @e = e, i + 1))?;
            if generated_video(r) {
                crate::tools::local_tool("ffprobe")?;
            }
        }
        self.insert_batch(settings, requests)
    }
    #[cfg(test)]
    fn insert(&self, s: Settings, r: Request) -> Result<String, String> {
        self.insert_batch(s, vec![r]).map(|mut ids| ids.remove(0))
    }
    fn insert_batch(
        &self,
        settings: Settings,
        requests: Vec<Request>,
    ) -> Result<Vec<String>, String> {
        let sh = &self.0.shared;
        let mut s = lock(&sh.state);
        if s.stop {
            return Err(tr!("queue.exiting").into());
        }
        if let Some(e) = &s.fault {
            return Err(e.clone());
        }
        let old = s.jobs.len();
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(err)?
            .as_nanos();
        let mut ids = Vec::new();
        for request in requests {
            let id = format!("{stamp:x}-{:x}", s.jobs.len());
            ids.push(id.clone());
            s.jobs.push(Job {
                id,
                settings: settings.clone(),
                request: Arc::new(request),
                status: Status::Queued,
                message: tr!("queue.waiting").into(),
                output: None,
            });
        }
        if let Err(e) = save(sh, &s.jobs) {
            s.jobs.truncate(old);
            return Err(e);
        }
        sh.wake.notify_one();
        sh.changes.mark(JOBS);
        Ok(ids)
    }
    pub fn changes(&self) -> Changes {
        self.0.shared.changes.clone()
    }
    pub fn recent_jobs(&self, limit: usize, completed_only: bool) -> (usize, Vec<Job>) {
        let state = lock(&self.0.shared.state);
        let matching = state
            .jobs
            .iter()
            .rev()
            .filter(|job| !completed_only || job.status == Status::Done);
        let total = if completed_only {
            matching.clone().count()
        } else {
            state.jobs.len()
        };
        (total, matching.take(limit).cloned().collect())
    }
    /// Jobs that the left browser can actually offer as recent work. Failed,
    /// cancelled and missing outputs stay in the task history but must not
    /// look like available results after a deletion.
    pub fn recent_browser_jobs(&self, limit: usize) -> (usize, Vec<Job>) {
        let state = lock(&self.0.shared.state);
        let matching = state.jobs.iter().rev().filter(|job| match job.status {
            Status::Queued | Status::Running => true,
            Status::Done => job.output.as_ref().is_some_and(|path| path.is_file()),
            Status::Failed | Status::Cancelled | Status::Interrupted => false,
        });
        let total = matching.clone().count();
        (total, matching.take(limit).cloned().collect())
    }
    /// Per-status task counts plus the status of the selected task. When no
    /// task is selected, use the newest finished task (or the newest task on
    /// the full task list) so the status bar always describes what is shown.
    pub fn status_overview(
        &self,
        selected: Option<&str>,
        latest_any: bool,
    ) -> ([(Status, usize); 6], Option<Status>) {
        let state = lock(&self.0.shared.state);
        let mut counts = [0usize; 6];
        for job in &state.jobs {
            counts[status_index(job.status)] += 1;
        }
        let mut current = selected
            .and_then(|id| state.jobs.iter().find(|job| job.id == id))
            .map(|job| job.status);
        if current.is_none() {
            current = if latest_any {
                state.jobs.last().map(|job| job.status)
            } else {
                state
                    .jobs
                    .iter()
                    .rev()
                    .find(|job| job.status == Status::Done)
                    .or_else(|| state.jobs.last())
                    .map(|job| job.status)
            };
        }
        (
            STATUS_ORDER.map(|status| (status, counts[status_index(status)])),
            current,
        )
    }
    #[cfg(test)]
    fn jobs(&self) -> Vec<Job> {
        self.recent_jobs(usize::MAX, false).1
    }
    pub fn cancel(&self, id: &str) -> Result<(), String> {
        let sh = &self.0.shared;
        let mut s = lock(&sh.state);
        let idx = s
            .jobs
            .iter()
            .position(|j| j.id == id)
            .ok_or(tr!("queue.missing"))?;
        match s.jobs[idx].status {
            Status::Queued => {
                let old = s.jobs[idx].clone();
                s.jobs[idx].status = Status::Cancelled;
                s.jobs[idx].message = tr!("queue.cancelled_waiting").into();
                if let Err(e) = save(sh, &s.jobs) {
                    s.jobs[idx] = old;
                    return Err(e);
                }
                sh.changes.mark(JOBS);
            }
            Status::Running => s.cancel = Some(id.to_owned()),
            _ => return Err(tr!("queue.already_finished").into()),
        }
        sh.wake.notify_all();
        Ok(())
    }
    pub fn shutdown(&self) {
        self.0.stop()
    }
}
