//! LTX-Video (Lightricks LTX-2 family) through the external `ltx-2-mlx` MLX runner.
//!
//! The studio does not bundle the Python runner or its weights. A request in the
//! `LtxVideo` family is handed to the configured `ltx-2-mlx generate` command,
//! which writes a 24 fps MP4 with the model's jointly generated audio.
//! Text-to-video and first/last-frame conditioning are wired up across the
//! runner's one-stage, two-stage, two-stage HQ and distilled pipelines.
use crate::{
    backend,
    model::{LtxPipeline, Mode, ModelFamily, Request, Settings},
    timed, timeline,
    tools::{
        audio_filter, delivery_video_filter, execute, ffmpeg, inspect, local_tool, video_input,
    },
};
use std::{fs, path::Path, process::Command};

pub const DEFAULT_STEPS: u32 = ModelFamily::LtxVideo.default_steps(Mode::TextVideo);
pub const FRAME_RATE: u32 = 24;
pub const MIN_FRAMES: u32 = 9;
pub const MAX_FRAMES: u32 = 1025;
/// The largest whole-second clip the one-stage LTX runner can deliver on its
/// native 8n+1 grid before the 1025-frame ceiling truncates the result.
pub const MAX_SECONDS: u32 = 42;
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

/// Resolve the engine canvas `(width, height)` and snapped `8n+1` frame count.
/// Timed requests render on the 32 px preset canvas and are cropped/retimed on
/// delivery so exact durations and aspect ratios (e.g. 854×480) match H3.
pub(crate) fn render_shape(r: &Request) -> Result<(u32, u32, u32), String> {
    if let Some(seconds) = r.advanced.duration_seconds {
        let ((w, h), _) = timed::sizes_for_output(r.width, r.height).ok_or(tr!("backend.24"))?;
        return Ok((w, h, frames_for_seconds(seconds)));
    }
    Ok((r.width, r.height, r.frames))
}

/// Full request validation for the LTX-Video family. H3 requests never reach
/// this function; `runtime::validate` dispatches by model family.
pub fn validate(r: &Request) -> Result<(), String> {
    if r.family != ModelFamily::LtxVideo {
        return Ok(());
    }
    if !r.family.supports_mode(r.mode) {
        return Err(tr!("ltx.unsupported_mode").into());
    }
    if r.fast || (r.lora_enabled && r.lora.is_some()) || !r.advanced.extra_loras.is_empty() {
        return Err(tr!("ltx.unsupported_option").into());
    }
    if r.advanced.ltx_refine_audio && r.advanced.ltx_pipeline != LtxPipeline::TwoStage {
        return Err(tr!("ltx.unsupported_option").into());
    }
    if !r.advanced.ltx_pipeline.supports_negative_prompt()
        && !r.advanced.negative_prompt.trim().is_empty()
    {
        return Err(tr!("ltx.unsupported_option").into());
    }
    if r.advanced.negative_prompt.contains('\0') || r.advanced.negative_prompt.len() > 65536 {
        return Err(tr!("backend.23").into());
    }
    if let Some(post) = r.advanced.post_upscale
        && (!post.upscale() || !r.mode.supports_post_upscale())
    {
        return Err(tr!("advanced.13").into());
    }
    let is_timed = r.advanced.duration_seconds.is_some();
    if let Some(seconds) = r.advanced.duration_seconds {
        if !(1..=300).contains(&seconds) {
            return Err(tr!("timed.02").into());
        }
        if timed::sizes_for_output(r.width, r.height).is_none() {
            return Err(tr!("backend.24").into());
        }
        let shots = timeline::shots(r)?;
        if !shots.is_empty() && r.mode != Mode::TextVideo {
            return Err(tr!("timeline.timed_mode").into());
        }
        if shots.is_empty() {
            if seconds > MAX_SECONDS {
                return Err(tr!("ltx.duration_max").into());
            }
        } else if shots.iter().any(|shot| shot.end - shot.start > MAX_SECONDS) {
            return Err(tr!("ltx.duration_max").into());
        }
    } else if !timeline::parse(&r.prompt)?.is_empty() {
        return Err(tr!("timeline.timed_mode").into());
    }
    if r.prompt.trim().is_empty() || r.prompt.contains('\0') || r.prompt.len() > 65536 {
        return Err(tr!("backend.23").into());
    }
    if !is_timed
        && (!(32..=8192).contains(&r.width)
            || !(32..=8192).contains(&r.height)
            || !r.width.is_multiple_of(32)
            || !r.height.is_multiple_of(32))
    {
        return Err(tr!("backend.24").into());
    }
    if !(1..=200).contains(&r.steps) {
        return Err(tr!("backend.25").into());
    }
    if !is_timed && !grid_ok(r.frames) {
        return Err(tr!("ltx.frames").into());
    }
    if r.mode == Mode::FirstLast && r.first.is_none() && r.last.is_none() {
        return Err(tr!("backend.28").into());
    }
    if r.mode != Mode::FirstLast && (r.first.is_some() || r.last.is_some()) {
        return Err(tr!("backend.29").into());
    }
    for p in [&r.first, &r.last].into_iter().flatten() {
        crate::tools::keyframe(p)?;
    }
    if !r.references.is_empty() {
        return Err(tr!("backend.32").into());
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PipelineSupport {
    pub one_stage: bool,
    pub two_stage: bool,
    pub two_stages_hq: bool,
    pub distilled: bool,
}

impl Default for PipelineSupport {
    fn default() -> Self {
        Self {
            one_stage: true,
            two_stage: false,
            two_stages_hq: false,
            distilled: false,
        }
    }
}

impl PipelineSupport {
    pub fn supports(self, pipeline: LtxPipeline) -> bool {
        match pipeline {
            LtxPipeline::OneStage => self.one_stage,
            LtxPipeline::TwoStage => self.two_stage,
            LtxPipeline::TwoStagesHq => self.two_stages_hq,
            LtxPipeline::Distilled => self.distilled,
        }
    }
}

/// Detect which pipelines the selected LTX pack directory contains weights for.
/// Call off the UI thread. Built-in Studio packs ship `--one-stage` weights only.
pub fn supported_pipelines(model_dir: &Path) -> PipelineSupport {
    let Ok(entries) = fs::read_dir(model_dir) else {
        return PipelineSupport::default();
    };
    let (mut has_upsampler, mut has_distilled, mut has_lora) = (false, false, false);
    for entry in entries.flatten() {
        let path = entry.path();
        if !backend::file(&path) {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let lower = name.to_ascii_lowercase();
        if !lower.ends_with(".safetensors") {
            continue;
        }
        if lower.contains("upsampl") {
            has_upsampler = true;
        }
        if lower.contains("lora") {
            has_lora = true;
        } else if lower.contains("distilled") {
            has_distilled = true;
        }
    }
    let two_stage = has_upsampler && (has_lora || has_distilled);
    PipelineSupport {
        one_stage: true,
        two_stage,
        two_stages_hq: two_stage,
        distilled: has_upsampler && has_distilled,
    }
}

pub(crate) struct Installation {
    pub engine: bool,
    pub pack: backend::installation::Pack,
    /// None selects the runner’s default Gemma; only an invalid explicit path blocks it.
    pub encoder: Option<bool>,
}

pub(crate) fn installation(s: &Settings) -> Installation {
    Installation {
        engine: backend::installation::engine_ready(s, ModelFamily::LtxVideo),
        pack: backend::installation::Pack::scan(&s.ltx.model, &REQUIRED_WEIGHTS),
        encoder: (!s.ltx.text_encoder.as_os_str().is_empty()).then(|| s.ltx.text_encoder.is_dir()),
    }
}

pub fn preflight(s: &Settings, r: &Request) -> Result<(), String> {
    validate(r)?;
    let status = installation(s);
    if !status.engine {
        return Err(tr!("ltx.engine_missing").into());
    }
    if !status.pack.directory {
        return Err(tr!("ltx.model_missing").into());
    }
    if !status.pack.ready() {
        let names = status.pack.missing().join(tr!("common.list_separator"));
        return Err(tr!("ltx.weights_missing", @names = names));
    }
    if status.encoder == Some(false) {
        return Err(tr!(
            "ltx.text_encoder_missing",
            s.ltx.text_encoder.display()
        ));
    }
    if r.advanced.duration_seconds.is_some() {
        local_tool("ffmpeg")?;
        local_tool("ffprobe")?;
    }
    Ok(())
}

/// Build the synchronous `ltx-2-mlx generate` invocation for one request.
pub fn command(s: &Settings, r: &Request, out: &Path) -> Result<Command, String> {
    validate(r)?;
    let (width, height, frames) = render_shape(r)?;
    let mut c = Command::new(&s.ltx.engine);
    c.arg("generate")
        .arg("--prompt")
        .arg(&r.prompt)
        .arg("--output")
        .arg(out)
        .arg("--model")
        .arg(&s.ltx.model)
        .arg("--width")
        .arg(width.to_string())
        .arg("--height")
        .arg(height.to_string())
        .arg("--frames")
        .arg(frames.to_string())
        .arg("--frame-rate")
        .arg(FRAME_RATE.to_string())
        .arg("--seed")
        .arg(r.seed.to_string());
    match r.advanced.ltx_pipeline {
        LtxPipeline::OneStage => {
            c.args(["--one-stage", "--steps"]).arg(r.steps.to_string());
        }
        LtxPipeline::TwoStage => {
            c.args(["--two-stage", "--stage1-steps"])
                .arg(r.steps.to_string());
        }
        LtxPipeline::TwoStagesHq => {
            c.args(["--two-stages-hq", "--stage1-steps"])
                .arg(r.steps.to_string());
        }
        LtxPipeline::Distilled => {
            c.args(["--distilled", "--stage1-steps"])
                .arg(r.steps.to_string());
        }
    }
    if r.advanced.ltx_low_ram {
        c.arg("--low-ram");
    }
    if r.advanced.ltx_refine_audio {
        c.arg("--refine-audio");
    }
    if r.advanced.ltx_pipeline.supports_negative_prompt()
        && !r.advanced.negative_prompt.trim().is_empty()
    {
        c.arg("--negative-prompt")
            .arg(r.advanced.negative_prompt.trim());
    }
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

pub fn run_timed(s: &Settings, r: &Request, scratch: &Path, out: &Path) -> Result<(), String> {
    let shots = timeline::shots(r)?;
    if shots.is_empty() {
        return run_single_timed(s, r, scratch, out);
    }
    let mut clips = Vec::with_capacity(shots.len());
    for (index, shot) in shots.iter().enumerate() {
        leprintln!(
            "timeline.render",
            index + 1,
            shots.len(),
            shot.start,
            shot.end
        );
        let delivery = timeline::delivery(r, shot, index);
        let dir = scratch.join(format!("shot-{index}"));
        fs::create_dir(&dir).map_err(|e| e.to_string())?;
        let clip = dir.join("result.mp4");
        run_single_timed(s, &delivery, &dir, &clip)?;
        clips.push((clip, delivery.frames));
    }
    timeline::assemble(clips, r, scratch, out)
}

fn run_single_timed(s: &Settings, r: &Request, scratch: &Path, out: &Path) -> Result<(), String> {
    let (canvas_w, canvas_h, source_frames) = render_shape(r)?;
    let seconds = r.advanced.duration_seconds.unwrap_or(1);
    let target_frames = seconds * FRAME_RATE;
    let mut raw_req = r.clone();
    raw_req.width = canvas_w;
    raw_req.height = canvas_h;
    raw_req.frames = source_frames;
    raw_req.advanced.duration_seconds = None;
    raw_req.advanced.post_upscale = None;
    let raw = scratch.join("ltx-raw.mp4");
    execute(&mut command(s, &raw_req, &raw)?, tr!("advanced.14"))?;

    let mut delivery = r.clone();
    delivery.frames = target_frames;
    let vf = delivery_video_filter(&delivery, source_frames);
    let af = audio_filter(&delivery);
    let bitrate = crate::tools::video_bitrate(r.width, r.height, false);
    let mut cmd = ffmpeg()?;
    video_input(&mut cmd, &raw);
    cmd.args([
        "-vf",
        &vf,
        "-af",
        &af,
        "-c:v",
        "h264_videotoolbox",
        "-profile:v",
        "high",
        "-b:v",
        bitrate,
        "-pix_fmt",
        "yuv420p",
        "-c:a",
        "aac",
        "-b:a",
        "192k",
        "-ar",
        "48000",
        "-ac",
        "2",
        "-movflags",
        "+faststart",
        "-frames:v",
        &target_frames.to_string(),
    ])
    .arg(out);
    execute(&mut cmd, tr!("advanced.14"))?;
    inspect(out, &delivery, true)
}

#[cfg(test)]
mod tests;
