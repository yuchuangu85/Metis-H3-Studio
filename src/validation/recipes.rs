use crate::{
    model::{AttentionMode, Mode, Request, SamplerMode},
    tools::file,
};

fn mode_limit(recipe: &str, supported: &[Mode], mode: Mode) -> String {
    let names = supported
        .iter()
        .map(|mode| mode.name())
        .collect::<Vec<_>>()
        .join(tr!("common.list_separator"));
    tr!("validation.mode", recipe, names, mode.name())
}

fn unsupported(recipe: &str, feature: &'static str) -> String {
    tr!("validation.unsupported", recipe, tr!(feature))
}

fn has_lora(r: &Request) -> bool {
    r.lora_enabled && r.lora.is_some()
}

fn has_extra_loras(r: &Request) -> bool {
    !r.advanced.extra_loras.is_empty()
}

fn reject_conflicts(recipe: &str, checks: &[(bool, &str)]) -> Result<(), String> {
    match checks.iter().find(|(bad, _)| *bad) {
        Some((_, other)) => Err(tr!("validation.exclusive", recipe, other)),
        None => Ok(()),
    }
}

fn reject_unsupported(recipe: &str, checks: &[(bool, &'static str)]) -> Result<(), String> {
    match checks.iter().find(|(bad, _)| *bad) {
        Some((_, feature)) => Err(unsupported(recipe, feature)),
        None => Ok(()),
    }
}

pub(super) fn validate_sampling(r: &Request) -> Result<(), String> {
    validate_fast(r)?;
    validate_draft(r)?;
    if r.advanced.sol_turbo && r.mode != Mode::TextVideo {
        return Err(mode_limit("Sol-Attn", &[Mode::TextVideo], r.mode));
    }
    if r.advanced.attention == AttentionMode::Veda && r.fast {
        return Err(tr!("backend.44").into());
    }
    if r.advanced.pih3_dwd {
        validate_pih3(r)?;
    }
    if r.advanced.fasth3_v2 {
        validate_fasth3_v2(r)?;
    }
    if r.advanced.outpaint && r.mode != Mode::Repaint {
        let recipe = tr!("validation.outpaint");
        return Err(mode_limit(recipe, &[Mode::Repaint], r.mode));
    }
    Ok(())
}

fn validate_fast(r: &Request) -> Result<(), String> {
    if !r.fast {
        if has_lora(r) && !r.mode.supports_lora(false) {
            return Err(unsupported(r.mode.name(), "validation.feature.lora"));
        }
        return Ok(());
    }
    if !r.mode.supports_fast() {
        let supported = [Mode::TextVideo, Mode::FirstLast, Mode::LongClip];
        return Err(mode_limit("FastH3", &supported, r.mode));
    }
    if !Mode::step_enabled(r.steps, true) {
        return Err(tr!("validation.steps_fast", r.steps));
    }
    if has_lora(r) {
        return Err(unsupported("FastH3", "validation.feature.lora"));
    }
    Ok(())
}

fn validate_draft(r: &Request) -> Result<(), String> {
    if r.advanced.draft_steps == 0 {
        return Ok(());
    }
    if !r.mode.supports_draft_steps() {
        let recipe = tr!("validation.draft_sampling");
        let supported = [Mode::TextVideo, Mode::Image];
        return Err(mode_limit(recipe, &supported, r.mode));
    }
    if r.advanced.draft_steps >= r.steps {
        return Err(tr!(
            "validation.draft_steps",
            r.advanced.draft_steps,
            r.steps
        ));
    }
    if r.first.is_some() || r.last.is_some() || !r.references.is_empty() {
        let recipe = tr!("validation.draft_sampling");
        return Err(unsupported(recipe, "validation.feature.draft_inputs"));
    }
    if r.advanced.duration_seconds.is_none()
        && (!r.width.is_multiple_of(64) || !r.height.is_multiple_of(64))
    {
        return Err(tr!("validation.draft_canvas", r.width, r.height));
    }
    Ok(())
}

fn validate_pih3(r: &Request) -> Result<(), String> {
    if !matches!(r.mode, Mode::TextVideo | Mode::FirstLast) {
        let supported = [Mode::TextVideo, Mode::FirstLast];
        return Err(mode_limit("pi-H3 DWD", &supported, r.mode));
    }
    if !matches!(r.steps, 2 | 4) {
        return Err(tr!("validation.steps_pih3", r.steps));
    }
    reject_conflicts(
        "pi-H3 DWD",
        &[
            (r.fast, "FastH3"),
            (r.advanced.fasth3_v2, "FastH3 8-step v2"),
        ],
    )?;
    reject_unsupported(
        "pi-H3 DWD",
        &[
            (has_lora(r), "validation.feature.lora"),
            (has_extra_loras(r), "validation.feature.extra_lora"),
            (r.advanced.draft_steps > 0, "validation.feature.draft"),
            (
                r.advanced.sampler == SamplerMode::Renoise,
                "validation.feature.renoise",
            ),
            (
                r.advanced.attention == AttentionMode::Veda,
                "validation.feature.veda",
            ),
            (r.advanced.sol_turbo, "validation.feature.sol"),
            (r.advanced.joint_window, "validation.feature.joint"),
        ],
    )?;
    if let Some(seconds) = r.advanced.duration_seconds {
        let max_shot = crate::model::ModelFamily::SINGLE_PASS_MAX_TIMED_SECONDS;
        let shots = crate::timeline::shots(r)?;
        if shots.is_empty() {
            if seconds > max_shot {
                return Err(tr!(
                    "validation.duration_limit",
                    "pi-H3 DWD",
                    max_shot,
                    seconds
                ));
            }
        } else if let Some(longest) = shots
            .iter()
            .map(|shot| shot.end.saturating_sub(shot.start))
            .find(|&dur| dur > max_shot)
        {
            return Err(tr!(
                "validation.duration_limit",
                "pi-H3 DWD",
                max_shot,
                longest
            ));
        }
    }
    Ok(())
}

fn validate_fasth3_v2(r: &Request) -> Result<(), String> {
    let recipe = "FastH3 8-step v2";
    if r.mode != Mode::TextVideo {
        return Err(mode_limit(recipe, &[Mode::TextVideo], r.mode));
    }
    if r.steps != 8 {
        return Err(tr!("validation.steps_v2", r.steps));
    }
    reject_conflicts(
        recipe,
        &[(r.fast, "FastH3"), (r.advanced.pih3_dwd, "pi-H3 DWD")],
    )?;
    reject_unsupported(
        recipe,
        &[
            (
                r.first.is_some() || r.last.is_some(),
                "validation.feature.first_last",
            ),
            (!r.references.is_empty(), "validation.feature.references"),
            (r.advanced.source.is_some(), "validation.feature.source"),
            (r.advanced.mask.is_some(), "validation.feature.mask"),
            (has_lora(r), "validation.feature.lora"),
            (has_extra_loras(r), "validation.feature.extra_lora"),
            (r.advanced.draft_steps > 0, "validation.feature.draft"),
            (
                r.advanced.sampler == SamplerMode::Renoise,
                "validation.feature.renoise",
            ),
            (
                r.advanced.attention != AttentionMode::Auto,
                "validation.feature.attention",
            ),
            (r.advanced.sol_turbo, "validation.feature.sol"),
        ],
    )?;
    Ok(())
}

pub(super) fn validate_loras(r: &Request) -> Result<(), String> {
    validate_main_lora(r)?;
    validate_lora_scale(r)?;
    validate_extra_loras(r)
}

fn validate_main_lora(r: &Request) -> Result<(), String> {
    if r.lora_enabled
        && let Some(p) = &r.lora
        && (!file(p) || p.extension().is_none_or(|e| e != "safetensors"))
    {
        return Err(tr!("backend.36").into());
    }
    Ok(())
}

fn validate_lora_scale(r: &Request) -> Result<(), String> {
    if let Some(scale) = r.advanced.lora_scale
        && (!scale.is_finite() || !(0.0..=2.0).contains(&scale))
    {
        return Err(tr!("validation.lora_strength", scale));
    }
    Ok(())
}

fn validate_extra_loras(r: &Request) -> Result<(), String> {
    if !has_extra_loras(r) {
        return Ok(());
    }
    if !r.mode.supports_lora(r.fast) {
        let recipe = if r.fast { "FastH3" } else { r.mode.name() };
        return Err(unsupported(recipe, "validation.feature.extra_lora"));
    }
    if r.advanced.extra_loras.len() > 8 {
        return Err(tr!("validation.lora_count", r.advanced.extra_loras.len()));
    }
    for (p, scale) in &r.advanced.extra_loras {
        if !scale.is_finite()
            || !(0.0..=2.0).contains(scale)
            || !file(p)
            || p.extension().is_none_or(|e| e != "safetensors")
        {
            return Err(tr!("backend.36").into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn request() -> Request {
        Request {
            prompt: "test".into(),
            width: 672,
            height: 384,
            frames: 73,
            steps: 4,
            ..Default::default()
        }
    }

    #[test]
    fn fast_recipe_errors_name_the_violated_constraint() {
        let mut r = request();
        r.fast = true;
        assert!(validate_fast(&r).is_ok());
        r.steps = 20;
        assert_eq!(
            validate_fast(&r).unwrap_err(),
            tr!("validation.steps_fast", 20)
        );
        r.steps = 4;
        r.mode = Mode::Reference;
        assert_eq!(
            validate_fast(&r).unwrap_err(),
            mode_limit(
                "FastH3",
                &[Mode::TextVideo, Mode::FirstLast, Mode::LongClip],
                Mode::Reference
            )
        );
        r.mode = Mode::TextVideo;
        r.lora = Some(PathBuf::from("adapter.safetensors"));
        assert_eq!(
            validate_fast(&r).unwrap_err(),
            unsupported("FastH3", "validation.feature.lora")
        );
    }

    #[test]
    fn dwd_and_v2_errors_name_the_violated_constraint() {
        let mut r = request();
        r.advanced.pih3_dwd = true;
        r.advanced.duration_seconds = Some(10);
        assert!(validate_pih3(&r).is_ok());
        r.advanced.duration_seconds = Some(43);
        assert_eq!(
            validate_pih3(&r).unwrap_err(),
            tr!("validation.duration_limit", "pi-H3 DWD", 42, 43)
        );
        r.advanced.duration_seconds = Some(60);
        r.prompt = "0-45s: first\n45-60s: second".into();
        assert_eq!(
            validate_pih3(&r).unwrap_err(),
            tr!("validation.duration_limit", "pi-H3 DWD", 42, 45)
        );
        r.prompt = "0-30s: first\n30-60s: second".into();
        assert!(validate_pih3(&r).is_ok());
        r.prompt = "test".into();
        r.advanced.duration_seconds = None;
        r.frames = 243;
        assert!(validate_pih3(&r).is_ok());
        r.advanced.sampler = SamplerMode::Renoise;
        assert_eq!(
            validate_pih3(&r).unwrap_err(),
            unsupported("pi-H3 DWD", "validation.feature.renoise")
        );
        let mut v2 = request();
        v2.steps = 8;
        v2.advanced.fasth3_v2 = true;
        v2.advanced.attention_int8 = true;
        assert!(validate_fasth3_v2(&v2).is_ok());
        v2.mode = Mode::FirstLast;
        assert_eq!(
            validate_fasth3_v2(&v2).unwrap_err(),
            mode_limit("FastH3 8-step v2", &[Mode::TextVideo], Mode::FirstLast)
        );
        v2.mode = Mode::TextVideo;
        v2.advanced.attention = AttentionMode::Veda;
        assert_eq!(
            validate_fasth3_v2(&v2).unwrap_err(),
            unsupported("FastH3 8-step v2", "validation.feature.attention")
        );
    }

    #[test]
    fn lora_errors_name_the_violated_constraint() {
        let mut r = request();
        r.advanced.lora_scale = Some(-1.0);
        assert_eq!(
            validate_loras(&r).unwrap_err(),
            tr!("validation.lora_strength", -1.0_f32)
        );
        r.advanced.lora_scale = None;
        r.advanced.extra_loras = vec![(PathBuf::from("a.safetensors"), 1.0); 9];
        assert_eq!(
            validate_loras(&r).unwrap_err(),
            tr!("validation.lora_count", 9)
        );
        r.advanced.extra_loras.clear();
        r.fast = true;
        r.advanced
            .extra_loras
            .push((PathBuf::from("a.safetensors"), 1.0));
        assert_eq!(
            validate_loras(&r).unwrap_err(),
            unsupported("FastH3", "validation.feature.extra_lora")
        );
    }
}
