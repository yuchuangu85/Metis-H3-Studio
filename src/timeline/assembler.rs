//! Assemble rendered clips with bounded FFmpeg inputs and exact cut points.
use crate::{
    model::Request,
    tools::{execute, ffmpeg, inspect, video_input},
};
use std::{
    fs,
    path::{Path, PathBuf},
};

const BATCH: usize = 8;

pub(super) fn assemble(
    mut clips: Vec<(PathBuf, u32)>,
    r: &Request,
    work: &Path,
    out: &Path,
) -> Result<(), String> {
    if clips.len() == 1 {
        return fs::rename(&clips[0].0, out).map_err(|e| e.to_string());
    }
    // Make cuts between shots, without carrying motion/audio latents across cuts.
    // Cap the number of simultaneous FFmpeg decoders while retaining exact frame counts.
    if clips.len() > BATCH {
        let mut groups = Vec::new();
        for (i, group) in clips.chunks(BATCH).enumerate() {
            let p = work.join(format!("timeline-{i}.mov"));
            let frames = concat(group, r, &p, true)?;
            groups.push((p, frames));
        }
        clips = groups;
    }
    concat(&clips, r, out, false)?;
    Ok(())
}

fn concat(
    clips: &[(PathBuf, u32)],
    r: &Request,
    out: &Path,
    intermediate: bool,
) -> Result<u32, String> {
    let mut cmd = ffmpeg()?;
    let mut graph = String::new();
    let mut pads = String::new();
    let mut frames = 0;
    for (i, (path, n)) in clips.iter().enumerate() {
        video_input(&mut cmd, path);
        let samples = n * 2000;
        graph += &format!(
            "[{i}:v:0]trim=end_frame={n},crop={}:{},setsar=1,settb=1/24,setpts=N,format=yuv420p[v{i}];[{i}:a:0]aresample=48000,aformat=sample_fmts=fltp:channel_layouts=stereo,apad,atrim=end_sample={samples},asetpts=N/SR/TB[a{i}];",
            r.width, r.height
        );
        pads += &format!("[v{i}][a{i}]");
        frames += n;
    }
    graph += &format!(
        "{pads}concat=n={}:v=1:a=1[v][a];[v]settb=1/24,setpts=N[video]",
        clips.len()
    );
    let bitrate = crate::tools::video_bitrate(r.width, r.height, intermediate);
    cmd.args([
        "-filter_complex",
        &graph,
        "-map",
        "[video]",
        "-map",
        "[a]",
        "-c:v",
        "h264_videotoolbox",
        "-profile:v",
        "high",
        "-b:v",
        bitrate,
        "-pix_fmt",
        "yuv420p",
        "-c:a",
        if intermediate { "pcm_s16le" } else { "aac" },
    ]);
    if !intermediate {
        cmd.args(["-b:a", "192k", "-movflags", "+faststart"]);
    }
    cmd.arg(out);
    execute(&mut cmd, tr!("timeline.join"))?;
    let mut expected = r.clone();
    expected.frames = if intermediate { frames } else { r.frames };
    inspect(out, &expected, true)?;
    Ok(frames)
}
