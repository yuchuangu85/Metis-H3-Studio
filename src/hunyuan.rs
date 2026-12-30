//! HunyuanVideo 1.5 480p through the external `hunyuanvideo-1.5-mlx` runner.
//!
//! The studio does not bundle the Python runner or its weights. A request in the
//! `HunyuanVideo15` family is handed to the configured `generate.py`, which
//! writes a 24 fps MP4 (silent) and its sidecar files.
use crate::{
    backend,
    model::{Mode, ModelFamily, Request, Settings},
    timeline,
    tools::execute,
};
use std::{path::Path, process::Command};

pub const DEFAULT_STEPS: u32 = 50;
pub const MIN_FRAMES: u32 = 5;
pub const MAX_FRAMES: u32 = 1025;
pub const VARIANT: &str = "480p_t2v_distilled";
pub const REQUIRED_WEIGHTS: [&str; 9] = [
    "shared/model_index.json",
    "shared/text_encoder/config.json",
    "shared/text_encoder/model.safetensors.index.json",
    "shared/text_encoder_2/config.json",
    "shared/vae/config.json",
    "480p_t2v_distilled/model_index.json",
    "480p_t2v_distilled/transformer/config.json",
    "480p_t2v_distilled/transformer/diffusion_pytorch_model.safetensors.index.json",
    "480p_t2v_distilled/scheduler/scheduler_config.json",
];

pub fn snap_frames(frames: u32) -> u32 {
    let n = ((frames.max(MIN_FRAMES) - 1) as f64 / 4.0).round() as u32;
    (n * 4 + 1).clamp(MIN_FRAMES, MAX_FRAMES)
}

pub fn grid_ok(frames: u32) -> bool {
    (MIN_FRAMES..=MAX_FRAMES).contains(&frames) && (frames - 1).is_multiple_of(4)
}

pub fn validate(r: &Request) -> Result<(), String> {
    if r.family != ModelFamily::HunyuanVideo15 {
        return Ok(());
    }
    if r.mode != Mode::TextVideo {
        return Err(tr!("hunyuan.unsupported_mode").into());
    }
    if r.fast
        || (r.lora_enabled && r.lora.is_some())
        || !r.advanced.extra_loras.is_empty()
        || r.advanced.duration_seconds.is_some()
    {
        return Err(tr!("hunyuan.unsupported_option").into());
    }
    if !timeline::parse(&r.prompt)?.is_empty() {
        return Err(tr!("hunyuan.unsupported_option").into());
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
    if !ModelFamily::HunyuanVideo15.allows_resolution(r.width, r.height) {
        return Err(tr!("hunyuan.max_resolution").into());
    }
    if !(1..=200).contains(&r.steps) {
        return Err(tr!("backend.25").into());
    }
    if !grid_ok(r.frames) {
        return Err(tr!("hunyuan.frames").into());
    }
    if r.first.is_some() || r.last.is_some() {
        return Err(tr!("backend.29").into());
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
    if !backend::executable(&s.hunyuan.engine) {
        return Err(tr!("hunyuan.engine_missing").into());
    }
    if !backend::file(&s.hunyuan.runner) {
        return Err(tr!("hunyuan.runner_missing").into());
    }
    if !s.hunyuan.model.is_absolute() || !s.hunyuan.model.is_dir() {
        return Err(tr!("hunyuan.model_missing").into());
    }
    let missing = missing_weights(&s.hunyuan.model);
    if !missing.is_empty() {
        let names = missing.join(tr!("common.list_separator"));
        return Err(tr!("hunyuan.weights_missing", @names = names));
    }
    Ok(())
}

pub fn command(s: &Settings, r: &Request, out: &Path) -> Result<Command, String> {
    validate(r)?;
    let mut c = Command::new(&s.hunyuan.engine);
    c.arg(&s.hunyuan.runner)
        .arg("--models-dir")
        .arg(&s.hunyuan.model)
        .arg("--variant")
        .arg(VARIANT)
        .arg("--prompt")
        .arg(&r.prompt)
        .arg("--frames")
        .arg(r.frames.to_string())
        .arg("--width")
        .arg(r.width.to_string())
        .arg("--height")
        .arg(r.height.to_string())
        .arg("--steps")
        .arg(r.steps.to_string())
        .arg("--seed")
        .arg(r.seed.to_string())
        .arg("--out")
        .arg(out);
    if !r.advanced.negative_prompt.trim().is_empty() {
        c.arg("--negative-prompt")
            .arg(r.advanced.negative_prompt.trim());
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
    use std::path::PathBuf;

    fn request() -> Request {
        Request {
            family: ModelFamily::HunyuanVideo15,
            prompt: "a rainy street".into(),
            width: 832,
            height: 480,
            frames: 121,
            steps: DEFAULT_STEPS,
            ..Default::default()
        }
    }

    #[test]
    fn hunyuan_validation_and_command_flags() {
        assert_eq!(snap_frames(121), 121);
        assert!(grid_ok(121));
        assert!(!grid_ok(120));
        let mut r = request();
        assert!(validate(&r).is_ok());
        r.mode = Mode::FirstLast;
        assert!(validate(&r).is_err());
        let mut r = request();
        r.advanced.negative_prompt = "blurry".into();
        let s = Settings {
            hunyuan: crate::model::HunyuanSettings {
                engine: PathBuf::from("/bin/echo"),
                runner: PathBuf::from("/tmp/generate.py"),
                model: PathBuf::from("/tmp/hunyuan"),
            },
            ..Default::default()
        };
        let args: Vec<_> = command(&s, &r, Path::new("out.mp4"))
            .unwrap()
            .get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        assert!(
            args.windows(2)
                .any(|p| p == ["--variant", "480p_t2v_distilled"])
        );
        assert!(args.windows(2).any(|p| p == ["--frames", "121"]));
        assert!(args.windows(2).any(|p| p == ["--steps", "50"]));
        assert!(
            args.windows(2)
                .any(|p| p == ["--negative-prompt", "blurry"])
        );
        assert!(args.windows(2).any(|p| p == ["--out", "out.mp4"]));
    }
}
