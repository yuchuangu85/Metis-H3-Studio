// Opt-in, pinned releases only. Never replace a pre-existing user weight.
use crate::backend::components;
use crate::changes::{Changes, MODELS};
pub use crate::model::catalog::{
    Entry, LtxModel, LtxModelKind, MlxModel, hunyuan_models, ltx_models, mlx_models, wan_models,
};
use crate::model::{Request, Settings};
use serde::Deserialize;
use std::{
    fs::{self, File},
    io::Read,
    path::{Component, Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicU8, Ordering},
    },
    thread,
    time::Duration,
};
pub fn catalog() -> Vec<Entry> {
    static CATALOG: OnceLock<Vec<Entry>> = OnceLock::new();
    CATALOG
        .get_or_init(|| {
            serde_json::from_str(include_str!("../assets/checkpoints.json"))
                .expect("checked-in catalog")
        })
        .clone()
}
#[derive(Clone, Deserialize, Debug)]
pub struct LoraModel {
    pub id: String,
    pub name: String,
    pub trigger: String,
    pub files: Vec<Entry>,
}
pub fn lora_models() -> Vec<LoraModel> {
    static MODELS: OnceLock<Vec<LoraModel>> = OnceLock::new();
    MODELS
        .get_or_init(|| {
            serde_json::from_str(include_str!("../assets/lora_models.json"))
                .expect("checked-in LoRA catalog")
        })
        .clone()
}
pub fn plan(root: &Path, r: &Request) -> Result<Vec<Entry>, String> {
    if !root.is_absolute() {
        return Err(tr!("download.01").into());
    }
    let s = Settings {
        models: root.into(),
        ..Default::default()
    };
    let all = catalog();
    let mut needs = vec![];
    for name in components(&s, r) {
        let p = root.join(name);
        if crate::backend::file(&p) {
            continue;
        }
        require_missing(&p)?;
        let entry = all
            .iter()
            .find(|e| e.path == name)
            .ok_or_else(|| tr!("download.02", @name = name))?;
        needs.push(entry.clone());
    }
    Ok(needs)
}
pub fn plan_path(root: &Path, path: &str) -> Result<Vec<Entry>, String> {
    if !root.is_absolute() {
        return Err(tr!("download.01").into());
    }
    let entry = catalog()
        .into_iter()
        .find(|entry| entry.path == path)
        .ok_or_else(|| tr!("download.02", @name = path))?;
    let p = root.join(&entry.path);
    if crate::backend::file(&p) {
        return Ok(vec![]);
    }
    require_missing(&p)?;
    Ok(vec![entry])
}
pub fn plan_model(root: &Path, model: &MlxModel) -> Result<Vec<Entry>, String> {
    plan_entries(root, &model.files)
}

pub fn plan_ltx_model(root: &Path, model: &LtxModel) -> Result<Vec<Entry>, String> {
    plan_entries(root, &model.files)
}

mod bundles;
pub use bundles::{ltx_model_for_entries, mlx_model_for_entries, resolve_ltx_pack};

pub fn plan_entries(root: &Path, files: &[Entry]) -> Result<Vec<Entry>, String> {
    if !root.is_absolute() {
        return Err(tr!("download.01").into());
    }
    let mut needs = vec![];
    for entry in files {
        let p = root.join(&entry.path);
        if crate::backend::file(&p) {
            continue;
        }
        require_missing(&p)?;
        needs.push(entry.clone());
    }
    Ok(needs)
}

fn model_path(root: &Path, relative: &str) -> Result<PathBuf, String> {
    let rel = Path::new(relative);
    if !root.is_absolute()
        || rel.is_absolute()
        || rel.components().next().is_none()
        || rel
            .components()
            .any(|part| !matches!(part, Component::Normal(_)))
    {
        return Err(tr!("download.01").into());
    }
    Ok(root.join(rel))
}

/// Delete a catalog file or model directory, refusing paths outside `root`.
pub fn remove_model_entry(root: &Path, relative: &str) -> Result<(), String> {
    remove_path(&model_path(root, relative)?)
}

/// Delete a concrete file or directory (already resolved by the caller).
pub fn remove_path(path: &Path) -> Result<(), String> {
    if !path.is_absolute() {
        return Err(tr!("download.01").into());
    }
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_dir() => fs::remove_dir_all(path).map_err(|e| e.to_string()),
        Ok(_) => fs::remove_file(path).map_err(|e| e.to_string()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}
fn require_missing(path: &Path) -> Result<(), String> {
    match fs::symlink_metadata(path) {
        Ok(m) if m.is_file() && m.len() == 0 => {
            Err(tr!("download.empty_destination", path.display()))
        }
        Ok(_) => Err(tr!("download.10", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}

fn resume_size(path: &Path, expected: u64) -> Result<u64, String> {
    match fs::symlink_metadata(path) {
        Ok(m) if m.is_file() && m.len() <= expected => Ok(m.len()),
        Ok(m) if m.is_file() => fs::remove_file(path).map(|()| 0).map_err(|e| e.to_string()),
        Ok(_) => Err(tr!("download.10", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(0),
        Err(e) => Err(e.to_string()),
    }
}
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Progress {
    pub path: String,
    pub downloaded: u64,
    pub total: u64,
}
#[derive(Debug, Default, Clone)]
pub struct Snapshot {
    pub active: bool,
    pub paused: bool,
    pub text: String,
    pub progress: Option<Progress>,
}
pub(crate) struct Update {
    pub(crate) text: String,
    pub(crate) progress: Option<Progress>,
}
pub struct Downloads {
    changes: Changes,
    view: Arc<Mutex<Snapshot>>,
    stop: Arc<AtomicU8>,
    job: Option<(PathBuf, Vec<Entry>)>,
    worker: Option<thread::JoinHandle<()>>,
    mirror: bool,
}
const STOP_NONE: u8 = 0;
const STOP_PAUSE: u8 = 1;
const STOP_CANCEL: u8 = 2;
impl Downloads {
    pub fn new(changes: Changes) -> Self {
        Self {
            changes,
            view: Default::default(),
            stop: Default::default(),
            job: None,
            worker: None,
            mirror: false,
        }
    }
    pub fn set_mirror(&mut self, mirror: bool) {
        self.mirror = mirror;
    }
    pub fn snapshot(&self) -> Snapshot {
        crate::storage::lock(&self.view).clone()
    }
    pub fn pause(&self) {
        let _ =
            self.stop
                .compare_exchange(STOP_NONE, STOP_PAUSE, Ordering::AcqRel, Ordering::Acquire);
    }
    pub fn resume(&mut self) -> Result<(), String> {
        if !self.snapshot().paused {
            return Err(tr!("download.03").into());
        }
        let Some((root, items)) = self.job.clone() else {
            return Err(tr!("download.03").into());
        };
        let missing: Vec<_> = items
            .into_iter()
            .filter(|entry| !crate::backend::file(&root.join(&entry.path)))
            .collect();
        self.start(root, missing)
    }
    pub fn cancel(&mut self) {
        let snapshot = self.snapshot();
        if snapshot.active {
            self.stop.store(STOP_CANCEL, Ordering::Release);
        } else if snapshot.paused {
            if let Some((root, items)) = self.job.take() {
                discard_parts(&root, &items);
            }
            *crate::storage::lock(&self.view) = Snapshot {
                active: false,
                paused: false,
                text: tr!("download.cancelled").into(),
                progress: None,
            };
            self.changes.mark(MODELS);
        }
    }
    pub fn start(&mut self, root: PathBuf, items: Vec<Entry>) -> Result<(), String> {
        if self.snapshot().active {
            return Err(tr!("download.03").into());
        }
        if items.is_empty() {
            return Err(tr!("download.04").into());
        }
        if let Some(h) = self.worker.take() {
            let _ = h.join();
        }
        self.stop.store(STOP_NONE, Ordering::Release);
        *crate::storage::lock(&self.view) = Snapshot {
            active: true,
            paused: false,
            text: tr!("download.05").into(),
            progress: items.first().map(|e| Progress {
                path: e.path.clone(),
                downloaded: 0,
                total: e.bytes,
            }),
        };
        self.job = Some((root.clone(), items.clone()));
        let stop = self.stop.clone();
        let view = self.view.clone();
        let changes = self.changes.clone();
        let mirror = self.mirror;
        changes.mark(MODELS);
        self.worker = Some(thread::spawn(move || {
            let update = |update: Update| {
                let mut view = crate::storage::lock(&view);
                if view.text != update.text || view.progress != update.progress {
                    view.text = update.text;
                    view.progress = update.progress;
                    drop(view);
                    changes.mark(MODELS);
                }
            };
            let result = transfer_with_mirror(&root, &items, &stop, &update, mirror);
            let failed = result.is_err();
            let stopped = stop.load(Ordering::Acquire);
            if failed && stopped == STOP_PAUSE {
                let mut view = crate::storage::lock(&view);
                view.active = false;
                view.paused = true;
                view.text = tr!("download.paused").into();
            } else if failed && stopped == STOP_CANCEL {
                discard_parts(&root, &items);
                *crate::storage::lock(&view) = Snapshot {
                    active: false,
                    paused: false,
                    text: tr!("download.cancelled").into(),
                    progress: None,
                };
            } else {
                *crate::storage::lock(&view) = Snapshot {
                    active: false,
                    paused: false,
                    text: result.unwrap_or_else(|e| e),
                    progress: None,
                };
            }
            changes.mark(MODELS);
        }));
        Ok(())
    }
}
impl Drop for Downloads {
    fn drop(&mut self) {
        if self.snapshot().active {
            self.pause(); // Never override a pending cancellation.
        }
        if let Some(h) = self.worker.take() {
            let _ = h.join();
        }
    }
}
fn discard_parts(root: &Path, items: &[Entry]) {
    let staging = root.join(".metis-downloads");
    for entry in items {
        let _ = fs::remove_file(staging.join(format!("{}.part", entry.sha256)));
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
    stop: &AtomicU8,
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
        if stop.load(Ordering::Acquire) != STOP_NONE {
            let _ = p.kill();
            let _ = p.wait();
            return Err(tr!("download.06").into());
        }
        match p.try_wait() {
            Ok(Some(status)) if status.success() => break,
            Ok(Some(rc)) => {
                return Err(tr!(
                    "download.07", @rc = rc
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
    stop: &AtomicU8,
    update: &impl Fn(Update),
) -> Result<String, String> {
    transfer_with_mirror(root, items, stop, update, false)
}
fn transfer_with_mirror(
    root: &Path,
    items: &[Entry],
    stop: &AtomicU8,
    update: &impl Fn(Update),
    mirror: bool,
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
    lock.try_lock().map_err(|_| tr!("download.08"))?;
    let part = |e: &Entry| staging.join(format!("{}.part", e.sha256));
    let mut need = 0u64;
    for e in items {
        require_missing(&root.join(&e.path))?;
    }
    for e in items {
        need = need.saturating_add(e.bytes - resume_size(&part(e), e.bytes)?);
    }
    if free_bytes(root).is_some_and(|free| free < need.saturating_add(1024 * 1024 * 1024)) {
        return Err(tr!("download.09", format!("{:.2}", need as f64 / 1e9)));
    }
    for (i, e) in items.iter().enumerate() {
        let p = part(e);
        let dest = root.join(&e.path);
        require_missing(&dest)?;
        fs::create_dir_all(dest.parent().unwrap()).map_err(io)?;
        let size = || p.metadata().map(|m| m.len()).unwrap_or(0);
        if size() < e.bytes {
            let mut cmd = Command::new("/usr/bin/curl");
            #[cfg(not(test))]
            let protocol = "=https";
            #[cfg(test)]
            let protocol = tests::lifecycle::loopback_only(&mut cmd, &e.url)?;
            cmd.args([
                "--fail",
                "--silent",
                "--show-error",
                "--location",
                "--proto",
                protocol,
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
            .arg(if mirror {
                mirror_url(&e.url)
            } else {
                e.url.clone()
            });
            run(
                cmd,
                stop,
                || {
                    update(Update {
                        text: format!(
                            "{}/{}  {}  {:.2} / {:.2} GB",
                            i + 1,
                            items.len(),
                            e.path,
                            size() as f64 / 1e9,
                            e.bytes as f64 / 1e9
                        ),
                        progress: Some(Progress {
                            path: e.path.clone(),
                            downloaded: size(),
                            total: e.bytes,
                        }),
                    })
                },
                false,
            )?;
        }
        if resume_size(&p, e.bytes)? != e.bytes {
            return Err(tr!("download.11", p.display()));
        }
        update(Update {
            text: tr!("download.12", e.path.as_str()),
            progress: Some(Progress {
                path: e.path.clone(),
                downloaded: e.bytes,
                total: e.bytes,
            }),
        });
        let mut hash = Command::new("/usr/bin/shasum");
        hash.args(["-a", "256"]).arg(&p);
        let output = run(hash, stop, || {}, true)?;
        if String::from_utf8_lossy(&output).split_whitespace().next() != Some(&e.sha256) {
            let _ = fs::remove_file(&p);
            return Err(tr!("download.13", e.path.as_str()));
        }
        fs::hard_link(&p, &dest).map_err(io)?;
        fs::remove_file(&p).map_err(io)?;
    }
    Ok(tr!("download.14", items.len()))
}
fn mirror_url(url: &str) -> String {
    url.strip_prefix("https://huggingface.co/")
        .map(|rest| format!("https://hf-mirror.com/{rest}"))
        .unwrap_or_else(|| url.to_string())
}
#[cfg(test)]
mod tests;
