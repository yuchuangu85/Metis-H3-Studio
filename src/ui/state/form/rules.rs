//! Model transitions operate on values, without GPUI entities or filesystem lookups.
use super::{CanvasPreset, options::family_default_steps};
use crate::model::{AttentionMode, LtxPipeline, Mode, ModelFamily, Options, Request, SamplerMode};
use crate::timed::Resolution;

pub(super) struct ModeRecipe {
    pub fast: bool,
    pub steps: u32,
    pub workflow: Options,
}

/// A mode switch resets workflow controls, unlike replay of a saved request.
pub(super) fn mode_recipe(
    family: ModelFamily,
    previous: Mode,
    mode: Mode,
    fast: bool,
    workflow: &Options,
    previous_steps: Option<u32>,
) -> ModeRecipe {
    let fast = fast && family.supports_fast(previous) && family.supports_fast(mode);
    let pih3_dwd = workflow.pih3_dwd && !fast && family.supports_pih3_dwd(mode);
    let fasth3_v2 = workflow.fasth3_v2 && !fast && !pih3_dwd && family.supports_fasth3_v2(mode);
    let steps = if fast {
        Mode::FAST_STEPS
    } else if pih3_dwd {
        4
    } else if fasth3_v2 {
        8
    } else if mode == Mode::ViggleSwap {
        mode.default_steps()
    } else {
        previous_steps
            .filter(|&steps| {
                // Base video selectors can carry a saved non-preset step count.
                let from_base =
                    family.supports_fast(previous) && !workflow.pih3_dwd && !workflow.fasth3_v2;
                if family.supports_fast(mode) && !from_base {
                    Mode::step_enabled(steps, false)
                } else {
                    (1..=200).contains(&steps)
                }
            })
            .unwrap_or_else(|| family_default_steps(family, mode))
    };
    ModeRecipe {
        fast,
        steps,
        workflow: Options {
            pih3_dwd,
            fasth3_v2,
            joint_window: mode == Mode::LongClip,
            ..Default::default()
        },
    }
}

/// The seconds field can differ from the workflow flag after a custom edit.
pub(super) fn mode_duration(
    family: ModelFamily,
    mode: Mode,
    was_timed: bool,
    seconds: Option<u32>,
    preset: CanvasPreset,
    manual: Option<(u32, u32, u32)>,
) -> Option<u32> {
    if !family.supports_duration(mode) {
        return None;
    }
    if was_timed || matches!(mode, Mode::FirstLast | Mode::Reference) {
        return Some(seconds.filter(|n| (1..=300).contains(n)).unwrap_or(5));
    }
    if !family.supports_timeline(mode) {
        return None;
    }
    let (width, height, frames) = manual?;
    timed_canvas_from_manual(width, height, frames, seconds?, preset.resolution?)
        .map(|(seconds, _)| seconds)
}

pub(super) fn mode_preset(
    mode: Mode,
    previous: CanvasPreset,
    presets: &[CanvasPreset],
) -> CanvasPreset {
    if previous.is_custom() {
        return CanvasPreset::custom();
    }
    if mode == Mode::ViggleSwap {
        if previous.resolution.is_none() && presets.contains(&previous) {
            return previous;
        }
        return presets
            .iter()
            .copied()
            .find(|p| !p.is_custom())
            .unwrap_or_else(CanvasPreset::custom);
    }
    if previous.resolution.is_some() {
        previous
    } else {
        CanvasPreset::standard(Resolution::default())
    }
}

pub(super) fn manual_canvas_for_timed(
    seconds: u32,
    resolution: Resolution,
) -> Option<(u32, u32, u32)> {
    let (canvas, _) = resolution.sizes().ok()?;
    let frames = crate::timed::grid_frames(seconds).ok()?;
    Some((canvas.0, canvas.1, frames))
}

pub(super) fn timed_canvas_from_manual(
    width: u32,
    height: u32,
    frames: u32,
    seconds: u32,
    resolution: Resolution,
) -> Option<(u32, Resolution)> {
    let (canvas, _) = resolution.sizes().ok()?;
    let grid = crate::timed::grid_frames(seconds).ok()?;
    ((width, height) == canvas && frames == grid).then_some((seconds, resolution))
}

pub(super) fn aligned_custom_canvas(family: ModelFamily, width: u32, height: u32) -> (u32, u32) {
    let multiple = family.resolution_multiple();
    let align = |value: u32| (value.clamp(32, 8192).div_ceil(multiple) * multiple).min(8192);
    (align(width), align(height))
}

/// Nearest MiniMax-H3 manual-window frame count (17n+5).
pub(super) fn snap_h3_frames(frames: u32) -> u32 {
    let n = (frames.clamp(5, 1025) - 5 + 8) / 17;
    5 + n * 17
}

/// FastH3 owns its attention mode; a hidden Veda/Sol choice must not leak into the request.
pub(super) fn effective_attention(fast: bool, attention: AttentionMode) -> AttentionMode {
    if fast { AttentionMode::Auto } else { attention }
}

fn supported_mode(family: ModelFamily, mode: Mode) -> Mode {
    if family.supports_mode(mode) {
        mode
    } else {
        Mode::TextVideo
    }
}

/// Only a complete, duration-matched timeline may exceed one LTX window.
fn switch_duration(r: &Request, family: ModelFamily, mode: Mode) -> Option<u32> {
    let seconds = r
        .advanced
        .duration_seconds
        .filter(|_| family.supports_duration(mode))?;
    if family != ModelFamily::LtxVideo || seconds <= crate::ltx::MAX_SECONDS {
        return Some(seconds);
    }
    let timeline_ok = family.supports_timeline(mode)
        && crate::timeline::shots(r).is_ok_and(|shots| {
            !shots.is_empty()
                && shots
                    .iter()
                    .all(|shot| shot.end - shot.start <= crate::ltx::MAX_SECONDS)
        });
    Some(if timeline_ok {
        seconds
    } else {
        crate::ltx::MAX_SECONDS
    })
}

/// Start with the new family’s defaults, retaining compatible endpoints and geometry.
pub(super) fn switch_family(
    current: Request,
    family: ModelFamily,
    preset: CanvasPreset,
    first_frame_size: Option<(u32, u32)>,
) -> Request {
    let mode = supported_mode(family, current.mode);
    let duration_seconds = switch_duration(&current, family, mode);
    let frames = current.frames.clamp(1, 1025);
    let frames = match (family, duration_seconds) {
        (ModelFamily::LtxVideo, Some(seconds)) => crate::ltx::frames_for_seconds(seconds),
        (ModelFamily::LtxVideo, None) => crate::ltx::snap_frames(frames),
        (ModelFamily::H3, Some(seconds)) => snap_h3_frames(seconds.saturating_mul(24)),
        (ModelFamily::H3, None) => snap_h3_frames(frames),
        (ModelFamily::Wan22, _) => crate::wan::snap_frames(frames),
        (ModelFamily::HunyuanVideo15, _) => crate::hunyuan::snap_frames(frames),
    };
    let timed = duration_seconds.is_some();
    let (width, height) = if mode == Mode::FirstLast
        && let Some((img_w, img_h)) = first_frame_size
    {
        if let Some(res) = preset.resolution {
            crate::timed::aspect_fit_for_preset(img_w, img_h, res.short_side, timed)
        } else {
            crate::timed::aspect_fit_for_image(img_w, img_h, timed)
        }
    } else if preset.is_custom() {
        aligned_custom_canvas(family, current.width, current.height)
    } else {
        preset.size(timed)
    };
    let (width, height) = family.clamp_resolution(width, height);
    normalize(Request {
        family,
        mode,
        width,
        height,
        frames,
        steps: family_default_steps(family, mode),
        advanced: Options {
            duration_seconds,
            ..Default::default()
        },
        prompt: current.prompt,
        seed: current.seed,
        first: current.first,
        last: current.last,
        lora_enabled: false,
        ..Default::default()
    })
}

/// Historical requests retain their own steps and geometry, not switch defaults.
pub(super) fn replay(saved: &Request) -> Request {
    let mut r = saved.clone();
    r.mode = supported_mode(r.family, r.mode);
    if r.mode == Mode::RefModBake
        && let Some(source) = r.advanced.source.take()
    {
        r.references.insert(0, source);
    }
    normalize(r)
}

/// Shared by submit and replay. Strip incompatible hidden controls without
/// correcting user-entered numbers or bypassing validation of visible inputs.
pub(super) fn normalize(mut r: Request) -> Request {
    strip_inputs(&mut r);
    strip_workflow_fields(&mut r);
    strip_recipes_and_lora(&mut r);
    strip_attention_and_draft(&mut r);
    r
}

fn strip_inputs(r: &mut Request) {
    let (family, mode) = (r.family, r.mode);
    let options = &mut r.advanced;
    if !family.supports_endpoints(mode) {
        r.first = None;
    }
    if !family.supports_last_frame(mode) {
        r.last = None;
    }
    if mode.max_references() == 0 {
        r.references.clear();
    }
    if !family.supports_duration(mode) {
        options.duration_seconds = None;
    }
    options.post_upscale = options
        .post_upscale
        .filter(|post| family.supports_post_upscale(mode) && post.upscale());
    if family != ModelFamily::LtxVideo {
        options.ltx_pipeline = LtxPipeline::OneStage;
        options.ltx_low_ram = false;
    }
    if options.ltx_pipeline != LtxPipeline::TwoStage {
        options.ltx_refine_audio = false;
    }
    if family == ModelFamily::H3 || options.ltx_pipeline == LtxPipeline::Distilled {
        options.negative_prompt.clear();
    }
}

fn strip_workflow_fields(r: &mut Request) {
    let mode = r.mode;
    let options = &mut r.advanced;
    if !mode.workflow() && !matches!(mode, Mode::RefModVideo | Mode::RefModBake) {
        options.source = None;
    }
    if mode != Mode::RefModVideo {
        options.extra_modules.clear();
    }
    if mode != Mode::Repaint {
        options.mask = None;
        options.outpaint = false;
        options.facefix = false;
    } else if !mode.supports_outpaint(options.source.as_deref()) {
        options.outpaint = false;
    }
    if mode != Mode::ViggleSwap {
        options.pins.clear();
        options.viggle_edit = false;
    }
}

fn strip_recipes_and_lora(r: &mut Request) {
    let (family, mode) = (r.family, r.mode);
    let options = &mut r.advanced;
    r.fast &= family.supports_fast(mode);
    options.pih3_dwd &= family.supports_pih3_dwd(mode) && !r.fast;
    options.fasth3_v2 &= family.supports_fasth3_v2(mode) && !r.fast && !options.pih3_dwd;
    let fixed = options.pih3_dwd || options.fasth3_v2;
    if fixed || !family.supports_lora(mode, r.fast) {
        r.lora = None;
        r.lora_enabled = false;
        options.lora_scale = None;
        options.extra_loras.clear();
    }
    options.sol_turbo &= family == ModelFamily::H3 && mode == Mode::TextVideo && !r.fast && !fixed;
    options.joint_window &= family == ModelFamily::H3 && !options.pih3_dwd;
}

fn strip_attention_and_draft(r: &mut Request) {
    let (family, mode) = (r.family, r.mode);
    let options = &mut r.advanced;
    let fixed = options.pih3_dwd || options.fasth3_v2;
    options.attention_int8 &= family.supports_int8_attention(mode, options);
    if !family.supports_veda(mode)
        || options.fasth3_v2
        || (options.pih3_dwd && options.attention == AttentionMode::Veda)
    {
        options.attention = AttentionMode::Auto;
    }
    options.attention = effective_attention(r.fast, options.attention);
    if fixed || !family.supports_renoise(mode) {
        options.sampler = SamplerMode::Euler;
    }
    strip_draft(r);
}

fn strip_draft(r: &mut Request) {
    let options = &mut r.advanced;
    let blocked = options.pih3_dwd
        || options.fasth3_v2
        || r.fast
        || !r.family.supports_draft_steps(r.mode)
        || options
            .duration_seconds
            .is_some_and(|s| s > ModelFamily::SINGLE_PASS_MAX_SECONDS)
        || !r.references.is_empty()
        || r.first.is_some()
        || r.last.is_some();
    options.draft_steps = if blocked {
        0
    } else {
        options.draft_steps.min(r.steps.saturating_sub(1))
    };
}
