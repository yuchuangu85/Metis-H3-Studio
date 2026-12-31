use gpui_kit::{
    assets::IconName,
    component::{ActiveTheme, Sizable, tooltip::Tooltip},
    prelude::FluentBuilder,
};

use super::*;

pub(super) const BUTTON_HEIGHT: f32 = 26.;
pub(super) fn col() -> Div {
    div().flex().flex_col().gap_2()
}
pub(super) fn row() -> Div {
    div().flex().items_center().gap_1()
}
pub(super) fn card(cx: &Context<Studio>) -> Div {
    col()
        .p_3()
        .rounded(px(4.))
        .bg(cx.theme().group_box)
        .border_1()
        .border_color(cx.theme().border)
}
pub(super) fn label(cx: &Context<Studio>, t: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(11.5))
        .text_color(cx.theme().muted_foreground)
        .child(t.into())
}
pub(super) fn inspector_label(cx: &Context<Studio>, t: impl Into<SharedString>) -> Div {
    label(cx, t).text_size(px(10.5))
}
pub(super) fn badge(cx: &Context<Studio>, text: impl Into<SharedString>) -> Div {
    div()
        .px(px(6.))
        .py(px(2.))
        .text_size(px(10.))
        .rounded(px(3.))
        .bg(cx.theme().button_secondary)
        .text_color(cx.theme().muted_foreground)
        .child(text.into())
}

pub(super) fn empty_state(
    cx: &Context<Studio>,
    icon: IconName,
    name: &'static str,
    description: &'static str,
) -> Div {
    card(cx)
        .items_center()
        .justify_center()
        .min_h(px(190.))
        .p(px(18.))
        .child(
            div()
                .size(px(38.))
                .rounded(px(6.))
                .flex()
                .items_center()
                .justify_center()
                .bg(cx.theme().button_secondary)
                .child(glyph(icon, 20., cx.theme().link)),
        )
        .child(
            div()
                .text_size(px(13.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(name),
        )
        .child(label(cx, description).text_center())
}

pub(super) fn btn(
    id: impl Into<SharedString>,
    text: impl Into<SharedString>,
    on: bool,
    cx: &Context<Studio>,
    f: impl Fn(&mut Studio, &mut Window, &mut Context<Studio>) + 'static,
) -> impl IntoElement {
    let theme = cx.theme();
    let hover = if on {
        theme.link.opacity(0.2)
    } else {
        theme.button_secondary_hover
    };
    let bg = if on {
        theme.link.opacity(0.14)
    } else {
        theme.button_secondary
    };
    let fg = if on {
        theme.link
    } else {
        theme.button_secondary_foreground
    };
    let border = if on {
        theme.link.opacity(0.45)
    } else {
        theme.border
    };
    div()
        .id(id.into())
        .h(px(BUTTON_HEIGHT))
        .px(px(8.))
        .rounded(px(4.))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .border_1()
        .border_color(border)
        .text_size(px(11.))
        .bg(bg)
        .text_color(fg)
        .hover(move |s| s.bg(hover))
        .on_click(cx.listener(move |u, _, w, cx| f(u, w, cx)))
        .child(text.into())
}
pub(super) fn disabled_btn(
    id: impl Into<SharedString>,
    text: impl Into<SharedString>,
    reason: impl Into<SharedString>,
    cx: &Context<Studio>,
) -> impl IntoElement {
    let theme = cx.theme();
    let reason = reason.into();
    div()
        .id(id.into())
        .h(px(BUTTON_HEIGHT))
        .px(px(8.))
        .rounded(px(4.))
        .flex()
        .items_center()
        .justify_center()
        .border_1()
        .border_color(theme.border)
        .text_size(px(11.))
        .bg(theme.button_secondary)
        .text_color(theme.muted_foreground)
        .opacity(0.5)
        .tooltip(move |window, cx| Tooltip::new(reason.clone()).build(window, cx))
        .child(text.into())
}
pub(super) fn inline_hint(cx: &Context<Studio>, text: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(9.5))
        .text_color(cx.theme().muted_foreground)
        .child(text.into())
}
pub(super) fn primary_btn(
    id: impl Into<SharedString>,
    text: impl Into<SharedString>,
    cx: &Context<Studio>,
    f: impl Fn(&mut Studio, &mut Window, &mut Context<Studio>) + 'static,
) -> impl IntoElement {
    let theme = cx.theme();
    div()
        .id(id.into())
        .h(px(BUTTON_HEIGHT))
        .px(px(10.))
        .rounded(px(4.))
        .flex()
        .items_center()
        .justify_center()
        .gap_1()
        .border_1()
        .border_color(theme.button_primary)
        .bg(theme.button_primary)
        .text_color(theme.button_primary_foreground)
        .text_size(px(11.5))
        .font_weight(FontWeight::SEMIBOLD)
        .cursor_pointer()
        .hover(move |s| s.bg(theme.button_primary_hover))
        .on_click(cx.listener(move |u, _, w, cx| f(u, w, cx)))
        .child(text.into())
}
pub(super) fn num(cx: &Context<Studio>, name: &'static str, f: &Entity<InputState>) -> Div {
    col()
        .w(px(92.))
        .gap_1()
        .child(inspector_label(cx, name))
        .child(Input::new(f).small().text_size(px(10.5)))
}
pub(super) fn glyph(name: IconName, size: f32, color: Hsla) -> Svg {
    svg()
        .path(name.path())
        .size(px(size))
        .text_color(color)
        .flex_shrink_0()
}

pub(super) fn theme_sample(dark: bool) -> Div {
    use super::appearance::{DARK_PANEL, DARK_SIDEBAR, DARK_SURFACE};
    let (surface, rail, panel, ink) = if dark {
        (DARK_SURFACE, DARK_SIDEBAR, DARK_PANEL, 0x7590a7)
    } else {
        (0xf2f3f1, 0xe8e9e6, 0xffffff, 0x8e939a)
    };
    div()
        .min_w_0()
        .h_full()
        .flex_1()
        .bg(rgb(surface))
        .flex()
        .child(div().w(px(10.)).h_full().bg(rgb(rail)))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .flex_1()
                .px(px(6.))
                .py(px(5.))
                .child(div().w_full().h(px(2.)).rounded_sm().bg(rgb(ink)))
                .child(div().w_full().flex_1().rounded_sm().bg(rgb(panel))),
        )
}

pub(super) fn appearance_option(
    mode: Appearance,
    name: &'static str,
    selected: bool,
    cx: &Context<Studio>,
) -> impl IntoElement {
    let theme = cx.theme();
    let foreground = theme.foreground;
    let accent = if selected {
        theme.link
    } else {
        theme.muted_foreground
    };
    let (icon, show_dark, show_light) = match mode {
        Appearance::Dark => (IconName::Moon, true, false),
        Appearance::Light => (IconName::Sun, false, true),
        Appearance::System => (IconName::Monitor, true, true),
    };
    let preview = div()
        .flex()
        .w_full()
        .h(px(44.))
        .border_1()
        .border_color(theme.border)
        .rounded_md()
        .overflow_hidden()
        .when(show_dark, |p| p.child(theme_sample(true)))
        .when(show_light, |p| p.child(theme_sample(false)));
    col()
        .id(format!("appearance-{mode:?}"))
        .gap(px(10.))
        .p(px(12.))
        .w_full()
        .cursor_pointer()
        .rounded(px(7.))
        .border_1()
        .border_color(if selected {
            theme.link.opacity(0.55)
        } else {
            theme.border
        })
        .bg(if selected {
            theme.link.opacity(0.10)
        } else {
            theme.group_box
        })
        .text_color(foreground)
        .hover(|s| s.border_color(theme.link))
        .on_click(cx.listener(move |u, _, w, cx| u.set_appearance(mode, w, cx)))
        .child(
            row()
                .h(px(20.))
                .gap(px(8.))
                .text_size(px(12.))
                .font_weight(if selected {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::NORMAL
                })
                .child(glyph(icon, 16., accent))
                .child(div().flex_1().min_w_0().child(name))
                .when(selected, |p| {
                    p.child(glyph(IconName::Check, 14., theme.link))
                }),
        )
        .child(preview)
}
