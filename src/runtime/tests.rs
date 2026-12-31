use super::*;
use crate::backend::FL;

fn req() -> Request {
    Request {
        prompt: "rainy night; $(literal)".into(),
        ..Default::default()
    }
}
fn args(r: &Request) -> Vec<String> {
    command(&Settings::default(), r, Path::new("two words.mp4"))
        .unwrap()
        .get_args()
        .map(|a| a.to_string_lossy().into_owned())
        .collect()
}
#[test]
fn only_compatible_h3_workflows_can_keep_a_session() {
    for upscale in [Mode::RelayVSR, Mode::SeedVR2] {
        let mut r = req();
        r.advanced.post_upscale = Some(upscale);
        assert!(!supports_session(&r));
    }
    for family in ModelFamily::ALL {
        for mode in [
            Mode::TextVideo,
            Mode::FirstLast,
            Mode::Reference,
            Mode::LongClip,
            Mode::RefModVideo,
        ] {
            assert_eq!(
                supports_session(&Request {
                    family,
                    mode,
                    ..req()
                }),
                family == ModelFamily::H3
            );
        }
        for mode in [
            Mode::Image,
            Mode::Repaint,
            Mode::Replace,
            Mode::ViggleSwap,
            Mode::RefModBake,
            Mode::RelayVSR,
            Mode::SeedVR2,
        ] {
            assert!(!supports_session(&Request {
                family,
                mode,
                ..req()
            }));
        }
    }
}

#[test]
fn explicit_models_and_literal_prompt() {
    let r = req();
    let a = args(&r);
    assert!(a.windows(2).any(|p| p == ["--dit", FL]));
    assert!(a.windows(2).any(|p| p == ["--prompt", &r.prompt]));
}

#[test]
fn validation_dispatches_ltx_requests_to_the_ltx_grid() {
    let mut r = Request {
        prompt: "test".into(),
        width: 704,
        height: 480,
        frames: 121,
        steps: 30,
        family: crate::model::ModelFamily::LtxVideo,
        ..Default::default()
    };
    assert!(validate(&r).is_ok());
    // The same frame count is off the MiniMax-H3 17n+5 grid.
    r.family = crate::model::ModelFamily::H3;
    assert!(validate(&r).is_err());
}

#[test]
fn invalid_options_are_checked_by_the_requested_family() {
    use crate::model::ModelFamily::*;

    for (family, error) in [
        (H3, tr!("validation.steps_fast", 20)),
        (LtxVideo, tr!("ltx.unsupported_option").to_string()),
        (Wan22, tr!("wan.unsupported_option").to_string()),
        (
            HunyuanVideo15,
            tr!("hunyuan.unsupported_option").to_string(),
        ),
    ] {
        let r = Request {
            family,
            prompt: "test".into(),
            fast: true,
            steps: 20,
            ..Default::default()
        };
        assert_eq!(validate(&r).unwrap_err(), error, "{family:?}");
    }
}

#[test]
fn request_family_controls_preflight_command_and_stage() {
    use crate::model::{HunyuanBackend, ModelFamily::*};

    let mut s = Settings {
        outputs: std::env::temp_dir(),
        engine: "mmh3".into(),
        ..Default::default()
    };
    s.ltx.engine = "ltx".into();
    s.wan.engine = "wan".into();
    s.hunyuan.engine = "hunyuan".into();
    let out = s.outputs.join("two words.mp4");
    for (family, engine, output_flag, missing) in [
        (H3, "mmh3", "--out", tr!("backend.38")),
        (LtxVideo, "ltx", "--output", tr!("ltx.engine_missing")),
        (Wan22, "wan", "--output-path", tr!("wan.engine_missing")),
        (
            HunyuanVideo15,
            "hunyuan",
            "--out",
            tr!("hunyuan.engine_missing"),
        ),
    ] {
        let r = Request { family, ..req() };
        s.family = if family == H3 { Wan22 } else { H3 };
        assert_eq!(preflight(&s, &r).unwrap_err(), missing, "{family:?}");
        let c = command(&s, &r, &out).unwrap();
        assert_eq!(c.get_program(), engine);
        let args: Vec<_> = c.get_args().collect();
        assert!(args.windows(2).any(|p| p[0] == output_flag && p[1] == out));
        if family != H3 {
            // Each untimed external stage checks its own runner before spawning.
            assert_eq!(run_stage(&s, &r, &s.outputs, &out).unwrap_err(), missing);
        }
    }

    let r = Request {
        family: HunyuanVideo15,
        ..req()
    };
    s.hunyuan.backend = HunyuanBackend::PocketAiQ8;
    s.hunyuan.pocketai_model = "pocket".into();
    assert_eq!(
        preflight(&s, &r).unwrap_err(),
        tr!("hunyuan.pocketai_dir_missing")
    );
    let c = command(&s, &r, &out).unwrap();
    assert_eq!(c.get_program(), "pocket/.venv/bin/pocketai-video");
    assert_eq!(c.get_current_dir(), Some(Path::new("pocket")));
}

#[test]
fn timed_and_post_upscale_requests_preserve_workflow_parameters() {
    use crate::model::ModelFamily::*;

    let dir = std::env::temp_dir().join(format!("metis-routing-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let out = dir.join("result.mp4");
    let s = Settings::default();
    for family in [H3, LtxVideo, Wan22, HunyuanVideo15] {
        let mut r = Request { family, ..req() };
        if matches!(family, H3 | LtxVideo) {
            (r.width, r.height, r.frames) = (1280, 720, 120);
            r.advanced.duration_seconds = Some(5);
        } else {
            r.advanced.post_upscale = Some(Mode::SeedVR2);
        }
        let c = command(&s, &r, &out).unwrap();
        assert_eq!(c.get_args().next().unwrap(), "--local-workflow");
        let bytes = fs::read(dir.join("workflow.json")).unwrap();
        let (_, saved): (Settings, Request) = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(saved, r);
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn image_default_sigma_and_fast() {
    let mut r = req();
    r.mode = Mode::Image;
    r.steps = 6;
    let a = args(&r);
    assert_eq!(a[0], "image");
    assert!(!a.iter().any(|x| x == "--steps" || x == "--frames"));
    r.fast = true;
    assert!(validate(&r).is_err());
    r.mode = Mode::TextVideo;
    r.steps = 4;
    assert!(args(&r).contains(&"--patch".into()));
}

#[test]
fn lora_enabled_flag_controls_the_lora_argument_and_validation() {
    let lora = std::env::temp_dir().join(format!(
        "metis-lora-command-{}.safetensors",
        std::process::id()
    ));
    std::fs::write(&lora, b"fixture").unwrap();
    let mut r = req();
    r.lora = Some(lora.clone());
    r.lora_enabled = true;
    assert!(
        args(&r)
            .windows(2)
            .any(|p| p[0] == "--lora" && p[1] == lora.to_string_lossy())
    );
    r.lora_enabled = false;
    assert!(!args(&r).iter().any(|p| p == "--lora"));
    r.fast = true;
    r.steps = 4;
    assert!(validate(&r).is_ok());
    r.lora_enabled = true;
    assert!(validate(&r).is_err());
    std::fs::remove_file(lora).unwrap();
}
#[test]
fn post_upscale_requires_a_generated_source_and_an_upscaler() {
    let mut r = req();
    assert!(post_request(&r, Mode::Reference, PathBuf::new()).is_err());
    for target in [Mode::SeedVR2, Mode::RelayVSR] {
        for source in [Mode::RefModBake, Mode::SeedVR2, Mode::RelayVSR] {
            r.mode = source;
            assert!(post_request(&r, target, PathBuf::new()).is_err());
        }
        for source in [Mode::TextVideo, Mode::Image, Mode::RefModVideo] {
            r.mode = source;
            let post = post_request(&r, target, "generated".into()).unwrap();
            assert_eq!(post.mode, target);
            assert_eq!(
                post.advanced.source.as_deref(),
                Some(Path::new("generated"))
            );
            assert!(post.advanced.post_upscale.is_none());
        }
    }
}

#[test]
fn refuses_missing_conditions_and_off_grid() {
    let mut r = req();
    for m in [Mode::Reference, Mode::FirstLast] {
        r.mode = m;
        assert!(validate(&r).is_err());
    }
    r.mode = Mode::TextVideo;
    r.frames = 74;
    assert!(validate(&r).is_err());
}

#[test]
fn missing_weights_are_named_in_preflight_error() {
    use std::os::unix::fs::PermissionsExt;
    let root = std::env::temp_dir().join(format!("metis-preflight-{}", std::process::id()));
    let models = root.join("models");
    std::fs::create_dir_all(&models).unwrap();
    let engine = root.join("engine");
    std::fs::write(&engine, b"#!/bin/sh\n").unwrap();
    std::fs::set_permissions(&engine, std::fs::Permissions::from_mode(0o755)).unwrap();
    let settings = Settings {
        engine,
        models,
        outputs: root.join("out"),
        ..Default::default()
    };
    let error = preflight(&settings, &req()).unwrap_err();
    for name in [
        "minimax_h3_fl2va_pruned_int8_convrot.safetensors",
        "qwen3vl_32b_minimax_h3_int8_convrot.safetensors",
        "minimax_h3_audio_vae_fp32.safetensors",
        "minimax_h3_video_vae_int8_convrot.safetensors",
    ] {
        assert!(error.contains(name), "{error}");
    }
    assert!(!error.contains("diffusion_models/"), "{error}");
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn turbo_flag_cannot_override_auto_fasth3_or_other_workflows() {
    let mut r = req();
    let auto = args(&r);
    r.advanced.sol_turbo = true;
    assert_eq!(args(&r), auto);
    r.advanced.attention = crate::model::AttentionMode::Sol;
    r.fast = true;
    r.steps = Mode::FAST_STEPS;
    let fast = args(&r);
    assert!(fast.windows(2).any(|v| v == ["--attention", "vsa"]));
    assert!(!fast.iter().any(|s| s == "--sparse-tau"));

    r.fast = false;
    r.steps = 16;
    r.mode = Mode::Image;
    assert!(validate(&r).is_err());
    r.advanced.sol_turbo = false;
    assert!(!args(&r).iter().any(|s| s == "--sparse-tau"));
    r.advanced.sol_turbo = true;
    // Repaint is converted to TextVideo with a source before command construction.
    r.mode = Mode::TextVideo;
    r.advanced.source = Some("canvas.mp4".into());
    assert!(!args(&r).iter().any(|s| s == "--sparse-tau"));
}

#[test]
fn attention_and_draft_step_flags_are_emitted_and_validated() {
    let mut r = req();
    r.width = 640;
    r.height = 384;
    r.steps = 16;
    r.advanced.attention = crate::model::AttentionMode::Sol;
    r.advanced.attention_int8 = true;
    r.advanced.draft_steps = 10;
    let a = args(&r);
    assert!(a.windows(2).any(|p| p == ["--attention", "sol"]));
    assert!(
        a.windows(2)
            .any(|p| p == ["--attention-precision", "int8-fp16"])
    );
    assert!(a.windows(2).any(|p| p == ["--draft-steps", "10"]));

    // Draft steps must be strictly less than total steps and need 64px canvas multiples.
    r.advanced.draft_steps = 16;
    assert!(validate(&r).is_err());
    r.advanced.draft_steps = 10;
    r.width = 672;
    assert!(validate(&r).is_err());
}

#[test]
fn stacked_loras_emit_strengths_and_first_last_draft_stays_closed() {
    let dir = std::env::temp_dir().join(format!("metis-lora-stack-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let first = dir.join("first.png");
    let lora_a = dir.join("a.safetensors");
    let lora_b = dir.join("b.safetensors");
    let lora_c = dir.join("c.safetensors");
    for p in [&first, &lora_a, &lora_b, &lora_c] {
        std::fs::write(p, b"fixture").unwrap();
    }

    let mut r = req();
    r.mode = Mode::FirstLast;
    r.first = Some(first);
    r.width = 640;
    r.height = 384;
    r.steps = 16;
    r.lora = Some(lora_a.clone());
    r.lora_enabled = true;
    r.advanced.lora_scale = Some(0.0);
    r.advanced.extra_loras = vec![(lora_b.clone(), 0.75), (lora_c.clone(), 0.0)];

    assert!(validate(&r).is_ok());
    let a = args(&r);
    // Zero-scale primary and extra LoRAs are skipped.
    assert!(
        a.windows(2)
            .any(|p| p[0] == "--lora" && p[1] == lora_b.to_string_lossy())
    );
    assert!(a.windows(2).any(|p| p == ["--lora-strength", "0.75"]));
    assert!(!a.iter().any(|value| value == "--metis-loras"));

    // Two active adapters use the ordered JSON option with per-adapter strengths.
    r.advanced.lora_scale = Some(1.2);
    let a = args(&r);
    let encoded = a
        .windows(2)
        .find(|p| p[0] == "--metis-loras")
        .map(|p| p[1].clone())
        .expect("--metis-loras");
    let parsed: serde_json::Value = serde_json::from_str(&encoded).unwrap();
    let entries = parsed.as_array().unwrap();
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0][0].as_str().unwrap(), lora_a.to_string_lossy());
    assert!((entries[0][1].as_f64().unwrap() - 1.2).abs() < 1e-6);
    assert_eq!(entries[1][0].as_str().unwrap(), lora_b.to_string_lossy());
    assert!((entries[1][1].as_f64().unwrap() - 0.75).abs() < 1e-6);
    assert!(!a.iter().any(|value| value == "--lora"));

    // Out-of-range or non-finite scales are rejected.
    for bad in [-0.1, 2.5, f32::NAN] {
        r.advanced.lora_scale = Some(bad);
        assert!(validate(&r).is_err(), "{bad}");
    }
    r.advanced.lora_scale = None;
    r.advanced.extra_loras = vec![(lora_b, 2.1)];
    assert!(validate(&r).is_err());

    // FirstLast remains closed for draft sampling and Sol turbo until the
    // pinned engine has an execution-level test for keyframe conditioning.
    r.advanced.extra_loras.clear();
    r.advanced.lora_scale = Some(0.0);
    r.advanced.draft_steps = 8;
    assert!(validate(&r).is_err());
    r.advanced.draft_steps = 0;
    r.advanced.sol_turbo = true;
    assert!(validate(&r).is_err());

    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn parse_batch_accepts_tuple_and_object_entries() {
    let s = serde_json::json!({
        "engine": "/bin/echo",
        "models": "/models",
        "outputs": "/out"
    });
    let r = serde_json::to_value(req()).unwrap();
    let single = serde_json::to_vec(&serde_json::json!([s, r])).unwrap();
    assert_eq!(parse_batch(&single).unwrap().len(), 1);

    let mixed = serde_json::to_vec(&serde_json::json!([
        [s, r],
        {"settings": s, "request": r, "out": "/out/custom.mp4"}
    ]))
    .unwrap();
    let parsed = parse_batch(&mixed).unwrap();
    assert_eq!(parsed.len(), 2);
    assert!(parsed[0].out.is_none());
    assert_eq!(parsed[1].out.as_deref(), Some(Path::new("/out/custom.mp4")));
}

fn batch_fixture(name: &str, before_render: &str) -> (PathBuf, Settings) {
    use std::os::unix::fs::PermissionsExt;
    let root = std::env::temp_dir().join(format!("metis-batch-{name}-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let models = root.join("models");
    for path in [
        crate::backend::FL,
        crate::backend::TE,
        crate::backend::AV,
        crate::backend::VV,
    ] {
        let file = models.join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, b"fixture").unwrap();
    }
    let outputs = root.join("outputs");
    let engine = root.join("fake-mmh3");
    fs::write(
        &engine,
        format!(
            r#"#!/bin/sh
set -e
while [ $# -gt 0 ]; do
    if [ "$1" = "--out" ]; then out="$2"; shift 2; else shift; fi
done
{before_render}
printf x > "$out"
"#
        ),
    )
    .unwrap();
    fs::set_permissions(&engine, fs::Permissions::from_mode(0o755)).unwrap();
    let settings = Settings {
        engine,
        models,
        outputs,
        ..Default::default()
    };
    (root, settings)
}

#[test]
fn batch_isolates_runs_cleans_scratch_and_refuses_overwrites() {
    let (root, settings) = batch_fixture("run", "");
    let outputs = &settings.outputs;
    let request = req();
    let first = outputs.join("first.mp4");
    let second = outputs.join("second.mp4");
    let batch = root.join("batch.json");
    fs::write(
        &batch,
        serde_json::to_vec(&serde_json::json!([
            {"settings": settings, "request": request, "out": first},
            {"settings": settings, "request": request, "out": second}
        ]))
        .unwrap(),
    )
    .unwrap();
    run_batch(&batch).unwrap();
    assert!(first.is_file());
    assert!(second.is_file());
    let leftovers: Vec<_> = fs::read_dir(outputs)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .filter(|name| name.to_string_lossy().starts_with(".metis-batch"))
        .collect();
    assert!(
        leftovers.is_empty(),
        "batch scratch left behind: {leftovers:?}"
    );
    assert!(run_batch(&batch).is_err());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn batch_preserves_unowned_scratch_on_creation_and_preflight_failure() {
    let (root, settings) = batch_fixture(
        "scratch",
        r#"dir=${out%/*}
for index in 001 002; do
    other=${dir%-000}-$index
    mkdir "$other"
    printf keep > "$other/marker"
done"#,
    );
    let outputs = &settings.outputs;
    let invalid = Settings {
        engine: root.join("missing"),
        ..settings.clone()
    };
    let batch = root.join("batch.json");
    let request = req();
    fs::write(
        &batch,
        serde_json::to_vec(&serde_json::json!([
            {"settings": settings, "request": request, "out": outputs.join("first.mp4")},
            {"settings": settings, "request": request, "out": outputs.join("collision.mp4")},
            {"settings": invalid, "request": request, "out": outputs.join("invalid.mp4")}
        ]))
        .unwrap(),
    )
    .unwrap();
    assert_eq!(run_batch(&batch).unwrap_err(), "2 batch item(s) failed");
    assert!(outputs.join("first.mp4").is_file());
    let markers: Vec<_> = fs::read_dir(outputs)
        .unwrap()
        .filter_map(|entry| fs::read(entry.unwrap().path().join("marker")).ok())
        .collect();
    fs::remove_dir_all(root).unwrap();
    assert_eq!(markers, [b"keep".to_vec(), b"keep".to_vec()]);
}

#[test]
fn batch_preserves_concurrent_output_and_continues() {
    let (root, settings) = batch_fixture(
        "publish",
        r#"case "$out" in
    */race.mp4) printf keep > "${out%/*}/../race.mp4" ;;
esac"#,
    );
    let race = settings.outputs.join("race.mp4");
    let next = settings.outputs.join("next.mp4");
    let batch = root.join("batch.json");
    let request = req();
    fs::write(
        &batch,
        serde_json::to_vec(&serde_json::json!([
            {"settings": settings, "request": request, "out": race},
            {"settings": settings, "request": request, "out": next}
        ]))
        .unwrap(),
    )
    .unwrap();
    let result = run_batch(&batch);
    let preserved = fs::read(race).unwrap();
    assert_eq!(fs::read(next).unwrap(), b"x");
    assert_eq!(fs::read_dir(&settings.outputs).unwrap().count(), 2);
    fs::remove_dir_all(root).unwrap();
    assert_eq!(preserved, b"keep");
    assert_eq!(result.unwrap_err(), "1 batch item(s) failed");
}
