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
    if !(5..=300).contains(&seconds) {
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
    base.advanced = Default::default();
    base.advanced.attention = r.advanced.attention;
    base.advanced.attention_int8 = r.advanced.attention_int8;
    if frames <= SINGLE_PASS_MAX_FRAMES && r.mode == Mode::TextVideo {
        base.advanced.sol_turbo = r.advanced.sol_turbo;
        base.advanced.draft_steps = r.advanced.draft_steps;
        if base.advanced.draft_steps > 0 {
            canvas = (canvas.0.div_ceil(64) * 64, canvas.1.div_ceil(64) * 64);
        }
    }
    (base.width, base.height) = canvas;
    base.frames = frames;
    if frames <= SINGLE_PASS_MAX_FRAMES && r.prompt.contains("||") {
        return Err(tr!("ui.prompt_editor_check_relay_short").into());
    }
    if frames > SINGLE_PASS_MAX_FRAMES {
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
    if base.frames > SINGLE_PASS_MAX_FRAMES {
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
mod tests {
    use super::*;

    fn timed_request(seconds: u32, short_side: u32, prompt: &str) -> Request {
        timed_request_for(seconds, Resolution::new(short_side, false), prompt)
    }

    fn timed_request_for(seconds: u32, resolution: Resolution, prompt: &str) -> Request {
        let (_, (width, height)) = resolution.sizes().unwrap();
        let mut r = Request {
            width,
            height,
            frames: seconds * 24,
            prompt: prompt.into(),
            ..Default::default()
        };
        r.advanced.duration_seconds = Some(seconds);
        r
    }

    #[test]
    fn duration_presets_include_8s_and_15s_and_are_sorted_and_valid() {
        assert_eq!(DURATIONS, [5, 8, 10, 15, 20, 30, 45, 60, 120, 300]);
        assert!(DURATIONS.windows(2).all(|w| w[0] < w[1]));
        for seconds in DURATIONS {
            assert!(grid_frames(seconds).is_ok(), "{seconds}s");
            assert!(
                internal(&timed_request(seconds, 480, "puppet")).is_ok(),
                "{seconds}s"
            );
        }
    }

    #[test]
    fn timed_tasks_single_pass_to_15s_and_use_joint_windows_beyond() {
        for sec in 5..=300 {
            let base = internal(&timed_request(sec, 480, "puppet")).unwrap();
            assert!(base.frames >= sec * 24 && base.frames - sec * 24 < 17);
            assert!((base.frames - 5).is_multiple_of(17));
            assert!(base.width.is_multiple_of(32) && base.height.is_multiple_of(32));
            if sec <= 15 {
                assert_ne!(base.mode, Mode::LongClip, "{sec}");
                assert!(!base.advanced.joint_window, "{sec}");
            } else {
                assert_eq!(base.mode, Mode::LongClip);
                assert!(base.advanced.joint_window, "{sec}");
                assert!(longclip::plan(&base).unwrap().len() <= 16);
            }
        }
        let eighty = internal(&timed_request(80, 480, "puppet")).unwrap();
        assert!(eighty.advanced.window > 124, "adaptive window required");
        let five_minutes = internal(&timed_request(300, 480, "puppet")).unwrap();
        assert!(five_minutes.advanced.joint_window);
        assert!(five_minutes.advanced.window >= 498);
        let sixteen = internal(&timed_request(16, 480, "puppet")).unwrap();
        assert_eq!(sixteen.advanced.overlap, 39);

        for (sec, height, ok) in [
            (214, 720, true),
            (215, 720, false),
            (96, 1080, true),
            (97, 1080, false),
            (300, 720, false),
            (120, 1080, false),
        ] {
            let result = internal(&timed_request(sec, height, "puppet"));
            assert_eq!(result.is_ok(), ok, "{sec}s {height}p: {result:?}");
            if let Ok(base) = result
                && sec > 15
            {
                assert!(base.advanced.joint_window);
            }
        }
        for sec in [0, 4, 301, u32::MAX] {
            assert!(grid_frames(sec).is_err())
        }
        assert!(sizes(1440, false).is_err());
    }

    #[test]
    fn resolution_presets_cover_4k_and_portrait() {
        assert_eq!(sizes(2160, false).unwrap(), ((3840, 2176), (3840, 2160)));
        assert_eq!(sizes(2160, true).unwrap(), ((2176, 3840), (2160, 3840)));
        for preset in RESOLUTIONS {
            let (canvas, output) = preset.sizes().unwrap();
            assert_eq!(super::resolution(output.0, output.1), Some(preset));
            assert!(canvas.0.is_multiple_of(32) && canvas.1.is_multiple_of(32));
        }
        let four_k = internal(&timed_request_for(
            5,
            Resolution::new(2160, false),
            "puppet",
        ))
        .unwrap();
        assert_eq!(four_k.mode, Mode::TextVideo);
        assert_eq!((four_k.width, four_k.height), (3840, 2176));

        let portrait = internal(&timed_request_for(
            10,
            Resolution::new(2160, true),
            "puppet",
        ))
        .unwrap();
        assert_eq!(portrait.mode, Mode::TextVideo);
        assert!(!portrait.advanced.joint_window);
        assert_eq!((portrait.width, portrait.height), (2176, 3840));

        assert!(
            internal(&timed_request_for(
                30,
                Resolution::new(2160, true),
                "puppet"
            ))
            .is_err()
        );
    }

    #[test]
    fn first_frame_aspect_helpers_preserve_ratio_and_stay_valid() {
        // Standard 16:9 / 9:16 images match exact timed delivery presets.
        assert_eq!(aspect_fit_for_image(1920, 1080, true), (1920, 1080));
        assert_eq!(aspect_fit_for_image(1080, 1920, true), (1080, 1920));
        assert_eq!(aspect_fit_for_preset(1920, 1080, 720, true), (1280, 720));
        assert_eq!(aspect_fit_for_preset(1080, 1920, 480, true), (480, 854));

        // 3:4 portrait, 4:3 landscape, 2:3 portrait, and 1:1 square stay undistorted on the 32 px grid.
        assert_eq!(aspect_fit_for_image(1024, 1536, true), (1024, 1536));
        assert_eq!(aspect_fit_for_preset(3000, 4000, 480, true), (480, 640));
        assert_eq!(aspect_fit_for_preset(3000, 4000, 720, true), (768, 1024));
        assert_eq!(aspect_fit_for_preset(1000, 1500, 720, true), (704, 1056));
        assert_eq!(aspect_fit_for_preset(1000, 1500, 1080, true), (1088, 1632));
        let sq = aspect_fit_for_preset(1024, 1024, 720, true);
        assert_eq!(sq.0, sq.1);
        assert!(sizes_for_output(sq.0, sq.1).is_some());

        // Ultra-wide images stay within 8192 px while preserving ratio.
        let (uw, uh) = aspect_fit_for_preset(4000, 1000, 2160, true);
        assert!(uw <= 8192 && uh <= 8192 && sizes_for_output(uw, uh).is_some());
        let uw_ratio = f64::from(uw) / f64::from(uh);
        assert!((uw_ratio - 4.0).abs() < 0.1, "{uw}x{uh}");

        // Manual dimension editing matches aspect ratio.
        assert_eq!(aspect_match_height(1920, 1080, 1280, true), 720);
        assert_eq!(aspect_match_width(1920, 1080, 720, true), 1280);
        assert_eq!(aspect_match_height(1000, 1500, 704, true), 1056);
        assert_eq!(aspect_match_width(1000, 1500, 1056, true), 704);
    }

    #[test]
    fn timed_requests_accept_custom_grid_sizes() {
        let mut custom = timed_request(5, 480, "puppet");
        custom.width = 960;
        custom.height = 544;
        let base = internal(&custom).unwrap();
        assert_eq!((base.width, base.height), (960, 544));
        custom.width = 950;
        assert!(validate_shape(&custom).is_err());
    }

    #[test]
    fn first_last_and_reference_keep_timed_endpoints_and_long_reference_mode() {
        let mut first_last = timed_request(5, 480, "puppet");
        first_last.mode = Mode::FirstLast;
        first_last.first = Some("first.png".into());
        let base = internal(&first_last).unwrap();
        assert_eq!(base.mode, Mode::FirstLast);
        assert_eq!(base.first, first_last.first);

        let mut reference = timed_request(10, 480, "puppet");
        reference.mode = Mode::Reference;
        reference.references = vec!["ref.png".into()];
        let base = internal(&reference).unwrap();
        assert_eq!(base.mode, Mode::Reference);
        assert_eq!(base.references, reference.references);
    }

    #[test]
    fn timed_first_last_delivery_keeps_the_final_keyframe() {
        let mut first_last = timed_request(5, 480, "puppet");
        first_last.mode = Mode::FirstLast;
        let filter = super::tools::delivery_video_filter(&first_last, 124);
        assert!(
            filter.starts_with("settb=1/1000000,setpts=PTS*119/123,fps=24,trim=end_frame=120"),
            "{filter}"
        );
        let mut text = timed_request(5, 480, "puppet");
        text.mode = Mode::TextVideo;
        assert_eq!(
            super::tools::delivery_video_filter(&text, 124),
            super::tools::video_filter(&text)
        );
    }

    #[test]
    fn timed_prompt_beats_need_context_windows() {
        assert!(internal(&timed_request(5, 480, "first || second")).is_err());
        assert!(internal(&timed_request(5, 480, "first ||")).is_err());
        let ten = internal(&timed_request(10, 480, "puppet")).unwrap();
        assert_eq!(ten.mode, Mode::TextVideo);
        assert!(!ten.advanced.joint_window);
        // A single pass has one prompt; `||` only means time-band prompts with context windows.
        assert!(internal(&timed_request(10, 480, "first || second")).is_err());

        let sixteen = internal(&timed_request(16, 480, "puppet")).unwrap();
        assert_eq!(sixteen.mode, Mode::LongClip);
        assert!(sixteen.advanced.joint_window);
        let beats = internal(&timed_request(16, 480, "first || second")).unwrap();
        assert!(beats.advanced.joint_window);
        assert!(longclip::plan(&beats).unwrap().len() >= 2);
        assert!(internal(&timed_request(16, 480, "first || second || third")).is_ok());
        assert!(internal(&timed_request(16, 480, "first || ")).is_err());
    }

    #[test]
    fn ten_second_first_last_samples_in_one_pass_without_window_flags() {
        let mut r = timed_request(10, 480, "puppet");
        r.mode = Mode::FirstLast;
        r.first = Some("first.png".into());
        let base = internal(&r).unwrap();
        assert_eq!(base.mode, Mode::FirstLast);
        assert_eq!(base.frames, 243);
        assert!(!base.advanced.joint_window);
        let args: Vec<_> =
            backend::engine_command(&Settings::default(), &base, Path::new("out.mp4"))
                .unwrap()
                .get_args()
                .map(|arg| arg.to_string_lossy().into_owned())
                .collect();
        assert!(args.windows(2).any(|w| w == ["--frames", "243"]));
        assert!(!args.iter().any(|a| a == "--metis-joint-window"));
        assert!(!args.iter().any(|a| a == "--metis-window-prompts"));
    }

    #[test]
    fn timeline_segments_may_be_shorter_than_a_timed_clip() {
        let two_seconds = timed_request_for(2, Resolution::new(480, false), "segment");
        assert!(validate_shape(&two_seconds).is_err());
        assert!(validate_segment(&two_seconds).is_ok());
    }

    #[test]
    fn timed_first_last_retime_keeps_120_frames_with_ffmpeg() {
        if tools::local_tool("ffmpeg").is_err() || tools::local_tool("ffprobe").is_err() {
            return;
        }
        let dir = std::env::temp_dir().join(format!("metis-timed-retime-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let input = dir.join("grid.mp4");
        let output = dir.join("result.mp4");

        // Match mmh3's output: 124 frames on a 1/24 s timebase. The old
        // setpts-only retime emitted 119 frames from this input.
        let mut make = ffmpeg().unwrap();
        make.args([
            "-f",
            "lavfi",
            "-i",
            "color=c=black:s=8x8:r=24",
            "-frames:v",
            "124",
            "-c:v",
            "h264_videotoolbox",
            "-pix_fmt",
            "yuv420p",
            "-video_track_timescale",
            "24",
        ])
        .arg(&input);
        let made = make.output().unwrap();
        assert!(
            made.status.success(),
            "{}",
            String::from_utf8_lossy(&made.stderr)
        );

        let request = Request {
            mode: Mode::FirstLast,
            frames: 120,
            width: 8,
            height: 8,
            ..Default::default()
        };
        let filter = delivery_video_filter(&request, 124);
        let mut encode = ffmpeg().unwrap();
        video_input(&mut encode, &input);
        encode
            .args([
                "-vf",
                &filter,
                "-an",
                "-c:v",
                "h264_videotoolbox",
                "-b:v",
                "12M",
                "-pix_fmt",
                "yuv420p",
                "-movflags",
                "+faststart",
            ])
            .arg(&output);
        let encoded = encode.output().unwrap();
        assert!(
            encoded.status.success(),
            "{}",
            String::from_utf8_lossy(&encoded.stderr)
        );

        inspect(&output, &request, false).unwrap();
        let probed = crate::tools::probe(&output).unwrap();
        let video = probed.video().unwrap();
        assert_eq!(video.frames().unwrap(), 120);
        assert_eq!(video.avg_frame_rate.as_deref(), Some("24/1"));
        assert!((video.duration().unwrap() - 5.0).abs() < 0.001);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn turbo_only_changes_the_sol_threshold_for_the_short_text_video_preset() {
        let mut r = timed_request(5, 720, "scenic train");
        r.steps = 16;
        r.advanced.attention = crate::model::AttentionMode::Sol;
        r.advanced.attention_int8 = true;
        r.advanced.draft_steps = 10;
        let cli = |request: &Request| {
            let grid = internal(request).unwrap();
            backend::engine_command(&Settings::default(), &grid, Path::new("out.mp4"))
                .unwrap()
                .get_args()
                .map(|arg| arg.to_string_lossy().into_owned())
                .collect::<Vec<_>>()
        };
        let normal = cli(&r);
        assert!(!normal.iter().any(|s| s.starts_with("--sparse-")));
        let mut expected = normal.clone();
        let sol = normal
            .windows(2)
            .position(|v| v == ["--attention", "sol"])
            .unwrap();
        expected.splice(sol + 2..sol + 2, ["--sparse-tau".into(), "1.7".into()]);
        r.advanced.sol_turbo = true;
        assert_eq!(cli(&r), expected);
        r.advanced.sol_turbo = false;
        assert_eq!(cli(&r), normal);

        r.advanced.sol_turbo = true;
        r.advanced.duration_seconds = Some(10);
        r.frames = 240;
        assert!(cli(&r).iter().any(|s| s == "--sparse-tau"));
    }

    #[test]
    fn timed_draft_steps_aligns_canvas_to_64_and_preserves_attention_flags() {
        let mut r = timed_request(5, 720, "scenic train");
        r.steps = 16;
        r.advanced.attention = crate::model::AttentionMode::Sol;
        r.advanced.attention_int8 = true;
        r.advanced.draft_steps = 10;
        let base = internal(&r).unwrap();
        assert_eq!((base.width, base.height), (1280, 768));
        assert_eq!(base.advanced.attention, crate::model::AttentionMode::Sol);
        assert!(base.advanced.attention_int8);
        assert_eq!(base.advanced.draft_steps, 10);

        r.advanced.draft_steps = 0;
        let dense = internal(&r).unwrap();
        assert_eq!((dense.width, dense.height), (1280, 736));
    }
}
