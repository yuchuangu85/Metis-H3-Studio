//! Process, FFmpeg, and media-probe helpers shared by workflow modules.
use crate::{backend, model::Request};
use serde::Deserialize;
use std::{
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

pub fn local_tool(name: &str) -> Result<PathBuf, String> {
    ["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin"]
        .iter()
        .map(|d| Path::new(d).join(name))
        .find(|p| backend::executable(p))
        .ok_or_else(|| tr!("advanced.01", @name = name))
}
pub(crate) fn input<'a>(
    p: Option<&'a Path>,
    extensions: &[&str],
    name: &str,
) -> Result<&'a Path, String> {
    p.filter(|p| {
        p.is_absolute()
            && backend::file(p)
            && p.extension()
                .and_then(|v| v.to_str())
                .is_some_and(|e| extensions.iter().any(|ext| e.eq_ignore_ascii_case(ext)))
    })
    .ok_or_else(|| tr!("advanced.02", @name = name, extensions.join(" / ")))
}
pub fn source(r: &Request) -> Result<&Path, String> {
    input(
        r.advanced.source.as_deref(),
        if r.mode.upscale() {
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
pub fn inspect(p: &Path, r: &Request, audio: bool) -> Result<(), String> {
    let m = probe(p)?;
    let v = m.video()?;
    if v.size()? != (r.width, r.height)
        || v.frames()? != r.frames
        || v.avg_frame_rate.as_deref() != Some("24/1")
    {
        return Err(tr!("advanced.20", p.display()));
    }
    if audio
        && m.audio().is_none_or(|a| {
            a.duration()
                .map_or(true, |d| (d - f64::from(r.frames) / 24.).abs() > 0.125)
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

#[cfg(test)]
mod tests {
    use super::video_bitrate;

    #[test]
    fn video_bitrate_scales_with_resolution() {
        assert_eq!(video_bitrate(854, 480, false), "12M");
        assert_eq!(video_bitrate(1280, 720, false), "18M");
        assert_eq!(video_bitrate(1920, 1080, false), "28M");
        assert_eq!(video_bitrate(3840, 2160, false), "55M");
        assert_eq!(video_bitrate(3840, 2160, true), "100M");
    }
}
