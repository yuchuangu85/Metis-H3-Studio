// Opt-in, pinned releases only. Never replace a pre-existing user weight.
use crate::backend::{Request, Settings, components};
use serde::Deserialize;
use std::{
    fs::{self, File},
    io::Read,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};
#[derive(Clone, Deserialize, Debug)]
pub struct Entry {
    pub path: String,
    pub bytes: u64,
    pub sha256: String,
    pub url: String,
}
pub fn catalog() -> Vec<Entry> {
    serde_json::from_str(include_str!("../assets/checkpoints.json")).expect("checked-in catalog")
}
pub fn plan(root: &Path, r: &Request) -> Result<Vec<Entry>, String> {
    if !root.is_absolute() {
        return Err("请选择绝对模型目录".into());
    }
    let s = Settings {
        models: root.into(),
        ..Default::default()
    };
    let all = catalog();
    let mut needs = vec![];
    for name in components(&s, r) {
        let p = root.join(name);
        if p.is_file() && p.metadata().is_ok_and(|m| m.len() > 0) {
            continue;
        }
        let entry = all
            .iter()
            .find(|e| e.path == name)
            .ok_or_else(|| format!("无下载清单：{name}"))?;
        needs.push(entry.clone());
    }
    Ok(needs)
}
#[derive(Default, Clone)]
struct View {
    active: bool,
    text: String,
}
#[derive(Default)]
pub struct Downloads {
    view: Arc<Mutex<View>>,
    cancel: Arc<AtomicBool>,
    worker: Option<thread::JoinHandle<()>>,
}
impl Downloads {
    pub fn snapshot(&self) -> (bool, String) {
        let v = self.view.lock().unwrap();
        (v.active, v.text.clone())
    }
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Release)
    }
    pub fn start(&mut self, root: PathBuf, items: Vec<Entry>) -> Result<(), String> {
        if self.snapshot().0 {
            return Err("已有下载任务".into());
        }
        if items.is_empty() {
            return Err("所需文件已存在（未重新校验外部文件）".into());
        }
        if let Some(h) = self.worker.take() {
            let _ = h.join();
        }
        self.cancel.store(false, Ordering::Release);
        *self.view.lock().unwrap() = View {
            active: true,
            text: "检查磁盘空间…".into(),
        };
        let cancel = self.cancel.clone();
        let view = self.view.clone();
        self.worker = Some(thread::spawn(move || {
            let update = |text: String| view.lock().unwrap().text = text;
            let result = transfer(&root, &items, &cancel, &update);
            *view.lock().unwrap() = View {
                active: false,
                text: result.unwrap_or_else(|e| e),
            };
        }));
        Ok(())
    }
}
impl Drop for Downloads {
    fn drop(&mut self) {
        self.cancel();
        if let Some(h) = self.worker.take() {
            let _ = h.join();
        }
    }
}
fn free_bytes(root: &Path) -> Option<u64> {
    let d = Command::new("/bin/df")
        .args(["-Pk"])
        .arg(root)
        .output()
        .ok()?;
    if !d.status.success() {
        return None;
    }
    String::from_utf8(d.stdout)
        .ok()?
        .lines()
        .last()?
        .split_whitespace()
        .nth(3)?
        .parse::<u64>()
        .ok()?
        .checked_mul(1024)
}
fn run(
    mut cmd: Command,
    cancel: &AtomicBool,
    tick: impl Fn(),
    capture: bool,
) -> Result<Vec<u8>, String> {
    cmd.stdin(Stdio::null())
        .stdout(if capture {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stderr(Stdio::null());
    let mut p = cmd.spawn().map_err(|e| e.to_string())?;
    loop {
        if cancel.load(Ordering::Acquire) {
            let _ = p.kill();
            let _ = p.wait();
            return Err("下载已取消；已接收数据可继续下载".into());
        }
        match p.try_wait() {
            Ok(Some(status)) if status.success() => break,
            Ok(Some(rc)) => {
                return Err(format!(
                    "下载或校验工具退出 {rc}。请检查网络、磁盘或选择已有权重。"
                ));
            }
            Err(e) => {
                let _ = p.kill();
                let _ = p.wait();
                return Err(e.to_string());
            }
            Ok(None) => {
                tick();
                thread::sleep(Duration::from_millis(250));
            }
        }
    }
    let mut out = vec![];
    if let Some(stdout) = p.stdout.take() {
        stdout
            .take(512)
            .read_to_end(&mut out)
            .map_err(|e| e.to_string())?;
    }
    Ok(out)
}
pub(crate) fn transfer(
    root: &Path,
    items: &[Entry],
    cancel: &AtomicBool,
    update: &impl Fn(String),
) -> Result<String, String> {
    let io = |e: std::io::Error| e.to_string();
    fs::create_dir_all(root).map_err(io)?;
    let staging = root.join(".metis-downloads");
    fs::create_dir_all(&staging).map_err(io)?;
    let lock = File::options()
        .write(true)
        .create(true)
        .truncate(false)
        .open(staging.join("active.lock"))
        .map_err(io)?;
    lock.try_lock().map_err(|_| "其他工作台正在下载到此目录")?;
    let part = |e: &Entry| staging.join(format!("{}.part", e.sha256));
    let need = items
        .iter()
        .map(|e| {
            e.bytes
                .saturating_sub(part(e).metadata().map(|m| m.len()).unwrap_or(0))
        })
        .sum::<u64>();
    if free_bytes(root).is_some_and(|free| free < need.saturating_add(1024 * 1024 * 1024)) {
        return Err(format!(
            "磁盘空间不足：还需 {:.2} GB 加 1 GiB 余量",
            need as f64 / 1e9
        ));
    }
    for (i, e) in items.iter().enumerate() {
        let p = part(e);
        let dest = root.join(&e.path);
        if dest.exists() {
            return Err(format!("为避免覆盖已有文件，已停止：{}", dest.display()));
        }
        fs::create_dir_all(dest.parent().unwrap()).map_err(io)?;
        let size = || p.metadata().map(|m| m.len()).unwrap_or(0);
        if size() < e.bytes {
            let mut cmd = Command::new("/usr/bin/curl");
            cmd.args([
                "--fail",
                "--silent",
                "--show-error",
                "--location",
                "--proto",
                "=https",
                "--proto-redir",
                "=https",
                "--connect-timeout",
                "12",
                "--speed-limit",
                "4096",
                "--speed-time",
                "45",
                "--retry",
                "1",
                "--continue-at",
                "-",
                "--output",
            ])
            .arg(&p)
            .arg(&e.url);
            run(
                cmd,
                cancel,
                || {
                    update(format!(
                        "{}/{}  {}  {:.2} / {:.2} GB",
                        i + 1,
                        items.len(),
                        e.path,
                        size() as f64 / 1e9,
                        e.bytes as f64 / 1e9
                    ))
                },
                false,
            )?;
        }
        if size() != e.bytes {
            return Err(format!("下载大小与清单不符：{}（未发布）", p.display()));
        }
        update(format!("校验 SHA-256：{}", e.path));
        let mut hash = Command::new("/usr/bin/shasum");
        hash.args(["-a", "256"]).arg(&p);
        let output = run(hash, cancel, || {}, true)?;
        if String::from_utf8_lossy(&output).split_whitespace().next() != Some(&e.sha256) {
            let _ = fs::remove_file(&p);
            return Err(format!(
                "{} 校验失败，已丢弃本次临时下载；未发布文件",
                e.path
            ));
        }
        fs::hard_link(&p, &dest).map_err(io)?;
        fs::remove_file(&p).map_err(io)?;
    }
    Ok(format!("已校验并安装 {} 个权重文件", items.len()))
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::Mode;
    #[test]
    fn pinned_manifest_and_mode_bundles() {
        let entries = catalog();
        assert_eq!(entries.len(), 10);
        for e in entries {
            assert!(
                e.bytes > 0
                    && e.sha256.len() == 64
                    && e.url.starts_with("https://huggingface.co/")
                    && e.url.rsplit('/').next() == e.path.rsplit('/').next()
            );
            assert!(!e.path.contains(".."));
        }
        let root = std::env::temp_dir().join("metis-manifest-test-unused");
        assert_eq!(
            plan(
                &root,
                &Request {
                    mode: Mode::TextVideo,
                    fast: false,
                    ..Default::default()
                }
            )
            .unwrap()
            .len(),
            4
        );
        assert_eq!(
            plan(
                &root,
                &Request {
                    mode: Mode::FirstLast,
                    fast: true,
                    ..Default::default()
                }
            )
            .unwrap()
            .len(),
            5
        );
        assert_eq!(
            plan(
                &root,
                &Request {
                    mode: Mode::Image,
                    fast: false,
                    ..Default::default()
                }
            )
            .unwrap()
            .len(),
            3
        );
    }
    #[test]
    fn publish_only_matching_checksum_offline() {
        let root = std::env::temp_dir().join(format!("metis-download-test-{}", std::process::id()));
        let stage = root.join(".metis-downloads");
        fs::create_dir_all(&stage).unwrap();
        let mut e = Entry {
            path: "weights/sample".into(),
            bytes: 3,
            sha256: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad".into(),
            url: String::new(),
        };
        let p = stage.join(format!("{}.part", e.sha256));
        fs::write(&p, b"bad").unwrap();
        let c = AtomicBool::new(false);
        assert!(transfer(&root, &[e.clone()], &c, &|_| {}).is_err());
        assert!(!root.join(&e.path).exists());
        fs::write(&p, b"abc").unwrap();
        assert!(transfer(&root, &[e.clone()], &c, &|_| {}).is_ok());
        assert_eq!(fs::read(root.join(&e.path)).unwrap(), b"abc");
        e.url = "not used".into();
        assert!(transfer(&root, &[e], &c, &|_| {}).is_err());
        fs::remove_dir_all(root).unwrap();
    }
}
