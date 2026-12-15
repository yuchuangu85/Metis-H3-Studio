use crate::backend;
use crate::changes::{Changes, GALLERY, JOBS};
use crate::lock;
use crate::model::{Mode, Request, Settings};
use crate::runtime;
use serde::{Deserialize, Serialize};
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Status {
    Queued,
    Running,
    Done,
    Failed,
    Cancelled,
    Interrupted,
}
const STATUS_ORDER: [Status; 6] = [
    Status::Queued,
    Status::Running,
    Status::Done,
    Status::Failed,
    Status::Cancelled,
    Status::Interrupted,
];
fn status_index(status: Status) -> usize {
    match status {
        Status::Queued => 0,
        Status::Running => 1,
        Status::Done => 2,
        Status::Failed => 3,
        Status::Cancelled => 4,
        Status::Interrupted => 5,
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Job {
    pub id: String,
    pub request: Arc<Request>,
    pub settings: Settings,
    pub status: Status,
    pub message: String,
    pub output: Option<PathBuf>,
}
impl Job {
    fn published_path(&self) -> PathBuf {
        self.settings.outputs.join(format!(
            "metis-{}.{}",
            self.id,
            backend::extension(&self.request)
        ))
    }

    pub fn poster_path(&self) -> PathBuf {
        self.settings
            .outputs
            .join(".metis-previews")
            .join(format!("{}.jpg", self.id))
    }
}

// A single durable intent, protected by the queue lock. The presence of the
// job in queue.json is the commit decision when recovering an interrupted delete.
const DELETION: &str = "pending-delete";

struct WorkFiles {
    root: PathBuf,
    output: PathBuf,
    poster: PathBuf,
    stage: PathBuf,
}
impl WorkFiles {
    fn from_job(j: &Job) -> Result<Self, String> {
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

    fn stage(&self) -> Result<(), String> {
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

fn recover_delete(dir: &Path, jobs: &[Job]) -> Result<(), String> {
    if let Some(job) = crate::read_json::<Job>(&dir.join(format!("{DELETION}.json")))? {
        let files = WorkFiles::from_job(&job)?;
        let existing = jobs.iter().find(|j| j.id == job.id);
        if existing.is_some_and(|j| j.status != Status::Done || j.output != job.output) {
            return Err(tr!("queue.delete_invalid").into());
        }
        finish_delete(dir, &files, existing.is_some())?;
    }
    Ok(())
}

fn recover_published(jobs: &mut [Job]) {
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
        let mut jobs: Vec<Job> = crate::read_json(&dir.join("queue.json"))?.unwrap_or_default();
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
    pub fn delete_work(&self, id: &str) -> Result<(), String> {
        let sh = &self.0.shared;
        let mut s = lock(&sh.state);
        if s.stop {
            return Err(tr!("queue.exiting").into());
        }
        if let Some(e) = &s.fault {
            return Err(e.clone());
        }
        recover_delete(&sh.dir, &s.jobs)?;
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
        if s.jobs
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
        crate::write_json(&sh.dir, DELETION, job)?;
        if let Err(e) = fs::create_dir(&files.stage) {
            fs::remove_file(sh.dir.join(format!("{DELETION}.json"))).map_err(err)?;
            return Err(err(e));
        }
        let result = files.stage().and_then(|()| {
            let job = s.jobs.remove(index);
            if let Err(e) = save(sh, &s.jobs) {
                s.jobs.insert(index, job);
                return Err(e);
            }
            Ok(())
        });
        if let Err(e) = result {
            finish_delete(&sh.dir, &files, true)
                .map_err(|restore| tr!("queue.delete_restore_error", e, restore))?;
            return Err(e);
        }
        sh.changes.mark(JOBS | GALLERY);
        finish_delete(&sh.dir, &files, false).map_err(|e| tr!("queue.delete_cleanup_error", @e = e))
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
                        sh.changes.mark(JOBS);
                        return;
                    }
                    sh.changes.mark(JOBS);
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
        let pages = JOBS | if j.status == Status::Done { GALLERY } else { 0 };
        if let Err(e) = save(sh, &s.jobs) {
            s.jobs.iter_mut().find(|j| j.id == job.id).unwrap().message =
                tr!("queue.history_error", @e = e);
            s.fault = Some(e);
            sh.changes.mark(pages);
            return;
        }
        sh.changes.mark(pages);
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
        let out = j.published_path();
        fs::hard_link(&self.path, &out).map_err(|e| tr!("queue.publish_error", @e = e))?;
        if let Some(previews) = out.parent().map(|p| p.join(".metis-previews"))
            && fs::create_dir_all(&previews).is_ok()
        {
            let _ = fs::hard_link(self.dir.join("poster.jpg"), j.poster_path());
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
fn generated_video(r: &Request) -> bool {
    !r.mode.upscale() && r.mode != Mode::RefModBake && !backend::image_output(r)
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
                if it.message != msg {
                    it.message = msg;
                    sh.changes.mark(JOBS);
                }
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
    validate_output(
        &j.request,
        &temp.path,
        Some(&temp.dir.join("poster.jpg")),
        true,
    )?;
    Ok(temp)
}

fn validate_output(
    r: &Request,
    path: &Path,
    poster: Option<&Path>,
    fresh: bool,
) -> Result<(), String> {
    if r.mode == Mode::RefModBake {
        return crate::refmod::check(path);
    }
    let sr = r.mode.upscale();
    // Already-published upscales may outlive their inputs. Their original
    // dimensions were checked by the workflow before publication.
    let (w, h) = if sr {
        if fresh {
            crate::upscale::dimensions(r)?
        } else {
            (0, 0)
        }
    } else if r.advanced.post_upscale.is_some() {
        crate::upscale::scaled_size(r.width, r.height, r.advanced.scale)?
    } else {
        (r.width, r.height)
    };
    let image = backend::image_output(r);
    crate::media::validate(path, image, !sr && !image, w, h, poster)?;
    // Older installations can recover previously published files without ffprobe.
    if generated_video(r) && (fresh || crate::tools::local_tool("ffprobe").is_ok()) {
        let mut expected = r.clone();
        expected.width = w;
        expected.height = h;
        crate::tools::inspect(path, &expected, true)?;
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Mode, Request};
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
                frames: 10,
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
    fn publication_and_deletion_notify_gallery() {
        use std::{
            future::Future,
            task::{Context, Poll, Waker},
        };

        let s = Sandbox::new();
        let q = Queue::open_with(s.0.clone(), fixture).unwrap();
        let changes = q.changes();
        let mut cx = Context::from_waker(Waker::noop());
        let job = until(&q, &insert(&q, &s.0, "ok"), Status::Done);
        assert_eq!(
            std::pin::pin!(changes.next()).poll(&mut cx),
            Poll::Ready(JOBS | GALLERY)
        );
        q.delete_work(&job.id).unwrap();
        assert_eq!(
            std::pin::pin!(changes.next()).poll(&mut cx),
            Poll::Ready(JOBS | GALLERY)
        );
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
    fn browser_recent_jobs_only_offers_available_outputs() {
        let s = Sandbox::new();
        let q = Queue::open_with(s.0.clone(), fixture).unwrap();
        let ok = until(&q, &insert(&q, &s.0, "ok"), Status::Done);
        let failed = until(&q, &insert(&q, &s.0, "fail"), Status::Failed);
        assert_eq!(q.recent_browser_jobs(10).0, 1);
        assert!(
            !q.recent_browser_jobs(10)
                .1
                .iter()
                .any(|job| job.id == failed.id)
        );
        fs::remove_file(ok.published_path()).unwrap();
        let (total, rows) = q.recent_browser_jobs(10);
        assert_eq!(total, 0);
        assert!(rows.is_empty());
    }

    #[test]
    fn status_overview_counts_and_selects_the_visible_job() {
        let s = Sandbox::new();
        let q = Queue::open_with(s.0.clone(), fixture).unwrap();
        let done = until(&q, &insert(&q, &s.0, "ok"), Status::Done);
        let failed = until(&q, &insert(&q, &s.0, "fail"), Status::Failed);
        let (counts, current) = q.status_overview(Some(&failed.id), false);
        assert_eq!(current, Some(Status::Failed));
        let count = |status| {
            counts
                .iter()
                .find(|(candidate, _)| *candidate == status)
                .map(|(_, count)| *count)
                .unwrap()
        };
        assert_eq!(count(Status::Queued), 0);
        assert_eq!(count(Status::Running), 0);
        assert_eq!(count(Status::Done), 1);
        assert_eq!(count(Status::Failed), 1);
        assert_eq!(count(Status::Cancelled), 0);
        assert_eq!(count(Status::Interrupted), 0);
        assert_eq!(
            q.status_overview(None, false).1,
            Some(Status::Done),
            "empty selection falls back to the displayed finished work"
        );
        assert_eq!(
            q.status_overview(Some(&done.id), false).1,
            Some(Status::Done)
        );
        assert_eq!(
            q.status_overview(None, true).1,
            Some(Status::Failed),
            "full task list falls back to its newest row"
        );
    }

    #[test]
    fn refuses_playable_output_with_wrong_frame_count() {
        let s = Sandbox::new();
        let q = Queue::open_with(s.0.clone(), fixture).unwrap();
        let id = q
            .insert(
                Settings {
                    outputs: s.0.join("out"),
                    ..Default::default()
                },
                Request {
                    width: 64,
                    height: 64,
                    frames: 22,
                    prompt: "ok".into(),
                    ..Default::default()
                },
            )
            .unwrap();
        let job = until(&q, &id, Status::Failed);
        assert_eq!(
            job.message,
            tr!(
                "advanced.20",
                s.0.join("out")
                    .join(format!(".metis-{id}.partial/result.mp4"))
                    .display()
            )
        );
        assert!(!job.published_path().exists());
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
    fn deleting_finished_video_removes_only_its_files_and_record() {
        let s = Sandbox::new();
        let q = Queue::open_with(s.0.clone(), fixture).unwrap();
        let first = until(&q, &insert(&q, &s.0, "first"), Status::Done);
        let other = until(&q, &insert(&q, &s.0, "other"), Status::Done);
        let files = WorkFiles::from_job(&first).unwrap();
        assert!(files.output.is_file() && files.poster.is_file());
        q.delete_work(&first.id).unwrap();
        assert!(!files.output.exists() && !files.poster.exists() && !files.stage.exists());
        assert!(!s.0.join("pending-delete.json").exists());
        assert!(other.published_path().is_file() && other.poster_path().is_file());
        drop(q);
        let q = Queue::open_with(s.0.clone(), fixture).unwrap();
        assert_eq!(
            q.jobs().iter().map(|j| &j.id).collect::<Vec<_>>(),
            [&other.id]
        );
    }

    #[test]
    fn deletion_refuses_live_inputs_and_unsafe_paths() {
        let s = Sandbox::new();
        let q = Queue::open_with(s.0.clone(), fixture).unwrap();
        let job = until(&q, &insert(&q, &s.0, "ok"), Status::Done);
        let files = WorkFiles::from_job(&job).unwrap();
        let active = q
            .insert(
                job.settings.clone(),
                Request {
                    prompt: "wait".into(),
                    advanced: crate::model::Options {
                        source: Some(files.output.clone()),
                        ..Default::default()
                    },
                    ..Default::default()
                },
            )
            .unwrap();
        until(&q, &active, Status::Running);
        assert_eq!(
            q.delete_work(&active).unwrap_err(),
            tr!("queue.delete_invalid")
        );
        assert_eq!(
            q.delete_work(&job.id).unwrap_err(),
            tr!("queue.delete_in_use")
        );
        q.cancel(&active).unwrap();
        until(&q, &active, Status::Cancelled);

        fs::remove_file(&files.poster).unwrap();
        let external = s.0.join("unrelated.jpg");
        fs::write(&external, "keep").unwrap();
        std::os::unix::fs::symlink(&external, &files.poster).unwrap();
        assert!(q.delete_work(&job.id).is_err());
        assert!(files.output.is_file());
        assert_eq!(fs::read(&external).unwrap(), b"keep");
        assert!(q.jobs().iter().any(|j| j.id == job.id));
        let mut invalid = job;
        invalid.output = Some(external);
        assert!(WorkFiles::from_job(&invalid).is_err());
    }

    #[test]
    fn failed_queue_save_puts_both_files_back() {
        let s = Sandbox::new();
        let q = Queue::open_with(s.0.clone(), fixture).unwrap();
        let job = until(&q, &insert(&q, &s.0, "ok"), Status::Done);
        let files = WorkFiles::from_job(&job).unwrap();
        fs::remove_file(s.0.join("queue.json")).unwrap();
        fs::create_dir(s.0.join("queue.json")).unwrap();
        assert!(q.delete_work(&job.id).is_err());
        assert!(files.output.is_file() && files.poster.is_file());
        assert!(!files.stage.exists() && !s.0.join("pending-delete.json").exists());
        assert_eq!(q.jobs()[0].id, job.id);
    }

    #[test]
    fn recovers_interrupted_delete_before_and_after_queue_commit() {
        for committed in [false, true] {
            let s = Sandbox::new();
            let q = Queue::open_with(s.0.clone(), fixture).unwrap();
            let job = until(&q, &insert(&q, &s.0, "ok"), Status::Done);
            let files = WorkFiles::from_job(&job).unwrap();
            drop(q);
            crate::write_json(&s.0, DELETION, &job).unwrap();
            fs::create_dir(&files.stage).unwrap();
            files.stage().unwrap();
            if committed {
                crate::write_json(&s.0, "queue", &Vec::<Job>::new()).unwrap();
            }
            let q = Queue::open_with(s.0.clone(), fixture).unwrap();
            assert_eq!(q.jobs().is_empty(), committed);
            assert_eq!(files.output.is_file(), !committed);
            assert_eq!(files.poster.is_file(), !committed);
            assert!(!files.stage.exists() && !s.0.join("pending-delete.json").exists());
        }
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
            request: Arc::new(Request {
                width: 64,
                height: 64,
                frames: 10,
                prompt: "ok".into(),
                ..Default::default()
            }),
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

    #[test]
    fn recovers_published_output_when_history_was_not_saved() {
        let s = Sandbox::new();
        let out = s.0.join("out");
        fs::create_dir_all(&out).unwrap();
        let job = Job {
            id: "published".into(),
            request: Arc::new(Request {
                width: 64,
                height: 64,
                frames: 10,
                prompt: "ok".into(),
                ..Default::default()
            }),
            settings: Settings {
                outputs: out.clone(),
                ..Default::default()
            },
            status: Status::Running,
            message: String::new(),
            output: None,
        };
        fs::write(
            job.published_path(),
            include_bytes!("../tests/fixtures/av64.mp4"),
        )
        .unwrap();
        let invalid = Job {
            id: "invalid-output".into(),
            ..job.clone()
        };
        fs::write(invalid.published_path(), b"not a video").unwrap();
        crate::write_json(&s.0, "queue", &[job, invalid]).unwrap();
        let q = Queue::open_with(s.0.clone(), fixture).unwrap();
        let recovered = q.jobs().into_iter().find(|j| j.id == "published").unwrap();
        assert_eq!(recovered.status, Status::Done);
        assert_eq!(recovered.output, Some(recovered.published_path()));
        drop(q);
        let saved: Vec<Job> = crate::read_json(&s.0.join("queue.json")).unwrap().unwrap();
        assert_eq!(saved[0].status, Status::Done);
        assert_eq!(saved[1].status, Status::Interrupted);
    }
}
