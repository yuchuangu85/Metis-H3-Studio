use super::*;

fn timed_request(seconds: u32, short_side: u32, prompt: &str) -> Request {
    timed_request_for(seconds, Resolution::new(short_side, false), prompt)
}

fn timed_request_for(seconds: u32, resolution: Resolution, prompt: &str) -> Request {
    let (_, (width, height)) = resolution.sizes().unwrap();
    let mut r = Request {
        width,
        height,
        frames: seconds * 24,
        prompt: prompt.into(),
        ..Default::default()
    };
    r.advanced.duration_seconds = Some(seconds);
    r
}

fn grid_args(base: &Request) -> Vec<String> {
    backend::engine_command(&Settings::default(), base, Path::new("out.mp4"))
        .unwrap()
        .get_args()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect()
}

#[test]
fn h3_argv_keeps_fast_v2_on_single_and_joint_grids() {
    for seconds in [5, 20] {
        let mut r = timed_request(seconds, 480, "city");
        r.steps = 8;
        r.advanced.fasth3_v2 = true;
        r.advanced.post_upscale = Some(Mode::SeedVR2);
        let base = internal(&r).unwrap();
        assert_eq!(base.advanced.duration_seconds, None);
        assert_eq!(base.advanced.post_upscale, None);
        assert_eq!(base.advanced.joint_window, seconds == 20);
        let args = grid_args(&base);
        assert!(
            args.windows(2)
                .any(|w| w[0] == "--dit" && w[1].ends_with(backend::FAST_V2))
        );
        assert!(args.windows(2).any(|w| w == ["--shift-video", "10"]));
    }
}

#[test]
fn h3_argv_keeps_pi_h3_on_first_last_and_long_single_pass_grids() {
    for (seconds, expected_frames) in [(5, "124"), (20, "481"), (42, "1008")] {
        let mut r = timed_request(seconds, 480, "city");
        r.steps = 4;
        r.mode = Mode::FirstLast;
        r.first = Some("start.png".into());
        r.advanced.pih3_dwd = true;
        let base = internal(&r).unwrap();
        assert_eq!(base.mode, Mode::FirstLast);
        assert!(!base.advanced.joint_window);
        let args = grid_args(&base);
        assert!(args.windows(2).any(|w| w == ["--schedule", "pih3"]));
        assert!(
            args.windows(2)
                .any(|w| w[0] == "--dwd" && w[1].ends_with(backend::PIH3_DWD))
        );
        assert!(args.windows(2).any(|w| w == ["--frames", expected_frames]));
        assert!(!args.iter().any(|a| a == "--metis-joint-window"));
    }
    let mut too_long = timed_request(43, 480, "city");
    too_long.steps = 4;
    too_long.advanced.pih3_dwd = true;
    assert!(internal(&too_long).is_err());
}

#[test]
fn h3_argv_keeps_shot_sampling_and_lora_stack() {
    let mut r = timed_request(5, 480, "city");
    r.lora = Some("a.safetensors".into());
    r.advanced.lora_scale = Some(0.25);
    r.advanced.extra_loras.push(("b.safetensors".into(), 0.75));
    r.advanced.sampler = crate::model::SamplerMode::Renoise;
    r.advanced.attention = crate::model::AttentionMode::Veda;
    r.advanced.attention_int8 = true;
    let shot = crate::timeline::Shot {
        start: 3,
        end: 5,
        prompt: "bridge".into(),
    };
    let delivery = crate::timeline::delivery(&r, &shot, 1);
    let args = grid_args(&engine_request(&delivery, 2).unwrap());
    for pair in [
        ["--prompt", "bridge"],
        ["--frames", "56"],
        [
            "--metis-loras",
            r#"[["a.safetensors",0.25],["b.safetensors",0.75]]"#,
        ],
        ["--sampler", "renoise"],
        ["--attention", "veda"],
        ["--attention-precision", "int8-fp16"],
    ] {
        assert!(args.windows(2).any(|w| w == pair), "{pair:?}");
    }
}

#[test]
fn duration_presets_include_8s_and_15s_and_are_sorted_and_valid() {
    assert_eq!(DURATIONS, [5, 8, 10, 15, 20, 30, 45, 60, 120, 300]);
    assert!(DURATIONS.windows(2).all(|w| w[0] < w[1]));
    for seconds in DURATIONS {
        assert!(grid_frames(seconds).is_ok(), "{seconds}s");
        assert!(
            internal(&timed_request(seconds, 480, "puppet")).is_ok(),
            "{seconds}s"
        );
    }
}

#[test]
fn timed_tasks_single_pass_to_15s_and_use_joint_windows_beyond() {
    for sec in 1..=300 {
        let base = internal(&timed_request(sec, 480, "puppet")).unwrap();
        assert!(base.frames >= sec * 24 && base.frames - sec * 24 < 17);
        assert!((base.frames - 5).is_multiple_of(17));
        assert!(base.width.is_multiple_of(32) && base.height.is_multiple_of(32));
        if sec <= 15 {
            assert_ne!(base.mode, Mode::LongClip, "{sec}");
            assert!(!base.advanced.joint_window, "{sec}");
        } else {
            assert_eq!(base.mode, Mode::LongClip);
            assert!(base.advanced.joint_window, "{sec}");
            assert!(longclip::plan(&base).unwrap().len() <= 16);
        }
    }
    let eighty = internal(&timed_request(80, 480, "puppet")).unwrap();
    assert!(eighty.advanced.window > 124, "adaptive window required");
    let five_minutes = internal(&timed_request(300, 480, "puppet")).unwrap();
    assert!(five_minutes.advanced.joint_window);
    assert!(five_minutes.advanced.window >= 498);
    let sixteen = internal(&timed_request(16, 480, "puppet")).unwrap();
    assert_eq!(sixteen.advanced.overlap, 39);

    for (sec, height, ok) in [
        (214, 720, true),
        (215, 720, false),
        (96, 1080, true),
        (97, 1080, false),
        (300, 720, false),
        (120, 1080, false),
    ] {
        let result = internal(&timed_request(sec, height, "puppet"));
        assert_eq!(result.is_ok(), ok, "{sec}s {height}p: {result:?}");
        if let Ok(base) = result
            && sec > 15
        {
            assert!(base.advanced.joint_window);
        }
    }
    for sec in [0, 301, u32::MAX] {
        assert!(grid_frames(sec).is_err())
    }
    assert!(sizes(1440, false).is_err());
}

#[test]
fn resolution_presets_cover_4k_and_portrait() {
    assert_eq!(sizes(2160, false).unwrap(), ((3840, 2176), (3840, 2160)));
    assert_eq!(sizes(2160, true).unwrap(), ((2176, 3840), (2160, 3840)));
    for preset in RESOLUTIONS {
        let (canvas, output) = preset.sizes().unwrap();
        assert_eq!(super::resolution(output.0, output.1), Some(preset));
        assert!(canvas.0.is_multiple_of(32) && canvas.1.is_multiple_of(32));
    }
    let four_k = internal(&timed_request_for(
        5,
        Resolution::new(2160, false),
        "puppet",
    ))
    .unwrap();
    assert_eq!(four_k.mode, Mode::TextVideo);
    assert_eq!((four_k.width, four_k.height), (3840, 2176));

    let portrait = internal(&timed_request_for(
        10,
        Resolution::new(2160, true),
        "puppet",
    ))
    .unwrap();
    assert_eq!(portrait.mode, Mode::TextVideo);
    assert!(!portrait.advanced.joint_window);
    assert_eq!((portrait.width, portrait.height), (2176, 3840));

    assert!(
        internal(&timed_request_for(
            30,
            Resolution::new(2160, true),
            "puppet"
        ))
        .is_err()
    );
}

#[test]
fn first_frame_aspect_helpers_preserve_ratio_and_stay_valid() {
    // Standard 16:9 / 9:16 images match exact timed delivery presets.
    assert_eq!(aspect_fit_for_image(1920, 1080, true), (1920, 1080));
    assert_eq!(aspect_fit_for_image(1080, 1920, true), (1080, 1920));
    assert_eq!(aspect_fit_for_preset(1920, 1080, 720, true), (1280, 720));
    assert_eq!(aspect_fit_for_preset(1080, 1920, 480, true), (480, 854));

    // 3:4 portrait, 4:3 landscape, 2:3 portrait, and 1:1 square stay undistorted on the 32 px grid.
    assert_eq!(aspect_fit_for_image(1024, 1536, true), (1024, 1536));
    assert_eq!(aspect_fit_for_preset(3000, 4000, 480, true), (480, 640));
    assert_eq!(aspect_fit_for_preset(3000, 4000, 720, true), (768, 1024));
    assert_eq!(aspect_fit_for_preset(1000, 1500, 720, true), (704, 1056));
    assert_eq!(aspect_fit_for_preset(1000, 1500, 1080, true), (1088, 1632));
    let sq = aspect_fit_for_preset(1024, 1024, 720, true);
    assert_eq!(sq.0, sq.1);
    assert!(sizes_for_output(sq.0, sq.1).is_some());

    // Ultra-wide images stay within 8192 px while preserving ratio.
    let (uw, uh) = aspect_fit_for_preset(4000, 1000, 2160, true);
    assert!(uw <= 8192 && uh <= 8192 && sizes_for_output(uw, uh).is_some());
    let uw_ratio = f64::from(uw) / f64::from(uh);
    assert!((uw_ratio - 4.0).abs() < 0.1, "{uw}x{uh}");

    // Manual dimension editing matches aspect ratio.
    assert_eq!(aspect_match_height(1920, 1080, 1280, true), 720);
    assert_eq!(aspect_match_width(1920, 1080, 720, true), 1280);
    assert_eq!(aspect_match_height(1000, 1500, 704, true), 1056);
    assert_eq!(aspect_match_width(1000, 1500, 1056, true), 704);
}

#[test]
fn timed_requests_accept_custom_grid_sizes() {
    let mut custom = timed_request(5, 480, "puppet");
    custom.width = 960;
    custom.height = 544;
    let base = internal(&custom).unwrap();
    assert_eq!((base.width, base.height), (960, 544));
    custom.width = 950;
    assert!(validate_shape(&custom).is_err());
}

#[test]
fn first_last_and_reference_keep_timed_endpoints_and_long_reference_mode() {
    let mut first_last = timed_request(5, 480, "puppet");
    first_last.mode = Mode::FirstLast;
    first_last.first = Some("first.png".into());
    let base = internal(&first_last).unwrap();
    assert_eq!(base.mode, Mode::FirstLast);
    assert_eq!(base.first, first_last.first);

    let mut reference = timed_request(10, 480, "puppet");
    reference.mode = Mode::Reference;
    reference.references = vec!["ref.png".into()];
    let base = internal(&reference).unwrap();
    assert_eq!(base.mode, Mode::Reference);
    assert_eq!(base.references, reference.references);
    let args = grid_args(&base);
    assert!(args.windows(2).any(|w| w == ["--reference", "ref.png"]));
    assert!(
        args.windows(2)
            .any(|w| w[0] == "--dit" && w[1].ends_with(backend::RF))
    );
}

#[test]
fn timed_first_last_delivery_keeps_the_final_keyframe() {
    let mut first_last = timed_request(5, 480, "puppet");
    first_last.mode = Mode::FirstLast;
    let filter = super::tools::delivery_video_filter(&first_last, 124);
    assert!(
        filter.starts_with("settb=1/1000000,setpts=PTS*119/123,fps=24,trim=end_frame=120"),
        "{filter}"
    );
    let mut text = timed_request(5, 480, "puppet");
    text.mode = Mode::TextVideo;
    assert_eq!(
        super::tools::delivery_video_filter(&text, 124),
        super::tools::video_filter(&text)
    );
}

#[test]
fn timed_prompt_beats_need_context_windows() {
    assert!(internal(&timed_request(5, 480, "first || second")).is_err());
    assert!(internal(&timed_request(5, 480, "first ||")).is_err());
    let ten = internal(&timed_request(10, 480, "puppet")).unwrap();
    assert_eq!(ten.mode, Mode::TextVideo);
    assert!(!ten.advanced.joint_window);
    // A single pass has one prompt; `||` only means time-band prompts with context windows.
    assert!(internal(&timed_request(10, 480, "first || second")).is_err());

    let sixteen = internal(&timed_request(16, 480, "puppet")).unwrap();
    assert_eq!(sixteen.mode, Mode::LongClip);
    assert!(sixteen.advanced.joint_window);
    let beats = internal(&timed_request(16, 480, "first || second")).unwrap();
    assert!(beats.advanced.joint_window);
    assert!(longclip::plan(&beats).unwrap().len() >= 2);
    assert!(internal(&timed_request(16, 480, "first || second || third")).is_ok());
    assert!(internal(&timed_request(16, 480, "first || ")).is_err());
}

#[test]
fn ten_second_first_last_samples_in_one_pass_without_window_flags() {
    let mut r = timed_request(10, 480, "puppet");
    r.mode = Mode::FirstLast;
    r.first = Some("first.png".into());
    let base = internal(&r).unwrap();
    assert_eq!(base.mode, Mode::FirstLast);
    assert_eq!(base.frames, 243);
    assert!(!base.advanced.joint_window);
    let args = grid_args(&base);
    assert!(args.windows(2).any(|w| w == ["--frames", "243"]));
    assert!(!args.iter().any(|a| a == "--metis-joint-window"));
    assert!(!args.iter().any(|a| a == "--metis-window-prompts"));
}

#[test]
fn short_timed_clips_and_timeline_segments_accept_one_to_four_seconds() {
    let two_seconds = timed_request_for(2, Resolution::new(480, false), "segment");
    assert!(validate_shape(&two_seconds).is_ok());
    assert!(validate_segment(&two_seconds).is_ok());
    let zero_seconds = timed_request_for(0, Resolution::new(480, false), "segment");
    assert!(validate_shape(&zero_seconds).is_err());
}

#[test]
fn timed_first_last_retime_keeps_120_frames_with_ffmpeg() {
    if tools::local_tool("ffmpeg").is_err() || tools::local_tool("ffprobe").is_err() {
        return;
    }
    let dir = std::env::temp_dir().join(format!("metis-timed-retime-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let input = dir.join("grid.mp4");
    let output = dir.join("result.mp4");

    // Match mmh3's output: 124 frames on a 1/24 s timebase. The old
    // setpts-only retime emitted 119 frames from this input.
    let mut make = ffmpeg().unwrap();
    make.args([
        "-f",
        "lavfi",
        "-i",
        "color=c=black:s=8x8:r=24",
        "-frames:v",
        "124",
        "-c:v",
        "h264_videotoolbox",
        "-pix_fmt",
        "yuv420p",
        "-video_track_timescale",
        "24",
    ])
    .arg(&input);
    let made = make.output().unwrap();
    assert!(
        made.status.success(),
        "{}",
        String::from_utf8_lossy(&made.stderr)
    );

    let request = Request {
        mode: Mode::FirstLast,
        frames: 120,
        width: 8,
        height: 8,
        ..Default::default()
    };
    let filter = delivery_video_filter(&request, 124);
    let mut encode = ffmpeg().unwrap();
    video_input(&mut encode, &input);
    encode
        .args([
            "-vf",
            &filter,
            "-an",
            "-c:v",
            "h264_videotoolbox",
            "-b:v",
            "12M",
            "-pix_fmt",
            "yuv420p",
            "-movflags",
            "+faststart",
        ])
        .arg(&output);
    let encoded = encode.output().unwrap();
    assert!(
        encoded.status.success(),
        "{}",
        String::from_utf8_lossy(&encoded.stderr)
    );

    inspect(&output, &request, false).unwrap();
    let probed = crate::tools::probe(&output).unwrap();
    let video = probed.video().unwrap();
    assert_eq!(video.frames().unwrap(), 120);
    assert_eq!(video.avg_frame_rate.as_deref(), Some("24/1"));
    assert!((video.duration().unwrap() - 5.0).abs() < 0.001);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn turbo_only_changes_the_sol_threshold_for_the_short_text_video_preset() {
    let mut r = timed_request(5, 720, "scenic train");
    r.steps = 16;
    r.advanced.attention = crate::model::AttentionMode::Sol;
    r.advanced.attention_int8 = true;
    r.advanced.draft_steps = 10;
    let cli = |request: &Request| grid_args(&internal(request).unwrap());
    let normal = cli(&r);
    assert!(!normal.iter().any(|s| s.starts_with("--sparse-")));
    let mut expected = normal.clone();
    let sol = normal
        .windows(2)
        .position(|v| v == ["--attention", "sol"])
        .unwrap();
    expected.splice(sol + 2..sol + 2, ["--sparse-tau".into(), "1.7".into()]);
    r.advanced.sol_turbo = true;
    assert_eq!(cli(&r), expected);
    r.advanced.sol_turbo = false;
    assert_eq!(cli(&r), normal);

    r.advanced.sol_turbo = true;
    r.advanced.duration_seconds = Some(10);
    r.frames = 240;
    assert!(cli(&r).iter().any(|s| s == "--sparse-tau"));
}

#[test]
fn timed_draft_steps_aligns_canvas_to_64_and_preserves_attention_flags() {
    let mut r = timed_request(5, 720, "scenic train");
    r.steps = 16;
    r.advanced.attention = crate::model::AttentionMode::Sol;
    r.advanced.attention_int8 = true;
    r.advanced.draft_steps = 10;
    let base = internal(&r).unwrap();
    assert_eq!((base.width, base.height), (1280, 768));
    assert_eq!(base.advanced.attention, crate::model::AttentionMode::Sol);
    assert!(base.advanced.attention_int8);
    assert_eq!(base.advanced.draft_steps, 10);

    r.advanced.draft_steps = 0;
    let dense = internal(&r).unwrap();
    assert_eq!((dense.width, dense.height), (1280, 736));
}
