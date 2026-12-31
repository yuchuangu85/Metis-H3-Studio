use super::*;

pub(super) enum ThumbnailSize {
    Browser,
    Queue,
}

pub(super) fn row_thumbnail(
    request: &Request,
    poster: Option<PathBuf>,
    size: ThumbnailSize,
    cx: &App,
) -> Div {
    let theme = cx.theme();
    let (width, height, icon_size) = match size {
        ThumbnailSize::Browser => (54., 31., 15.),
        ThumbnailSize::Queue => (36., 20., 11.),
    };
    let frame = div()
        .w(px(width))
        .h(px(height))
        .flex_shrink_0()
        .overflow_hidden()
        .rounded(px(2.))
        .bg(theme.muted)
        .flex()
        .items_center()
        .justify_center();
    match poster {
        Some(file) => frame.child(
            img(file)
                .size_full()
                .object_fit(request_poster_fit(request)),
        ),
        None => frame.child(glyph(
            mode_icon(request.mode),
            icon_size,
            theme.muted_foreground,
        )),
    }
}

pub(super) fn select_job_on_click(
    id: String,
) -> impl Fn(&mut Studio, &ClickEvent, &mut Window, &mut Context<Studio>) {
    move |u, _, _, cx| {
        u.jobs.selected_job = Some(id.clone());
        cx.notify();
    }
}

pub(super) fn section_label(
    cx: &Context<Studio>,
    text: impl Into<SharedString>,
    count: Option<usize>,
) -> Div {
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

pub(super) fn icon_button(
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

pub(super) fn small_icon_button(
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
        .test_support()
}

pub(super) fn viewer_play_button(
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
        .test_support()
}

pub(super) fn transport_icon_button(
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
        .test_support()
}

pub(super) fn primary_action(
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

pub(super) fn tooltip_slot(cx: &Context<Studio>, text: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(10.))
        .text_color(cx.theme().muted_foreground)
        .child(text.into())
}

pub(super) fn inspector_head(cx: &Context<Studio>, title: impl Into<SharedString>) -> Div {
    div()
        .h(px(20.))
        .flex()
        .items_center()
        .text_size(px(12.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(cx.theme().muted_foreground)
        .child(title.into())
}

pub(super) fn inspector_collapsible_head(
    id: &'static str,
    title: impl Into<SharedString>,
    summary: impl Into<SharedString>,
    open: bool,
    cx: &Context<Studio>,
    on_toggle: impl Fn(&mut Studio, &mut Window, &mut Context<Studio>) + 'static,
) -> impl IntoElement {
    let theme = cx.theme();
    let icon = if open {
        IconName::ChevronDown
    } else {
        IconName::ChevronRight
    };
    div()
        .id(id)
        .h(px(22.))
        .px(px(2.))
        .mx(px(-2.))
        .rounded(px(4.))
        .flex()
        .items_center()
        .gap(px(5.))
        .cursor_pointer()
        .hover(move |s| s.bg(theme.button_secondary.opacity(0.6)))
        .on_click(cx.listener(move |u, _, w, cx| on_toggle(u, w, cx)))
        .child(glyph(icon, 12., theme.muted_foreground))
        .child(
            div()
                .text_size(px(12.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(if open {
                    theme.button_secondary_foreground
                } else {
                    theme.muted_foreground
                })
                .child(title.into()),
        )
        .child(div().flex_1())
        .child(
            div()
                .text_size(px(10.))
                .text_color(theme.muted_foreground)
                .truncate()
                .child(summary.into()),
        )
}

pub(super) fn inspector_field(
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
                .text_size(px(10.))
                .text_color(cx.theme().muted_foreground)
                .child(label.into()),
        )
        .child(control)
}

pub(super) fn inspector_row(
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
                .text_size(px(10.5))
                .text_color(cx.theme().muted_foreground)
                .child(label.into()),
        )
        .child(div().flex_1().min_w_0().child(control))
}

pub(super) fn inspector_input(f: &Entity<InputState>) -> Input {
    Input::new(f).small().h(px(26.)).text_size(px(10.5))
}

pub(super) fn inspector_select<D>(select: Select<D>, cx: &Context<Studio>) -> Select<D>
where
    D: SearchableListDelegate + 'static,
    <D::Item as SearchableListItem>::Value: PartialEq + Clone,
{
    let theme = cx.theme();
    select
        .appearance(false)
        .small()
        .h(px(26.))
        .text_size(px(10.5))
        .font_weight(FontWeight::NORMAL)
        .text_color(theme.foreground)
        .bg(theme.input)
        .border_1()
        .border_color(theme.border)
        .rounded(px(4.))
        .w_full()
}

pub(super) fn divider(cx: &Context<Studio>) -> Div {
    div()
        .w(px(1.))
        .h(px(18.))
        .bg(cx.theme().border)
        .flex_shrink_0()
}
