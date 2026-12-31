use super::{PromptContext, TimingCheck, planned_longclip_windows};
use crate::{
    model::{Mode, ModelFamily, Request},
    timeline::Shot,
};

/// Validate timeline markers and `||` window segments against the current mode and duration.
pub(crate) fn validate_prompt_timing(text: &str, ctx: PromptContext) -> TimingCheck {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return TimingCheck::Empty;
    }
    match crate::timeline::parse(trimmed) {
        Err(error) => return TimingCheck::Error(error),
        Ok(shots) if !shots.is_empty() => return validate_timeline_shots(&shots, ctx),
        Ok(_) => {}
    }
    if trimmed.contains("||") {
        return validate_relay_prompt(trimmed, ctx);
    }
    TimingCheck::Untimed
}

fn validate_timeline_shots(shots: &[Shot], ctx: PromptContext) -> TimingCheck {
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
    if let Some(error) = check_single_shot_ceiling(shots, ctx) {
        return TimingCheck::Error(error);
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
    TimingCheck::ValidTimeline {
        shots: ranges,
        total_seconds: script_seconds,
    }
}

fn check_single_shot_ceiling(shots: &[Shot], ctx: PromptContext) -> Option<String> {
    let max_shot = ctx.max_single_shot_seconds()?;
    let longest = shots
        .iter()
        .map(|shot| shot.end.saturating_sub(shot.start))
        .find(|&dur| dur > max_shot)?;
    Some(if ctx.family == ModelFamily::LtxVideo {
        tr!("ltx.duration_max").to_owned()
    } else {
        tr!("validation.duration_limit", "pi-H3 DWD", max_shot, longest)
    })
}

fn validate_relay_prompt(trimmed: &str, ctx: PromptContext) -> TimingCheck {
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
    validate_timed_relay(trimmed, beats.len(), ctx)
}

fn validate_timed_relay(trimmed: &str, beats: usize, ctx: PromptContext) -> TimingCheck {
    let Some(seconds) = ctx
        .duration_seconds
        .filter(|_| ctx.mode.supports_duration())
    else {
        return TimingCheck::Untimed;
    };
    let Ok(grid) = crate::timed::grid_frames(seconds) else {
        return TimingCheck::Untimed;
    };
    if grid <= crate::timed::SINGLE_PASS_MAX_FRAMES || ctx.pih3_dwd {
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
    match crate::longclip::plan(&req) {
        Ok(windows) => TimingCheck::ValidRelay {
            beats,
            windows: windows.len(),
        },
        Err(_) => TimingCheck::Untimed,
    }
}
