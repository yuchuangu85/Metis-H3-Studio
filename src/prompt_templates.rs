//! Mode-aware prompt template generation, custom template storage, and timeline format validation.
use crate::model::{Mode, ModelFamily, Request};
use serde::{Deserialize, Serialize};
use std::path::Path;

const STORAGE_NAME: &str = "prompt-templates";
const MAX_CUSTOM_TEMPLATES: usize = 128;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum TemplateScope {
    #[default]
    CurrentMode,
    All,
    Custom,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum InsertMode {
    #[default]
    Replace,
    Append,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct CustomPromptTemplate {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub mode: Option<Mode>,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ResolvedTemplate {
    pub id: String,
    pub title: String,
    pub tag: String,
    pub text: String,
    pub mode: Option<Mode>,
    pub custom: bool,
    pub generated: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PromptContext {
    pub family: ModelFamily,
    pub mode: Mode,
    pub duration_seconds: Option<u32>,
    pub frames: u32,
    pub window: u32,
    pub overlap: u32,
    pub joint_window: bool,
}

impl Default for PromptContext {
    fn default() -> Self {
        Self {
            family: ModelFamily::H3,
            mode: Mode::TextVideo,
            duration_seconds: Some(5),
            frames: 120,
            window: 73,
            overlap: 5,
            joint_window: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum TimingCheck {
    Empty,
    Untimed,
    ValidTimeline {
        shots: Vec<(u32, u32)>,
        total_seconds: u32,
    },
    ValidRelay {
        beats: usize,
        windows: usize,
    },
    DurationMismatch {
        shots: Vec<(u32, u32)>,
        script_seconds: u32,
        target_seconds: u32,
        message: String,
    },
    Error(String),
}

pub(crate) fn load(state_dir: &Path) -> Vec<CustomPromptTemplate> {
    crate::storage::read_json::<Vec<CustomPromptTemplate>>(
        &state_dir.join(format!("{STORAGE_NAME}.json")),
    )
    .ok()
    .flatten()
    .unwrap_or_default()
}

pub(crate) fn save(state_dir: &Path, templates: &[CustomPromptTemplate]) -> Result<(), String> {
    crate::storage::write_json(state_dir, STORAGE_NAME, templates)
}

pub(crate) fn add_custom(
    templates: &mut Vec<CustomPromptTemplate>,
    title: &str,
    text: &str,
    mode: Option<Mode>,
) -> Result<CustomPromptTemplate, String> {
    let title = title.trim();
    let text = text.trim();
    if title.is_empty() || text.is_empty() {
        return Err(tr!("ui.prompt_editor_template_required").into());
    }
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let mut id = format!("custom-{stamp}");
    while templates.iter().any(|item| item.id == id) {
        id.push('x');
    }
    let entry = CustomPromptTemplate {
        id,
        title: title.to_owned(),
        mode,
        text: text.to_owned(),
    };
    templates.insert(0, entry.clone());
    templates.truncate(MAX_CUSTOM_TEMPLATES);
    Ok(entry)
}

pub(crate) fn delete_custom(templates: &mut Vec<CustomPromptTemplate>, id: &str) -> bool {
    let before = templates.len();
    templates.retain(|item| item.id != id);
    templates.len() != before
}

pub(crate) fn apply_template_text(existing: &str, template: &str, mode: InsertMode) -> String {
    match mode {
        InsertMode::Replace => template.to_owned(),
        InsertMode::Append => {
            if existing.trim().is_empty() {
                template.to_owned()
            } else {
                let mut merged = existing.trim_end_matches('\n').to_owned();
                merged.push('\n');
                merged.push_str(template);
                merged
            }
        }
    }
}

/// Split a clip duration into continuous, valid shot intervals `[start, end)` that
/// always cover `0..total` and respect LTX-Video's 42-second per-shot ceiling.
pub(crate) fn plan_timeline_segments(total_seconds: u32, family: ModelFamily) -> Vec<(u32, u32)> {
    let total = total_seconds.clamp(2, 300);
    let max_shot = if family == ModelFamily::LtxVideo {
        crate::ltx::MAX_SECONDS
    } else {
        total
    };
    let min_shots = total.div_ceil(max_shot).max(2);
    let target_shots = match total {
        2..=9 => 2,
        10..=12 => 2,
        13..=18 => 3,
        19..=30 => 4,
        _ => 4,
    }
    .max(min_shots)
    .min(total);

    let mut points = Vec::with_capacity(target_shots as usize);
    let mut start = 0;
    for index in 0..target_shots {
        let remaining_shots = target_shots - index;
        let remaining_secs = total - start;
        let length = if remaining_shots == 1 {
            remaining_secs
        } else {
            (remaining_secs / remaining_shots).clamp(1, max_shot)
        };
        let end = (start + length).min(total);
        points.push((start, end));
        start = end;
    }
    points
}

fn format_range_prefix(start: u32, end: u32) -> String {
    if crate::i18n::current().starts_with("zh") || crate::i18n::current() == "ja" {
        format!("{start}–{end}秒：")
    } else {
        format!("{start}–{end}s: ")
    }
}

pub(crate) fn generate_timeline_script(total_seconds: u32, family: ModelFamily) -> String {
    let segments = plan_timeline_segments(total_seconds, family);
    let beats = [
        tr!("prompt_template.timeline_beat_1"),
        tr!("prompt_template.timeline_beat_2"),
        tr!("prompt_template.timeline_beat_3"),
        tr!("prompt_template.timeline_beat_4"),
    ];
    segments
        .into_iter()
        .enumerate()
        .map(|(index, (start, end))| {
            let beat = beats[index % beats.len()];
            format!("{}{beat}", format_range_prefix(start, end))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn planned_longclip_windows(ctx: PromptContext) -> usize {
    let mut req = Request {
        mode: Mode::LongClip,
        frames: ctx.frames,
        ..Default::default()
    };
    req.advanced.window = ctx.window;
    req.advanced.overlap = ctx.overlap;
    req.advanced.joint_window = ctx.joint_window;
    crate::longclip::plan(&req)
        .map(|windows| windows.len())
        .unwrap_or(2)
}

pub(crate) fn generate_longclip_script(windows: usize) -> String {
    let count = windows.clamp(2, 16);
    let beats = [
        tr!("prompt_template.timeline_beat_1"),
        tr!("prompt_template.timeline_beat_2"),
        tr!("prompt_template.timeline_beat_3"),
        tr!("prompt_template.timeline_beat_4"),
    ];
    (0..count)
        .map(|index| beats[index % beats.len()])
        .collect::<Vec<_>>()
        .join(" || ")
}

fn existing_shot_progress(existing: &str) -> (usize, u32) {
    if let Ok(shots) = crate::timeline::parse(existing)
        && let Some(last) = shots.last()
    {
        return (shots.len(), last.end);
    }
    let filled = existing
        .lines()
        .map(|line| {
            let trimmed = line.trim_end();
            if trimmed.ends_with([':', '：', ')', '）', ']', '】']) {
                format!("{trimmed} _")
            } else {
                line.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    if let Ok(shots) = crate::timeline::parse(&filled)
        && let Some(last) = shots.last()
    {
        return (shots.len(), last.end);
    }
    (0, 0)
}

/// Compute the next continuous timed shot line to append in the editor.
pub(crate) fn next_time_range_snippet(existing: &str, ctx: PromptContext) -> String {
    let target = ctx.duration_seconds.unwrap_or(10).clamp(5, 300);
    let (shot_count, start) = existing_shot_progress(existing);
    if start >= 300 {
        return String::new();
    }
    let max_shot = if ctx.family == ModelFamily::LtxVideo {
        crate::ltx::MAX_SECONDS
    } else {
        target
    };
    let end = plan_timeline_segments(target, ctx.family)
        .into_iter()
        .find_map(|(a, b)| (a == start).then_some(b))
        .unwrap_or_else(|| {
            let step = if target <= 8 {
                (target / 2).max(2)
            } else {
                5.min(max_shot)
            };
            if start < target {
                (start + step).min(target)
            } else {
                (start + step).min(300)
            }
        });
    if end <= start {
        return String::new();
    }
    let beats = [
        tr!("prompt_template.timeline_beat_1"),
        tr!("prompt_template.timeline_beat_2"),
        tr!("prompt_template.timeline_beat_3"),
        tr!("prompt_template.timeline_beat_4"),
    ];
    let line = format!(
        "{}{}",
        format_range_prefix(start, end),
        beats[shot_count % beats.len()]
    );
    if existing.trim().is_empty() || existing.ends_with('\n') {
        line
    } else {
        format!("\n{line}")
    }
}

mod builtins;
use builtins::BUILTINS;

fn dynamic_templates(ctx: PromptContext) -> Vec<ResolvedTemplate> {
    let mut items = Vec::new();
    match ctx.mode {
        Mode::TextVideo => {
            if let Some(seconds) = ctx.duration_seconds
                && (5..=300).contains(&seconds)
            {
                items.push(ResolvedTemplate {
                    id: format!("generated-timeline-{seconds}"),
                    title: tr!("prompt_template.dynamic_timeline_title", @sec = seconds),
                    tag: tr!(
                        "prompt_template.dynamic_timeline_tag",
                        @mode = ctx.mode.name()
                    ),
                    text: generate_timeline_script(seconds, ctx.family),
                    mode: Some(Mode::TextVideo),
                    custom: false,
                    generated: true,
                });
            }
        }
        Mode::LongClip => {
            let windows = planned_longclip_windows(ctx);
            items.push(ResolvedTemplate {
                id: format!("generated-longclip-{windows}"),
                title: tr!("prompt_template.dynamic_longclip_title", @n = windows),
                tag: tr!(
                    "prompt_template.dynamic_timeline_tag",
                    @mode = ctx.mode.name()
                ),
                text: generate_longclip_script(windows),
                mode: Some(Mode::LongClip),
                custom: false,
                generated: true,
            });
        }
        _ => {}
    }
    items
}

pub(crate) fn templates_for_context(
    ctx: PromptContext,
    custom: &[CustomPromptTemplate],
    scope: TemplateScope,
) -> Vec<ResolvedTemplate> {
    let mut out = Vec::new();
    let custom_items = custom
        .iter()
        .filter(|item| match scope {
            TemplateScope::CurrentMode => item.mode.is_none() || item.mode == Some(ctx.mode),
            TemplateScope::All | TemplateScope::Custom => true,
        })
        .map(|item| {
            let mode_label = item
                .mode
                .map_or_else(|| tr!("prompt_template.all_modes_tag"), Mode::name);
            ResolvedTemplate {
                id: item.id.clone(),
                title: item.title.clone(),
                tag: format!("{} · {mode_label}", tr!("prompt_template.custom_tag")),
                text: item.text.clone(),
                mode: item.mode,
                custom: true,
                generated: false,
            }
        });

    match scope {
        TemplateScope::Custom => {
            out.extend(custom_items);
        }
        TemplateScope::CurrentMode => {
            out.extend(dynamic_templates(ctx));
            out.extend(custom_items);
            out.extend(
                BUILTINS
                    .iter()
                    .filter(|item| item.mode == ctx.mode)
                    .map(|item| item.resolve()),
            );
        }
        TemplateScope::All => {
            out.extend(dynamic_templates(ctx));
            out.extend(custom_items);
            let mut seen_text = std::collections::HashSet::new();
            for item in BUILTINS {
                if !seen_text.insert(item.text_key) {
                    continue;
                }
                out.push(item.resolve());
            }
        }
    }
    out
}

/// Validate timeline markers and `||` window segments against the current mode and duration.
pub(crate) fn validate_prompt_timing(text: &str, ctx: PromptContext) -> TimingCheck {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return TimingCheck::Empty;
    }

    match crate::timeline::parse(trimmed) {
        Err(error) => return TimingCheck::Error(error),
        Ok(shots) if !shots.is_empty() => {
            let ranges: Vec<(u32, u32)> = shots.iter().map(|s| (s.start, s.end)).collect();
            let script_seconds = shots.last().map_or(0, |s| s.end);
            if !ctx.family.supports_timeline(ctx.mode) {
                return TimingCheck::Error(tr!(
                    "ui.prompt_editor_check_mode_unsupported",
                    @mode = ctx.mode.name()
                ));
            }
            let Some(target_seconds) = ctx.duration_seconds else {
                return TimingCheck::Error(tr!("timeline.timed_mode").to_owned());
            };
            if ctx.family == ModelFamily::LtxVideo
                && shots
                    .iter()
                    .any(|shot| shot.end.saturating_sub(shot.start) > crate::ltx::MAX_SECONDS)
            {
                return TimingCheck::Error(tr!("ltx.duration_max").to_owned());
            }
            if script_seconds != target_seconds {
                let message = format!(
                    "{}\n{}",
                    tr!("timeline.duration", script_seconds, target_seconds),
                    tr!("timeline.demo")
                );
                return TimingCheck::DurationMismatch {
                    shots: ranges,
                    script_seconds,
                    target_seconds,
                    message,
                };
            }
            return TimingCheck::ValidTimeline {
                shots: ranges,
                total_seconds: script_seconds,
            };
        }
        Ok(_) => {}
    }

    if trimmed.contains("||") {
        let beats: Vec<_> = trimmed.split("||").map(str::trim).collect();
        if beats.iter().any(|segment| segment.is_empty()) {
            return TimingCheck::Error(tr!("longclip.03").to_owned());
        }
        if ctx.mode == Mode::LongClip {
            let windows = planned_longclip_windows(ctx);
            if !ctx.joint_window && beats.len() != windows {
                return TimingCheck::Error(tr!(
                    "ui.prompt_editor_check_relay_mismatch",
                    @beats = beats.len(),
                    @windows = windows
                ));
            }
            return TimingCheck::ValidRelay {
                beats: beats.len(),
                windows,
            };
        }
        if ctx.mode.supports_duration()
            && let Some(seconds) = ctx.duration_seconds
            && let Ok(grid) = crate::timed::grid_frames(seconds)
        {
            if grid <= crate::timed::SINGLE_PASS_MAX_FRAMES {
                return TimingCheck::Error(tr!("ui.prompt_editor_check_relay_short").to_owned());
            }
            let mut req = Request {
                mode: Mode::LongClip,
                frames: grid,
                prompt: trimmed.to_owned(),
                ..Default::default()
            };
            req.advanced.window = 124;
            req.advanced.overlap = 39;
            req.advanced.joint_window = true;
            if let Ok(window) = crate::longclip::fit_joint_window(&req) {
                req.advanced.window = window;
            }
            if let Ok(windows) = crate::longclip::plan(&req) {
                // Joint context windows divide the clip into equal time bands, so any
                // number of prompt beats is accepted; each window takes its centre band.
                return TimingCheck::ValidRelay {
                    beats: beats.len(),
                    windows: windows.len(),
                };
            }
        }
    }

    TimingCheck::Untimed
}

#[cfg(test)]
mod tests;
