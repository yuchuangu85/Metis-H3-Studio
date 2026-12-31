use super::*;

fn guide_icon(index: usize) -> IconName {
    match index {
        0 => IconName::Sparkles,
        1 => IconName::Layers,
        2 => IconName::SlidersHorizontal,
        3 => IconName::ListVideo,
        4 => IconName::Box,
        5 => IconName::Maximize2,
        6 => IconName::Cpu,
        7 => IconName::HardDrive,
        _ => IconName::CircleQuestionMark,
    }
}

fn guide_nav_item(
    index: usize,
    icon: IconName,
    label: &'static str,
    count: usize,
    active: bool,
    cx: &Context<Studio>,
) -> impl IntoElement {
    let theme = cx.theme();
    let color = if active {
        theme.link
    } else {
        theme.muted_foreground
    };
    div()
        .id(format!("guide-tab-{index}"))
        .h(px(36.))
        .px(px(10.))
        .rounded(px(6.))
        .flex()
        .items_center()
        .gap(px(9.))
        .cursor_pointer()
        .text_size(px(11.5))
        .text_color(color)
        .font_weight(if active {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::NORMAL
        })
        .when(active, |p| p.bg(theme.link.opacity(0.12)))
        .when(!active, |p| {
            p.hover(move |s| s.bg(theme.button_secondary_hover))
        })
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(cx.listener(move |u, _, _, cx| {
            u.workspace.guide_index = index;
            cx.notify();
        }))
        .child(glyph(icon, 14., color))
        .child(div().flex_1().min_w_0().truncate().child(label))
        .child(div().text_size(px(9.5)).child(count.to_string()))
}

impl Studio {
    pub(in crate::ui::view) fn guide_view(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let index = self
            .workspace
            .guide_index
            .min(crate::ui::guide::SECTIONS.len().saturating_sub(1));
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .child(self.guide_sidebar(cx))
            .child(
                div()
                    .id(format!("guide-scroll-{index}"))
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .overflow_y_scroll()
                    .bg(theme.background)
                    .child(
                        div().w_full().flex().justify_center().child(
                            div()
                                .w_full()
                                .max_w(px(1080.))
                                .px(px(28.))
                                .py(px(22.))
                                .child(self.guide(cx)),
                        ),
                    ),
            )
    }

    fn guide_sidebar(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let sections = crate::ui::guide::SECTIONS;
        let index = self
            .workspace
            .guide_index
            .min(sections.len().saturating_sub(1));
        let mut nav = div().px(px(8.)).flex().flex_col().gap(px(2.));
        for (i, section) in sections.iter().enumerate() {
            nav = nav.child(guide_nav_item(
                i,
                guide_icon(i),
                tr!(section.title),
                section.entries.len(),
                i == index,
                cx,
            ));
        }
        div()
            .w(px(208.))
            .h_full()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .bg(theme.sidebar)
            .border_r_1()
            .border_color(theme.sidebar_border)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .px(px(14.))
                    .pt(px(18.))
                    .pb(px(14.))
                    .child(
                        div()
                            .size(px(30.))
                            .rounded(px(7.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .bg(theme.link.opacity(0.12))
                            .child(glyph(IconName::CircleQuestionMark, 15., theme.link)),
                    )
                    .child(
                        div()
                            .text_size(px(14.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.foreground)
                            .child(tr!("ui.guide")),
                    ),
            )
            .child(nav)
            .child(div().flex_1())
            .child(
                div()
                    .m(px(10.))
                    .p(px(11.))
                    .rounded(px(7.))
                    .border_1()
                    .border_color(theme.sidebar_border)
                    .bg(theme.group_box)
                    .flex()
                    .flex_col()
                    .gap(px(5.))
                    .child(
                        row()
                            .gap(px(6.))
                            .child(glyph(IconName::Info, 12., theme.link))
                            .child(
                                div()
                                    .text_size(px(10.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.foreground)
                                    .child(tr!("ui.info")),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(9.5))
                            .line_clamp(4)
                            .text_color(theme.muted_foreground)
                            .child(tr!("ui.guide_help")),
                    ),
            )
    }

    fn guide(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let sections = crate::ui::guide::SECTIONS;
        let index = self
            .workspace
            .guide_index
            .min(sections.len().saturating_sub(1));
        let section = &sections[index];
        let mut entries = div().flex().flex_col();
        for (i, (name, desc)) in section.entries.iter().enumerate() {
            entries = entries.child(
                div()
                    .flex()
                    .items_start()
                    .gap(px(12.))
                    .px(px(14.))
                    .py(px(13.))
                    .when(i > 0, |p| p.border_t_1().border_color(theme.border))
                    .child(
                        div()
                            .w(px(28.))
                            .h(px(22.))
                            .rounded(px(4.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .flex_shrink_0()
                            .bg(theme.link.opacity(0.10))
                            .child(
                                div()
                                    .text_size(px(9.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.link)
                                    .child(format!("{:02}", i + 1)),
                            ),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(4.))
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.foreground)
                                    .child(tr!(*name)),
                            )
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .line_clamp(4)
                                    .text_color(theme.muted_foreground)
                                    .child(tr!(*desc)),
                            ),
                    ),
            );
        }
        div()
            .flex()
            .flex_col()
            .gap(px(18.))
            .child(
                row()
                    .items_start()
                    .gap(px(14.))
                    .child(
                        settings_header(
                            cx,
                            guide_icon(index),
                            tr!(section.title),
                            tr!("ui.guide_help"),
                        )
                        .flex_1(),
                    )
                    .child(
                        div()
                            .h(px(24.))
                            .px(px(9.))
                            .rounded_full()
                            .border_1()
                            .border_color(theme.border)
                            .bg(theme.group_box)
                            .flex()
                            .items_center()
                            .gap(px(5.))
                            .child(glyph(
                                IconName::CircleQuestionMark,
                                12.,
                                theme.muted_foreground,
                            ))
                            .child(
                                div()
                                    .text_size(px(10.))
                                    .text_color(theme.muted_foreground)
                                    .child(tr!(
                                        "guide.entry_count",
                                        @count = section.entries.len()
                                    )),
                            ),
                    ),
            )
            .child(settings_panel(cx).child(entries))
    }
}
