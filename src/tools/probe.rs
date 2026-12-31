use super::{local_tool, video_input};
use serde::Deserialize;
use std::{path::Path, process::Command};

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
