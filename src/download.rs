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

/// Return the LTX model bundle represented by a download batch, if any.
pub fn ltx_model_for_entries(entries: &[Entry]) -> Option<LtxModel> {
    ltx_models()
        .into_iter()
        .find(|model| entries_match_bundle(entries, &model.files))
}

fn entries_match_bundle(entries: &[Entry], files: &[Entry]) -> bool {
    !entries.is_empty()
        && entries.iter().all(|entry| {
            files.iter().any(|file| {
                file.path == entry.path && file.sha256 == entry.sha256 && file.bytes == entry.bytes
            })
        })
}

fn pack_entry<'a>(model: &'a LtxModel, name: &str) -> Option<&'a Entry> {
    model
        .files
        .iter()
        .find(|file| file.path.rsplit('/').next() == Some(name))
}

fn sha256_file(path: &Path) -> Option<String> {
    let output = Command::new("/usr/bin/shasum")
        .args(["-a", "256"])
        .arg(path)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    String::from_utf8_lossy(&output.stdout)
        .split_whitespace()
        .next()
        .map(str::to_owned)
}

/// Identify which LTX pack (Q4/Q8) a local directory holds. The transformer's
/// size is a cheap unique signal; tiny config checksums settle the rest only
/// when `verify_small` is set, so UI render passes never spawn `shasum`.
pub fn ltx_pack_for_dir(dir: &Path, verify_small: bool) -> Option<LtxModel> {
    let mut candidates: Vec<LtxModel> = ltx_models()
        .into_iter()
        .filter(|model| model.kind == LtxModelKind::Pack)
        .collect();
    if !dir.is_dir() {
        return None;
    }
    let transformer = "transformer-dev.safetensors";
    if let Ok(meta) = fs::metadata(dir.join(transformer))
        && meta.is_file()
    {
        candidates.retain(|pack| {
            pack_entry(pack, transformer).is_some_and(|entry| entry.bytes == meta.len())
        });
        if candidates.is_empty() {
            return None;
        }
        if candidates.len() == 1 {
            return candidates.into_iter().next();
        }
    }
    if verify_small {
        for name in ["quantize_config.json", "split_model.json"] {
            let path = dir.join(name);
            let Ok(meta) = fs::metadata(&path) else {
                continue;
            };
            if !meta.is_file() || meta.len() > (1 << 20) {
                continue;
            }
            let Some(hash) = sha256_file(&path) else {
                continue;
            };
            candidates
                .retain(|pack| pack_entry(pack, name).is_some_and(|entry| entry.sha256 == hash));
            if candidates.is_empty() {
                return None;
            }
            if candidates.len() == 1 {
                return candidates.into_iter().next();
            }
        }
    }
    if candidates.len() == 1 {
        return candidates.into_iter().next();
    }
    let name = dir.file_name()?.to_string_lossy().to_ascii_lowercase();
    for tag in ["q4", "q8"] {
        if !name.contains(tag) {
            continue;
        }
        let hinted: Vec<_> = candidates
            .iter()
            .filter(|pack| pack.id.to_ascii_lowercase().ends_with(&format!("-{tag}")))
            .cloned()
            .collect();
        if hinted.len() == 1 {
            return hinted.into_iter().next();
        }
    }
    None
}

/// Resolve the LTX pack for the configured model directory. Standard catalog
/// paths are known directly; a custom directory is identified by its contents
/// (never guessed as Q4 when ambiguous). An empty or brand-new directory
/// defaults to the recommended Q4 pack so the checklist can bootstrap it.
pub fn resolve_ltx_pack(models: &Path, selected: &Path, verify_small: bool) -> Option<LtxModel> {
    let packs: Vec<LtxModel> = ltx_models()
        .into_iter()
        .filter(|model| model.kind == LtxModelKind::Pack)
        .collect();
    if selected.as_os_str().is_empty() {
        return packs
            .iter()
            .find(|model| model.id == "ltx-2.3-mlx-q4")
            .cloned();
    }
    if let Some(pack) = packs
        .iter()
        .find(|model| selected == models.join("ltx").join(&model.id))
    {
        return Some(pack.clone());
    }
    if let Some(pack) = ltx_pack_for_dir(selected, verify_small) {
        return Some(pack);
    }
    let untouched = packs.iter().all(|pack| {
        pack.files.iter().all(|file| {
            file.path
                .rsplit('/')
                .next()
                .is_none_or(|name| !crate::backend::file(&selected.join(name)))
        })
    });
    if untouched {
        packs
            .iter()
            .find(|model| model.id == "ltx-2.3-mlx-q4")
            .cloned()
    } else {
        None
    }
}

/// Return the MLX model represented by a download batch, when the batch is an
/// exact model bundle. Notification downloads pass only entries, so the UI
/// uses this to recover the model directory after the transfer completes.
pub fn mlx_model_for_entries(entries: &[Entry]) -> Option<MlxModel> {
    mlx_models()
        .into_iter()
        .find(|model| entries_match_bundle(entries, &model.files))
}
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
            self.stop.store(STOP_PAUSE, Ordering::Release);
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
mod tests {
    use super::*;
    use crate::model::Mode;
    #[test]
    fn pinned_manifest_and_mode_bundles() {
        let entries = catalog();
        assert_eq!(entries.len(), 14);
        assert!(entries.iter().any(|e| e.path == crate::backend::FV));
        assert!(entries.iter().any(|e| e.path == crate::backend::FAST_V2));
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
        use std::{
            future::Future,
            task::{Context, Poll, Waker},
        };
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
        let c = AtomicU8::new(0);
        assert!(transfer(&root, &[e.clone()], &c, &|_| {}).is_err());
        assert!(!root.join(&e.path).exists());
        fs::write(&p, b"abc").unwrap();
        let changes = Changes::default();
        let mut downloads = Downloads::new(changes.clone());
        downloads.start(root.clone(), vec![e.clone()]).unwrap();
        downloads.worker.take().unwrap().join().unwrap();
        assert!(!downloads.snapshot().active);
        let mut cx = Context::from_waker(Waker::noop());
        assert_eq!(
            std::pin::pin!(changes.next()).poll(&mut cx),
            Poll::Ready(MODELS)
        );
        assert_eq!(fs::read(root.join(&e.path)).unwrap(), b"abc");
        e.url = "not used".into();
        assert!(transfer(&root, &[e], &c, &|_| {}).is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn plan_reports_empty_destination_without_removing_it() {
        let root = std::env::temp_dir().join(format!("metis-download-dest-{}", std::process::id()));
        let dest = root.join(crate::backend::FL);
        fs::create_dir_all(dest.parent().unwrap()).unwrap();
        fs::write(&dest, b"").unwrap();
        assert_eq!(
            plan(&root, &Request::default()).unwrap_err(),
            tr!("download.empty_destination", dest.display())
        );
        assert_eq!(fs::metadata(&dest).unwrap().len(), 0);
        let part = root.join("test.part");
        fs::write(&part, b"abcd").unwrap();
        assert_eq!(resume_size(&part, 3).unwrap(), 0);
        assert!(!part.exists());
        fs::write(&part, b"ab").unwrap();
        assert_eq!(resume_size(&part, 3).unwrap(), 2);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn single_weight_plan_uses_the_pinned_catalog() {
        let root =
            std::env::temp_dir().join(format!("metis-single-weight-plan-{}", std::process::id()));
        let items = plan_path(&root, crate::backend::FV).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].path, crate::backend::FV);
        assert_eq!(items[0].bytes, 5_207_808_496);
        assert!(plan_path(&root, "not-in-catalog.safetensors").is_err());
    }

    #[test]
    fn transfer_reports_progress_for_the_current_weight() {
        let root =
            std::env::temp_dir().join(format!("metis-download-progress-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let stage = root.join(".metis-downloads");
        fs::create_dir_all(&stage).unwrap();
        let e = Entry {
            path: "weights/sample-progress".into(),
            bytes: 3,
            sha256: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad".into(),
            url: String::new(),
        };
        fs::write(stage.join(format!("{}.part", e.sha256)), b"abc").unwrap();
        let updates = std::cell::RefCell::new(Vec::new());
        transfer(&root, std::slice::from_ref(&e), &AtomicU8::new(0), &|u| {
            if let Some(progress) = u.progress {
                updates.borrow_mut().push((u.text, progress));
            }
        })
        .unwrap();
        let updates = updates.into_inner();
        let (text, progress) = updates.last().unwrap();
        assert_eq!(
            *progress,
            Progress {
                path: e.path.clone(),
                downloaded: 3,
                total: 3,
            }
        );
        assert!(text.contains(&e.path));
        assert!(
            updates
                .iter()
                .all(|(_, p)| p.path == e.path && p.total == 3)
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn mlx_model_manifest_is_pinned_and_plannable() {
        let models = mlx_models();
        assert_eq!(models.len(), 4);
        assert_eq!(models[0].mode, crate::model::Mode::RelayVSR);
        for model in &models {
            assert_eq!(model.files.len(), 4);
            for file in &model.files {
                assert!(file.path.starts_with(&format!("mlx/{}/", model.id)));
                assert!(file.bytes > 0);
                assert_eq!(file.sha256.len(), 64);
                assert!(file.url.contains("/resolve/"));
                assert!(file.url.ends_with(file.path.rsplit("/").next().unwrap()));
            }
        }
        let root = std::env::temp_dir().join(format!("metis-mlx-plan-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let needs = plan_model(&root, &models[0]).unwrap();
        assert_eq!(needs.len(), 4);
        assert_eq!(needs[0].path, models[0].files[0].path);
    }

    #[test]
    fn identifies_complete_mlx_download_batches() {
        let model = mlx_models().into_iter().next().unwrap();
        assert_eq!(mlx_model_for_entries(&model.files).unwrap().id, model.id);
        assert_eq!(
            mlx_model_for_entries(&model.files[..model.files.len() - 1])
                .unwrap()
                .id,
            model.id
        );
        assert!(mlx_model_for_entries(&[]).is_none());
    }

    #[test]
    fn ltx_model_manifest_is_pinned_complete_and_plannable() {
        let models = ltx_models();
        assert_eq!(models.len(), 3);
        let packs: Vec<_> = models
            .iter()
            .filter(|m| m.kind == LtxModelKind::Pack)
            .collect();
        let encoders: Vec<_> = models
            .iter()
            .filter(|m| m.kind == LtxModelKind::TextEncoder)
            .collect();
        assert_eq!(packs.len(), 2);
        assert_eq!(encoders.len(), 1);
        for model in &models {
            assert!(!model.files.is_empty());
            for file in &model.files {
                assert!(file.path.starts_with(&format!("ltx/{}/", model.id)));
                assert!(file.bytes > 0);
                assert_eq!(file.sha256.len(), 64);
                assert!(file.url.starts_with("https://huggingface.co/"));
                assert!(file.url.contains("/resolve/"));
                assert!(file.url.ends_with(file.path.rsplit('/').next().unwrap()));
            }
            if model.kind == LtxModelKind::Pack {
                for required in crate::ltx::REQUIRED_WEIGHTS {
                    assert!(
                        model
                            .files
                            .iter()
                            .any(|file| file.path == format!("ltx/{}/{required}", model.id)),
                        "{} missing {required}",
                        model.id
                    );
                }
            }
        }
        let root = std::env::temp_dir().join(format!("metis-ltx-plan-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let needs = plan_ltx_model(&root, &models[0]).unwrap();
        assert_eq!(needs.len(), models[0].files.len());
        assert_eq!(
            ltx_model_for_entries(&models[0].files).unwrap().id,
            models[0].id
        );
        assert!(ltx_model_for_entries(&[]).is_none());
    }

    #[test]
    fn custom_ltx_pack_is_resolved_by_contents_not_q4_fallback() {
        let root = std::env::temp_dir().join(format!("metis-ltx-pack-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let models = root.join("models");
        fs::create_dir_all(&models).unwrap();

        let empty = root.join("fresh");
        fs::create_dir_all(&empty).unwrap();
        assert_eq!(
            resolve_ltx_pack(&models, &empty, false).unwrap().id,
            "ltx-2.3-mlx-q4"
        );
        assert_eq!(
            resolve_ltx_pack(&models, Path::new(""), false).unwrap().id,
            "ltx-2.3-mlx-q4"
        );
        let standard_q8 = models.join("ltx").join("ltx-2.3-mlx-q8");
        assert_eq!(
            resolve_ltx_pack(&models, &standard_q8, false).unwrap().id,
            "ltx-2.3-mlx-q8"
        );

        let custom_q8 = root.join("my-pack");
        fs::create_dir_all(&custom_q8).unwrap();
        File::create(custom_q8.join("transformer-dev.safetensors"))
            .unwrap()
            .set_len(20_597_189_549)
            .unwrap();
        assert_eq!(
            resolve_ltx_pack(&models, &custom_q8, false).unwrap().id,
            "ltx-2.3-mlx-q8"
        );

        let custom_q4 = root.join("q4-pack");
        fs::create_dir_all(&custom_q4).unwrap();
        File::create(custom_q4.join("transformer-dev.safetensors"))
            .unwrap()
            .set_len(11_322_002_285)
            .unwrap();
        assert_eq!(
            resolve_ltx_pack(&models, &custom_q4, false).unwrap().id,
            "ltx-2.3-mlx-q4"
        );

        let shared_only = root.join("shared");
        fs::create_dir_all(&shared_only).unwrap();
        File::create(shared_only.join("connector.safetensors"))
            .unwrap()
            .set_len(6_344_495_512)
            .unwrap();
        assert!(resolve_ltx_pack(&models, &shared_only, false).is_none());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn removing_model_entries_stays_inside_the_model_root() {
        let root = std::env::temp_dir().join(format!("metis-model-remove-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let models = root.join("models");
        fs::create_dir_all(models.join("ltx/pack")).unwrap();
        fs::write(models.join("file.bin"), b"x").unwrap();
        fs::write(models.join("ltx/pack/weight.bin"), b"x").unwrap();
        let outside = root.join("keep.txt");
        fs::write(&outside, b"x").unwrap();

        assert!(remove_model_entry(&models, "../keep.txt").is_err());
        assert!(remove_model_entry(&models, "/etc/passwd").is_err());
        remove_model_entry(&models, "file.bin").unwrap();
        assert!(!models.join("file.bin").exists());
        remove_model_entry(&models, "ltx/pack").unwrap();
        assert!(!models.join("ltx/pack").exists());
        remove_model_entry(&models, "missing.bin").unwrap();
        assert!(outside.exists());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn wan_and_hunyuan_manifests_are_pinned_complete_and_plannable() {
        let wan = wan_models();
        assert_eq!(wan.len(), 1);
        for file in &wan[0].files {
            assert!(file.path.starts_with("wan22/"));
            assert!(file.bytes > 0 && file.sha256.len() == 64);
            assert!(file.url.starts_with("https://huggingface.co/"));
            assert!(file.url.contains("/resolve/"));
        }
        for required in crate::wan::REQUIRED_WEIGHTS {
            assert!(
                wan[0]
                    .files
                    .iter()
                    .any(|file| file.path == format!("wan22/{required}"))
            );
        }
        let hy = hunyuan_models();
        assert_eq!(hy.len(), 1);
        for file in &hy[0].files {
            assert!(file.path.starts_with("hunyuan/"));
            assert!(file.bytes > 0 && file.sha256.len() == 64);
            assert!(file.url.starts_with("https://huggingface.co/"));
            assert!(file.url.contains("/resolve/"));
        }
        for required in crate::hunyuan::REQUIRED_WEIGHTS {
            assert!(
                hy[0]
                    .files
                    .iter()
                    .any(|file| file.path == format!("hunyuan/{required}"))
            );
        }
        let root = std::env::temp_dir().join(format!("metis-external-plan-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        assert_eq!(
            plan_ltx_model(&root, &wan[0]).unwrap().len(),
            wan[0].files.len()
        );
        assert_eq!(
            plan_ltx_model(&root, &hy[0]).unwrap().len(),
            hy[0].files.len()
        );
    }

    #[test]
    fn lora_manifest_is_pinned_and_plannable() {
        let models = lora_models();
        assert_eq!(models.len(), 1);
        assert_eq!(models[0].trigger, "r34l1sm");
        for model in &models {
            assert!(!model.files.is_empty());
            for file in &model.files {
                assert!(file.path.starts_with("loras/"));
                assert!(file.bytes > 0);
                assert_eq!(file.sha256.len(), 64);
                assert!(file.url.contains("/resolve/"));
                assert!(file.url.ends_with(file.path.rsplit('/').next().unwrap()));
            }
        }
        let root = std::env::temp_dir().join(format!("metis-lora-plan-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let needs = plan_entries(&root, &models[0].files).unwrap();
        assert_eq!(needs.len(), 1);
        assert_eq!(needs[0].path, models[0].files[0].path);
    }

    #[test]
    fn pause_keeps_partial_while_cancel_discards_it() {
        let root =
            std::env::temp_dir().join(format!("metis-download-pause-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let stage = root.join(".metis-downloads");
        fs::create_dir_all(&stage).unwrap();
        let entry = Entry {
            path: "weights/sample-pause".into(),
            bytes: 3,
            sha256: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad".into(),
            url: String::new(),
        };
        let part = stage.join(format!("{}.part", entry.sha256));
        fs::write(&part, b"ab").unwrap();
        let changes = Changes::default();
        let mut downloads = Downloads::new(changes);
        *crate::storage::lock(&downloads.view) = Snapshot {
            active: false,
            paused: true,
            text: tr!("download.paused").into(),
            progress: Some(Progress {
                path: entry.path.clone(),
                downloaded: 2,
                total: 3,
            }),
        };
        downloads.job = Some((root.clone(), vec![entry.clone()]));
        assert_eq!(downloads.stop.load(Ordering::Acquire), STOP_NONE);
        assert!(part.exists());
        downloads.cancel();
        assert!(!part.exists());
        assert!(!downloads.snapshot().paused);
        assert_eq!(downloads.snapshot().progress, None);
        assert!(downloads.resume().is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn mirror_url_rewrites_only_huggingface_origin() {
        assert_eq!(
            mirror_url("https://huggingface.co/org/repo/resolve/abc/file.safetensors"),
            "https://hf-mirror.com/org/repo/resolve/abc/file.safetensors"
        );
        assert_eq!(
            mirror_url("https://example.com/file"),
            "https://example.com/file"
        );
    }
}
