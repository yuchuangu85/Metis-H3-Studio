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

struct BuiltinTemplate {
    id: &'static str,
    mode: Mode,
    title_key: &'static str,
    tag_key: &'static str,
    text_key: &'static str,
}

const BUILTINS: &[BuiltinTemplate] = &[
    BuiltinTemplate {
        id: "builtin-cinematic",
        mode: Mode::TextVideo,
        title_key: "prompt_template.cinematic_title",
        tag_key: "prompt_template.cinematic_tag",
        text_key: "prompt_template.cinematic_text",
    },
    BuiltinTemplate {
        id: "builtin-product",
        mode: Mode::TextVideo,
        title_key: "prompt_template.product_title",
        tag_key: "prompt_template.product_tag",
        text_key: "prompt_template.product_text",
    },
    BuiltinTemplate {
        id: "builtin-dialogue",
        mode: Mode::TextVideo,
        title_key: "prompt_template.dialogue_title",
        tag_key: "prompt_template.dialogue_tag",
        text_key: "prompt_template.dialogue_text",
    },
    BuiltinTemplate {
        id: "builtin-timeline-10s",
        mode: Mode::TextVideo,
        title_key: "prompt_template.timeline_title",
        tag_key: "prompt_template.timeline_tag",
        text_key: "prompt_template.timeline_text",
    },
    BuiltinTemplate {
        id: "builtin-first-last",
        mode: Mode::FirstLast,
        title_key: "prompt_template.first_last_title",
        tag_key: "prompt_template.first_last_tag",
        text_key: "prompt_template.first_last_text",
    },
    BuiltinTemplate {
        id: "builtin-photo-fl",
        mode: Mode::FirstLast,
        title_key: "prompt_template.photo_title",
        tag_key: "prompt_template.photo_tag",
        text_key: "prompt_template.photo_text",
    },
    BuiltinTemplate {
        id: "builtin-reference",
        mode: Mode::Reference,
        title_key: "prompt_template.reference_title",
        tag_key: "prompt_template.reference_tag",
        text_key: "prompt_template.reference_text",
    },
    BuiltinTemplate {
        id: "builtin-audio-drive",
        mode: Mode::Reference,
        title_key: "prompt_template.audio_drive_title",
        tag_key: "prompt_template.reference_tag",
        text_key: "prompt_template.audio_drive_text",
    },
    BuiltinTemplate {
        id: "builtin-photo-ref",
        mode: Mode::Reference,
        title_key: "prompt_template.photo_title",
        tag_key: "prompt_template.photo_tag",
        text_key: "prompt_template.photo_text",
    },
    BuiltinTemplate {
        id: "builtin-image-portrait",
        mode: Mode::Image,
        title_key: "prompt_template.image_portrait_title",
        tag_key: "mode.image",
        text_key: "prompt_template.image_portrait_text",
    },
    BuiltinTemplate {
        id: "builtin-image-product",
        mode: Mode::Image,
        title_key: "prompt_template.image_product_title",
        tag_key: "mode.image",
        text_key: "prompt_template.image_product_text",
    },
    BuiltinTemplate {
        id: "builtin-longclip-joint",
        mode: Mode::LongClip,
        title_key: "prompt_template.longclip_joint_title",
        tag_key: "mode.longclip",
        text_key: "prompt_template.longclip_joint_text",
    },
    BuiltinTemplate {
        id: "builtin-viggle-swap",
        mode: Mode::ViggleSwap,
        title_key: "prompt_template.swap_title",
        tag_key: "prompt_template.swap_tag",
        text_key: "prompt_template.swap_text",
    },
    BuiltinTemplate {
        id: "builtin-replace",
        mode: Mode::Replace,
        title_key: "prompt_template.swap_title",
        tag_key: "prompt_template.swap_tag",
        text_key: "prompt_template.swap_text",
    },
    BuiltinTemplate {
        id: "builtin-repaint",
        mode: Mode::Repaint,
        title_key: "prompt_template.repaint_title",
        tag_key: "mode.repaint",
        text_key: "prompt_template.repaint_text",
    },
    BuiltinTemplate {
        id: "builtin-outpaint",
        mode: Mode::Repaint,
        title_key: "prompt_template.outpaint_title",
        tag_key: "mode.repaint",
        text_key: "prompt_template.outpaint_text",
    },
    BuiltinTemplate {
        id: "builtin-refmod",
        mode: Mode::RefModVideo,
        title_key: "prompt_template.refmod_title",
        tag_key: "mode.refmod_video",
        text_key: "prompt_template.refmod_text",
    },
];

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
                    .map(|item| ResolvedTemplate {
                        id: item.id.to_owned(),
                        title: tr!(item.title_key).to_owned(),
                        tag: tr!(item.tag_key).to_owned(),
                        text: tr!(item.text_key).to_owned(),
                        mode: Some(item.mode),
                        custom: false,
                        generated: false,
                    }),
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
                out.push(ResolvedTemplate {
                    id: item.id.to_owned(),
                    title: tr!(item.title_key).to_owned(),
                    tag: tr!(item.tag_key).to_owned(),
                    text: tr!(item.text_key).to_owned(),
                    mode: Some(item.mode),
                    custom: false,
                    generated: false,
                });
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
mod tests {
    use super::*;

    #[test]
    fn generated_timeline_templates_pass_validation_for_all_duration_presets() {
        for family in ModelFamily::ALL {
            if !family.supports_timeline(Mode::TextVideo) {
                continue;
            }
            for seconds in crate::timed::DURATIONS {
                let ctx = PromptContext {
                    family,
                    mode: Mode::TextVideo,
                    duration_seconds: Some(seconds),
                    frames: seconds * 24,
                    ..Default::default()
                };
                let templates = templates_for_context(ctx, &[], TemplateScope::CurrentMode);
                let generated = templates
                    .iter()
                    .find(|item| item.generated)
                    .expect("expected generated timeline template");
                let check = validate_prompt_timing(&generated.text, ctx);
                match check {
                    TimingCheck::ValidTimeline { total_seconds, .. } => {
                        assert_eq!(total_seconds, seconds, "{family:?} {seconds}s");
                    }
                    other => panic!("unexpected check for {family:?} {seconds}s: {other:?}"),
                }
                let mut req = Request {
                    family,
                    mode: Mode::TextVideo,
                    prompt: generated.text.clone(),
                    frames: seconds * 24,
                    ..Default::default()
                };
                req.advanced.duration_seconds = Some(seconds);
                let shots = crate::timeline::shots(&req).unwrap();
                assert_eq!(shots.last().unwrap().end, seconds);
                if family == ModelFamily::LtxVideo {
                    assert!(
                        shots
                            .iter()
                            .all(|s| s.end - s.start <= crate::ltx::MAX_SECONDS)
                    );
                }
            }
        }
    }

    #[test]
    fn generates_distinct_mode_specific_templates() {
        let modes = [
            Mode::TextVideo,
            Mode::FirstLast,
            Mode::Reference,
            Mode::Image,
            Mode::LongClip,
            Mode::ViggleSwap,
            Mode::Replace,
            Mode::Repaint,
            Mode::RefModVideo,
        ];
        for mode in modes {
            let ctx = PromptContext {
                mode,
                frames: 141,
                window: 73,
                overlap: 5,
                joint_window: false,
                ..Default::default()
            };
            let list = templates_for_context(ctx, &[], TemplateScope::CurrentMode);
            assert!(!list.is_empty(), "mode {mode:?} should have templates");
            assert!(
                list.iter().all(|t| t.mode == Some(mode)),
                "current mode scope for {mode:?} should only return matching templates"
            );
        }

        let long_ctx = PromptContext {
            mode: Mode::LongClip,
            duration_seconds: None,
            frames: 209,
            window: 73,
            overlap: 5,
            joint_window: false,
            ..Default::default()
        };
        let long_tpl = templates_for_context(long_ctx, &[], TemplateScope::CurrentMode)
            .into_iter()
            .find(|t| t.generated)
            .unwrap();
        assert_eq!(
            validate_prompt_timing(&long_tpl.text, long_ctx),
            TimingCheck::ValidRelay {
                beats: 3,
                windows: 3
            }
        );
    }

    #[test]
    fn validates_time_formats_mismatches_and_mode_constraints() {
        let ctx = PromptContext {
            mode: Mode::TextVideo,
            duration_seconds: Some(15),
            ..Default::default()
        };
        assert_eq!(validate_prompt_timing("   ", ctx), TimingCheck::Empty);
        assert_eq!(
            validate_prompt_timing("Rain falls on a quiet street.", ctx),
            TimingCheck::Untimed
        );
        assert_eq!(
            validate_prompt_timing("0-5秒：开场\n5-15秒：结尾", ctx),
            TimingCheck::ValidTimeline {
                shots: vec![(0, 5), (5, 15)],
                total_seconds: 15,
            }
        );
        assert!(matches!(
            validate_prompt_timing("0-5秒：开场\n5-10秒：结尾", ctx),
            TimingCheck::DurationMismatch {
                script_seconds: 10,
                target_seconds: 15,
                ..
            }
        ));
        assert!(matches!(
            validate_prompt_timing("0到5秒：开场\n5到15秒：结尾", ctx),
            TimingCheck::Error(_)
        ));
        assert!(matches!(
            validate_prompt_timing("0-5秒：开场\n6-15秒：断档", ctx),
            TimingCheck::Error(_)
        ));
        let fl_ctx = PromptContext {
            mode: Mode::FirstLast,
            duration_seconds: Some(10),
            ..Default::default()
        };
        assert!(matches!(
            validate_prompt_timing("0-5秒：A\n5-10秒：B", fl_ctx),
            TimingCheck::Error(_)
        ));
    }

    #[test]
    fn custom_templates_persist_and_apply_append_or_replace() {
        let dir = std::env::temp_dir().join(format!(
            "metis-prompt-tpl-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();

        let mut list = Vec::new();
        assert!(add_custom(&mut list, " ", "hello", Some(Mode::TextVideo)).is_err());
        let added = add_custom(&mut list, "Neon", "0-8s: Rain\n", Some(Mode::TextVideo)).unwrap();
        save(&dir, &list).unwrap();
        let loaded = load(&dir);
        assert_eq!(loaded, list);

        let scoped =
            templates_for_context(PromptContext::default(), &loaded, TemplateScope::Custom);
        assert_eq!(scoped.len(), 1);
        assert_eq!(scoped[0].id, added.id);

        assert_eq!(
            apply_template_text("", "Line A", InsertMode::Append),
            "Line A"
        );
        assert_eq!(
            apply_template_text("First", "Second", InsertMode::Append),
            "First\nSecond"
        );
        assert_eq!(
            apply_template_text("First", "Second", InsertMode::Replace),
            "Second"
        );

        assert!(delete_custom(&mut list, &added.id));
        assert!(list.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn next_time_range_continues_from_last_shot() {
        let ctx = PromptContext {
            mode: Mode::TextVideo,
            duration_seconds: Some(15),
            ..Default::default()
        };
        let first = next_time_range_snippet("", ctx);
        assert!(first.contains("0–5"));
        assert!(
            !matches!(validate_prompt_timing(&first, ctx), TimingCheck::Error(_)),
            "first inserted range must not trigger a syntax error: {first}"
        );

        let second = next_time_range_snippet(&first, ctx);
        assert!(second.starts_with('\n') && second.contains("5–10"));
        let combined = format!("{first}{second}");
        let third = next_time_range_snippet(&combined, ctx);
        assert!(third.starts_with('\n') && third.contains("10–15"));
        let full = format!("{combined}{third}");
        assert_eq!(
            validate_prompt_timing(&full, ctx),
            TimingCheck::ValidTimeline {
                shots: vec![(0, 5), (5, 10), (10, 15)],
                total_seconds: 15,
            }
        );

        // Even if an earlier shot body was cleared, inserting continues cleanly.
        let after_empty_body = next_time_range_snippet("0–5秒：", ctx);
        assert!(after_empty_body.contains("5–10"));
    }

    #[test]
    fn timed_prompt_beats_apply_only_above_15_seconds() {
        let short = PromptContext {
            mode: Mode::TextVideo,
            duration_seconds: Some(10),
            frames: 240,
            ..Default::default()
        };
        assert!(matches!(
            validate_prompt_timing("first || second", short),
            TimingCheck::Error(_)
        ));

        let long = PromptContext {
            mode: Mode::TextVideo,
            duration_seconds: Some(16),
            frames: 384,
            ..Default::default()
        };
        assert!(matches!(
            validate_prompt_timing("first || second", long),
            TimingCheck::ValidRelay { beats: 2, windows } if windows >= 2
        ));
        assert!(matches!(
            validate_prompt_timing("first || second || third", long),
            TimingCheck::ValidRelay { beats: 3, .. }
        ));
    }
}
