use super::*;

mod advanced;
mod generation;
mod output;

impl Studio {
    pub(super) fn inspector_panel(&self, width: f32, cx: &Context<Self>) -> Div {
        #[cfg(test)]
        self.renders.inspector.set(self.renders.inspector.get() + 1);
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
                                    .text_size(px(12.))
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
        let show_parameters = !(self.form.mode.upscale() || self.form.mode == Mode::RefModBake);
        if show_parameters {
            body = body.child(self.inspector_prompt(cx));
        }
        // Text-to-video has no extra input section for either family.
        if !(self.form.supports_timeline() || self.form.mode == Mode::TextVideo) {
            body = body.child(self.inspector_inputs(cx));
        }
        if self.show_generation_section() {
            body = body.child(self.inspector_generation(cx));
        }
        if show_parameters {
            body = body
                .child(self.inspector_output(cx))
                .child(self.inspector_sampling(cx));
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
            .on_drop(
                cx.listener(|u, drag: &ExternalPaths, w, cx| u.drop_media(drag.paths(), w, cx)),
            )
            .child(
                row()
                    .items_center()
                    .justify_between()
                    .child(inspector_head(cx, tr!("ui.prompt_label")))
                    .child(btn(
                        "prompt-editor-open",
                        tr!("ui.prompt_editor"),
                        self.prompt_editor.open,
                        cx,
                        |u, w, cx| u.open_prompt_editor(w, cx),
                    )),
            )
            .child(
                Textarea::new(&self.form.prompt)
                    .h(px(84.))
                    .text_size(px(10.5)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .text_size(px(10.))
                    .text_color(theme.muted_foreground)
                    .child(self.form.family.name())
                    .child("·")
                    .child(self.form.family.mode_label(self.form.mode)),
            )
    }

    fn inspector_inputs(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let mut content = div().flex().flex_col().gap(px(6.));
        content = content.child(inspector_label(cx, tr!("studio.input_hint")));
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
            .on_drop(
                cx.listener(|u, drag: &ExternalPaths, w, cx| u.drop_media(drag.paths(), w, cx)),
            )
            .child(inspector_head(cx, tr!("studio.input")))
            .child(content)
    }

    fn inspector_footer(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let width = self.form.width.read(cx).value();
        let height = self.form.height.read(cx).value();
        let frames = self.form.frames.read(cx).value();
        let seconds = self.form.seconds.read(cx).value();
        let timed = self.form.supports_duration() && self.form.workflow.duration_seconds.is_some();
        let spec = if self.form.mode.upscale() || self.form.mode == Mode::RefModBake {
            self.form.family.mode_label(self.form.mode).to_owned()
        } else if self.form.is_still_output() {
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
        let steps = if self.form.mode.upscale() || self.form.mode == Mode::RefModBake {
            None
        } else {
            self.inspector_steps(cx)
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
}
