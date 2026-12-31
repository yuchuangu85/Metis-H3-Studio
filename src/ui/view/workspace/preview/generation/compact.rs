use super::*;

impl Reactor<'_> {
    pub(super) fn compact(&self, width: f32) -> AnyElement {
        let process_row = div()
            .w_full()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(4.))
            .child(
                div()
                    .font_family(self.mono.clone())
                    .text_size(px(8.))
                    .text_color(self.muted)
                    .child(tr!("reactor.process_title")),
            )
            .child(self.process(true));
        let detail_line = div()
            .w_full()
            .min_w_0()
            .truncate()
            .font_family(self.mono.clone())
            .text_size(px(8.))
            .text_color(self.muted.opacity(0.72))
            .child(self.progress.detail(120));

        div()
            .id("reactor-compact-scroll")
            .size_full()
            .overflow_y_scroll()
            .rounded(px(10.))
            .border_1()
            .border_color(self.neon.opacity(0.18))
            .bg(linear_gradient(
                135.,
                linear_color_stop(self.bg_top, 0.),
                linear_color_stop(self.bg_bottom, 1.),
            ))
            .p(px(12.))
            .flex()
            .flex_col()
            .gap(px(5.))
            .child(self.compact_header())
            .child(self.compact_prompt(width))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(self.compact_core(width)),
            )
            .child(self.compact_progress())
            .child(self.params(true))
            .child(process_row)
            .child(detail_line)
            .test_support()
            .into_any_element()
    }

    fn compact_header(&self) -> Div {
        div()
            .w_full()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(4.))
            .child(
                div()
                    .flex()
                    .items_baseline()
                    .gap(px(4.))
                    .child(
                        div()
                            .text_size(px(19.))
                            .font_weight(FontWeight::LIGHT)
                            .text_color(self.ice)
                            .child("LATENT"),
                    )
                    .child(
                        div()
                            .text_size(px(19.))
                            .font_weight(FontWeight::LIGHT)
                            .text_color(self.neon)
                            .child("REACTOR"),
                    ),
            )
            .child(
                div()
                    .font_family(self.mono.clone())
                    .text_size(px(8.5))
                    .text_color(self.neon.opacity(0.9))
                    .child(format!(
                        "{} · {}",
                        self.progress.stage.label(),
                        self.progress.step_text()
                    )),
            )
    }

    fn compact_prompt(&self, width: f32) -> Div {
        let prompt_limit = if width < 520. {
            70
        } else if width < 800. {
            120
        } else {
            170
        };
        let prompt_snippet: String = self
            .request
            .prompt
            .trim()
            .chars()
            .take(prompt_limit)
            .collect();
        div()
            .w_full()
            .px(px(8.))
            .py(px(5.))
            .rounded(px(2.))
            .border_1()
            .border_color(self.neon.opacity(0.15))
            .bg(self.neon.opacity(0.035))
            .text_size(px(9.))
            .line_height(relative(1.35))
            .text_color(self.ice.opacity(0.74))
            .child(prompt_snippet)
    }

    fn compact_core(&self, width: f32) -> Div {
        let core_size = (width * 0.42).clamp(180., 270.);
        div()
            .relative()
            .w(px(core_size))
            .h(px(core_size))
            .child(
                svg()
                    .data(include_bytes!(
                        "../../../../../../assets/reactor-core-small.svg"
                    ))
                    .size_full(),
            )
            .child(
                div()
                    .absolute()
                    .inset(px(8.))
                    .rounded_full()
                    .border_1()
                    .border_color(self.neon.opacity(0.28)),
            )
            .child(
                div()
                    .absolute()
                    .inset(px(30.))
                    .rounded_full()
                    .border_1()
                    .border_color(self.neon.opacity(0.16)),
            )
            .child(
                div()
                    .absolute()
                    .top(px(core_size / 2.))
                    .left(px(0.))
                    .right(px(0.))
                    .h(px(1.))
                    .bg(self.neon.opacity(0.12)),
            )
            .child(
                div()
                    .absolute()
                    .left(px(core_size / 2.))
                    .top(px(0.))
                    .bottom(px(0.))
                    .w(px(1.))
                    .bg(self.neon.opacity(0.12)),
            )
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .font_family(self.mono.clone())
                            .text_size(px(7.5))
                            .text_color(self.muted)
                            .child("DIFFUSION CORE"),
                    )
                    .child(
                        div()
                            .text_size(px(if core_size < 220. { 40. } else { 52. }))
                            .font_weight(FontWeight::LIGHT)
                            .text_color(self.ice)
                            .child("DiT"),
                    )
                    .child(
                        div()
                            .text_size(px(if core_size < 220. { 11. } else { 13. }))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(self.ice)
                            .child(tr!("reactor.core")),
                    )
                    .child(
                        div()
                            .font_family(self.mono.clone())
                            .text_size(px(7.5))
                            .text_color(self.muted)
                            .child("INT8 · ConvRot"),
                    ),
            )
    }

    fn compact_progress(&self) -> Div {
        let ratio = self.progress.ratio();
        div()
            .w_full()
            .h(px(2.))
            .rounded_full()
            .bg(self.neon.opacity(0.14))
            .child(
                div()
                    .h_full()
                    .w(relative(ratio.max(0.02)))
                    .rounded_full()
                    .bg(self.neon),
            )
    }
}
