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

/// A located, translated parse error followed by working examples.
fn bad_line(no: usize, line: &str, reason: String) -> String {
    let mut text: String = line.trim().chars().take(24).collect();
    if line.trim().chars().count() > 24 {
        text.push('…');
    }
    format!(
        "{}\n{}",
        tr!("timeline.bad_line", @line = no, @text = text, @reason = reason),
        tr!("timeline.demo")
    )
}

fn unit_after(chars: &[char], mut i: usize) -> Option<usize> {
    while chars.get(i).is_some_and(|c| *c == ' ') {
        i += 1;
    }
    match chars.get(i)? {
        '秒' => Some(i + 1),
        's' | 'S' => {
            let word: String = chars[i..]
                .iter()
                .take_while(|c| c.is_ascii_alphabetic())
                .collect::<String>()
                .to_ascii_lowercase();
            ["s", "sec", "secs", "second", "seconds"]
                .contains(&word.as_str())
                .then_some(i + word.len())
        }
        _ => None,
    }
}

/// Byte-free scan for "N[unit] sep M unit" or "m:ss sep m:ss" ranges, so that
/// formats the parser does not support are reported instead of being treated as prose.
fn time_range_span(line: &str) -> Option<(usize, usize)> {
    let chars: Vec<char> = line
        .chars()
        .map(|c| match c {
            '０'..='９' => char::from(b'0' + (c as u32 - '０' as u32) as u8),
            '：' => ':',
            _ => c,
        })
        .collect();
    let number = |mut i: usize| {
        let start = i;
        while chars
            .get(i)
            .is_some_and(|c| c.is_ascii_digit() || *c == ':' || *c == '.')
        {
            i += 1;
        }
        (i > start && chars[start].is_ascii_digit()).then_some(i)
    };
    for start in 0..chars.len() {
        if !chars[start].is_ascii_digit() || (start > 0 && chars[start - 1].is_ascii_digit()) {
            continue;
        }
        let Some(mut i) = number(start) else { continue };
        let clock = chars[start..i].contains(&':');
        if let Some(after) = unit_after(&chars, i) {
            i = after;
        }
        while chars.get(i).is_some_and(|c| *c == ' ') {
            i += 1;
        }
        if !chars.get(i).is_some_and(|c| {
            matches!(
                c,
                '-' | '‐' | '‑' | '‒' | '–' | '—' | '−' | '～' | '~' | '至' | '到'
            )
        }) {
            continue;
        }
        i += 1;
        while chars.get(i).is_some_and(|c| *c == ' ') {
            i += 1;
        }
        let Some(end) = number(i) else { continue };
        let end_clock = chars[i..end].contains(&':');
        if let Some(after) = unit_after(&chars, end) {
            return Some((start, after));
        }
        if clock && end_clock {
            return Some((start, end));
        }
    }
    None
}

/// A time range near the start of a line, or closing it, reads as a shot marker.
fn looks_like_shot(line: &str) -> bool {
    let line = line.trim();
    time_range_span(line).is_some_and(|(start, end)| {
        let rest = line
            .chars()
            .skip(end)
            .filter(|c| {
                !matches!(
                    c,
                    ')' | '）' | ']' | '】' | '*' | ' ' | '。' | '.' | ':' | '：'
                )
            })
            .count();
        start <= 16 || rest == 0
    })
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
    let mut shot_lines: Vec<(usize, &str)> = Vec::new();
    let mut block = false;
    let mut append = false;
    let mut body = String::new();
    // Time-like lines the parser could not place: the first one and how many.
    let mut stray: Option<(usize, &str)> = None;
    let mut stray_count = 0;
    for (index, raw) in prompt.lines().enumerate() {
        let no = index + 1;
        let line = raw.trim();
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
                return Err(bad_line(no, line, tr!("timeline.reason_format").into()));
            }
            Marker::None => {
                if block && !line.is_empty() {
                    // Quoted Markdown body text is common in pasted storyboards.
                    if !body.is_empty() {
                        body.push('\n');
                    }
                    body.push_str(line.trim_start_matches('>').trim());
                } else if looks_like_shot(line) {
                    stray.get_or_insert((no, line));
                    stray_count += 1;
                }
                continue;
            }
        };
        if block && let Some(last) = shots.last_mut() {
            finish(last, std::mem::take(&mut body), append);
        }
        let expected = shots.last().map_or(0, |s| s.end);
        if shots.len() == MAX_SHOTS {
            return Err(bad_line(no, line, tr!("timeline.reason_count").into()));
        }
        if start != expected {
            return Err(bad_line(no, line, tr!("timeline.reason_start", expected)));
        }
        if end <= start || end > MAX_SECONDS {
            return Err(bad_line(no, line, tr!("timeline.reason_end").into()));
        }
        shots.push(Shot {
            start,
            end,
            prompt: first,
        });
        shot_lines.push((no, line));
        block = new_block;
        append = inline;
    }
    if block && let Some(last) = shots.last_mut() {
        finish(last, body, append);
    }
    // Unsupported time formats must not silently become one replayed prompt.
    if let Some((no, line)) = stray
        && (!shots.is_empty() || stray_count >= 2)
    {
        return Err(bad_line(no, line, tr!("timeline.reason_format").into()));
    }
    if shots.is_empty() {
        return Ok(shots);
    }
    // Check the original text because parsing table columns consumes pipe characters.
    if let Some((index, line)) = prompt.lines().enumerate().find(|(_, l)| l.contains("||")) {
        return Err(bad_line(
            index + 1,
            line,
            tr!("timeline.reason_relay").into(),
        ));
    }
    if let Some(i) = shots.iter().position(|s| s.prompt.trim().is_empty()) {
        let (no, line) = shot_lines[i];
        return Err(bad_line(no, line, tr!("timeline.reason_empty").into()));
    }
    Ok(shots)
}
