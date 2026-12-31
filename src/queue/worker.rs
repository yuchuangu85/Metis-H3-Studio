use super::store::save;
use super::validate::validate_output;
use super::*;
use crate::engine_session::{
    DIRECT_ENV, ResidentSession, SESSION_SOCK_ENV, direct_only, reuse_requested,
};
use crate::runtime::timing::Profile;

const RESIDENT_IDLE_TIMEOUT: Duration = Duration::from_secs(300);

pub(super) fn worker(sh: &Shared) {
    let mut resident: Option<ResidentSession> = None;
    loop {
        let (job, mut profile) = {
            let mut s = lock(&sh.state);
            loop {
                if s.stop || s.fault.is_some() {
                    drop(s);
                    drop(resident);
                    return;
                }
                if let Some(offset) = s.jobs[s.cursor..]
                    .iter()
                    .position(|j| j.status == Status::Queued)
                {
                    s.cursor += offset;
                    let i = s.cursor;
                    let profile = Profile::new("queue", None, "start_history");
                    let next = Arc::make_mut(&mut s.jobs[i]);
                    next.status = Status::Running;
                    next.message = tr!("queue.loading").into();
                    if let Err(e) = save(sh, &s.jobs) {
                        let next = Arc::make_mut(&mut s.jobs[i]);
                        next.status = Status::Failed;
                        next.message = e.clone();
                        s.fault = Some(e);
                        sh.changes.mark(JOBS);
                        drop(s);
                        profile.finish("failed");
                        drop(resident);
                        return;
                    }
                    sh.changes.mark(JOBS);
                    break (s.jobs[i].clone(), profile);
                }
                s.cursor = s.jobs.len();
                if resident.is_some() {
                    let (guard, timeout) = sh
                        .wake
                        .wait_timeout(s, RESIDENT_IDLE_TIMEOUT)
                        .unwrap_or_else(|e| e.into_inner());
                    s = guard;
                    if timeout.timed_out() {
                        // Joining the proxy can wait on child teardown. Never hold
                        // the queue lock across it; the loop rechecks the queue.
                        drop(s);
                        resident = None;
                        s = lock(&sh.state);
                    }
                } else {
                    s = sh.wake.wait(s).unwrap_or_else(|e| e.into_inner());
                }
            }
        };
        profile.stage("worker_prepare");
        let wants_reuse = runtime::supports_session(&job.request)
            && reuse_requested(&job.settings)
            && !direct_only();
        if !wants_reuse {
            resident = None;
        }
        let timer = std::time::Instant::now();
        let result = render(sh, &job, wants_reuse, &mut resident, &mut profile);
        // A workflow can exit while its proxy is waiting for an engine reply.
        // Reap before reporting failure or taking the queue lock, never replay.
        if result.is_err() {
            resident = None;
        }
        let elapsed = timer.elapsed();
        profile.end_stage();
        let elapsed_ms = u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX);
        let mut s = lock(&sh.state);
        let cancelled = s.cancel.take().as_deref() == Some(&job.id);
        let stop = s.stop;
        // A running entry can be deleted from the queue while it is being
        // rendered. In that case its cancellation request has already killed
        // the process and there is no record left to update. Require Running
        // so a newly queued entry that reused the same second-based id is not
        // mistaken for the deleted render.
        let i = s.cursor;
        let Some(j) = s
            .jobs
            .get_mut(i)
            .filter(|j| j.id == job.id && j.status == Status::Running)
            .map(Arc::make_mut)
        else {
            drop(s);
            profile.finish("cancelled");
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
            match result.and_then(|t| {
                profile.stage("publish");
                let published = t.publish(j);
                profile.end_stage();
                published
            }) {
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
        let status = match j.status {
            Status::Done => "ok",
            Status::Interrupted => "interrupted",
            Status::Cancelled => "cancelled",
            _ => "failed",
        };
        if let Err(e) = profile.save_history(|| save(sh, &s.jobs)) {
            Arc::make_mut(&mut s.jobs[i]).message = tr!("queue.history_error", @e = e);
            s.fault = Some(e);
            sh.changes.mark(pages);
            drop(s);
            profile.finish("history_error");
            return;
        }
        s.cursor += 1;
        sh.changes.mark(pages);
        drop(s);
        profile.finish(status);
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

fn render(
    sh: &Shared,
    j: &Job,
    wants_reuse: bool,
    resident: &mut Option<ResidentSession>,
    profile: &mut Profile,
) -> Result<Temp, String> {
    let temp = Temp::new(j)?;
    profile.stage("preflight_command");
    let mut cmd = (sh.build)(&j.settings, &j.request, &temp.path)?;
    // Never probe the session protocol for invalid jobs or non-session commands.
    let first = cmd.get_args().next();
    let generate = cmd.get_program() == j.settings.engine && first.is_some_and(|a| a == "generate");
    let workflow = first.is_some_and(|a| a == "--local-workflow");
    if wants_reuse && (generate || workflow) {
        ResidentSession::prepare(resident, &j.settings, &j.request);
    } else {
        *resident = None;
    }
    if let Some(sess) = resident.as_ref() {
        // Only the Studio workflow client speaks the resident socket protocol.
        // Keep the workflow subprocess so cancellation still owns a process group.
        if generate {
            cmd = runtime::dispatch(&j.settings, &j.request, &temp.path)?;
        }
        cmd.env(SESSION_SOCK_ENV, sess.socket_path());
    } else if workflow {
        // Only the queue can lend its socket. A post-upscale job may still
        // reuse a task-local engine that drops before starting the upscaler.
        cmd.env_remove(SESSION_SOCK_ENV);
        if wants_reuse {
            // Missing identity or failed handshake: do not probe twice.
            cmd.env(DIRECT_ENV, "1");
        }
    }
    profile.stage("execute");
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
            let i = s.cursor;
            if !msg.is_empty()
                && let Some(it) = s
                    .jobs
                    .get_mut(i)
                    .filter(|it| it.id == j.id && it.status == Status::Running)
                && it.message != msg
            {
                Arc::make_mut(it).message = msg;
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
    profile.stage("media_validate");
    validate_output(
        &j.request,
        &temp.path,
        Some(&temp.dir.join("poster.jpg")),
        true,
    )?;
    Ok(temp)
}
