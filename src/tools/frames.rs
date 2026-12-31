use super::{ffmpeg, video_input};
use std::{
    path::Path,
    process::{Command, Stdio},
};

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

#[cfg(test)]
mod tests {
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
}
