//! Wan 2.2 TI2V-5B through the external `mlx-video-ultra` Python runner.
//!
//! The studio does not bundle the Python runner or its weights. A request in the
//! `Wan22` family is handed to the configured Python interpreter's
//! `mlx_video.models.wan_2.generate` module, which writes a 24 fps MP4.
use crate::{
    backend,
    model::{Mode, ModelFamily, Request, Settings},
    timeline,
    tools::execute,
};
use std::{path::Path, process::Command};

pub const DEFAULT_STEPS: u32 = 40;
pub const MIN_FRAMES: u32 = 5;
pub const MAX_FRAMES: u32 = 1025;
pub const REQUIRED_WEIGHTS: [&str; 5] = [
    "config.json",
    "model.safetensors",
    "t5_encoder.safetensors",
    "vae.safetensors",
    "tokenizer/tokenizer.json",
];

/// Wan 2.2 video latents have temporal compression 4: valid frames are 4n+1.
pub fn snap_frames(frames: u32) -> u32 {
    let n = ((frames.max(MIN_FRAMES) - 1) as f64 / 4.0).round() as u32;
    (n * 4 + 1).clamp(MIN_FRAMES, MAX_FRAMES)
}

pub fn grid_ok(frames: u32) -> bool {
    (MIN_FRAMES..=MAX_FRAMES).contains(&frames) && (frames - 1).is_multiple_of(4)
}

pub fn validate(r: &Request) -> Result<(), String> {
    if r.family != ModelFamily::Wan22 {
        return Ok(());
    }
    if !matches!(r.mode, Mode::TextVideo | Mode::FirstLast) {
        return Err(tr!("wan.unsupported_mode").into());
    }
    if r.fast
        || (r.lora_enabled && r.lora.is_some())
        || !r.advanced.extra_loras.is_empty()
        || r.advanced.duration_seconds.is_some()
    {
        return Err(tr!("wan.unsupported_option").into());
    }
    if !timeline::parse(&r.prompt)?.is_empty() {
        return Err(tr!("wan.unsupported_option").into());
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
    if !ModelFamily::Wan22.allows_resolution(r.width, r.height) {
        return Err(tr!("wan.max_area").into());
    }
    if !(1..=200).contains(&r.steps) {
        return Err(tr!("backend.25").into());
    }
    if !grid_ok(r.frames) {
        return Err(tr!("wan.frames").into());
    }
    match r.mode {
        Mode::TextVideo => {
            if r.first.is_some() || r.last.is_some() {
                return Err(tr!("backend.29").into());
            }
        }
        Mode::FirstLast => {
            if r.last.is_some() {
                return Err(tr!("wan.last_frame_unsupported").into());
            }
            let Some(first) = r.first.as_ref() else {
                return Err(tr!("backend.28").into());
            };
            if backend::flag(first)? != "--reference" || !backend::file(first) {
                return Err(tr!("backend.30", first.display()));
            }
        }
        _ => return Err(tr!("wan.unsupported_mode").into()),
    }
    if !r.references.is_empty() {
        return Err(tr!("backend.32").into());
    }
    if r.advanced.negative_prompt.contains('\0') || r.advanced.negative_prompt.len() > 65536 {
        return Err(tr!("backend.23").into());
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
    if !backend::executable(&s.wan.engine) {
        return Err(tr!("wan.engine_missing").into());
    }
    if !s.wan.model.is_absolute() || !s.wan.model.is_dir() {
        return Err(tr!("wan.model_missing").into());
    }
    let missing = missing_weights(&s.wan.model);
    if !missing.is_empty() {
        let names = missing.join(tr!("common.list_separator"));
        return Err(tr!("wan.weights_missing", @names = names));
    }
    if let Some(first) = &r.first
        && !backend::file(first)
    {
        return Err(tr!("backend.30", first.display()));
    }
    Ok(())
}

/// Redirect the runner's hard-coded UMT5 tokenizer name to the downloaded local
/// tokenizer directory so offline (and mirror) installs work.
const RUNNER_SHIM: &str = r#"
import os, runpy, sys
try:
    from transformers import AutoTokenizer
    model_dir = None
    try:
        model_dir = sys.argv[sys.argv.index("--model-dir") + 1]
    except (ValueError, IndexError):
        pass
    local = os.path.join(model_dir or "", "tokenizer")
    if os.path.isdir(local):
        _from = AutoTokenizer.from_pretrained
        def _patched(name, *args, **kwargs):
            if name == "google/umt5-xxl":
                name = local
            return _from(name, *args, **kwargs)
        AutoTokenizer.from_pretrained = _patched
except Exception:
    pass
runpy.run_module("mlx_video.models.wan_2.generate", run_name="__main__")
"#;

pub fn command(s: &Settings, r: &Request, out: &Path) -> Result<Command, String> {
    validate(r)?;
    let mut c = Command::new(&s.wan.engine);
    c.args(["-c", RUNNER_SHIM])
        .arg("--model-dir")
        .arg(&s.wan.model)
        .arg("--prompt")
        .arg(&r.prompt)
        .arg("--width")
        .arg(r.width.to_string())
        .arg("--height")
        .arg(r.height.to_string())
        .arg("--num-frames")
        .arg(r.frames.to_string())
        .arg("--steps")
        .arg(r.steps.to_string())
        .arg("--seed")
        .arg(r.seed.to_string())
        .arg("--output-path")
        .arg(out);
    if let Some(first) = &r.first {
        c.arg("--image").arg(first);
    }
    if !r.advanced.negative_prompt.trim().is_empty() {
        c.arg("--negative-prompt")
            .arg(r.advanced.negative_prompt.trim());
    }
    c.env("PYTHONUNBUFFERED", "1");
    if s.hf_mirror {
        c.env("HF_ENDPOINT", "https://hf-mirror.com");
    }
    Ok(c)
}

pub fn run(s: &Settings, r: &Request, out: &Path) -> Result<(), String> {
    preflight(s, r)?;
    execute(&mut command(s, r, out)?, tr!("advanced.14"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, path::PathBuf};

    fn request() -> Request {
        Request {
            family: ModelFamily::Wan22,
            prompt: "a rainy street".into(),
            width: 832,
            height: 480,
            frames: 81,
            steps: DEFAULT_STEPS,
            ..Default::default()
        }
    }

    #[test]
    fn wan_grid_and_mode_constraints() {
        assert_eq!(snap_frames(81), 81);
        assert_eq!(snap_frames(82), 81);
        assert!(grid_ok(snap_frames(83)));
        assert!(grid_ok(121));
        assert!(!grid_ok(120));
        let mut r = request();
        assert!(validate(&r).is_ok());
        r.mode = Mode::Reference;
        assert!(validate(&r).is_err());
        let mut r = request();
        r.mode = Mode::FirstLast;
        r.first = Some(PathBuf::from("/missing.png"));
        assert!(validate(&r).is_err());
        r.last = Some(PathBuf::from("/missing.png"));
        assert!(validate(&r).is_err());
        let mut r = request();
        r.width = 1280;
        r.height = 720;
        assert!(validate(&r).is_err());
    }

    #[test]
    fn wan_command_maps_runtime_flags() {
        let dir = std::env::temp_dir().join(format!("metis-wan-cmd-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let first = dir.join("first.png");
        fs::write(&first, b"png").unwrap();
        let s = Settings {
            wan: crate::model::WanSettings {
                engine: PathBuf::from("/bin/echo"),
                model: dir.join("wan22"),
            },
            ..Default::default()
        };
        let mut r = request();
        r.advanced.negative_prompt = "blurry".into();
        let args: Vec<_> = command(&s, &r, Path::new("out.mp4"))
            .unwrap()
            .get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        assert!(args.windows(2).any(|p| p == ["--width", "832"]));
        assert!(args.windows(2).any(|p| p == ["--num-frames", "81"]));
        assert!(args.windows(2).any(|p| p == ["--steps", "40"]));
        assert!(
            args.windows(2)
                .any(|p| p == ["--negative-prompt", "blurry"])
        );
        r.mode = Mode::FirstLast;
        r.first = Some(first);
        let args: Vec<_> = command(&s, &r, Path::new("out.mp4"))
            .unwrap()
            .get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        assert!(
            args.windows(2)
                .any(|p| p == ["--image", &r.first.as_ref().unwrap().to_string_lossy()])
        );
        fs::remove_dir_all(dir).unwrap();
    }
}
