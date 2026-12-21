use crate::{model::Settings, tools::execute};
use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    os::unix::{
        fs::PermissionsExt,
        net::{UnixListener, UnixStream},
        process::CommandExt,
    },
    path::{Path, PathBuf},
    process::{Child, ChildStdout, Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicI32, AtomicU64, Ordering},
        mpsc,
    },
    thread::{self, JoinHandle},
    time::Duration,
};

pub(crate) const SESSION_SOCK_ENV: &str = "METIS_SESSION_SOCK";
static NEXT_SOCK_ID: AtomicU64 = AtomicU64::new(1);

/// Lazy, serial child in the workflow's existing cancellation process group,
/// or a client connected to a queue-owned resident session via `METIS_SESSION_SOCK`.
pub(crate) struct EngineSession {
    child: Option<Session>,
    socket: Option<PathBuf>,
    enabled: bool,
}

struct Session {
    child: Child,
    output: BufReader<ChildStdout>,
}

impl EngineSession {
    pub fn new(enabled: bool, settings: &Settings) -> Self {
        let env_enabled = std::env::var_os("METIS_MODEL_REUSE").is_some_and(|v| v == "1");
        let socket = std::env::var_os(SESSION_SOCK_ENV)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from);
        Self {
            child: None,
            enabled: (enabled && (settings.reuse_model || env_enabled)) || socket.is_some(),
            socket,
        }
    }

    pub fn execute(
        &mut self,
        settings: &Settings,
        mut cmd: Command,
        stage: &str,
    ) -> Result<(), String> {
        if !self.enabled {
            return execute(&mut cmd, stage);
        }
        // An older engine can still receive its normal OS-native argv, including
        // paths that cannot be represented by this UTF-8 protocol.
        let mut args = cmd.get_args();
        if args.next().is_none_or(|arg| arg != "generate") {
            return execute(&mut cmd, stage);
        }
        let Some(args) = args.map(|arg| arg.to_str()).collect::<Option<Vec<_>>>() else {
            self.child.take();
            return execute(&mut cmd, stage);
        };
        if args.is_empty()
            || args.len() > 256
            || args.iter().map(|s| s.len()).sum::<usize>() > 1024 * 1024
        {
            self.child.take();
            return execute(&mut cmd, stage);
        }
        if let Some(sock) = self.socket.clone() {
            match request_over_socket(&sock, &args) {
                Ok(()) => return Ok(()),
                Err(SocketError::Connect) => {
                    // Resident server is gone; fall back to local session/direct exec.
                    self.socket = None;
                }
                Err(SocketError::Engine(e)) => {
                    return Err(tr!("common.stage_error", @stage = stage, @detail = e));
                }
            }
        }
        if self.child.is_none() {
            self.child = Session::start(settings);
            if self.child.is_none() {
                self.enabled = false;
                return execute(&mut cmd, stage);
            }
        }
        let Some(session) = self.child.as_mut() else {
            self.enabled = false;
            return execute(&mut cmd, stage);
        };
        session
            .request(&args, |line| print!("{line}"))
            .map_err(|e| tr!("common.stage_error", @stage = stage, @detail = e))
    }
}

#[derive(Debug)]
enum SocketError {
    Connect,
    Engine(std::io::Error),
}

fn write_frame(out: &mut impl Write, args: &[&str]) -> std::io::Result<()> {
    out.write_all(&(args.len() as u32).to_le_bytes())?;
    for arg in args {
        out.write_all(&(arg.len() as u32).to_le_bytes())?;
        out.write_all(arg.as_bytes())?;
    }
    out.flush()
}

fn read_frame(input: &mut impl Read) -> std::io::Result<Option<Vec<String>>> {
    let mut len_bytes = [0u8; 4];
    match input.read_exact(&mut len_bytes) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(e) => return Err(e),
    }
    let argc = u32::from_le_bytes(len_bytes) as usize;
    if argc == 0 || argc > 256 {
        return Err(std::io::Error::other("invalid session arg count"));
    }
    let mut remaining = 1024_usize * 1024;
    let mut args = Vec::with_capacity(argc);
    for _ in 0..argc {
        input.read_exact(&mut len_bytes)?;
        let len = u32::from_le_bytes(len_bytes) as usize;
        remaining = remaining
            .checked_sub(len)
            .ok_or_else(|| std::io::Error::other("session request too large"))?;
        let mut buf = vec![0u8; len];
        input.read_exact(&mut buf)?;
        args.push(
            String::from_utf8(buf).map_err(|_| std::io::Error::other("non-UTF8 session arg"))?,
        );
    }
    Ok(Some(args))
}

fn request_over_socket(sock: &Path, args: &[&str]) -> Result<(), SocketError> {
    let mut stream = UnixStream::connect(sock).map_err(|_| SocketError::Connect)?;
    write_frame(&mut stream, args).map_err(SocketError::Engine)?;
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    loop {
        line.clear();
        if reader.read_line(&mut line).map_err(SocketError::Engine)? == 0 {
            return Err(SocketError::Engine(std::io::Error::other(
                "resident engine session closed",
            )));
        }
        if line.trim_end() == "METIS_LOCAL_OK_V1" {
            return Ok(());
        }
        if let Some(detail) = line.strip_prefix("METIS_LOCAL_ERROR_V1 ") {
            return Err(SocketError::Engine(std::io::Error::other(
                detail.trim_end().to_owned(),
            )));
        }
        print!("{line}");
    }
}

/// Queue-owned resident `mmh3 metis-local-session-v1` process shared across
/// consecutive jobs (both direct `generate` runs and `--local-workflow`
/// subprocesses via a private Unix domain socket).
pub(crate) struct ResidentSession {
    engine: PathBuf,
    sock_path: PathBuf,
    stop: Arc<AtomicBool>,
    child_pid: Arc<AtomicI32>,
    session: Arc<Mutex<Option<Session>>>,
    proxy: Option<JoinHandle<()>>,
}

impl ResidentSession {
    pub fn start(settings: &Settings) -> Option<Self> {
        let session = Session::start(settings)?;
        let pid = session.child.id() as i32;
        let id = NEXT_SOCK_ID.fetch_add(1, Ordering::Relaxed);
        let sock_path =
            std::env::temp_dir().join(format!("metis-session-{}-{id}.sock", std::process::id()));
        let _ = fs::remove_file(&sock_path);
        let listener = UnixListener::bind(&sock_path).ok()?;
        let _ = fs::set_permissions(&sock_path, fs::Permissions::from_mode(0o600));
        listener.set_nonblocking(true).ok()?;

        let stop = Arc::new(AtomicBool::new(false));
        let child_pid = Arc::new(AtomicI32::new(pid));
        let shared = Arc::new(Mutex::new(Some(session)));

        let stop_flag = stop.clone();
        let shared_proxy = shared.clone();
        let proxy = thread::spawn(move || {
            while !stop_flag.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        let _ = stream.set_nonblocking(false);
                        let Ok(Some(args)) = read_frame(&mut stream) else {
                            continue;
                        };
                        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
                        let mut guard = shared_proxy.lock().unwrap_or_else(|e| e.into_inner());
                        let result = match guard.as_mut() {
                            Some(sess) => sess.request(&refs, |line| {
                                let _ = stream.write_all(line.as_bytes());
                                let _ = stream.flush();
                            }),
                            None => Err(std::io::Error::other("resident session unavailable")),
                        };
                        match result {
                            Ok(()) => {
                                let _ = stream.write_all(b"METIS_LOCAL_OK_V1\n");
                                let _ = stream.flush();
                            }
                            Err(e) => {
                                guard.take();
                                let msg = e.to_string().replace(['\r', '\n'], " ");
                                let _ = writeln!(stream, "METIS_LOCAL_ERROR_V1 {msg}");
                                let _ = stream.flush();
                            }
                        }
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(25));
                    }
                    Err(_) => break,
                }
            }
        });

        Some(Self {
            engine: settings.engine.clone(),
            sock_path,
            stop,
            child_pid,
            session: shared,
            proxy: Some(proxy),
        })
    }

    pub fn matches(&self, engine: &Path) -> bool {
        self.engine == engine
            && self
                .session
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .is_some()
    }

    pub fn socket_path(&self) -> &Path {
        &self.sock_path
    }

    pub fn kill_child(&self) {
        let pid = self.child_pid.swap(0, Ordering::SeqCst);
        if pid > 0 {
            unsafe extern "C" {
                fn kill(pid: i32, sig: i32) -> i32;
            }
            unsafe {
                kill(-pid, 9);
            }
        }
    }
}

impl Drop for ResidentSession {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        self.kill_child();
        if let Some(proxy) = self.proxy.take() {
            let _ = proxy.join();
        }
        self.session
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take();
        let _ = fs::remove_file(&self.sock_path);
    }
}

impl Session {
    fn start(settings: &Settings) -> Option<Self> {
        let mut child = Command::new(&settings.engine)
            .arg("metis-local-session-v1")
            .process_group(0)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let mut output = BufReader::new(child.stdout.take()?);
        let (send, recv) = mpsc::sync_channel(1);
        std::thread::spawn(move || {
            let mut hello = String::new();
            if output.read_line(&mut hello).is_ok() && hello.trim_end() == "METIS_LOCAL_SESSION_V1"
            {
                let _ = send.send(output);
            }
        });
        match recv.recv_timeout(Duration::from_secs(2)) {
            Ok(output) => Some(Self { child, output }),
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                None
            }
        }
    }

    fn request(&mut self, args: &[&str], mut on_line: impl FnMut(&str)) -> std::io::Result<()> {
        let Some(input) = self.child.stdin.as_mut() else {
            return Err(std::io::Error::other(
                "local engine session stdin is closed",
            ));
        };
        write_frame(input, args)?;
        let mut line = String::new();
        loop {
            line.clear();
            if self.output.read_line(&mut line)? == 0 {
                let status = self.child.wait()?;
                return Err(std::io::Error::other(format!(
                    "local engine session ended: {status}"
                )));
            }
            if line.trim_end() == "METIS_LOCAL_OK_V1" {
                return Ok(());
            }
            if let Some(detail) = line.strip_prefix("METIS_LOCAL_ERROR_V1 ") {
                return Err(std::io::Error::other(detail.trim_end().to_owned()));
            }
            on_line(&line);
        }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        // No request is in flight when this owner drops. Kill and reap even
        // if the external runner ignores EOF; never leave models resident.
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reuse_requires_the_setting_or_environment() {
        let enabled = Settings {
            reuse_model: true,
            ..Default::default()
        };
        assert!(EngineSession::new(true, &enabled).enabled);
        assert!(!EngineSession::new(false, &enabled).enabled);
        if std::env::var_os("METIS_MODEL_REUSE").is_none() {
            assert!(!EngineSession::new(true, &Settings::default()).enabled);
        }
    }

    #[test]
    fn missing_session_handshake_falls_back_to_native_joint_command() {
        let settings = Settings {
            engine: "/usr/bin/true".into(),
            reuse_model: true,
            ..Default::default()
        };
        let mut session = EngineSession::new(true, &settings);
        let mut cmd = Command::new(&settings.engine);
        cmd.args([
            "generate",
            "--metis-joint-window",
            "22",
            "--metis-overlap",
            "5",
        ]);
        session.execute(&settings, cmd, "joint").unwrap();
        assert!(!session.enabled && session.child.is_none());
    }

    #[test]
    fn one_child_accepts_multiple_requests_and_reports_errors() {
        let mut child = Command::new("/bin/sh")
            .args(["-c", r#"
                for result in METIS_LOCAL_OK_V1 METIS_LOCAL_OK_V1 'METIS_LOCAL_ERROR_V1 fixture error'; do
                    dd bs=1 count=9 of=/dev/null 2>/dev/null || exit 1
                    printf '%s\n' "$result"
                done
            "#])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let output = BufReader::new(child.stdout.take().unwrap());
        let mut session = Session { child, output };
        session.request(&["a"], |_| {}).unwrap();
        session.request(&["b"], |_| {}).unwrap();
        assert_eq!(
            session.request(&["c"], |_| {}).unwrap_err().to_string(),
            "fixture error"
        );
    }

    #[test]
    fn resident_session_forwards_multiple_socket_clients_to_one_engine() {
        let dir = std::env::temp_dir().join(format!("metis-resident-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let engine = dir.join("engine");
        fs::write(
            &engine,
            r#"#!/usr/bin/env python3
import struct, sys
if sys.argv[1:] != ["metis-local-session-v1"]:
    sys.exit(2)
print("METIS_LOCAL_SESSION_V1", flush=True)
def number():
    raw = sys.stdin.buffer.read(4)
    if not raw:
        sys.exit(0)
    return struct.unpack("<I", raw)[0]
count = 0
while True:
    argc = number()
    args = [sys.stdin.buffer.read(number()).decode() for _ in range(argc)]
    count += 1
    print(f"served {count} {' '.join(args)}", flush=True)
    print("METIS_LOCAL_OK_V1", flush=True)
"#,
        )
        .unwrap();
        fs::set_permissions(&engine, fs::Permissions::from_mode(0o700)).unwrap();
        let settings = Settings {
            engine: engine.clone(),
            reuse_model: true,
            ..Default::default()
        };
        let resident = ResidentSession::start(&settings).unwrap();
        assert!(resident.matches(&engine));
        request_over_socket(resident.socket_path(), &["--seed", "1"]).unwrap();
        request_over_socket(resident.socket_path(), &["--seed", "2"]).unwrap();
        drop(resident);
        let _ = fs::remove_dir_all(&dir);
    }
}
