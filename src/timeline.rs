//! Schedule the parsed script on delivery time, independent of the latent grid.
mod assembler;
mod parser;
use crate::{
    model::{Request, Settings},
    timed,
};
pub(crate) use parser::parse;
use std::{fs, path::Path};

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
    assembler::assemble(clips, r, work, out)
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
    fn relay_delimiters_cannot_be_consumed_as_timeline_columns() {
        for prompt in [
            "0–5s: A || B",
            "| 0–5s | A || B |",
            "0–5s\tA || B",
            "### 镜头 1【0–5 秒｜A】\n> A || B",
            "0–5s: A\n|| B",
        ] {
            assert!(parse(prompt).is_err(), "{prompt}");
        }
        assert_eq!(parse("| 0–5s | A |  | B |").unwrap()[0].prompt, "A\nB");
        assert!(parse("A || B").unwrap().is_empty());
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
