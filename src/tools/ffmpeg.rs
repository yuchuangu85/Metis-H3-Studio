use super::local_tool;
use std::{path::Path, process::Command};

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

#[cfg(test)]
mod tests {
    use super::{ffmpeg, video_input};
    use std::path::Path;

    #[test]
    fn ffmpeg_keeps_noninteractive_local_mov_input() {
        let mut cmd = ffmpeg().unwrap();
        video_input(&mut cmd, Path::new("/tmp/a b.mov"));
        assert!(cmd.get_args().eq([
            "-hide_banner",
            "-v",
            "error",
            "-nostdin",
            "-n",
            "-filter_complex_threads",
            "1",
            "-protocol_whitelist",
            "file",
            "-f",
            "mov",
            "-i",
            "/tmp/a b.mov",
        ]));
    }
}
