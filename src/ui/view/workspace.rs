//! Workspace shell and panels.
//!
//! The workbench is built around a persistent set of panels rather than a
//! sidebar that swaps entire pages. Selection, preview and queue context stay
//! visible while the user moves between Generate, Storyboard and Works.
use super::*;
use crate::backend::Mode;
use crate::queue::{Job, Status};
use gpui_kit::assets::IconName;
use gpui_kit::component::searchable_list::{SearchableListDelegate, SearchableListItem};
use gpui_kit::component::{ActiveTheme, Sizable};
use gpui_kit::{
    AnyElement, Bounds, ClickEvent, MouseButton, MouseDownEvent, MouseMoveEvent, Pixels,
};
use std::{cell::Cell, rc::Rc};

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

fn poster(job: &Job) -> Option<PathBuf> {
    let path = job.poster_path();
    path.is_file().then_some(path)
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
        .aria_label(label.into())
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
        .aria_label(label.into())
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
        .aria_label(if playing {
            tr!("ui.pause_video")
        } else {
            tr!("ui.play_video")
        })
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
        .aria_label(label.into())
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
        if self.preview_maximized && matches!(self.page, Page::Create | Page::Board) {
            return div()
                .size_full()
                .flex()
                .flex_col()
                .bg(theme.background)
                .text_color(theme.foreground)
                .child(self.titlebar(cx))
                .when(!self.notice.is_empty(), |p| p.child(self.notice_bar(cx)))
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
            .when(!self.notice.is_empty(), |p| p.child(self.notice_bar(cx)))
            .child(self.work_area(width, cx))
            .child(self.status_bar(cx))
    }

    fn status_bar(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let ready = backend::executable(&self.settings.engine);
        let engine_label = if ready {
            tr!("studio.local")
        } else {
            tr!("ui.check_models")
        };
        let (counts, current) = self
            .queue
            .status_overview(self.selected_job.as_deref(), self.page == Page::Jobs);
        let mut counts_row = row().items_center().gap(px(9.));
        for (status, count) in counts {
            let color = status_color(status, cx);
            counts_row = counts_row.child(
                row()
                    .items_center()
                    .gap(px(4.))
                    .flex_shrink_0()
                    .child(div().size(px(5.)).rounded_full().bg(color))
                    .child(
                        div()
                            .text_size(px(10.))
                            .text_color(theme.muted_foreground)
                            .child(crate::ui::status(status)),
                    )
                    .child(
                        div()
                            .text_size(px(10.))
                            .text_color(theme.foreground)
                            .child(count.to_string()),
                    ),
            );
        }
        let engine_status = div()
            .id("status-engine")
            .h_full()
            .flex()
            .items_center()
            .gap(px(6.))
            .px(px(10.))
            .flex_shrink_0()
            .cursor_pointer()
            .aria_label(tr!("ui.engine_models"))
            .hover(move |s| s.bg(theme.button_secondary_hover))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(|u, _, _, cx| u.open_aux(Page::Setup, cx)))
            .child(div().size(px(6.)).rounded_full().bg(if ready {
                theme.success
            } else {
                theme.warning
            }))
            .child(
                div()
                    .text_size(px(10.5))
                    .text_color(theme.muted_foreground)
                    .child(engine_label),
            );
        let current = row()
            .items_center()
            .gap(px(5.))
            .flex_shrink_0()
            .pr(px(10.))
            .child(
                div()
                    .text_size(px(10.))
                    .text_color(theme.muted_foreground)
                    .child(tr!("ui.current_task")),
            )
            .when_some(current, |p, status| {
                let color = status_color(status, cx);
                p.child(div().size(px(5.)).rounded_full().bg(color)).child(
                    div()
                        .text_size(px(10.))
                        .text_color(color)
                        .child(crate::ui::status(status)),
                )
            })
            .when(current.is_none(), |p| {
                p.child(
                    div()
                        .text_size(px(10.))
                        .text_color(theme.muted_foreground)
                        .child(tr!("common.not_selected")),
                )
            });
        div()
            .h(px(26.))
            .flex_shrink_0()
            .flex()
            .items_center()
            .bg(header_bg(cx))
            .border_t_1()
            .border_color(theme.border)
            .child(engine_status)
            .child(div().w(px(1.)).h(px(12.)).bg(theme.border))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .overflow_hidden()
                    .px(px(10.))
                    .child(counts_row),
            )
            .child(current)
    }

    fn notice_bar(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        div()
            .min_h(px(28.))
            .flex()
            .items_center()
            .px(px(12.))
            .py(px(5.))
            .bg(theme.muted)
            .border_b_1()
            .border_color(theme.border)
            .child(
                div()
                    .text_size(px(11.))
                    .line_clamp(2)
                    .child(self.notice.clone()),
            )
    }

    fn titlebar(&self, cx: &Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        TitleBar::new()
            .bg(theme.title_bar)
            .border_color(theme.title_bar_border)
            .text_color(theme.foreground)
            .pl(px(0.))
            .child(
                div()
                    .grid()
                    .grid_cols(3)
                    .items_center()
                    .w_full()
                    .h_full()
                    .pl(px(80.))
                    .pr(px(8.))
                    .child(
                        row()
                            .gap(px(8.))
                            .child(
                                div()
                                    .size(px(20.))
                                    .rounded(px(4.))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .bg(theme.button_primary)
                                    .child(glyph(
                                        IconName::Film,
                                        12.,
                                        theme.button_primary_foreground,
                                    )),
                            )
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child("Metis H3 Studio"),
                            ),
                    )
                    .child(
                        row()
                            .justify_center()
                            .gap(px(2.))
                            .children(self.workspace_tabs(cx)),
                    )
                    .child(
                        row()
                            .justify_end()
                            .gap(px(4.))
                            .child(icon_button(
                                "top-guide",
                                IconName::CircleQuestionMark,
                                false,
                                tr!("ui.guide"),
                                cx,
                                |u, _, _, cx| u.open_aux(Page::Guide, cx),
                            ))
                            .child(icon_button(
                                "top-preferences",
                                IconName::Settings,
                                false,
                                tr!("ui.settings"),
                                cx,
                                |u, _, _, cx| u.open_aux(Page::Preferences, cx),
                            )),
                    ),
            )
    }

    fn workspace_tabs(&self, cx: &Context<Self>) -> Vec<AnyElement> {
        [
            (
                Page::Create,
                tr!("ui.workspace_generate"),
                IconName::Clapperboard,
            ),
            (
                Page::Board,
                tr!("ui.workspace_storyboard"),
                IconName::Layers,
            ),
            (Page::Library, tr!("ui.workspace_gallery"), IconName::Image),
        ]
        .into_iter()
        .map(|(page, label, icon)| {
            let active = self.page == page;
            let theme = cx.theme();
            let color = if active {
                theme.foreground
            } else {
                theme.muted_foreground
            };
            div()
                .id(format!("workspace-{page:?}"))
                .relative()
                .h_full()
                .flex()
                .items_center()
                .gap(px(5.))
                .px(px(13.))
                .text_size(px(11.5))
                .text_color(color)
                .cursor_pointer()
                .when(active, |p| p.font_weight(FontWeight::SEMIBOLD))
                .hover(move |s| s.text_color(theme.foreground))
                .on_click(cx.listener(move |u, _, _, cx| u.go_workspace(page, cx)))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(glyph(icon, 12., color))
                .child(label)
                .when(active, |p| {
                    p.child(
                        div()
                            .absolute()
                            .bottom(px(0.))
                            .left(px(12.))
                            .right(px(12.))
                            .h(px(2.))
                            .rounded(px(1.))
                            .bg(theme.link),
                    )
                })
                .into_any_element()
        })
        .collect()
    }

    fn toolbar(&self, width: f32, cx: &Context<Self>) -> Div {
        match self.page {
            Page::Create => self.generate_toolbar(width, cx),
            Page::Board => self.storyboard_toolbar(width, cx),
            Page::Library => self.gallery_toolbar(cx),
            _ => self.aux_toolbar(cx),
        }
    }

    fn toolbar_root(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        div()
            .h(px(TOOLBAR_HEIGHT))
            .flex()
            .items_center()
            .gap(px(8.))
            .px(px(10.))
            .bg(header_bg(cx))
            .border_b_1()
            .border_color(theme.border)
    }

    fn generate_toolbar(&self, _width: f32, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        self.toolbar_root(cx)
            .child(
                row()
                    .gap(px(4.))
                    .child(glyph(IconName::Clapperboard, 13., theme.muted_foreground))
                    .child(
                        Select::new(&self.mode_select)
                            .id("mode-select")
                            .appearance(false)
                            .small()
                            .h(px(28.))
                            .text_size(px(12.))
                            .font_weight(FontWeight::NORMAL)
                            .text_color(theme.foreground)
                            .bg(theme.transparent)
                            .border_1()
                            .border_color(theme.border)
                            .rounded(px(4.))
                            .accessibility_label(tr!("ui.mode_label"))
                            .w(px(220.)),
                    ),
            )
            .child(divider(cx))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(px(12.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.foreground)
                    .child(tr!("ui.workbench")),
            )
            .child(badge(cx, tr!("ui.draft")))
            .child(div().flex_1())
            .child(icon_button(
                "toolbar-save",
                IconName::BookmarkPlus,
                false,
                tr!("ui.save_shot"),
                cx,
                |u, _, _, cx| u.save_current_shot(cx),
            ))
            .child(primary_action(
                "submit",
                IconName::Sparkles,
                tr!("ui.submit"),
                !self.submitting,
                cx,
                |u, _, _, cx| u.submit(cx),
            ))
            .child(self.panel_toggles(cx))
    }

    fn storyboard_toolbar(&self, _width: f32, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        self.toolbar_root(cx)
            .child(
                row()
                    .gap(px(7.))
                    .child(glyph(IconName::Layers, 13., theme.muted_foreground)),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tr!("ui.storyboard")),
            )
            .child(badge(cx, self.shots.len().to_string()))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(px(10.5))
                    .text_color(theme.muted_foreground)
                    .child(tr!("ui.storyboard_note")),
            )
            .child(div().flex_1())
            .child(icon_button(
                "board-save",
                IconName::BookmarkPlus,
                false,
                tr!("ui.save_shot"),
                cx,
                |u, _, _, cx| u.save_current_shot(cx),
            ))
            .child(primary_action(
                "board-submit",
                IconName::ListVideo,
                tr!("ui.queue_board"),
                !self.shots.is_empty() && !self.submitting,
                cx,
                |u, _, _, cx| u.submit_board(cx),
            ))
            .child(self.panel_toggles(cx))
    }

    fn gallery_toolbar(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let (count, _) = self.queue.recent_jobs(120, true);
        self.toolbar_root(cx)
            .child(
                row()
                    .gap(px(7.))
                    .child(glyph(IconName::Image, 13., theme.muted_foreground)),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tr!("ui.all_works")),
            )
            .child(badge(cx, count.to_string()))
            .child(div().flex_1())
            .child(tooltip_slot(cx, tr!("ui.gallery_summary")))
            .child(self.panel_toggles(cx))
    }

    fn panel_toggles(&self, cx: &Context<Self>) -> Div {
        row()
            .gap(px(2.))
            .child(divider(cx))
            .child(icon_button(
                "panel-browser",
                IconName::PanelLeft,
                self.browser_open,
                tr!("ui.panel_browser"),
                cx,
                |u, _, _, cx| {
                    u.browser_open = !u.browser_open;
                    cx.notify();
                },
            ))
            .child(icon_button(
                "panel-inspector",
                IconName::SlidersHorizontal,
                self.inspector_open,
                tr!("ui.panel_inspector"),
                cx,
                |u, _, _, cx| {
                    u.inspector_open = !u.inspector_open;
                    cx.notify();
                },
            ))
            .child(icon_button(
                "panel-queue",
                IconName::ListVideo,
                self.queue_open,
                tr!("ui.panel_queue"),
                cx,
                |u, _, _, cx| {
                    u.queue_open = !u.queue_open;
                    cx.notify();
                },
            ))
    }

    fn aux_toolbar(&self, cx: &Context<Self>) -> Div {
        self.toolbar_root(cx)
            .child(icon_button(
                "aux-back",
                IconName::ArrowLeft,
                false,
                tr!("ui.back"),
                cx,
                |u, _, _, cx| u.back_to_workspace(cx),
            ))
            .child(divider(cx))
            .child(
                div()
                    .text_size(px(12.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.page_title()),
            )
            .child(div().flex_1())
    }

    fn work_area(&self, width: f32, cx: &Context<Self>) -> Div {
        if !self.page.workspace() {
            if self.page == Page::Jobs {
                return self.jobs_page(width, cx);
            }
            let content = match self.page {
                Page::Setup => self.setup(cx),
                Page::Guide => self.guide(cx),
                Page::Preferences => self.preferences(cx),
                _ => div(),
            };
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

        let browser_open = self.browser_open;
        let inspector_open = self.inspector_open;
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
        let gallery_selected = (self.page == Page::Library)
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
            .child(match self.page {
                Page::Board => self.storyboard_center(cx),
                Page::Library => self.gallery_grid(gallery_selected.as_ref(), center_width, cx),
                _ => self.viewer_panel(cx),
            })
            .when(inspector_open, |p| {
                p.child(match self.page {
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
            .child(if self.queue_open {
                self.queue_dock(cx)
            } else {
                self.queue_strip(cx)
            })
    }

    fn browser_panel(&self, width: f32, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let (total, recent) = self.queue.recent_browser_jobs(8);
        let mut list = div()
            .id("shot-browser-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px(px(4.))
            .pb(px(6.))
            .child(self.current_workbench_row(cx));

        if !self.shots.is_empty() {
            list = list.child(section_label(
                cx,
                tr!("ui.board_shots"),
                Some(self.shots.len()),
            ));
            for (i, shot) in self.shots.iter().enumerate() {
                let title = title_from_prompt(&shot.prompt, shot.mode);
                let spec = tr!("ui.job_specs", shot.width, shot.height, shot.steps);
                let request = shot.clone();
                list = list.child(
                    self.browser_row(
                        format!("browser-shot-{i}"),
                        false,
                        cx,
                        move |u, _, w, cx| u.load(&request, w, cx),
                    )
                    .child(
                        div()
                            .w(px(54.))
                            .h(px(31.))
                            .flex_shrink_0()
                            .overflow_hidden()
                            .rounded(px(2.))
                            .bg(theme.muted)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(glyph(mode_icon(shot.mode), 15., theme.muted_foreground)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(theme.foreground)
                                    .truncate()
                                    .child(format!("{:02} · {}", i + 1, title)),
                            )
                            .child(
                                div()
                                    .text_size(px(10.))
                                    .text_color(theme.muted_foreground)
                                    .truncate()
                                    .child(spec),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(10.))
                            .text_color(theme.muted_foreground)
                            .child(tr!("ui.load")),
                    ),
                );
            }
        }

        list = list.child(section_label(cx, tr!("ui.recent_results"), Some(total)));
        if recent.is_empty() {
            list = list.child(
                div()
                    .px(px(6.))
                    .py(px(10.))
                    .text_size(px(10.5))
                    .text_color(theme.muted_foreground)
                    .child(tr!("ui.queue_empty_short")),
            );
        }
        for job in &recent {
            let id = job.id.clone();
            let row = self
                .browser_row(
                    format!("browser-job-{}", job.id),
                    self.selected_job.as_deref() == Some(job.id.as_str()),
                    cx,
                    move |u, _, _, cx| {
                        u.selected_job = Some(id.clone());
                        cx.notify();
                    },
                )
                .child(
                    div()
                        .w(px(54.))
                        .h(px(31.))
                        .flex_shrink_0()
                        .overflow_hidden()
                        .rounded(px(2.))
                        .bg(theme.muted)
                        .flex()
                        .items_center()
                        .justify_center()
                        .when_some(poster(job), |p, file| {
                            p.child(img(file).size_full().object_fit(poster_fit(job)))
                        })
                        .when(poster(job).is_none(), |p| {
                            p.child(glyph(
                                mode_icon(job.request.mode),
                                15.,
                                theme.muted_foreground,
                            ))
                        }),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .child(
                            div()
                                .text_size(px(11.))
                                .text_color(theme.foreground)
                                .truncate()
                                .child(job_title(job)),
                        )
                        .child(
                            div()
                                .text_size(px(10.))
                                .text_color(theme.muted_foreground)
                                .truncate()
                                .child(format!(
                                    "{} · {}",
                                    job.request.mode.name(),
                                    Self::job_specs(job)
                                )),
                        ),
                );
            list = list.child(row);
        }

        div()
            .w(px(width))
            .h_full()
            .min_h_0()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .bg(theme.group_box)
            .border_r_1()
            .border_color(theme.border)
            .child(
                div()
                    .h(px(30.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .px(px(10.))
                    .bg(header_bg(cx))
                    .border_b_1()
                    .border_color(theme.border)
                    .child(
                        row()
                            .gap(px(6.))
                            .child(glyph(IconName::PanelLeft, 13., theme.muted_foreground))
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(tr!("ui.shots")),
                            ),
                    ),
            )
            .child(list)
    }

    fn current_workbench_row(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        div()
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(8.))
            .px(px(6.))
            .py(px(6.))
            .rounded(px(4.))
            .bg(theme.link.opacity(0.12))
            .child(
                div()
                    .w(px(54.))
                    .h(px(31.))
                    .flex_shrink_0()
                    .rounded(px(2.))
                    .bg(theme.muted)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(glyph(mode_icon(self.mode), 15., theme.link)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        div()
                            .text_size(px(11.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .truncate()
                            .child(tr!("ui.workbench")),
                    )
                    .child(
                        div()
                            .text_size(px(10.))
                            .text_color(theme.muted_foreground)
                            .truncate()
                            .child(format!("{} · {}", self.mode.name(), tr!("ui.draft"))),
                    ),
            )
    }

    fn browser_row(
        &self,
        id: impl Into<SharedString>,
        selected: bool,
        cx: &Context<Self>,
        f: impl Fn(&mut Studio, &ClickEvent, &mut Window, &mut Context<Studio>) + 'static,
    ) -> Stateful<Div> {
        let theme = cx.theme();
        div()
            .id(id.into())
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(8.))
            .px(px(6.))
            .py(px(6.))
            .rounded(px(4.))
            .cursor_pointer()
            .when(selected, |p| p.bg(theme.link.opacity(0.14)))
            .hover(move |s| s.bg(theme.button_secondary_hover))
            .on_click(cx.listener(move |u, event, w, cx| f(u, event, w, cx)))
    }

    fn viewer_meta(&self, job: &Job) -> String {
        let request = &job.request;
        if request.mode.upscale() || request.mode == Mode::RefModBake {
            return Self::job_specs(job);
        }
        let aspect = aspect_ratio_label(request.width, request.height);
        let dimensions = format!("{} × {}", request.width, request.height);
        if backend::image_output(request) {
            format!("{dimensions} · {aspect}")
        } else {
            let fps = if self.preview_video.is_some() {
                self.preview_video_fps
            } else {
                24.0
            };
            format!("{dimensions} · {aspect} · {:.0} fps", fps.max(1.0))
        }
    }

    /// Keep the inline AVPlayer attached to exactly the video shown in the
    /// preview. Frames are pulled while playing; metadata follows the player
    /// so the transport never crosses files.
    pub(super) fn sync_preview_video(&mut self, window: &mut Window) {
        let target = if matches!(self.page, Page::Create | Page::Board) {
            self.preview_job()
                .as_ref()
                .and_then(|job| video_output(job).map(|path| (path, video_duration_hint(job))))
        } else {
            None
        };
        let same_target = match (&target, &self.preview_video_path) {
            (Some((path, _)), Some(current)) => path == current,
            (None, None) => true,
            _ => false,
        };
        if !same_target {
            self.stop_preview_video();
            if let Some((path, hint)) = target {
                self.preview_video_path = Some(path);
                self.preview_video_duration = hint;
                self.preview_video_fps = 24.0;
                self.preview_video_time = 0.0;
            }
        }
        if self.preview_video_path.is_none() {
            return;
        }
        let Some(player) = self.preview_video.as_ref() else {
            return;
        };
        let duration = player.duration();
        if duration.is_finite() && duration > 0.0 {
            self.preview_video_duration = duration;
        }
        let fps = player.fps();
        if fps.is_finite() && fps > 0.0 {
            self.preview_video_fps = fps;
        }
        if player.failed() {
            self.preview_video = None;
            self.preview_video_frame = None;
            self.preview_video_playing = false;
            self.preview_video_time = 0.0;
            self.preview_video_refresh = 0;
            self.notice = tr!("ui.video_failed").into();
            return;
        }
        if player.ended() {
            self.preview_video_playing = false;
            if self.preview_video_duration > 0.0 {
                self.preview_video_time = self.preview_video_duration;
            }
            return;
        }
        if self.preview_video_playing {
            let time = player.time();
            if time.is_finite() {
                self.preview_video_time = time;
            }
            if let Some(frame) = player.next_frame() {
                self.preview_video_frame = Some(frame);
            }
            window.request_animation_frame();
        } else if self.preview_video_refresh > 0 {
            let target = self.preview_video_time;
            if let Some(frame) = player.frame_at(target) {
                self.preview_video_frame = Some(frame);
                self.preview_video_refresh = 0;
            } else {
                self.preview_video_refresh -= 1;
                if self.preview_video_refresh > 0 {
                    window.request_animation_frame();
                }
            }
        }
    }

    pub(crate) fn stop_preview_video(&mut self) {
        self.preview_video = None;
        self.preview_video_path = None;
        self.preview_video_frame = None;
        self.preview_video_playing = false;
        self.preview_video_time = 0.0;
        self.preview_video_duration = 0.0;
        self.preview_video_fps = 24.0;
        self.preview_video_refresh = 0;
        self.preview_maximized = false;
    }

    fn ensure_preview_player(&mut self) -> bool {
        if self.preview_video.is_some() {
            return true;
        }
        let Some(path) = self.preview_video_path.clone() else {
            return false;
        };
        let Some(player) = crate::video::Player::open(&path) else {
            self.notice = tr!("ui.video_failed").into();
            return false;
        };
        player.set_muted(self.preview_video_muted);
        let duration = player.duration();
        if duration.is_finite() && duration > 0.0 {
            self.preview_video_duration = duration;
        }
        let fps = player.fps();
        if fps.is_finite() && fps > 0.0 {
            self.preview_video_fps = fps;
        }
        self.preview_video = Some(player);
        true
    }

    fn toggle_preview_video(&mut self, cx: &mut Context<Self>) {
        if !self.ensure_preview_player() {
            cx.notify();
            return;
        }
        if self.preview_video_playing {
            if let Some(player) = self.preview_video.as_ref() {
                let time = player.time();
                if time.is_finite() {
                    self.preview_video_time = time;
                }
                player.pause();
            }
            self.preview_video_playing = false;
        } else if let Some(player) = self.preview_video.as_ref() {
            if player.ended() {
                player.seek(0.0);
                self.preview_video_time = 0.0;
                self.preview_video_frame = None;
                self.preview_video_refresh = 0;
            }
            player.play();
            self.preview_video_playing = true;
        }
        cx.notify();
    }

    fn preview_seek_fraction(&mut self, fraction: f32, cx: &mut Context<Self>) {
        if !self.ensure_preview_player() {
            cx.notify();
            return;
        }
        let duration = if self.preview_video_duration > 0.0 {
            self.preview_video_duration
        } else {
            self.preview_video
                .as_ref()
                .map_or(0.0, |player| player.duration())
        };
        if duration <= 0.0 {
            self.preview_video_refresh = 16;
            cx.notify();
            return;
        }
        let target = (fraction.clamp(0.0, 1.0) as f64) * duration;
        if let Some(player) = self.preview_video.as_ref() {
            player.seek(target);
        }
        self.preview_video_time = target;
        if !self.preview_video_playing {
            self.preview_video_refresh = 24;
        }
        cx.notify();
    }

    fn preview_step_frame(&mut self, direction: i32, cx: &mut Context<Self>) {
        if !self.ensure_preview_player() {
            cx.notify();
            return;
        }
        let fps = if self.preview_video_fps > 0.5 {
            self.preview_video_fps
        } else {
            24.0
        };
        if self.preview_video_playing
            && let Some(player) = self.preview_video.as_ref()
        {
            player.pause();
        }
        self.preview_video_playing = false;
        let mut target = self.preview_video_time + direction as f64 / fps;
        if self.preview_video_duration > 0.0 {
            target = target.clamp(0.0, self.preview_video_duration);
        } else {
            target = target.max(0.0);
        }
        if let Some(player) = self.preview_video.as_ref() {
            player.seek(target);
        }
        self.preview_video_time = target;
        self.preview_video_refresh = 24;
        cx.notify();
    }

    fn toggle_preview_mute(&mut self, cx: &mut Context<Self>) {
        self.preview_video_muted = !self.preview_video_muted;
        if let Some(player) = self.preview_video.as_ref() {
            player.set_muted(self.preview_video_muted);
        }
        cx.notify();
    }

    fn toggle_preview_maximized(&mut self, cx: &mut Context<Self>) {
        if self.preview_video_path.is_none() {
            return;
        }
        self.preview_maximized = !self.preview_maximized;
        cx.notify();
    }

    fn viewer_scrub(&self, fraction: f32, cx: &Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let bounds: Rc<Cell<Option<Bounds<Pixels>>>> = Rc::new(Cell::new(None));
        let down = bounds.clone();
        let moving = bounds.clone();
        let remember = bounds.clone();
        div()
            .id("viewer-scrub")
            .relative()
            .h(px(14.))
            .w_full()
            .cursor_pointer()
            .aria_label(tr!("ui.playback_position"))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |u, event: &MouseDownEvent, _, cx| {
                    if let Some(bounds) = down.get() {
                        let width = f32::from(bounds.size.width);
                        if width > 0.0 {
                            let fraction = (f32::from(event.position.x - bounds.origin.x) / width)
                                .clamp(0., 1.);
                            u.preview_seek_fraction(fraction, cx);
                        }
                    }
                }),
            )
            .on_mouse_move(cx.listener(move |u, event: &MouseMoveEvent, _, cx| {
                if !event.dragging() {
                    return;
                }
                if let Some(bounds) = moving.get() {
                    let width = f32::from(bounds.size.width);
                    if width > 0.0 {
                        let fraction =
                            (f32::from(event.position.x - bounds.origin.x) / width).clamp(0., 1.);
                        u.preview_seek_fraction(fraction, cx);
                    }
                }
            }))
            .child(
                div()
                    .absolute()
                    .top(px(5.))
                    .left_0()
                    .right_0()
                    .h(px(4.))
                    .flex()
                    .justify_between()
                    .children(
                        (0..16)
                            .map(|_| div().w(px(1.)).h_full().bg(theme.foreground.opacity(0.16))),
                    ),
            )
            .child(
                div()
                    .absolute()
                    .top(px(6.))
                    .left_0()
                    .right_0()
                    .h(px(2.))
                    .rounded(px(1.))
                    .bg(theme.border),
            )
            .child(
                div()
                    .absolute()
                    .top(px(6.))
                    .left_0()
                    .h(px(2.))
                    .rounded(px(1.))
                    .w(relative(fraction))
                    .bg(theme.link.opacity(0.86)),
            )
            .child(
                div()
                    .absolute()
                    .top(px(2.))
                    .left(relative(fraction))
                    .w(px(1.))
                    .h(px(10.))
                    .bg(theme.link_active),
            )
            .child(
                canvas(
                    move |bounds, _, _| remember.set(Some(bounds)),
                    |_, _, _, _| {},
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            )
    }

    fn viewer_controls(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let duration = self.preview_video_duration.max(0.0);
        let fps = if self.preview_video_fps > 0.5 {
            self.preview_video_fps
        } else {
            24.0
        };
        let time = if self.preview_video_time.is_finite() {
            self.preview_video_time.max(0.0)
        } else {
            0.0
        };
        let time = if duration > 0.0 {
            time.min(duration)
        } else {
            time
        };
        let fraction = if duration > 0.0 {
            (time / duration).clamp(0.0, 1.0) as f32
        } else {
            0.0
        };
        let timecode = div()
            .flex()
            .items_center()
            .gap(px(6.))
            .font_family(theme.mono_font_family.clone())
            .text_size(px(10.5))
            .child(
                div()
                    .text_color(theme.button_secondary_foreground)
                    .child(video_timecode(time, fps)),
            )
            .child(div().text_color(theme.muted_foreground).child("/"))
            .child(
                div()
                    .text_color(theme.muted_foreground)
                    .child(video_timecode(duration, fps)),
            );
        let transport = div()
            .h(px(32.))
            .flex()
            .items_center()
            .gap(px(8.))
            .px(px(12.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .child(timecode),
            )
            .child(
                row()
                    .items_center()
                    .gap(px(5.))
                    .child(transport_icon_button(
                        "viewer-previous-frame",
                        IconName::SkipBack,
                        false,
                        tr!("ui.previous_frame"),
                        cx,
                        |u, _, _, cx| u.preview_step_frame(-1, cx),
                    ))
                    .child(viewer_play_button(
                        self.preview_video_playing,
                        cx,
                        |u, _, _, cx| u.toggle_preview_video(cx),
                    ))
                    .child(transport_icon_button(
                        "viewer-next-frame",
                        IconName::SkipForward,
                        false,
                        tr!("ui.next_frame"),
                        cx,
                        |u, _, _, cx| u.preview_step_frame(1, cx),
                    )),
            )
            .child(
                row()
                    .flex_1()
                    .min_w_0()
                    .justify_end()
                    .gap(px(1.))
                    .child(transport_icon_button(
                        "viewer-volume",
                        if self.preview_video_muted {
                            IconName::VolumeX
                        } else {
                            IconName::Volume
                        },
                        self.preview_video_muted,
                        if self.preview_video_muted {
                            tr!("ui.unmute")
                        } else {
                            tr!("ui.mute")
                        },
                        cx,
                        |u, _, _, cx| u.toggle_preview_mute(cx),
                    ))
                    .child(transport_icon_button(
                        "viewer-maximize",
                        if self.preview_maximized {
                            IconName::Minimize
                        } else {
                            IconName::Maximize
                        },
                        self.preview_maximized,
                        if self.preview_maximized {
                            tr!("ui.restore_preview")
                        } else {
                            tr!("ui.maximize_preview")
                        },
                        cx,
                        |u, _, _, cx| u.toggle_preview_maximized(cx),
                    )),
            );
        div()
            .h(px(50.))
            .flex_shrink_0()
            .flex()
            .flex_col()
            .justify_center()
            .bg(viewer_controls_bg(cx))
            .border_t_1()
            .border_color(theme.border)
            .child(
                div()
                    .mx(px(12.))
                    .w_full()
                    .child(self.viewer_scrub(fraction, cx)),
            )
            .child(transport)
    }

    fn viewer_panel(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let job = self.preview_job();
        let video_path = job.as_ref().and_then(video_output);
        let video_current = video_path
            .as_ref()
            .is_some_and(|path| self.preview_video_path.as_deref() == Some(path.as_path()));
        let meta = job
            .as_ref()
            .map(|job| self.viewer_meta(job))
            .unwrap_or_else(|| tr!("ui.no_preview").to_owned());
        let mut stage = div()
            .flex_1()
            .min_h_0()
            .flex()
            .items_center()
            .justify_center()
            .px(px(14.))
            .py(px(10.))
            .bg(viewer_bg(cx));

        if let Some(job) = &job {
            let mut visual = div()
                .relative()
                .size_full()
                .flex()
                .items_center()
                .justify_center();
            if video_current && let Some(frame) = self.preview_video_frame.clone() {
                visual = visual.child(surface(frame).size_full().object_fit(ObjectFit::Contain));
            } else if let Some(file) = poster(job) {
                visual = visual.child(img(file).size_full().object_fit(ObjectFit::Contain));
            } else {
                visual = visual.child(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(7.))
                        .child(glyph(
                            mode_icon(job.request.mode),
                            28.,
                            theme.muted_foreground,
                        ))
                        .child(
                            div()
                                .text_size(px(11.))
                                .text_color(theme.muted_foreground)
                                .child(tr!("ui.viewer_empty")),
                        ),
                );
            }
            stage = stage.child(visual);
        } else {
            stage = stage.child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(7.))
                    .child(glyph(IconName::ImageOff, 28., theme.muted_foreground))
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(theme.muted_foreground)
                            .child(tr!("ui.viewer_empty")),
                    ),
            );
        }

        let open = job.as_ref().and_then(|job| {
            job.output.as_ref().map(|output| {
                (
                    output.clone(),
                    backend::image_output(&job.request),
                    job.request.mode != Mode::RefModBake,
                )
            })
        });

        let mut head = row()
            .h(px(30.))
            .items_stretch()
            .bg(header_bg(cx))
            .border_b_1()
            .border_color(theme.border)
            .pr(px(6.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .px(px(11.))
                    .border_b_2()
                    .border_color(theme.link)
                    .child(
                        div()
                            .text_size(px(11.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(tr!("ui.preview")),
                    ),
            )
            .child(div().flex_1())
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(7.))
                    .text_size(px(10.5))
                    .text_color(theme.muted_foreground)
                    .child(meta),
            );
        if let Some((output, image, true)) = open {
            head = head.child(icon_button(
                "viewer-open",
                IconName::ExternalLink,
                false,
                if image {
                    tr!("ui.view_image")
                } else {
                    tr!("ui.open_in_player")
                },
                cx,
                move |u, _, _, cx| u.open(&output, image, cx),
            ));
        }

        let mut viewer = div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(head)
            .child(stage);
        if video_current {
            viewer = viewer.child(self.viewer_controls(cx));
        }
        viewer
    }

    fn inspector_panel(&self, width: f32, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        div()
            .w(px(width))
            .h_full()
            .min_h_0()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .bg(theme.group_box)
            .border_l_1()
            .border_color(theme.border)
            .child(
                div()
                    .h(px(30.))
                    .flex()
                    .items_stretch()
                    .bg(header_bg(cx))
                    .border_b_1()
                    .border_color(theme.border)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .px(px(11.))
                            .border_b_2()
                            .border_color(theme.link)
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(tr!("ui.properties")),
                            ),
                    ),
            )
            .child(
                div()
                    .id("inspector-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(self.inspector_body(cx)),
            )
            .child(self.inspector_footer(cx))
    }

    fn inspector_body(&self, cx: &Context<Self>) -> Div {
        let mut body = div().flex().flex_col();
        if !(self.mode.upscale() || self.mode == Mode::RefModBake) {
            body = body.child(self.inspector_prompt(cx));
        }
        if self.mode != Mode::TextVideo {
            body = body.child(self.inspector_inputs(cx));
        }
        if self.show_generation_section() {
            body = body.child(self.inspector_generation(cx));
        }
        if !(self.mode.upscale() || self.mode == Mode::RefModBake) {
            body = body.child(self.inspector_canvas(cx));
        }
        if self.show_advanced_section() {
            body = body.child(self.inspector_advanced(cx));
        }
        body
    }

    fn inspector_prompt(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        div()
            .flex()
            .flex_col()
            .gap(px(5.))
            .px(px(12.))
            .py(px(9.))
            .border_b_1()
            .border_color(theme.border)
            .on_drop(cx.listener(|u, drag: &ExternalPaths, _, cx| u.drop_media(drag.paths(), cx)))
            .child(inspector_head(cx, tr!("ui.prompt_label")))
            .child(Textarea::new(&self.prompt).h(px(84.)).text_size(px(11.5)))
            .child(
                div()
                    .flex()
                    .items_center()
                    .text_size(px(10.))
                    .text_color(theme.muted_foreground)
                    .child(self.mode.name()),
            )
    }

    fn inspector_inputs(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let mut content = div().flex().flex_col().gap(px(6.));
        content = content.child(label(cx, tr!("studio.input_hint")));
        content = self.source_controls(content, cx);
        content = self.refmod_controls(content, cx);
        content = self.repaint_controls(content, cx);
        content = self.longclip_controls(content, cx);
        content = self.viggle_controls(content, cx);
        content = self.reference_controls(content, cx);
        div()
            .flex()
            .flex_col()
            .gap(px(5.))
            .px(px(12.))
            .py(px(9.))
            .border_b_1()
            .border_color(theme.border)
            .on_drop(cx.listener(|u, drag: &ExternalPaths, _, cx| u.drop_media(drag.paths(), cx)))
            .child(inspector_head(cx, tr!("studio.input")))
            .child(content)
    }

    fn show_generation_section(&self) -> bool {
        self.sr_mode().is_some()
            || (!self.mode.upscale() && self.mode != Mode::RefModBake)
            || matches!(
                self.mode,
                Mode::TextVideo | Mode::FirstLast | Mode::LongClip
            )
    }

    fn inspector_generation(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let recipe_mode = matches!(
            self.mode,
            Mode::TextVideo | Mode::FirstLast | Mode::LongClip
        );
        let post_mode = !self.mode.upscale() && self.mode != Mode::RefModBake;
        let mut rows = div().flex().flex_col().gap(px(6.));
        if recipe_mode {
            let patch_present = backend::file(&self.settings.models.join(backend::FAST));
            rows = rows.child(inspector_row(
                cx,
                tr!("ui.recipe"),
                inspector_select(Select::new(&self.recipe_select).id("recipe-select"), cx),
            ));
            if self.fast && !patch_present {
                rows = rows.child(
                    div()
                        .pl(px(78.))
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(label(cx, tr!("ui.patch_missing")))
                        .child(btn(
                            "review-fast-patch",
                            tr!("ui.download_details"),
                            false,
                            cx,
                            |u, _, cx| {
                                u.review_download(cx);
                                u.open_aux(Page::Setup, cx);
                            },
                        )),
                );
            }
        }
        if post_mode {
            rows = rows.child(inspector_row(
                cx,
                tr!("ui.post_upscale"),
                inspector_select(Select::new(&self.post_select).id("post-select"), cx),
            ));
        }
        if self.sr_mode().is_some() {
            let mut sr = div().flex().flex_col().gap(px(6.));
            sr = self.sr_device_controls(sr, cx);
            sr = self.sr_params_controls(sr, cx);
            rows = rows.child(sr);
        }
        div()
            .flex()
            .flex_col()
            .gap(px(5.))
            .px(px(12.))
            .py(px(9.))
            .border_b_1()
            .border_color(theme.border)
            .child(inspector_head(cx, tr!("ui.inspector_generate")))
            .child(rows)
    }

    fn inspector_canvas(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let timed = self.mode == Mode::TextVideo && self.workflow.duration_seconds.is_some();
        let selected = self.seconds.read(cx).value().trim().parse::<u32>().ok();
        let custom = self.custom_duration
            || selected.is_some_and(|seconds| !crate::timed::DURATIONS.contains(&seconds));
        let mut fields: Vec<AnyElement> = Vec::new();
        if timed {
            fields.push(
                inspector_field(
                    cx,
                    tr!("ui.duration"),
                    inspector_select(Select::new(&self.duration_select).id("duration-select"), cx),
                )
                .into_any_element(),
            );
            fields.push(
                inspector_field(
                    cx,
                    tr!("ui.landscape_resolution"),
                    inspector_select(
                        Select::new(&self.resolution_select).id("resolution-select"),
                        cx,
                    ),
                )
                .into_any_element(),
            );
            if custom {
                fields.push(
                    inspector_field(cx, tr!("ui.custom_seconds"), inspector_input(&self.seconds))
                        .into_any_element(),
                );
            }
        } else {
            fields.push(
                inspector_field(cx, tr!("ui.width"), inspector_input(&self.width))
                    .into_any_element(),
            );
            fields.push(
                inspector_field(cx, tr!("ui.height"), inspector_input(&self.height))
                    .into_any_element(),
            );
            if !matches!(self.mode, Mode::Image | Mode::LongClip) {
                fields.push(
                    inspector_field(cx, tr!("ui.frames"), inspector_input(&self.frames))
                        .into_any_element(),
                );
            }
        }
        if self.mode != Mode::ViggleSwap {
            if matches!(
                self.mode,
                Mode::TextVideo | Mode::FirstLast | Mode::LongClip
            ) {
                fields.push(
                    inspector_field(
                        cx,
                        tr!("ui.sampling_steps"),
                        inspector_select(Select::new(&self.step_select).id("steps-select"), cx),
                    )
                    .into_any_element(),
                );
            } else {
                fields.push(
                    inspector_field(cx, tr!("ui.sampling_steps"), inspector_input(&self.steps))
                        .into_any_element(),
                );
            }
        }
        fields.push(
            inspector_field(cx, tr!("ui.seed"), inspector_input(&self.seed)).into_any_element(),
        );
        let grid = div()
            .grid()
            .grid_cols(2)
            .gap(px(10.))
            .w_full()
            .children(fields);
        let mut section = div()
            .flex()
            .flex_col()
            .gap(px(5.))
            .px(px(12.))
            .py(px(9.))
            .border_b_1()
            .border_color(theme.border)
            .child(inspector_head(cx, tr!("ui.inspector_canvas")))
            .child(grid);
        if self.mode == Mode::TextVideo && !timed {
            section = section.child(div().pt(px(4.)).child(btn(
                "timed-canvas",
                tr!("ui.preset_grid"),
                false,
                cx,
                |u, w, cx| {
                    u.timed_preset(5, crate::timed::Resolution::default(), w, cx);
                    cx.notify();
                },
            )));
        }
        section
    }

    fn show_advanced_section(&self) -> bool {
        let show_lora = !self.fast
            && self.mode != Mode::ViggleSwap
            && !self.mode.upscale()
            && self.mode != Mode::RefModBake;
        let show_manual = self.mode == Mode::TextVideo && self.workflow.duration_seconds.is_some();
        show_lora || show_manual
    }

    fn inspector_advanced(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let show_lora = !self.fast
            && self.mode != Mode::ViggleSwap
            && !self.mode.upscale()
            && self.mode != Mode::RefModBake;
        let show_manual = self.mode == Mode::TextVideo && self.workflow.duration_seconds.is_some();
        let mut content = div().flex().flex_col().gap(px(6.));
        if show_manual {
            content = content.child(btn(
                "manual-canvas",
                tr!("ui.native_grid"),
                false,
                cx,
                |u, w, cx| {
                    u.manual_canvas(w, cx);
                    cx.notify();
                },
            ));
        }
        if show_lora {
            content = content.child(self.choose_row(
                Slot::Lora,
                tr!("ui.choose_lora"),
                self.lora.as_deref(),
                cx,
            ));
            if self.lora.is_some() {
                content = content.child(btn(
                    "clear-lora",
                    tr!("ui.clear_lora"),
                    false,
                    cx,
                    |u, _, cx| {
                        u.lora = None;
                        cx.notify();
                    },
                ));
            }
        }
        let mut section = div()
            .flex()
            .flex_col()
            .gap(px(5.))
            .px(px(12.))
            .py(px(9.))
            .child(
                div()
                    .id("inspector-advanced")
                    .h(px(24.))
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .cursor_pointer()
                    .hover(move |s| s.bg(theme.button_secondary_hover))
                    .on_click(cx.listener(|u, _, _, cx| {
                        u.advanced = !u.advanced;
                        cx.notify();
                    }))
                    .child(glyph(
                        if self.advanced {
                            IconName::ChevronDown
                        } else {
                            IconName::ChevronRight
                        },
                        12.,
                        theme.muted_foreground,
                    ))
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(theme.button_secondary_foreground)
                            .child(tr!("ui.inspector_advanced")),
                    )
                    .child(div().flex_1())
                    .child(
                        div()
                            .text_size(px(10.))
                            .text_color(theme.muted_foreground)
                            .child(tr!("ui.inspector_advanced_meta")),
                    ),
            );
        if self.advanced {
            section = section.child(content);
        }
        section
    }

    fn inspector_footer(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let width = self.width.read(cx).value();
        let height = self.height.read(cx).value();
        let frames = self.frames.read(cx).value();
        let seconds = self.seconds.read(cx).value();
        let timed = self.mode == Mode::TextVideo && self.workflow.duration_seconds.is_some();
        let spec = if self.mode.upscale() || self.mode == Mode::RefModBake {
            self.mode.name().to_owned()
        } else if self.mode == Mode::Image {
            format!("{width} × {height} · {}", tr!("ui.still"))
        } else if timed {
            format!(
                "{width} × {height} · {} · 24 fps",
                tr!("ui.seconds", @sec = seconds.as_ref())
            )
        } else {
            format!(
                "{width} × {height} · {} · 24 fps",
                tr!("ui.frames_unit", @n = frames.as_ref())
            )
        };
        let steps = if self.mode.upscale() || self.mode == Mode::RefModBake {
            None
        } else if matches!(
            self.mode,
            Mode::TextVideo | Mode::FirstLast | Mode::LongClip
        ) {
            self.step_select
                .read(cx)
                .selected_value()
                .and_then(|value| value.parse::<u32>().ok())
        } else {
            self.steps.read(cx).value().trim().parse::<u32>().ok()
        };
        let mut footer = div()
            .h(px(32.))
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.))
            .px(px(12.))
            .border_t_1()
            .border_color(theme.border)
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(px(10.))
                    .text_color(theme.muted_foreground)
                    .child(spec),
            );
        if let Some(steps) = steps {
            footer = footer.child(
                div()
                    .flex_shrink_0()
                    .text_size(px(10.))
                    .text_color(theme.muted_foreground)
                    .child(tr!("ui.steps_count", @n = steps)),
            );
        }
        footer
    }

    fn preview_job(&self) -> Option<Job> {
        let (_, jobs) = self.queue.recent_jobs(120, false);
        if let Some(id) = &self.selected_job
            && let Some(job) = jobs.iter().find(|job| &job.id == id)
        {
            return Some(job.clone());
        }
        jobs.into_iter().find(|job| job.status == Status::Done)
    }

    fn selected_or_latest_job(&self, jobs: &[Job]) -> Option<Job> {
        if let Some(id) = &self.selected_job
            && let Some(job) = jobs.iter().find(|job| &job.id == id)
        {
            return Some(job.clone());
        }
        jobs.first().cloned()
    }

    fn gallery_selected_job(&self) -> Option<Job> {
        let (_, jobs) = self.queue.recent_jobs(120, true);
        if let Some(id) = &self.selected_job
            && let Some(job) = jobs.iter().find(|job| &job.id == id)
        {
            return Some(job.clone());
        }
        jobs.into_iter().next()
    }

    fn storyboard_center(&self, cx: &Context<Self>) -> Div {
        div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .child(div().flex_1().min_h_0().flex().child(self.viewer_panel(cx)))
            .child(self.storyboard_panel(cx))
    }

    fn storyboard_panel(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let mut strip = div()
            .id("storyboard-strip")
            .flex_1()
            .min_h_0()
            .overflow_x_scroll()
            .flex()
            .items_center()
            .gap(px(10.))
            .p(px(10.));
        if self.shots.is_empty() {
            strip = strip.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .min_w_0()
                    .child(
                        div()
                            .text_size(px(11.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(tr!("studio.board_empty")),
                    )
                    .child(
                        div()
                            .text_size(px(10.5))
                            .text_color(theme.muted_foreground)
                            .child(tr!("studio.board_hint")),
                    ),
            );
        }
        for (i, shot) in self.shots.iter().enumerate() {
            let position = i;
            let load = shot.clone();
            let mut footer = row()
                .h(px(28.))
                .items_center()
                .gap(px(2.))
                .px(px(4.))
                .border_t_1()
                .border_color(theme.border);
            footer = footer
                .child(btn(
                    format!("shot-load-{i}"),
                    tr!("ui.load"),
                    false,
                    cx,
                    move |u, w, cx| u.load(&load, w, cx),
                ))
                .child(div().flex_1());
            if i > 0 {
                footer = footer.child(small_icon_button(
                    format!("shot-up-{i}"),
                    IconName::ArrowUp,
                    tr!("ui.up"),
                    cx,
                    move |u, _, _, cx| {
                        u.edit_board(
                            cx,
                            move |shots| {
                                if position < shots.len() {
                                    shots.swap(position - 1, position);
                                }
                            },
                            None,
                        );
                    },
                ));
            }
            if i + 1 < self.shots.len() {
                footer = footer.child(small_icon_button(
                    format!("shot-down-{i}"),
                    IconName::ArrowDown,
                    tr!("ui.down"),
                    cx,
                    move |u, _, _, cx| {
                        u.edit_board(
                            cx,
                            move |shots| {
                                if position + 1 < shots.len() {
                                    shots.swap(position, position + 1);
                                }
                            },
                            None,
                        );
                    },
                ));
            }
            footer = footer.child(small_icon_button(
                format!("shot-remove-{i}"),
                IconName::Trash,
                tr!("ui.remove"),
                cx,
                move |u, _, _, cx| {
                    u.edit_board(
                        cx,
                        move |shots| {
                            if position < shots.len() {
                                shots.remove(position);
                            }
                        },
                        None,
                    );
                },
            ));
            let card = div()
                .h(px(164.))
                .w(px(188.))
                .flex_shrink_0()
                .flex()
                .flex_col()
                .overflow_hidden()
                .rounded(px(4.))
                .border_1()
                .border_color(theme.border)
                .bg(theme.group_box)
                .child(
                    div()
                        .h(px(76.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(theme.muted)
                        .child(glyph(mode_icon(shot.mode), 23., theme.muted_foreground)),
                )
                .child(
                    div()
                        .px(px(7.))
                        .pt(px(5.))
                        .text_size(px(10.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .truncate()
                        .child(format!("{:02} · {}", i + 1, shot.mode.name())),
                )
                .child(
                    div()
                        .px(px(7.))
                        .pt(px(2.))
                        .flex_1()
                        .min_h_0()
                        .text_size(px(10.))
                        .text_color(theme.muted_foreground)
                        .line_clamp(2)
                        .child(title_from_prompt(&shot.prompt, shot.mode)),
                )
                .child(footer);
            strip = strip.child(card);
        }
        strip = strip.child(
            div()
                .id("shot-add")
                .w(px(126.))
                .h(px(164.))
                .flex_shrink_0()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(6.))
                .rounded(px(4.))
                .border_1()
                .border_dashed()
                .border_color(theme.border)
                .cursor_pointer()
                .text_color(theme.muted_foreground)
                .hover(move |s| s.bg(theme.button_secondary_hover))
                .on_click(cx.listener(|u, _, _, cx| u.save_current_shot(cx)))
                .child(glyph(IconName::Plus, 18., theme.muted_foreground))
                .child(div().text_size(px(10.5)).child(tr!("ui.add_shot"))),
        );

        div()
            .h(px(BOARD_HEIGHT))
            .flex_shrink_0()
            .flex()
            .flex_col()
            .bg(theme.group_box)
            .border_t_1()
            .border_color(theme.border)
            .child(
                div()
                    .h(px(30.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .px(px(10.))
                    .bg(header_bg(cx))
                    .border_b_1()
                    .border_color(theme.border)
                    .child(
                        row()
                            .gap(px(6.))
                            .child(glyph(IconName::Layers, 13., theme.muted_foreground))
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(tr!("ui.storyboard")),
                            ),
                    )
                    .child(badge(cx, self.shots.len().to_string()))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_size(px(10.5))
                            .text_color(theme.muted_foreground)
                            .child(tr!("ui.storyboard_note")),
                    ),
            )
            .child(strip)
    }

    fn gallery_grid(&self, selected: Option<&Job>, width: f32, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let (count, jobs) = self.queue.recent_jobs(120, true);
        if count == 0 {
            return div()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .flex()
                .items_center()
                .justify_center()
                .p(px(24.))
                .child(
                    empty_state(
                        cx,
                        IconName::Image,
                        tr!("studio.gallery_empty"),
                        tr!("studio.gallery_hint"),
                    )
                    .w(px(380.))
                    .child(primary_action(
                        "start-creating",
                        IconName::Clapperboard,
                        tr!("studio.start"),
                        true,
                        cx,
                        |u, _, _, cx| u.go_workspace(Page::Create, cx),
                    )),
                );
        }
        let columns = gallery_columns(width - 24.);
        let mut cards = div()
            .grid()
            .grid_cols(columns)
            .gap(px(GALLERY_GAP))
            .w_full();
        for job in &jobs {
            let selected = selected.is_some_and(|current| current.id == job.id);
            let id = job.id.clone();
            let duration = duration_label(job);
            let mut cover = div()
                .relative()
                .w_full()
                .aspect_ratio(16. / 9.)
                .overflow_hidden()
                .rounded(px(4.))
                .bg(theme.muted)
                .border_1()
                .border_color(if selected { theme.link } else { theme.border });
            if let Some(file) = poster(job) {
                cover = cover.child(img(file).size_full().object_fit(poster_fit(job)));
            } else {
                cover = cover.child(
                    div()
                        .size_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(glyph(
                            mode_icon(job.request.mode),
                            22.,
                            theme.muted_foreground,
                        )),
                );
            }
            if selected {
                cover = cover.child(
                    div()
                        .absolute()
                        .left(px(6.))
                        .top(px(6.))
                        .size(px(18.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_full()
                        .bg(theme.link)
                        .child(glyph(IconName::Check, 11., theme.background)),
                );
            }
            if let Some(duration) = duration {
                cover = cover.child(
                    div()
                        .absolute()
                        .right(px(6.))
                        .bottom(px(6.))
                        .px(px(5.))
                        .py(px(2.))
                        .rounded(px(2.))
                        .bg(theme.background.opacity(0.8))
                        .text_size(px(10.))
                        .text_color(theme.foreground)
                        .child(duration),
                );
            }
            cards = cards.child(
                div()
                    .id(format!("work-{}", job.id))
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .cursor_pointer()
                    .on_click(cx.listener(move |u, _, _, cx| {
                        u.selected_job = Some(id.clone());
                        cx.notify();
                    }))
                    .child(cover)
                    .child(
                        div().flex().items_center().gap(px(6.)).px(px(2.)).child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap(px(2.))
                                .child(
                                    div()
                                        .text_size(px(11.5))
                                        .text_color(theme.foreground)
                                        .font_weight(if selected {
                                            FontWeight::SEMIBOLD
                                        } else {
                                            FontWeight::NORMAL
                                        })
                                        .truncate()
                                        .child(job_title(job)),
                                )
                                .child(
                                    div()
                                        .text_size(px(10.))
                                        .text_color(theme.muted_foreground)
                                        .truncate()
                                        .child(format!(
                                            "{} · {}",
                                            job.request.mode.name(),
                                            Self::job_specs(job)
                                        )),
                                ),
                        ),
                    ),
            );
        }

        div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .overflow_hidden()
            .bg(theme.background)
            .child(
                div()
                    .id("gallery-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p(px(12.))
                    .child(cards)
                    .when(count > 120, |p| {
                        p.child(
                            div()
                                .pt(px(8.))
                                .text_size(px(10.5))
                                .text_color(theme.muted_foreground)
                                .child(tr!("ui.recent_count_named", @count = count)),
                        )
                    }),
            )
    }

    fn job_side_panel(
        &self,
        job: Option<&Job>,
        gallery: bool,
        width: f32,
        cx: &Context<Self>,
    ) -> Div {
        let theme = cx.theme();
        let title = if gallery {
            tr!("ui.info")
        } else {
            tr!("ui.task_detail")
        };
        div()
            .w(px(width))
            .h_full()
            .min_h_0()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .bg(theme.group_box)
            .border_l_1()
            .border_color(theme.border)
            .child(
                div()
                    .h(px(30.))
                    .flex()
                    .items_stretch()
                    .bg(header_bg(cx))
                    .border_b_1()
                    .border_color(theme.border)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .px(px(11.))
                            .border_b_2()
                            .border_color(theme.link)
                            .child(glyph(
                                if gallery {
                                    IconName::Info
                                } else {
                                    IconName::ListVideo
                                },
                                13.,
                                theme.muted_foreground,
                            ))
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(title),
                            ),
                    ),
            )
            .child(
                div()
                    .id(if gallery {
                        "gallery-inspector-scroll"
                    } else {
                        "job-inspector-scroll"
                    })
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .when_some(job, |p, job| p.child(self.job_detail(job, gallery, cx)))
                    .when(job.is_none(), |p| {
                        p.child(
                            div()
                                .p(px(12.))
                                .text_size(px(11.))
                                .text_color(theme.muted_foreground)
                                .child(tr!("ui.queue_empty")),
                        )
                    }),
            )
    }

    fn job_detail(&self, job: &Job, gallery: bool, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let mut panel = div().flex().flex_col().child(
            div().px(px(10.)).pt(px(10.)).child(
                div()
                    .w_full()
                    .aspect_ratio(16. / 9.)
                    .overflow_hidden()
                    .rounded(px(4.))
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.background)
                    .flex()
                    .items_center()
                    .justify_center()
                    .when_some(poster(job), |p, file| {
                        p.child(img(file).size_full().object_fit(ObjectFit::Contain))
                    })
                    .when(poster(job).is_none(), |p| {
                        p.child(glyph(
                            mode_icon(job.request.mode),
                            24.,
                            theme.muted_foreground,
                        ))
                    }),
            ),
        );
        panel = panel.child(
            div()
                .flex()
                .items_start()
                .justify_between()
                .gap(px(8.))
                .px(px(10.))
                .pt(px(8.))
                .pb(px(7.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(3.))
                        .child(
                            div()
                                .text_size(px(12.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .truncate()
                                .child(job_title(job)),
                        )
                        .child(
                            div()
                                .text_size(px(10.5))
                                .text_color(theme.muted_foreground)
                                .truncate()
                                .child(format!(
                                    "{} · {}",
                                    job.request.mode.name(),
                                    Self::job_specs(job)
                                )),
                        ),
                ),
        );
        let mut actions = div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .px(px(10.))
            .pb(px(9.))
            .child(self.job_actions(job, gallery, cx));
        if gallery {
            actions = actions.child(
                row()
                    .flex_wrap()
                    .child(self.copy_prompt_button(job, cx))
                    .child(self.delete_work_button(job, cx)),
            );
        }
        panel = panel.child(actions);
        panel = panel.child(
            div()
                .px(px(10.))
                .pb(px(9.))
                .child(
                    div()
                        .text_size(px(10.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.muted_foreground)
                        .child(tr!("ui.prompt_label")),
                )
                .child(
                    div()
                        .pt(px(3.))
                        .text_size(px(11.))
                        .text_color(theme.foreground)
                        .max_h(px(86.))
                        .overflow_hidden()
                        .child(job.request.prompt.clone()),
                ),
        );
        if !job.message.is_empty() {
            panel = panel.child(
                div()
                    .px(px(10.))
                    .pb(px(9.))
                    .child(
                        div()
                            .text_size(px(10.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.muted_foreground)
                            .child(tr!("ui.info")),
                    )
                    .child(
                        div()
                            .pt(px(3.))
                            .text_size(px(10.5))
                            .text_color(theme.muted_foreground)
                            .max_h(px(72.))
                            .overflow_hidden()
                            .child(
                                job.message
                                    .lines()
                                    .rev()
                                    .take(6)
                                    .collect::<Vec<_>>()
                                    .into_iter()
                                    .rev()
                                    .collect::<Vec<_>>()
                                    .join("\n"),
                            ),
                    ),
            );
        }
        panel
    }

    fn jobs_page(&self, width: f32, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let (total, jobs) = self.queue.recent_jobs(120, false);
        let selected = self.selected_or_latest_job(&jobs);
        let inspector_width = if width < 1120. {
            INSPECTOR_COMPACT_WIDTH
        } else {
            INSPECTOR_WIDTH
        };
        let list: AnyElement = if jobs.is_empty() {
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .items_center()
                .justify_center()
                .p(px(24.))
                .child(empty_state(
                    cx,
                    IconName::ListVideo,
                    tr!("studio.tasks_empty"),
                    tr!("studio.tasks_hint"),
                ))
                .into_any_element()
        } else {
            let mut rows = div().flex().flex_col();
            for job in &jobs {
                let id = job.id.clone();
                let selected_job = selected
                    .as_ref()
                    .is_some_and(|current| current.id == job.id);
                let row = div()
                    .id(format!("job-row-{}", job.id))
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .px(px(10.))
                    .py(px(8.))
                    .border_b_1()
                    .border_color(theme.border)
                    .cursor_pointer()
                    .when(selected_job, |p| p.bg(theme.link.opacity(0.14)))
                    .hover(move |s| s.bg(theme.button_secondary_hover))
                    .on_click(cx.listener(move |u, _, _, cx| {
                        u.selected_job = Some(id.clone());
                        cx.notify();
                    }))
                    .child(
                        div()
                            .w(px(64.))
                            .h(px(36.))
                            .flex_shrink_0()
                            .overflow_hidden()
                            .rounded(px(2.))
                            .bg(theme.muted)
                            .flex()
                            .items_center()
                            .justify_center()
                            .when_some(poster(job), |p, file| {
                                p.child(img(file).size_full().object_fit(poster_fit(job)))
                            })
                            .when(poster(job).is_none(), |p| {
                                p.child(glyph(
                                    mode_icon(job.request.mode),
                                    17.,
                                    theme.muted_foreground,
                                ))
                            }),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(3.))
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .font_weight(if selected_job {
                                        FontWeight::SEMIBOLD
                                    } else {
                                        FontWeight::NORMAL
                                    })
                                    .truncate()
                                    .child(job_title(job)),
                            )
                            .child(
                                div()
                                    .text_size(px(10.5))
                                    .text_color(theme.muted_foreground)
                                    .truncate()
                                    .child(format!(
                                        "{} · {}",
                                        job.request.mode.name(),
                                        Self::job_specs(job)
                                    )),
                            ),
                    );
                rows = rows.child(row);
            }
            div()
                .id("jobs-scroll")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .child(
                    div()
                        .h(px(30.))
                        .flex()
                        .items_center()
                        .justify_between()
                        .px(px(10.))
                        .bg(header_bg(cx))
                        .border_b_1()
                        .border_color(theme.border)
                        .child(
                            row()
                                .gap(px(6.))
                                .child(glyph(IconName::ListVideo, 13., theme.muted_foreground))
                                .child(
                                    div()
                                        .text_size(px(11.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(tr!("ui.jobs")),
                                ),
                        )
                        .child(badge(cx, total.to_string())),
                )
                .child(rows)
                .when(total > 120, |p| {
                    p.child(
                        div()
                            .p(px(10.))
                            .text_size(px(10.5))
                            .text_color(theme.muted_foreground)
                            .child(tr!("ui.recent_count", total)),
                    )
                })
                .into_any_element()
        };

        div()
            .flex_1()
            .min_h_0()
            .flex()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .bg(theme.background)
                    .child(list),
            )
            .child(self.job_side_panel(selected.as_ref(), false, inspector_width, cx))
    }

    fn queue_dock(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let (total, jobs) = self.queue.recent_jobs(3, false);
        let head = row()
            .h(px(30.))
            .flex_shrink_0()
            .items_stretch()
            .bg(header_bg(cx))
            .border_b_1()
            .border_color(theme.border)
            .pr(px(4.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .px(px(10.))
                    .border_b_2()
                    .border_color(theme.link)
                    .child(glyph(IconName::ListVideo, 13., theme.muted_foreground))
                    .child(
                        div()
                            .text_size(px(11.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(tr!("ui.queue")),
                    )
                    .child(
                        div()
                            .text_size(px(10.))
                            .text_color(theme.muted_foreground)
                            .child(total.to_string()),
                    ),
            )
            .child(div().flex_1())
            .child(small_icon_button(
                "queue-open-jobs",
                IconName::Maximize2,
                tr!("ui.view_all_jobs"),
                cx,
                |u, _, _, cx| u.open_aux(Page::Jobs, cx),
            ))
            .child(small_icon_button(
                "queue-collapse",
                IconName::ChevronDown,
                tr!("ui.queue_collapse"),
                cx,
                |u, _, _, cx| {
                    u.queue_open = false;
                    cx.notify();
                },
            ));

        let mut rows = div().flex().flex_col();
        if jobs.is_empty() {
            rows = rows.child(
                div()
                    .h(px(110.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(11.))
                    .text_color(theme.muted_foreground)
                    .child(tr!("ui.queue_empty")),
            );
        }
        for (i, job) in jobs.iter().enumerate() {
            let id = job.id.clone();
            let selected_job = self.selected_job.as_deref() == Some(job.id.as_str());
            rows = rows.child(
                div()
                    .id(format!("queue-row-{}", job.id))
                    .h(px(40.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .px(px(10.))
                    .border_b_1()
                    .border_color(theme.border)
                    .cursor_pointer()
                    .when(selected_job, |p| p.bg(theme.link.opacity(0.14)))
                    .hover(move |s| s.bg(theme.button_secondary_hover))
                    .on_click(cx.listener(move |u, _, _, cx| {
                        u.selected_job = Some(id.clone());
                        cx.notify();
                    }))
                    .child(
                        div()
                            .w(px(20.))
                            .text_size(px(10.))
                            .text_color(theme.muted_foreground)
                            .child(format!("{:02}", i + 1)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(180.))
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                div()
                                    .w(px(36.))
                                    .h(px(20.))
                                    .flex_shrink_0()
                                    .overflow_hidden()
                                    .rounded(px(2.))
                                    .bg(theme.muted)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .when_some(poster(job), |p, file| {
                                        p.child(img(file).size_full().object_fit(poster_fit(job)))
                                    })
                                    .when(poster(job).is_none(), |p| {
                                        p.child(glyph(
                                            mode_icon(job.request.mode),
                                            11.,
                                            theme.muted_foreground,
                                        ))
                                    }),
                            )
                            .child(
                                div()
                                    .min_w_0()
                                    .text_size(px(11.))
                                    .truncate()
                                    .child(job_title(job)),
                            ),
                    )
                    .child(
                        div()
                            .w(px(190.))
                            .text_size(px(10.5))
                            .text_color(theme.muted_foreground)
                            .truncate()
                            .child(Self::job_specs(job)),
                    ),
            );
        }

        div()
            .h(px(QUEUE_HEIGHT))
            .flex_shrink_0()
            .flex()
            .flex_col()
            .bg(theme.group_box)
            .border_t_1()
            .border_color(theme.border)
            .child(head)
            .child(rows)
    }

    fn queue_strip(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let (total, jobs) = self.queue.recent_jobs(1, false);
        let shown = jobs.first();
        let mut left = row().gap(px(6.)).min_w_0().child(glyph(
            IconName::ListVideo,
            12.,
            theme.muted_foreground,
        ));
        if let Some(job) = shown {
            left = left.child(
                div()
                    .min_w_0()
                    .text_size(px(10.5))
                    .text_color(theme.foreground)
                    .truncate()
                    .child(job_title(job)),
            );
        } else {
            left = left.child(
                div()
                    .text_size(px(10.5))
                    .text_color(theme.muted_foreground)
                    .child(tr!("ui.queue_empty_short")),
            );
        }
        div()
            .h(px(QUEUE_STRIP_HEIGHT))
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_between()
            .px(px(10.))
            .bg(theme.group_box)
            .border_t_1()
            .border_color(theme.border)
            .child(left)
            .child(
                row()
                    .gap(px(2.))
                    .child(
                        div()
                            .text_size(px(10.))
                            .text_color(theme.muted_foreground)
                            .child(format!("{} · {}", tr!("ui.queue"), total)),
                    )
                    .child(small_icon_button(
                        "queue-expand",
                        IconName::ChevronUp,
                        tr!("ui.queue_expand"),
                        cx,
                        |u, _, _, cx| {
                            u.queue_open = true;
                            cx.notify();
                        },
                    ))
                    .child(small_icon_button(
                        "strip-open-jobs",
                        IconName::Maximize2,
                        tr!("ui.view_all_jobs"),
                        cx,
                        |u, _, _, cx| u.open_aux(Page::Jobs, cx),
                    )),
            )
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
