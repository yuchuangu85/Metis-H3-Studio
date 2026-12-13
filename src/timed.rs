//! Delivery frames/pixels are distinct from the H3 sampling grid.
use crate::{
    advanced::{self, execute, ffmpeg, inspect, video_input},
    backend::{self, Mode, Request, Settings},
    longclip,
};
use std::path::Path;

pub const DURATIONS: [u32; 6] = [5, 30, 45, 60, 120, 300];
pub const HEIGHTS: [u32; 3] = [480, 720, 1080];
type Size = (u32, u32);
pub fn sizes(height: u32) -> Result<(Size, Size), String> {
    Ok(match height {
        480 => ((864, 480), (854, 480)),
        720 => ((1280, 736), (1280, 720)),
        1080 => ((1920, 1088), (1920, 1080)),
        _ => return Err("请选择 480p、720p 或 1080p".into()),
    })
}
pub fn grid_frames(seconds: u32) -> Result<u32, String> {
    if !(5..=300).contains(&seconds) {
        return Err("成片时长须为 5–300 的整数秒".into());
    }
    Ok(5 + (seconds * 24 - 5).div_ceil(17) * 17)
}
fn internal(r: &Request) -> Result<Request, String> {
    let seconds = r.advanced.duration_seconds.ok_or("缺少成片时长")?;
    let frames = grid_frames(seconds)?;
    let (canvas, output) = sizes(r.height)?;
    if r.mode != Mode::TextVideo || (r.width, r.height) != output || r.frames != seconds * 24 {
        return Err("定时成片需要文生视频模式以及匹配的输出帧数和尺寸".into());
    }
    let mut base = r.clone();
    base.advanced = Default::default();
    (base.width, base.height) = canvas;
    base.frames = frames;
    if frames > 124 {
        base.mode = Mode::LongClip;
        base.advanced.window = 124;
        base.advanced.overlap = 5;
        base.advanced.joint_window = false;
        longclip::check(&base)?;
    }
    Ok(base)
}
pub fn check(r: &Request) -> Result<(), String> {
    internal(r)?;
    advanced::local_tool("ffmpeg")?;
    advanced::local_tool("ffprobe")?;
    Ok(())
}
pub fn run(s: &Settings, r: &Request, work: &Path, out: &Path) -> Result<(), String> {
    let base = internal(r)?;
    eprintln!(
        "24 fps 成片 {}×{} / {} 帧；H3 画布 {}×{} / {} 帧",
        r.width, r.height, r.frames, base.width, base.height, base.frames
    );
    if base.mode == Mode::LongClip {
        return longclip::run_to(s, &base, work, out, Some(r));
    }
    let path = work.join("grid.mp4");
    execute(
        &mut backend::engine_command(s, &base, &path)?,
        "Metal 文生视频",
    )?;
    inspect(&path, &base, true)?;
    let mut c = ffmpeg()?;
    video_input(&mut c, &path);
    c.args([
        "-vf",
        &video_filter(r),
        "-af",
        &audio_filter(r),
        "-c:v",
        "h264_videotoolbox",
        "-b:v",
        "12M",
        "-pix_fmt",
        "yuv420p",
        "-c:a",
        "aac",
        "-movflags",
        "+faststart",
    ])
    .arg(out);
    execute(&mut c, "按目标时长和画布导出")?;
    inspect(out, r, true)
}
pub fn video_filter(r: &Request) -> String {
    format!(
        "trim=end_frame={},setpts=PTS-STARTPTS,crop={}:{},setsar=1",
        r.frames, r.width, r.height
    )
}
pub fn audio_filter(r: &Request) -> String {
    format!(
        "aresample=48000,apad,atrim=end_sample={},asetpts=N/SR/TB",
        r.frames * 2000
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_duration_fits_bounded_native_windows() {
        for sec in 5..=300 {
            for h in HEIGHTS {
                let (_, (width, height)) = sizes(h).unwrap();
                let mut r = Request {
                    width,
                    height,
                    frames: sec * 24,
                    prompt: "puppet".into(),
                    ..Default::default()
                };
                r.advanced.duration_seconds = Some(sec);
                let base = internal(&r).unwrap();
                assert!(base.frames >= r.frames && base.frames - r.frames < 17);
                assert!((base.frames - 5).is_multiple_of(17));
                assert!(base.width.is_multiple_of(32) && base.height.is_multiple_of(32));
                if sec > 5 {
                    assert!(longclip::plan(&base).unwrap().len() <= 64)
                }
            }
        }
        for sec in [0, 4, 301, u32::MAX] {
            assert!(grid_frames(sec).is_err())
        }
        assert!(sizes(1440).is_err());
    }
}
