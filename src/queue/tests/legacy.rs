use super::*;
use crate::{board, storage};
use serde_json::json;

#[test]
fn unreadable_settings_and_storyboard_are_not_overwritten() {
    let s = Sandbox::new();
    let settings = s.0.join("settings.json");
    let queue = s.0.join("queue.json");
    let board = s.0.join("storyboard.json");
    fs::write(&settings, b"{").unwrap();
    fs::write(&queue, b"[]").unwrap();
    fs::write(&board, b"[{").unwrap();
    assert!(Queue::open_with(s.0.clone(), fixture).is_err());
    assert_eq!(fs::read(settings).unwrap(), b"{");
    assert_eq!(fs::read(queue).unwrap(), b"[]");
    assert!(board::load(&s.0).is_err());
    assert!(board::apply(&s.0, &[], |v| v.push(Request::default())).is_err());
    assert_eq!(fs::read(board).unwrap(), b"[{");
}

#[test]
fn old_queue_restarts_and_reuses_a_keyframe_without_losing_shot_parameters() {
    let s = Sandbox::new();
    let dir = &s.0;
    let settings = json!({
        "engine":dir.join("old-cli"), "models":dir.join("custom"), "outputs":dir.join("out")
    });
    let frame = dir.join("out/metis-still.png");
    let adapter = dir.join("style.safetensors");
    fs::create_dir(dir.join("out")).unwrap();
    fs::write(&frame, b"keyframe").unwrap();
    fs::write(&adapter, b"adapter").unwrap();
    // Hand-written wire records: no family, lora_enabled, elapsed_ms or new path groups.
    let still = json!({
        "mode":"Image", "prompt":"旧镜头", "width":672, "height":384, "frames":73,
        "steps":37, "seed":9007199254740993u64, "references":[dir.join("ref.png")],
        "fast":false, "lora":adapter, "advanced":{"ref_strength":63}
    });
    let clip = json!({
        "mode":"TextVideo", "prompt":"ok", "width":64, "height":64, "frames":10,
        "steps":13, "seed":77, "references":[], "fast":false
    });
    storage::write_json(dir, "settings", &settings).unwrap();
    storage::write_json(dir, "storyboard", &json!([still])).unwrap();
    storage::write_json(dir, "queue", &json!([
        {"id":"still", "settings":settings, "request":still, "status":"Done", "message":"成功", "output":frame},
        {"id":"lost", "settings":settings, "request":clip, "status":"Running", "message":"running"},
        {"id":"pending", "settings":settings, "request":clip, "status":"Queued", "message":"pending"}
    ])).unwrap();

    let queue = Queue::open_with(dir.clone(), fixture).unwrap();
    let done = until(&queue, "pending", Status::Done);
    assert!(done.output.as_ref().unwrap().is_file());
    drop(queue);
    let queue = Queue::open_with(dir.clone(), fixture).unwrap();
    let view = queue.snapshot();
    let (total, jobs) = view.recent_jobs(3, false);
    assert_eq!(total, 3);
    assert_eq!(jobs[0].id, "pending");
    assert_eq!(jobs[0].status, Status::Done);
    assert_eq!(jobs[0].output, done.output);
    assert_eq!(jobs[0].elapsed_ms, done.elapsed_ms);
    assert_eq!(jobs[1].id, "lost");
    assert_eq!(jobs[1].status, Status::Interrupted);
    assert_eq!(jobs[1].request, jobs[0].request);
    assert_eq!(jobs[1].request.steps, 13);
    assert_eq!(jobs[2].message, "成功");
    assert!(jobs[2].elapsed_ms.is_none());
    assert_eq!(jobs[2].settings.models, dir.join("custom"));
    assert!(!jobs[2].settings.reuse_model && !jobs[2].settings.hf_mirror);

    let shots = board::load(dir).unwrap();
    let shot = &shots[0];
    assert_eq!(shot.family, crate::model::ModelFamily::H3);
    assert_eq!(shot.prompt, "旧镜头");
    assert_eq!((shot.steps, shot.seed), (37, 9007199254740993));
    assert_eq!(shot.references, [dir.join("ref.png")]);
    assert_eq!(shot.lora.as_ref(), Some(&adapter));
    assert!(shot.lora_enabled);
    assert_eq!(shot.advanced.ref_strength, 63);
    let found = board::matching_keyframe(shot, view.keyframe_candidates(shot.seed), backend::file);
    assert_eq!(found, Some(frame.as_path()));
    let video = board::image_shot_to_video(shot, found.map(Path::to_path_buf)).unwrap();
    runtime::validate(&video).unwrap();
    assert_eq!(video.first, Some(frame));
    assert_eq!(video.lora, shot.lora);
    assert_eq!(video.seed, shot.seed);
    board::apply(dir, &shots, |v| v.push(video.clone())).unwrap();
    assert_eq!(board::load(dir).unwrap(), [shot.clone(), video]);
}

#[test]
fn pre_pocketai_settings_survive_save_and_restart() {
    let s = Sandbox::new();
    let dir = &s.0;
    let mut expected = json!({
        "engine":dir.join("mmh3"), "models":dir.join("custom"), "outputs":dir.join("作品"),
        "reuse_model":true, "hf_mirror":true, "family":"HunyuanVideo15",
        "ltx":{"engine":dir.join("ltx"), "model":dir.join("pack"), "text_encoder":dir.join("gemma")},
        "wan":{"engine":dir.join("wan-python"), "model":dir.join("wan")},
        "hunyuan":{"engine":dir.join("hy-python"), "model":dir.join("hy"), "runner":dir.join("generate.py")}
    });
    storage::write_json(dir, "settings", &expected).unwrap();
    expected["hunyuan"]["backend"] = "OfficialMlx".into();
    expected["hunyuan"]["pocketai_model"] = "".into();
    let start = || Queue::start(dir.clone(), &dir.join("home"), fixture).unwrap();
    let (queue, settings, warning) = start();
    assert!(warning.is_empty());
    assert_eq!(json!(settings), expected);
    storage::save_settings(dir, &settings).unwrap();
    drop(queue);
    let (_queue, reloaded, warning) = start();
    assert!(warning.is_empty());
    assert_eq!(json!(reloaded), expected);
}

#[test]
fn mounting_refmod_on_saved_timed_recipes_keeps_shots_runnable() {
    let s = Sandbox::new();
    let dir = &s.0;
    let module = dir.join("hero.safetensors");
    let header = json!({
        "__metadata__": {"refmod_meta": json!({"_format_version":4,"kind":"image"}).to_string()},
        "latent": {"shape":[1,24,1,2,2],"dtype":"BF16","data_offsets":[0,192]}
    })
    .to_string();
    let mut bytes = (header.len() as u64).to_le_bytes().to_vec();
    bytes.extend(header.as_bytes());
    bytes.extend([0; 192]);
    fs::write(&module, bytes).unwrap();

    let mut shots = Vec::new();
    for (steps, recipe) in [(37, "base"), (4, "pih3_dwd"), (8, "fasth3_v2")] {
        let mut shot = json!({
            "mode":"TextVideo", "prompt":"rain", "width":854, "height":480,
            "frames":120, "steps":steps, "seed":123, "fast":false, "references":[],
            "advanced":{"duration_seconds":5, "ref_strength":75}
        });
        if recipe != "base" {
            shot["advanced"][recipe] = true.into();
        }
        shots.push(shot);
    }
    shots.push(json!({
        "mode":"TextVideo", "family":"LtxVideo", "prompt":"sun", "width":864, "height":480,
        "frames":121, "steps":30, "seed":45, "fast":false, "references":[], "lora_enabled":false,
        "advanced":{"ltx_pipeline":"TwoStage", "ltx_refine_audio":true, "ltx_low_ram":true,
                    "negative_prompt":"blur"}
    }));
    storage::write_json(dir, "storyboard", &shots).unwrap();
    let saved = board::load(dir).unwrap();
    assert!(saved[1].advanced.pih3_dwd && saved[2].advanced.fasth3_v2);
    assert_eq!(
        saved[3].advanced.ltx_pipeline,
        crate::model::LtxPipeline::TwoStage
    );
    assert!(saved[3].advanced.ltx_refine_audio && saved[3].advanced.ltx_low_ram);
    assert_eq!(saved[3].advanced.negative_prompt, "blur");
    assert!(!saved[3].lora_enabled);
    let mounted = board::apply(dir, &saved, |shots| {
        assert_eq!(board::apply_refmod_to_shots(shots, &module), 3);
    })
    .unwrap();
    assert_eq!(board::load(dir).unwrap(), mounted);
    assert_eq!(mounted[3], saved[3]);
    for (shot, steps) in mounted.iter().zip([37, 4, 8]) {
        assert_eq!(shot.mode, Mode::RefModVideo);
        assert_eq!(
            (shot.steps, shot.seed, shot.advanced.ref_strength),
            (steps, 123, 75)
        );
        assert_eq!((shot.width, shot.height, shot.frames), (864, 480, 124));
        runtime::validate(shot).unwrap();
    }
}
