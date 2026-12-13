mod advanced;
mod backend;
mod board;
mod download;
mod facefix;
mod longclip;
mod media;
mod production;
mod queue;
mod refmod;
mod repaint;
mod timed;
mod ui;
mod upscale;
use backend::Settings;
use serde::{Serialize, de::DeserializeOwned};
use std::{
    env,
    fs::{self, File},
    io::Write,
    path::{Path, PathBuf},
};
fn write_json<T: Serialize + ?Sized>(dir: &Path, name: &str, value: &T) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let tmp = dir.join(format!("{name}.new"));
    let mut f = File::create(&tmp).map_err(|e| e.to_string())?;
    serde_json::to_writer_pretty(&mut f, value).map_err(|e| e.to_string())?;
    f.write_all(b"\n")
        .and_then(|_| f.sync_all())
        .map_err(|e| e.to_string())?;
    fs::rename(tmp, dir.join(format!("{name}.json"))).map_err(|e| e.to_string())
}
fn read_json<T: DeserializeOwned>(p: &Path) -> Result<Option<T>, String> {
    match File::open(p) {
        Ok(f) => serde_json::from_reader(f)
            .map(Some)
            .map_err(|e| format!("无法读取 {}（原文件已保留）：{e}", p.display())),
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
    }
}
fn main() {
    if let Err(e) = start() {
        eprintln!("Metis H3 Studio: {e}");
        std::process::exit(1);
    }
}
fn start() -> Result<(), String> {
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
            .ok_or("缺少 profile")?;
        let root = PathBuf::from(args.next().ok_or("缺少模型目录")?);
        let source = if flag == Some("--install-production-weights") {
            if args.next().as_deref() != Some(std::ffi::OsStr::new("--accept-model-licenses")) {
                return Err(
                    "须先审阅权重许可并显式指定 --accept-model-licenses official|hf-mirror；未下载"
                        .into(),
                );
            }
            Some(
                args.next()
                    .and_then(|v| v.into_string().ok())
                    .ok_or("缺少下载来源")?,
            )
        } else {
            None
        };
        if args.next().is_some() {
            return Err("多余参数".into());
        }
        return production::run(&profile, &root, source.as_deref());
    }
    if flag == Some("--local-workflow") {
        let spec = PathBuf::from(args.next().ok_or("缺少工作流配置")?);
        let out = PathBuf::from(args.next().ok_or("缺少输出路径")?);
        return advanced::run(&spec, &out);
    }
    let home = env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or("HOME 未设置")?;
    let state = env::var_os("METIS_STUDIO_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join("Library/Application Support/Metis H3 Studio"));
    let settings: Settings =
        read_json(&state.join("settings.json"))?.unwrap_or_else(|| defaults(&home, &state));
    match env::args().nth(1).as_deref() {
        Some("--doctor") => {
            println!(
                "mmh3 基线 {MMH3_SHA}\n引擎: {} [{}]\n模型根目录: {}\n作品: {}",
                settings.engine.display(),
                if backend::executable(&settings.engine) {
                    "可执行"
                } else {
                    "缺失"
                },
                settings.models.display(),
                settings.outputs.display()
            );
            for t in ["ffmpeg", "ffprobe"] {
                println!(
                    "{t}: {}",
                    advanced::local_tool(t).map_or_else(|s| s, |p| p.display().to_string())
                )
            }
            for m in [backend::Mode::SeedVR2, backend::Mode::RelayVSR] {
                println!(
                    "{} 本地执行程序: {}",
                    m.name(),
                    upscale::built_helper(m).map_or_else(
                        || "未探测到；可在创作面板选择".into(),
                        |p| p.display().to_string()
                    )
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
                        "存在"
                    } else {
                        "未找到"
                    }
                );
            }
            Ok(())
        }
        Some("--help") => {
            println!(
                "metis-h3-studio [--doctor]\n--verify-production-weights h3|fasth3|swap|edit|all ROOT\n--install-production-weights h3|fasth3|swap|edit|all ROOT --accept-model-licenses official|hf-mirror\n无参数：打开工作台。--doctor：列出本机引擎和模型文件状态，不执行推理。"
            );
            Ok(())
        }
        Some(v) if !v.starts_with("-psn_") => Err(format!("不支持的参数 {v}")),
        _ => {
            ui::run(queue::Queue::open(state.clone())?, settings, state);
            Ok(())
        }
    }
}
