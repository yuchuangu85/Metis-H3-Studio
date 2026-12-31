use crate::{
    backend,
    model::{Mode, Options, Request, Settings},
    tools::*,
};
use std::path::{Path, PathBuf};

pub fn plan(r: &Request) -> Result<Vec<(u32, u32)>, String> {
    let (total, w, k) = (r.frames, r.advanced.window, r.advanced.overlap);
    let grid = |x: u32| x >= 5 && (x - 5).is_multiple_of(17);
    if !grid(total) || !grid(w) || !grid(k) || total <= w || w <= k || w > 1025 {
        return Err(tr!("longclip.01").into());
    }
    let mut v = vec![(0, w)];
    let mut end = w;
    while end < total {
        let limit = if r.advanced.joint_window { 16 } else { 64 };
        if v.len() == limit {
            return Err(tr!("longclip.02", @limit = limit));
        }
        let start = end - k;
        let n = w.min(total - start);
        v.push((start, n));
        end = start + n;
    }
    Ok(v)
}
fn beats(prompt: &str) -> Result<Vec<&str>, String> {
    let v: Vec<_> = prompt.split("||").map(str::trim).collect();
    if v.iter().any(|s| s.is_empty()) {
        return Err(tr!("longclip.03").into());
    }
    Ok(v)
}
/// The windows mmh3's joint plan evaluates: full-length windows whose starts advance by
/// `window - overlap`, with the last window clamped to the clip end.
fn joint_spans(total: u32, window: u32, overlap: u32) -> Vec<(u32, u32)> {
    let mut spans = Vec::new();
    let mut start = 0;
    loop {
        spans.push((start, window));
        if start + window == total {
            break;
        }
        start = (start + window - overlap).min(total - window);
    }
    spans
}
/// ComfyUI's `split_conds_to_windows`: prompts divide the clip into equal time bands and
/// each window takes the prompt of the band its centre falls in. The band count follows
/// the prompt count, not the window count, so a bunched tail can leave a band unused.
fn prompt_bands(beats: &[&str], spans: &[(u32, u32)], total: u32) -> Vec<String> {
    let bands = beats.len() as u128;
    let total = u128::from(total.max(1));
    spans
        .iter()
        .map(|&(start, frames)| {
            // Twice the centre, kept integral.
            let centre2 = u128::from(start) * 2 + u128::from(frames);
            let band = ((centre2 * bands) / (2 * total)) as usize;
            beats[band.min(beats.len() - 1)].to_owned()
        })
        .collect()
}
pub fn check(r: &Request) -> Result<(), String> {
    let windows = plan(r)?;
    let b = beats(&r.prompt)?;
    // Joint windows take a single prompt for every window or `||` parts divided into
    // equal time bands. The relay still needs one prompt segment per window.
    if !r.advanced.joint_window && b.len() != windows.len() {
        return Err(tr!("longclip.03").into());
    }
    if r.advanced.joint_window {
        let time = (u64::from(r.frames) - 5) / 17 * 5 + 2;
        let bytes = time
            .checked_mul(u64::from(r.width / 16) * u64::from(r.height / 16))
            .and_then(|v| v.checked_mul(24 * 4));
        if bytes.is_none_or(|n| n > 512 * 1024 * 1024) {
            return Err(tr!("longclip.05").into());
        }
    }
    Ok(())
}
/// Pick the smallest native window that lets the clip run as a single joint
/// timeline. Larger windows trade attention cost for covering long clips
/// without falling back to replaying the same prompt in separate windows.
pub fn fit_joint_window(r: &Request) -> Result<u32, String> {
    let mut window = 124;
    while window <= 1025 && window < r.frames {
        let mut candidate = r.clone();
        candidate.advanced.window = window;
        candidate.advanced.joint_window = true;
        if plan(&candidate).is_ok() {
            check(&candidate)?;
            return Ok(window);
        }
        window += 17;
    }
    Err(tr!("longclip.02", @limit = 16))
}
/// Sampling shared by timed grids and relay parts. Delivery, windows and
/// mode-specific recipes belong to the caller, not the derived part mode.
pub(crate) fn sampling_options(options: Options) -> Options {
    Options {
        attention: options.attention,
        attention_int8: options.attention_int8,
        sampler: options.sampler,
        lora_scale: options.lora_scale,
        extra_loras: options.extra_loras,
        ..Default::default()
    }
}

pub fn run(s: &Settings, r: &Request, work: &Path, out: &Path) -> Result<(), String> {
    run_to(
        s,
        r,
        work,
        out,
        None,
        &mut crate::engine_session::EngineSession::new(!r.advanced.joint_window, s),
    )
}
/// Apply the requested delivery crop and trim in the last encode, not in every sampling window.
pub fn run_to(
    s: &Settings,
    r: &Request,
    work: &Path,
    out: &Path,
    delivery: Option<&Request>,
    session: &mut crate::engine_session::EngineSession,
) -> Result<(), String> {
    check(r)?;
    if r.advanced.joint_window {
        let engine_out = if delivery.is_some() {
            work.join("joint.mp4")
        } else {
            out.to_path_buf()
        };
        let mut c = backend::engine_command(s, r, &engine_out)?;
        c.arg("--metis-joint-window")
            .arg(r.advanced.window.to_string())
            .arg("--metis-overlap")
            .arg(r.advanced.overlap.to_string());
        let prompt_beats = beats(&r.prompt)?;
        if prompt_beats.len() > 1 {
            // One prompt per window, chosen by each window's centre time band.
            let spans = joint_spans(r.frames, r.advanced.window, r.advanced.overlap);
            let per_window = prompt_bands(&prompt_beats, &spans, r.frames);
            c.arg("--metis-window-prompts")
                .arg(serde_json::to_string(&per_window).map_err(|e| e.to_string())?);
        }
        session.execute(s, c, tr!("longclip.06"))?;
        if let Some(target) = delivery {
            // Joint inference works on the engine's native grid. The timed
            // delivery still needs the exact output canvas and frame count.
            return merge(&[engine_out], &[(0, r.frames)], r, Some(target), out, false);
        }
        return inspect(&engine_out, r, true);
    }
    let spans = plan(r)?;
    let beats = beats(&r.prompt)?;
    let mut files: Vec<PathBuf> = vec![];
    for (i, &(_, n)) in spans.iter().enumerate() {
        leprintln!("longclip.07", @n = n, i + 1, spans.len());
        let mut part = r.clone();
        part.advanced = sampling_options(part.advanced);
        part.frames = n;
        part.prompt = beats[i].to_string();
        if i > 0 {
            part.first = None;
        }
        part.seed = part.seed.wrapping_add(i as u64);
        if i + 1 < spans.len() {
            part.last = None;
        }
        part.mode = if r.mode == Mode::Reference {
            Mode::Reference
        } else if part.first.is_some() || part.last.is_some() {
            Mode::FirstLast
        } else {
            Mode::TextVideo
        };
        let p = work.join(format!("part-{i}.mp4"));
        let mut cmd = backend::engine_command(s, &part, &p)?;
        cmd.arg("--metis-overlap")
            .arg(r.advanced.overlap.to_string());
        if i > 0 {
            cmd.arg("--metis-tail-in")
                .arg(work.join(format!("carry-{}.safetensors", i - 1)));
        }
        if i + 1 < spans.len() {
            cmd.arg("--metis-tail-out")
                .arg(work.join(format!("carry-{i}.safetensors")));
        }
        session.execute(s, cmd, tr!("longclip.08"))?;
        if i > 0 {
            std::fs::remove_file(work.join(format!("carry-{}.safetensors", i - 1)))
                .map_err(|e| e.to_string())?;
        }

        inspect(&p, &part, true)?;
        files.push(p);
    }
    leprintln!("longclip.09");
    // Keep the final filter graph bounded: never decode 61 windows at once.
    // Group boundaries retain the original overlap; offsets in each graph start at zero.
    if files.len() <= 8 {
        return merge(&files, &spans, r, delivery, out, false);
    }
    let mut groups = Vec::new();
    let mut group_spans = Vec::new();
    for (i, (paths, range)) in files.chunks(8).zip(spans.chunks(8)).enumerate() {
        let group = work.join(format!("group-{i}.mov"));
        let (last, n) = range[range.len() - 1];
        let start = range[0].0;
        if paths.len() == 1 {
            groups.push(paths[0].clone());
        } else {
            merge(paths, range, r, None, &group, true)?;
            for path in paths {
                std::fs::remove_file(path).map_err(|e| e.to_string())?;
            }
            groups.push(group);
        }
        group_spans.push((start, last + n - start));
    }
    merge(&groups, &group_spans, r, delivery, out, false)
}
fn merge(
    files: &[PathBuf],
    spans: &[(u32, u32)],
    r: &Request,
    delivery: Option<&Request>,
    out: &Path,
    intermediate: bool,
) -> Result<(), String> {
    let mut c = ffmpeg()?;
    let mut filters = vec![];
    for (i, p) in files.iter().enumerate() {
        video_input(&mut c, p);
        filters.push(format!(
            "[{i}:v:0]settb=expr=1/24,setpts=N,format=yuv420p[v{i}]"
        ));
        filters.push(format!("[{i}:a:0]aresample=48000,aformat=sample_fmts=fltp:channel_layouts=stereo,apad,atrim=end_sample={},asetpts=N/SR/TB[a{i}]",spans[i].1*2000));
    }
    let (mut v, mut a) = ("v0".to_owned(), "a0".to_owned());
    for (i, &(start, _)) in spans.iter().enumerate().skip(1) {
        filters.push(format!(
            "[{v}][v{i}]xfade=transition=fade:duration={}:offset={}[mv{i}]",
            seconds(r.advanced.overlap),
            seconds(start - spans[0].0)
        ));
        filters.push(format!(
            "[{a}][a{i}]acrossfade=nb_samples={}[ma{i}]",
            r.advanced.overlap * 2000
        ));
        v = format!("mv{i}");
        a = format!("ma{i}");
    }
    if let Some(target) = delivery {
        filters.push(format!(
            "[{v}]{}[finalv]",
            delivery_video_filter(target, r.frames)
        ));
        filters.push(format!("[{a}]{}[finala]", audio_filter(target)));
        v = "finalv".into();
        a = "finala".into();
    }
    c.arg("-filter_complex")
        .arg(filters.join(";"))
        .arg("-map")
        .arg(format!("[{v}]"))
        .arg("-map")
        .arg(format!("[{a}]"));
    let target_dims = delivery.map_or((r.width, r.height), |d| (d.width, d.height));
    let bitrate = video_bitrate(target_dims.0, target_dims.1, intermediate);
    if intermediate {
        // High-quality intermediate video; PCM avoids cumulative AAC encoder delay.
        c.args([
            "-c:v",
            "h264_videotoolbox",
            "-profile:v",
            "high",
            "-b:v",
            bitrate,
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "pcm_s16le",
        ]);
    } else {
        c.args([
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
        ]);
    }
    c.arg(out);
    execute(&mut c, tr!("longclip.10"))?;
    let mut expected = r.clone();
    let (start, n) = spans[spans.len() - 1];
    expected.frames = start + n - spans[0].0;
    inspect(out, delivery.unwrap_or(&expected), true)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn h3_argv_keeps_relay_sampling_without_text_only_options() {
        use std::{fs, os::unix::fs::PermissionsExt};
        let dir = std::env::temp_dir().join(format!("metis-relay-argv-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let engine = dir.join("engine");
        fs::write(
            &engine,
            r#"#!/bin/sh
printf '%s\n' "$@" > "${0%/*}/args"
exit 1
"#,
        )
        .unwrap();
        fs::set_permissions(&engine, fs::Permissions::from_mode(0o700)).unwrap();
        let settings = Settings {
            engine,
            ..Default::default()
        };
        let mut r = Request {
            mode: Mode::LongClip,
            frames: 39,
            prompt: "one || two".into(),
            lora: Some("a.safetensors".into()),
            ..Default::default()
        };
        r.advanced.window = 22;
        r.advanced.overlap = 5;
        r.advanced.lora_scale = Some(0.5);
        r.advanced.sampler = crate::model::SamplerMode::Renoise;
        r.advanced.attention = crate::model::AttentionMode::Sol;
        r.advanced.sol_turbo = true;
        r.advanced.draft_steps = 2;
        let mut session = crate::engine_session::EngineSession::new(false, &settings);
        run_to(
            &settings,
            &r,
            &dir,
            &dir.join("out.mp4"),
            None,
            &mut session,
        )
        .unwrap_err();
        let argv = fs::read_to_string(dir.join("args")).unwrap();
        fs::remove_dir_all(dir).unwrap();
        let args: Vec<_> = argv.lines().collect();
        for pair in [
            ["--frames", "22"],
            ["--metis-overlap", "5"],
            ["--attention", "sol"],
            ["--sampler", "renoise"],
            ["--lora-strength", "0.5"],
        ] {
            assert!(args.windows(2).any(|w| w == pair), "{pair:?}");
        }
        assert!(args.contains(&"--metis-tail-out"));
        assert!(!args.contains(&"--draft-steps"));
        assert!(!args.contains(&"--sparse-tau"));
    }

    #[test]
    fn joint_shot_uses_the_existing_short_shot_session() {
        use std::{fs, os::unix::fs::PermissionsExt, process::Command};
        let dir = std::env::temp_dir().join(format!("metis-joint-session-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let engine = dir.join("engine");
        // The sentinel response avoids encoding a movie and identifies the exact session.
        fs::write(
            &engine,
            r#"#!/usr/bin/env python3
import struct, sys
if sys.argv[1:] != ["metis-local-session-v1"]:
    sys.exit(2)
print("METIS_LOCAL_SESSION_V1", flush=True)
def number():
    return struct.unpack("<I", sys.stdin.buffer.read(4))[0]
for index in range(2):
    args = [sys.stdin.buffer.read(number()).decode() for _ in range(number())]
    if index == 0 and "--metis-joint-window" not in args:
        print("METIS_LOCAL_OK_V1", flush=True)
    elif index == 1 and args[-4:] == ["--metis-joint-window", "22", "--metis-overlap", "5"]:
        print("METIS_LOCAL_ERROR_V1 joint-on-same-session", flush=True)
    else:
        sys.exit(3)
"#,
        )
        .unwrap();
        fs::set_permissions(&engine, fs::Permissions::from_mode(0o700)).unwrap();
        let settings = Settings {
            engine,
            reuse_model: true,
            ..Default::default()
        };
        let mut session = crate::engine_session::EngineSession::new(true, &settings);
        let mut short = Command::new(&settings.engine);
        short.args(["generate", "--frames", "22"]);
        session.execute(&settings, short, "short").unwrap();
        let mut joint = Request {
            frames: 39,
            prompt: "long shot".into(),
            ..Default::default()
        };
        joint.advanced.joint_window = true;
        joint.advanced.window = 22;
        let error = run_to(
            &settings,
            &joint,
            &dir,
            &dir.join("clip.mp4"),
            None,
            &mut session,
        )
        .unwrap_err();
        drop(session);
        fs::remove_dir_all(dir).unwrap();
        assert!(error.contains("joint-on-same-session"), "{error}");
    }

    #[test]
    fn grid() {
        let mut r = Request {
            frames: 158,
            ..Default::default()
        };
        r.advanced.overlap = 39;
        assert_eq!(
            plan(&r).unwrap(),
            vec![(0, 73), (34, 73), (68, 73), (102, 56)]
        );
        r.frames = u32::MAX;
        assert!(plan(&r).is_err());
    }

    #[test]
    fn relay_requires_one_segment_per_window() {
        let mut r = Request {
            frames: 56,
            ..Default::default()
        };
        r.advanced.window = 22;
        r.advanced.overlap = 5;
        r.prompt = "beat1 || beat2".into();
        assert!(check(&r).is_err());
        r.prompt = "beat1 || beat2 || beat3".into();
        assert!(check(&r).is_ok());
        r.advanced.joint_window = true;
        // Joint windows take any number of `||` parts as equal time bands.
        assert!(check(&r).is_ok());
        r.prompt = "beat1 || beat2".into();
        assert!(check(&r).is_ok());
        r.prompt = "one continuous shot".into();
        assert!(check(&r).is_ok());
    }

    #[test]
    fn joint_prompt_beats_follow_window_centre_time_bands() {
        // The engine's joint plan for a 10 s clip at window 124 / overlap 39.
        let spans = joint_spans(243, 124, 39);
        assert_eq!(spans, vec![(0, 124), (85, 124), (119, 124)]);
        assert_eq!(
            prompt_bands(&["a", "b"], &spans, 243),
            vec!["a", "b", "b"],
            "the second window is already in the second half"
        );

        // A clip whose length is not a window boundary bunches the last windows:
        // 5 windows with 5 prompts leaves band 3 unused, as ComfyUI documents.
        let spans = joint_spans(396, 124, 39);
        assert_eq!(spans.len(), 5);
        assert_eq!(
            prompt_bands(&["0", "1", "2", "3", "4"], &spans, 396),
            vec!["0", "1", "2", "4", "4"]
        );
    }
}
