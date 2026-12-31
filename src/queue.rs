use crate::backend;
use crate::changes::{Changes, GALLERY, JOBS};
use crate::model::{Mode, Request, Settings};
use crate::runtime;
use crate::storage::lock;
use chrono::{DateTime, Local};
use std::os::unix::{fs::MetadataExt, process::CommandExt};
use std::{
    collections::{HashSet, VecDeque},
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

pub use job::{Job, Status};
use job::{STATUS_ORDER, status_index};
pub(crate) use list::QueueSnapshot;
use store::save;
use validate::generated_video;
use worker::worker;

fn date_time_id(at: DateTime<Local>) -> String {
    at.format("%Y-%m-%d-%H%M%S").to_string()
}

type Build = fn(&Settings, &Request, &Path) -> Result<Command, String>;
struct State {
    jobs: Vec<Arc<Job>>,
    // FIFO: earlier slots are finished. The worker either owns this slot
    // (Running) or will scan from here when it next wakes.
    cursor: usize,
    cancel: Option<String>,
    stop: bool,
    fault: Option<String>,
}
struct QueueLock(File);

impl QueueLock {
    fn acquire(dir: &Path) -> Result<Self, String> {
        let guard = File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(dir.join("queue.lock"))
            .map_err(err)?;
        guard.try_lock().map_err(|e| tr!("queue.locked", @e = e))?;
        Ok(Self(guard))
    }
}

impl Drop for QueueLock {
    fn drop(&mut self) {
        // Also runs if restore or thread startup fails before an Owner exists.
        // Closing alone can leave the lock held by a concurrent spawn until exec.
        let _ = self.0.unlock();
    }
}

struct Shared {
    dir: PathBuf,
    state: Mutex<State>,
    wake: Condvar,
    changes: Changes,
    _lock: QueueLock,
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
    pub(crate) fn open_with(dir: PathBuf, build: Build) -> Result<Self, String> {
        let home = dir.join("home");
        Self::start(dir, &home, build).map(|(queue, _, _)| queue)
    }
    fn start(dir: PathBuf, home: &Path, build: Build) -> Result<(Self, Settings, String), String> {
        fs::create_dir_all(&dir).map_err(err)?;
        let guard = QueueLock::acquire(&dir)?;
        let (jobs, settings, warning) = store::restore(&dir, home)?;
        let sh = Arc::new(Shared {
            dir,
            state: Mutex::new(State {
                jobs,
                cursor: 0,
                cancel: None,
                stop: false,
                fault: None,
            }),
            _lock: guard,
            build,
            wake: Condvar::new(),
            changes: Changes::default(),
        });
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
        // Serial numbers only increase within this batch. Scan the history
        // just once for pre-existing IDs from the same second.
        let reserved: HashSet<_> = s
            .jobs
            .iter()
            .filter(|job| job.id.starts_with(&base))
            .map(|job| job.id.clone())
            .collect();
        let mut serial = 1u32;
        let mut ids = Vec::with_capacity(requests.len());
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
                if reserved.contains(&candidate) || output.exists() {
                    continue;
                }
                break candidate;
            };
            ids.push(id.clone());
            s.jobs.push(Arc::new(Job {
                id,
                settings: settings.clone(),
                request: Arc::new(request),
                status: Status::Queued,
                message: tr!("queue.waiting").into(),
                output: None,
                elapsed_ms: None,
            }));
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
            .map(|j| j.as_ref().clone())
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
                let job = Arc::make_mut(&mut s.jobs[idx]);
                job.status = Status::Cancelled;
                job.message = tr!("queue.cancelled_waiting").into();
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
