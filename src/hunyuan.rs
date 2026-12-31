//! HunyuanVideo 1.5 480p through either the official `hunyuanvideo-1.5-mlx`
//! runner or the self-contained PocketAI Q8 MLX package.
//!
//! The studio does not bundle a Python runner or weights. Requests are routed
//! to the selected backend, which writes a 24 fps silent MP4 and sidecar files.
use crate::{
    backend,
    model::{HunyuanBackend, ModelFamily, Request, Settings},
    timeline,
    tools::execute,
};
use std::{
    path::{Path, PathBuf},
    process::Command,
};

pub const MIN_FRAMES: u32 = 5;
pub const MAX_FRAMES: u32 = 1025;
pub const VARIANT: &str = "480p_t2v_distilled";
pub const POCKETAI_REPO: &str = "PocketAiHub/HunyuanVideo-1.5-Distilled-MLX";
pub const POCKETAI_REVISION: &str = "v1.1.0-q8";
pub const POCKETAI_REQUIRED_DIRS: [&str; 3] = ["transformer", "text_encoder", "vae"];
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
    if !r.family.supports_mode(r.mode) {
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

pub use backend::installation::pocketai_executable;

pub fn active_engine(s: &Settings) -> PathBuf {
    backend::installation::active_engine(s, ModelFamily::HunyuanVideo15)
}

pub fn engine_ready(s: &Settings) -> bool {
    backend::installation::engine_ready(s, ModelFamily::HunyuanVideo15)
}

pub(crate) struct Installation {
    pub engine: bool,
    pub runner: bool,
    backend: HunyuanBackend,
    directory: bool,
    missing: Vec<&'static str>,
}

pub(crate) fn installation(s: &Settings) -> Installation {
    let h = &s.hunyuan;
    let (directory, missing) = match h.backend {
        HunyuanBackend::OfficialMlx => {
            let pack = backend::installation::Pack::scan(&h.model, &REQUIRED_WEIGHTS);
            (pack.directory, pack.missing())
        }
        HunyuanBackend::PocketAiQ8 => {
            let directory = backend::installation::model_dir(&h.pocketai_model);
            let missing = POCKETAI_REQUIRED_DIRS
                .into_iter()
                .filter(|name| {
                    !directory
                        || !std::fs::read_dir(h.pocketai_model.join(name))
                            .is_ok_and(|mut entries| entries.next().is_some())
                })
                .collect();
            (directory, missing)
        }
    };
    Installation {
        engine: engine_ready(s),
        runner: backend::file(&h.runner),
        backend: h.backend,
        directory,
        missing,
    }
}

impl Installation {
    pub fn model_ready(&self) -> bool {
        self.directory && self.missing.is_empty()
    }

    pub fn ready(&self) -> bool {
        self.engine
            && (self.backend == HunyuanBackend::PocketAiQ8 || self.runner)
            && self.model_ready()
    }
}

/// Localized labels for the incomplete part of the active Hunyuan backend.
pub fn missing_requirements(s: &Settings) -> Vec<&'static str> {
    let status = installation(s);
    let mut missing = Vec::new();
    match status.backend {
        HunyuanBackend::OfficialMlx => {
            if !status.engine {
                missing.push(tr!("hunyuan.engine_label"));
            }
            if !status.runner {
                missing.push(tr!("hunyuan.runner_label"));
            }
            if !status.model_ready() {
                missing.push(tr!("hunyuan.model_label"));
            }
        }
        HunyuanBackend::PocketAiQ8 => {
            if !status.directory {
                missing.push(tr!("hunyuan.pocketai_dir_label"));
            } else if !status.model_ready() {
                missing.push(tr!("hunyuan.pocketai_weights_label"));
            }
            if !status.engine {
                missing.push(tr!("hunyuan.pocketai_engine_label"));
            }
        }
    }
    missing
}

pub fn preflight(s: &Settings, r: &Request) -> Result<(), String> {
    validate(r)?;
    let status = installation(s);
    match status.backend {
        HunyuanBackend::OfficialMlx => {
            if !status.engine {
                return Err(tr!("hunyuan.engine_missing").into());
            }
            if !status.runner {
                return Err(tr!("hunyuan.runner_missing").into());
            }
            if !status.directory {
                return Err(tr!("hunyuan.model_missing").into());
            }
            if !status.model_ready() {
                let names = status.missing.join(tr!("common.list_separator"));
                return Err(tr!("hunyuan.weights_missing", @names = names));
            }
        }
        HunyuanBackend::PocketAiQ8 => {
            if !status.directory {
                return Err(tr!("hunyuan.pocketai_dir_missing").into());
            }
            if !status.engine {
                return Err(tr!("hunyuan.pocketai_runtime_missing").into());
            }
            if !status.model_ready() {
                let names = status.missing.join(tr!("common.list_separator"));
                return Err(tr!("hunyuan.pocketai_weights_missing", @names = names));
            }
        }
    }
    Ok(())
}

pub fn command(s: &Settings, r: &Request, out: &Path) -> Result<Command, String> {
    validate(r)?;
    match s.hunyuan.backend {
        HunyuanBackend::OfficialMlx => {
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
        HunyuanBackend::PocketAiQ8 => {
            let model = &s.hunyuan.pocketai_model;
            // PocketAI resolves its weights from the downloaded repository
            // directory. Keep the output path absolute after changing cwd.
            let out = if out.is_absolute() {
                out.to_path_buf()
            } else {
                std::env::current_dir()
                    .map(|cwd| cwd.join(out))
                    .unwrap_or_else(|_| out.to_path_buf())
            };
            let mut c = Command::new(pocketai_executable(model));
            c.current_dir(model)
                .arg(&r.prompt)
                .arg("--height")
                .arg(r.height.to_string())
                .arg("--width")
                .arg(r.width.to_string())
                .arg("--frames")
                .arg(r.frames.to_string())
                .arg("--steps")
                .arg(r.steps.to_string())
                .arg("--seed")
                .arg(r.seed.to_string())
                .arg("--output")
                .arg(out);
            c.env("PYTHONUNBUFFERED", "1");
            Ok(c)
        }
    }
}

pub fn run(s: &Settings, r: &Request, out: &Path) -> Result<(), String> {
    preflight(s, r)?;
    execute(&mut command(s, r, out)?, tr!("advanced.14"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Mode;
    use std::{fs, path::PathBuf};

    fn request() -> Request {
        Request {
            family: ModelFamily::HunyuanVideo15,
            prompt: "a rainy street".into(),
            width: 832,
            height: 480,
            frames: 121,
            steps: ModelFamily::HunyuanVideo15.default_steps(Mode::TextVideo),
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
        r.width = 848;
        r.height = 480;
        assert!(validate(&r).is_ok());
        r.width = 1280;
        r.height = 720;
        assert!(validate(&r).is_ok());
        r.width = 854;
        assert!(validate(&r).is_err());
        r.width = 832;
        r.mode = Mode::FirstLast;
        assert!(validate(&r).is_err());
        let mut r = request();
        r.advanced.negative_prompt = "blurry".into();
        let s = Settings {
            hunyuan: crate::model::HunyuanSettings {
                engine: PathBuf::from("/bin/echo"),
                runner: PathBuf::from("/tmp/generate.py"),
                model: PathBuf::from("/tmp/hunyuan"),
                ..Default::default()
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

    fn pocketai_settings(dir: &Path) -> Settings {
        Settings {
            hunyuan: crate::model::HunyuanSettings {
                backend: HunyuanBackend::PocketAiQ8,
                pocketai_model: dir.to_path_buf(),
                ..Default::default()
            },
            ..Default::default()
        }
    }

    #[test]
    fn legacy_hunyuan_settings_default_to_official_backend() {
        let settings: crate::model::HunyuanSettings = serde_json::from_str(
            r#"{"engine":"/bin/echo","runner":"/tmp/generate.py","model":"/tmp/hunyuan"}"#,
        )
        .unwrap();
        assert_eq!(settings.backend, HunyuanBackend::OfficialMlx);
        assert!(settings.pocketai_model.as_os_str().is_empty());
    }

    #[test]
    fn pocketai_command_uses_standalone_runtime_and_workdir() {
        let model = PathBuf::from("/tmp/pocketai-video-mlx");
        let mut r = request();
        r.advanced.negative_prompt = "legacy official-only option".into();
        r.seed = 123;
        let s = pocketai_settings(&model);
        let out = model.join("out.mp4");
        let c = command(&s, &r, &out).unwrap();
        assert_eq!(Path::new(c.get_program()), pocketai_executable(&model));
        assert_eq!(c.get_current_dir(), Some(model.as_path()));
        let args: Vec<_> = c
            .get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        assert_eq!(args[0], "a rainy street");
        for pair in [
            ["--height", "480"],
            ["--width", "832"],
            ["--frames", "121"],
            ["--steps", "50"],
            ["--seed", "123"],
            ["--output", out.to_str().unwrap()],
        ] {
            assert!(args.windows(2).any(|p| p == pair), "missing {pair:?}");
        }
        assert!(!args.iter().any(|a| a == "--models-dir" || a == "--variant"));
        assert!(!args.iter().any(|a| a == "--negative-prompt"));
    }

    #[test]
    fn pocketai_preflight_checks_runtime_and_weight_directories() {
        let root =
            std::env::temp_dir().join(format!("metis-pocketai-preflight-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        for dir in POCKETAI_REQUIRED_DIRS {
            fs::create_dir_all(root.join(dir)).unwrap();
            fs::write(root.join(dir).join("placeholder.bin"), b"weights").unwrap();
        }
        let bin = root.join(".venv/bin");
        fs::create_dir_all(&bin).unwrap();
        let exe = bin.join("pocketai-video");
        fs::write(&exe, b"#!/bin/sh\n").unwrap();
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&exe, fs::Permissions::from_mode(0o755)).unwrap();
        let s = pocketai_settings(&root);
        assert!(installation(&s).ready());
        assert!(preflight(&s, &request()).is_ok());
        fs::remove_dir_all(root.join("transformer")).unwrap();
        assert!(!installation(&s).ready());
        let error = preflight(&s, &request()).unwrap_err();
        assert!(error.contains("transformer"));
        fs::remove_dir_all(&root).unwrap();
    }
}
