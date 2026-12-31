use super::*;
use std::{
    io::{BufRead, BufReader, Write},
    net::{TcpListener, TcpStream},
    time::Instant,
};

// 64 KiB of zeroes followed by X. Leave the last byte pending until resume.
const PREFIX: usize = 65536;
const SHA256: &str = "f87ee14984cb3291a312a021ac227d2b58cf92ad11696bded7b480ada4dfb8cb";
const TIMEOUT: Duration = Duration::from_secs(10);

// Never consult a user curlrc, proxy, redirect, or external host in tests.
pub(in crate::download) fn loopback_only(
    cmd: &mut Command,
    url: &str,
) -> Result<&'static str, String> {
    let port = url
        .strip_prefix("http://127.0.0.1:")
        .and_then(|s| s.strip_suffix("/sample"));
    if !port.is_some_and(|p| p.parse::<u16>().is_ok()) {
        return Err("test downloads require the loopback fixture".into());
    }
    cmd.args([
        "-q",
        "--noproxy",
        "*",
        "--max-redirs",
        "0",
        "--max-time",
        "10",
    ]);
    Ok("=http")
}

struct Fixture {
    server: TcpListener,
    root: PathBuf,
    entry: Entry,
}

impl Fixture {
    fn new() -> Self {
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        server.set_nonblocking(true).unwrap();
        let addr = server.local_addr().unwrap();
        let root = std::env::temp_dir().join(format!(
            "metis-transfer-{}-{}",
            std::process::id(),
            addr.port()
        ));
        fs::create_dir(&root).unwrap();
        let entry = Entry {
            path: "weights/sample".into(),
            url: format!("http://{addr}/sample"),
            sha256: SHA256.into(),
            bytes: (PREFIX + 1) as u64,
        };
        Self {
            server,
            root,
            entry,
        }
    }

    fn part(&self) -> PathBuf {
        self.root.join(format!(".metis-downloads/{SHA256}.part"))
    }

    fn request(&self, downloads: &Downloads, offset: Option<usize>) -> TcpStream {
        let deadline = Instant::now() + TIMEOUT;
        let mut stream = loop {
            match self.server.accept() {
                Ok((stream, _)) => break stream,
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    assert!(
                        downloads.snapshot().active && Instant::now() < deadline,
                        "{:?}",
                        downloads.snapshot()
                    );
                    thread::sleep(Duration::from_millis(10));
                }
                Err(e) => panic!("{e}"),
            }
        };
        stream.set_nonblocking(false).unwrap();
        stream.set_read_timeout(Some(TIMEOUT)).unwrap();
        stream.set_write_timeout(Some(TIMEOUT)).unwrap();
        let mut range = None;
        for line in BufReader::new(&mut stream).lines() {
            let line = line.unwrap().to_ascii_lowercase();
            if line.is_empty() {
                break;
            }
            if line.starts_with("range:") {
                range = Some(line);
            }
        }
        assert_eq!(range, offset.map(|n| format!("range: bytes={n}-")));
        stream
    }

    fn respond(&self, downloads: &mut Downloads, length: usize, body: &[u8]) -> TcpStream {
        downloads
            .start(self.root.clone(), vec![self.entry.clone()])
            .unwrap();
        let mut stream = self.request(downloads, None);
        write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Length: {length}\r\n\r\n"
        )
        .unwrap();
        stream.write_all(body).unwrap();
        stream
    }

    fn start_partial(&self, downloads: &mut Downloads) -> TcpStream {
        let stream = self.respond(downloads, PREFIX + 1, &[0; PREFIX]);
        let deadline = Instant::now() + TIMEOUT;
        loop {
            let state = downloads.snapshot();
            assert!(state.active && Instant::now() < deadline, "{state:?}");
            if state.progress.is_some_and(|p| p.downloaded > 0) {
                return stream;
            }
            thread::sleep(Duration::from_millis(10));
        }
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.root).unwrap();
    }
}

#[test]
fn pause_then_resume_requests_remaining_bytes_and_publishes_verified_file() {
    let fixture = Fixture::new();
    let dest = fixture.root.join(&fixture.entry.path);
    let mut downloads = Downloads::new(Changes::default());
    let first = fixture.start_partial(&mut downloads);
    assert!(
        downloads
            .start(fixture.root.clone(), vec![fixture.entry.clone()])
            .is_err()
    );
    downloads.pause();
    downloads.worker.take().unwrap().join().unwrap();
    drop(first);
    let paused = downloads.snapshot();
    assert!(paused.paused && !paused.active);
    assert!(!dest.exists());
    let offset = fs::metadata(fixture.part()).unwrap().len() as usize;
    assert!((1..=PREFIX).contains(&offset));

    downloads.resume().unwrap();
    let mut rest = fixture.request(&downloads, Some(offset));
    write!(
        rest,
        "HTTP/1.1 206 Partial Content\r\n\
        Content-Range: bytes {offset}-{PREFIX}/{}\r\n\
        Content-Length: {}\r\n\r\n",
        PREFIX + 1,
        PREFIX + 1 - offset
    )
    .unwrap();
    rest.write_all(&vec![0; PREFIX - offset]).unwrap();
    rest.write_all(b"X").unwrap();
    drop(rest);
    downloads.worker.take().unwrap().join().unwrap();
    let done = downloads.snapshot();
    assert!(!done.active && !done.paused && done.progress.is_none());
    assert_eq!(done.text, tr!("download.14", 1));
    assert_eq!(fs::read(&dest).unwrap(), [&[0; PREFIX][..], b"X"].concat());
    assert!(!fixture.part().exists());
    remove_model_entry(&fixture.root, &fixture.entry.path).unwrap();
    assert!(!dest.exists());
}

#[test]
fn closing_after_cancel_does_not_leave_partial_downloads() {
    let fixture = Fixture::new();
    let mut downloads = Downloads::new(Changes::default());
    let _stream = fixture.start_partial(&mut downloads);
    downloads.cancel();
    drop(downloads);
    assert!(!fixture.part().exists());
    assert!(!fixture.root.join(&fixture.entry.path).exists());
}

#[test]
fn retry_releases_download_lock_even_with_an_inherited_descriptor() {
    let fixture = Fixture::new();
    let staging = fixture.root.join(".metis-downloads");
    fs::create_dir(&staging).unwrap();
    let guard = crate::storage::FileLock::download(&staging).unwrap();
    // Simulate the descriptor held by a concurrent spawn between fork and exec.
    let inherited = guard.clone_handle();
    let retry = || crate::storage::FileLock::download(&staging);
    assert_eq!(retry().err(), Some(tr!("download.08").into()));
    drop(guard); // the failed transfer returns before the other process execs
    let next = retry().unwrap();
    drop(inherited);
    assert!(retry().is_err());
    drop(next);
    assert!(retry().is_ok());
}

#[test]
fn failed_download_never_publishes_and_can_be_retried() {
    let fixture = Fixture::new();
    let mut downloads = Downloads::new(Changes::default());
    let mut attempt = |body: &[u8]| {
        drop(fixture.respond(&mut downloads, body.len(), body));
        downloads.worker.take().unwrap().join().unwrap();
        let state = downloads.snapshot();
        assert!(!state.active && !state.paused && state.progress.is_none());
        assert!(!fixture.root.join(&fixture.entry.path).exists());
        state.text
    };
    // A complete but corrupt file must be discarded, not reused on retry.
    assert_eq!(
        attempt(&[0; PREFIX + 1]),
        tr!("download.13", fixture.entry.path.as_str())
    );
    assert!(!fixture.part().exists());
    assert_eq!(
        attempt(b"short"),
        tr!("download.11", fixture.part().display())
    );
    assert_eq!(fs::read(fixture.part()).unwrap(), b"short");
}

#[test]
fn active_cancel_cleans_only_this_jobs_part_and_resets_progress() {
    let fixture = Fixture::new();
    let mut downloads = Downloads::new(Changes::default());
    let _stream = fixture.start_partial(&mut downloads);
    let other = fixture.root.join(".metis-downloads/unrelated.part");
    fs::write(&other, b"keep").unwrap();
    downloads.cancel();
    downloads.worker.take().unwrap().join().unwrap();
    let state = downloads.snapshot();
    assert!(!state.active && !state.paused && state.progress.is_none());
    assert_eq!(state.text, tr!("download.cancelled"));
    assert!(downloads.resume().is_err());
    assert!(!fixture.part().exists());
    assert!(!fixture.root.join(&fixture.entry.path).exists());
    assert_eq!(fs::read(&other).unwrap(), b"keep");
}
