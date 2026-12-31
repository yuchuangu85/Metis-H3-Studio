//! Delivery frames/pixels are distinct from the H3 sampling grid.
use crate::{
    backend, longclip,
    model::{Mode, Request, Settings},
    tools::{self, audio_filter, delivery_video_filter, execute, ffmpeg, inspect, video_input},
};
use std::path::Path;

pub const DURATIONS: [u32; 10] = [5, 8, 10, 15, 20, 30, 45, 60, 120, 300];
/// Frames the H3 model is trained to sample in one pass (5–15 s at 24 fps). Up to this length
/// the whole clip is sampled once, the way ComfyUI runs a single H3 pass; longer clips use
/// overlapping context windows.
pub(crate) const SINGLE_PASS_MAX_FRAMES: u32 = 362;
/// Default overlap of neighbouring context windows (ComfyUI's `context_overlap`: 39 frames),
/// on the 17n+5 grid so video and audio chunks stay in step.
const CONTEXT_OVERLAP: u32 = 39;
const CONTEXT_WINDOW: u32 = 124;
type Size = (u32, u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Resolution {
    pub short_side: u32,
    pub portrait: bool,
}
impl Resolution {
    pub const fn new(short_side: u32, portrait: bool) -> Self {
        Self {
            short_side,
            portrait,
        }
    }
    pub fn sizes(self) -> Result<(Size, Size), String> {
        sizes(self.short_side, self.portrait)
    }
}
impl Default for Resolution {
    fn default() -> Self {
        Self::new(480, false)
    }
}
pub const RESOLUTIONS: [Resolution; 8] = [
    Resolution::new(480, false),
    Resolution::new(480, true),
    Resolution::new(720, false),
    Resolution::new(720, true),
    Resolution::new(1080, false),
    Resolution::new(1080, true),
    Resolution::new(2160, false),
    Resolution::new(2160, true),
];
fn orient((width, height): Size, portrait: bool) -> Size {
    if portrait {
        (height, width)
    } else {
        (width, height)
    }
}
pub fn sizes(short_side: u32, portrait: bool) -> Result<(Size, Size), String> {
    let (canvas, output) = match short_side {
        480 => ((864, 480), (854, 480)),
        720 => ((1280, 736), (1280, 720)),
        1080 => ((1920, 1088), (1920, 1080)),
        2160 => ((3840, 2176), (3840, 2160)),
        _ => return Err(tr!("timed.01").into()),
    };
    Ok((orient(canvas, portrait), orient(output, portrait)))
}
pub fn resolution(width: u32, height: u32) -> Option<Resolution> {
    RESOLUTIONS.into_iter().find(|resolution| {
        resolution
            .sizes()
            .is_ok_and(|(_, output)| output == (width, height))
    })
}

fn round_grid_32(value: f64) -> u32 {
    ((value / 32.0).round() as u32 * 32).clamp(32, 8192)
}

fn aspect_fit_grid(img_w: u32, img_h: u32, target_short: u32) -> Size {
    let img_w = img_w.max(1);
    let img_h = img_h.max(1);
    let portrait = img_h > img_w;
    let src_short = img_w.min(img_h) as f64;
    let src_long = img_w.max(img_h) as f64;
    let ratio = src_long / src_short;

    // Cap target short side so the matching long side fits within 8192 px.
    let max_short = (8192.0 / ratio).floor().max(32.0) as u32;
    let desired_short = target_short.clamp(32, max_short);
    let base_short =
        round_grid_32(f64::from(desired_short)).min(round_grid_32(f64::from(max_short)));

    let mut candidates = [
        base_short.saturating_sub(32).max(32),
        base_short.clamp(32, 8192),
        base_short.saturating_add(32).min(8192),
    ];
    candidates.sort_unstable();

    let mut best = (base_short, round_grid_32(f64::from(base_short) * ratio));
    let mut best_score = f64::INFINITY;
    for s in candidates {
        let ideal_long = f64::from(s) * ratio;
        if ideal_long > 8192.0 + 16.0 {
            continue;
        }
        let low = ((ideal_long / 32.0).floor() as u32 * 32).clamp(s, 8192);
        let high = ((ideal_long / 32.0).ceil() as u32 * 32).clamp(s, 8192);
        for l in [low, high] {
            let aspect_err = ((f64::from(l) / f64::from(s)) - ratio).abs() / ratio;
            let size_err =
                (f64::from(s) - f64::from(desired_short)).abs() / f64::from(desired_short.max(1));
            let score = aspect_err * 10.0 + size_err;
            if score < best_score {
                best_score = score;
                best = (s, l);
            }
        }
    }
    let (short, long) = best;
    if portrait {
        (short, long)
    } else {
        (long, short)
    }
}

/// Resolve an engine-valid output size that matches an imported image's own
/// resolution and aspect ratio (for First/Last Frame mode).
pub fn aspect_fit_for_image(img_w: u32, img_h: u32, timed: bool) -> Size {
    let img_w = img_w.max(1);
    let img_h = img_h.max(1);
    if timed && resolution(img_w, img_h).is_some() {
        return (img_w, img_h);
    }
    if (32..=8192).contains(&img_w)
        && (32..=8192).contains(&img_h)
        && img_w.is_multiple_of(32)
        && img_h.is_multiple_of(32)
    {
        return (img_w, img_h);
    }
    aspect_fit_grid(img_w, img_h, img_w.min(img_h))
}

/// Scale an imported image's aspect ratio to a chosen resolution preset tier
/// (`short_side` e.g. 480, 720, 1080, 2160) without distorting the image.
pub fn aspect_fit_for_preset(img_w: u32, img_h: u32, short_side: u32, timed: bool) -> Size {
    let img_w = img_w.max(1);
    let img_h = img_h.max(1);
    let portrait = img_h > img_w;
    let src_ratio = f64::from(img_w.max(img_h)) / f64::from(img_w.min(img_h));
    if timed && let Ok((_, (out_w, out_h))) = Resolution::new(short_side, portrait).sizes() {
        let preset_ratio = f64::from(out_w.max(out_h)) / f64::from(out_w.min(out_h));
        if ((preset_ratio - src_ratio).abs() / src_ratio) < 0.015 {
            return (out_w, out_h);
        }
    }
    aspect_fit_grid(img_w, img_h, short_side)
}

/// Compute an aspect-preserving height for a manually edited width.
pub fn aspect_match_height(img_w: u32, img_h: u32, width: u32, timed: bool) -> u32 {
    let img_w = img_w.max(1);
    let img_h = img_h.max(1);
    let ideal = f64::from(width) * f64::from(img_h) / f64::from(img_w);
    let rounded = ideal.round().clamp(32.0, 8192.0) as u32;
    if timed && resolution(width, rounded).is_some() {
        return rounded;
    }
    round_grid_32(ideal)
}

/// Compute an aspect-preserving width for a manually edited height.
pub fn aspect_match_width(img_w: u32, img_h: u32, height: u32, timed: bool) -> u32 {
    let img_w = img_w.max(1);
    let img_h = img_h.max(1);
    let ideal = f64::from(height) * f64::from(img_w) / f64::from(img_h);
    let rounded = ideal.round().clamp(32.0, 8192.0) as u32;
    if timed && resolution(rounded, height).is_some() {
        return rounded;
    }
    round_grid_32(ideal)
}

/// Resolve the engine canvas and delivery size for a timed request. Preset
/// delivery sizes keep their slight crop margin; a custom size must already be
/// on the 32 px engine grid and is used unchanged for both.
pub(crate) fn sizes_for_output(width: u32, height: u32) -> Option<(Size, Size)> {
    if let Some(resolution) = resolution(width, height) {
        return resolution.sizes().ok();
    }
    if (32..=8192).contains(&width)
        && (32..=8192).contains(&height)
        && width.is_multiple_of(32)
        && height.is_multiple_of(32)
    {
        Some(((width, height), (width, height)))
    } else {
        None
    }
}
pub fn grid_frames(seconds: u32) -> Result<u32, String> {
    if !(1..=300).contains(&seconds) {
        return Err(tr!("timed.02").into());
    }
    Ok(align(seconds))
}

fn align(seconds: u32) -> u32 {
    5 + (seconds * 24 - 5).div_ceil(17) * 17
}
pub(crate) fn validate_shape(r: &Request) -> Result<(), String> {
    let seconds = r.advanced.duration_seconds.ok_or(tr!("timed.03"))?;
    grid_frames(seconds)?;
    validate_timed_request(r, seconds)?;
    Ok(())
}
/// Validate one timeline segment. Timeline cuts may be shorter than the
/// five-second minimum enforced on a standalone timed clip.
pub(crate) fn validate_segment(r: &Request) -> Result<(), String> {
    let seconds = r.advanced.duration_seconds.ok_or(tr!("timed.03"))?;
    engine_request(r, seconds).map(|_| ())
}
fn internal(r: &Request) -> Result<Request, String> {
    let seconds = r.advanced.duration_seconds.ok_or(tr!("timed.03"))?;
    validate_shape(r)?;
    engine_request(r, seconds)
}

fn validate_timed_request(r: &Request, seconds: u32) -> Result<(), String> {
    if sizes_for_output(r.width, r.height).is_none()
        || !r.mode.supports_duration()
        || r.frames != seconds * 24
    {
        return Err(tr!("timed.04").into());
    }
    Ok(())
}

fn engine_request(r: &Request, seconds: u32) -> Result<Request, String> {
    let frames = align(seconds);
    validate_timed_request(r, seconds)?;
    let (mut canvas, _) =
        sizes_for_output(r.width, r.height).ok_or_else(|| tr!("timed.04").to_owned())?;
    let mut base = r.clone();
    base.advanced = longclip::sampling_options(base.advanced);
    // Joint text generation changes mode below but still needs the selected DiT.
    base.advanced.fasth3_v2 = r.mode == Mode::TextVideo && r.advanced.fasth3_v2;
    base.advanced.pih3_dwd =
        matches!(r.mode, Mode::TextVideo | Mode::FirstLast) && r.advanced.pih3_dwd;
    if base.advanced.pih3_dwd && frames > 1025 {
        return Err(tr!(
            "validation.duration_limit",
            "pi-H3 DWD",
            crate::model::ModelFamily::SINGLE_PASS_MAX_TIMED_SECONDS,
            seconds
        ));
    }
    if frames <= SINGLE_PASS_MAX_FRAMES && r.mode == Mode::TextVideo {
        base.advanced.sol_turbo = r.advanced.sol_turbo;
        base.advanced.draft_steps = r.advanced.draft_steps;
        if base.advanced.draft_steps > 0 {
            canvas = (canvas.0.div_ceil(64) * 64, canvas.1.div_ceil(64) * 64);
        }
    }
    (base.width, base.height) = canvas;
    base.frames = frames;
    let single_pass = frames <= SINGLE_PASS_MAX_FRAMES || base.advanced.pih3_dwd;
    if single_pass && r.prompt.contains("||") {
        return Err(tr!("ui.prompt_editor_check_relay_short").into());
    }
    if !single_pass {
        if r.mode != Mode::Reference {
            base.mode = Mode::LongClip;
        }
        base.advanced.window = CONTEXT_WINDOW;
        base.advanced.overlap = CONTEXT_OVERLAP;
        base.advanced.joint_window = true;
        base.advanced.window = crate::longclip::fit_joint_window(&base)?;
    }
    Ok(base)
}
pub fn check(r: &Request) -> Result<(), String> {
    internal(r)?;
    tools::local_tool("ffmpeg")?;
    tools::local_tool("ffprobe")?;
    Ok(())
}
pub fn run(s: &Settings, r: &Request, work: &Path, out: &Path) -> Result<(), String> {
    render_clip(
        s,
        r,
        work,
        out,
        false,
        &mut crate::engine_session::EngineSession::new(true, s),
    )
    .map(|_| ())
}

/// Short shots can keep their native canvas until the timeline's final crop.
pub(crate) fn render_clip(
    s: &Settings,
    r: &Request,
    work: &Path,
    out: &Path,
    defer_crop: bool,
    session: &mut crate::engine_session::EngineSession,
) -> Result<std::path::PathBuf, String> {
    let seconds = r.advanced.duration_seconds.ok_or(tr!("timed.03"))?;
    let base = engine_request(r, seconds)?;
    leprintln!(
        "timed.05",
        r.width,
        r.height,
        r.frames,
        base.width,
        base.height,
        base.frames
    );
    if base.advanced.joint_window {
        longclip::run_to(s, &base, work, out, Some(r), session)?;
        return Ok(out.into());
    }
    let path = work.join("grid.mp4");
    session.execute(
        s,
        backend::engine_command(s, &base, &path)?,
        tr!("timed.06"),
    )?;
    inspect(&path, &base, true)?;
    if defer_crop {
        return Ok(path);
    }
    let mut c = ffmpeg()?;
    video_input(&mut c, &path);
    let bitrate = tools::video_bitrate(r.width, r.height, false);
    c.args([
        "-vf",
        &delivery_video_filter(r, base.frames),
        "-af",
        &audio_filter(r),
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
        "-movflags",
        "+faststart",
    ])
    .arg(out);
    execute(&mut c, tr!("timed.07"))?;
    inspect(out, r, true)?;
    Ok(out.into())
}

#[cfg(test)]
mod tests;
