pub mod mask;

use crate::{
    backend,
    model::{Mode, Request, Settings},
    tools::*,
};
use std::path::Path;

// Use a normalized timebase and canvas for both reference conditioning and composition.
pub fn run(s: &Settings, r: &Request, work: &Path, out: &Path) -> Result<(), String> {
    let src_path = source(r)?;
    let still_source = r.mode == Mode::Repaint && is_image_path(src_path);
    let canvas = work.join("canvas.mp4");
    let paint = work.join("candidate.mp4");
    let outpaint = still_source && r.advanced.outpaint;
    let raw = work.join("mask.gray");
    let video_out = if still_source {
        work.join("composited.mp4")
    } else {
        out.to_path_buf()
    };

    normalize_canvas(r, src_path, &canvas, still_source, outpaint)?;
    if r.mode == Mode::Repaint {
        mask::prepare(r, &raw, outpaint)?;
    }
    let crop = generate_candidate(s, r, work, &canvas, &raw, &paint)?;
    composite(r, &canvas, &paint, &raw, crop.as_ref(), &video_out)?;
    if still_source {
        let mut extract = ffmpeg()?;
        video_input(&mut extract, &video_out);
        extract.args(["-frames:v", "1", "-update", "1"]).arg(out);
        execute(&mut extract, tr!("repaint.10"))?;
        crate::media::validate(out, true, false, r.width, r.height, None)?;
    }
    Ok(())
}

// Use identical framing for the conditioning video and grayscale weights.
fn geometry_filter(width: u32, height: u32, outpaint: bool) -> String {
    if outpaint {
        format!(
            "scale={width}:{height}:force_original_aspect_ratio=decrease,pad={width}:{height}:(ow-iw)/2:(oh-ih)/2:color=black,setsar=1"
        )
    } else {
        format!(
            "scale={width}:{height}:force_original_aspect_ratio=increase,crop={width}:{height},setsar=1"
        )
    }
}

fn normalize_canvas(
    r: &Request,
    src_path: &Path,
    canvas: &Path,
    still_source: bool,
    outpaint: bool,
) -> Result<(), String> {
    let mut c = ffmpeg()?;
    if still_source {
        c.args([
            "-protocol_whitelist",
            "file",
            "-loop",
            "1",
            "-framerate",
            "24",
            "-f",
            "image2",
            "-pattern_type",
            "none",
            "-i",
        ])
        .arg(src_path)
        .args(["-f", "lavfi", "-i", "anullsrc=r=48000:cl=stereo"])
        .args(["-map", "0:v:0", "-map", "1:a:0"]);
    } else {
        video_input(&mut c, src_path);
        c.args(["-map", "0:v:0", "-map", "0:a:0?"]);
    }
    let geometry = geometry_filter(r.width, r.height, outpaint);
    c.arg("-vf")
        .arg(format!("fps=24,{geometry}"))
        .args([
            "-t",
            &seconds(r.frames),
            "-c:v",
            "h264_videotoolbox",
            "-b:v",
            "12M",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
        ])
        .arg(canvas);
    leprintln!("repaint.01");
    execute(&mut c, tr!("repaint.02"))?;
    inspect(canvas, r, false).map_err(|e| tr!("repaint.03", @e = e))
}

fn generate_candidate(
    s: &Settings,
    r: &Request,
    work: &Path,
    canvas: &Path,
    raw: &Path,
    paint: &Path,
) -> Result<Option<crate::facefix::Region>, String> {
    let mut base = r.clone();
    let mut crop = None;
    let mut c = match r.mode {
        Mode::Repaint => {
            base.mode = if r.references.is_empty() {
                Mode::TextVideo
            } else {
                Mode::Reference
            };
            let (model_canvas, model_mask) = if r.advanced.facefix {
                let region = crate::facefix::region(raw, r.width, r.height)?;
                let clip = work.join("crop.mp4");
                let weight = work.join("crop.gray");
                region.prepare(r, canvas, raw, &clip, &weight)?;
                base.width = region.render_w;
                base.height = region.render_h;
                crop = Some(region);
                (clip, weight)
            } else {
                (canvas.to_path_buf(), raw.to_path_buf())
            };
            let mut c = backend::engine_command(s, &base, paint)?;
            c.arg("--metis-canvas")
                .arg(&model_canvas)
                .arg("--metis-mask")
                .arg(model_mask)
                .arg("--metis-denoise")
                .arg((f64::from(r.advanced.denoise) / 100.).to_string());
            c
        }
        Mode::Replace | Mode::ViggleSwap => {
            base.mode = if r.mode == Mode::ViggleSwap {
                Mode::ViggleSwap
            } else {
                Mode::Reference
            };
            base.references.push(canvas.to_path_buf());
            backend::engine_command(s, &base, paint)?
        }
        _ => return Err(tr!("repaint.06").into()),
    };
    leprintln!("repaint.07", r.mode.name());
    execute(&mut c, tr!("repaint.08"))?;
    inspect(paint, &base, true)?;
    Ok(crop)
}

fn composite(
    r: &Request,
    canvas: &Path,
    paint: &Path,
    raw: &Path,
    crop: Option<&crate::facefix::Region>,
    video_out: &Path,
) -> Result<(), String> {
    let mut c = ffmpeg()?;
    video_input(&mut c, canvas);
    video_input(&mut c, paint);
    if r.mode == Mode::Repaint && r.advanced.mask.is_some() {
        // Only an explicit mask blends pixels; generated weights condition the engine only.
        if raw.metadata().map_err(|e| e.to_string())?.len()
            == u64::from(r.width) * u64::from(r.height)
        {
            c.args(["-stream_loop", "-1"]);
        }
        let resize = crop
            .map(|z| {
                format!(
                    "scale={}:{},pad={}:{}:{}:{},",
                    z.w, z.h, r.width, r.height, z.x, z.y
                )
            })
            .unwrap_or_default();
        c.args(["-f", "rawvideo", "-pixel_format", "gray", "-video_size"])
            .arg(format!("{}x{}", r.width, r.height))
            .args(["-framerate", "24", "-i"])
            .arg(raw)
            .arg("-filter_complex")
            .arg(format!(
                "[0:v]setpts=PTS-STARTPTS,format=gbrp[base];\
                [1:v]setpts=PTS-STARTPTS,{resize}format=gbrp[paint];\
                [2:v]format=gbrp[weight];\
                [base][paint][weight]maskedmerge=planes=7,format=yuv420p[v]"
            ))
            .args(["-map", "[v]", "-c:v", "h264_videotoolbox", "-b:v", "12M"]);
    } else {
        c.args(["-map", "1:v:0", "-c:v", "copy"]);
    }
    let original_audio = probe(canvas)?.audio().is_some();
    c.args([
        "-map",
        if original_audio { "0:a:0" } else { "1:a:0" },
        "-af",
        "apad",
        "-c:a",
        "aac",
        "-t",
        &seconds(r.frames),
        "-movflags",
        "+faststart",
    ])
    .arg(video_out);
    leprintln!("repaint.09");
    execute(&mut c, tr!("repaint.10"))?;
    inspect(video_out, r, true)
}
