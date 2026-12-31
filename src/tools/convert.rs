use super::{execute, ffmpeg, probe, video_input};
use crate::model::Request;
use std::path::Path;

pub fn seconds(frames: u32) -> String {
    format!("{:.9}", f64::from(frames) / 24.)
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
    use crate::tools::local_tool;

    #[test]
    fn video_bitrate_scales_with_resolution() {
        assert_eq!(video_bitrate(854, 480, false), "12M");
        assert_eq!(video_bitrate(1280, 720, false), "18M");
        assert_eq!(video_bitrate(1920, 1080, false), "28M");
        assert_eq!(video_bitrate(3840, 2160, false), "55M");
        assert_eq!(video_bitrate(3840, 2160, true), "100M");
    }

    #[test]
    fn remux_audio_replaces_and_mixes_without_reencoding_video() {
        if local_tool("ffmpeg").is_err() || local_tool("ffprobe").is_err() {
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
            let out = std::process::Command::new(local_tool("ffmpeg").unwrap())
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
