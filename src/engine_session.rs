use crate::{
    backend,
    model::{Mode, Request, Settings},
    tools::execute,
};
use std::{
    fs,
    io::{self, BufRead, BufReader, BufWriter, Read, Write},
    net::Shutdown,
    os::fd::{AsRawFd, OwnedFd},
    os::unix::{
        fs::{MetadataExt, PermissionsExt},
        net::{UnixListener, UnixStream},
        process::CommandExt,
    },
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

pub(crate) const SESSION_SOCK_ENV: &str = "METIS_SESSION_SOCK";
pub(crate) const DIRECT_ENV: &str = "METIS_SESSION_DIRECT";
static NEXT_SOCK_ID: AtomicU64 = AtomicU64::new(1);
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(2);
// Only bound control traffic. Loading and generation can be silent for hours.
const FRAME_TIMEOUT: Duration = Duration::from_secs(5);

pub(crate) fn direct_only() -> bool {
    ["METIS_DIT_PROFILE", DIRECT_ENV]
        .iter()
        .any(|key| std::env::var_os(key).is_some_and(|v| v == "1"))
}

pub(crate) fn reuse_requested(settings: &Settings) -> bool {
    settings.reuse_model || std::env::var_os("METIS_MODEL_REUSE").is_some_and(|v| v == "1")
}

/// Lazy, serial child in the workflow's existing cancellation process group,
/// or a client connected to a queue-owned resident session via `METIS_SESSION_SOCK`.
pub(crate) struct EngineSession {
    child: Option<Session>,
    socket: Option<PathBuf>,
    enabled: bool,
}

struct Session {
    child: Child,
    own_group: bool,
    input: UnixStream,
    output: BufReader<UnixStream>,
}

impl EngineSession {
    pub fn new(enabled: bool, settings: &Settings) -> Self {
        let socket = std::env::var_os(SESSION_SOCK_ENV)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from);
        Self {
            child: None,
            enabled: (enabled && reuse_requested(settings)) || socket.is_some(),
            socket,
        }
    }

    pub fn execute(
        &mut self,
        settings: &Settings,
        mut cmd: Command,
        stage: &str,
    ) -> Result<(), String> {
        if !self.enabled || direct_only() {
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
        if let Some(sock) = &self.socket {
            match request_over_socket(sock, &args) {
                Ok(()) => return Ok(()),
                Err(SocketError::Connect(error)) => {
                    // No bytes were sent, so a task-local session is still safe.
                    log_fallback("connect", &error);
                    self.socket = None;
                }
                Err(SocketError::Engine(e)) => {
                    return Err(tr!("common.stage_error", @stage = stage, @detail = e));
                }
            }
        }
        if self.child.is_none() {
            self.child = Session::start(settings, false)
                .inspect_err(|e| log_fallback("local engine", e))
                .ok();
        }
        let Some(session) = self.child.as_mut() else {
            self.enabled = false;
            return execute(&mut cmd, stage);
        };
        // Never replay a submitted request; the engine may already have written output.
        if let Err(e) = session.request(&args, |line| {
            print!("{line}");
            Ok(())
        }) {
            self.child.take();
            return Err(tr!("common.stage_error", @stage = stage, @detail = e));
        }
        Ok(())
    }
}

// Diagnostics must not pollute batch stdout or include the prompt / command line.
fn log_fallback(stage: &str, error: &io::Error) {
    let _ = writeln!(
        io::stderr().lock(),
        "Metis H3 Studio: session fallback ({stage}): {error}"
    );
}

#[derive(Debug)]
enum SocketError {
    Connect(io::Error),
    Engine(std::io::Error),
}

fn write_frame(out: &mut impl Write, args: &[&str]) -> io::Result<()> {
    let mut out = BufWriter::new(out);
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
    let mut stream = UnixStream::connect(sock).map_err(SocketError::Connect)?;
    stream
        .set_write_timeout(Some(FRAME_TIMEOUT))
        .map_err(SocketError::Engine)?;
    write_frame(&mut stream, args).map_err(SocketError::Engine)?;
    read_response(&mut BufReader::new(stream), |line| {
        print!("{line}");
        Ok(())
    })
    .map_err(SocketError::Engine)
}

fn read_response(
    reader: &mut impl BufRead,
    mut on_line: impl FnMut(&str) -> io::Result<()>,
) -> io::Result<()> {
    let mut line = String::new();
    loop {
        line.clear();
        if reader.read_line(&mut line)? == 0 {
            // Closing stdout does not imply exit. The session owner kills before waiting.
            return Err(io::Error::other("local engine session closed"));
        }
        if line.trim_end() == "METIS_LOCAL_OK_V1" {
            return Ok(());
        }
        if let Some(detail) = line.strip_prefix("METIS_LOCAL_ERROR_V1 ") {
            return Err(io::Error::other(detail.trim_end().to_owned()));
        }
        on_line(&line)?;
    }
}

// The engine keys its DiT and prompt caches by path. Follow symlinks and
// detect both atomic replacements and in-place changes without reading GBs.
#[derive(PartialEq, Eq)]
struct FileIdentity {
    path: PathBuf,
    device: u64,
    inode: u64,
    length: u64,
    modified: (i64, i64),
    changed: (i64, i64),
}

impl FileIdentity {
    fn read(path: PathBuf) -> Option<Self> {
        let meta = path.metadata().ok()?;
        if !meta.is_file()
            || meta.len() == 0
            || meta.ino() == 0
            || !path.is_absolute()
            || path.to_str().is_none()
        {
            return None;
        }
        Some(Self {
            path,
            device: meta.dev(),
            inode: meta.ino(),
            length: meta.len(),
            modified: (meta.mtime(), meta.mtime_nsec()),
            changed: (meta.ctime(), meta.ctime_nsec()),
        })
    }
}

fn session_files(s: &Settings, r: &Request) -> Option<Vec<FileIdentity>> {
    // Timed shots keep the preflighted recipe even on a joint grid.
    let mut paths = vec![s.engine.clone()];
    paths.extend(
        backend::components(s, r)
            .into_iter()
            .map(|name| s.models.join(name)),
    );
    // Timed and relay shots preserve the same active stack as engine_command.
    paths.extend(backend::active_loras(r).into_iter().map(|(path, _)| path));
    if r.mode == Mode::RefModVideo {
        paths.push(r.advanced.source.clone()?);
        paths.extend(
            r.advanced
                .extra_modules
                .iter()
                .map(|(path, _)| path.clone()),
        );
    }
    if r.advanced.draft_steps > 0 && backend::latent_upscaler_supported() {
        paths.extend(backend::latent_upscaler(&s.models));
    }
    paths.into_iter().map(FileIdentity::read).collect()
}

/// Queue-owned resident `mmh3 metis-local-session-v1` process shared across
/// consecutive jobs (both direct `generate` runs and `--local-workflow`
/// subprocesses via a private Unix domain socket).
pub(crate) struct ResidentSession {
    files: Vec<FileIdentity>,
    sock_path: PathBuf,
    // The proxy owns the child. Shutdown never waits on a lock held during I/O.
    control: Arc<Mutex<Control>>,
    proxy: Option<JoinHandle<()>>,
}

struct Control {
    stopping: bool,
    client: Option<UnixStream>,
    input: UnixStream,
    output: UnixStream,
}

impl ResidentSession {
    pub fn prepare(slot: &mut Option<Self>, settings: &Settings, request: &Request) {
        let Some(files) = session_files(settings, request) else {
            *slot = None;
            return;
        };
        if slot
            .as_ref()
            .is_some_and(|r| r.files == files && r.running())
        {
            return;
        }
        // Reap before spawning to avoid overlapping GPU allocations.
        drop(slot.take());
        *slot = Self::start(settings, files)
            .inspect_err(|e| log_fallback("resident engine", e))
            .ok();
    }

    fn start(settings: &Settings, files: Vec<FileIdentity>) -> io::Result<Self> {
        let mut session = Session::start(settings, true)?;
        let control = Arc::new(Mutex::new(Control {
            stopping: false,
            client: None,
            input: session.input.try_clone()?,
            output: session.output.get_ref().try_clone()?,
        }));
        let id = NEXT_SOCK_ID.fetch_add(1, Ordering::Relaxed);
        let sock_path =
            std::env::temp_dir().join(format!("metis-session-{}-{id}.sock", std::process::id()));
        let listener = UnixListener::bind(&sock_path)?;
        let mut resident = Self {
            files,
            sock_path,
            control: control.clone(),
            proxy: None,
        };
        fs::set_permissions(&resident.sock_path, fs::Permissions::from_mode(0o600))?;
        listener.set_nonblocking(true)?;
        resident.proxy =
            Some(thread::Builder::new().spawn(move || serve(listener, &mut session, control))?);
        Ok(resident)
    }

    fn running(&self) -> bool {
        self.proxy.as_ref().is_some_and(|p| !p.is_finished())
            && !self
                .control
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .stopping
    }

    pub fn socket_path(&self) -> &Path {
        &self.sock_path
    }

    fn kill_child(&self) {
        let mut state = self.control.lock().unwrap_or_else(|e| e.into_inner());
        state.stopping = true;
        // Interrupt blocked reads/writes. Only the owning proxy signals and reaps
        // the process group, so a completed child cannot leave a stale PID here.
        let _ = state.input.shutdown(Shutdown::Both);
        let _ = state.output.shutdown(Shutdown::Both);
        if let Some(client) = &state.client {
            let _ = client.shutdown(Shutdown::Both);
        }
    }
}

impl Drop for ResidentSession {
    fn drop(&mut self) {
        self.kill_child();
        if let Some(proxy) = self.proxy.take() {
            let _ = proxy.join();
        }
        let _ = fs::remove_file(&self.sock_path);
    }
}

// Block in the kernel until a request arrives or the child closes stdout.
// Shutdown also wakes poll via the duplicated output socket, even if the
// listener path has been removed or the process cannot open any more FDs.
fn wait_for_client(listener: &UnixListener, output: &UnixStream) -> io::Result<bool> {
    #[repr(C)]
    struct PollFd {
        fd: i32,
        events: i16,
        revents: i16,
    }
    unsafe extern "C" {
        fn poll(fds: *mut PollFd, count: u32, timeout: i32) -> i32;
    }
    let mut fds = [listener.as_raw_fd(), output.as_raw_fd()].map(|fd| PollFd {
        fd,
        events: 1,
        revents: 0,
    });
    // Darwin poll(2): nfds_t is u32, POLLIN is 1; both descriptors live through this call.
    if unsafe { poll(fds.as_mut_ptr(), 2, -1) } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(fds[0].revents == 1 && fds[1].revents == 0)
}

fn serve(listener: UnixListener, session: &mut Session, control: Arc<Mutex<Control>>) {
    loop {
        match wait_for_client(&listener, session.output.get_ref()) {
            Ok(true) => (),
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            _ => return,
        }
        let mut stream = match listener.accept() {
            Ok((stream, _)) => stream,
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::Interrupted | io::ErrorKind::WouldBlock
                ) =>
            {
                continue;
            }
            Err(_) => return,
        };
        {
            let mut state = control.lock().unwrap_or_else(|e| e.into_inner());
            if state.stopping {
                return;
            }
            let Ok(client) = stream.try_clone() else {
                continue;
            };
            state.client = Some(client);
        }
        let result = forward(&mut stream, session);
        let mut state = control.lock().unwrap_or_else(|e| e.into_inner());
        state.client = None;
        if result.is_err() || state.stopping {
            state.stopping = true;
            return;
        }
    }
}

fn client_request(stream: &mut UnixStream) -> io::Result<Option<Vec<String>>> {
    stream.set_nonblocking(false)?;
    stream.set_read_timeout(Some(FRAME_TIMEOUT))?;
    stream.set_write_timeout(Some(FRAME_TIMEOUT))?;
    read_frame(&mut BufReader::new(stream))
}

fn forward(stream: &mut UnixStream, session: &mut Session) -> io::Result<()> {
    let Ok(Some(args)) = client_request(stream) else {
        // A disconnected client can fail even in setsockopt on Darwin.
        // No work was submitted, so the engine remains reusable.
        return Ok(());
    };
    let refs: Vec<_> = args.iter().map(String::as_str).collect();
    if let Err(e) = session.request(&refs, |line| stream.write_all(line.as_bytes())) {
        let msg = e.to_string().replace(['\r', '\n'], " ");
        let _ = writeln!(stream, "METIS_LOCAL_ERROR_V1 {msg}");
        return Err(e);
    }
    stream.write_all(b"METIS_LOCAL_OK_V1\n")
}

impl Session {
    fn start(settings: &Settings, own_group: bool) -> io::Result<Self> {
        let mut command = Command::new(&settings.engine);
        command.arg("metis-local-session-v1");
        Self::spawn(command, own_group, HANDSHAKE_TIMEOUT)
    }

    fn spawn(mut command: Command, own_group: bool, timeout: Duration) -> io::Result<Self> {
        // Keep stdin and stdout independent: closing just stdout must signal EOF.
        // Socket timeouts avoid leaving a handshake reader thread behind.
        let (input, stdin) = UnixStream::pair()?;
        let (output, stdout) = UnixStream::pair()?;
        input.set_write_timeout(Some(FRAME_TIMEOUT))?;
        if own_group {
            command.process_group(0);
        }
        let child = command
            .stdin(OwnedFd::from(stdin))
            .stdout(OwnedFd::from(stdout))
            .stderr(Stdio::inherit())
            .spawn()?;
        drop(command);
        let mut session = Self {
            child,
            own_group,
            input,
            output: BufReader::new(output),
        };
        let start = std::time::Instant::now();
        // Keep the original CRLF/trailing-space tolerance, but bound a malformed
        // greeting by both bytes and total elapsed time (not time per byte).
        let mut hello = Vec::new();
        while hello.len() < 64 {
            if session.output.buffer().is_empty() {
                let remaining = timeout
                    .checked_sub(start.elapsed())
                    .ok_or(io::ErrorKind::TimedOut)?;
                session.output.get_ref().set_read_timeout(Some(remaining))?;
            }
            let mut byte = [0];
            session.output.read_exact(&mut byte)?;
            if byte[0] == b'\n' {
                if hello.trim_ascii_end() == b"METIS_LOCAL_SESSION_V1" {
                    session.output.get_ref().set_read_timeout(None)?;
                    return Ok(session);
                }
                break;
            }
            hello.push(byte[0]);
        }
        Err(io::Error::other("invalid local session handshake"))
    }

    fn request(
        &mut self,
        args: &[&str],
        on_line: impl FnMut(&str) -> io::Result<()>,
    ) -> io::Result<()> {
        write_frame(&mut self.input, args)?;
        read_response(&mut self.output, on_line)
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        if self.own_group {
            unsafe extern "C" {
                fn kill(pid: i32, sig: i32) -> i32;
            }
            // PGID set atomically at spawn, and wait is only called below.
            unsafe {
                kill(-(self.child.id() as i32), 9);
            }
        } else {
            let _ = self.child.kill();
        }
        let _ = self.child.wait();
    }
}

#[cfg(test)]
mod tests;
