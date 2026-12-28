//! Schedule the parsed script on delivery time, independent of the latent grid.
mod assembler;
mod parser;
use crate::{
    model::{Request, Settings},
    timed,
};
pub(crate) use assembler::assemble;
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
            return Err(format!(
                "{}\n{}",
                tr!("timeline.duration", last.end, secs),
                tr!("timeline.demo")
            ));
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
    fn parses_bracketed_leading_time_ranges() {
        let dragon = "MiniMax H3 RTX3060 12G VRAM\n\n冰川下的远古巨龙苏醒\n\n(0-5秒)电影级照片写实。镜头缓缓下降。\n\n(5-10秒)冰川开始剧烈震动。\n续写同一镜头。\n\n（10–15秒）巨龙破冰而出。\n\n[15-20s] **巨龙腾空而起。**";
        let shots = parse(dragon).unwrap();
        assert_eq!(
            shots.iter().map(|s| (s.start, s.end)).collect::<Vec<_>>(),
            [(0, 5), (5, 10), (10, 15), (15, 20)]
        );
        assert_eq!(shots[0].prompt, "电影级照片写实。镜头缓缓下降。");
        assert_eq!(shots[1].prompt, "冰川开始剧烈震动。\n续写同一镜头。");
        assert_eq!(shots[3].prompt, "巨龙腾空而起。");
        let body_only = parse("(0-3秒)\n雨夜街角\n(3-5秒)：店内").unwrap();
        assert_eq!(body_only[0].prompt, "雨夜街角");
        assert_eq!(body_only[1].prompt, "店内");

        // Gaps, empty shots and relay delimiters still fail closed.
        for prompt in ["(0-5秒)A\n(6-10秒)B", "(0-5秒)", "(0-5秒)A || B", "(0-5秒A"] {
            assert!(parse(prompt).is_err(), "{prompt}");
        }
        // Parentheses that are not time ranges stay ordinary prose.
        for prompt in ["(close-up) a lake", "(16:9) wide shot", "（2-3人）街头对话"] {
            assert!(parse(prompt).unwrap().is_empty(), "{prompt}");
        }
    }

    #[test]
    fn unsupported_time_formats_report_the_line_and_an_example() {
        let demo = tr!("timeline.demo");
        for (prompt, line) in [
            ("0到5秒：A\n5到10秒：B", 1),
            ("0-5秒 A\n5-10秒 B", 1),
            ("- 0-5秒：A\n- 5-10秒：B", 1),
            ("**0-5秒**：A\n**5-10秒**：B", 1),
            ("镜头一（0-5秒）\nA\n镜头二（5-10秒）\nB", 1),
            ("0-5 sec: A\n5-10 sec: B", 1),
            ("00:00:00-00:00:05 A\n00:00:05-00:00:10 B", 1),
            ("０-５秒：A\n５-１０秒：B", 1),
            ("A（0-5秒）\nB（5-10秒）", 1),
            ("0-2.5秒：A\n2.5-10秒：B", 1),
            // One recognized line makes a single stray time-like line an error.
            ("0-5秒：A\n5-10秒 B", 2),
        ] {
            let error = parse(prompt).unwrap_err();
            let expected = tr!(
                "timeline.bad_line",
                @line = line,
                @text = prompt.lines().nth(line - 1).unwrap().trim(),
                @reason = tr!("timeline.reason_format")
            );
            assert!(error.starts_with(&expected), "{prompt}: {error}");
            assert!(error.ends_with(demo), "{prompt}");
        }
    }

    #[test]
    fn timeline_errors_name_the_rule_that_failed() {
        let reason = |prompt: &str| parse(prompt).unwrap_err();
        assert!(reason("0-5秒：A\n6-10秒：B").contains(&tr!("timeline.reason_start", 5)));
        assert!(reason("5-10秒：A").contains(&tr!("timeline.reason_start", 0)));
        assert!(reason("0-0秒：A").contains(tr!("timeline.reason_end")));
        assert!(reason("0-301秒：A").contains(tr!("timeline.reason_end")));
        assert!(reason("(0-5秒)\n(5-10秒)B").contains(tr!("timeline.reason_empty")));
        assert!(reason("0–5s: A || B").contains(tr!("timeline.reason_relay")));
        let long = "あいうえおかきくけこさしすせそたちつてとなにぬねのはひふへほ";
        let error = reason(&format!("0-5秒：A\n6-10秒：{long}"));
        assert!(error.contains("…") && !error.contains(long), "{error}");
        let mut req = Request {
            prompt: "0–8s: A\n8–20s: B".into(),
            ..Default::default()
        };
        req.advanced.duration_seconds = Some(10);
        assert!(shots(&req).unwrap_err().ends_with(tr!("timeline.demo")));
    }

    #[test]
    fn prose_mentioning_durations_stays_untimed() {
        for prompt in [
            "人物在3-5秒内完成转身，镜头缓慢推进。",
            "一个连续镜头。人物先走到门口，大约用2-3秒，随后推门进入，再用4-6秒走到窗边。",
            "清晨的城市街道，行人穿梭，阳光透过高楼，在路面投下长影，镜头在大约3-5秒后开始上摇。\n傍晚，同一条街道亮起霓虹灯，路人撑伞走过，雨水在地面形成倒影，最后6-8秒画面定格。",
            "16:9 横屏，35-50mm 镜头，2-3人对话",
            "A slow dolly-in over 3-5 seconds.",
            "{\"duration_seconds\": 10, \"scenes\": [{\"description\": \"A\"}]}",
        ] {
            assert!(parse(prompt).unwrap().is_empty(), "{prompt}");
        }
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
