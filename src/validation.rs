//! H3 request validation and cross-workflow policy checks.
use crate::{
    backend::{self, bake_sources, file, flag},
    model::{Mode, Request},
    timed, timeline,
    tools::{input, keyframe, local_tool, mask, source},
};

pub(crate) fn validate_h3(r: &Request) -> Result<(), String> {
    validate_timing(r)?;
    match r.mode {
        Mode::RefModBake => return validate_bake(r),
        Mode::RefModVideo => validate_modules(r)?,
        _ => {}
    }
    validate_mode_options(r)?;
    if r.mode.workflow() {
        check_workflow(r)?;
    }
    if r.mode.upscale() {
        return Ok(());
    }
    validate_generation(r)?;
    validate_sampling(r)?;
    validate_references(r)?;
    validate_loras(r)
}

fn validate_timing(r: &Request) -> Result<(), String> {
    if r.advanced.duration_seconds.is_some() {
        validate_timed(r)?;
    } else if r.mode.supports_duration() || r.mode.supports_endpoints() {
        if !timeline::parse(&r.prompt)?.is_empty() {
            return Err(tr!("timeline.timed_mode").into());
        }
        if r.mode != Mode::LongClip && r.prompt.contains("||") {
            return Err(tr!("longclip.03").into());
        }
    }
    Ok(())
}
fn validate_bake(r: &Request) -> Result<(), String> {
    if r.advanced.ref_strength > 100 {
        return Err(tr!("backend.14").into());
    }
    let p = bake_sources(r);
    if !(1..=r.mode.max_references()).contains(&p.len()) {
        return Err(tr!("backend.15").into());
    }
    for path in p {
        flag(path)?;
        if !path.is_absolute() || !file(path) {
            return Err(tr!("backend.16").into());
        }
    }
    Ok(())
}

fn validate_modules(r: &Request) -> Result<(), String> {
    let path = r
        .advanced
        .source
        .as_deref()
        .filter(|p| p.is_absolute() && file(p) && p.extension().is_some_and(|e| e == "safetensors"))
        .ok_or(tr!("backend.17"))?;
    if r.advanced.extra_modules.len() > 8 {
        return Err(tr!("backend.18").into());
    }
    let mut bytes = 0;
    let mut active = 0;
    for (f, n) in std::iter::once((path, r.advanced.ref_strength)).chain(
        r.advanced
            .extra_modules
            .iter()
            .map(|(p, n)| (p.as_path(), *n)),
    ) {
        if !f.is_absolute() || n > 100 {
            return Err(tr!("backend.19").into());
        }
        bytes += f.metadata().map_err(|e| e.to_string())?.len();
        if bytes > 256 << 20 {
            return Err(tr!("backend.20").into());
        }
        active += crate::refmod::active_members(f, n)?;
    }
    if !(1..=16).contains(&active) {
        return Err(tr!("backend.21").into());
    }
    Ok(())
}

fn validate_mode_options(r: &Request) -> Result<(), String> {
    if r.mode == Mode::ViggleSwap
        && (r.steps != r.mode.default_steps() || r.fast || (r.lora_enabled && r.lora.is_some()))
    {
        return Err(tr!("backend.22").into());
    }
    if r.mode.supports_attention_tuning()
        && ((r.advanced.sampler == crate::model::SamplerMode::Renoise
            && !r.mode.supports_renoise())
            || (r.advanced.attention == crate::model::AttentionMode::Veda
                && !r.mode.supports_veda()))
    {
        return Err(tr!("backend.43").into());
    }
    Ok(())
}

fn validate_generation(r: &Request) -> Result<(), String> {
    let timed = r.advanced.duration_seconds.is_some();
    if r.prompt.trim().is_empty() || r.prompt.contains('\0') || r.prompt.len() > 65536 {
        return Err(tr!("backend.23").into());
    }
    if !timed
        && (!(32..=8192).contains(&r.width)
            || !(32..=8192).contains(&r.height)
            || !r.width.is_multiple_of(32)
            || !r.height.is_multiple_of(32))
    {
        return Err(tr!("backend.24").into());
    }
    if !(1..=200).contains(&r.steps) {
        return Err(tr!("backend.25").into());
    }
    if !timed
        && !matches!(r.mode, Mode::Image | Mode::LongClip)
        && (!(5..=1025).contains(&r.frames) || !(r.frames - 5).is_multiple_of(17))
    {
        return Err(tr!("backend.26").into());
    }
    Ok(())
}

fn validate_sampling(r: &Request) -> Result<(), String> {
    let timed = r.advanced.duration_seconds.is_some();
    if r.fast && (!r.mode.supports_fast() || !Mode::step_enabled(r.steps, true))
        || (r.lora_enabled && r.lora.is_some() && !r.mode.supports_lora(r.fast))
    {
        return Err(tr!("backend.27").into());
    }
    if r.advanced.draft_steps > 0
        && (!r.mode.supports_draft_steps()
            || r.advanced.draft_steps >= r.steps
            || r.first.is_some()
            || r.last.is_some()
            || !r.references.is_empty()
            || (!timed && (!r.width.is_multiple_of(64) || !r.height.is_multiple_of(64))))
    {
        return Err(tr!("backend.27").into());
    }
    if r.advanced.sol_turbo && r.mode != Mode::TextVideo {
        return Err(tr!("backend.27").into());
    }
    if r.advanced.attention == crate::model::AttentionMode::Veda && r.fast {
        return Err(tr!("backend.44").into());
    }
    if r.advanced.pih3_dwd {
        validate_pih3(r)?;
    }
    if r.advanced.fasth3_v2 {
        validate_fasth3_v2(r)?;
    }
    if r.advanced.outpaint && r.mode != Mode::Repaint {
        return Err(tr!("backend.27").into());
    }
    Ok(())
}

fn validate_pih3(r: &Request) -> Result<(), String> {
    if !matches!(r.mode, Mode::TextVideo | Mode::FirstLast)
        || !matches!(r.steps, 2 | 4)
        || r.fast
        || r.advanced.fasth3_v2
        || (r.lora_enabled && r.lora.is_some())
        || !r.advanced.extra_loras.is_empty()
        || r.advanced.draft_steps > 0
        || r.advanced.sampler == crate::model::SamplerMode::Renoise
        || r.advanced.attention == crate::model::AttentionMode::Veda
        || r.advanced.sol_turbo
        || r.advanced.joint_window
        || r.advanced.duration_seconds.is_some_and(|s| s > 5)
        || (r.advanced.duration_seconds.is_none() && r.frames > 124)
    {
        return Err(tr!("backend.27").into());
    }
    Ok(())
}

fn validate_fasth3_v2(r: &Request) -> Result<(), String> {
    if r.mode != Mode::TextVideo
        || r.steps != 8
        || r.fast
        || r.advanced.pih3_dwd
        || r.first.is_some()
        || r.last.is_some()
        || !r.references.is_empty()
        || r.advanced.source.is_some()
        || r.advanced.mask.is_some()
        || (r.lora_enabled && r.lora.is_some())
        || !r.advanced.extra_loras.is_empty()
        || r.advanced.draft_steps > 0
        || r.advanced.sampler == crate::model::SamplerMode::Renoise
        || r.advanced.attention != crate::model::AttentionMode::Auto
        || r.advanced.sol_turbo
    {
        return Err(tr!("backend.27").into());
    }
    Ok(())
}

fn validate_references(r: &Request) -> Result<(), String> {
    if r.mode == Mode::FirstLast && r.first.is_none() && r.last.is_none() {
        return Err(tr!("backend.28").into());
    }
    if !r.mode.supports_endpoints() && (r.first.is_some() || r.last.is_some()) {
        return Err(tr!("backend.29").into());
    }
    for p in [&r.first, &r.last].into_iter().flatten() {
        keyframe(p)?;
    }
    if r.mode == Mode::Reference && r.references.is_empty() {
        return Err(tr!("backend.31").into());
    }
    if r.mode.max_references() == 0 && !r.references.is_empty() {
        return Err(tr!("backend.32").into());
    }
    let (mut images, mut clips, mut sounds) = (0, 0, 0);
    for p in &r.references {
        let f = flag(p)?;
        if !file(p) || r.mode == Mode::Image && f != "--reference" {
            return Err(tr!("backend.33", p.display()));
        }
        match f {
            "--reference" => images += 1,
            "--reference-video" => clips += 1,
            _ => sounds += 1,
        }
    }
    let (max_images, max_clips, max_sounds) = r.mode.reference_limits();
    if clips > max_clips || sounds > max_sounds || (r.mode == Mode::Repaint && images > max_images)
    {
        return Err(tr!("backend.34").into());
    }
    if images > max_images || r.references.len() > r.mode.max_references() {
        return Err(tr!("backend.35").into());
    }
    Ok(())
}

fn validate_loras(r: &Request) -> Result<(), String> {
    if r.lora_enabled
        && let Some(p) = &r.lora
        && (!file(p) || p.extension().is_none_or(|e| e != "safetensors"))
    {
        return Err(tr!("backend.36").into());
    }
    if let Some(scale) = r.advanced.lora_scale
        && (!scale.is_finite() || !(0.0..=2.0).contains(&scale))
    {
        return Err(tr!("backend.27").into());
    }
    if !r.advanced.extra_loras.is_empty() {
        if !r.mode.supports_lora(r.fast) || r.advanced.extra_loras.len() > 8 {
            return Err(tr!("backend.27").into());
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
    }
    Ok(())
}

fn check_workflow(r: &Request) -> Result<(), String> {
    if !(r.mode.upscale() && backend::image_output(r)) {
        local_tool("ffmpeg")?;
        local_tool("ffprobe")?;
    }
    match r.mode {
        Mode::Repaint => {
            let source = source(r)?;
            if r.advanced.outpaint
                && !source
                    .extension()
                    .and_then(|ext| ext.to_str())
                    .is_some_and(|ext| {
                        ["png", "jpg", "jpeg"].contains(&ext.to_ascii_lowercase().as_str())
                    })
            {
                return Err(tr!("advanced.22").into());
            }
            if r.advanced.facefix && r.advanced.mask.is_none() {
                return Err(tr!("advanced.05").into());
            }
            if r.advanced.mask.is_some() {
                mask(r)?;
            }
            if !(1..=100).contains(&r.advanced.denoise) {
                return Err(tr!("advanced.06").into());
            }
        }
        Mode::LongClip => {
            crate::longclip::check(r)?;
        }
        Mode::Replace | Mode::ViggleSwap => {
            source(r)?;
            if r.references.is_empty() || r.references.len() > r.mode.max_references() {
                return Err(tr!("advanced.07").into());
            }
            for p in &r.references {
                input(Some(p), &["png", "jpg", "jpeg"], tr!("advanced.08"))?;
            }
            if r.mode == Mode::ViggleSwap && r.advanced.keyframe_until > 100 {
                return Err(tr!("advanced.09").into());
            }
            if r.mode == Mode::ViggleSwap && !r.advanced.pins.trim().is_empty() {
                let parts: Vec<_> = r.advanced.pins.split(',').map(str::trim).collect();
                let mut used = std::collections::HashSet::new();
                if parts.len() != r.references.len()
                    || parts.iter().any(|s| {
                        *s != "none"
                            && s.parse::<u32>()
                                .ok()
                                .is_none_or(|n| n >= r.frames || !used.insert(n))
                    })
                    || used.is_empty()
                {
                    return Err(tr!("advanced.10").into());
                }
            }
        }
        Mode::SeedVR2 | Mode::RelayVSR => {
            source(r)?;
            crate::upscale::check(r)?
        }
        _ => return Err(tr!("advanced.11").into()),
    };
    Ok(())
}
fn validate_timed(r: &Request) -> Result<(), String> {
    timed::validate_shape(r)?;
    let shots = timeline::shots(r)?;
    if !shots.is_empty() && r.mode != Mode::TextVideo {
        return Err(tr!("timeline.timed_mode").into());
    }
    if shots.is_empty() {
        return timed::check(r);
    }
    local_tool("ffmpeg")?;
    local_tool("ffprobe")?;
    for (index, shot) in shots.iter().enumerate() {
        let delivery = timeline::delivery(r, shot, index);
        timed::validate_segment(&delivery)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{Mode, Request, validate_h3 as validate};
    use serde_json::{Value, json};
    use std::{fs, path::Path};

    #[test]
    fn historical_base_steps_remain_valid_while_fast_is_fixed() {
        let mut r = Request {
            prompt: "test".into(),
            ..Default::default()
        };
        for steps in [1, 4, 6, 8, 12, 16, 20, 37, 200] {
            r.steps = steps;
            r.fast = false;
            assert!(validate(&r).is_ok(), "{steps}");
            r.fast = true;
            assert_eq!(validate(&r).is_ok(), steps == 4, "{steps}");
        }
        r.steps = 4;
        r.lora = Some("custom.safetensors".into());
        assert_eq!(validate(&r).unwrap_err(), tr!("backend.27"));
        r.lora = None;
        r.fast = false;
        for steps in [0, 201] {
            r.steps = steps;
            assert_eq!(validate(&r).unwrap_err(), tr!("backend.25"));
        }
    }

    #[test]
    fn refmod_bake_accepts_legacy_source_without_generation_parameters() {
        let mut r = Request {
            mode: Mode::RefModBake,
            steps: 0,
            frames: 0,
            ..Default::default()
        };
        r.advanced.source = Some(Path::new(env!("CARGO_MANIFEST_DIR")).join("packaging/Metis.png"));
        assert!(validate(&r).is_ok());
        r.advanced.ref_strength = 101;
        assert_eq!(validate(&r).unwrap_err(), tr!("backend.14"));
    }

    #[test]
    fn reference_limits_and_endpoints_follow_the_mode() {
        let image = Path::new(env!("CARGO_MANIFEST_DIR")).join("packaging/Metis.png");
        let video = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/av64.mp4");
        let mut r = Request {
            prompt: "test".into(),
            first: Some(image.clone()),
            ..Default::default()
        };
        assert_eq!(validate(&r).unwrap_err(), tr!("backend.29"));
        r.mode = Mode::FirstLast;
        assert!(validate(&r).is_ok());
        r.last = Some("/missing.png".into());
        assert_eq!(validate(&r).unwrap_err(), tr!("backend.45", "/missing.png"));
        r.last = None;
        r.first = None;
        assert_eq!(validate(&r).unwrap_err(), tr!("backend.28"));
        for (mode, count) in [
            (Mode::Image, 9),
            (Mode::Reference, 9),
            (Mode::RefModBake, 9),
            (Mode::Repaint, 6),
            (Mode::ViggleSwap, 9),
            (Mode::Replace, 1),
        ] {
            r.mode = mode;
            r.steps = 6;
            r.advanced.source = mode.workflow().then(|| video.clone());
            r.references = vec![image.clone(); count];
            assert!(validate(&r).is_ok(), "{mode:?}");
            r.references.push(image.clone());
            assert!(validate(&r).is_err(), "{mode:?}");
        }
        r.mode = Mode::Reference;
        r.references = vec![video.clone(); 3];
        assert!(validate(&r).is_ok());
        r.references.push(video);
        assert_eq!(validate(&r).unwrap_err(), tr!("backend.34"));
    }

    #[test]
    fn manual_single_window_rejects_relay_syntax() {
        let mut r = Request {
            prompt: "first || second".into(),
            ..Default::default()
        };
        assert!(validate(&r).is_err());
        r.prompt = "one scene".into();
        assert!(validate(&r).is_ok());
    }

    #[test]
    fn outpaint_is_limited_to_still_repaint() {
        let image = Path::new(env!("CARGO_MANIFEST_DIR")).join("packaging/Metis.png");
        let video = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/av64.mp4");
        let mut r = Request {
            mode: Mode::Repaint,
            prompt: "test".into(),
            advanced: crate::model::Options {
                source: Some(video),
                outpaint: true,
                ..Default::default()
            },
            ..Default::default()
        };
        assert_eq!(validate(&r).unwrap_err(), tr!("advanced.22"));
        r.advanced.source = Some(image);
        assert!(validate(&r).is_ok());
        r.mode = Mode::TextVideo;
        assert!(validate(&r).is_err());
    }

    fn bundle(path: &Path, active: usize) {
        let mut header = json!({});
        let mut members = Vec::new();
        for i in 0..9 {
            let config = if i < active {
                json!({"retention":"weak_reference"})
            } else {
                json!({"retention":0})
            };
            let config = if i % 2 == 0 {
                Value::String(config.to_string())
            } else {
                config
            };
            members.push(json!({"kind":"audio","refmod_config":config}));
            header[format!("ref_{i}")] =
                json!({"shape":[1,32,2,1],"dtype":"F32","data_offsets":[i*256,(i+1)*256]});
        }
        header["__metadata__"] = json!({"refmod_meta":json!({"_format_version":5,"kind":"bundle","members":members}).to_string()});
        let header = serde_json::to_vec(&header).unwrap();
        let mut bytes = (header.len() as u64).to_le_bytes().to_vec();
        bytes.extend(header);
        bytes.extend([0; 9 * 256]);
        fs::write(path, bytes).unwrap();
    }

    #[test]
    fn refmod_counts_active_members_across_bundles() {
        let dir = std::env::temp_dir().join(format!("metis-active-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let first = dir.join("first.safetensors");
        let second = dir.join("second.safetensors");
        let mut r = Request {
            mode: Mode::RefModVideo,
            prompt: "test".into(),
            ..Default::default()
        };
        r.advanced.source = Some(first.clone());
        r.advanced.extra_modules.push((second.clone(), 1));
        bundle(&first, 9);
        for (active, valid) in [(7, true), (8, false), (9, false)] {
            bundle(&second, active);
            assert_eq!(validate(&r).is_ok(), valid, "second bundle: {active}");
        }
        r.advanced.extra_modules[0].1 = 0;
        assert!(validate(&r).is_ok());
        bundle(&first, 0);
        assert!(validate(&r).is_err());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn veda_and_renoise_respect_mode_and_fast_constraints() {
        let mut r = Request {
            prompt: "a rainy street".into(),
            ..Default::default()
        };
        r.advanced.attention = crate::model::AttentionMode::Veda;
        r.advanced.sampler = crate::model::SamplerMode::Renoise;
        assert!(validate(&r).is_ok());

        r.fast = true;
        r.steps = Mode::FAST_STEPS;
        assert_eq!(validate(&r).unwrap_err(), tr!("backend.44"));

        r.fast = false;
        r.steps = Mode::TextVideo.default_steps();
        r.advanced.attention = crate::model::AttentionMode::Veda;
        r.advanced.sol_turbo = false;
        assert!(validate(&r).is_ok());

        let mut viggle = Request {
            mode: Mode::ViggleSwap,
            prompt: "swap".into(),
            steps: Mode::ViggleSwap.default_steps(),
            ..Default::default()
        };
        viggle.advanced.sampler = crate::model::SamplerMode::Renoise;
        assert_eq!(validate(&viggle).unwrap_err(), tr!("backend.43"));
        viggle.advanced.sampler = crate::model::SamplerMode::Euler;
        viggle.advanced.attention = crate::model::AttentionMode::Veda;
        assert_eq!(validate(&viggle).unwrap_err(), tr!("backend.43"));
    }

    #[test]
    fn fasth3_v2_enforces_t2va_eight_step_constraints() {
        let mut r = Request {
            prompt: "test".into(),
            ..Default::default()
        };
        r.mode = Mode::TextVideo;
        r.steps = 8;
        r.fast = false;
        r.advanced.fasth3_v2 = true;
        assert!(validate(&r).is_ok());

        let mut wrong_mode = r.clone();
        wrong_mode.mode = Mode::FirstLast;
        wrong_mode.first = Some(std::env::current_exe().unwrap());
        assert!(validate(&wrong_mode).is_err());

        let mut wrong_steps = r.clone();
        wrong_steps.steps = 20;
        assert!(validate(&wrong_steps).is_err());

        let mut with_fast = r.clone();
        with_fast.fast = true;
        assert!(validate(&with_fast).is_err());

        let mut with_dwd = r.clone();
        with_dwd.advanced.pih3_dwd = true;
        assert!(validate(&with_dwd).is_err());

        let mut with_veda = r.clone();
        with_veda.advanced.attention = crate::model::AttentionMode::Veda;
        assert!(validate(&with_veda).is_err());

        let mut with_renoise = r.clone();
        with_renoise.advanced.sampler = crate::model::SamplerMode::Renoise;
        assert!(validate(&with_renoise).is_err());
    }

    #[test]
    fn pih3_dwd_enforces_short_single_window_fl2va_euler_constraints() {
        let mut r = Request {
            prompt: "a rainy street".into(),
            steps: 4,
            frames: 124,
            ..Default::default()
        };
        r.advanced.pih3_dwd = true;
        assert!(validate(&r).is_ok());

        r.steps = 2;
        assert!(validate(&r).is_ok());
        r.steps = 8;
        assert!(validate(&r).is_err());
        r.steps = 4;

        r.frames = 141;
        assert!(validate(&r).is_err());
        r.frames = 124;

        r.advanced.duration_seconds = Some(8);
        assert!(validate(&r).is_err());
        r.advanced.duration_seconds = Some(5);
        r.frames = 120;
        r.width = 1280;
        r.height = 720;
        assert!(validate(&r).is_ok());

        r.advanced.sampler = crate::model::SamplerMode::Renoise;
        assert!(validate(&r).is_err());
        r.advanced.sampler = crate::model::SamplerMode::Euler;
        r.advanced.attention = crate::model::AttentionMode::Veda;
        assert!(validate(&r).is_err());
        r.advanced.attention = crate::model::AttentionMode::Sol;
        assert!(validate(&r).is_ok());
        r.mode = Mode::Reference;
        assert!(validate(&r).is_err());
    }
}
