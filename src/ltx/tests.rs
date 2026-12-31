use super::*;
use std::{fs, os::unix::fs::PermissionsExt, path::PathBuf};

fn root(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("metis-ltx-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn request() -> Request {
    Request {
        family: ModelFamily::LtxVideo,
        prompt: "a rainy street".into(),
        width: 704,
        height: 480,
        frames: 121,
        steps: DEFAULT_STEPS,
        ..Default::default()
    }
}

fn settings(dir: &Path) -> Settings {
    let engine = dir.join("ltx-2-mlx");
    fs::write(&engine, b"#!/bin/sh\n").unwrap();
    fs::set_permissions(&engine, fs::Permissions::from_mode(0o755)).unwrap();
    let model = dir.join("pack");
    fs::create_dir_all(&model).unwrap();
    for name in REQUIRED_WEIGHTS {
        fs::write(model.join(name), b"x").unwrap();
    }
    Settings {
        ltx: crate::model::LtxSettings {
            engine,
            model,
            text_encoder: PathBuf::new(),
        },
        ..Default::default()
    }
}

#[test]
fn frame_grid_round_trips_durations_and_manual_counts() {
    assert_eq!(frames_for_seconds(5), 121);
    assert_eq!(frames_for_seconds(1), 25);
    assert_eq!(snap_frames(97), 97);
    assert_eq!(snap_frames(120), 121);
    assert_eq!(snap_frames(1), 9);
    assert!(grid_ok(9));
    assert!(grid_ok(1025));
    assert!(!grid_ok(8));
    assert!(!grid_ok(120));
    assert!(!grid_ok(1026));
}

#[test]
fn validate_enforces_ltx_only_grid_and_options() {
    let mut r = request();
    assert!(validate(&r).is_ok());
    r.frames = 120;
    assert!(validate(&r).is_err());
    r.frames = 121;
    for (mode, ok) in [
        (Mode::TextVideo, true),
        (Mode::FirstLast, false),
        (Mode::Reference, false),
        (Mode::Image, false),
        (Mode::ViggleSwap, false),
    ] {
        let mut r = request();
        r.mode = mode;
        if mode == Mode::FirstLast {
            r.first = Some("/missing.png".into());
        }
        assert_eq!(validate(&r).is_ok(), ok, "{mode:?}");
    }
    let mut r = request();
    r.fast = true;
    assert!(validate(&r).is_err());
    r.fast = false;
    r.lora = Some("adapter.safetensors".into());
    assert!(validate(&r).is_err());
    r.lora = None;
    r.advanced.duration_seconds = Some(5);
    r.width = 854;
    r.height = 480;
    assert!(validate(&r).is_ok());
    assert_eq!(render_shape(&r).unwrap(), (864, 480, 121));
    r.advanced.duration_seconds = Some(8);
    r.prompt = "0-4s: shot one\n4-8s: shot two".into();
    assert!(validate(&r).is_ok());
    r.mode = Mode::FirstLast;
    r.first = Some("/missing.png".into());
    assert!(validate(&r).is_err());
    r.mode = Mode::TextVideo;
    r.first = None;
    r.prompt = "a rainy street".into();
    r.advanced.duration_seconds = None;
    r.width = 704;
    r.height = 480;
    r.advanced.post_upscale = Some(Mode::RelayVSR);
    assert!(validate(&r).is_ok());
    r.advanced.post_upscale = Some(Mode::TextVideo);
    assert!(validate(&r).is_err());
}

#[test]
fn timed_duration_respects_frame_ceiling_and_timeline_shots() {
    let mut r = request();
    r.width = 854;
    r.height = 480;
    r.advanced.duration_seconds = Some(2);
    r.frames = 2 * 24;
    assert!(validate(&r).is_ok());
    assert_eq!(render_shape(&r).unwrap().2, 49);
    r.advanced.duration_seconds = Some(42);
    r.frames = 42 * 24;
    assert!(validate(&r).is_ok());
    assert_eq!(render_shape(&r).unwrap().2, 1009);

    r.advanced.duration_seconds = Some(43);
    r.frames = 43 * 24;
    assert!(validate(&r).is_err());

    r.advanced.duration_seconds = Some(60);
    r.frames = 60 * 24;
    r.prompt = "0-30s: first\n30-60s: second".into();
    assert!(validate(&r).is_ok());

    r.advanced.duration_seconds = Some(45);
    r.frames = 45 * 24;
    r.prompt = "0-45s: one long shot".into();
    assert!(validate(&r).is_err());

    let mut stacked = request();
    stacked.advanced.extra_loras = vec![(PathBuf::from("a.safetensors"), 0.5)];
    assert!(validate(&stacked).is_err());
}

#[test]
fn first_last_images_become_ltx_image_anchors() {
    let dir = root("images");
    let first = dir.join("first.png");
    let last = dir.join("last.png");
    fs::write(&first, b"png").unwrap();
    fs::write(&last, b"png").unwrap();
    let mut r = request();
    r.mode = Mode::FirstLast;
    r.first = Some(first.clone());
    r.last = Some(last.clone());
    let args: Vec<_> = command(&settings(&dir), &r, Path::new("out.mp4"))
        .unwrap()
        .get_args()
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    assert_eq!(args[0], "generate");
    assert!(args.windows(2).any(|p| p == ["--frames", "121"]));
    assert!(args.windows(2).any(|p| p == ["--frame-rate", "24"]));
    assert!(args.iter().any(|a| a == "--one-stage"));
    assert!(args.windows(2).any(|p| p == ["--steps", "30"]));
    assert_eq!(args.iter().filter(|a| *a == "--image").count(), 2,);
    assert!(
        args.windows(4)
            .any(|p| { p[0] == "--image" && p[1] == first.to_string_lossy() && p[2] == "0" })
    );
    assert!(
        args.windows(4)
            .any(|p| { p[0] == "--image" && p[1] == last.to_string_lossy() && p[2] == "last" })
    );
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn pipeline_flags_map_to_runner_options() {
    let dir = root("pipeline");
    let s = settings(&dir);
    for (pipeline, flag, step_flag) in [
        (LtxPipeline::OneStage, "--one-stage", "--steps"),
        (LtxPipeline::TwoStage, "--two-stage", "--stage1-steps"),
        (
            LtxPipeline::TwoStagesHq,
            "--two-stages-hq",
            "--stage1-steps",
        ),
        (LtxPipeline::Distilled, "--distilled", "--stage1-steps"),
    ] {
        let mut r = request();
        r.steps = 12;
        r.advanced.ltx_pipeline = pipeline;
        r.advanced.ltx_low_ram = true;
        r.advanced.ltx_refine_audio = pipeline == LtxPipeline::TwoStage;
        r.advanced.negative_prompt = if pipeline == LtxPipeline::Distilled {
            String::new()
        } else {
            "blurry".into()
        };
        assert!(validate(&r).is_ok(), "{pipeline:?}");
        let args: Vec<_> = command(&s, &r, Path::new("out.mp4"))
            .unwrap()
            .get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        assert!(args.iter().any(|a| a == flag), "{pipeline:?} {args:?}");
        assert!(args.windows(2).any(|p| p[0] == step_flag && p[1] == "12"));
        assert!(args.iter().any(|a| a == "--low-ram"));
        assert_eq!(
            args.iter().any(|a| a == "--refine-audio"),
            pipeline == LtxPipeline::TwoStage
        );
        assert_eq!(
            args.iter().any(|a| a == "--negative-prompt"),
            pipeline != LtxPipeline::Distilled
        );
    }
    let mut r = request();
    r.advanced.ltx_refine_audio = true;
    assert!(validate(&r).is_err());
    let mut r = request();
    r.advanced.ltx_pipeline = LtxPipeline::Distilled;
    r.advanced.negative_prompt = "bad".into();
    assert!(validate(&r).is_err());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn preflight_reports_missing_engine_model_and_weights() {
    let dir = root("preflight");
    let mut s = settings(&dir);
    let r = request();
    assert!(preflight(&s, &r).is_ok());
    s.ltx.engine = dir.join("missing");
    assert!(preflight(&s, &r).unwrap_err().contains("ltx-2-mlx"));
    let mut s = settings(&dir);
    s.ltx.model = dir.join("none");
    assert!(preflight(&s, &r).is_err());
    let s = settings(&dir);
    fs::remove_file(s.ltx.model.join("vocoder.safetensors")).unwrap();
    let error = preflight(&s, &r).unwrap_err();
    assert!(error.contains("vocoder.safetensors"), "{error}");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn supported_pipelines_detects_one_stage_vs_full_pack() {
    let dir = root("pipelines");
    let pack = dir.join("pack");
    fs::create_dir_all(&pack).unwrap();
    for name in REQUIRED_WEIGHTS {
        fs::write(pack.join(name), b"x").unwrap();
    }
    let one_stage_only = supported_pipelines(&pack);
    assert!(one_stage_only.supports(LtxPipeline::OneStage));
    assert!(!one_stage_only.supports(LtxPipeline::TwoStage));
    assert!(!one_stage_only.supports(LtxPipeline::TwoStagesHq));
    assert!(!one_stage_only.supports(LtxPipeline::Distilled));

    fs::write(pack.join("spatial_upsampler.safetensors"), b"x").unwrap();
    fs::write(pack.join("distilled_lora.safetensors"), b"x").unwrap();
    let with_lora = supported_pipelines(&pack);
    assert!(with_lora.supports(LtxPipeline::TwoStage));
    assert!(with_lora.supports(LtxPipeline::TwoStagesHq));
    assert!(!with_lora.supports(LtxPipeline::Distilled));

    fs::write(pack.join("transformer-distilled.safetensors"), b"x").unwrap();
    let full = supported_pipelines(&pack);
    assert!(full.supports(LtxPipeline::Distilled));
    fs::remove_dir_all(dir).unwrap();
}
