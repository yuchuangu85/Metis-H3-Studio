//! Workspace shell and panels.
//!
//! The workbench is built around a persistent set of panels rather than a
//! sidebar that swaps entire pages. Selection, preview and queue context stay
//! visible while the user moves between Generate, Storyboard and Works.
use super::components::*;
use super::*;
use crate::backend;
use crate::model::Mode;
use crate::queue::{Job, Status};
use gpui_kit::assets::IconName;
use gpui_kit::base::ElementExt;
use gpui_kit::component::scroll::{Scrollbar, ScrollbarMode};
use gpui_kit::component::searchable_list::{SearchableListDelegate, SearchableListItem};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme, Sizable};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, Bounds, ClickEvent, DragMoveEvent, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, Pixels, ScrollHandle,
};
use std::{cell::Cell, rc::Rc};

mod browser;
mod chrome;
mod gallery;
mod inspector;
mod jobs;
mod panels;
pub(in crate::ui) use panels::Panels;
mod presentation;
mod preview;
mod prompt_editor;
mod queue;
mod storyboard;
mod widgets;

use presentation::*;
use widgets::*;

const BROWSER_WIDTH: f32 = 228.;
const BROWSER_COMPACT_WIDTH: f32 = 196.;
const BROWSER_MIN_WIDTH: f32 = 160.;
const BROWSER_MAX_WIDTH: f32 = 560.;
const INSPECTOR_WIDTH: f32 = 332.;
const INSPECTOR_COMPACT_WIDTH: f32 = 300.;
const INSPECTOR_MIN_WIDTH: f32 = 240.;
const INSPECTOR_MAX_WIDTH: f32 = 640.;
const QUEUE_HEIGHT: f32 = 176.;
const QUEUE_MIN_HEIGHT: f32 = 96.;
const QUEUE_STRIP_HEIGHT: f32 = 28.;
const TOOLBAR_HEIGHT: f32 = 40.;
const STATUS_HEIGHT: f32 = 26.;
const BOARD_HEIGHT: f32 = 220.;
const CENTER_MIN_WIDTH: f32 = 320.;
const ROW_MIN_HEIGHT: f32 = 220.;
const RESIZE_HANDLE_SIZE: f32 = 6.;
const GALLERY_GAP: f32 = 12.;
const GALLERY_TARGET_WIDTH: f32 = 260.;

#[derive(Clone, Copy)]
enum PanelResize {
    Browser,
    Inspector,
    Queue,
}

struct ResizeDragGhost;

impl Render for ResizeDragGhost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

/// Keep the side panels inside the viewport while reserving room for the
/// preview. The preferred widths win until the center would drop below its
/// minimum, in which case the panels give up the overflow in proportion to
/// how much they can shed.
fn fit_side_widths(
    total_width: f32,
    browser_open: bool,
    inspector_open: bool,
    browser: f32,
    inspector: f32,
) -> (f32, f32) {
    let available = total_width.max(0.);
    let mut browser = if browser_open {
        browser.clamp(BROWSER_MIN_WIDTH, BROWSER_MAX_WIDTH)
    } else {
        0.
    };
    let mut inspector = if inspector_open {
        inspector.clamp(INSPECTOR_MIN_WIDTH, INSPECTOR_MAX_WIDTH)
    } else {
        0.
    };
    match (browser_open, inspector_open) {
        (true, true) => {
            let limit = (available - CENTER_MIN_WIDTH).max(BROWSER_MIN_WIDTH + INSPECTOR_MIN_WIDTH);
            if browser + inspector > limit {
                let excess = browser + inspector - limit;
                let browser_slack = browser - BROWSER_MIN_WIDTH;
                let inspector_slack = inspector - INSPECTOR_MIN_WIDTH;
                let total_slack = browser_slack + inspector_slack;
                if total_slack > 0. {
                    let shed_browser = (excess * browser_slack / total_slack).min(browser_slack);
                    let shed_inspector = ((excess - shed_browser).min(inspector_slack)).max(0.);
                    browser -= shed_browser;
                    inspector -= shed_inspector;
                }
            }
        }
        (true, false) => {
            browser = browser.min((available - CENTER_MIN_WIDTH).max(BROWSER_MIN_WIDTH));
        }
        (false, true) => {
            inspector = inspector.min((available - CENTER_MIN_WIDTH).max(INSPECTOR_MIN_WIDTH));
        }
        (false, false) => {}
    }
    (browser, inspector)
}

fn clamp_queue_height(height: f32, work_height: Option<f32>) -> f32 {
    let max = work_height
        .map(|height| (height - ROW_MIN_HEIGHT).max(QUEUE_MIN_HEIGHT))
        .unwrap_or(f32::MAX);
    height.clamp(QUEUE_MIN_HEIGHT, max)
}

fn gallery_columns(available: f32) -> u16 {
    (((available + GALLERY_GAP) / (GALLERY_TARGET_WIDTH + GALLERY_GAP)).floor() as u16).max(1)
}

fn header_bg(cx: &Context<Studio>) -> Hsla {
    if cx.theme().mode.is_dark() {
        rgb(0x1b1e21).into()
    } else {
        rgb(0xededeb).into()
    }
}

fn viewer_bg(cx: &Context<Studio>) -> Hsla {
    if cx.theme().mode.is_dark() {
        rgb(0x090a0b).into()
    } else {
        rgb(0xe9ebe7).into()
    }
}

fn viewer_controls_bg(cx: &Context<Studio>) -> Hsla {
    if cx.theme().mode.is_dark() {
        rgb(0x111315).into()
    } else {
        rgb(0xe4e6e1).into()
    }
}

fn resize_handle(
    id: &'static str,
    target: PanelResize,
    vertical: bool,
    offset: f32,
    from_end: bool,
) -> impl IntoElement {
    let half = RESIZE_HANDLE_SIZE / 2.;
    div()
        .id(id)
        .absolute()
        .map(|bar| {
            if vertical {
                let bar = bar
                    .top_0()
                    .w(px(RESIZE_HANDLE_SIZE))
                    .h_full()
                    .cursor_col_resize();
                if from_end {
                    bar.right(px(offset - half))
                } else {
                    bar.left(px(offset - half))
                }
            } else {
                let bar = bar
                    .left_0()
                    .h(px(RESIZE_HANDLE_SIZE))
                    .w_full()
                    .cursor_row_resize();
                if from_end {
                    bar.bottom(px(offset - half))
                } else {
                    bar.top(px(offset - half))
                }
            }
        })
        .on_drag(target, |_, _, _, cx| {
            cx.stop_propagation();
            cx.new(|_| ResizeDragGhost)
        })
}

fn thin_scrollbar(id: &'static str, handle: &ScrollHandle) -> Div {
    div().absolute().inset_0().child(
        Scrollbar::vertical(handle)
            .id(id)
            .mode(ScrollbarMode::Always)
            .viewport_from_layout()
            .styles(thin_scrollbar_styles),
    )
}

impl Studio {
    pub(super) fn shell(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let theme = cx.theme();
        let maximized =
            self.preview.maximized && matches!(self.workspace.page, Page::Create | Page::Board);
        let width: f32 = window.viewport_size().width.into();
        div()
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .bg(theme.background)
            .text_color(theme.foreground)
            .child(
                self.panels.title.clone().cached(
                    StyleRefinement::default()
                        .w_full()
                        .h(gpui_kit::component::TITLE_BAR_HEIGHT)
                        .flex_shrink_0(),
                ),
            )
            .when(
                !maximized && !matches!(self.workspace.page, Page::Setup | Page::Preferences),
                |p| {
                    p.child(panels::cached(
                        &self.panels.toolbar,
                        width,
                        StyleRefinement::default().w_full().h(px(TOOLBAR_HEIGHT)),
                        cx,
                    ))
                },
            )
            .child(if maximized {
                self.viewer_panel(width, cx).into_any_element()
            } else {
                self.work_area(width, cx)
            })
            .child(panels::strip(&self.panels.status, STATUS_HEIGHT, cx))
            .when(self.notifications.open, |p| {
                p.child(self.notification_overlay(cx))
            })
            .when(self.prompt_editor.open, |p| {
                p.child(self.prompt_editor_overlay(width, cx))
            })
    }

    fn work_area(&self, width: f32, cx: &Context<Self>) -> AnyElement {
        match self.workspace.page {
            Page::Setup | Page::Preferences => return self.settings_view(cx).into_any_element(),
            Page::Jobs => return self.jobs_page(width, cx).into_any_element(),
            Page::Guide => return self.guide_view(cx).into_any_element(),
            Page::Create | Page::Board | Page::Library => {}
        }
        let row = self.workspace_panels(width, cx);
        let queue_height = clamp_queue_height(
            self.workspace.queue_height.unwrap_or(QUEUE_HEIGHT),
            self.workspace
                .layout_bounds
                .get()
                .map(|bounds| f32::from(bounds.size.height)),
        );
        let mut area = div()
            .id("workspace-work-area")
            .relative()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .on_prepaint({
                let bounds = self.workspace.layout_bounds.clone();
                move |layout, _, _| bounds.set(Some(layout))
            })
            .on_drag_move::<PanelResize>(cx.listener(
                |u, event: &DragMoveEvent<PanelResize>, _, cx| {
                    let Some(target) = event.dragged_item().downcast_ref::<PanelResize>().copied()
                    else {
                        return;
                    };
                    let x = f32::from(event.event.position.x);
                    let y = f32::from(event.event.position.y);
                    u.resize_panel_to(target, x, y, cx);
                },
            ))
            .child(row);
        area = if self.workspace.queue_open {
            area.child(panels::strip(&self.panels.dock, queue_height, cx))
                .child(resize_handle(
                    "resize-queue",
                    PanelResize::Queue,
                    false,
                    queue_height,
                    true,
                ))
        } else {
            area.child(panels::strip(&self.panels.dock, QUEUE_STRIP_HEIGHT, cx))
        };
        area.into_any_element()
    }

    fn workspace_panels(&self, width: f32, cx: &Context<Self>) -> Div {
        let browser_open = self.workspace.browser_open;
        let inspector_open = self.workspace.inspector_open;
        let compact = width < 1120.;
        let default_browser_width = if compact {
            BROWSER_COMPACT_WIDTH
        } else {
            BROWSER_WIDTH
        };
        let default_inspector_width = if compact {
            INSPECTOR_COMPACT_WIDTH
        } else {
            INSPECTOR_WIDTH
        };
        let (browser_width, inspector_width) = fit_side_widths(
            width,
            browser_open,
            inspector_open,
            self.workspace
                .browser_width
                .unwrap_or(default_browser_width),
            self.workspace
                .inspector_width
                .unwrap_or(default_inspector_width),
        );
        let center_width = (width
            - if browser_open { browser_width } else { 0. }
            - if inspector_open { inspector_width } else { 0. })
        .max(0.);
        let gallery_selected = (self.workspace.page == Page::Library)
            .then(|| self.gallery_selected_job())
            .flatten();
        let mut row = div().relative().flex().flex_1().min_h_0().flex();
        if browser_open {
            row = row.child(panels::side(&self.panels.browser, browser_width, cx));
        }
        row = row.child(match self.workspace.page {
            Page::Board => self.storyboard_center(center_width, cx),
            Page::Library => self.gallery_grid(gallery_selected, center_width, cx),
            _ => self.viewer_panel(center_width, cx),
        });
        if inspector_open {
            row = row.child(match self.workspace.page {
                Page::Library => self
                    .job_side_panel(gallery_selected, true, inspector_width, cx)
                    .into_any_element(),
                _ => panels::side(&self.panels.inspector, inspector_width, cx),
            });
        }
        if browser_open {
            row = row.child(resize_handle(
                "resize-browser",
                PanelResize::Browser,
                true,
                browser_width,
                false,
            ));
        }
        if inspector_open {
            row = row.child(resize_handle(
                "resize-inspector",
                PanelResize::Inspector,
                true,
                inspector_width,
                true,
            ));
        }
        row
    }

    fn resize_panel_to(&mut self, target: PanelResize, x: f32, y: f32, cx: &mut Context<Self>) {
        let Some(bounds) = self.workspace.layout_bounds.get() else {
            return;
        };
        let left = f32::from(bounds.origin.x);
        let right = f32::from(bounds.origin.x + bounds.size.width);
        let bottom = f32::from(bounds.origin.y + bounds.size.height);
        let total_width = f32::from(bounds.size.width);
        let work_height = f32::from(bounds.size.height);
        let browser_open = self.workspace.browser_open;
        let inspector_open = self.workspace.inspector_open;
        let compact = total_width < 1120.;
        let browser = self.workspace.browser_width.unwrap_or(if compact {
            BROWSER_COMPACT_WIDTH
        } else {
            BROWSER_WIDTH
        });
        let inspector = self.workspace.inspector_width.unwrap_or(if compact {
            INSPECTOR_COMPACT_WIDTH
        } else {
            INSPECTOR_WIDTH
        });
        match target {
            PanelResize::Browser => {
                if !browser_open {
                    return;
                }
                let other = if inspector_open { inspector } else { 0. };
                let max = (total_width - other - CENTER_MIN_WIDTH).max(BROWSER_MIN_WIDTH);
                let width = (x - left).clamp(BROWSER_MIN_WIDTH, BROWSER_MAX_WIDTH.min(max));
                self.workspace.browser_width = Some(width);
            }
            PanelResize::Inspector => {
                if !inspector_open {
                    return;
                }
                let other = if browser_open { browser } else { 0. };
                let max = (total_width - other - CENTER_MIN_WIDTH).max(INSPECTOR_MIN_WIDTH);
                let width = (right - x).clamp(INSPECTOR_MIN_WIDTH, INSPECTOR_MAX_WIDTH.min(max));
                self.workspace.inspector_width = Some(width);
            }
            PanelResize::Queue => {
                if !self.workspace.queue_open {
                    return;
                }
                let max = (work_height - ROW_MIN_HEIGHT).max(QUEUE_MIN_HEIGHT);
                let height = (bottom - y).clamp(QUEUE_MIN_HEIGHT, max);
                self.workspace.queue_height = Some(height);
            }
        }
        cx.notify();
    }
}

#[cfg(test)]
mod layout_tests {
    use super::{
        GALLERY_GAP, GALLERY_TARGET_WIDTH, aspect_ratio_label, clamp_queue_height, fit_side_widths,
        gallery_columns, video_timecode,
    };

    #[test]
    fn gallery_columns_follow_the_panel_width() {
        let four = GALLERY_TARGET_WIDTH * 4. + GALLERY_GAP * 3.;
        assert_eq!(gallery_columns(four - 1.), 3);
        assert_eq!(gallery_columns(four), 4);
        assert_eq!(gallery_columns(120.), 1);
    }

    #[test]
    fn side_panels_keep_room_for_the_preview() {
        assert_eq!(fit_side_widths(1400., true, true, 228., 332.), (228., 332.));
        let (browser, inspector) = fit_side_widths(850., true, true, 228., 332.);
        // 850 - 320 center leaves 530 for both side panels.
        assert!((browser + inspector - 530.).abs() < 0.01);
        assert!(browser >= 160. && inspector >= 240.);
        assert_eq!(fit_side_widths(700., true, true, 228., 332.), (160., 240.));
        assert_eq!(fit_side_widths(900., false, true, 228., 332.), (0., 332.));
        assert_eq!(fit_side_widths(600., false, true, 228., 332.), (0., 280.));
    }

    #[test]
    fn queue_height_reserves_the_work_area() {
        assert_eq!(clamp_queue_height(176., Some(400.)), 176.);
        assert_eq!(clamp_queue_height(250., Some(400.)), 180.);
        assert_eq!(clamp_queue_height(40., Some(400.)), 96.);
        assert_eq!(clamp_queue_height(176., None), 176.);
    }

    #[test]
    fn preview_keeps_video_duration_separate_from_stills_and_upscales() {
        use crate::{
            model::{Mode, Request},
            queue::{Job, Status},
        };
        let mut job = Job {
            id: String::from("fixture"),
            settings: Default::default(),
            request: Request {
                frames: 72,
                ..Request::default()
            }
            .into(),
            status: Status::Done,
            message: String::new(),
            output: Some("clip.mp4".into()),
            elapsed_ms: None,
        };
        assert_eq!(super::video_output(&job), job.output.as_ref());
        assert_eq!(super::video_duration_hint(&job), 3.);
        std::sync::Arc::make_mut(&mut job.request)
            .advanced
            .duration_seconds = Some(5);
        assert_eq!(super::video_duration_hint(&job), 5.);
        std::sync::Arc::make_mut(&mut job.request).mode = Mode::SeedVR2;
        assert_eq!(super::video_duration_hint(&job), 0.);
        for mode in [Mode::Image, Mode::RefModBake] {
            std::sync::Arc::make_mut(&mut job.request).mode = mode;
            assert!(super::video_output(&job).is_none());
        }
    }

    #[test]
    fn still_image_preview_uses_the_full_resolution_output() {
        use crate::{
            model::{Mode, Request},
            queue::{Job, Status},
        };
        let mut job = Job {
            id: String::from("fixture"),
            settings: Default::default(),
            request: Request {
                mode: Mode::Image,
                ..Request::default()
            }
            .into(),
            status: Status::Done,
            message: String::new(),
            output: Some("still.png".into()),
            elapsed_ms: None,
        };
        assert_eq!(super::still_image_output(&job), job.output);
        assert!(super::video_output(&job).is_none());
        std::sync::Arc::make_mut(&mut job.request).mode = Mode::TextVideo;
        assert!(super::still_image_output(&job).is_none());
    }

    #[test]
    fn viewer_meta_uses_recognisable_aspect_ratios() {
        assert_eq!(aspect_ratio_label(854, 480), "16:9");
        assert_eq!(aspect_ratio_label(1280, 720), "16:9");
        assert_eq!(aspect_ratio_label(3840, 2160), "16:9");
        assert_eq!(aspect_ratio_label(2048, 2048), "1:1");
        assert_eq!(aspect_ratio_label(720, 1280), "9:16");
        assert_eq!(aspect_ratio_label(2160, 3840), "9:16");
    }

    #[test]
    fn viewer_timecode_uses_frames_at_the_display_rate() {
        assert_eq!(video_timecode(5.0, 24.0), "00:00:05:00");
        assert_eq!(video_timecode(2.0 + 7.0 / 24.0, 24.0), "00:00:02:07");
        assert_eq!(video_timecode(3661.0, 24.0), "01:01:01:00");
    }

    #[test]
    fn elapsed_label_uses_minutes_and_seconds() {
        use crate::{
            model::Request,
            queue::{Job, Status},
        };
        let mut job = Job {
            id: String::from("fixture"),
            settings: Default::default(),
            request: Request::default().into(),
            status: Status::Done,
            message: String::new(),
            output: None,
            elapsed_ms: None,
        };
        assert_eq!(super::elapsed_label(&job), None);
        job.elapsed_ms = Some(83_999);
        assert_eq!(super::elapsed_label(&job).as_deref(), Some("01:23"));
        job.elapsed_ms = Some(3_600_000);
        assert_eq!(super::elapsed_label(&job).as_deref(), Some("60:00"));
        job.elapsed_ms = None;
        job.message = tr!("queue.completed", "124.1");
        assert_eq!(super::elapsed_label(&job).as_deref(), Some("02:04"));
        job.status = Status::Failed;
        assert_eq!(super::elapsed_label(&job), None);
    }
}
