use super::store::save;
use super::validate::validate_output;
use super::*;
use crate::engine_session::{ResidentSession, SESSION_SOCK_ENV};

const RESIDENT_IDLE_TIMEOUT: Duration = Duration::from_secs(300);

pub(super) fn worker(sh: &Shared) {
    let mut resident: Option<ResidentSession> = None;
    loop {
        let job = {
            let mut s = lock(&sh.state);
            loop {
                if s.stop || s.fault.is_some() {
                    drop(resident);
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
                        drop(resident);
                        return;
                    }
                    sh.changes.mark(JOBS);
                    break s.jobs[i].clone();
                }
                if resident.is_some() {
                    let (guard, timeout) = sh
                        .wake
                        .wait_timeout(s, RESIDENT_IDLE_TIMEOUT)
                        .unwrap_or_else(|e| e.into_inner());
                    s = guard;
                    if timeout.timed_out() {
                        resident = None;
                    }
                } else {
                    s = sh.wake.wait(s).unwrap_or_else(|e| e.into_inner());
                }
            }
        };
        let wants_reuse = job.request.family == crate::model::ModelFamily::H3
            && !job.request.mode.upscale()
            && (job.settings.reuse_model
                || std::env::var_os("METIS_MODEL_REUSE").is_some_and(|v| v == "1"));
        if wants_reuse {
            if resident
                .as_ref()
                .is_none_or(|r| !r.matches(&job.settings.engine))
            {
                resident = ResidentSession::start(&job.settings);
            }
        } else {
            resident = None;
        }
        let timer = std::time::Instant::now();
        let result = render(sh, &job, &mut resident);
        let elapsed = timer.elapsed();
        let elapsed_ms = u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX);
        let mut s = lock(&sh.state);
        let cancelled = s.cancel.take().as_deref() == Some(&job.id);
        let stop = s.stop;
        // A running entry can be deleted from the queue while it is being
        // rendered. In that case its cancellation request has already killed
        // the process and there is no record left to update. Require Running
        // so a newly queued entry that reused the same second-based id is not
        // mistaken for the deleted render.
        let Some(j) = s
            .jobs
            .iter_mut()
            .find(|j| j.id == job.id && j.status == Status::Running)
        else {
            continue;
        };
        j.elapsed_ms = Some(elapsed_ms);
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
                    j.message = tr!("queue.completed", format!("{:.1}", elapsed.as_secs_f64()))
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
        let _ = fs::remove_file(self.path.with_extension("json"));
        let _ = fs::remove_file(self.path.with_extension("latents.npy"));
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

fn render(sh: &Shared, j: &Job, resident: &mut Option<ResidentSession>) -> Result<Temp, String> {
    let temp = Temp::new(j)?;
    let mut cmd = (sh.build)(&j.settings, &j.request, &temp.path)?;
    if let Some(sess) = resident.as_ref() {
        cmd.env(SESSION_SOCK_ENV, sess.socket_path());
    }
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
                if let Some(sess) = resident.take() {
                    sess.kill_child();
                }
                return Err(tr!("queue.cancelled").into());
            }
            let msg = tail(&b);
            if !msg.is_empty()
                && let Some(it) = s.jobs.iter_mut().find(|it| it.id == j.id)
                && it.message != msg
            {
                it.message = msg;
                sh.changes.mark(crate::changes::PROGRESS);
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
