use crate::backend::{self, Request, Settings};
use serde::{Deserialize, Serialize};
use std::os::unix::process::CommandExt;
use std::{
    collections::VecDeque,
    fs::{self, File},
    io::Read,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{Arc, Condvar, Mutex, MutexGuard},
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Status {
    Queued,
    Running,
    Done,
    Failed,
    Cancelled,
    Interrupted,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Job {
    pub id: String,
    pub request: Request,
    pub settings: Settings,
    pub status: Status,
    pub message: String,
    pub output: Option<PathBuf>,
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
    _lock: File,
    build: Build,
}
struct Owner {
    shared: Arc<Shared>,
    worker: Mutex<Option<thread::JoinHandle<()>>>,
}
#[derive(Clone)]
pub struct Queue(Arc<Owner>);
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}
fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}
fn save(sh: &Shared, jobs: &[Job]) -> Result<(), String> {
    crate::write_json(&sh.dir, "queue", jobs)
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
            backend::preflight(s, r)?;
            backend::command(s, r, p)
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
        let mut jobs: Vec<Job> = crate::read_json(&dir.join("queue.json"))?.unwrap_or_default();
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
            backend::preflight(&settings, r).map_err(|e| tr!("queue.shot_error", @e = e, i + 1))?;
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
                request,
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
        Ok(ids)
    }
    pub fn jobs(&self) -> Vec<Job> {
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
fn worker(sh: &Shared) {
    loop {
        let job = {
            let mut s = lock(&sh.state);
            loop {
                if s.stop || s.fault.is_some() {
                    return;
                }
                if let Some(i) = s.jobs.iter().position(|j| j.status == Status::Queued) {
                    s.jobs[i].status = Status::Running;
                    s.jobs[i].message = tr!("queue.loading").into();
                    if let Err(e) = save(sh, &s.jobs) {
                        s.jobs[i].status = Status::Failed;
                        s.jobs[i].message = e.clone();
                        s.fault = Some(e);
                        return;
                    }
                    break s.jobs[i].clone();
                }
                s = sh.wake.wait(s).unwrap_or_else(|e| e.into_inner());
            }
        };
        let timer = std::time::Instant::now();
        let result = render(sh, &job);
        let mut s = lock(&sh.state);
        let cancelled = s.cancel.take().as_deref() == Some(&job.id);
        let stop = s.stop;
        let j = s.jobs.iter_mut().find(|j| j.id == job.id).unwrap();
        if cancelled || stop {
            j.status = if cancelled {
                Status::Cancelled
            } else {
                Status::Interrupted
            };
            j.message = tr!("queue.stopped").into()
        } else {
            match result.and_then(|t| t.publish(j)) {
                Ok(p) => {
                    j.status = Status::Done;
                    j.output = Some(p);
                    j.message = tr!(
                        "queue.completed",
                        format!("{:.1}", timer.elapsed().as_secs_f64())
                    )
                }
                Err(e) => {
                    j.status = Status::Failed;
                    j.message = e
                }
            }
        }
        if let Err(e) = save(sh, &s.jobs) {
            s.jobs.iter_mut().find(|j| j.id == job.id).unwrap().message =
                tr!("queue.history_error", @e = e);
            s.fault = Some(e);
            return;
        }
    }
}
struct Temp {
    dir: PathBuf,
    path: PathBuf,
}
impl Temp {
    fn new(j: &Job) -> Result<Self, String> {
        let root = &j.settings.outputs;
        fs::create_dir_all(root).map_err(err)?;
        let dir = root.join(format!(".metis-{}.partial", j.id));
        fs::create_dir(&dir).map_err(err)?;
        let path = dir.join(format!("result.{}", backend::extension(&j.request)));
        Ok(Self { dir, path })
    }
    fn publish(&self, j: &Job) -> Result<PathBuf, String> {
        let out =
            j.settings
                .outputs
                .join(format!("metis-{}.{}", j.id, backend::extension(&j.request)));
        fs::hard_link(&self.path, &out).map_err(|e| tr!("queue.publish_error", @e = e))?;
        if let Some(previews) = out.parent().map(|p| p.join(".metis-previews"))
            && fs::create_dir_all(&previews).is_ok()
        {
            let _ = fs::hard_link(
                self.dir.join("poster.jpg"),
                previews.join(format!("{}.jpg", j.id)),
            );
        }
        Ok(out)
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(self.dir.join("parts"));
        let _ = fs::remove_file(self.dir.join("workflow.json"));
        let _ = fs::remove_file(self.dir.join("poster.jpg"));
        let _ = fs::remove_file(&self.path);
        let _ = fs::remove_dir(&self.dir);
    }
}
fn capture(
    mut r: impl Read + Send + 'static,
    buf: Arc<Mutex<VecDeque<u8>>>,
) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        let mut chunk = [0u8; 1024];
        while let Ok(n) = r.read(&mut chunk) {
            if n == 0 {
                break;
            }
            let mut b = lock(&buf);
            b.extend(&chunk[..n]);
            let cut = b.len().saturating_sub(4096);
            b.drain(..cut);
        }
    })
}
fn tail(b: &Mutex<VecDeque<u8>>) -> String {
    String::from_utf8_lossy(lock(b).make_contiguous())
        .trim()
        .to_owned()
}
fn kill_job(c: &mut std::process::Child) {
    unsafe extern "C" {
        fn kill(pid: i32, sig: i32) -> i32;
    }
    // Child is still ours and unreaped; PGID was set atomically at spawn.
    unsafe {
        kill(-(c.id() as i32), 9);
    }
    let _ = c.wait();
}
fn render(sh: &Shared, j: &Job) -> Result<Temp, String> {
    let temp = Temp::new(j)?;
    let mut cmd = (sh.build)(&j.settings, &j.request, &temp.path)?;
    let mut c = cmd
        .process_group(0)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| tr!("queue.spawn_error", @e = e))?;
    let b = Arc::new(Mutex::new(VecDeque::new()));
    let a = capture(c.stdout.take().unwrap(), b.clone());
    let d = capture(c.stderr.take().unwrap(), b.clone());
    let rc = loop {
        {
            let mut s = lock(&sh.state);
            if s.stop || s.cancel.as_deref() == Some(&j.id) {
                drop(s);
                kill_job(&mut c);
                return Err(tr!("queue.cancelled").into());
            }
            let msg = tail(&b);
            if !msg.is_empty() {
                let it = s.jobs.iter_mut().find(|it| it.id == j.id).unwrap();
                it.message = msg;
            }
        }
        match c.try_wait() {
            Ok(Some(rc)) => break rc,
            Ok(None) => thread::sleep(Duration::from_millis(120)),
            Err(e) => {
                kill_job(&mut c);
                return Err(err(e));
            }
        }
    };
    // Native mmh3 writes/encodes in-process. Never block a GUI shutdown on a foreign pipe owner.
    for h in [a, d] {
        if h.is_finished() {
            let _ = h.join();
        }
    }
    if !rc.success() {
        return Err(tr!("queue.exit_error", @rc = rc, tail(&b)));
    }
    if j.request.mode == backend::Mode::RefModBake {
        crate::refmod::check(&temp.path)?;
        return Ok(temp);
    }
    let sr = j.request.mode.upscale();
    let (w, h) = if sr {
        crate::upscale::dimensions(&j.request)?
    } else if j.request.advanced.post_upscale.is_some() {
        crate::upscale::scaled_size(j.request.width, j.request.height, j.request.advanced.scale)?
    } else {
        (j.request.width, j.request.height)
    };
    crate::media::validate(
        &temp.path,
        backend::image_output(&j.request),
        !sr,
        w,
        h,
        &temp.dir.join("poster.jpg"),
    )?;
    Ok(temp)
}
#[cfg(test)]
mod tests {
    use super::*;
    use backend::{Mode, Request};
    static NEXT_SANDBOX: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    struct Sandbox(PathBuf);
    impl Sandbox {
        fn new() -> Self {
            let p = std::env::temp_dir().join(format!(
                "metis-test-{}-{}-{}",
                std::process::id(),
                NEXT_SANDBOX.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            fs::create_dir(&p).unwrap();
            Self(p)
        }
    }
    impl Drop for Sandbox {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn fixture(_: &Settings, r: &Request, out: &Path) -> Result<Command, String> {
        let mut c = Command::new("/bin/sh");
        c.arg("-c").arg(r#"case "$1" in fail) echo invalid > "$2";exit 7;; invalid) printf bad > "$2";; tree) (sleep 1; echo orphan > "$2.orphan") & echo "$!" > "$2"; wait;; wait) echo started > "$2";exec sleep 60;; *) cp "$3" "$2";; esac"#).arg("fixture").arg(&r.prompt).arg(out).arg(concat!(env!("CARGO_MANIFEST_DIR"),"/tests/fixtures/av64.mp4"));
        Ok(c)
    }
    fn insert(q: &Queue, d: &Path, p: &str) -> String {
        q.insert(
            Settings {
                outputs: d.join("out"),
                ..Default::default()
            },
            Request {
                prompt: p.into(),
                mode: Mode::TextVideo,
                width: 64,
                height: 64,
                ..Default::default()
            },
        )
        .unwrap()
    }
    fn until(q: &Queue, id: &str, want: Status) -> Job {
        let t = std::time::Instant::now();
        loop {
            let j = q.jobs().into_iter().find(|j| j.id == id).unwrap();
            if j.status == want {
                return j;
            }
            assert!(t.elapsed() < Duration::from_secs(10), "{j:?}");
            thread::sleep(Duration::from_millis(20));
        }
    }
    #[test]
    fn successful_decodable_artifact_only() {
        let s = Sandbox::new();
        let q = Queue::open_with(s.0.clone(), fixture).unwrap();
        for (p, w) in [
            ("fail", Status::Failed),
            ("invalid", Status::Failed),
            ("ok", Status::Done),
        ] {
            let id = insert(&q, &s.0, p);
            assert_eq!(until(&q, &id, w).output.is_some(), w == Status::Done)
        }
        assert_eq!(
            fs::read_dir(s.0.join("out"))
                .unwrap()
                .flatten()
                .filter(|e| e.path().is_file())
                .count(),
            1
        );
        drop(q);
        let q = Queue::open_with(s.0.clone(), fixture).unwrap();
        assert_eq!(q.jobs().len(), 3);
    }
    #[test]
    fn cancels_serial_jobs_recovers_and_excludes_second_instance() {
        let s = Sandbox::new();
        let q = Queue::open_with(s.0.clone(), fixture).unwrap();
        assert!(Queue::open_with(s.0.clone(), fixture).is_err());
        let x = insert(&q, &s.0, "wait");
        until(&q, &x, Status::Running);
        let y = insert(&q, &s.0, "ok");
        q.cancel(&y).unwrap();
        q.cancel(&x).unwrap();
        until(&q, &x, Status::Cancelled);
        until(&q, &y, Status::Cancelled);
        let id = insert(&q, &s.0, "ok");
        until(&q, &id, Status::Done);
        assert_eq!(
            fs::read_dir(s.0.join("out"))
                .unwrap()
                .flatten()
                .filter(|e| e.path().is_file())
                .count(),
            1
        );
    }
    #[test]
    fn cancel_stops_workflow_descendants_and_cleans_parts() {
        let s = Sandbox::new();
        let q = Queue::open_with(s.0.clone(), fixture).unwrap();
        let id = insert(&q, &s.0, "tree");
        let partial = s.0.join("out").join(format!(".metis-{id}.partial"));
        let start = std::time::Instant::now();
        let pid = loop {
            if let Ok(v) = fs::read_to_string(partial.join("result.mp4"))
                && let Ok(pid) = v.trim().parse::<u32>()
            {
                break pid;
            }
            assert!(start.elapsed() < Duration::from_secs(3));
            thread::sleep(Duration::from_millis(10));
        };
        fs::create_dir(partial.join("parts")).unwrap();
        fs::write(partial.join("parts/intermediate"), b"test").unwrap();
        q.cancel(&id).unwrap();
        until(&q, &id, Status::Cancelled);
        assert!(!partial.exists());
        let mut gone = false;
        for _ in 0..30 {
            if !Command::new("/bin/kill")
                .args(["-0", &pid.to_string()])
                .output()
                .unwrap()
                .status
                .success()
            {
                gone = true;
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        assert!(gone, "workflow descendant survived cancellation");
    }
    #[test]
    fn corrupt_history_not_overwritten() {
        let s = Sandbox::new();
        let p = s.0.join("queue.json");
        fs::write(&p, "broken").unwrap();
        assert!(Queue::open_with(s.0.clone(), fixture).is_err());
        assert_eq!(fs::read(p).unwrap(), b"broken");
    }
    #[test]
    fn resumes_pending_without_restarting_interrupted_jobs() {
        let s = Sandbox::new();
        let make = |id: &str, status| Job {
            id: id.into(),
            status,
            settings: Settings {
                outputs: s.0.join("out"),
                ..Default::default()
            },
            request: Request {
                width: 64,
                height: 64,
                prompt: "ok".into(),
                ..Default::default()
            },
            message: String::new(),
            output: None,
        };
        crate::write_json(
            &s.0,
            "queue",
            &[make("prev", Status::Running), make("next", Status::Queued)],
        )
        .unwrap();
        let q = Queue::open_with(s.0.clone(), fixture).unwrap();
        until(&q, "prev", Status::Interrupted);
        let j = until(&q, "next", Status::Done);
        let out = j.output.unwrap();
        assert!(out.is_file());
        assert!(
            out.parent()
                .unwrap()
                .join(".metis-previews/next.jpg")
                .is_file()
        );
    }
}
