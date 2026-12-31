use super::{DraftCheck, DraftSupport, Mode, ModelFamily, Options, is_still_image_path};
use std::path::Path;

#[test]
fn family_defaults_and_negative_prompts_respect_runner_variants() {
    use super::{
        HunyuanBackend::{OfficialMlx, PocketAiQ8},
        LtxPipeline::{Distilled, OneStage},
    };
    assert_eq!(
        ModelFamily::ALL.map(|family| family.default_steps(Mode::TextVideo)),
        [20, 30, 40, 50]
    );
    assert_eq!(ModelFamily::H3.default_steps(Mode::Image), 6);
    for (pipeline, backend, expected) in [
        (OneStage, OfficialMlx, [false, true, true, true]),
        (Distilled, PocketAiQ8, [false, false, true, false]),
    ] {
        assert_eq!(
            ModelFamily::ALL.map(|family| family.supports_negative_prompt(pipeline, backend)),
            expected
        );
    }
}

#[test]
fn only_base_presets_and_the_four_step_patch_are_selectable() {
    let enabled = |fast| {
        Mode::STEP_PRESETS
            .into_iter()
            .filter(|&steps| Mode::step_enabled(steps, fast))
            .collect::<Vec<_>>()
    };
    assert_eq!(enabled(false), [8, 12, 16, 20]);
    assert_eq!(enabled(true), [4]);
    assert!(!Mode::step_enabled(6, false));
    for mode in [Mode::TextVideo, Mode::FirstLast, Mode::LongClip] {
        assert!(mode.supports_fast());
        assert!(Mode::step_enabled(mode.default_steps(), false));
        assert!(mode.supports_lora(false));
        assert!(!mode.supports_lora(true));
    }
    assert_eq!(Mode::ViggleSwap.default_steps(), 6);
    assert_eq!(Mode::Image.default_steps(), 6);
    assert!(!Mode::ViggleSwap.supports_lora(false));
    assert!(!Mode::Image.supports_fast());
    assert!(Mode::Image.supports_lora(false));
    for mode in [Mode::TextVideo, Mode::FirstLast, Mode::Reference] {
        assert!(mode.supports_duration());
    }
    for mode in [Mode::Image, Mode::Replace, Mode::LongClip] {
        assert!(!mode.supports_duration());
    }
}

#[test]
fn ltx_video_restricts_modes_and_h3_only_features() {
    for mode in [Mode::TextVideo, Mode::FirstLast] {
        assert!(ModelFamily::LtxVideo.supports_mode(mode));
        assert!(!ModelFamily::LtxVideo.supports_fast(mode));
        assert!(!ModelFamily::LtxVideo.supports_lora(mode, false));
        assert!(ModelFamily::LtxVideo.supports_post_upscale(mode));
        assert!(ModelFamily::LtxVideo.supports_duration(mode));
        assert_eq!(
            ModelFamily::LtxVideo.supports_timeline(mode),
            mode == Mode::TextVideo
        );
    }
    assert!(ModelFamily::LtxVideo.supports_endpoints(Mode::FirstLast));
    assert!(!ModelFamily::LtxVideo.supports_endpoints(Mode::TextVideo));
    assert!(ModelFamily::H3.supports_endpoints(Mode::FirstLast));
    assert!(ModelFamily::H3.supports_endpoints(Mode::LongClip));
    assert!(!ModelFamily::H3.supports_endpoints(Mode::TextVideo));
    assert!(!ModelFamily::H3.supports_endpoints(Mode::Image));
    assert!(!ModelFamily::H3.supports_endpoints(Mode::Reference));
    for mode in [
        Mode::Reference,
        Mode::Image,
        Mode::ViggleSwap,
        Mode::Replace,
        Mode::Repaint,
        Mode::LongClip,
        Mode::SeedVR2,
        Mode::RelayVSR,
        Mode::RefModBake,
        Mode::RefModVideo,
    ] {
        assert!(!ModelFamily::LtxVideo.supports_mode(mode), "{mode:?}");
    }
    for mode in [
        Mode::TextVideo,
        Mode::FirstLast,
        Mode::Reference,
        Mode::Image,
        Mode::ViggleSwap,
        Mode::SeedVR2,
    ] {
        assert!(ModelFamily::H3.supports_mode(mode));
    }
    assert!(ModelFamily::H3.supports_fast(Mode::TextVideo));
    assert!(ModelFamily::H3.supports_lora(Mode::TextVideo, false));
}

#[test]
fn h3_family_wrappers_match_the_existing_mode_rules() {
    for mode in [
        Mode::TextVideo,
        Mode::FirstLast,
        Mode::Reference,
        Mode::Image,
        Mode::Replace,
        Mode::ViggleSwap,
        Mode::Repaint,
        Mode::LongClip,
        Mode::SeedVR2,
        Mode::RelayVSR,
        Mode::RefModBake,
        Mode::RefModVideo,
    ] {
        assert!(ModelFamily::H3.supports_mode(mode));
        assert_eq!(ModelFamily::H3.supports_fast(mode), mode.supports_fast());
        assert_eq!(
            ModelFamily::H3.supports_lora(mode, false),
            mode.supports_lora(false)
        );
        assert_eq!(
            ModelFamily::H3.supports_lora(mode, true),
            mode.supports_lora(true)
        );
        assert_eq!(
            ModelFamily::H3.supports_post_upscale(mode),
            mode.supports_post_upscale()
        );
        assert_eq!(
            ModelFamily::H3.supports_timeline(mode),
            mode.supports_timeline()
        );
        assert_eq!(
            ModelFamily::H3.supports_duration(mode),
            mode.supports_duration()
        );
        assert_eq!(
            ModelFamily::H3.supports_endpoints(mode),
            mode.supports_endpoints()
        );
    }
}

#[test]
fn resolution_limits_are_per_family_and_clamp_stays_valid() {
    assert!(ModelFamily::Wan22.allows_resolution(1280, 704));
    assert!(ModelFamily::Wan22.allows_resolution(704, 1280));
    assert!(ModelFamily::Wan22.allows_resolution(1280, 736));
    assert!(ModelFamily::Wan22.allows_resolution(1920, 1088));
    assert!(!ModelFamily::Wan22.allows_resolution(1280, 720));
    assert!(ModelFamily::HunyuanVideo15.allows_resolution(848, 480));
    assert!(ModelFamily::HunyuanVideo15.allows_resolution(480, 848));
    assert!(ModelFamily::HunyuanVideo15.allows_resolution(864, 480));
    assert!(ModelFamily::HunyuanVideo15.allows_resolution(1280, 720));
    assert!(!ModelFamily::HunyuanVideo15.allows_resolution(854, 480));
    assert!(ModelFamily::H3.allows_resolution(3840, 2176));
    assert!(ModelFamily::LtxVideo.allows_resolution(3840, 2176));

    let clamped = ModelFamily::Wan22.clamp_resolution(1280, 720);
    assert!(ModelFamily::Wan22.allows_resolution(clamped.0, clamped.1));
    assert_eq!(clamped, (1280, 704));
    assert!(ModelFamily::Wan22.supports_endpoints(Mode::FirstLast));
    assert!(!ModelFamily::Wan22.supports_last_frame(Mode::FirstLast));
    assert!(ModelFamily::H3.supports_last_frame(Mode::FirstLast));
    assert!(ModelFamily::LtxVideo.supports_last_frame(Mode::FirstLast));
    assert!(!ModelFamily::LtxVideo.supports_last_frame(Mode::TextVideo));

    let clamped = ModelFamily::HunyuanVideo15.clamp_resolution(854, 480);
    assert!(ModelFamily::HunyuanVideo15.allows_resolution(clamped.0, clamped.1));
    assert_eq!(clamped, (848, 480));
}

#[test]
fn pih3_dwd_and_ltx_first_last_limit_duration_and_frames() {
    let dwd = Options {
        pih3_dwd: true,
        ..Default::default()
    };
    assert_eq!(
        ModelFamily::H3.max_duration_seconds(Mode::TextVideo, &dwd),
        None
    );
    assert_eq!(
        ModelFamily::H3.max_duration_seconds(Mode::FirstLast, &dwd),
        Some(42)
    );
    assert_eq!(
        ModelFamily::H3.max_preset_duration_seconds(Mode::TextVideo, &dwd),
        Some(42)
    );
    assert_eq!(ModelFamily::H3.max_frames(&dwd), None);
    let base = Options::default();
    assert_eq!(
        ModelFamily::H3.max_duration_seconds(Mode::TextVideo, &base),
        None
    );
    assert_eq!(ModelFamily::H3.max_frames(&base), None);
    assert_eq!(
        ModelFamily::LtxVideo.max_duration_seconds(Mode::FirstLast, &base),
        Some(42)
    );
    assert_eq!(
        ModelFamily::LtxVideo.max_duration_seconds(Mode::TextVideo, &base),
        None
    );
    assert_eq!(
        ModelFamily::LtxVideo.max_preset_duration_seconds(Mode::TextVideo, &base),
        Some(42)
    );
    assert!(ModelFamily::H3.allows_custom_duration(Mode::TextVideo, &dwd));
    assert!(ModelFamily::H3.allows_custom_duration(Mode::FirstLast, &dwd));
    assert!(ModelFamily::LtxVideo.allows_custom_duration(Mode::FirstLast, &base));
}

#[test]
fn still_detection_outpaint_quality_presets_and_int8_follow_capabilities() {
    let img = Path::new("/tmp/photo.JPG");
    let vid = Path::new("/tmp/clip.mp4");
    assert!(is_still_image_path(img));
    assert!(!is_still_image_path(vid));
    assert!(Mode::Image.is_still_output(None));
    assert!(Mode::Repaint.is_still_output(Some(img)));
    assert!(!Mode::Repaint.is_still_output(Some(vid)));
    assert!(Mode::SeedVR2.is_still_output(Some(img)));
    assert!(!Mode::SeedVR2.is_still_output(Some(vid)));
    assert!(Mode::Repaint.supports_outpaint(Some(img)));
    assert!(!Mode::Repaint.supports_outpaint(Some(vid)));
    assert!(!Mode::Repaint.supports_outpaint(None));

    assert!(ModelFamily::H3.supports_quality_presets(Mode::TextVideo));
    for mode in [
        Mode::FirstLast,
        Mode::Image,
        Mode::Repaint,
        Mode::ViggleSwap,
        Mode::LongClip,
    ] {
        assert!(!ModelFamily::H3.supports_quality_presets(mode));
    }
    assert!(!ModelFamily::LtxVideo.supports_quality_presets(Mode::TextVideo));

    let v2 = Options {
        fasth3_v2: true,
        ..Default::default()
    };
    assert!(ModelFamily::H3.supports_int8_attention(Mode::TextVideo, &v2));
    assert!(ModelFamily::H3.supports_int8_attention(Mode::TextVideo, &Options::default()));
}

#[test]
fn draft_support_identifies_every_incompatible_scenario() {
    let base = DraftCheck {
        mode: Mode::TextVideo,
        fast: false,
        pih3_dwd: false,
        fasth3_v2: false,
        duration_seconds: Some(5),
        width: 1280,
        height: 720,
        steps: 16,
        has_inputs: false,
    };
    assert_eq!(ModelFamily::H3.draft_support(base), DraftSupport::Available);
    assert_eq!(
        ModelFamily::LtxVideo.draft_support(base),
        DraftSupport::Hidden
    );
    assert_eq!(
        ModelFamily::H3.draft_support(DraftCheck {
            mode: Mode::FirstLast,
            ..base
        }),
        DraftSupport::Hidden
    );
    assert_eq!(
        ModelFamily::H3.draft_support(DraftCheck {
            mode: Mode::Image,
            duration_seconds: None,
            width: 1280,
            height: 768,
            has_inputs: true,
            ..base
        }),
        DraftSupport::HasInputs
    );
    assert_eq!(
        ModelFamily::H3.draft_support(DraftCheck {
            duration_seconds: Some(20),
            ..base
        }),
        DraftSupport::LongDuration
    );
    assert_eq!(
        ModelFamily::H3.draft_support(DraftCheck { steps: 1, ..base }),
        DraftSupport::StepsTooLow
    );
    assert_eq!(
        ModelFamily::H3.draft_support(DraftCheck {
            mode: Mode::Image,
            duration_seconds: None,
            width: 1280,
            height: 736,
            ..base
        }),
        DraftSupport::CanvasNotAligned64
    );
    assert_eq!(
        ModelFamily::H3.draft_support(DraftCheck {
            mode: Mode::Image,
            duration_seconds: None,
            width: 1024,
            height: 768,
            ..base
        }),
        DraftSupport::Available
    );
}

#[test]
fn frame_grid_validation_and_snapping_match_each_family() {
    let base = Options::default();
    let dwd = Options {
        pih3_dwd: true,
        ..Default::default()
    };
    assert!(ModelFamily::H3.valid_frames(124, &base));
    assert!(!ModelFamily::H3.valid_frames(120, &base));
    assert!(ModelFamily::H3.valid_frames(141, &dwd));
    assert!(ModelFamily::H3.valid_frames(1025, &dwd));
    assert_eq!(ModelFamily::H3.snap_frames(141, &dwd), 141);
    assert!(ModelFamily::LtxVideo.valid_frames(121, &base));
    assert!(!ModelFamily::LtxVideo.valid_frames(120, &base));
    assert_eq!(ModelFamily::LtxVideo.snap_frames(120, &base), 121);
    assert!(ModelFamily::Wan22.valid_frames(81, &base));
    assert!(!ModelFamily::Wan22.valid_frames(80, &base));
    assert_eq!(ModelFamily::Wan22.snap_frames(82, &base), 81);
    assert!(ModelFamily::HunyuanVideo15.valid_frames(121, &base));
}
