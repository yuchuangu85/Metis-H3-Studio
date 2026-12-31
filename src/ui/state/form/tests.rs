use super::{CanvasPreset, rules::*};
use crate::model::{AttentionMode, LtxPipeline, Mode, ModelFamily, Options, Request, SamplerMode};
use crate::timed::Resolution;

#[test]
fn mode_duration_respects_live_seconds_and_manual_timeline_grid() {
    let standard = CanvasPreset::standard(Resolution::new(720, true));
    let custom = CanvasPreset::custom();
    let manual = Some((736, 1280, 124));
    let timeline = |preset, canvas| {
        mode_duration(
            ModelFamily::H3,
            Mode::TextVideo,
            false,
            Some(5),
            preset,
            canvas,
        )
    };
    assert_eq!(timeline(standard, manual), Some(5));
    assert_eq!(timeline(standard, Some((720, 1280, 124))), None);
    assert_eq!(timeline(standard, Some((736, 1280, 120))), None);
    assert_eq!(timeline(standard, None), None);
    assert_eq!(timeline(custom, manual), None);
    for (family, mode, timed, input, expected) in [
        (ModelFamily::H3, Mode::Reference, false, Some(7), Some(7)),
        (ModelFamily::H3, Mode::FirstLast, false, None, Some(5)),
        (ModelFamily::H3, Mode::TextVideo, true, Some(2), Some(2)),
        (ModelFamily::H3, Mode::TextVideo, true, Some(301), Some(5)),
        (
            ModelFamily::LtxVideo,
            Mode::TextVideo,
            true,
            Some(60),
            Some(60),
        ),
        (ModelFamily::Wan22, Mode::FirstLast, true, Some(7), None),
        (ModelFamily::H3, Mode::LongClip, true, Some(7), None),
    ] {
        assert_eq!(
            mode_duration(family, mode, timed, input, custom, None),
            expected
        );
    }
}

#[test]
fn mode_presets_distinguish_custom_sizes_from_viggle_area_choices() {
    let custom = CanvasPreset::custom();
    let standard = CanvasPreset::standard(Resolution::new(720, true));
    let presets = super::Studio::resolution_presets(ModelFamily::H3, Mode::ViggleSwap, None);
    let viggle = |previous| mode_preset(Mode::ViggleSwap, previous, &presets);
    assert_eq!(viggle(custom), custom);
    assert_eq!(viggle(standard).canvas, (832, 480));
    assert_eq!(viggle(presets[2]), presets[2]);
    assert_eq!(
        mode_preset(Mode::TextVideo, presets[2], &[]),
        CanvasPreset::standard(Resolution::default())
    );
    assert_eq!(mode_preset(Mode::TextVideo, standard, &[]), standard);
}

#[test]
fn mode_recipe_resets_hidden_controls_and_enforces_fixed_steps() {
    let stale = Options {
        pih3_dwd: true,
        fasth3_v2: true,
        pins: "12".into(),
        source: Some("old.mp4".into()),
        mask: Some("mask.png".into()),
        post_upscale: Some(Mode::RelayVSR),
        duration_seconds: Some(7),
        sol_turbo: true,
        ..Default::default()
    };
    let switch = |mode, fast| {
        mode_recipe(
            ModelFamily::H3,
            Mode::TextVideo,
            mode,
            fast,
            &stale,
            Some(37),
        )
    };
    let dwd = switch(Mode::FirstLast, false);
    assert_eq!((dwd.fast, dwd.steps), (false, 4));
    assert_eq!(
        dwd.workflow,
        Options {
            pih3_dwd: true,
            ..Default::default()
        }
    );
    let fast = switch(Mode::LongClip, true);
    assert_eq!((fast.fast, fast.steps), (true, 4));
    assert_eq!(
        fast.workflow,
        Options {
            joint_window: true,
            ..Default::default()
        }
    );
    let viggle = switch(Mode::ViggleSwap, true);
    assert_eq!((viggle.fast, viggle.steps), (false, 6));
    assert_eq!(viggle.workflow, Options::default());
    let v2 = mode_recipe(
        ModelFamily::H3,
        Mode::FirstLast,
        Mode::TextVideo,
        false,
        &Options {
            fasth3_v2: true,
            ..Default::default()
        },
        Some(37),
    );
    assert!(v2.workflow.fasth3_v2);
    assert_eq!(v2.steps, 8);
}

#[test]
fn historical_steps_and_custom_geometry_survive_replay_and_submit() {
    for steps in [1, 2, 4, 6, 37, 200] {
        let saved = Request {
            steps,
            width: 960,
            height: 544,
            frames: 73,
            ..Default::default()
        };
        let restored = replay(&saved);
        assert_eq!(restored, saved);
        assert_eq!(normalize(restored), saved);
        for target in [Mode::Reference, Mode::FirstLast, Mode::LongClip] {
            let next = mode_recipe(
                ModelFamily::H3,
                saved.mode,
                target,
                false,
                &saved.advanced,
                Some(steps),
            );
            assert_eq!(next.steps, steps);
        }
    }
    for (previous, steps) in [
        (Mode::Image, 6),
        (Mode::TextVideo, 0),
        (Mode::TextVideo, 201),
    ] {
        let next = mode_recipe(
            ModelFamily::H3,
            previous,
            Mode::FirstLast,
            false,
            &Options::default(),
            Some(steps),
        );
        assert_eq!(next.steps, 20);
    }
}

#[test]
fn fast_recipe_drops_a_previously_selected_attention_mode() {
    assert_eq!(
        effective_attention(true, AttentionMode::Veda),
        AttentionMode::Auto
    );
    assert_eq!(
        effective_attention(true, AttentionMode::Sol),
        AttentionMode::Auto
    );
    assert_eq!(
        effective_attention(false, AttentionMode::Veda),
        AttentionMode::Veda
    );
}

#[test]
fn timed_and_manual_canvas_settings_round_trip_for_the_same_canvas() {
    let resolution = Resolution::default();
    let (width, height, frames) = manual_canvas_for_timed(5, resolution).unwrap();
    assert_eq!((width, height, frames), (864, 480, 124));
    assert_eq!(
        timed_canvas_from_manual(width, height, frames, 5, resolution),
        Some((5, resolution))
    );
    assert_eq!(timed_canvas_from_manual(672, 384, 73, 5, resolution), None);
    assert_eq!(
        manual_canvas_for_timed(4, resolution),
        Some((864, 480, 107))
    );
    assert_eq!(manual_canvas_for_timed(0, resolution), None);
}

#[test]
fn custom_resolution_snaps_to_the_engine_grid() {
    assert_eq!(aligned_custom_canvas(ModelFamily::H3, 854, 480), (864, 480));
    assert_eq!(aligned_custom_canvas(ModelFamily::H3, 960, 544), (960, 544));
    assert_eq!(aligned_custom_canvas(ModelFamily::H3, 0, 10000), (32, 8192));
    assert_eq!(
        aligned_custom_canvas(ModelFamily::HunyuanVideo15, 848, 480),
        (848, 480)
    );
    assert_eq!(
        aligned_custom_canvas(ModelFamily::HunyuanVideo15, 1280, 720),
        (1280, 720)
    );
}

#[test]
fn unsupported_lora_is_dropped_instead_of_entering_the_request() {
    for (family, mode, fast, supported) in [
        (ModelFamily::H3, Mode::TextVideo, false, true),
        (ModelFamily::H3, Mode::TextVideo, true, false),
        (ModelFamily::H3, Mode::ViggleSwap, false, false),
        (ModelFamily::LtxVideo, Mode::TextVideo, false, false),
    ] {
        let r = normalize(Request {
            family,
            mode,
            fast,
            lora: Some("adapter.safetensors".into()),
            ..Default::default()
        });
        assert_eq!(r.lora.is_some(), supported);
        assert_eq!(r.lora_enabled, supported);
    }
}

#[test]
fn h3_frames_snap_to_the_17n5_grid() {
    assert_eq!(snap_h3_frames(121), 124);
    assert_eq!(snap_h3_frames(73), 73);
    assert_eq!(snap_h3_frames(1), 5);
    assert_eq!(snap_h3_frames(2000), 1025);
}

#[test]
fn family_switch_rebuilds_defaults_and_keeps_only_supported_inputs() {
    for (family, mode, steps, frames, duration, first, last) in [
        (
            ModelFamily::H3,
            Mode::FirstLast,
            20,
            124,
            Some(5),
            true,
            true,
        ),
        (
            ModelFamily::LtxVideo,
            Mode::FirstLast,
            30,
            121,
            Some(5),
            true,
            true,
        ),
        (
            ModelFamily::Wan22,
            Mode::FirstLast,
            40,
            125,
            None,
            true,
            false,
        ),
        (
            ModelFamily::HunyuanVideo15,
            Mode::TextVideo,
            50,
            125,
            None,
            false,
            false,
        ),
    ] {
        let current = Request {
            family: if family == ModelFamily::H3 {
                ModelFamily::LtxVideo
            } else {
                ModelFamily::H3
            },
            mode: Mode::FirstLast,
            first: Some("first.png".into()),
            last: Some("last.png".into()),
            prompt: "a lake".into(),
            seed: 17,
            frames: 124,
            fast: true,
            lora: Some("old.safetensors".into()),
            advanced: Options {
                duration_seconds: Some(5),
                post_upscale: Some(Mode::RelayVSR),
                ltx_low_ram: true,
                ..Default::default()
            },
            ..Default::default()
        };
        let r = switch_family(
            current,
            family,
            CanvasPreset::standard(Resolution::new(720, false)),
            None,
        );
        assert_eq!(
            (r.family, r.mode, r.steps, r.frames),
            (family, mode, steps, frames)
        );
        assert_eq!(
            r.advanced,
            Options {
                duration_seconds: duration,
                ..Default::default()
            }
        );
        assert_eq!((r.first.is_some(), r.last.is_some()), (first, last));
        assert_eq!((r.prompt.as_str(), r.seed), ("a lake", 17));
        assert!(!r.fast && r.lora.is_none() && !r.lora_enabled);
        assert!(family.allows_resolution(r.width, r.height));
        if duration.is_some() {
            assert_eq!((r.width, r.height), (1280, 720));
        }
    }
}

#[test]
fn manual_family_switch_snaps_frames_and_drops_unsupported_workflow() {
    let original = Request {
        mode: Mode::Repaint,
        frames: 118,
        width: 854,
        height: 480,
        references: vec!["reference.png".into()],
        advanced: Options {
            source: Some("video.mp4".into()),
            mask: Some("mask.png".into()),
            outpaint: true,
            ..Default::default()
        },
        ..Default::default()
    };
    for (family, frames) in [
        (ModelFamily::Wan22, 117),
        (ModelFamily::HunyuanVideo15, 117),
        (ModelFamily::LtxVideo, 121),
    ] {
        let r = switch_family(original.clone(), family, CanvasPreset::custom(), None);
        assert_eq!(
            (r.mode, r.frames, r.width, r.height),
            (Mode::TextVideo, frames, 864, 480)
        );
        assert_eq!(r.advanced, Options::default());
        assert!(r.references.is_empty());
        let back = switch_family(r, ModelFamily::H3, CanvasPreset::custom(), None);
        assert_eq!((back.mode, back.frames), (Mode::TextVideo, 124));
        assert_eq!(back.advanced.duration_seconds, None);
    }
}

#[test]
fn ltx_long_duration_requires_a_matching_text_video_timeline() {
    let script = "0–30s: A\n30–60s: B";
    for (mode, prompt, expected) in [
        (Mode::TextVideo, script, 60),
        (Mode::FirstLast, script, 42),
        (Mode::TextVideo, "0–45s: A\n45–60s: B", 42),
        (Mode::TextVideo, "0–30s: A\n30–58s: B", 42),
        (Mode::TextVideo, "a lake", 42),
    ] {
        let current = Request {
            mode,
            prompt: prompt.into(),
            advanced: Options {
                duration_seconds: Some(60),
                ..Default::default()
            },
            ..Default::default()
        };
        let next = switch_family(current, ModelFamily::LtxVideo, CanvasPreset::custom(), None);
        assert_eq!(next.advanced.duration_seconds, Some(expected));
    }
}

#[test]
fn replay_and_submit_strip_hidden_family_fields() {
    for family in [
        ModelFamily::Wan22,
        ModelFamily::HunyuanVideo15,
        ModelFamily::LtxVideo,
    ] {
        let saved = Request {
            family,
            fast: true,
            steps: 33,
            first: Some("first.png".into()),
            last: Some("last.png".into()),
            references: vec!["ref.png".into()],
            lora: Some("one.safetensors".into()),
            advanced: Options {
                duration_seconds: Some(7),
                attention: AttentionMode::Sol,
                attention_int8: true,
                sol_turbo: true,
                sampler: SamplerMode::Renoise,
                draft_steps: 5,
                extra_loras: vec![("two.safetensors".into(), 0.7)],
                lora_scale: Some(0.2),
                joint_window: true,
                pih3_dwd: true,
                fasth3_v2: true,
                negative_prompt: "noise".into(),
                ltx_pipeline: LtxPipeline::TwoStage,
                ltx_refine_audio: true,
                ltx_low_ram: true,
                post_upscale: Some(Mode::SeedVR2),
                ..Default::default()
            },
            ..Default::default()
        };
        let r = replay(&saved);
        assert_eq!(normalize(saved.clone()), r);
        assert_eq!(replay(&r), r);
        assert_eq!(r.steps, 33);
        assert!(r.first.is_none() && r.last.is_none() && r.references.is_empty());
        assert!(!r.fast && !r.lora_enabled && r.lora.is_none());
        let mut expected = Options {
            negative_prompt: "noise".into(),
            post_upscale: Some(Mode::SeedVR2),
            ..Default::default()
        };
        if family == ModelFamily::LtxVideo {
            expected.ltx_pipeline = LtxPipeline::TwoStage;
            expected.ltx_low_ram = true;
            expected.ltx_refine_audio = true;
            expected.duration_seconds = Some(7);
        }
        assert_eq!(r.advanced, expected);
    }
}

#[test]
fn replay_honors_endpoint_and_pipeline_capabilities() {
    let mut saved = Request {
        family: ModelFamily::Wan22,
        mode: Mode::FirstLast,
        first: Some("first.png".into()),
        last: Some("last.png".into()),
        advanced: Options {
            ltx_pipeline: LtxPipeline::Distilled,
            negative_prompt: "noise".into(),
            ltx_refine_audio: true,
            ..Default::default()
        },
        ..Default::default()
    };
    let wan = replay(&saved);
    assert_eq!(wan.first, saved.first);
    assert!(wan.last.is_none());
    saved.family = ModelFamily::HunyuanVideo15;
    let hunyuan = replay(&saved);
    assert_eq!(hunyuan.mode, Mode::TextVideo);
    assert!(hunyuan.first.is_none() && hunyuan.last.is_none());
    saved.family = ModelFamily::LtxVideo;
    let ltx = replay(&saved);
    assert_eq!(ltx.last, saved.last);
    assert!(ltx.advanced.negative_prompt.is_empty() && !ltx.advanced.ltx_refine_audio);
}

#[test]
fn replay_preserves_h3_recipes_and_legacy_bake_source_order() {
    let saved = Request {
        mode: Mode::RefModBake,
        advanced: Options {
            source: Some("original.png".into()),
            ..Default::default()
        },
        references: vec!["extra.png".into()],
        ..Default::default()
    };
    let bake = replay(&saved);
    assert!(bake.advanced.source.is_none());
    assert_eq!(
        crate::backend::bake_sources(&saved),
        crate::backend::bake_sources(&bake)
    );
    assert_eq!(replay(&bake), bake);
    for (dwd, v2, steps) in [(true, false, 4), (false, true, 8)] {
        let saved = Request {
            steps,
            lora_enabled: false,
            advanced: Options {
                pih3_dwd: dwd,
                fasth3_v2: v2,
                ..Default::default()
            },
            ..Default::default()
        };
        assert_eq!(replay(&saved), saved);
    }
}

#[test]
fn normalize_preserves_v2_int8_and_strips_video_outpaint_and_long_timed_draft() {
    let v2 = normalize(Request {
        steps: 8,
        advanced: Options {
            fasth3_v2: true,
            attention_int8: true,
            ..Default::default()
        },
        ..Default::default()
    });
    assert!(v2.advanced.attention_int8);

    let video_repaint = normalize(Request {
        mode: Mode::Repaint,
        advanced: Options {
            source: Some("clip.mp4".into()),
            outpaint: true,
            ..Default::default()
        },
        ..Default::default()
    });
    assert!(!video_repaint.advanced.outpaint);

    let still_repaint = normalize(Request {
        mode: Mode::Repaint,
        advanced: Options {
            source: Some("photo.png".into()),
            outpaint: true,
            ..Default::default()
        },
        ..Default::default()
    });
    assert!(still_repaint.advanced.outpaint);

    let long_timed = normalize(Request {
        steps: 16,
        advanced: Options {
            duration_seconds: Some(20),
            draft_steps: 10,
            ..Default::default()
        },
        ..Default::default()
    });
    assert_eq!(long_timed.advanced.draft_steps, 0);

    let locked_landscape =
        super::Studio::resolution_presets(ModelFamily::H3, Mode::FirstLast, Some((1920, 1080)));
    assert!(
        locked_landscape
            .iter()
            .filter_map(|p| p.resolution)
            .all(|res| !res.portrait)
    );
    let locked_portrait =
        super::Studio::resolution_presets(ModelFamily::H3, Mode::FirstLast, Some((1080, 1920)));
    assert!(
        locked_portrait
            .iter()
            .filter_map(|p| p.resolution)
            .all(|res| res.portrait)
    );
}
