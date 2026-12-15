#[macro_use]
mod i18n;
mod backend;
mod board;
mod changes;
mod config;
mod download;
mod engine_session;
mod facefix;
mod json;
mod longclip;
mod media;
mod model;
mod production;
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
    let home = home.ok_or(tr!("main.09"))?;
    let state = state.ok_or(tr!("main.09"))?;
    let settings_path = state.join("settings.json");
    let (mut settings, loaded_settings) = match storage::read_json::<Settings>(&settings_path)? {
        Some(settings) => (settings, true),
        None => (defaults(&home, &state), false),
    };
    let legacy_models = state.join("models");
    if loaded_settings && settings.models == legacy_models {
        match config::migrate_legacy_models(&home, &state) {
            Ok(()) => {
                settings.models = config::models_dir(&home);
                if let Err(e) = storage::save_settings(&state, &settings) {
                    eprintln!("Metis H3 Studio: could not save migrated settings: {e}");
                }
            }
            Err(e) => eprintln!("Metis H3 Studio: could not migrate models: {e}"),
        }
    } else if !loaded_settings && let Err(e) = config::migrate_legacy_models(&home, &state) {
        eprintln!("Metis H3 Studio: could not migrate models: {e}");
    }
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
