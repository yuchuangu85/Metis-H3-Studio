#[macro_use]
mod i18n;
mod backend;
mod board;
mod changes;
mod config;
mod download;
mod engine_session;
mod facefix;
mod hunyuan;
mod json;
mod longclip;
mod ltx;
mod media;
mod model;
mod production;
mod prompt_templates;
mod queue;
mod refmod;
mod repaint;
mod runtime;
mod storage;
mod timed;
mod timeline;
mod tools;
mod ui;
mod upscale;
mod validation;
mod video;
mod wan;
use config::{MMH3_SHA, defaults};
use model::Settings;
use std::{env, path::PathBuf};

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
    if flag == Some("--render-batch") {
        let batch = PathBuf::from(args.next().ok_or(tr!("main.07"))?);
        return runtime::run_batch(&batch);
    }
    if flag == Some("--help") {
        lprintln!("main.17");
        return Ok(());
    }
    let home = home.ok_or(tr!("main.09"))?;
    let state = state.ok_or(tr!("main.09"))?;
    match flag {
        Some("--doctor") => {
            let settings = storage::read_json::<Settings>(&state.join("settings.json"))?
                .unwrap_or_else(|| defaults(&home, &state));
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
            if let Some(h) = tools::hardware() {
                println!("Hardware: {}", h.label());
            }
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
        Some(v) if !v.starts_with("-psn_") => Err(tr!("main.18", @v = v)),
        None if action.is_some() => Err(tr!("main.18", @v = action.unwrap().to_string_lossy())),
        _ => {
            let (queue, settings, warning) = queue::Queue::open(state.clone(), &home)?;
            ui::run(queue, settings, state, warning);
            Ok(())
        }
    }
}
