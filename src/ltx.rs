//! LTX-Video (Lightricks LTX-2 family) through the external `ltx-2-mlx` MLX runner.
//!
//! The studio does not bundle the Python runner or its weights. A request in the
//! `LtxVideo` family is handed to the configured `ltx-2-mlx generate` command,
//! which writes a 24 fps MP4 with the model's jointly generated audio.
//! Only text-to-video and first/last-frame conditioning are wired up: they map
//! directly onto the runner's `--one-stage` pipeline.
use crate::{
    backend,
    model::{Mode, ModelFamily, Request, Settings},
    tools::execute,
};
use std::{path::Path, process::Command};

pub const DEFAULT_STEPS: u32 = 30;
pub const FRAME_RATE: u32 = 24;
pub const MIN_FRAMES: u32 = 9;
pub const MAX_FRAMES: u32 = 1025;
/// Files the one-stage pipeline reads from a local LTX-2.3 pack. The runner
/// itself performs the complete validation; these names only catch a clearly
/// incomplete/mistaken directory before a long generation starts.
pub const REQUIRED_WEIGHTS: [&str; 6] = [
    "transformer-dev.safetensors",
    "connector.safetensors",
    "vae_encoder.safetensors",
    "vae_decoder.safetensors",
    "audio_vae.safetensors",
    "vocoder.safetensors",
];

/// LTX-2.3 video latents have a temporal compression of 8, so valid pixel
/// frame counts are 8n+1 (9, 17, ..., 121, ..., 1025).
pub fn snap_frames(frames: u32) -> u32 {
    let n = ((frames.max(MIN_FRAMES) - 1) as f64 / 8.0).round() as u32;
    (n * 8 + 1).clamp(MIN_FRAMES, MAX_FRAMES)
}

/// Convert a duration to the nearest valid LTX frame count at 24 fps.
pub fn frames_for_seconds(seconds: u32) -> u32 {
    snap_frames(seconds.max(1).saturating_mul(FRAME_RATE))
}

pub fn grid_ok(frames: u32) -> bool {
    (MIN_FRAMES..=MAX_FRAMES).contains(&frames) && (frames - 1).is_multiple_of(8)
}

/// Full request validation for the LTX-Video family. H3 requests never reach
/// this function; `validation::validate` dispatches by model family.
pub fn validate(r: &Request) -> Result<(), String> {
    if r.family != ModelFamily::LtxVideo {
        return Ok(());
    }
    if !ModelFamily::LtxVideo.supports_mode(r.mode) {
        return Err(tr!("ltx.unsupported_mode").into());
    }
    if r.advanced.duration_seconds.is_some()
        || r.advanced.post_upscale.is_some()
        || r.fast
        || (r.lora_enabled && r.lora.is_some())
    {
        return Err(tr!("ltx.unsupported_option").into());
    }
    if r.prompt.trim().is_empty() || r.prompt.contains('\0') || r.prompt.len() > 65536 {
        return Err(tr!("backend.23").into());
    }
    if !(32..=8192).contains(&r.width)
        || !(32..=8192).contains(&r.height)
        || !r.width.is_multiple_of(32)
        || !r.height.is_multiple_of(32)
    {
        return Err(tr!("backend.24").into());
    }
    if !(1..=200).contains(&r.steps) {
        return Err(tr!("backend.25").into());
    }
    if !grid_ok(r.frames) {
        return Err(tr!("ltx.frames").into());
    }
    if r.mode == Mode::FirstLast && r.first.is_none() && r.last.is_none() {
        return Err(tr!("backend.28").into());
    }
    if r.mode != Mode::FirstLast && (r.first.is_some() || r.last.is_some()) {
        return Err(tr!("backend.29").into());
    }
    for p in [&r.first, &r.last].into_iter().flatten() {
        if backend::flag(p)? != "--reference" || !backend::file(p) {
            return Err(tr!("backend.30", p.display()));
        }
    }
    if !r.references.is_empty() {
        return Err(tr!("backend.32").into());
    }
    Ok(())
}

fn missing_weights(model: &Path) -> Vec<&'static str> {
    REQUIRED_WEIGHTS
        .into_iter()
        .filter(|name| !backend::file(&model.join(name)))
        .collect()
}

pub fn preflight(s: &Settings, r: &Request) -> Result<(), String> {
    validate(r)?;
    if !backend::executable(&s.ltx.engine) {
        return Err(tr!("ltx.engine_missing").into());
    }
    if !s.ltx.model.is_absolute() || !s.ltx.model.is_dir() {
        return Err(tr!("ltx.model_missing").into());
    }
    let missing = missing_weights(&s.ltx.model);
    if !missing.is_empty() {
        let names = missing.join(tr!("common.list_separator"));
        return Err(tr!("ltx.weights_missing", @names = names));
    }
    if !s.ltx.text_encoder.as_os_str().is_empty() && !s.ltx.text_encoder.is_dir() {
        return Err(tr!(
            "ltx.text_encoder_missing",
            s.ltx.text_encoder.display()
        ));
    }
    Ok(())
}

/// Build the synchronous `ltx-2-mlx generate` invocation for one request.
pub fn command(s: &Settings, r: &Request, out: &Path) -> Result<Command, String> {
    validate(r)?;
    let mut c = Command::new(&s.ltx.engine);
    c.arg("generate")
        .arg("--prompt")
        .arg(&r.prompt)
        .arg("--output")
        .arg(out)
        .arg("--model")
        .arg(&s.ltx.model)
        .arg("--width")
        .arg(r.width.to_string())
        .arg("--height")
        .arg(r.height.to_string())
        .arg("--frames")
        .arg(r.frames.to_string())
        .arg("--frame-rate")
        .arg(FRAME_RATE.to_string())
        .arg("--seed")
        .arg(r.seed.to_string())
        .arg("--one-stage")
        .arg("--steps")
        .arg(r.steps.to_string());
    if !s.ltx.text_encoder.as_os_str().is_empty() {
        c.arg("--gemma").arg(&s.ltx.text_encoder);
    }
    if r.mode == Mode::FirstLast {
        if let Some(p) = &r.first {
            c.arg("--image").arg(p).args(["0", "1.0", "guide"]);
        }
        if let Some(p) = &r.last {
            c.arg("--image").arg(p).args(["last", "1.0", "guide"]);
        }
    }
    c.env("PYTHONUNBUFFERED", "1");
    Ok(c)
}

pub fn run(s: &Settings, r: &Request, out: &Path) -> Result<(), String> {
    preflight(s, r)?;
    execute(&mut command(s, r, out)?, tr!("advanced.14"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, os::unix::fs::PermissionsExt, path::PathBuf};

    fn root(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("metis-ltx-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn request() -> Request {
        Request {
            family: ModelFamily::LtxVideo,
            prompt: "a rainy street".into(),
            width: 704,
            height: 480,
            frames: 121,
            steps: DEFAULT_STEPS,
            ..Default::default()
        }
    }

    fn settings(dir: &Path) -> Settings {
        let engine = dir.join("ltx-2-mlx");
        fs::write(&engine, b"#!/bin/sh\n").unwrap();
        fs::set_permissions(&engine, fs::Permissions::from_mode(0o755)).unwrap();
        let model = dir.join("pack");
        fs::create_dir_all(&model).unwrap();
        for name in REQUIRED_WEIGHTS {
            fs::write(model.join(name), b"x").unwrap();
        }
        Settings {
            ltx: crate::model::LtxSettings {
                engine,
                model,
                text_encoder: PathBuf::new(),
            },
            ..Default::default()
        }
    }

    #[test]
    fn frame_grid_round_trips_durations_and_manual_counts() {
        assert_eq!(frames_for_seconds(5), 121);
        assert_eq!(frames_for_seconds(1), 25);
        assert_eq!(snap_frames(97), 97);
        assert_eq!(snap_frames(120), 121);
        assert_eq!(snap_frames(1), 9);
        assert!(grid_ok(9));
        assert!(grid_ok(1025));
        assert!(!grid_ok(8));
        assert!(!grid_ok(120));
        assert!(!grid_ok(1026));
    }

    #[test]
    fn validate_enforces_ltx_only_grid_and_options() {
        let mut r = request();
        assert!(validate(&r).is_ok());
        r.frames = 120;
        assert!(validate(&r).is_err());
        r.frames = 121;
        for (mode, ok) in [
            (Mode::TextVideo, true),
            (Mode::FirstLast, false),
            (Mode::Reference, false),
            (Mode::Image, false),
            (Mode::ViggleSwap, false),
        ] {
            let mut r = request();
            r.mode = mode;
            if mode == Mode::FirstLast {
                r.first = Some("/missing.png".into());
            }
            assert_eq!(validate(&r).is_ok(), ok, "{mode:?}");
        }
        let mut r = request();
        r.fast = true;
        assert!(validate(&r).is_err());
        r.fast = false;
        r.lora = Some("adapter.safetensors".into());
        assert!(validate(&r).is_err());
        r.lora = None;
        r.advanced.duration_seconds = Some(5);
        assert!(validate(&r).is_err());
        r.advanced.duration_seconds = None;
        r.advanced.post_upscale = Some(Mode::RelayVSR);
        assert!(validate(&r).is_err());
    }

    #[test]
    fn first_last_images_become_ltx_image_anchors() {
        let dir = root("images");
        let first = dir.join("first.png");
        let last = dir.join("last.png");
        fs::write(&first, b"png").unwrap();
        fs::write(&last, b"png").unwrap();
        let mut r = request();
        r.mode = Mode::FirstLast;
        r.first = Some(first.clone());
        r.last = Some(last.clone());
        let args: Vec<_> = command(&settings(&dir), &r, Path::new("out.mp4"))
            .unwrap()
            .get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        assert_eq!(args[0], "generate");
        assert!(args.windows(2).any(|p| p == ["--frames", "121"]));
        assert!(args.windows(2).any(|p| p == ["--frame-rate", "24"]));
        assert!(args.iter().any(|a| a == "--one-stage"));
        assert!(args.windows(2).any(|p| p == ["--steps", "30"]));
        assert_eq!(args.iter().filter(|a| *a == "--image").count(), 2,);
        assert!(
            args.windows(4)
                .any(|p| { p[0] == "--image" && p[1] == first.to_string_lossy() && p[2] == "0" })
        );
        assert!(
            args.windows(4)
                .any(|p| { p[0] == "--image" && p[1] == last.to_string_lossy() && p[2] == "last" })
        );
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn preflight_reports_missing_engine_model_and_weights() {
        let dir = root("preflight");
        let mut s = settings(&dir);
        let r = request();
        assert!(preflight(&s, &r).is_ok());
        s.ltx.engine = dir.join("missing");
        assert!(preflight(&s, &r).unwrap_err().contains("ltx-2-mlx"));
        let mut s = settings(&dir);
        s.ltx.model = dir.join("none");
        assert!(preflight(&s, &r).is_err());
        let s = settings(&dir);
        fs::remove_file(s.ltx.model.join("vocoder.safetensors")).unwrap();
        let error = preflight(&s, &r).unwrap_err();
        assert!(error.contains("vocoder.safetensors"), "{error}");
        fs::remove_dir_all(dir).unwrap();
    }
}
