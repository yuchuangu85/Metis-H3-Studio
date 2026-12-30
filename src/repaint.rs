pub mod mask;

use crate::{
    backend,
    model::{Mode, Request, Settings},
    tools::*,
};
use std::path::Path;

fn is_still_image(path: &Path) -> bool {
    path.extension()
        .and_then(|x| x.to_str())
        .is_some_and(|x| ["png", "jpg", "jpeg"].contains(&x.to_ascii_lowercase().as_str()))
}

// Use a normalized timebase and canvas for both reference conditioning and composition.
pub fn run(s: &Settings, r: &Request, work: &Path, out: &Path) -> Result<(), String> {
    let src_path = source(r)?;
    let still_source = r.mode == Mode::Repaint && is_still_image(src_path);
    let canvas = work.join("canvas.mp4");
    let paint = work.join("candidate.mp4");
    let outpaint = still_source && r.advanced.outpaint;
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
    c.arg("-vf").arg(if outpaint {
        format!(
            "fps=24,scale={}:{}:force_original_aspect_ratio=decrease,pad={}:{}:(ow-iw)/2:(oh-ih)/2:color=black,setsar=1",
            r.width, r.height, r.width, r.height
        )
    } else {
        format!(
            "fps=24,scale={}:{}:force_original_aspect_ratio=increase,crop={}:{},setsar=1",
            r.width, r.height, r.width, r.height
        )
    })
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
        .arg(&canvas);
    leprintln!("repaint.01");
    execute(&mut c, tr!("repaint.02"))?;
    inspect(&canvas, r, false).map_err(|e| tr!("repaint.03", @e = e))?;
    let mut base = r.clone();
    let mut crop = None;
    let mut c = match r.mode {
        Mode::Repaint => {
            base.mode = if r.references.is_empty() {
                Mode::TextVideo
            } else {
                Mode::Reference
            };
            let raw = work.join("mask.gray");
            if r.advanced.mask.is_some() {
                let p = mask(r)?;
                let still = p.extension().and_then(|x| x.to_str()).is_some_and(|x| {
                    ["png", "jpg", "jpeg"].contains(&x.to_ascii_lowercase().as_str())
                });

                let mut m = ffmpeg()?;
                if still {
                    m.args([
                        "-protocol_whitelist",
                        "file",
                        "-f",
                        "image2",
                        "-pattern_type",
                        "none",
                        "-i",
                    ])
                    .arg(p);
                } else {
                    video_input(&mut m, p);
                }
                let mask_filter = if outpaint {
                    format!(
                        "fps=24,scale={}:{}:force_original_aspect_ratio=decrease,pad={}:{}:(ow-iw)/2:(oh-ih)/2:color=black,setsar=1,format=gray",
                        r.width, r.height, r.width, r.height
                    )
                } else {
                    format!(
                        "fps=24,scale={}:{}:force_original_aspect_ratio=increase,crop={}:{},setsar=1,format=gray",
                        r.width, r.height, r.width, r.height
                    )
                };
                m.arg("-vf")
                    .arg(mask_filter)
                    .args([
                        "-frames:v",
                        &if still {
                            "1".into()
                        } else {
                            r.frames.to_string()
                        },
                        "-f",
                        "rawvideo",
                        "-pix_fmt",
                        "gray",
                    ])
                    .arg(&raw);
                execute(&mut m, tr!("repaint.04"))?;
                let expected = u64::from(r.width)
                    * u64::from(r.height)
                    * u64::from(if still { 1 } else { r.frames });
                if std::fs::metadata(&raw).map_err(|e| e.to_string())?.len() != expected {
                    return Err(tr!("repaint.05").into());
                }
            } else {
                let bytes = if outpaint {
                    crate::repaint::mask::MaskCanvas::border_mask(r.width, r.height, 0.15, 16.0)
                        .data
                } else {
                    vec![255u8; r.width as usize * r.height as usize]
                };
                std::fs::write(&raw, bytes).map_err(|e| e.to_string())?;
            }
            let (model_canvas, model_mask) = if r.advanced.facefix {
                let region = crate::facefix::region(&raw, r.width, r.height)?;
                let clip = work.join("crop.mp4");
                let weight = work.join("crop.gray");
                region.prepare(r, &canvas, &raw, &clip, &weight)?;
                base.width = region.render_w;
                base.height = region.render_h;
                crop = Some(region);
                (clip, weight)
            } else {
                (canvas.clone(), raw)
            };
            let mut c = backend::engine_command(s, &base, &paint)?;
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
            base.references.push(canvas.clone());
            backend::engine_command(s, &base, &paint)?
        }
        _ => return Err(tr!("repaint.06").into()),
    };
    leprintln!("repaint.07", r.mode.name());
    execute(&mut c, tr!("repaint.08"))?;
    inspect(&paint, &base, true)?;
    let mut c = ffmpeg()?;
    video_input(&mut c, &canvas);
    video_input(&mut c, &paint);
    if r.mode == Mode::Repaint && r.advanced.mask.is_some() {
        let raw = work.join("mask.gray");
        if raw.metadata().map_err(|e| e.to_string())?.len()
            == u64::from(r.width) * u64::from(r.height)
        {
            c.args(["-stream_loop", "-1"]);
        }
        let resize = crop
            .as_ref()
            .map(|z: &crate::facefix::Region| {
                format!(
                    "scale={}:{},pad={}:{}:{}:{},",
                    z.w, z.h, r.width, r.height, z.x, z.y
                )
            })
            .unwrap_or_default();
        c.args(["-f","rawvideo","-pixel_format","gray","-video_size"]).arg(format!("{}x{}",r.width,r.height)).args(["-framerate","24","-i"]).arg(raw)
        .arg("-filter_complex").arg(format!("[0:v]setpts=PTS-STARTPTS,format=gbrp[base];[1:v]setpts=PTS-STARTPTS,{resize}format=gbrp[paint];[2:v]format=gbrp[weight];[base][paint][weight]maskedmerge=planes=7,format=yuv420p[v]"))
        .args(["-map","[v]","-c:v","h264_videotoolbox","-b:v","12M"]);
    } else {
        c.args(["-map", "1:v:0", "-c:v", "copy"]);
    }
    let video_out = if still_source {
        work.join("composited.mp4")
    } else {
        out.to_path_buf()
    };
    let original_audio = probe(&canvas)?.audio().is_some();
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
    .arg(&video_out);
    leprintln!("repaint.09");
    execute(&mut c, tr!("repaint.10"))?;
    inspect(&video_out, r, true)?;
    if still_source {
        let mut extract = ffmpeg()?;
        video_input(&mut extract, &video_out);
        extract.args(["-frames:v", "1", "-update", "1"]).arg(out);
        execute(&mut extract, tr!("repaint.10"))?;
        crate::media::validate(out, true, false, r.width, r.height, None)?;
    }
    Ok(())
}
