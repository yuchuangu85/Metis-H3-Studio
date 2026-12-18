use super::*;

impl Studio {
    pub(super) fn inspector_panel(&self, width: f32, cx: &Context<Self>) -> Div {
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
        if !(self.form.mode.upscale() || self.form.mode == Mode::RefModBake) {
            body = body.child(self.inspector_prompt(cx));
        }
        if !self.form.mode.supports_timeline() {
            body = body.child(self.inspector_inputs(cx));
        }
        if self.show_generation_section() {
            body = body.child(self.inspector_generation(cx));
        }
        if !(self.form.mode.upscale() || self.form.mode == Mode::RefModBake) {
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
            .child(
                Textarea::new(&self.form.prompt)
                    .h(px(84.))
                    .text_size(px(10.5)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .text_size(px(10.))
                    .text_color(theme.muted_foreground)
                    .child(self.form.mode.name()),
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
            .on_drop(cx.listener(|u, drag: &ExternalPaths, _, cx| u.drop_media(drag.paths(), cx)))
            .child(inspector_head(cx, tr!("studio.input")))
            .child(content)
    }

    fn show_generation_section(&self) -> bool {
        self.sr_mode().is_some() || self.form.mode.supports_post_upscale()
    }

    fn inspector_generation(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let recipe_mode = self.form.mode.supports_fast();
        let post_mode = self.form.mode.supports_post_upscale();
        let mut rows = div().flex().flex_col().gap(px(6.));
        if recipe_mode {
            let patch_present = self.models.fast_patch;
            rows = rows.child(inspector_row(
                cx,
                tr!("ui.recipe"),
                inspector_select(
                    Select::new(&self.form.recipe_select).id("recipe-select"),
                    cx,
                ),
            ));
            if self.form.fast && !patch_present {
                rows = rows.child(
                    div()
                        .pl(px(78.))
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(inspector_label(
                            cx,
                            tr!("ui.patch_missing", @name = backend::weight_name(backend::FAST)),
                        ))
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
                inspector_select(Select::new(&self.form.post_select).id("post-select"), cx),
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
        let timed =
            self.form.mode.supports_duration() && self.form.workflow.duration_seconds.is_some();
        let selected = self
            .form
            .seconds
            .read(cx)
            .value()
            .trim()
            .parse::<u32>()
            .ok();
        let custom_duration = self.form.custom_duration
            || selected.is_some_and(|seconds| !crate::timed::DURATIONS.contains(&seconds));
        let custom_resolution = self
            .form
            .resolution_select
            .read(cx)
            .selected_value()
            .is_some_and(|preset| preset.is_custom());
        let mut fields: Vec<AnyElement> = Vec::new();
        if timed {
            fields.push(
                inspector_field(
                    cx,
                    tr!("ui.duration"),
                    inspector_select(
                        Select::new(&self.form.duration_select).id("duration-select"),
                        cx,
                    ),
                )
                .into_any_element(),
            );
            fields.push(
                inspector_field(
                    cx,
                    tr!("ui.landscape_resolution"),
                    inspector_select(
                        Select::new(&self.form.resolution_select).id("resolution-select"),
                        cx,
                    ),
                )
                .into_any_element(),
            );
            if custom_resolution {
                fields.push(
                    inspector_field(cx, tr!("ui.width"), inspector_input(&self.form.width))
                        .into_any_element(),
                );
                fields.push(
                    inspector_field(cx, tr!("ui.height"), inspector_input(&self.form.height))
                        .into_any_element(),
                );
            }
            if custom_duration {
                let unit = tr!("ui.seconds", @sec = "").trim().to_owned();
                fields.push(
                    inspector_field(
                        cx,
                        tr!("ui.custom_seconds"),
                        inspector_input(&self.form.seconds).suffix(
                            div()
                                .text_size(px(10.))
                                .text_color(theme.muted_foreground)
                                .child(unit),
                        ),
                    )
                    .into_any_element(),
                );
            }
        } else {
            fields.push(
                inspector_field(
                    cx,
                    tr!("ui.landscape_resolution"),
                    inspector_select(
                        Select::new(&self.form.resolution_select).id("resolution-select"),
                        cx,
                    ),
                )
                .into_any_element(),
            );
            if custom_resolution {
                fields.push(
                    inspector_field(cx, tr!("ui.width"), inspector_input(&self.form.width))
                        .into_any_element(),
                );
                fields.push(
                    inspector_field(cx, tr!("ui.height"), inspector_input(&self.form.height))
                        .into_any_element(),
                );
            }
            if !matches!(self.form.mode, Mode::Image | Mode::LongClip) {
                fields.push(
                    inspector_field(cx, tr!("ui.frames"), inspector_input(&self.form.frames))
                        .into_any_element(),
                );
            }
        }
        if self.form.mode != Mode::ViggleSwap {
            if self.form.mode.supports_fast() {
                fields.push(
                    inspector_field(
                        cx,
                        tr!("ui.sampling_steps"),
                        inspector_select(
                            Select::new(&self.form.step_select).id("steps-select"),
                            cx,
                        ),
                    )
                    .into_any_element(),
                );
            } else {
                fields.push(
                    inspector_field(
                        cx,
                        tr!("ui.sampling_steps"),
                        inspector_input(&self.form.steps),
                    )
                    .into_any_element(),
                );
            }
        }
        fields.push(
            inspector_field(cx, tr!("ui.seed"), inspector_input(&self.form.seed))
                .into_any_element(),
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
        if self.form.mode.supports_duration() {
            section = if timed {
                section.child(div().pt(px(4.)).child(btn(
                    "manual-canvas",
                    tr!("ui.native_grid"),
                    false,
                    cx,
                    |u, w, cx| {
                        u.manual_canvas(w, cx);
                        cx.notify();
                    },
                )))
            } else {
                section.child(div().pt(px(4.)).child(btn(
                    "timed-canvas",
                    tr!("ui.preset_grid"),
                    false,
                    cx,
                    |u, w, cx| {
                        let selected = u
                            .form
                            .resolution_select
                            .read(cx)
                            .selected_value()
                            .copied()
                            .unwrap_or_else(|| CanvasPreset::custom());
                        let seconds = u
                            .form
                            .seconds
                            .read(cx)
                            .value()
                            .trim()
                            .parse::<u32>()
                            .ok()
                            .filter(|seconds| (5..=300).contains(seconds))
                            .unwrap_or(5);
                        if let Some(resolution) = selected.resolution {
                            u.timed_preset(seconds, resolution, w, cx);
                        } else {
                            u.timed_custom_preset(seconds, w, cx);
                        }
                        cx.notify();
                    },
                )))
            };
        }
        section
    }

    fn show_advanced_section(&self) -> bool {
        self.form.mode.supports_lora(self.form.fast)
    }

    fn inspector_advanced(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let show_lora = self.form.mode.supports_lora(self.form.fast);
        let mut content = div().flex().flex_col().gap(px(6.));
        if show_lora {
            content = content.child(self.choose_row(
                Slot::Lora,
                tr!("ui.choose_lora"),
                self.form.lora.as_deref(),
                cx,
            ));
            if self.form.lora.is_some() {
                content = content.child(btn(
                    "clear-lora",
                    tr!("ui.clear_lora"),
                    false,
                    cx,
                    |u, _, cx| {
                        u.form.lora = None;
                        cx.notify();
                    },
                ));
            }
        }
        div()
            .flex()
            .flex_col()
            .gap(px(5.))
            .px(px(12.))
            .py(px(9.))
            .child(
                div()
                    .h(px(24.))
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .child(
                        div()
                            .text_size(px(12.))
                            .font_weight(FontWeight::SEMIBOLD)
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
            )
            .child(content)
    }

    fn inspector_footer(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let width = self.form.width.read(cx).value();
        let height = self.form.height.read(cx).value();
        let frames = self.form.frames.read(cx).value();
        let seconds = self.form.seconds.read(cx).value();
        let timed =
            self.form.mode.supports_duration() && self.form.workflow.duration_seconds.is_some();
        let spec = if self.form.mode.upscale() || self.form.mode == Mode::RefModBake {
            self.form.mode.name().to_owned()
        } else if self.form.mode == Mode::Image {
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
        } else if self.form.mode.supports_fast() {
            self.form
                .step_select
                .read(cx)
                .selected_value()
                .and_then(|value| value.parse::<u32>().ok())
        } else {
            self.form.steps.read(cx).value().trim().parse::<u32>().ok()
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
