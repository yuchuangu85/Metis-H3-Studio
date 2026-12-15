//! Explicit script time is delivery time, not the H3 latent window grid.
use crate::{
    advanced::{execute, ffmpeg, inspect, video_input},
    backend::{Request, Settings},
    timed,
};
use std::{
    fs,
    path::{Path, PathBuf},
};

const MAX_SHOTS: usize = 64;
const MAX_SECONDS: u32 = 300;
const BATCH: usize = 8;

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Shot {
    pub start: u32,
    pub end: u32,
    pub prompt: String,
}

pub(crate) fn delivery(r: &Request, shot: &Shot, index: usize) -> Request {
    let seconds = shot.end - shot.start;
    let mut delivery = r.clone();
    delivery.prompt.clone_from(&shot.prompt);
    delivery.seed = r.seed.wrapping_add((index as u64) << 16);
    delivery.frames = seconds * 24;
    delivery.advanced.duration_seconds = Some(seconds);
    delivery.advanced.post_upscale = None;
    delivery
}

enum Marker<'a> {
    Header(u32, u32, &'a str),
    Row(u32, u32, &'a str),
    Invalid,
    None,
}

fn clock(s: &str) -> Option<u32> {
    let s = s.trim().trim_end_matches(['秒', 's', 'S']).trim();
    let digits = |x: &str| {
        (!x.is_empty() && x.bytes().all(|c| c.is_ascii_digit()))
            .then(|| x.parse::<u32>().ok())
            .flatten()
    };
    if let Some((m, s)) = s.split_once(':') {
        let seconds = digits(s)?;
        (s.len() == 2 && seconds < 60)
            .then(|| digits(m)?.checked_mul(60)?.checked_add(seconds))
            .flatten()
    } else {
        digits(s)
    }
}

fn range(s: &str) -> Option<(u32, u32)> {
    let (start, end) = s.split_once(['-', '‐', '‑', '‒', '–', '—', '−', '～', '~', '至'])?;
    Some((clock(start)?, clock(end)?))
}

fn looks_timed(field: &str) -> bool {
    let field = field.trim();
    let Some((start, end)) = field.split_once(['-', '‐', '‑', '‒', '–', '—', '−', '～', '~', '至'])
    else {
        return false;
    };
    let start = start.trim();
    let end = end.trim();
    clock(start).is_some()
        && (end.ends_with('秒')
            || end.strip_suffix(['s', 'S']).is_some_and(|v| {
                v.ends_with(char::is_whitespace)
                    || (!v.is_empty() && v.bytes().all(|c| c.is_ascii_digit()))
            })
            || (start.contains(':') && end.contains(':')))
}

fn marker(line: &str) -> Marker<'_> {
    let folded = line.trim_start_matches('#').trim().trim_start_matches("**");
    let shot_header = ["镜头", "鏡頭", "shot ", "scene "]
        .iter()
        .find_map(|prefix| {
            folded
                .get(..prefix.len())
                .filter(|s| s.eq_ignore_ascii_case(prefix))
                .and_then(|_| {
                    let rest = folded[prefix.len()..].trim_start();
                    let after = rest.trim_start_matches(|c: char| c.is_ascii_digit());
                    (after.len() < rest.len()).then_some(after.trim_start())
                })
        });
    if let Some(rest) = shot_header {
        if let Some(field) = rest.strip_prefix(['【', '[', '（', '(']) {
            let Some((value, _)) = field.split_once(['】', ']', '）', ')']) else {
                return Marker::Invalid;
            };
            let (time, name) = value.split_once(['｜', '|']).unwrap_or((value, ""));
            return range(time).map_or(Marker::Invalid, |(a, b)| Marker::Header(a, b, name.trim()));
        }
        if let Some(field) = rest.strip_prefix(['｜', '|']) {
            let field = field.trim().trim_end_matches("**");
            for (at, c) in field.char_indices() {
                if matches!(c, 's' | 'S' | '秒')
                    && let Some((a, b)) = range(&field[..at + c.len_utf8()])
                {
                    let name = field[at + c.len_utf8()..]
                        .trim()
                        .trim_start_matches(['｜', '|', ':', '：'])
                        .trim();
                    return Marker::Header(a, b, name);
                }
            }
            return Marker::Invalid;
        }
    }
    let row = folded.strip_prefix('|').unwrap_or(folded).trim_start();
    if let Some((first, rest)) = row.split_once(['\t', '|', '｜']) {
        if let Some((a, b)) = range(first) {
            return Marker::Row(a, b, rest.trim().trim_end_matches(['|', '｜']).trim_end());
        }
        if looks_timed(first) {
            return Marker::Invalid;
        }
    }
    // Compact inline headers: "0–4s: prompt" or "00:00–00:04: prompt".
    // Require the units or clock form so aspect ratios and counts aren't temporal cues.
    for (idx, _) in folded.match_indices([':', '：']) {
        let time = folded[..idx].trim_end();
        if looks_timed(time) {
            let step = folded[idx..].chars().next().map_or(0, char::len_utf8);
            let content = folded[idx + step..].trim();
            return range(time).map_or(Marker::Invalid, |(a, b)| Marker::Row(a, b, content));
        }
    }
    Marker::None
}

/// Unstructured prompts and legacy || keep their original semantics. Once a
/// timed marker is found, malformed/gapped timelines never fall back silently.
pub(crate) fn parse(prompt: &str) -> Result<Vec<Shot>, String> {
    let mut shots: Vec<Shot> = Vec::new();
    let mut block = false;
    let mut body = String::new();
    let mut invalid = false;
    for line in prompt.lines() {
        let line = line.trim();
        let (start, end, first, new_block) = match marker(line) {
            Marker::Header(a, b, name) => (a, b, name.to_owned(), true),
            Marker::Row(a, b, cells) => (
                a,
                b,
                cells
                    .split(['\t', '|', '｜'])
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join("\n"),
                false,
            ),
            Marker::Invalid => {
                invalid = true;
                continue;
            }
            Marker::None => {
                if block && !line.is_empty() {
                    // Quoted Markdown body text is common in pasted storyboards.
                    if !body.is_empty() {
                        body.push('\n');
                    }
                    body.push_str(line.trim_start_matches('>').trim());
                }
                continue;
            }
        };
        if block
            && !body.is_empty()
            && let Some(last) = shots.last_mut()
        {
            last.prompt = std::mem::take(&mut body);
        }
        if end <= start
            || end > MAX_SECONDS
            || shots.len() == MAX_SHOTS
            || start != shots.last().map_or(0, |s| s.end)
        {
            return Err(tr!("timeline.invalid").into());
        }
        shots.push(Shot {
            start,
            end,
            prompt: first,
        });
        block = new_block;
    }
    if block
        && !body.is_empty()
        && let Some(last) = shots.last_mut()
    {
        last.prompt = body;
    }
    if invalid
        || shots
            .iter()
            .any(|s| s.prompt.trim().is_empty() || s.prompt.contains("||"))
    {
        return Err(tr!("timeline.invalid").into());
    }
    Ok(shots)
}

pub(crate) fn shots(r: &Request) -> Result<Vec<Shot>, String> {
    let shots = parse(&r.prompt)?;
    if let Some(last) = shots.last() {
        let secs = r
            .advanced
            .duration_seconds
            .ok_or(tr!("timeline.timed_mode"))?;
        if last.end != secs {
            return Err(tr!("timeline.duration", last.end, secs));
        }
    }
    Ok(shots)
}

pub(crate) fn run(
    s: &Settings,
    r: &Request,
    work: &Path,
    out: &Path,
    shots: &[Shot],
) -> Result<(), String> {
    let mut clips = Vec::with_capacity(shots.len());
    let mut session =
        crate::engine_session::EngineSession::new(shots.len() > 1 || r.frames > 124, s);
    for (index, shot) in shots.iter().enumerate() {
        leprintln!(
            "timeline.render",
            index + 1,
            shots.len(),
            shot.start,
            shot.end
        );
        let delivery = delivery(r, shot, index);
        let dir = work.join(format!("shot-{index}"));
        fs::create_dir(&dir).map_err(|e| e.to_string())?;
        let clip = timed::render_clip(
            s,
            &delivery,
            &dir,
            &dir.join("result.mp4"),
            shots.len() > 1,
            &mut session,
        )?;
        clips.push((clip, delivery.frames));
    }
    drop(session);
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
    cmd.args([
        "-filter_complex",
        &graph,
        "-map",
        "[video]",
        "-map",
        "[a]",
        "-c:v",
        "h264_videotoolbox",
        "-b:v",
        if intermediate { "24M" } else { "12M" },
        "-pix_fmt",
        "yuv420p",
        "-c:a",
        if intermediate { "pcm_s16le" } else { "aac" },
    ])
    .arg(out);
    execute(&mut cmd, tr!("timeline.join"))?;
    let mut expected = r.clone();
    expected.frames = if intermediate { frames } else { r.frames };
    inspect(out, &expected, true)?;
    Ok(frames)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_markdown_and_tsv_without_repeating_global_notes() {
        let zh = parse("BGM: rain\n### 镜头 1【0‑8 秒｜街角】\n> A shop\n\n### 镜头 2【8—20 秒｜室内】\n> A cup").unwrap();
        assert_eq!(
            zh,
            [
                Shot {
                    start: 0,
                    end: 8,
                    prompt: "A shop".into()
                },
                Shot {
                    start: 8,
                    end: 20,
                    prompt: "A cup".into()
                }
            ]
        );
        let table =
            parse("time\timage\taudio\n0—4s\tPetal\tRain\n4—12s\tGarden\tWind\nNotes: ignore")
                .unwrap();
        assert_eq!(table[0].prompt, "Petal\nRain");
        assert_eq!(table[1].prompt, "Garden\nWind");
        assert_eq!(
            parse("| 00:00–00:04 | First |\n00:04–00:08: Second").unwrap()[1].prompt,
            "Second"
        );
    }

    #[test]
    fn supports_bold_numbered_headings_but_not_prose() {
        let shots =
            parse("**镜头 1｜0–5 秒 落花（远景）**\n> Begin\n**鏡頭 2 | 5–8 秒**\n> End").unwrap();
        assert_eq!(shots[0].prompt, "Begin");
        assert_eq!(shots[1].start, 5);
        assert!(parse("Shot of a lake (close-up)").unwrap().is_empty());
        assert!(parse("0–2s: A\n2–oops s\tB").is_err());
        assert!(parse("35-mm lens: slow push-in").unwrap().is_empty());
    }

    #[test]
    fn rejects_overlaps_gaps_and_duration_mismatch() {
        for prompt in [
            "0–4s: A\n3–5s: B",
            "0–4s: A\n5–6s: B",
            "1–3s: A",
            "0–4s:",
            "### 镜头 1【0–4 秒",
        ] {
            assert!(parse(prompt).is_err(), "{prompt}");
        }
        let mut req = Request {
            prompt: "0–8s: A\n8–20s: B".into(),
            ..Default::default()
        };
        req.advanced.duration_seconds = Some(10);
        assert!(shots(&req).is_err());
        req.advanced.duration_seconds = Some(20);
        assert_eq!(shots(&req).unwrap().len(), 2);
        assert!(
            parse("A patient camera shot at dusk, 16:9 || a lantern")
                .unwrap()
                .is_empty()
        );
    }
}
