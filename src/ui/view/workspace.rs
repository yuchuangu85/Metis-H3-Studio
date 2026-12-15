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
use gpui_kit::component::searchable_list::{SearchableListDelegate, SearchableListItem};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme, Sizable};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, Bounds, ClickEvent, MouseButton, MouseDownEvent, MouseMoveEvent, Pixels,
};
use std::{cell::Cell, rc::Rc};

mod browser;
mod chrome;
mod gallery;
mod inspector;
mod jobs;
mod preview;
mod queue;
mod storyboard;

const BROWSER_WIDTH: f32 = 228.;
const BROWSER_COMPACT_WIDTH: f32 = 196.;
const INSPECTOR_WIDTH: f32 = 332.;
const INSPECTOR_COMPACT_WIDTH: f32 = 300.;
const QUEUE_HEIGHT: f32 = 176.;
const QUEUE_STRIP_HEIGHT: f32 = 28.;
const TOOLBAR_HEIGHT: f32 = 40.;
const BOARD_HEIGHT: f32 = 220.;
const GALLERY_GAP: f32 = 12.;
const GALLERY_TARGET_WIDTH: f32 = 260.;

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

fn gcd(mut a: u32, mut b: u32) -> u32 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a.max(1)
}

fn aspect_ratio_label(width: u32, height: u32) -> String {
    if width == 0 || height == 0 {
        return "—".into();
    }
    let ratio = width as f64 / height as f64;
    const COMMON: &[(u32, u32)] = &[
        (16, 9),
        (9, 16),
        (21, 9),
        (9, 21),
        (4, 3),
        (3, 4),
        (3, 2),
        (2, 3),
        (5, 4),
        (4, 5),
        (1, 1),
    ];
    if let Some((w, h)) = COMMON.iter().find(|(w, h)| {
        let candidate = *w as f64 / *h as f64;
        (ratio - candidate).abs() / candidate < 0.025
    }) {
        return format!("{w}:{h}");
    }
    let divisor = gcd(width, height);
    format!("{}:{}", width / divisor, height / divisor)
}

fn video_timecode(seconds: f64, fps: f64) -> String {
    let seconds = if seconds.is_finite() && seconds > 0.0 {
        seconds
    } else {
        0.0
    };
    let fps = if fps.is_finite() && fps > 0.5 {
        fps.round() as u64
    } else {
        24
    };
    let total = (seconds * fps as f64).round() as u64;
    let frames = total % fps;
    let whole = total / fps;
    let secs = whole % 60;
    let mins = (whole / 60) % 60;
    let hours = whole / 3600;
    format!("{hours:02}:{mins:02}:{secs:02}:{frames:02}")
}

fn video_output(job: &Job) -> Option<PathBuf> {
    if backend::image_output(&job.request) || job.request.mode == Mode::RefModBake {
        None
    } else {
        job.output.clone()
    }
}

fn video_duration_hint(job: &Job) -> f64 {
    if job.request.mode.upscale() {
        return 0.0;
    }
    if let Some(seconds) = job.request.advanced.duration_seconds {
        seconds as f64
    } else if job.request.frames > 0 {
        job.request.frames as f64 / 24.0
    } else {
        0.0
    }
}

fn mode_icon(mode: Mode) -> IconName {
    match mode {
        Mode::Image => IconName::Image,
        Mode::RefModBake | Mode::RefModVideo => IconName::Layers,
        Mode::SeedVR2 | Mode::RelayVSR => IconName::Sparkles,
        _ => IconName::Clapperboard,
    }
}

fn status_color(status: Status, cx: &Context<Studio>) -> Hsla {
    match status {
        Status::Done => cx.theme().success,
        Status::Running => cx.theme().link,
        Status::Queued => cx.theme().muted_foreground,
        Status::Failed => cx.theme().danger,
        Status::Cancelled => cx.theme().muted_foreground,
        Status::Interrupted => cx.theme().warning,
    }
}

fn poster_fit(job: &Job) -> ObjectFit {
    if job.request.width < job.request.height {
        ObjectFit::Contain
    } else {
        ObjectFit::Cover
    }
}

fn title_from_prompt(prompt: &str, mode: Mode) -> String {
    let trimmed = prompt.trim_start();
    if trimmed.starts_with('{') || trimmed.starts_with('[') {
        if let Ok(value) = serde_json::from_str::<serde_json::Value>(trimmed) {
            let description = value
                .get("scenes")
                .and_then(|scenes| scenes.as_array())
                .and_then(|scenes| scenes.first())
                .and_then(|scene| scene.get("description"))
                .and_then(|description| description.as_str())
                .or_else(|| {
                    value
                        .get("description")
                        .and_then(|description| description.as_str())
                });
            if let Some(description) = description
                && let Some(line) = description
                    .lines()
                    .map(str::trim)
                    .find(|line| !line.is_empty())
            {
                return line.chars().take(48).collect();
            }
        }
        return mode.name().to_owned();
    }
    let line = prompt.lines().map(str::trim).find(|line| {
        !line.is_empty()
            && !line.starts_with('{')
            && !line.starts_with('[')
            && !line.starts_with('"')
            && !line.starts_with("```")
    });
    match line {
        Some(line) => {
            let cleaned = line.trim_start_matches('#').trim_start_matches('*').trim();
            if cleaned.is_empty() {
                mode.name().to_owned()
            } else {
                cleaned.chars().take(48).collect()
            }
        }
        None => mode.name().to_owned(),
    }
}

fn job_title(job: &Job) -> String {
    title_from_prompt(&job.request.prompt, job.request.mode)
}

fn duration_label(job: &Job) -> Option<String> {
    let r = &job.request;
    if r.mode == Mode::Image || r.mode.upscale() || r.mode == Mode::RefModBake {
        return None;
    }
    if let Some(seconds) = r.advanced.duration_seconds {
        Some(tr!("ui.seconds", @sec = seconds))
    } else if r.frames > 0 {
        Some(tr!("ui.frames_unit", @n = r.frames))
    } else {
        None
    }
}

fn section_label(cx: &Context<Studio>, text: impl Into<SharedString>, count: Option<usize>) -> Div {
    let theme = cx.theme();
    let mut label = div()
        .flex()
        .items_center()
        .justify_between()
        .px(px(6.))
        .pt(px(8.))
        .pb(px(4.))
        .child(
            div()
                .text_size(px(10.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.muted_foreground)
                .child(text.into()),
        );
    if let Some(count) = count {
        label = label.child(
            div()
                .text_size(px(10.))
                .text_color(theme.muted_foreground)
                .child(count.to_string()),
        );
    }
    label
}

fn icon_button(
    id: impl Into<SharedString>,
    icon: IconName,
    active: bool,
    label: impl Into<SharedString>,
    cx: &Context<Studio>,
    f: impl Fn(&mut Studio, &ClickEvent, &mut Window, &mut Context<Studio>) + 'static,
) -> impl IntoElement {
    let theme = cx.theme();
    let label = label.into();
    let color = if active {
        theme.link
    } else {
        theme.muted_foreground
    };
    div()
        .id(id.into())
        .size(px(26.))
        .rounded(px(4.))
        .flex()
        .items_center()
        .justify_center()
        .flex_shrink_0()
        .cursor_pointer()
        .text_color(color)
        .aria_label(label.clone())
        .tooltip(move |window, cx| Tooltip::new(label.clone()).build(window, cx))
        .when(active, |p| p.bg(theme.link.opacity(0.14)))
        .hover(move |s| s.bg(theme.button_secondary_hover))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(cx.listener(move |u, event, w, cx| f(u, event, w, cx)))
        .child(glyph(icon, 14., color))
}

fn small_icon_button(
    id: impl Into<SharedString>,
    icon: IconName,
    label: impl Into<SharedString>,
    cx: &Context<Studio>,
    f: impl Fn(&mut Studio, &ClickEvent, &mut Window, &mut Context<Studio>) + 'static,
) -> impl IntoElement {
    let theme = cx.theme();
    let label = label.into();
    let color = theme.muted_foreground;
    div()
        .id(id.into())
        .size(px(22.))
        .rounded(px(3.))
        .flex()
        .items_center()
        .justify_center()
        .flex_shrink_0()
        .cursor_pointer()
        .text_color(color)
        .aria_label(label.clone())
        .tooltip(move |window, cx| Tooltip::new(label.clone()).build(window, cx))
        .hover(move |s| s.bg(theme.button_secondary_hover))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(cx.listener(move |u, event, w, cx| f(u, event, w, cx)))
        .child(glyph(icon, 12., color))
}

fn viewer_play_button(
    playing: bool,
    cx: &Context<Studio>,
    f: impl Fn(&mut Studio, &ClickEvent, &mut Window, &mut Context<Studio>) + 'static,
) -> impl IntoElement {
    let theme = cx.theme();
    let label: SharedString = if playing {
        tr!("ui.pause_video").into()
    } else {
        tr!("ui.play_video").into()
    };
    let icon = if playing {
        IconName::Pause
    } else {
        IconName::Play
    };
    div()
        .id("viewer-play")
        .size(px(26.))
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .flex_shrink_0()
        .cursor_pointer()
        .border_1()
        .border_color(theme.border)
        .bg(theme.button_secondary)
        .text_color(theme.foreground)
        .aria_label(label.clone())
        .tooltip(move |window, cx| Tooltip::new(label.clone()).build(window, cx))
        .hover(move |s| s.bg(theme.button_secondary_hover))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(cx.listener(move |u, event, w, cx| f(u, event, w, cx)))
        .child(glyph(icon, 11., theme.foreground))
}

fn transport_icon_button(
    id: impl Into<SharedString>,
    icon: IconName,
    active: bool,
    label: impl Into<SharedString>,
    cx: &Context<Studio>,
    f: impl Fn(&mut Studio, &ClickEvent, &mut Window, &mut Context<Studio>) + 'static,
) -> impl IntoElement {
    let theme = cx.theme();
    let label = label.into();
    let color = if active {
        theme.link
    } else {
        theme.muted_foreground
    };
    div()
        .id(id.into())
        .size(px(24.))
        .rounded(px(4.))
        .flex()
        .items_center()
        .justify_center()
        .flex_shrink_0()
        .cursor_pointer()
        .aria_label(label.clone())
        .tooltip(move |window, cx| Tooltip::new(label.clone()).build(window, cx))
        .when(active, |p| p.bg(theme.link.opacity(0.14)))
        .hover(move |s| s.bg(theme.button_secondary_hover))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(cx.listener(move |u, event, w, cx| f(u, event, w, cx)))
        .child(glyph(icon, 12., color))
}

fn primary_action(
    id: impl Into<SharedString>,
    icon: IconName,
    text: impl Into<SharedString>,
    enabled: bool,
    cx: &Context<Studio>,
    f: impl Fn(&mut Studio, &ClickEvent, &mut Window, &mut Context<Studio>) + 'static,
) -> impl IntoElement {
    let theme = cx.theme();
    let bg = if enabled {
        theme.button_primary
    } else {
        theme.button_secondary
    };
    let fg = if enabled {
        theme.button_primary_foreground
    } else {
        theme.muted_foreground
    };
    let hover = if enabled {
        theme.button_primary_hover
    } else {
        theme.button_secondary_hover
    };
    div()
        .id(id.into())
        .h(px(28.))
        .px(px(10.))
        .flex()
        .items_center()
        .justify_center()
        .gap(px(6.))
        .flex_shrink_0()
        .rounded(px(4.))
        .border_1()
        .border_color(if enabled {
            theme.button_primary
        } else {
            theme.border
        })
        .bg(bg)
        .text_color(fg)
        .text_size(px(11.5))
        .font_weight(FontWeight::SEMIBOLD)
        .opacity(if enabled { 1. } else { 0.65 })
        .when(enabled, |p| p.cursor_pointer())
        .when(enabled, |p| {
            p.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        })
        .when(enabled, |p| {
            p.hover(move |s| s.bg(hover))
                .on_click(cx.listener(move |u, event, w, cx| f(u, event, w, cx)))
        })
        .child(glyph(icon, 13., fg))
        .child(text.into())
}

fn tooltip_slot(cx: &Context<Studio>, text: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(10.))
        .text_color(cx.theme().muted_foreground)
        .child(text.into())
}

fn inspector_head(cx: &Context<Studio>, title: impl Into<SharedString>) -> Div {
    div()
        .h(px(20.))
        .flex()
        .items_center()
        .text_size(px(10.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(cx.theme().muted_foreground)
        .child(title.into())
}

fn inspector_field(
    cx: &Context<Studio>,
    label: impl Into<SharedString>,
    control: impl IntoElement,
) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(4.))
        .min_w_0()
        .child(
            div()
                .text_size(px(10.5))
                .text_color(cx.theme().muted_foreground)
                .child(label.into()),
        )
        .child(control)
}

fn inspector_row(
    cx: &Context<Studio>,
    label: impl Into<SharedString>,
    control: impl IntoElement,
) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(
            div()
                .w(px(70.))
                .flex_shrink_0()
                .text_size(px(11.))
                .text_color(cx.theme().muted_foreground)
                .child(label.into()),
        )
        .child(div().flex_1().min_w_0().child(control))
}

fn inspector_input(f: &Entity<InputState>) -> Input {
    Input::new(f).small().h(px(26.)).text_size(px(11.))
}

fn inspector_select<D>(select: Select<D>, cx: &Context<Studio>) -> Select<D>
where
    D: SearchableListDelegate + 'static,
    <D::Item as SearchableListItem>::Value: PartialEq + Clone,
{
    let theme = cx.theme();
    select
        .appearance(false)
        .small()
        .h(px(26.))
        .text_size(px(11.))
        .font_weight(FontWeight::NORMAL)
        .text_color(theme.foreground)
        .bg(theme.input)
        .border_1()
        .border_color(theme.border)
        .rounded(px(4.))
        .w_full()
}

fn divider(cx: &Context<Studio>) -> Div {
    div()
        .w(px(1.))
        .h(px(18.))
        .bg(cx.theme().border)
        .flex_shrink_0()
}

impl Studio {
    pub(super) fn shell(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let theme = cx.theme();
        let show_notice = !self.notice.is_empty() && !self.is_prompt_notice();
        if self.preview.maximized && matches!(self.workspace.page, Page::Create | Page::Board) {
            return div()
                .size_full()
                .flex()
                .flex_col()
                .bg(theme.background)
                .text_color(theme.foreground)
                .child(self.titlebar(cx))
                .when(show_notice, |p| p.child(self.notice_bar(cx)))
                .child(self.viewer_panel(cx))
                .child(self.status_bar(cx));
        }
        let width: f32 = window.viewport_size().width.into();
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(theme.background)
            .text_color(theme.foreground)
            .child(self.titlebar(cx))
            .child(self.toolbar(width, cx))
            .when(show_notice, |p| p.child(self.notice_bar(cx)))
            .child(self.work_area(width, cx))
            .child(self.status_bar(cx))
    }

    fn work_area(&self, width: f32, cx: &Context<Self>) -> Div {
        if !self.workspace.page.workspace() {
            if matches!(self.workspace.page, Page::Setup | Page::Preferences) {
                return self.settings_view(cx);
            }
            if self.workspace.page == Page::Jobs {
                return self.jobs_page(width, cx);
            }
            if self.workspace.page == Page::Guide {
                return self.guide_view(cx);
            }
            let content = div();
            return div().flex_1().min_h_0().flex().flex_col().child(
                div()
                    .id("aux-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px(px(12.))
                    .pt(px(10.))
                    .pb(px(12.))
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .justify_center()
                            .child(div().w(px(920.)).child(content)),
                    ),
            );
        }

        let browser_open = self.workspace.browser_open;
        let inspector_open = self.workspace.inspector_open;
        let compact = width < 1120.;
        let browser_width = if compact {
            BROWSER_COMPACT_WIDTH
        } else {
            BROWSER_WIDTH
        };
        let inspector_width = if compact {
            INSPECTOR_COMPACT_WIDTH
        } else {
            INSPECTOR_WIDTH
        };
        let center_width = width
            - if browser_open { browser_width } else { 0. }
            - if inspector_open { inspector_width } else { 0. };
        let gallery_selected = (self.workspace.page == Page::Library)
            .then(|| self.gallery_selected_job())
            .flatten();

        let row = div()
            .flex()
            .flex_1()
            .min_h_0()
            .flex()
            .when(browser_open, |p| {
                p.child(self.browser_panel(browser_width, cx))
            })
            .child(match self.workspace.page {
                Page::Board => self.storyboard_center(cx),
                Page::Library => self.gallery_grid(gallery_selected.as_ref(), center_width, cx),
                _ => self.viewer_panel(cx),
            })
            .when(inspector_open, |p| {
                p.child(match self.workspace.page {
                    Page::Library => {
                        self.job_side_panel(gallery_selected.as_ref(), true, inspector_width, cx)
                    }
                    _ => self.inspector_panel(inspector_width, cx),
                })
            });

        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(row)
            .child(if self.workspace.queue_open {
                self.queue_dock(cx)
            } else {
                self.queue_strip(cx)
            })
    }
}

#[cfg(test)]
mod layout_tests {
    use super::{
        GALLERY_GAP, GALLERY_TARGET_WIDTH, aspect_ratio_label, gallery_columns, video_timecode,
    };

    #[test]
    fn gallery_columns_follow_the_panel_width() {
        let four = GALLERY_TARGET_WIDTH * 4. + GALLERY_GAP * 3.;
        assert_eq!(gallery_columns(four - 1.), 3);
        assert_eq!(gallery_columns(four), 4);
        assert_eq!(gallery_columns(120.), 1);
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
        };
        assert_eq!(super::video_output(&job), job.output);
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
}
