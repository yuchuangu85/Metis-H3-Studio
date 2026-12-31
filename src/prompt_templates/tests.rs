use super::*;

#[test]
fn generated_timeline_templates_pass_validation_for_all_duration_presets() {
    for family in ModelFamily::ALL {
        if !family.supports_timeline(Mode::TextVideo) {
            continue;
        }
        for seconds in crate::timed::DURATIONS {
            let ctx = PromptContext {
                family,
                mode: Mode::TextVideo,
                duration_seconds: Some(seconds),
                frames: seconds * 24,
                ..Default::default()
            };
            let templates = templates_for_context(ctx, &[], TemplateScope::CurrentMode);
            let generated = templates
                .iter()
                .find(|item| item.generated)
                .expect("expected generated timeline template");
            let check = validate_prompt_timing(&generated.text, ctx);
            match check {
                TimingCheck::ValidTimeline { total_seconds, .. } => {
                    assert_eq!(total_seconds, seconds, "{family:?} {seconds}s");
                }
                other => panic!("unexpected check for {family:?} {seconds}s: {other:?}"),
            }
            let mut req = Request {
                family,
                mode: Mode::TextVideo,
                prompt: generated.text.clone(),
                frames: seconds * 24,
                ..Default::default()
            };
            req.advanced.duration_seconds = Some(seconds);
            let shots = crate::timeline::shots(&req).unwrap();
            assert_eq!(shots.last().unwrap().end, seconds);
            if family == ModelFamily::LtxVideo {
                assert!(
                    shots
                        .iter()
                        .all(|s| s.end - s.start <= crate::ltx::MAX_SECONDS)
                );
            }
        }
    }
}

#[test]
fn generates_distinct_mode_specific_templates() {
    let modes = [
        Mode::TextVideo,
        Mode::FirstLast,
        Mode::Reference,
        Mode::Image,
        Mode::LongClip,
        Mode::ViggleSwap,
        Mode::Replace,
        Mode::Repaint,
        Mode::RefModVideo,
    ];
    for mode in modes {
        let ctx = PromptContext {
            mode,
            frames: 141,
            window: 73,
            overlap: 5,
            joint_window: false,
            ..Default::default()
        };
        let list = templates_for_context(ctx, &[], TemplateScope::CurrentMode);
        assert!(!list.is_empty(), "mode {mode:?} should have templates");
        assert!(
            list.iter().all(|t| t.mode == Some(mode)),
            "current mode scope for {mode:?} should only return matching templates"
        );
    }

    let long_ctx = PromptContext {
        mode: Mode::LongClip,
        duration_seconds: None,
        frames: 209,
        window: 73,
        overlap: 5,
        joint_window: false,
        ..Default::default()
    };
    let long_tpl = templates_for_context(long_ctx, &[], TemplateScope::CurrentMode)
        .into_iter()
        .find(|t| t.generated)
        .unwrap();
    assert_eq!(
        validate_prompt_timing(&long_tpl.text, long_ctx),
        TimingCheck::ValidRelay {
            beats: 3,
            windows: 3
        }
    );
}

#[test]
fn validates_time_formats_mismatches_and_mode_constraints() {
    let ctx = PromptContext {
        mode: Mode::TextVideo,
        duration_seconds: Some(15),
        ..Default::default()
    };
    assert_eq!(validate_prompt_timing("   ", ctx), TimingCheck::Empty);
    assert_eq!(
        validate_prompt_timing("Rain falls on a quiet street.", ctx),
        TimingCheck::Untimed
    );
    assert_eq!(
        validate_prompt_timing("0-5秒：开场\n5-15秒：结尾", ctx),
        TimingCheck::ValidTimeline {
            shots: vec![(0, 5), (5, 15)],
            total_seconds: 15,
        }
    );
    assert!(matches!(
        validate_prompt_timing("0-5秒：开场\n5-10秒：结尾", ctx),
        TimingCheck::DurationMismatch {
            script_seconds: 10,
            target_seconds: 15,
            ..
        }
    ));
    assert!(matches!(
        validate_prompt_timing("0到5秒：开场\n5到15秒：结尾", ctx),
        TimingCheck::Error(_)
    ));
    assert!(matches!(
        validate_prompt_timing("0-5秒：开场\n6-15秒：断档", ctx),
        TimingCheck::Error(_)
    ));
    let fl_ctx = PromptContext {
        mode: Mode::FirstLast,
        duration_seconds: Some(10),
        ..Default::default()
    };
    assert!(matches!(
        validate_prompt_timing("0-5秒：A\n5-10秒：B", fl_ctx),
        TimingCheck::Error(_)
    ));
}

#[test]
fn custom_templates_persist_and_apply_append_or_replace() {
    let dir = std::env::temp_dir().join(format!(
        "metis-prompt-tpl-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();

    let mut list = Vec::new();
    assert!(add_custom(&mut list, " ", "hello", Some(Mode::TextVideo)).is_err());
    let added = add_custom(&mut list, "Neon", "0-8s: Rain\n", Some(Mode::TextVideo)).unwrap();
    save(&dir, &list).unwrap();
    let loaded = load(&dir);
    assert_eq!(loaded, list);

    let scoped = templates_for_context(PromptContext::default(), &loaded, TemplateScope::Custom);
    assert_eq!(scoped.len(), 1);
    assert_eq!(scoped[0].id, added.id);

    assert_eq!(
        apply_template_text("", "Line A", InsertMode::Append),
        "Line A"
    );
    assert_eq!(
        apply_template_text("First", "Second", InsertMode::Append),
        "First\nSecond"
    );
    assert_eq!(
        apply_template_text("First", "Second", InsertMode::Replace),
        "Second"
    );

    assert!(delete_custom(&mut list, &added.id));
    assert!(list.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn next_time_range_continues_from_last_shot() {
    let ctx = PromptContext {
        mode: Mode::TextVideo,
        duration_seconds: Some(15),
        ..Default::default()
    };
    let first = next_time_range_snippet("", ctx);
    assert!(first.contains("0–5"));
    assert!(
        !matches!(validate_prompt_timing(&first, ctx), TimingCheck::Error(_)),
        "first inserted range must not trigger a syntax error: {first}"
    );

    let second = next_time_range_snippet(&first, ctx);
    assert!(second.starts_with('\n') && second.contains("5–10"));
    let combined = format!("{first}{second}");
    let third = next_time_range_snippet(&combined, ctx);
    assert!(third.starts_with('\n') && third.contains("10–15"));
    let full = format!("{combined}{third}");
    assert_eq!(
        validate_prompt_timing(&full, ctx),
        TimingCheck::ValidTimeline {
            shots: vec![(0, 5), (5, 10), (10, 15)],
            total_seconds: 15,
        }
    );

    // Even if an earlier shot body was cleared, inserting continues cleanly.
    let after_empty_body = next_time_range_snippet("0–5秒：", ctx);
    assert!(after_empty_body.contains("5–10"));
}

#[test]
fn timed_prompt_beats_apply_only_above_15_seconds() {
    let short = PromptContext {
        mode: Mode::TextVideo,
        duration_seconds: Some(10),
        frames: 240,
        ..Default::default()
    };
    assert!(matches!(
        validate_prompt_timing("first || second", short),
        TimingCheck::Error(_)
    ));

    let long = PromptContext {
        mode: Mode::TextVideo,
        duration_seconds: Some(16),
        frames: 384,
        ..Default::default()
    };
    assert!(matches!(
        validate_prompt_timing("first || second", long),
        TimingCheck::ValidRelay { beats: 2, windows } if windows >= 2
    ));
    assert!(matches!(
        validate_prompt_timing("first || second || third", long),
        TimingCheck::ValidRelay { beats: 3, .. }
    ));

    let dwd_long = PromptContext {
        mode: Mode::TextVideo,
        duration_seconds: Some(60),
        frames: 60 * 24,
        pih3_dwd: true,
        ..Default::default()
    };
    assert!(matches!(
        validate_prompt_timing("first || second", dwd_long),
        TimingCheck::Error(_)
    ));
    let dwd_script = generate_timeline_script(120, dwd_long.max_single_shot_seconds());
    assert!(matches!(
        validate_prompt_timing(
            &dwd_script,
            PromptContext {
                duration_seconds: Some(120),
                ..dwd_long
            }
        ),
        TimingCheck::ValidTimeline {
            total_seconds: 120,
            ..
        }
    ));
    assert!(matches!(
        validate_prompt_timing("0–45s: A\n45–60s: B", dwd_long),
        TimingCheck::Error(_)
    ));
}

#[test]
fn templates_hide_timeline_and_audio_prompts_for_silent_non_timeline_families() {
    for family in [ModelFamily::Wan22, ModelFamily::HunyuanVideo15] {
        let ctx = PromptContext {
            family,
            mode: Mode::TextVideo,
            duration_seconds: None,
            ..Default::default()
        };
        let ids: Vec<_> = templates_for_context(ctx, &[], TemplateScope::CurrentMode)
            .into_iter()
            .map(|t| t.id)
            .collect();
        assert!(
            !ids.contains(&"builtin-timeline-10s".to_owned()),
            "{family:?}"
        );
        assert!(!ids.contains(&"builtin-dialogue".to_owned()), "{family:?}");
        assert!(ids.contains(&"builtin-cinematic".to_owned()), "{family:?}");
    }
    let h3_ids: Vec<_> =
        templates_for_context(PromptContext::default(), &[], TemplateScope::CurrentMode)
            .into_iter()
            .map(|t| t.id)
            .collect();
    assert!(h3_ids.contains(&"builtin-timeline-10s".to_owned()));
    assert!(h3_ids.contains(&"builtin-dialogue".to_owned()));
}
