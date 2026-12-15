#[macro_use]
mod i18n;
mod backend;
mod board;
mod changes;
mod download;
mod engine_session;
mod facefix;
mod longclip;
mod media;
mod model;
mod production;
mod queue;
mod refmod;
mod repaint;
mod runtime;
mod timed;
mod timeline;
mod tools;
mod ui;
mod upscale;
mod validation;
mod video;
use model::Settings;
use serde::{Serialize, de::DeserializeOwned};
use std::{
    env,
    fs::{self, File},
    io::Write,
    path::{Path, PathBuf},
    sync::{
        Mutex, MutexGuard,
        atomic::{AtomicU64, Ordering},
    },
};
/// Mutex access for shared state: a panic elsewhere must not wedge the app.
pub(crate) fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}
fn write_json<T: Serialize + ?Sized>(dir: &Path, name: &str, value: &T) -> Result<(), String> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    // Unique per writer so a leftover from a crashed write can never be reused.
    let tmp = dir.join(format!(
        ".{name}.{}.{}.new",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let result = (|| {
        let mut f = File::create(&tmp).map_err(|e| e.to_string())?;
        serde_json::to_writer_pretty(&mut f, value).map_err(|e| e.to_string())?;
        f.write_all(b"\n").map_err(|e| e.to_string())?;
        f.sync_all().map_err(|e| e.to_string())?;
        drop(f);
        fs::rename(&tmp, dir.join(format!("{name}.json"))).map_err(|e| e.to_string())
    })();
    if let Err(e) = result {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    // Make the rename itself durable across a power loss.
    File::open(dir)
        .and_then(|d| d.sync_all())
        .map_err(|e| e.to_string())
}
fn read_json<T: DeserializeOwned>(p: &Path) -> Result<Option<T>, String> {
    match File::open(p) {
        Ok(f) => serde_json::from_reader(f)
            .map(Some)
            .map_err(|e| tr!("main.01", @e = e, p.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}
fn save_settings(p: &Path, s: &Settings) -> Result<(), String> {
    write_json(p, "settings", s)
}
const MMH3_SHA: &str = "63594b5070ac7a83403418362c759aab006e207f";
fn defaults(home: &Path, state: &Path) -> Settings {
    let mut paths = vec![];
    if let Some(p) = env::var_os("METIS_MMH3") {
        paths.push(p.into());
    }
    if let Ok(bin) = env::current_exe()
        && let Some(parent) = bin.parent()
    {
        paths.push(parent.join("../Helpers/mmh3"));
    }
    paths.extend([
        state.join("bin/mmh3"),
        home.join(".cargo/bin/mmh3"),
        PathBuf::from("/opt/homebrew/bin/mmh3"),
    ]);
    if let Some(path) = env::var_os("PATH") {
        paths.extend(env::split_paths(&path).map(|p| p.join("mmh3")));
    }
    Settings {
        engine: paths
            .into_iter()
            .find(|p| backend::executable(p))
            .and_then(|p| p.canonicalize().ok())
            .unwrap_or_default(),
        models: env::var_os("MMH3_MODELS")
            .map(PathBuf::from)
            .unwrap_or_else(|| state.join("models")),
        outputs: home.join("Movies/Metis H3 Studio"),
        reuse_model: false,
    }
}
fn main() {
    if let Err(e) = start() {
        eprintln!("Metis H3 Studio: {e}");
        std::process::exit(1);
    }
}
fn start() -> Result<(), String> {
    let home = env::var_os("HOME").map(PathBuf::from);
    let state = env::var_os("METIS_STUDIO_HOME")
        .map(PathBuf::from)
        .or_else(|| {
            home.as_ref()
                .map(|h| h.join("Library/Application Support/Metis H3 Studio"))
        });
    i18n::init(state.as_deref());
    let mut args = env::args_os().skip(1);
    let action = args.next();
    let flag = action.as_deref().and_then(|v| v.to_str());
    if matches!(
        flag,
        Some("--verify-production-weights" | "--install-production-weights")
    ) {
        let profile = args
            .next()
            .and_then(|a| a.into_string().ok())
            .ok_or(tr!("main.02"))?;
        let root = PathBuf::from(args.next().ok_or(tr!("main.03"))?);
        let source = if flag == Some("--install-production-weights") {
            if args.next().as_deref() != Some(std::ffi::OsStr::new("--accept-model-licenses")) {
                return Err(tr!("main.04").into());
            }
            Some(
                args.next()
                    .and_then(|v| v.into_string().ok())
                    .ok_or(tr!("main.05"))?,
            )
        } else {
            None
        };
        if args.next().is_some() {
            return Err(tr!("main.06").into());
        }
        return production::run(&profile, &root, source.as_deref());
    }
    if flag == Some("--local-workflow") {
        let spec = PathBuf::from(args.next().ok_or(tr!("main.07"))?);
        let out = PathBuf::from(args.next().ok_or(tr!("main.08"))?);
        return runtime::run(&spec, &out);
    }
    let home = home.ok_or(tr!("main.09"))?;
    let state = state.ok_or(tr!("main.09"))?;
    let settings: Settings =
        read_json(&state.join("settings.json"))?.unwrap_or_else(|| defaults(&home, &state));
    match env::args().nth(1).as_deref() {
        Some("--doctor") => {
            lprintln!(
                "main.10", @MMH3_SHA = MMH3_SHA,
                settings.engine.display(),
                if backend::executable(&settings.engine) {
                    tr!("main.11")
                } else {
                    tr!("main.12")
                },
                settings.models.display(),
                settings.outputs.display()
            );
            for t in ["ffmpeg", "ffprobe"] {
                println!(
                    "{t}: {}",
                    tools::local_tool(t).map_or_else(|s| s, |p| p.display().to_string())
                )
            }
            for m in [model::Mode::SeedVR2, model::Mode::RelayVSR] {
                lprintln!(
                    "main.13",
                    m.name(),
                    upscale::built_helper(m)
                        .map_or_else(|| tr!("main.14").into(), |p| p.display().to_string())
                );
            }
            for p in [
                backend::FL,
                backend::VIGGLE,
                backend::VIGGLE_EDIT,
                backend::RF,
                backend::IM,
                backend::TE,
                backend::AV,
                backend::VV,
                backend::FV,
                backend::IV,
                backend::FAST,
            ] {
                println!(
                    "{}  {p}",
                    if backend::file(&settings.models.join(p)) {
                        tr!("main.15")
                    } else {
                        tr!("main.16")
                    }
                );
            }
            Ok(())
        }
        Some("--help") => {
            lprintln!("main.17");
            Ok(())
        }
        Some(v) if !v.starts_with("-psn_") => Err(tr!("main.18", @v = v)),
        _ => {
            ui::run(queue::Queue::open(state.clone())?, settings, state);
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn concurrent_json_writes_stay_atomic_and_clean() {
        let dir = std::env::temp_dir().join(format!("metis-json-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let workers: Vec<_> = (0..4)
            .map(|worker| {
                let dir = dir.clone();
                std::thread::spawn(move || {
                    for n in 0..25 {
                        write_json(&dir, "shared", &(worker * 1000 + n)).unwrap();
                    }
                })
            })
            .collect();
        for worker in workers {
            worker.join().unwrap();
        }
        let _: i32 = read_json(&dir.join("shared.json")).unwrap().unwrap();
        let leftovers = fs::read_dir(&dir)
            .unwrap()
            .filter_map(Result::ok)
            .filter(|entry| entry.file_name().to_string_lossy().ends_with(".new"))
            .count();
        assert_eq!(leftovers, 0);
        fs::remove_dir_all(dir).unwrap();
    }
}
