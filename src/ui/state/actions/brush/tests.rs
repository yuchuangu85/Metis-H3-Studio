use super::{Arc, Image, ImageFormat, MaskCanvas, MaskEditorState, SvgRenderer, preview_image};

fn editor() -> MaskEditorState {
    let state = MaskEditorState {
        active: true,
        canvas: Some(MaskCanvas::new(64, 32)),
        radius: 0.1,
        feather: 0.0,
        ..Default::default()
    };
    state.bounds.set([0., 0., 64., 64.]);
    state
}

#[test]
fn preview_comparison_and_brush_decode_from_memory_without_writing_to_source() {
    use gpui_kit::{Image, ImageFormat, SvgRenderer};
    use std::{fs, path::Path, sync::Arc};
    let dir = std::env::temp_dir().join(format!(
        "metis-preview-{}-{}",
        std::process::id(),
        chrono::Utc::now().format("%s-%9f")
    ));
    fs::create_dir(&dir).unwrap();
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/av64.mp4");
    let video = dir.join("源 clip.mp4");
    fs::copy(&fixture, &video).unwrap();
    for (bytes, width, height) in [
        (crate::tools::extract_frame(&video).unwrap(), 64, 64),
        (
            crate::repaint::mask::prepare_background(&video, 48, 32).unwrap(),
            48,
            32,
        ),
    ] {
        let frame = Image::from_bytes(ImageFormat::Pnm, bytes)
            .to_image_data(SvgRenderer::new(Arc::new(())))
            .unwrap();
        let size = frame.size(0);
        assert_eq!((size.width.0, size.height.0), (width, height));
        assert_eq!(frame.frame_count(), 1);
    }
    assert_eq!(fs::read(&video).unwrap(), fs::read(fixture).unwrap());
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
    fs::remove_file(video).unwrap();
    fs::remove_dir(dir).unwrap();
}

#[test]
fn translucent_png_background_matches_direct_decode_and_preserves_saved_mask() {
    use crate::{repaint::mask, tools};
    let dir = test_dir();
    let source = dir.join("半透明.png");
    let mut png = tools::ffmpeg().unwrap();
    png.args([
        "-f",
        "lavfi",
        "-i",
        "color=c=0x11447780:s=64x32,format=rgba",
        "-frames:v",
        "1",
        "-update",
        "1",
    ])
    .arg(&source);
    tools::execute(&mut png, "test PNG").unwrap();
    let renderer = SvgRenderer::new(Arc::new(()));
    let original = std::fs::read(&source).unwrap();
    let expected = Image::from_bytes(ImageFormat::Png, original.clone())
        .to_image_data(renderer.clone())
        .unwrap();
    let bytes = mask::prepare_background(&source, 64, 32).unwrap();
    let background = Image::from_bytes(ImageFormat::Pnm, bytes)
        .to_image_data(renderer)
        .unwrap();
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
    let mut state = editor();
    state.background = Some(background.clone());
    assert!(state.paint(8., 32., true));
    assert!(state.paint(56., 32., false));
    let saved = state.commit(&dir).unwrap().unwrap();
    let restored = mask::load_grayscale(&saved, 64, 32).unwrap();
    assert_eq!(std::fs::read(source).unwrap(), original);
    std::fs::remove_dir_all(dir).unwrap();
    assert_eq!(background.as_bytes(0).unwrap()[3], 128);
    assert_eq!(background.as_bytes(0), expected.as_bytes(0));
    assert_eq!(restored, state.canvas.unwrap());
}

#[test]
fn preview_decodes_exact_opaque_grays_without_png() {
    let mut canvas = MaskCanvas::new(3, 1);
    canvas.data.copy_from_slice(&[0, 127, 255]);
    let image = preview_image(&canvas, SvgRenderer::new(Arc::new(()))).unwrap();
    assert_eq!(
        image.as_bytes(0).unwrap(),
        &[0, 0, 0, 255, 127, 127, 127, 255, 255, 255, 255, 255]
    );
}

#[test]
fn reset_hands_off_both_textures_once_without_retaining_the_canvas() {
    let mut state = editor();
    let renderer = SvgRenderer::new(Arc::new(()));
    let image = || preview_image(&MaskCanvas::new(2, 2), renderer.clone()).unwrap();
    state.background = Some(image());
    state.preview = Some(image());
    let background = Arc::downgrade(state.background.as_ref().unwrap());
    let preview = Arc::downgrade(state.preview.as_ref().unwrap());
    let images = state.reset_canvas();
    assert!(state.canvas.is_none() && !state.active);
    assert!(background.upgrade().is_some() && preview.upgrade().is_some());
    assert!(state.reset_canvas().iter().all(Option::is_none));
    drop(images);
    assert!(background.upgrade().is_none() && preview.upgrade().is_none());
}

#[test]
fn moves_coalesce_and_the_last_point_survives_in_flight_decode() {
    let mut state = editor();
    assert!(!state.paint(16., 8., true)); // Letterbox, not image content.
    assert!(!state.paint(16., 32., false));
    assert!(state.paint(8., 32., true));
    let epoch = state.begin_preview().unwrap();
    for x in 9..=30 {
        assert!(state.paint(x as f32, 32., false));
        assert_eq!(state.begin_preview(), None);
    }
    let first = state.snapshot(epoch).unwrap();
    assert_eq!(first.data[16 * 64 + 30], 255);
    assert_eq!(first.data[16 * 64 + 56], 0);
    assert!(state.paint(56., 32., false));
    assert_eq!(state.begin_preview(), None);
    assert!(state.finish_preview(epoch));
    let next = state.begin_preview().unwrap();
    let last = state.snapshot(next).unwrap();
    assert_eq!(last.data[16 * 64 + 56], 255);
    assert!(state.finish_preview(next));
    assert_eq!(state.begin_preview(), None);
}

#[test]
fn stale_preview_cannot_publish_or_clear_another_canvas_pending_frame() {
    let mut state = editor();
    state.preview_dirty = true;
    let old = state.begin_preview().unwrap();
    state.reset_canvas();
    state.active = true;
    state.canvas = Some(MaskCanvas::new(64, 32));
    state.paint(32., 32., true);
    let current = state.begin_preview().unwrap();
    assert!(state.snapshot(old).is_none());
    assert!(!state.finish_preview(old));
    assert!(state.preview_pending && state.preview_dirty);
    assert!(state.snapshot(current).is_some());
    assert!(state.finish_preview(current));
}

fn test_dir() -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "metis-brush-test-{}-{}",
        std::process::id(),
        chrono::Utc::now().format("%s-%9f")
    ));
    std::fs::create_dir(&dir).unwrap();
    dir
}

#[test]
fn failed_release_retries_the_complete_stroke_once_and_preserves_prior_png() {
    let dir = test_dir();
    let mut state = editor();
    state.paint(8., 32., true);
    let epoch = state.begin_preview().unwrap();
    let _in_flight = state.snapshot(epoch).unwrap();
    state.paint(56., 32., false);
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
    let blocker = dir.join("file");
    std::fs::write(&blocker, []).unwrap();
    assert!(state.commit(&blocker).is_err());
    assert!(state.drag.is_none() && state.unsaved);
    assert!(!state.paint(40., 40., false));
    let first = state.commit(&dir).unwrap().unwrap();
    assert_eq!(crate::media::image_dimensions(&first).unwrap(), (64, 32));
    assert_eq!(state.commit(&dir).unwrap(), None);
    assert_eq!(
        std::fs::read_dir(dir.join("auto-masks")).unwrap().count(),
        1
    );
    let renderer = SvgRenderer::new(Arc::new(()));
    let saved = |path| {
        Image::from_bytes(ImageFormat::Png, std::fs::read(path).unwrap())
            .to_image_data(renderer.clone())
            .unwrap()
    };
    let pixel = (16 * 64 + 56) * 4;
    assert_eq!(saved(&first).as_bytes(0).unwrap()[pixel], 255);
    state.erase = true;
    state.paint(56., 32., true);
    let second = state.commit(&dir).unwrap().unwrap();
    assert_ne!(first, second);
    assert_eq!(saved(&second).as_bytes(0).unwrap()[pixel], 0);
    assert_eq!(saved(&first).as_bytes(0).unwrap()[pixel], 255);
    std::fs::remove_dir_all(dir).unwrap();
}

fn release(state: &mut MaskEditorState) -> (u64, MaskCanvas) {
    state.drag = None;
    state.begin_save().unwrap()
}

impl MaskEditorState {
    // Drive the same two-phase protocol without GPUI for the PNG fixtures.
    fn commit(&mut self, dir: &std::path::Path) -> Result<Option<std::path::PathBuf>, String> {
        self.drag = None;
        let Some((rev, canvas)) = self.begin_save() else {
            return Ok(None);
        };
        let result = super::save_stroke(dir, &canvas);
        self.finish_save(rev, result.is_ok());
        result.map(Some)
    }
}

#[test]
fn overlapping_strokes_coalesce_but_a_click_pins_its_exact_snapshot() {
    let mut state = editor();
    state.paint(8., 32., true);
    assert!(state.begin_save().is_none());
    let (old, first) = release(&mut state);
    state.paint(32., 32., true);
    state.drag = None;
    assert!(state.begin_save().is_none());
    let clicked = state.revision;
    state.pin_request(
        crate::model::Request {
            seed: 123,
            ..Default::default()
        },
        super::Destination::Board,
    );
    state.paint(56., 32., true);
    state.drag = None;
    assert_eq!(first.data[16 * 64 + 32], 0);
    let done = state.finish_save(old, true);
    assert!(!done.current && done.requests.is_empty());
    let (rev, frozen) = state.begin_save().unwrap();
    assert_eq!(rev, clicked);
    assert_eq!(frozen.data[16 * 64 + 32], 255);
    assert_eq!(frozen.data[16 * 64 + 56], 0);
    let done = state.finish_save(rev, true);
    assert!(!done.current && state.unsaved);
    assert_eq!(done.requests[0].0.seed, 123);
    let (latest, all) = state.begin_save().unwrap();
    assert_eq!(all.data[16 * 64 + 56], 255);
    assert!(state.finish_save(latest, true).current);
    assert!(!state.unsaved);
}

#[test]
fn submit_and_board_join_release_failure_unlocks_retry_without_replaying_actions() {
    let mut state = editor();
    state.paint(16., 32., true);
    let (rev, snapshot) = release(&mut state);
    for destination in [
        super::Destination::Board,
        super::Destination::Queue(Box::default(), Some(4)),
    ] {
        state.pin_request(Default::default(), destination);
        assert!(state.begin_save().is_none());
    }
    let failed = state.finish_save(rev, false);
    assert!(failed.current && state.unsaved);
    assert_eq!(failed.requests.len(), 2);
    let (retry, canvas) = state.begin_save().unwrap();
    assert_eq!(snapshot, canvas);
    let done = state.finish_save(retry, true);
    assert!(done.current && done.requests.is_empty() && !state.unsaved);
    assert!(state.begin_save().is_none());
}

#[test]
fn stale_failure_cannot_drain_a_new_matrix_or_restart_an_old_save() {
    let mut state = editor();
    state.paint(8., 32., true);
    let (old, _) = release(&mut state);
    state.paint(32., 32., true);
    let request = crate::model::Request {
        mode: crate::model::Mode::Repaint,
        seed: 987,
        prompt: "matrix".into(),
        ..Default::default()
    };
    let settings = crate::model::Settings {
        outputs: "clicked".into(),
        ..Default::default()
    };
    state.pin_request(
        request,
        super::Destination::Queue(Box::new(settings), Some(3)),
    );
    state.pin_request(Default::default(), super::Destination::Board);
    state.drag = None;
    assert!(!state.finish_save(old, false).current);
    let (current, _) = state.begin_save().unwrap();
    assert!(state.finish_save(old, false).requests.is_empty());
    assert!(state.begin_save().is_none());
    let done = state.finish_save(current, true);
    assert!(done.current && done.requests.len() == 2);
    let (request, super::Destination::Queue(settings, Some(3))) = &done.requests[0] else {
        panic!("missing matrix")
    };
    assert_eq!(settings.outputs, std::path::Path::new("clicked"));
    assert_eq!((request.prompt.as_str(), request.seed), ("matrix", 987));
    assert!(state.begin_save().is_none());
}

#[test]
#[ignore = "offline synthetic brush replay; excludes window, scheduler and GPU"]
fn brush_preview_benchmark() {
    use std::time::Instant;
    let dir = test_dir();
    let renderer = SvgRenderer::new(Arc::new(()));
    let replay = |legacy: bool, scale: u32| {
        let (width, height) = (1280 * scale, 720 * scale);
        let mut state = MaskEditorState {
            active: true,
            canvas: Some(MaskCanvas::new(width, height)),
            ..Default::default()
        };
        state.bounds.set([0., 0., 1280., 720.]);
        let started = Instant::now();
        let mut decode_time = std::time::Duration::ZERO;
        let mut frames = 0;
        for i in 0..120 {
            assert!(state.paint(40. + i as f32 * 10., 360., i == 0));
            if legacy {
                let path = dir.join(format!("preview-{}.png", i % 2));
                state.canvas.as_ref().unwrap().save_png(&path).unwrap();
            } else {
                // Assume four pointer samples per frame. Charge the copy
                // to the UI, but report the worker decode separately.
                state.begin_preview();
                if i % 4 == 3 {
                    let epoch = state.preview_epoch;
                    let snapshot = state.snapshot(epoch).unwrap();
                    let decode = Instant::now();
                    std::hint::black_box(preview_image(&snapshot, renderer.clone()).unwrap());
                    decode_time += decode.elapsed();
                    assert!(state.finish_preview(epoch));
                    frames += 1;
                }
            }
        }
        let ui_time = started.elapsed() - decode_time;
        let release = Instant::now();
        let (path, release_ui) = if legacy {
            let path = state.commit(&dir).unwrap().unwrap();
            (path, release.elapsed())
        } else {
            state.drag = None;
            let (rev, canvas) = state.begin_save().unwrap();
            let release_ui = release.elapsed();
            let path = super::save_stroke(&dir, &canvas).unwrap();
            assert!(state.finish_save(rev, true).current);
            (path, release_ui)
        };
        eprintln!(
            "legacy={legacy} {width}x{height} 120 samples: input+snapshot={ui_time:?} release_ui={release_ui:?} release_total={:?} preview_decode={decode_time:?} ({frames} frames)",
            release.elapsed()
        );
        std::fs::read(path).unwrap()
    };
    for scale in [1, 3] {
        let old = replay(true, scale);
        let new = replay(false, scale);
        assert_eq!(old, new);
    }
    std::fs::remove_dir_all(dir).unwrap();
}
