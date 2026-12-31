use super::super::{Mode, ModelFamily, Path, Queue, Request, Studio, field, prompt};
use crate::repaint::mask::{MaskCanvas, load_grayscale};
use gpui_kit::{AppContext, TestAppContext, WindowOptions};
use std::fs;

#[gpui_kit::test]
fn immediate_consumers_and_close_follow_the_right_stroke(cx: &mut TestAppContext) {
    let dir = std::env::temp_dir().join(format!(
        "metis-gpui-brush-{}-{}",
        std::process::id(),
        chrono::Utc::now().format("%s-%9f")
    ));
    fs::create_dir(&dir).unwrap();
    let masks = dir.join("auto-masks");
    let settings = crate::model::Settings {
        engine: "/usr/bin/false".into(),
        models: dir.join("qa-weights"),
        outputs: dir.join("out"),
        ..Default::default()
    };
    for name in crate::backend::components(
        &settings,
        &Request {
            mode: Mode::Repaint,
            ..Default::default()
        },
    ) {
        let file = settings.models.join(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, b"fixture").unwrap();
    }
    let source = dir.join("source.mp4");
    fs::write(&source, b"fixture").unwrap();
    // Exercise queue validation and persistence, not inference.
    let queue = Queue::open_with(dir.clone(), |_, _, _| Err("test engine stopped".into())).unwrap();
    let (handle, studio) = cx.update(|cx| {
        gpui_kit::init(cx);
        cx.set_reduce_motion(true);
        gpui_kit::open_window(WindowOptions::default(), cx, |w, cx| {
            cx.new(|cx| Studio::new(queue, settings, dir.clone(), String::new(), w, cx))
        })
        .unwrap()
    });
    cx.run_until_parked();
    // Block the real PNG writer. Both consumers must still be waiting inline,
    // and neither may fall through to the previous form mask on failure.
    fs::write(&masks, []).unwrap();
    cx.update_window(handle, |_, w, cx| {
        studio.update(cx, |u, cx| {
            u.load(
                &Request {
                    mode: Mode::Repaint,
                    prompt: "clicked".into(),
                    seed: 314,
                    width: 64,
                    height: 32,
                    advanced: crate::model::Options {
                        source: Some(source.clone()),
                        mask: Some("previous.png".into()),
                        ..Default::default()
                    },
                    ..Default::default()
                },
                w,
                cx,
            );
            u.mask_editor.active = true;
            u.mask_editor.source_key = u.form.workflow.source.clone();
            u.mask_editor.canvas = Some(MaskCanvas::new(64, 32));
            u.mask_editor.output_size = Some((64, 32));
            u.mask_editor.bounds.set([0., 0., 64., 32.]);
            u.mask_editor_down(8., 16., cx);
            u.release_brush(cx);
            u.submit(cx);
            u.save_current_shot(cx);
            u.close_mask_editor(cx);
            assert!(u.jobs.submitting && u.board.busy && u.mask_editor.active);
        })
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, w, cx| {
        studio.update(cx, |u, cx| {
            assert!(!u.jobs.submitting && !u.board.busy && u.board.shots.is_empty());
            assert!(u.mask_editor.active && u.mask_editor.unsaved);
            assert_eq!(
                u.form.workflow.mask.as_deref(),
                Some(Path::new("previous.png"))
            );
            assert_eq!(u.queue.snapshot().recent_jobs(0, false).0, 0);
            fs::remove_file(&masks).unwrap();
            u.release_brush(cx);
            u.submit_seed_matrix(3, cx);
            u.save_current_shot(cx);
            assert!(u.jobs.submitting && u.board.busy && !masks.exists());
            u.form.prompt = prompt("changed".into(), w, cx);
            u.form.seed = field(999, w, cx);
            u.settings.outputs = dir.join("later");
            u.close_mask_editor(cx);
            u.mask_editor.bounds.set([0., 0., 64., 32.]);
            u.mask_editor_down(56., 16., cx);
            assert!(u.mask_editor.drag.is_some());
            u.release_brush(cx);
        })
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, w, cx| {
        let u = studio.read(cx);
        assert!(!u.jobs.submitting && !u.board.busy && !u.mask_editor.active);
        assert_eq!(u.board.shots.len(), 1);
        let shot = &u.board.shots[0];
        assert_eq!((shot.prompt.as_str(), shot.seed), ("clicked", 314));
        let frozen = shot.advanced.mask.as_ref().unwrap();
        let current = u.form.workflow.mask.as_ref().unwrap();
        assert_ne!(frozen, current);
        let view = u.queue.snapshot();
        let (count, jobs) = view.recent_jobs(3, false);
        assert_eq!(count, 3);
        for (job, seed) in jobs.iter().zip([316, 315, 314]) {
            assert_eq!(job.request.seed, seed);
            assert_eq!(job.request.prompt, "clicked");
            assert_eq!(job.request.advanced.mask.as_ref(), Some(frozen));
            assert_eq!(job.settings.outputs, dir.join("out"));
        }
        assert_eq!(fs::read_dir(&masks).unwrap().count(), 2);
        for (path, value) in [(frozen, 0), (current, 255)] {
            let canvas = load_grayscale(path, 64, 32).unwrap();
            assert_eq!(canvas.data[16 * 64 + 8], 255);
            assert_eq!(canvas.data[16 * 64 + 56], value);
        }
        // A mode shortcut fills in its source immediately after mode(). A
        // failed brush save must neither undo that nor lose the suspended draft.
        studio.update(cx, |u, cx| {
            u.mask_editor.active = true;
            u.mask_editor.source_key = u.form.workflow.source.clone();
            u.mask_editor.canvas = Some(MaskCanvas::new(64, 32));
            u.mask_editor.output_size = Some((64, 32));
            u.mask_editor.bounds.set([0., 0., 64., 32.]);
            u.mask_editor_down(32., 16., cx);
            let blocked = dir.join("blocked");
            fs::write(&blocked, []).unwrap();
            u.state_dir = blocked;
            u.mode(Mode::SeedVR2, w, cx);
            assert_eq!(u.form.mode, Mode::SeedVR2);
            u.form.workflow.source = Some("shortcut.mp4".into());
        });
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, w, cx| {
        studio.update(cx, |u, cx| {
            assert_eq!(
                u.form.workflow.source.as_deref(),
                Some(Path::new("shortcut.mp4"))
            );
            assert!(
                !u.mask_editor.active && u.mask_editor.unsaved && u.form.workflow.mask.is_none()
            );
            u.state_dir = dir.clone();
            u.set_family(ModelFamily::LtxVideo, w, cx);
            u.open_aux(super::Page::Jobs, cx);
        });
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, w, cx| {
        studio.update(cx, |u, cx| {
            // Neither switching family nor navigation may silently consume a failed draft.
            assert!(u.mask_editor.unsaved && !u.mask_editor.active);
            assert_eq!(fs::read_dir(&masks).unwrap().count(), 2);
            u.set_family(ModelFamily::H3, w, cx);
            u.set_canvas_size(384, 672, w, cx);
            u.mode(Mode::Repaint, w, cx);
            assert!(u.mask_editor.active);
            assert_eq!(u.mask_canvas_size(cx), (64, 32));
            assert!(
                u.form
                    .resolution_select
                    .read(cx)
                    .selected_value()
                    .unwrap()
                    .is_custom()
            );
            assert_eq!(u.form.workflow.source.as_deref(), Some(source.as_path()));
            assert_eq!(
                u.mask_editor.canvas.as_ref().unwrap().data[16 * 64 + 32],
                255
            );
            u.release_brush(cx);
            // The retry snapshot is now obsolete. The new final revision must
            // be saved before replay and only that one should survive cleanup.
            u.mask_editor.bounds.set([0., 0., 64., 32.]);
            u.mask_editor_down(48., 16., cx);
            u.load(
                &Request {
                    mode: Mode::Repaint,
                    prompt: "replay".into(),
                    advanced: crate::model::Options {
                        source: Some("new.mp4".into()),
                        mask: Some("new.png".into()),
                        ..Default::default()
                    },
                    ..Default::default()
                },
                w,
                cx,
            );
            assert!(u.mask_editor.unsaved);
        });
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, w, cx| {
        let u = studio.read(cx);
        assert!(!u.mask_editor.active && !u.mask_editor.unsaved);
        assert_eq!(
            u.form.workflow.source.as_deref(),
            Some(Path::new("new.mp4"))
        );
        assert_eq!(u.form.workflow.mask.as_deref(), Some(Path::new("new.png")));
        assert_eq!(fs::read_dir(&masks).unwrap().count(), 3);
        w.remove_window();
    })
    .unwrap();
    drop(studio);
    cx.run_until_parked();
    fs::remove_dir_all(dir).unwrap();
}
