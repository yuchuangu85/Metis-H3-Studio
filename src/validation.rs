//! Request validation and cross-workflow policy checks.
use crate::{
    backend::{self, bake_sources, file, flag},
    model::{Mode, Request},
    timed, timeline,
    tools::{input, local_tool, mask, source},
};

pub(crate) fn validate(r: &Request) -> Result<(), String> {
    let timed = r.advanced.duration_seconds.is_some();
    if timed {
        validate_timed(r)?;
    } else if matches!(r.mode, Mode::TextVideo | Mode::FirstLast | Mode::LongClip)
        && !crate::timeline::parse(&r.prompt)?.is_empty()
    {
        return Err(tr!("timeline.timed_mode").into());
    }
    if r.mode == Mode::RefModBake {
        if r.advanced.ref_strength > 100 {
            return Err(tr!("backend.14").into());
        }
        let p = bake_sources(r);
        if !(1..=9).contains(&p.len()) {
            return Err(tr!("backend.15").into());
        }
        for path in p {
            flag(path)?;
            if !path.is_absolute() || !file(path) {
                return Err(tr!("backend.16").into());
            }
        }
        return Ok(());
    }
    if r.mode == Mode::RefModVideo {
        let path = r
            .advanced
            .source
            .as_deref()
            .filter(|p| {
                p.is_absolute() && file(p) && p.extension().is_some_and(|e| e == "safetensors")
            })
            .ok_or(tr!("backend.17"))?;
        if r.advanced.extra_modules.len() > 8 {
            return Err(tr!("backend.18").into());
        }
        let mut bytes = 0;
        let mut enabled = false;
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
            crate::refmod::check(f)?;
            enabled |= n > 0;
        }
        if !enabled {
            return Err(tr!("backend.21").into());
        }
    }
    if r.mode == Mode::ViggleSwap && (r.steps != 6 || r.fast || r.lora.is_some()) {
        return Err(tr!("backend.22").into());
    }
    if r.mode.workflow() {
        check_workflow(r)?;
    }
    if r.mode.upscale() {
        return Ok(());
    }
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
    if r.fast
        && (!matches!(r.mode, Mode::TextVideo | Mode::FirstLast | Mode::LongClip)
            || r.steps != 4
            || r.lora.is_some())
    {
        return Err(tr!("backend.27").into());
    }
    if r.mode == Mode::FirstLast && r.first.is_none() && r.last.is_none() {
        return Err(tr!("backend.28").into());
    }
    if !matches!(r.mode, Mode::FirstLast | Mode::LongClip)
        && (r.first.is_some() || r.last.is_some())
    {
        return Err(tr!("backend.29").into());
    }
    for p in [&r.first, &r.last].into_iter().flatten() {
        if flag(p)? != "--reference" || !file(p) {
            return Err(tr!("backend.30", p.display()));
        }
    }
    if r.mode == Mode::Reference && r.references.is_empty() {
        return Err(tr!("backend.31").into());
    }
    if !matches!(
        r.mode,
        Mode::Reference | Mode::Image | Mode::Repaint | Mode::Replace | Mode::ViggleSwap
    ) && !r.references.is_empty()
    {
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
    if clips > 3
        || sounds > 3
        || (r.mode == Mode::Repaint && (clips > 1 || sounds > 1 || images > 6))
    {
        return Err(tr!("backend.34").into());
    }
    if images > 9 || r.references.len() > 16 {
        return Err(tr!("backend.35").into());
    }
    if let Some(p) = &r.lora
        && (!file(p) || p.extension().is_none_or(|e| e != "safetensors"))
    {
        return Err(tr!("backend.36").into());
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
            source(r)?;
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
            if r.references.is_empty()
                || r.references.len() > if r.mode == Mode::ViggleSwap { 9 } else { 1 }
            {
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
