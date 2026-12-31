//! Process, FFmpeg, and media-probe helpers shared by workflow modules.
use crate::model::Request;
use serde::Deserialize;
use std::{
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::OnceLock,
};

pub fn file(p: &Path) -> bool {
    p.metadata().is_ok_and(|m| m.is_file() && m.len() > 0)
}

pub fn executable(p: &Path) -> bool {
    p.is_absolute()
        && p.metadata()
            .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

pub fn local_tool(name: &str) -> Result<PathBuf, String> {
    ["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin"]
        .iter()
        .map(|d| Path::new(d).join(name))
        .find(|p| executable(p))
        .ok_or_else(|| tr!("advanced.01", @name = name))
}

/// Installed Apple silicon chip and unified memory, read once per process.
/// Used for diagnostics only; it is not a compatibility gate.
#[derive(Debug, Clone)]
pub struct Hardware {
    pub chip: String,
    pub memory_bytes: u64,
}

impl Hardware {
    pub fn memory_gb(&self) -> u64 {
        (self.memory_bytes + (1 << 29)) >> 30
    }

    /// Apple's Metal tensor operations / GPU Neural Accelerators (matrix units)
    /// start with M5-class chips. M1-M4 use the engine's MPS/FP32 fallback.
    pub fn supports_tensor_ops(&self) -> bool {
        chip_generation(&self.chip).is_some_and(|generation| generation >= 5)
    }

    pub fn label(&self) -> String {
        format!("{} · {} GB unified memory", self.chip, self.memory_gb())
    }
}

fn sysctl(name: &str) -> Option<String> {
    #[cfg(target_os = "macos")]
    {
        let output = Command::new("/usr/sbin/sysctl")
            .args(["-n", name])
            .output()
            .ok()?;
        if !output.status.success() {
            return None;
        }
        let value = String::from_utf8(output.stdout).ok()?;
        let value = value.trim();
        (!value.is_empty()).then(|| value.to_owned())
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = name;
        None
    }
}

pub fn hardware() -> Option<&'static Hardware> {
    static HARDWARE: OnceLock<Option<Hardware>> = OnceLock::new();
    HARDWARE
        .get_or_init(|| {
            let chip = sysctl("machdep.cpu.brand_string")?;
            let memory_bytes = sysctl("hw.memsize")?.parse().ok()?;
            Some(Hardware { chip, memory_bytes })
        })
        .as_ref()
}

fn chip_generation(chip: &str) -> Option<u32> {
    let rest = chip.strip_prefix("Apple M")?;
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok()
}
pub(crate) fn input<'a>(
    p: Option<&'a Path>,
    extensions: &[&str],
    name: &str,
) -> Result<&'a Path, String> {
    p.filter(|p| {
        p.is_absolute()
            && file(p)
            && p.extension()
                .and_then(|v| v.to_str())
                .is_some_and(|e| extensions.iter().any(|ext| e.eq_ignore_ascii_case(ext)))
    })
    .ok_or_else(|| tr!("advanced.02", @name = name, extensions.join(" / ")))
}
pub fn source(r: &Request) -> Result<&Path, String> {
    input(
        r.advanced.source.as_deref(),
        if r.mode.upscale() || r.mode == crate::model::Mode::Repaint {
            &["mp4", "mov", "m4v", "png", "jpg", "jpeg"]
        } else {
            &["mp4", "mov", "m4v"]
        },
        tr!("advanced.03"),
    )
}
pub fn mask(r: &Request) -> Result<&Path, String> {
    input(
        r.advanced.mask.as_deref(),
        &["png", "jpg", "jpeg", "mp4", "mov", "m4v"],
        tr!("advanced.04"),
    )
}

pub fn execute(c: &mut Command, stage: &str) -> Result<(), String> {
    let rc = c
        .stdin(Stdio::null())
        .status()
        .map_err(|e| tr!("common.stage_error", @stage = stage, @detail = e))?;
    if rc.success() {
        Ok(())
    } else {
        Err(tr!("common.stage_error", @stage = stage, @detail = rc))
    }
}
pub fn ffmpeg() -> Result<Command, String> {
    let mut c = Command::new(local_tool("ffmpeg")?);
    c.args([
        "-hide_banner",
        "-v",
        "error",
        "-nostdin",
        "-n",
        "-filter_complex_threads",
        "1",
    ]);
    Ok(c)
}
pub fn video_input(c: &mut Command, p: &Path) {
    c.args(["-protocol_whitelist", "file", "-f", "mov", "-i"])
        .arg(p);
}

pub(crate) fn is_image_path(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ["png", "jpg", "jpeg"].contains(&ext.to_ascii_lowercase().as_str()))
}

/// Read one FFmpeg frame without a shared output path. Close the pipe on
/// overflow and always reap the child, even on a read error.
pub(crate) fn read_frame(c: &mut Command, stage: &str, limit: usize) -> Result<Vec<u8>, String> {
    use std::io::Read;
    let failure = |e: std::io::Error| tr!("common.stage_error", @stage = stage, @detail = e);
    let mut child = c
        .arg("pipe:1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(failure)?;
    let mut bytes = Vec::new();
    let read = child
        .stdout
        .take()
        .unwrap()
        .take((limit as u64).saturating_add(1))
        .read_to_end(&mut bytes);
    if read.is_err() || bytes.len() > limit {
        let _ = child.kill();
    }
    let status = child.wait().map_err(failure)?;
    read.map_err(failure)?;
    if !status.success() {
        return Err(tr!("common.stage_error", @stage = stage, @detail = status));
    }
    if bytes.is_empty() || bytes.len() > limit {
        let detail = format!("invalid frame size: {} bytes (limit {limit})", bytes.len());
        return Err(tr!("common.stage_error", @stage = stage, @detail = detail));
    }
    Ok(bytes)
}

pub(crate) fn read_rgb_frame(
    c: &mut Command,
    stage: &str,
    width: u32,
    height: u32,
) -> Result<Vec<u8>, String> {
    // P6 header + packed RGB. Force 8-bit samples even for HDR inputs.
    c.args([
        "-frames:v",
        "1",
        "-f",
        "image2pipe",
        "-c:v",
        "ppm",
        "-pix_fmt",
        "rgb24",
    ]);
    let limit = (width as usize * height as usize)
        .checked_mul(3)
        .and_then(|n| n.checked_add(64))
        .ok_or_else(|| tr!("mask.invalid_canvas").to_string())?;
    read_frame(c, stage, limit)
}

/// Limit the comparison preview, not the original or the generated output.
pub fn extract_frame(video: &Path) -> Result<Vec<u8>, String> {
    const EDGE: u32 = 2048;
    let mut c = ffmpeg()?;
    video_input(&mut c, video);
    c.arg("-vf").arg(format!(
        "scale=w='min(iw,{EDGE})':h='min(ih,{EDGE})':force_original_aspect_ratio=decrease"
    ));
    read_rgb_frame(&mut c, tr!("advanced.14"), EDGE, EDGE)
}
pub fn seconds(frames: u32) -> String {
    format!("{:.9}", f64::from(frames) / 24.)
}
#[derive(Deserialize, Debug)]
pub struct Stream {
    pub codec_type: String,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub avg_frame_rate: Option<String>,
    pub nb_frames: Option<String>,
    pub duration: Option<String>,
}
#[derive(Deserialize)]
pub struct Probe {
    streams: Vec<Stream>,
}
impl Probe {
    pub fn video(&self) -> Result<&Stream, String> {
        self.streams
            .iter()
            .find(|s| s.codec_type == "video")
            .ok_or_else(|| tr!("advanced.15").into())
    }
    pub fn audio(&self) -> Option<&Stream> {
        self.streams.iter().find(|s| s.codec_type == "audio")
    }
}
pub fn probe(p: &Path) -> Result<Probe, String> {
    let mut c = Command::new(local_tool("ffprobe")?);
    c.args([
        "-v",
        "error",
        "-show_entries",
        "stream=codec_type,width,height,avg_frame_rate,nb_frames,duration",
        "-of",
        "json",
    ]);
    video_input(&mut c, p);
    let o = c.output().map_err(|e| e.to_string())?;
    if !o.status.success() {
        return Err(tr!(
            "advanced.16",
            p.display(),
            String::from_utf8_lossy(&o.stderr)
        ));
    }
    serde_json::from_slice(&o.stdout).map_err(|e| e.to_string())
}
impl Stream {
    pub fn frames(&self) -> Result<u32, String> {
        self.nb_frames
            .as_deref()
            .and_then(|n| n.parse::<u32>().ok())
            .filter(|n| *n > 0)
            .ok_or_else(|| tr!("advanced.17").into())
    }
    pub fn duration(&self) -> Result<f64, String> {
        self.duration
            .as_deref()
            .and_then(|n| n.parse::<f64>().ok())
            .filter(|n| n.is_finite() && *n > 0.)
            .ok_or_else(|| tr!("advanced.18").into())
    }
    pub fn size(&self) -> Result<(u32, u32), String> {
        self.width
            .zip(self.height)
            .filter(|(w, h)| *w > 0 && *h > 0)
            .ok_or_else(|| tr!("advanced.19").into())
    }
}

/// A boundary rounding in a long filter chain can leave a result a little
/// away from the plan. Keep those usable: the measured stream becomes the
/// source of truth instead of discarding hours of rendering. The grace is
/// 5% of the planned frames (at least 2 frames); wider misses still fail.
const FRAME_DRIFT_PERCENT: u32 = 5;
const FRAME_DRIFT_MIN_FRAMES: u32 = 2;
fn frame_drift_limit(planned: u32) -> u32 {
    (planned.saturating_mul(FRAME_DRIFT_PERCENT) / 100).max(FRAME_DRIFT_MIN_FRAMES)
}
fn frame_count_within_tolerance(actual: u32, planned: u32) -> bool {
    actual.abs_diff(planned) <= frame_drift_limit(planned)
}

pub fn inspect(p: &Path, r: &Request, audio: bool) -> Result<(), String> {
    let m = probe(p)?;
    let v = m.video()?;
    let size = v.size()?;
    let frames = v.frames()?;
    let fps = v.avg_frame_rate.as_deref();
    if size != (r.width, r.height)
        || fps != Some("24/1")
        || !frame_count_within_tolerance(frames, r.frames)
    {
        // Keep the user-facing message short, but record the actual stream
        // values so a rare encoder/filter frame-count mismatch is diagnosable.
        eprintln!(
            "inspect: {}: expected {}x{}, {} frames at 24/1 fps; got {}x{}, {} frames at {} fps",
            p.display(),
            r.width,
            r.height,
            r.frames,
            size.0,
            size.1,
            frames,
            fps.unwrap_or("?")
        );
        return Err(tr!("advanced.20", p.display()));
    }
    if frames != r.frames {
        eprintln!(
            "inspect: {}: measured {} frames, plan {}; continuing with the actual frame count ({} frame(s) drift)",
            p.display(),
            frames,
            r.frames,
            frames.abs_diff(r.frames)
        );
    }
    if audio
        && m.audio().is_none_or(|a| {
            a.duration()
                .map_or(true, |d| (d - f64::from(frames) / 24.).abs() > 0.125)
        })
    {
        return Err(tr!("advanced.21").into());
    }
    Ok(())
}

pub fn video_filter(r: &Request) -> String {
    format!(
        "trim=end_frame={},setpts=PTS-STARTPTS,crop={}:{},setsar=1",
        r.frames, r.width, r.height
    )
}
/// A timed first/last-frame request is generated on the engine's 17n+5 grid,
/// which can be a few frames longer than the requested delivery length.
/// Re-time the grid to the delivery frame count so the conditioned last frame
/// lands on the last exported frame instead of being trimmed away.
pub fn delivery_video_filter(r: &Request, source_frames: u32) -> String {
    if r.mode == crate::model::Mode::FirstLast && source_frames > r.frames && r.frames > 1 {
        format!(
            // Normalize the MP4 timebase first: mmh3 writes a 1/24 s timebase, and
            // setpts rounding to that coarse grid can drop a frame after fps=24.
            "settb=1/1000000,setpts=PTS*{}/{},fps=24,{}",
            r.frames - 1,
            source_frames - 1,
            video_filter(r)
        )
    } else {
        video_filter(r)
    }
}
pub fn audio_filter(r: &Request) -> String {
    format!(
        "aresample=48000,apad,atrim=end_sample={},asetpts=N/SR/TB",
        r.frames * 2000
    )
}

/// Resolution-aware H.264 VideoToolbox target bitrate so 720p/1080p/4K outputs
/// do not lose fine detail to a fixed 480p bitrate budget.
pub fn video_bitrate(width: u32, height: u32, intermediate: bool) -> &'static str {
    let pixels = u64::from(width) * u64::from(height);
    if intermediate {
        if pixels > 2_300_000 {
            "100M"
        } else if pixels > 1_100_000 {
            "56M"
        } else if pixels > 500_000 {
            "36M"
        } else {
            "24M"
        }
    } else if pixels > 2_300_000 {
        "55M"
    } else if pixels > 1_100_000 {
        "28M"
    } else if pixels > 500_000 {
        "18M"
    } else {
        "12M"
    }
}

/// Replace or mix the audio track of an existing video without re-encoding video.
/// When `mix_volume` is `None`, the external audio replaces the original track.
/// When `mix_volume` is `Some(vol)` and the video already has audio, the two tracks
/// are mixed together with the external track scaled by `vol` (clamped to `0.0..=2.0`).
pub fn remux_audio(
    video: &Path,
    audio: &Path,
    out: &Path,
    mix_volume: Option<f32>,
) -> Result<(), String> {
    let meta = probe(video)?;
    let has_audio = meta.audio().is_some();
    let duration = meta
        .video()?
        .duration
        .as_deref()
        .and_then(|s| s.parse::<f64>().ok())
        .unwrap_or(0.0);
    if !duration.is_finite() || duration <= 0.0 {
        return Err(tr!("audio.invalid_video").into());
    }
    let mut cmd = ffmpeg()?;
    video_input(&mut cmd, video);
    cmd.args(["-protocol_whitelist", "file", "-i"]).arg(audio);
    if let Some(vol) = mix_volume.filter(|_| has_audio) {
        let vol = if vol.is_finite() {
            vol.clamp(0.0, 2.0)
        } else {
            1.0
        };
        let graph = format!(
            "[0:a:0]aresample=48000,aformat=sample_fmts=fltp:channel_layouts=stereo[base];\
             [1:a:0]aresample=48000,aformat=sample_fmts=fltp:channel_layouts=stereo,volume={vol:.3},apad[ext];\
             [base][ext]amix=inputs=2:duration=first:dropout_transition=0:normalize=0,alimiter=limit=0.95[aout]"
        );
        cmd.args(["-filter_complex", &graph, "-map", "0:v:0", "-map", "[aout]"]);
    } else {
        cmd.args([
            "-map",
            "0:v:0",
            "-map",
            "1:a:0",
            "-af",
            "aresample=48000,aformat=sample_fmts=fltp:channel_layouts=stereo,apad",
        ]);
    }
    if let Some(parent) = out.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    cmd.args([
        "-c:v",
        "copy",
        "-c:a",
        "aac",
        "-b:a",
        "192k",
        "-ar",
        "48000",
        "-ac",
        "2",
        "-t",
        &format!("{duration:.6}"),
        "-movflags",
        "+faststart",
    ])
    .arg(out);
    execute(&mut cmd, tr!("audio.remux_error"))?;
    let checked = probe(out)?;
    if checked.audio().is_none() || checked.video().is_err() {
        return Err(tr!("audio.remux_error").into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::video_bitrate;

    #[test]
    fn preview_frame_pipe_rejects_empty_oversize_and_failed_processes() {
        use std::process::Command;
        let read = |script: &str| {
            super::read_frame(Command::new("/bin/sh").args(["-c", script]), "preview", 3)
        };
        assert_eq!(read("printf abc").unwrap(), b"abc");
        assert!(read("true").is_err());
        assert!(read("printf abcd").is_err());
        assert!(read("printf abc; exit 1").is_err());
    }

    #[test]
    fn tensor_ops_are_limited_to_m5_and_later_chips() {
        use super::chip_generation;
        assert_eq!(chip_generation("Apple M1"), Some(1));
        assert_eq!(chip_generation("Apple M1 Pro"), Some(1));
        assert_eq!(chip_generation("Apple M2 Ultra"), Some(2));
        assert_eq!(chip_generation("Apple M4"), Some(4));
        assert_eq!(chip_generation("Apple M5 Pro"), Some(5));
        assert_eq!(chip_generation("Apple M6"), Some(6));
        assert_eq!(chip_generation("Unknown"), None);
        assert!(
            !super::Hardware {
                chip: "Apple M1 Pro".into(),
                memory_bytes: 32 << 30,
            }
            .supports_tensor_ops()
        );
        assert!(
            super::Hardware {
                chip: "Apple M5 Pro".into(),
                memory_bytes: 64 << 30,
            }
            .supports_tensor_ops()
        );
    }

    #[test]
    fn video_bitrate_scales_with_resolution() {
        assert_eq!(video_bitrate(854, 480, false), "12M");
        assert_eq!(video_bitrate(1280, 720, false), "18M");
        assert_eq!(video_bitrate(1920, 1080, false), "28M");
        assert_eq!(video_bitrate(3840, 2160, false), "55M");
        assert_eq!(video_bitrate(3840, 2160, true), "100M");
    }

    #[test]
    fn hardware_label_reports_the_running_mac() {
        let Some(h) = super::hardware() else { return };
        assert!(!h.chip.is_empty());
        assert!(h.memory_bytes >= (1 << 30));
        assert!(h.label().contains(&h.chip));
        assert_eq!(h.memory_gb(), (h.memory_bytes + (1 << 29)) >> 30);
    }

    #[test]
    fn small_frame_count_drift_uses_the_measured_stream() {
        use super::{frame_count_within_tolerance, frame_drift_limit};
        assert!(frame_count_within_tolerance(480, 480));
        assert!(frame_count_within_tolerance(479, 480));
        assert!(frame_count_within_tolerance(482, 480));
        assert!(frame_count_within_tolerance(478, 480));
        assert_eq!(frame_drift_limit(480), 24);
        assert!(frame_count_within_tolerance(456, 480));
        assert!(frame_count_within_tolerance(504, 480));
        assert!(!frame_count_within_tolerance(455, 480));
        assert!(!frame_count_within_tolerance(505, 480));
        assert_eq!(frame_drift_limit(120), 6);
        assert_eq!(frame_drift_limit(10), 2);
        assert!(!frame_count_within_tolerance(10, 22));
    }

    #[test]
    fn inspect_accepts_a_small_drift_but_not_a_wider_miss() {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/av64.mp4");
        let mut request = crate::model::Request {
            width: 64,
            height: 64,
            frames: 11,
            ..Default::default()
        };
        super::inspect(&p, &request, true).unwrap();
        request.frames = 12;
        super::inspect(&p, &request, true).unwrap();
        request.frames = 13;
        assert!(super::inspect(&p, &request, true).is_err());
    }

    #[test]
    fn remux_audio_replaces_and_mixes_without_reencoding_video() {
        if super::local_tool("ffmpeg").is_err() || super::local_tool("ffprobe").is_err() {
            return;
        }
        let fixture =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/av64.mp4");
        let dir = std::env::temp_dir().join(format!("metis-remux-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let tone = dir.join("tone.wav");
        let mut synth = super::ffmpeg().unwrap();
        synth
            .args(["-f", "lavfi", "-i", "sine=frequency=440:duration=0.5"])
            .arg(&tone);
        super::execute(&mut synth, "gen tone").unwrap();

        let dubbed = dir.join("dubbed.mp4");
        super::remux_audio(&fixture, &tone, &dubbed, None).unwrap();
        let meta = super::probe(&dubbed).unwrap();
        assert!(meta.video().is_ok());
        assert!(meta.audio().is_some());

        let mixed = dir.join("mixed.mp4");
        super::remux_audio(&fixture, &tone, &mixed, Some(0.8)).unwrap();
        let meta = super::probe(&mixed).unwrap();
        assert!(meta.video().is_ok());
        assert!(meta.audio().is_some());
        let video_hash = |path: &std::path::Path| -> String {
            let out = std::process::Command::new(super::local_tool("ffmpeg").unwrap())
                .args(["-v", "error", "-i"])
                .arg(path)
                .args([
                    "-map", "0:v:0", "-c", "copy", "-f", "hash", "-hash", "sha256", "-",
                ])
                .output()
                .unwrap();
            assert!(out.status.success());
            String::from_utf8(out.stdout).unwrap()
        };
        assert_eq!(video_hash(&fixture), video_hash(&dubbed));
        assert_eq!(video_hash(&fixture), video_hash(&mixed));

        std::fs::remove_dir_all(&dir).unwrap();
    }
}
