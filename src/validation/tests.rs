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
    assert_eq!(
        validate(&r).unwrap_err(),
        tr!(
            "validation.unsupported",
            "FastH3",
            tr!("validation.feature.lora")
        )
    );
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

    r.advanced.attention_int8 = true;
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
fn pih3_dwd_enforces_single_pass_fl2va_euler_constraints() {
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
    assert!(validate(&r).is_ok());
    r.frames = 1025;
    assert!(validate(&r).is_ok());
    r.frames = 1026;
    assert!(validate(&r).is_err());
    r.frames = 124;

    r.width = 1280;
    r.height = 720;
    r.advanced.duration_seconds = Some(8);
    r.frames = 8 * 24;
    assert!(validate(&r).is_ok());
    r.advanced.duration_seconds = Some(42);
    r.frames = 42 * 24;
    assert!(validate(&r).is_ok());
    r.advanced.duration_seconds = Some(43);
    r.frames = 43 * 24;
    assert!(validate(&r).is_err());
    r.advanced.duration_seconds = Some(60);
    r.frames = 60 * 24;
    r.prompt = "0-30s: shot one\n30-60s: shot two".into();
    assert!(validate(&r).is_ok());
    r.prompt = "0-45s: long shot\n45-60s: short shot".into();
    assert!(validate(&r).is_err());
    r.prompt = "a rainy street".into();
    r.advanced.duration_seconds = Some(5);
    r.frames = 120;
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
