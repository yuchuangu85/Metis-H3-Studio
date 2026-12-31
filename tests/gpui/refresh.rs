//! TestAppContext draws dirty windows when effects drain. Do not force a
//! full refresh between ticks: it deliberately bypasses all GPUI caches.
use super::{
    AppContext, Page, Queue, Request, Studio, TestAppContext, TestWindowExt, WindowOptions, px,
    size,
};
use crate::queue::{Job, QueueSnapshot, Status};
use std::{cell::Cell, fs, rc::Rc, sync::Arc};

#[derive(Debug, PartialEq)]
struct Counts {
    root: usize,
    generation: usize,
    playback: usize,
    detail: usize,
    // Browser, inspector, queue dock, jobs list.
    siblings: [usize; 4],
}

#[gpui_kit::test]
fn live_panels_leave_unrelated_views_alone(cx: &mut TestAppContext) {
    let dir = std::env::temp_dir().join(format!("metis-refresh-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let (queue, settings, warning) = Queue::open(dir.clone(), &dir).unwrap();
    let root_notifications = Rc::new(Cell::new(0));
    let (handle, studio) = cx.update(|cx| {
        gpui_kit::init(cx);
        cx.set_reduce_motion(true);
        let counts = root_notifications.clone();
        gpui_kit::open_window(WindowOptions::default(), cx, |w, cx| {
            cx.new(|cx| {
                let u = Studio::new(queue, settings, dir.clone(), warning, w, cx);
                cx.observe_self(move |_, _| counts.set(counts.get() + 1))
                    .detach();
                u
            })
        })
        .unwrap()
    });
    cx.simulate_window_resize(handle, size(px(1240.), px(780.)));
    cx.run_until_parked();
    let source = dir.join("source.png");
    crate::repaint::mask::MaskCanvas::new(64, 64)
        .save_png(&source)
        .unwrap();
    fs::create_dir(dir.join(".metis-previews")).unwrap();
    fs::copy(&source, dir.join(".metis-previews/movie.jpg")).unwrap();
    let job = |id: &str, status, output| {
        Arc::new(Job {
            id: id.into(),
            status,
            request: Arc::new(Request {
                prompt: "render fixture".into(),
                advanced: crate::model::Options {
                    source: (id == "movie").then(|| source.clone()),
                    ..Default::default()
                },
                ..Default::default()
            }),
            settings: crate::model::Settings {
                outputs: dir.clone(),
                ..Default::default()
            },
            message: "waiting".into(),
            output,
            elapsed_ms: None,
        })
    };
    let movie = dir.join("preview.mp4");
    fs::write(
        &movie,
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/av64.mp4"
        )),
    )
    .unwrap();
    cx.update_window(handle, |_, _, cx| {
        studio.update(cx, |u, cx| {
            u.jobs.snapshot = QueueSnapshot::build(vec![
                job("movie", Status::Done, Some(movie)),
                job("live", Status::Running, None),
            ]);
            u.jobs.selected_job = Some("live".into());
            cx.notify();
        })
    })
    .unwrap();
    let counts = |cx: &mut TestAppContext| {
        cx.update(|cx| {
            let r = &studio.read(cx).renders;
            Counts {
                root: r.root.get(),
                generation: r.generation.get(),
                playback: r.playback.get(),
                detail: r.detail.get(),
                siblings: [
                    r.browser.get(),
                    r.inspector.get(),
                    r.queue.get(),
                    r.list.get(),
                ],
            }
        })
    };
    let update = |cx: &mut TestAppContext, n| {
        cx.update_window(handle, |_, _, cx| {
            studio.update(cx, |u, cx| {
                u.refresh_progress("live", format!("step {n}/20"), cx)
            })
        })
        .unwrap();
    };
    let before = counts(cx);
    let events = root_notifications.get();
    for step in 1..=5 {
        update(cx, step);
    }
    let after = counts(cx);
    eprintln!("generation: {before:?} -> {after:?}");
    assert!(before.generation > 0 && before.siblings[..3].iter().all(|n| *n > 0));
    assert_eq!(after.generation - before.generation, 5);
    assert_eq!(after.siblings, before.siblings);
    assert_eq!(root_notifications.get(), events);
    update(cx, 5); // identical progress does not invalidate the view
    assert_eq!(counts(cx), after);
    cx.update_window(handle, |_, _, cx| {
        studio.update(cx, |u, cx| u.open_aux(Page::Jobs, cx))
    })
    .unwrap();
    let before = counts(cx);
    let events = root_notifications.get();
    for step in 6..=8 {
        update(cx, step);
    }
    assert_eq!(root_notifications.get(), events);
    let after = counts(cx);
    eprintln!("jobs: {before:?} -> {after:?}");
    assert!(before.siblings[3] > 0);
    assert_eq!(after.siblings[3], before.siblings[3]);
    assert_eq!(after.detail - before.detail, 3);
    cx.update_window(handle, |_, _, cx| {
        studio.update(cx, |u, cx| {
            u.jobs.selected_job = Some("movie".into());
            u.go_workspace(Page::Create, cx);
        })
    })
    .unwrap();
    cx.update_window(handle, |_, w, cx| {
        w.render_frame(cx);
        assert!(w.find("viewer-play").visible());
        w.click("viewer-play", cx);
    })
    .unwrap();
    assert!(cx.update(|cx| studio.read(cx).preview.playing));
    let events = root_notifications.get();
    let before = counts(cx);
    for _ in 0..3 {
        cx.update_window(handle, |_, w, cx| {
            assert!(w.simulate_next_frame(cx) > 0);
        })
        .unwrap();
    }
    let after = counts(cx);
    eprintln!("playback: {before:?} -> {after:?}");
    assert_eq!(after.playback - before.playback, 3);
    assert_eq!(after.siblings, before.siblings);
    assert_eq!(root_notifications.get(), events);
    update(cx, 9); // hidden generation state still catches up
    assert_eq!(counts(cx), after);
    // Transport changes are local too. Maximizing is structural: it must
    // invalidate the surrounding layout and leave the same player attached.
    let click = |cx: &mut TestAppContext, id: &'static str| {
        cx.update_window(handle, |_, w, cx| {
            w.render_frame(cx);
            w.click(id, cx);
        })
        .unwrap();
    };
    click(cx, "viewer-next-frame");
    click(cx, "viewer-volume");
    assert_eq!(root_notifications.get(), events);
    cx.update(|cx| {
        let u = studio.read(cx);
        assert!(u.preview.muted && !u.preview.playing);
    });
    click(cx, "viewer-maximize");
    assert!(root_notifications.get() > events);
    cx.update_window(handle, |_, w, cx| {
        assert!(studio.read(cx).preview.maximized);
        assert!(studio.read(cx).preview.player.is_some());
        w.render_frame(cx);
        assert!(w.try_find("family-select").is_none());
    })
    .unwrap();
    click(cx, "viewer-maximize");
    // A split overlay needs one local follow-up after measuring a different
    // width, even though the underlying movie is covered and paused.
    cx.update_window(handle, |_, _, cx| {
        studio.update(cx, |u, cx| {
            u.set_compare_mode(super::super::CompareMode::Split, source, cx)
        });
    })
    .unwrap();
    let frame = |cx: &mut TestAppContext| {
        cx.update_window(handle, |_, w, cx| {
            w.simulate_next_frame(cx);
        })
        .unwrap();
    };
    frame(cx);
    let width = cx.update(|cx| studio.read(cx).preview.compare_width.get());
    assert!(width > 0.);
    cx.update_window(handle, |_, _, cx| {
        studio.update(cx, |u, cx| {
            u.workspace.inspector_open = false;
            cx.notify();
        });
    })
    .unwrap();
    assert!(cx.update(|cx| studio.read(cx).preview.compare_width.get()) > width);
    let before = counts(cx);
    frame(cx);
    let after = counts(cx);
    assert_eq!(after.playback, before.playback + 1);
    assert_eq!(after.siblings, before.siblings);
    frame(cx);
    assert_eq!(counts(cx).playback, after.playback);
    cx.update_window(handle, |_, _, cx| {
        studio.update(cx, |u, cx| {
            u.jobs.selected_job = Some("live".into());
            u.go_workspace(Page::Board, cx);
        })
    })
    .unwrap();
    cx.update_window(handle, |_, w, cx| {
        assert_eq!(
            studio.read(cx).jobs.snapshot.running_job().unwrap().message,
            "step 9/20"
        );
        assert!(studio.read(cx).preview.player.is_none());
        w.render_frame(cx);
        assert!(w.find("reactor-compact-scroll").visible());
        w.remove_window();
    })
    .unwrap();
    drop(studio);
    cx.run_until_parked();
    fs::remove_dir_all(dir).unwrap();
}
