//! Headless regression and CPU frame timings. Executed by scripts/test-ui-performance.py.
mod brush;
mod refresh;

use super::{Mode, ModelFamily, Page, Queue, Request, SetupSection, Studio};
use gpui_kit::{
    AnyWindowHandle, App, AppContext, Bounds, Entity, Point, TestAppContext, Window, WindowBounds,
    WindowOptions, px, size, test::TestWindowExt,
};
use std::{fs, time::Instant};

fn assert_queue_dock_fills(w: &mut Window, cx: &mut App) {
    let width = w.viewport_size().width;
    let row = w.find("queue-row-test-251").bounds();
    assert_eq!(
        row.size.width, width,
        "expanded queue must fill the workspace: {row:?}"
    );
    w.click("queue-collapse", cx);
    let action = w.find("strip-open-jobs").bounds();
    let right = action.origin.x + action.size.width;
    assert!(
        right > width - px(24.) && right <= width,
        "collapsed queue must reach the right edge: {action:?}"
    );
    w.click("queue-expand", cx);
    let row = w.find("queue-row-test-251").bounds();
    assert_eq!(
        row.size.width, width,
        "reopened queue must fill the workspace: {row:?}"
    );
}

fn assert_queue_row_fills(w: &mut Window, id: &'static str) {
    let row = w.find(id).bounds();
    assert_eq!(
        row.size.width,
        w.viewport_size().width,
        "resized queue must fill the workspace: {row:?}"
    );
}

fn close_after_settings_race(
    handle: AnyWindowHandle,
    studio: Entity<Studio>,
    dir: &std::path::Path,
    cx: &mut TestAppContext,
) {
    // Queue several full settings snapshots in one UI turn. Closing the
    // window must not let an older background write win the final rename.
    cx.update_window(handle, |_, _, cx| {
        studio.update(cx, |u, cx| {
            for i in 0..16 {
                u.settings.outputs = dir.join(format!("outputs-{i}"));
                u.persist_settings(cx);
            }
        });
    })
    .unwrap();
    cx.update_window(handle, |_, w, _| w.remove_window())
        .unwrap();
    drop(studio);
    cx.run_until_parked();
    let saved = crate::storage::read_json::<crate::model::Settings>(&dir.join("settings.json"))
        .unwrap()
        .unwrap();
    assert_eq!(saved.outputs, dir.join("outputs-15"));
}

#[gpui_kit::test]
fn studio_roundtrip(cx: &mut TestAppContext) {
    let dir = std::env::temp_dir().join(format!("metis-gpui-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let settings =
        serde_json::json!({"engine":"", "models":dir.join("qa-weights"),"outputs":dir.join("out")});
    crate::storage::write_json(&dir, "settings", &settings).unwrap();
    let jobs = (0..252).map(|i| serde_json::json!({
        "settings":settings,"id":format!("test-{i}"),"status":"Done","message":"old",
        "request":{"mode":"TextVideo","prompt":serde_json::json!({"description":format!("旧任务 {i}"), "notes":"山水".repeat(500)}).to_string(),"seed":i,"width":672,"height":384,"steps":37,"frames":73,"fast":false,"references":[]}
    })).collect::<Vec<_>>();
    crate::storage::write_json(&dir, "queue", &jobs).unwrap();
    let (queue, settings, warning) = Queue::open(dir.clone(), &dir).unwrap();
    let (handle, studio) = cx.update(|cx| {
        gpui_kit::init(cx);
        cx.set_reduce_motion(true);
        let bounds = Bounds {
            origin: Point::default(),
            size: size(px(1240.), px(780.)),
        };
        gpui_kit::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            cx,
            |w, cx| cx.new(|cx| Studio::new(queue, settings, dir.clone(), warning, w, cx)),
        )
        .unwrap()
    });
    cx.run_until_parked();
    cx.update_window(handle, |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(studio.read(cx).jobs.snapshot.recent_jobs(0, false).0, 252);
        assert!(w.find("family-select").visible());
        assert!(w.find("mode-select").visible());
        assert_queue_dock_fills(w, cx);
    })
    .unwrap();
    for page in [
        Page::Create,
        Page::Library,
        Page::Jobs,
        Page::Board,
        Page::Preferences,
        Page::Guide,
        Page::Setup,
    ] {
        cx.update_window(handle, |_, _, cx| {
            studio.update(cx, |u, cx| {
                if page.workspace() {
                    u.go_workspace(page, cx);
                } else {
                    u.open_aux(page, cx);
                }
            })
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle, |_, w, cx| {
            w.render_frame(cx);
            assert_eq!(studio.read(cx).workspace.page, page);
            if matches!(page, Page::Create | Page::Jobs | Page::Library) {
                let mut micros = Vec::new();
                for i in 0..55 {
                    let start = Instant::now();
                    w.render_frame(cx);
                    if i >= 5 {
                        micros.push(start.elapsed().as_micros());
                    }
                }
                micros.sort_unstable();
                eprintln!(
                    "ui-frame {page:?} n=50 median_us={} p95_us={}",
                    micros[24], micros[47]
                );
            }
        })
        .unwrap();
    }
    for section in [
        SetupSection::Paths,
        SetupSection::MiniMaxH3,
        SetupSection::LtxVideo,
        SetupSection::Wan22,
        SetupSection::HunyuanVideo,
        SetupSection::Upscale,
    ] {
        cx.update_window(handle, |_, w, cx| {
            studio.update(cx, |u, cx| {
                u.workspace.setup_section = section;
                cx.notify()
            });
            w.render_frame(cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle, |_, w, cx| {
            w.render_frame(cx);
            assert!(studio.read(cx).models.snapshot.view.loaded);
        })
        .unwrap();
    }
    for family in ModelFamily::ALL {
        cx.update_window(handle, |_, w, cx| {
            studio.update(cx, |u, cx| {
                u.go_workspace(Page::Create, cx);
                u.set_family(family, w, cx);
                assert_eq!(u.form.request(cx).unwrap().family, family);
            });
            w.render_frame(cx);
        })
        .unwrap();
        cx.run_until_parked();
    }
    for steps in [1, 2, 4, 6, 8, 12, 16, 20, 37, 200] {
        cx.update_window(handle, |_, w, cx| {
            studio.update(cx, |u, cx| {
                let r = Request {
                    mode: Mode::TextVideo,
                    steps,
                    seed: 9007199254740993,
                    prompt: "历史任务".into(),
                    ..Default::default()
                };
                u.load(&r, w, cx);
                let next = u.form.request(cx).unwrap();
                assert_eq!((next.steps, next.seed), (steps, r.seed));
            })
        })
        .unwrap();
    }
    for (width, height, scale) in [(960., 640., 2.), (1240., 780., 1.), (1600., 900., 1.25)] {
        cx.simulate_window_resize(handle, size(px(width), px(height)));
        cx.simulate_window_scale_factor_change(handle, scale);
        for (page, first, last) in [
            (Page::Create, "queue-row-test-251", "queue-row-test-0"),
            (Page::Library, "work-test-251", "work-test-132"),
            (Page::Jobs, "job-row-test-251", "job-row-test-132"),
        ] {
            cx.update_window(handle, |_, w, cx| {
                studio.update(cx, |u, cx| {
                    if page.workspace() {
                        u.go_workspace(page, cx);
                    } else {
                        u.open_aux(page, cx);
                    }
                    u.jobs
                        .queue_scroll
                        .scroll_to_item(0, gpui_kit::ScrollStrategy::Top);
                    u.jobs
                        .gallery_scroll
                        .scroll_to_item(0, gpui_kit::ScrollStrategy::Top);
                });
                w.render_frame(cx);
                if page == Page::Create {
                    assert_queue_row_fills(w, first);
                }
                assert!(w.find(first).visible());
                assert!(w.try_find(last).is_none());
                w.click(first, cx);
                assert_eq!(
                    studio.read(cx).jobs.selected_job.as_deref(),
                    Some("test-251")
                );
                w.scroll(
                    first,
                    gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.), px(-50000.))),
                    cx,
                );
                w.render_frame(cx);
                assert!(w.find(last).visible());
                assert!(w.try_find(first).is_none());
                w.click(last, cx);
                assert_eq!(
                    studio.read(cx).jobs.selected_job.as_deref(),
                    Some(if page == Page::Create {
                        "test-0"
                    } else {
                        "test-132"
                    })
                );
            })
            .unwrap();
        }
    }
    close_after_settings_race(handle, studio, &dir, cx);
    fs::remove_dir_all(dir).unwrap();
}
