//! Local-only multi-stage jobs. Helpers inherit the queue-owned process group.
use crate::backend::{self, Mode, Request, Settings};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Options {
    pub duration_seconds: Option<u32>,
    pub ref_strength: u32,
    pub extra_modules: Vec<(PathBuf, u32)>,
    pub denoise: u32,
    pub facefix: bool,
    pub viggle_edit: bool,
    pub post_upscale: Option<Mode>,
    pub source: Option<PathBuf>,
    pub mask: Option<PathBuf>,
    pub pins: String,
    pub keyframe_until: u32,
    pub joint_window: bool,
    pub window: u32,
    pub overlap: u32,
    pub scale: u32,
    pub relay_interval: u32,
    pub relay_detail: u32,
    pub sr_window: u32,
    pub tile_size: u32,
    pub tile_overlap: u32,
    pub seed_fp16: bool,
    pub no_color_correct: bool,
    pub helper: Option<PathBuf>,
    pub weights: Option<PathBuf>,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            duration_seconds: None,
            source: None,
            mask: None,
            ref_strength: 100,
            extra_modules: vec![],
            denoise: 100,
            facefix: false,
            viggle_edit: false,
            post_upscale: None,
            pins: String::new(),
            keyframe_until: 90,
            joint_window: false,
            window: 73,
            overlap: 5,
            scale: 2,
            relay_interval: 15,
            relay_detail: 100,
            sr_window: 9,
            tile_size: 256,
            tile_overlap: 32,
            seed_fp16: false,
            no_color_correct: false,
            helper: None,
            weights: None,
        }
    }
}
pub fn local_tool(name: &str) -> Result<PathBuf, String> {
    ["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin"]
        .iter()
        .map(|d| Path::new(d).join(name))
        .find(|p| backend::executable(p))
        .ok_or_else(|| tr!("advanced.01", @name = name))
}
fn input<'a>(p: Option<&'a Path>, extensions: &[&str], name: &str) -> Result<&'a Path, String> {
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
pub fn check(r: &Request) -> Result<(), String> {
    if !(r.mode.upscale() && backend::image_output(r)) {
        local_tool("ffmpeg")?;
        local_tool("ffprobe")?;
    }
    match r.mode {
        Mode::Repaint => {
            source(r)?;
            if r.advanced.facefix && r.advanced.mask.is_none() {
                return Err(tr!("advanced.05").into());
            }
            if r.advanced.mask.is_some() {
                mask(r)?;
            }
            if !(1..=100).contains(&r.advanced.denoise) {
                return Err(tr!("advanced.06").into());
            }
        }
        Mode::LongClip => {
            crate::longclip::check(r)?;
        }
        Mode::Replace | Mode::ViggleSwap => {
            source(r)?;
            if r.references.is_empty()
                || r.references.len() > if r.mode == Mode::ViggleSwap { 9 } else { 1 }
            {
                return Err(tr!("advanced.07").into());
            }
            for p in &r.references {
                input(Some(p), &["png", "jpg", "jpeg"], tr!("advanced.08"))?;
            }
            if r.mode == Mode::ViggleSwap && r.advanced.keyframe_until > 100 {
                return Err(tr!("advanced.09").into());
            }
            if r.mode == Mode::ViggleSwap && !r.advanced.pins.trim().is_empty() {
                let parts: Vec<_> = r.advanced.pins.split(',').map(str::trim).collect();
                let mut used = std::collections::HashSet::new();
                if parts.len() != r.references.len()
                    || parts.iter().any(|s| {
                        *s != "none"
                            && s.parse::<u32>()
                                .ok()
                                .is_none_or(|n| n >= r.frames || !used.insert(n))
                    })
                    || used.is_empty()
                {
                    return Err(tr!("advanced.10").into());
                }
            }
        }
        Mode::SeedVR2 | Mode::RelayVSR => {
            source(r)?;
            crate::upscale::check(r)?
        }
        _ => return Err(tr!("advanced.11").into()),
    };
    Ok(())
}
pub fn dispatch(s: &Settings, r: &Request, out: &Path) -> Result<Command, String> {
    let spec = out.with_file_name("workflow.json");
    fs::write(
        &spec,
        serde_json::to_vec(&(s, r)).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    let mut c = Command::new(std::env::current_exe().map_err(|e| e.to_string())?);
    c.arg("--local-workflow")
        .arg(spec)
        .arg(out)
        .env("METIS_LOCALE", crate::i18n::current());
    Ok(c)
}
pub fn run(spec: &Path, out: &Path) -> Result<(), String> {
    let (s, r): (Settings, Request) =
        serde_json::from_slice(&fs::read(spec).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
    if (!r.mode.workflow()
        && !matches!(r.mode, Mode::RefModVideo | Mode::TextVideo)
        && r.advanced.post_upscale.is_none())
        || out.exists()
    {
        return Err(tr!("advanced.12").into());
    }
    backend::preflight(&s, &r)?;
    let scratch = out.with_file_name("parts");
    fs::create_dir(&scratch).map_err(|e| e.to_string())?;
    if let Some(mode) = r.advanced.post_upscale {
        let mut base = r.clone();
        base.advanced.post_upscale = None;
        let input = scratch.join(format!("generated.{}", backend::extension(&base)));
        run_stage(&s, &base, &scratch, &input)?;
        crate::media::validate(
            &input,
            backend::image_output(&base),
            !backend::image_output(&base),
            base.width,
            base.height,
            Some(&scratch.join("source-preview.jpg")),
        )?;
        let post = post_request(&base, mode, input)?;
        return crate::upscale::run(&post, &scratch, out);
    }
    run_stage(&s, &r, &scratch, out)
}
pub fn post_request(r: &Request, mode: Mode, source: PathBuf) -> Result<Request, String> {
    if !mode.upscale() || r.mode.upscale() || r.mode == Mode::RefModBake {
        return Err(tr!("advanced.13").into());
    }
    let mut post = r.clone();
    post.mode = mode;
    post.advanced.duration_seconds = None;
    post.advanced.post_upscale = None;
    post.advanced.source = Some(source);
    Ok(post)
}
fn run_stage(s: &Settings, r: &Request, scratch: &Path, out: &Path) -> Result<(), String> {
    match r.mode {
        Mode::TextVideo if r.advanced.duration_seconds.is_some() => {
            crate::timed::run(s, r, scratch, out)
        }
        Mode::Repaint | Mode::Replace | Mode::ViggleSwap => crate::repaint::run(s, r, scratch, out),
        Mode::LongClip => crate::longclip::run(s, r, scratch, out),
        Mode::SeedVR2 | Mode::RelayVSR => crate::upscale::run(r, scratch, out),
        _ => execute(&mut backend::engine_command(s, r, out)?, tr!("advanced.14")),
    }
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
