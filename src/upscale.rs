//! Local file contract of the pinned MLX-Swift video runners (see docs).
use crate::{
    backend,
    model::{Mode, Request},
    tools::*,
};
use std::{path::Path, process::Command};
/// Developer builds keep each runner next to its own (incompatible) Metal resource bundles.
pub fn built_helper(mode: Mode) -> Option<std::path::PathBuf> {
    let (repo, exe) = match mode {
        Mode::SeedVR2 => ("mlx-seedvr2-swift", "seedvr2-package-smoke"),
        Mode::RelayVSR => ("mlx-relayvsr-swift", "relayvsr-smoke"),
        _ => return None,
    };
    let bin = std::env::current_exe().ok()?;
    if let Some(contents) = bin.parent().and_then(Path::parent) {
        let bundled = contents.join("Resources/engines").join(repo).join(exe);
        if contents.join("Info.plist").is_file() {
            return backend::executable(&bundled).then_some(bundled);
        }
    }
    bin.ancestors()
        .take(7)
        .filter(|p| p.join("scripts/build-mlx-helper.sh").is_file())
        .map(|p| {
            p.join(".build")
                .join(repo)
                .join(".build/out/Products/Release")
                .join(exe)
        })
        .find(|p| backend::executable(p))
}
fn required_weight_files(mode: Mode) -> &'static [&'static str] {
    if mode == Mode::SeedVR2 {
        &[
            "transformer.safetensors",
            "vae.safetensors",
            "pos_emb.safetensors",
            "config.json",
        ]
    } else {
        &[
            "generator_bf16.safetensors",
            "decoder_fp32.safetensors",
            "prompt_bf16.safetensors",
            "config.json",
        ]
    }
}
fn weight_choices(mode: Mode) -> String {
    let names: Vec<String> = crate::model::catalog::mlx_models()
        .into_iter()
        .filter(|model| model.mode == mode)
        .map(|model| model.name)
        .collect();
    if names.is_empty() {
        required_weight_files(mode).join(tr!("common.list_separator"))
    } else {
        names.join(tr!("common.list_separator"))
    }
}
/// Probe a SeedVR2 snapshot directory's `config.json` to detect whether it is
/// FP16 (`Some(true)`) or INT8 (`Some(false)`). Call off the UI thread.
pub fn detected_seedvr2_fp16(root: &Path) -> Option<bool> {
    let p = root.join("config.json");
    if p.metadata().ok()?.len() > 65536 {
        return None;
    }
    let cfg: serde_json::Value = serde_json::from_slice(&std::fs::read(p).ok()?).ok()?;
    if !matches!(
        cfg["variant"].as_str(),
        Some("seedvr2-3b" | "seedvr2-7b" | "seedvr2-7b-sharp")
    ) {
        return None;
    }
    let q = &cfg["quantization"];
    if q.is_null() && cfg["dtype"] == "float16" {
        Some(true)
    } else if q["bits"] == 8 && q["group_size"] == 64 {
        Some(false)
    } else {
        None
    }
}

pub fn check(r: &Request) -> Result<(), String> {
    if !matches!(r.advanced.scale, 2 | 4) {
        return Err(tr!("upscale.01").into());
    }
    if r.mode == Mode::RelayVSR && !(1..=63).contains(&r.advanced.relay_interval) {
        return Err(tr!("upscale.02").into());
    }
    let o = &r.advanced;
    if r.mode == Mode::RelayVSR && o.relay_detail > 100 {
        return Err(tr!("upscale.03").into());
    }
    if r.mode == Mode::SeedVR2
        && (!(1..=33).contains(&o.sr_window)
            || !(o.sr_window - 1).is_multiple_of(4)
            || !(64..=1024).contains(&o.tile_size)
            || !o.tile_size.is_multiple_of(16)
            || o.tile_overlap >= o.tile_size
            || !o.tile_overlap.is_multiple_of(16))
    {
        return Err(tr!("upscale.04").into());
    }
    let name = if r.mode == Mode::SeedVR2 {
        "seedvr2-package-smoke"
    } else {
        "relayvsr-smoke"
    };
    let files = required_weight_files(r.mode);
    let Some(helper) = r
        .advanced
        .helper
        .as_deref()
        .filter(|p| backend::executable(p) && p.file_name().is_some_and(|n| n == name))
    else {
        return Err(tr!("upscale.05", @name = name));
    };
    if std::fs::read_to_string(helper.with_extension("metis"))
        .ok()
        .as_deref()
        .map(str::trim)
        != Some("metis-mlx-2")
    {
        return Err(tr!("upscale.06").into());
    }
    let root = r
        .advanced
        .weights
        .as_deref()
        .filter(|p| p.is_absolute() && p.is_dir())
        .ok_or_else(|| {
            tr!(
                "upscale.07",
                @files = weight_choices(r.mode)
            )
        })?;
    for f in files {
        if !backend::file(&root.join(f)) {
            return Err(tr!("upscale.08", @f = f, r.mode.name()));
        }
    }
    if r.mode == Mode::SeedVR2 {
        let p = root.join("config.json");
        if p.metadata().map_err(|e| e.to_string())?.len() > 65536 {
            return Err(tr!("upscale.09").into());
        }
        let cfg: serde_json::Value =
            serde_json::from_slice(&std::fs::read(p).map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?;
        if !matches!(
            cfg["variant"].as_str(),
            Some("seedvr2-3b" | "seedvr2-7b" | "seedvr2-7b-sharp")
        ) {
            return Err(tr!("upscale.10").into());
        }
        let q = &cfg["quantization"];
        if if o.seed_fp16 {
            !q.is_null() || cfg["dtype"] != "float16"
        } else {
            q["bits"] != 8 || q["group_size"] != 64
        } {
            return Err(tr!("upscale.11").into());
        }
    }
    Ok(())
}

pub fn dimensions(r: &Request) -> Result<(u32, u32), String> {
    let p = source(r)?;
    let (w, h) = if backend::image_output(r) {
        crate::media::image_dimensions(p)?
    } else {
        probe(p)?.video()?.size()?
    };
    scaled_size(w, h, r.advanced.scale)
}
pub fn scaled_size(w: u32, h: u32, scale: u32) -> Result<(u32, u32), String> {
    w.checked_mul(scale)
        .zip(h.checked_mul(scale))
        .filter(|(w, h)| *w <= 16384 && *h <= 16384)
        .ok_or_else(|| tr!("upscale.12").into())
}
fn command(r: &Request, out: &Path) -> Result<Command, String> {
    check(r)?;
    let name = if r.mode == Mode::SeedVR2 {
        "seedvr2-package-smoke"
    } else {
        "relayvsr-smoke"
    };
    let helper = r
        .advanced
        .helper
        .as_deref()
        .ok_or_else(|| tr!("upscale.05", @name = name))?;
    let weights = r.advanced.weights.as_deref().ok_or_else(|| {
        tr!(
            "upscale.07",
            @files = weight_choices(r.mode)
        )
    })?;
    let mut c = Command::new(helper);
    match r.mode {
        Mode::SeedVR2 => {
            c.arg("--snapshot")
                .arg(weights)
                .arg(if backend::image_output(r) {
                    "--image"
                } else {
                    "--video"
                })
                .arg(source(r)?)
                .arg("--out")
                .arg(out)
                .args([
                    "--quant",
                    if r.advanced.seed_fp16 { "fp16" } else { "int8" },
                ]);
            if r.advanced.no_color_correct {
                c.arg("--no-color-correct");
            }
        }
        Mode::RelayVSR => {
            c.arg(if backend::image_output(r) {
                "image"
            } else {
                "engine"
            })
            .arg(source(r)?)
            .arg(out)
            .arg(weights);
        }
        _ => return Err(tr!("upscale.13").into()),
    }
    c.arg("--scale").arg(r.advanced.scale.to_string());
    if r.mode == Mode::RelayVSR {
        c.arg("--window")
            .arg((r.advanced.relay_interval + 1).to_string())
            .arg("--seed")
            .arg(r.seed.to_string());
    }
    if r.mode == Mode::RelayVSR {
        c.arg("--detail")
            .arg((f64::from(r.advanced.relay_detail) / 100.).to_string());
    } else {
        c.arg("--temporal-window")
            .arg(r.advanced.sr_window.to_string())
            .arg("--tile-size")
            .arg(r.advanced.tile_size.to_string())
            .arg("--tile-overlap")
            .arg(r.advanced.tile_overlap.to_string())
            .arg("--seed")
            .arg(r.seed.to_string());
    }
    c.env("TMPDIR", out.parent().unwrap_or_else(|| Path::new("/tmp")))
        .env("HF_HUB_OFFLINE", "1");
    Ok(c)
}
pub fn run(r: &Request, work: &Path, out: &Path) -> Result<(), String> {
    let src = source(r)?;
    let size = dimensions(r)?;
    if backend::image_output(r) {
        execute(&mut command(r, out)?, tr!("upscale.14"))?;
        if crate::media::image_dimensions(out)? != size {
            return Err(tr!("upscale.15").into());
        }
        return Ok(());
    }
    let input = probe(src)?;
    let original = input.video()?;
    let n = original.frames()?;
    let d = original.duration()?;
    let enhanced = work.join("enhanced.mp4");
    leprintln!("upscale.16", r.mode.name(), r.advanced.scale);
    execute(&mut command(r, &enhanced)?, tr!("upscale.17"))?;
    let mut c = ffmpeg()?;
    video_input(&mut c, &enhanced);
    video_input(&mut c, src);
    c.args([
        "-map",
        "0:v:0",
        "-map",
        "1:a:0?",
        "-c:v",
        "copy",
        "-c:a",
        "aac",
        "-b:a",
        "192k",
        "-movflags",
        "+faststart",
    ])
    .arg(out);
    execute(&mut c, tr!("upscale.18"))?;
    let m = probe(out)?;
    let v = m.video()?;
    if v.size()? != size
        || v.frames()? != n
        || (v.duration()? - d).abs() > 0.08
        || m.audio().is_some() != input.audio().is_some()
    {
        return Err(tr!("upscale.19").into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{check, detected_seedvr2_fp16};
    use crate::model::{Mode, Request};
    use std::{fs, os::unix::fs::PermissionsExt};

    #[test]
    fn detects_seedvr2_quantization_from_snapshot_config() {
        let dir = std::env::temp_dir().join(format!("metis-seed-quant-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("config.json"),
            r#"{"variant":"seedvr2-7b-sharp","dtype":"float16","quantization":null}"#,
        )
        .unwrap();
        assert_eq!(detected_seedvr2_fp16(&dir), Some(true));
        fs::write(
            dir.join("config.json"),
            r#"{"variant":"seedvr2-3b","dtype":"float16","quantization":{"bits":8,"group_size":64}}"#,
        )
        .unwrap();
        assert_eq!(detected_seedvr2_fp16(&dir), Some(false));
        fs::write(dir.join("config.json"), r#"{"variant":"other"}"#).unwrap();
        assert_eq!(detected_seedvr2_fp16(&dir), None);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn missing_mlx_weight_directory_lists_weight_choices() {
        let dir = std::env::temp_dir().join(format!("metis-upscale-check-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        for (mode, executable, files) in [
            (
                Mode::SeedVR2,
                "seedvr2-package-smoke",
                [
                    "transformer.safetensors",
                    "vae.safetensors",
                    "pos_emb.safetensors",
                    "config.json",
                ],
            ),
            (
                Mode::RelayVSR,
                "relayvsr-smoke",
                [
                    "generator_bf16.safetensors",
                    "decoder_fp32.safetensors",
                    "prompt_bf16.safetensors",
                    "config.json",
                ],
            ),
        ] {
            let helper = dir.join(executable);
            fs::write(&helper, b"#!/bin/sh\n").unwrap();
            fs::set_permissions(&helper, fs::Permissions::from_mode(0o755)).unwrap();
            fs::write(helper.with_extension("metis"), "metis-mlx-2").unwrap();
            let mut request = Request {
                mode,
                ..Request::default()
            };
            request.advanced.helper = Some(helper);
            let error = check(&request).unwrap_err();
            let names: Vec<_> = crate::model::catalog::mlx_models()
                .into_iter()
                .filter(|model| model.mode == mode)
                .map(|model| model.name)
                .collect();
            assert!(!names.is_empty());
            for name in &names {
                assert!(error.contains(name), "{error}");
            }
            for file in files {
                assert!(!error.contains(file), "{error}");
            }
        }
        fs::remove_dir_all(dir).unwrap();
    }
}
