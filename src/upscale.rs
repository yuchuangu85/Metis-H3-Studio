//! Local file contract of the pinned MLX-Swift video runners (see docs).
use crate::{
    advanced::*,
    backend::{self, Mode, Request},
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
pub fn check(r: &Request) -> Result<(), String> {
    if !matches!(r.advanced.scale, 2 | 4) {
        return Err("MLX 超分只支持 2× 或 4×".into());
    }
    if r.mode == Mode::RelayVSR && !(1..=63).contains(&r.advanced.relay_interval) {
        return Err("RelayVSR 关键帧间隔需为 1–63".into());
    }
    let o = &r.advanced;
    if r.mode == Mode::RelayVSR && o.relay_detail > 100 {
        return Err("RelayVSR 细节强度需为 0–100%".into());
    }
    if r.mode == Mode::SeedVR2
        && (!(1..=33).contains(&o.sr_window)
            || !(o.sr_window - 1).is_multiple_of(4)
            || !(64..=1024).contains(&o.tile_size)
            || !o.tile_size.is_multiple_of(16)
            || o.tile_overlap >= o.tile_size
            || !o.tile_overlap.is_multiple_of(16))
    {
        return Err("SeedVR2 时窗须为 4k+1；图块须按 16 像素对齐且大于重叠".into());
    }
    let (name, files): (&str, &[&str]) = if r.mode == Mode::SeedVR2 {
        (
            "seedvr2-package-smoke",
            &[
                "transformer.safetensors",
                "vae.safetensors",
                "pos_emb.safetensors",
                "config.json",
            ],
        )
    } else {
        (
            "relayvsr-smoke",
            &[
                "generator_bf16.safetensors",
                "decoder_fp32.safetensors",
                "prompt_bf16.safetensors",
                "config.json",
            ],
        )
    };
    if r.advanced
        .helper
        .as_deref()
        .is_none_or(|p| !backend::executable(p) || p.file_name().is_none_or(|n| n != name))
    {
        return Err(format!("请选择本地构建的 {name} 可执行文件"));
    }
    let helper = r.advanced.helper.as_ref().unwrap();
    if std::fs::read_to_string(helper.with_extension("metis"))
        .ok()
        .as_deref()
        .map(str::trim)
        != Some("metis-mlx-2")
    {
        return Err("需要 Metis 扩展版 MLX 执行器，避免原版静默忽略参数".into());
    }
    let root = r
        .advanced
        .weights
        .as_deref()
        .filter(|p| p.is_absolute() && p.is_dir())
        .ok_or("请选择本地 MLX 权重目录")?;
    for f in files {
        if !backend::file(&root.join(f)) {
            return Err(format!("缺少 {} 权重文件 {f}", r.mode.name()));
        }
    }
    if r.mode == Mode::SeedVR2 {
        let p = root.join("config.json");
        if p.metadata().map_err(|e| e.to_string())?.len() > 65536 {
            return Err("超分配置过大".into());
        }
        let cfg: serde_json::Value =
            serde_json::from_slice(&std::fs::read(p).map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?;
        if !matches!(
            cfg["variant"].as_str(),
            Some("seedvr2-3b" | "seedvr2-7b" | "seedvr2-7b-sharp")
        ) {
            return Err("需要已转换的 SeedVR2 3B / 7B 快照".into());
        }
        let q = &cfg["quantization"];
        if if o.seed_fp16 {
            !q.is_null() || cfg["dtype"] != "float16"
        } else {
            q["bits"] != 8 || q["group_size"] != 64
        } {
            return Err("快照量化格式与所选精度不一致".into());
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
        .ok_or_else(|| "超分输出尺寸超出支持范围".into())
}
fn command(r: &Request, out: &Path) -> Result<Command, String> {
    check(r)?;
    let mut c = Command::new(r.advanced.helper.as_ref().unwrap());
    let weights = r.advanced.weights.as_ref().unwrap();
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
        _ => return Err("超分引擎错误".into()),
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
        execute(&mut command(r, out)?, "MLX 图像超分")?;
        if crate::media::image_dimensions(out)? != size {
            return Err("超分图像尺寸与所选倍率不符".into());
        }
        return Ok(());
    }
    let input = probe(src)?;
    let original = input.video()?;
    let n = original.frames()?;
    let d = original.duration()?;
    let enhanced = work.join("enhanced.mp4");
    eprintln!("正在本机执行 {} {}×", r.mode.name(), r.advanced.scale);
    execute(&mut command(r, &enhanced)?, "MLX 超分")?;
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
        "-movflags",
        "+faststart",
    ])
    .arg(out);
    execute(&mut c, "恢复源片音轨")?;
    let m = probe(out)?;
    let v = m.video()?;
    if v.size()? != size
        || v.frames()? != n
        || (v.duration()? - d).abs() > 0.08
        || m.audio().is_some() != input.audio().is_some()
    {
        return Err("超分结果尺寸、帧数、时长或音轨不符，未发布".into());
    }
    Ok(())
}
