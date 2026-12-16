//! Parse explicit time markers and preserve untimed prompts.
use super::Shot;

const MAX_SHOTS: usize = 64;
const MAX_SECONDS: u32 = 300;

enum Marker<'a> {
    Header(u32, u32, &'a str),
    /// A bracketed time range opening a line, e.g. "(0-5秒) prompt". The inline
    /// text starts the shot and following untimed lines continue it.
    Lead(u32, u32, &'a str),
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
    if let Some(field) = folded.strip_prefix(['(', '（', '[', '【']) {
        match field.split_once([')', '）', ']', '】']) {
            Some((time, rest)) if looks_timed(time) => {
                let content = rest
                    .trim_start_matches([':', '：'])
                    .trim()
                    .trim_matches('*')
                    .trim();
                return range(time).map_or(Marker::Invalid, |(a, b)| Marker::Lead(a, b, content));
            }
            // An opened time range that never closes is a malformed marker, not prose.
            None if field
                .char_indices()
                .filter(|&(_, c)| matches!(c, 's' | 'S' | '秒'))
                .any(|(at, c)| looks_timed(&field[..at + c.len_utf8()])) =>
            {
                return Marker::Invalid;
            }
            _ => {}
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

/// Heading names are replaced by their body; inline shot text is continued by it.
fn finish(shot: &mut Shot, body: String, append: bool) {
    if body.is_empty() {
        return;
    }
    if append && !shot.prompt.is_empty() {
        shot.prompt.push('\n');
        shot.prompt.push_str(&body);
    } else {
        shot.prompt = body;
    }
}

/// Unstructured prompts and legacy || keep their original semantics. Once a
/// timed marker is found, malformed/gapped timelines never fall back silently.
pub(crate) fn parse(prompt: &str) -> Result<Vec<Shot>, String> {
    let mut shots: Vec<Shot> = Vec::new();
    let mut block = false;
    let mut append = false;
    let mut body = String::new();
    let mut invalid = false;
    for line in prompt.lines() {
        let line = line.trim();
        let (start, end, first, new_block, inline) = match marker(line) {
            Marker::Header(a, b, name) => (a, b, name.to_owned(), true, false),
            Marker::Lead(a, b, content) => (a, b, content.to_owned(), true, true),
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
        if block && let Some(last) = shots.last_mut() {
            finish(last, std::mem::take(&mut body), append);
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
        append = inline;
    }
    if block && let Some(last) = shots.last_mut() {
        finish(last, body, append);
    }
    // Check the original text because parsing table columns consumes pipe characters.
    if invalid
        || (!shots.is_empty() && prompt.contains("||"))
        || shots.iter().any(|s| s.prompt.trim().is_empty())
    {
        return Err(tr!("timeline.invalid").into());
    }
    Ok(shots)
}
