use crate::backend;
use crate::changes::{Changes, GALLERY, JOBS};
use crate::model::{Mode, Request, Settings};
use crate::runtime;
use crate::storage::lock;
use chrono::{DateTime, Local};
use std::os::unix::{fs::MetadataExt, process::CommandExt};
use std::{
    collections::VecDeque,
    fs::{self, File},
    io::Read,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{Arc, Condvar, Mutex},
    thread,
    time::Duration,
};
mod delete;
mod job;
mod list;
mod store;
#[cfg(test)]
mod tests;
mod validate;
mod worker;

use delete::recover_delete;
pub use job::{Job, Status};
use job::{STATUS_ORDER, status_index};
pub(crate) use list::QueueSnapshot;
use store::{recover_published, save};
use validate::generated_video;
use worker::worker;

fn date_time_id(at: DateTime<Local>) -> String {
    at.format("%Y-%m-%d-%H%M%S").to_string()
}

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
    pub fn open(dir: PathBuf, home: &Path) -> Result<(Self, Settings, String), String> {
        Self::start(dir, home, |s, r, p| {
            runtime::preflight(s, r)?;
            runtime::command(s, r, p)
        })
    }
    #[cfg(test)]
    fn open_with(dir: PathBuf, build: Build) -> Result<Self, String> {
        let home = dir.join("home");
        Self::start(dir, &home, build).map(|(queue, _, _)| queue)
    }
    fn start(dir: PathBuf, home: &Path, build: Build) -> Result<(Self, Settings, String), String> {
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
        let (settings, warning) = store::startup_settings(home, &dir, &mut jobs)?;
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
        let queue = Self(Arc::new(Owner {
            shared: sh,
            worker: Mutex::new(Some(h)),
        }));
        Ok((queue, settings, warning))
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
        let base = date_time_id(Local::now());
        let mut serial = 1u32;
        let mut ids = Vec::new();
        for request in requests {
            let id = loop {
                let candidate = if serial == 1 {
                    base.clone()
                } else {
                    format!("{base}-{serial}")
                };
                serial += 1;
                let output = settings.outputs.join(format!(
                    "metis-{candidate}.{}",
                    backend::extension(&request)
                ));
                if s.jobs.iter().any(|j| j.id == candidate) || output.exists() {
                    continue;
                }
                break candidate;
            };
            ids.push(id.clone());
            s.jobs.push(Job {
                id,
                settings: settings.clone(),
                request: Arc::new(request),
                status: Status::Queued,
                message: tr!("queue.waiting").into(),
                output: None,
                elapsed_ms: None,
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
    #[cfg(test)]
    fn jobs(&self) -> Vec<Job> {
        lock(&self.0.shared.state)
            .jobs
            .iter()
            .rev()
            .cloned()
            .collect()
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
