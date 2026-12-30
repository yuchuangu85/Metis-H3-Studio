//! Engine CLI command construction and shared media-file helpers.
use crate::model::{AttentionMode, Mode, Request, SamplerMode, Settings};
use std::{
    collections::HashMap,
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::Command,
    sync::{Mutex, OnceLock},
};
pub const FL: &str = "diffusion_models/minimax_h3_fl2va_pruned_int8_convrot.safetensors";
pub const VIGGLE_EDIT: &str = "diffusion_models/viggle_remake_edit_pruned_int8_convrot.safetensors";
pub const VIGGLE: &str = "diffusion_models/viggle_remake_swap_pruned_int8_convrot.safetensors";
pub const RF: &str = "diffusion_models/minimax_h3_ref2va_pruned_int8_convrot.safetensors";
pub const IM: &str = "diffusion_models/minimax_h3_image_pruned_int8_convrot.safetensors";
pub const TE: &str = "text_encoders/qwen3vl_32b_minimax_h3_int8_convrot.safetensors";
pub const AV: &str = "vae/minimax_h3_audio_vae_fp32.safetensors";
pub const IV: &str = "vae/minimax_h3_image_vae_fp16.safetensors";
pub const VV: &str = "vae/minimax_h3_video_vae_int8_convrot.safetensors";
pub const FV: &str = "vae/minimax_h3_video_vae_fp16.safetensors";
pub const FAST: &str = "patches/minimax_h3_fasth3_vsa_datafree_patch_rank64.safetensors";
pub const FAST_V2: &str =
    "diffusion_models/fastvideo_fasth3_8step_v2_pruned_int8_convrot.safetensors";
pub const PIH3_DWD: &str = "patches/pi_h3_1_5_4step_dwd_patch.safetensors";
pub const LATENT_UPSCALER: &str =
    "latent_upscale_models/minimax_h3_latent_upscaler_3d_conv_v1_fp16.safetensors";
pub const VEDA: &str = "veda/minimax_h3_t2va_veda_8nfe_600step_preview_fp8.safetensors";
pub fn image_output(r: &Request) -> bool {
    r.mode == Mode::Image
        || (r.mode.upscale() || r.mode == Mode::Repaint)
            && r.advanced
                .source
                .as_deref()
                .is_some_and(|p| flag(p) == Ok("--reference"))
}
pub fn extension(r: &Request) -> &'static str {
    if image_output(r) {
        return "png";
    }
    match r.mode {
        Mode::RefModBake => "safetensors",
        Mode::Image => "png",
        _ => "mp4",
    }
}
pub fn dit(m: Mode) -> &'static str {
    match m {
        Mode::Image => IM,
        Mode::ViggleSwap => VIGGLE,
        Mode::Reference | Mode::Replace | Mode::RefModVideo => RF,
        _ => FL,
    }
}
pub fn file(p: &Path) -> bool {
    p.metadata().is_ok_and(|m| m.is_file() && m.len() > 0)
}
pub fn weight_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}
pub fn executable(p: &Path) -> bool {
    p.is_absolute()
        && fs::metadata(p).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

/// Whether the configured mmh3 usage advertises an option. The pinned engine is
/// rebuilt with the Studio, but users may point at an older local build: probe once
/// per engine and cache the answer so new flags fail closed before a render starts.
pub fn engine_supports(engine: &Path, flag: &str) -> bool {
    static CACHE: OnceLock<Mutex<HashMap<(PathBuf, String), bool>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let key = (engine.to_path_buf(), flag.to_owned());
    if let Some(supported) = cache
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get(&key)
        .copied()
    {
        return supported;
    }
    let supported = Command::new(engine)
        .output()
        .map(|output| {
            String::from_utf8_lossy(&output.stdout).contains(flag)
                || String::from_utf8_lossy(&output.stderr).contains(flag)
        })
        .unwrap_or(false);
    cache
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .insert(key, supported);
    supported
}

/// Active adapters in application order: the primary slot first, then stacked
/// adapters. Scales at or below zero disable that adapter without changing slots.
pub fn active_loras(r: &Request) -> Vec<(PathBuf, f32)> {
    if !r.lora_enabled {
        return Vec::new();
    }
    let mut loras = Vec::new();
    if let Some(lora) = &r.lora {
        let scale = r.advanced.lora_scale.unwrap_or(1.0);
        if scale > 0.0 {
            loras.push((lora.clone(), scale));
        }
    }
    for (lora, scale) in &r.advanced.extra_loras {
        if *scale > 0.0 {
            loras.push((lora.clone(), *scale));
        }
    }
    loras
}
pub fn components(s: &Settings, r: &Request) -> Vec<&'static str> {
    if r.mode.upscale() {
        return vec![];
    }
    if r.mode == Mode::RefModBake {
        let sources = bake_sources(r);
        let mut files = vec![];
        if sources.is_empty()
            || sources
                .iter()
                .any(|p| flag(p).ok() != Some("--reference-audio"))
        {
            files.push(if !file(&s.models.join(VV)) && file(&s.models.join(FV)) {
                FV
            } else {
                VV
            })
        }
        if sources
            .iter()
            .any(|p| flag(p).ok() == Some("--reference-audio"))
        {
            files.push(AV)
        }
        return files;
    }
    let mut v = vec![
        if r.mode == Mode::Repaint && !r.references.is_empty() {
            RF
        } else if r.mode == Mode::ViggleSwap && r.advanced.viggle_edit {
            VIGGLE_EDIT
        } else if r.advanced.fasth3_v2 {
            FAST_V2
        } else {
            dit(r.mode)
        },
        TE,
    ];
    if r.mode == Mode::Image {
        v.push(IV)
    } else if r.advanced.pih3_dwd {
        v.push(AV);
        v.push(PIH3_DWD);
        return v;
    } else {
        v.extend([
            AV,
            if !file(&s.models.join(VV)) && file(&s.models.join(FV)) {
                FV
            } else {
                VV
            },
        ]);
    }
    if r.fast {
        v.push(FAST)
    } else if !r.advanced.fasth3_v2 && r.advanced.attention == AttentionMode::Veda {
        v.push(VEDA)
    }
    v
}
pub(crate) fn flag(p: &Path) -> Result<&'static str, String> {
    match p
        .extension()
        .and_then(|x| x.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "png" | "jpg" | "jpeg" => Ok("--reference"),
        "mp4" => Ok("--reference-video"),
        "wav" | "flac" | "mp3" | "aac" | "ogg" | "m4a" => Ok("--reference-audio"),
        _ => Err(tr!("backend.13", p.display())),
    }
}
pub fn bake_sources(r: &Request) -> Vec<&Path> {
    r.advanced
        .source
        .iter()
        .chain(&r.references)
        .map(|p| p.as_path())
        .collect()
}
/// Find an optional latent upscaler checkpoint under `models/latent_upscale_models/`.
pub fn latent_upscaler(models: &Path) -> Option<PathBuf> {
    let dir = models.join("latent_upscale_models");
    let mut files: Vec<PathBuf> = fs::read_dir(dir)
        .ok()?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| file(p) && p.extension().is_some_and(|e| e == "safetensors"))
        .collect();
    files.sort();
    files.into_iter().next()
}

/// Build a single engine invocation after the outer workflow has validated its inputs.
pub(crate) fn engine_command(s: &Settings, r: &Request, out: &Path) -> Result<Command, String> {
    let mut c = Command::new(&s.engine);
    if r.mode == Mode::RefModBake {
        c.arg("metis-refmod")
            .arg("--models")
            .arg(&s.models)
            .arg("--retention")
            .arg((f64::from(r.advanced.ref_strength) / 100.).to_string());
        for p in bake_sources(r) {
            c.arg("--reference").arg(p);
        }
        c.arg("--out").arg(out);
        return Ok(c);
    }
    c.arg(if r.mode == Mode::Image {
        "image"
    } else {
        "generate"
    })
    .arg("--models")
    .arg(&s.models)
    .arg("--dit")
    .arg(
        s.models
            .join(if r.mode == Mode::ViggleSwap && r.advanced.viggle_edit {
                VIGGLE_EDIT
            } else if r.advanced.fasth3_v2 {
                FAST_V2
            } else {
                dit(r.mode)
            }),
    )
    .arg("--prompt")
    .arg(&r.prompt)
    .arg("--out")
    .arg(out)
    .arg("--width")
    .arg(r.width.to_string())
    .arg("--height")
    .arg(r.height.to_string())
    .arg("--seed")
    .arg(r.seed.to_string());
    if r.mode != Mode::Image || r.steps != r.mode.default_steps() {
        c.arg("--steps").arg(r.steps.to_string());
    }
    if r.mode == Mode::Image {
        c.arg("--vae").arg(s.models.join(IV));
    } else {
        c.arg("--frames").arg(r.frames.to_string());
    }
    for (k, p) in [("--first-frame", &r.first), ("--last-frame", &r.last)] {
        if let Some(p) = p {
            c.arg(k).arg(p);
        }
    }
    let loras = active_loras(r);
    if loras.len() == 1 {
        c.arg("--lora")
            .arg(&loras[0].0)
            .arg("--lora-strength")
            .arg(loras[0].1.to_string());
    } else if loras.len() > 1 {
        let mut adapters = Vec::with_capacity(loras.len());
        for (path, scale) in loras {
            let path = path
                .to_str()
                .ok_or_else(|| "LoRA path is not valid UTF-8".to_owned())?;
            adapters.push((path.to_owned(), scale));
        }
        c.arg("--metis-loras")
            .arg(serde_json::to_string(&adapters).map_err(|e| e.to_string())?);
    }
    if r.mode == Mode::RefModVideo {
        for (p, n) in std::iter::once((
            r.advanced.source.as_ref().unwrap(),
            &r.advanced.ref_strength,
        ))
        .chain(r.advanced.extra_modules.iter().map(|(p, n)| (p, n)))
        {
            c.arg("--metis-refmod")
                .arg(p)
                .arg("--metis-refmod-percent")
                .arg(n.to_string());
        }
    }
    for p in &r.references {
        c.arg(flag(p)?).arg(p);
    }
    if r.mode == Mode::ViggleSwap {
        c.args([
            "--schedule",
            if r.advanced.viggle_edit {
                "metis-viggle-edit"
            } else {
                "metis-viggle-swap"
            },
            "--sampler",
            "euler",
        ]);
        if !r.advanced.pins.trim().is_empty() {
            c.arg("--metis-pins")
                .arg(&r.advanced.pins)
                .arg("--metis-keyframe-until")
                .arg((f64::from(r.advanced.keyframe_until) / 100.).to_string());
        }
    }
    if r.advanced.pih3_dwd {
        c.args(["--schedule", "pih3", "--sampler", "euler"])
            .arg("--dwd")
            .arg(s.models.join(PIH3_DWD));
        if r.advanced.attention == AttentionMode::Sol {
            c.args(["--attention", "sol", "--sparse-start", "0"]);
        }
    } else if r.advanced.fasth3_v2 {
        c.args([
            "--attention",
            "vsa",
            "--vsa-sparsity",
            "0.8",
            "--shift-video",
            "10",
            "--sampler",
            "euler",
        ]);
    } else {
        if r.mode.supports_renoise() && r.advanced.sampler == SamplerMode::Renoise {
            c.args(["--sampler", "renoise"]);
        }
        if r.fast {
            c.arg("--patch")
                .arg(s.models.join(FAST))
                .args(["--attention", "vsa"]);
        } else if r.advanced.attention == AttentionMode::Sol {
            c.args(["--attention", "sol"]);
            // Repaint can also arrive as TextVideo with a conditioning canvas.
            if r.advanced.sol_turbo
                && r.mode == Mode::TextVideo
                && r.advanced.source.is_none()
                && r.advanced.mask.is_none()
            {
                c.args(["--sparse-tau", "1.7"]);
            }
        } else if r.advanced.attention == AttentionMode::Veda {
            c.args(["--attention", "veda"]);
            let predictor = s.models.join(VEDA);
            if file(&predictor) {
                c.arg("--veda-predictor").arg(predictor);
            }
        }
    }
    if r.advanced.attention_int8 {
        c.args(["--attention-precision", "int8-fp16"]);
    }
    if !r.advanced.pih3_dwd && !r.advanced.fasth3_v2 && r.advanced.draft_steps > 0 {
        c.arg("--draft-steps")
            .arg(r.advanced.draft_steps.to_string());
        if let Some(upscaler) = latent_upscaler(&s.models)
            && latent_upscaler_supported()
        {
            c.arg("--latent-upscaler").arg(upscaler);
        }
    }
    Ok(c)
}

/// The neural latent upscaler uses the GPU matrix units introduced with M5.
/// Older Apple silicon (M1-M4) falls back to bilinear draft upsampling.
pub fn latent_upscaler_supported() -> bool {
    crate::tools::hardware().is_some_and(|hardware| hardware.supports_tensor_ops())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn engine_capability_probe_reads_usage_once() {
        let path =
            std::env::temp_dir().join(format!("metis-engine-probe-{}.sh", std::process::id()));
        std::fs::write(
            &path,
            "#!/bin/sh\necho '[--metis-loras JSON] [--metis-window-prompts JSON]'\n",
        )
        .unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert!(engine_supports(&path, "--metis-loras"));
        assert!(engine_supports(&path, "--metis-window-prompts"));
        assert!(!engine_supports(&path, "--not-a-real-flag"));
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn engine_command_passes_veda_renoise_and_latent_upscaler() {
        let root = std::env::temp_dir().join(format!("metis-p0-flags-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let veda = root.join(VEDA);
        let upscaler = root.join(LATENT_UPSCALER);
        fs::create_dir_all(veda.parent().unwrap()).unwrap();
        fs::create_dir_all(upscaler.parent().unwrap()).unwrap();
        fs::write(&veda, b"veda").unwrap();
        fs::write(&upscaler, b"upscaler").unwrap();

        let s = Settings {
            engine: PathBuf::from("/bin/echo"),
            models: root.clone(),
            ..Default::default()
        };
        let mut r = Request {
            prompt: "test".into(),
            ..Default::default()
        };
        r.advanced.attention = AttentionMode::Veda;
        r.advanced.sampler = SamplerMode::Renoise;
        r.advanced.draft_steps = 8;
        let args: Vec<_> = engine_command(&s, &r, Path::new("out.mp4"))
            .unwrap()
            .get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        assert!(args.windows(2).any(|w| w == ["--attention", "veda"]));
        assert!(
            args.windows(2)
                .any(|w| w[0] == "--veda-predictor" && w[1] == veda.to_string_lossy())
        );
        assert!(args.windows(2).any(|w| w == ["--sampler", "renoise"]));
        assert_eq!(
            args.windows(2)
                .any(|w| w[0] == "--latent-upscaler" && w[1] == upscaler.to_string_lossy()),
            latent_upscaler_supported()
        );
        assert!(components(&s, &r).contains(&VEDA));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn engine_command_for_pih3_dwd_skips_video_vae_and_passes_dwd() {
        let root = std::env::temp_dir().join(format!("metis-dwd-cmd-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let dwd = root.join(PIH3_DWD);
        fs::create_dir_all(dwd.parent().unwrap()).unwrap();
        fs::write(&dwd, b"dwd").unwrap();
        let s = Settings {
            engine: PathBuf::from("/bin/echo"),
            models: root.clone(),
            ..Default::default()
        };
        let mut r = Request {
            prompt: "test".into(),
            steps: 4,
            frames: 73,
            ..Default::default()
        };
        r.advanced.pih3_dwd = true;
        r.advanced.attention = AttentionMode::Sol;
        r.advanced.draft_steps = 2;
        let comps = components(&s, &r);
        assert!(comps.contains(&PIH3_DWD));
        assert!(!comps.contains(&VV) && !comps.contains(&FV));
        let args: Vec<_> = engine_command(&s, &r, Path::new("out.mp4"))
            .unwrap()
            .get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        assert!(args.windows(2).any(|w| w == ["--schedule", "pih3"]));
        assert!(args.windows(2).any(|w| w == ["--sampler", "euler"]));
        assert!(
            args.windows(2)
                .any(|w| w[0] == "--dwd" && w[1] == dwd.to_string_lossy())
        );
        assert!(args.windows(2).any(|w| w == ["--sparse-start", "0"]));
        assert!(!args.iter().any(|a| a == "--draft-steps"));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn engine_command_for_fasth3_v2_uses_vsa80_and_shift10() {
        let root = std::env::temp_dir().join(format!("metis-fasth3-v2-cmd-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let v2 = root.join(FAST_V2);
        fs::create_dir_all(v2.parent().unwrap()).unwrap();
        fs::write(&v2, b"v2").unwrap();
        let s = Settings {
            engine: PathBuf::from("/bin/echo"),
            models: root.clone(),
            ..Default::default()
        };
        let mut r = Request {
            prompt: "test".into(),
            steps: 8,
            frames: 121,
            ..Default::default()
        };
        r.advanced.fasth3_v2 = true;
        r.advanced.draft_steps = 4;
        let comps = components(&s, &r);
        assert!(comps.contains(&FAST_V2));
        assert!(!comps.contains(&FL));
        assert!(!comps.contains(&FAST));
        let args: Vec<_> = engine_command(&s, &r, Path::new("out.mp4"))
            .unwrap()
            .get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        assert!(
            args.windows(2)
                .any(|w| w[0] == "--dit" && w[1] == v2.to_string_lossy())
        );
        assert!(args.windows(2).any(|w| w == ["--attention", "vsa"]));
        assert!(args.windows(2).any(|w| w == ["--vsa-sparsity", "0.8"]));
        assert!(args.windows(2).any(|w| w == ["--shift-video", "10"]));
        assert!(args.windows(2).any(|w| w == ["--sampler", "euler"]));
        assert!(!args.iter().any(|a| a == "--draft-steps"));
        assert!(!args.iter().any(|a| a == "--patch"));
        fs::remove_dir_all(root).unwrap();
    }
}
