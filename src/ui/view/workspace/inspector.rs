use super::*;
use gpui_kit::component::checkbox::Checkbox;

fn lora_display_name(path: &std::path::Path) -> String {
    crate::download::lora_models()
        .into_iter()
        .find(|model| model.files.iter().any(|file| path.ends_with(&file.path)))
        .map(|model| model.name)
        .or_else(|| {
            path.file_stem()
                .map(|name| name.to_string_lossy().into_owned())
        })
        .unwrap_or_else(|| path.display().to_string())
}

fn lora_trigger(path: &std::path::Path) -> Option<String> {
    crate::download::lora_models()
        .into_iter()
        .find(|model| model.files.iter().any(|file| path.ends_with(&file.path)))
        .map(|model| model.trigger)
}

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
        // Text-to-video has no extra input section for either family.
        if !(self.form.supports_timeline() || self.form.mode == Mode::TextVideo) {
            body = body.child(self.inspector_inputs(cx));
        }
        if self.show_generation_section() {
            body = body.child(self.inspector_generation(cx));
        }
        if !(self.form.mode.upscale() || self.form.mode == Mode::RefModBake) {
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

    fn show_generation_section(&self) -> bool {
        self.sr_mode().is_some() || self.form.supports_post_upscale()
    }

    fn inspector_generation(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let recipe_mode = self.form.supports_fast();
        let post_mode = self.form.supports_post_upscale();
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
                                u.workspace.setup_section = SetupSection::MiniMaxH3;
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

    fn inspector_output(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let open = self.workspace.inspector_output_open;
        let timed = self.form.supports_duration() && self.form.workflow.duration_seconds.is_some();
        let width = self.form.width.read(cx).value();
        let height = self.form.height.read(cx).value();
        let seconds_text = self.form.seconds.read(cx).value();
        let frames_text = self.form.frames.read(cx).value();
        let summary = if self.form.mode == Mode::Image {
            format!("{width}×{height} · {}", tr!("ui.still"))
        } else if timed {
            format!(
                "{width}×{height} · {}",
                tr!("ui.seconds", @sec = seconds_text.as_ref())
            )
        } else {
            format!(
                "{width}×{height} · {}",
                tr!("ui.frames_unit", @n = frames_text.as_ref())
            )
        };

        let mut section = div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .px(px(12.))
            .py(px(9.))
            .border_b_1()
            .border_color(theme.border)
            .child(inspector_collapsible_head(
                "inspector-output-toggle",
                tr!("ui.inspector_output"),
                summary,
                open,
                cx,
                |u, _, cx| {
                    u.workspace.inspector_output_open = !u.workspace.inspector_output_open;
                    cx.notify();
                },
            ));

        if !open {
            return section;
        }

        let selected = seconds_text.trim().parse::<u32>().ok();
        let custom_duration = self.form.custom_duration
            || selected.is_some_and(|seconds| !crate::timed::DURATIONS.contains(&seconds));
        let first_frame_hint = (self.form.mode == Mode::FirstLast)
            .then_some(self.form.first_frame_size)
            .flatten();
        let resolution_header = div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(6.))
            .child(inspector_label(cx, tr!("ui.landscape_resolution")))
            .child(
                div()
                    .text_size(px(9.))
                    .text_color(theme.muted_foreground)
                    .child(tr!(
                        "ui.max_resolution",
                        @value = self.form.family.resolution_hint()
                    )),
            )
            .when_some(first_frame_hint, |row, (img_w, img_h)| {
                row.child(div().text_size(px(9.5)).text_color(theme.link).child(tr!(
                    "ui.first_frame_aspect_hint",
                    @w = img_w,
                    @h = img_h
                )))
            });
        let resolution_row = div()
            .flex()
            .flex_col()
            .gap(px(3.))
            .w_full()
            .child(resolution_header)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .w_full()
                    .child(div().flex_1().min_w(px(108.)).child(inspector_select(
                        Select::new(&self.form.resolution_select).id("resolution-select"),
                        cx,
                    )))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .flex_shrink_0()
                            .child(div().w(px(64.)).child(inspector_input(&self.form.width)))
                            .child(
                                div()
                                    .text_size(px(10.))
                                    .text_color(theme.muted_foreground)
                                    .child("×"),
                            )
                            .child(div().w(px(64.)).child(inspector_input(&self.form.height))),
                    ),
            );
        section = section.child(resolution_row);

        let mut timing_fields: Vec<AnyElement> = Vec::new();
        if timed {
            timing_fields.push(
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
            if custom_duration {
                let unit = tr!("ui.seconds", @sec = "").trim().to_owned();
                timing_fields.push(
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
        } else if !matches!(self.form.mode, Mode::Image | Mode::LongClip) {
            timing_fields.push(
                inspector_field(cx, tr!("ui.frames"), inspector_input(&self.form.frames))
                    .into_any_element(),
            );
        }
        if !timing_fields.is_empty() {
            section = section.child(
                div()
                    .grid()
                    .grid_cols(2)
                    .gap(px(10.))
                    .w_full()
                    .children(timing_fields),
            );
        }
        if self.form.supports_duration() {
            section = if timed {
                section.child(div().pt(px(2.)).child(btn(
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
                section.child(div().pt(px(2.)).child(btn(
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
                            .unwrap_or_else(CanvasPreset::custom);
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
        if self.form.family == ModelFamily::LtxVideo {
            section = section.child(
                div()
                    .pt(px(2.))
                    .text_size(px(9.5))
                    .text_color(theme.muted_foreground)
                    .child(tr!("ltx.hint")),
            );
        }
        if self.form.family == ModelFamily::Wan22 {
            section = section.child(
                div()
                    .pt(px(2.))
                    .text_size(px(9.5))
                    .text_color(theme.muted_foreground)
                    .child(tr!("wan.hint")),
            );
        }
        if self.form.family == ModelFamily::HunyuanVideo15 {
            section = section.child(
                div()
                    .pt(px(2.))
                    .text_size(px(9.5))
                    .text_color(theme.muted_foreground)
                    .child(tr!("hunyuan.hint")),
            );
        }
        section
    }

    fn inspector_sampling(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let open = self.workspace.inspector_sampling_open;
        let seed_text = self.form.seed.read(cx).value();
        let steps_value = if self.form.mode == Mode::ViggleSwap {
            None
        } else if self.form.supports_fast() {
            self.form
                .step_select
                .read(cx)
                .selected_value()
                .and_then(|value| value.parse::<u32>().ok())
        } else {
            self.form.steps.read(cx).value().trim().parse::<u32>().ok()
        };
        let summary = match steps_value {
            Some(steps) => format!("{} · #{seed_text}", tr!("ui.steps_count", @n = steps)),
            None => format!("#{seed_text}"),
        };

        let mut section = div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .px(px(12.))
            .py(px(9.))
            .border_b_1()
            .border_color(theme.border)
            .child(inspector_collapsible_head(
                "inspector-sampling-toggle",
                tr!("ui.inspector_sampling"),
                summary,
                open,
                cx,
                |u, _, cx| {
                    u.workspace.inspector_sampling_open = !u.workspace.inspector_sampling_open;
                    cx.notify();
                },
            ));

        if !open {
            return section;
        }

        if self.form.family == ModelFamily::H3 {
            section = section.child(
                div()
                    .grid()
                    .grid_cols(2)
                    .gap(px(6.))
                    .w_full()
                    .child(btn(
                        "quality-baseline",
                        tr!("ui.quality_baseline"),
                        false,
                        cx,
                        |u, w, cx| {
                            u.apply_quality_baseline(w, cx);
                            cx.notify();
                        },
                    ))
                    .child(btn(
                        "fast-hq-preset",
                        tr!("ui.fast_hq_preset"),
                        false,
                        cx,
                        |u, w, cx| {
                            u.apply_fast_hq_preset(w, cx);
                            cx.notify();
                        },
                    )),
            );
            if self.form.mode == Mode::TextVideo
                && !self.form.fast
                && !self.form.workflow.pih3_dwd
                && !self.form.workflow.fasth3_v2
            {
                let turbo = self.form.workflow.sol_turbo;
                section = section.child(btn(
                    "turbo-preset",
                    tr!("ui.turbo_preset"),
                    turbo,
                    cx,
                    |u, w, cx| u.toggle_turbo_preset(w, cx),
                ));
                if turbo {
                    section = section.child(
                        div()
                            .text_size(px(10.))
                            .text_color(theme.muted_foreground)
                            .child(tr!("ui.turbo_hint")),
                    );
                }
            }
        }

        let mut fields: Vec<AnyElement> = Vec::new();
        if self.form.mode != Mode::ViggleSwap {
            if self.form.supports_fast() {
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
        section.child(
            div()
                .grid()
                .grid_cols(2)
                .gap(px(10.))
                .w_full()
                .children(fields),
        )
    }

    fn show_advanced_section(&self) -> bool {
        true
    }

    fn inspector_advanced(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let show_lora = self.form.supports_lora()
            && !self.form.workflow.pih3_dwd
            && !self.form.workflow.fasth3_v2;
        let mut content = div().flex().flex_col().gap(px(6.));
        if show_lora {
            if let Some(lora) = self.form.lora.clone() {
                let name = lora_display_name(&lora);
                let trigger = lora_trigger(&lora);
                let relative = lora
                    .strip_prefix(&self.settings.models)
                    .unwrap_or(&lora)
                    .display()
                    .to_string();
                let enabled = self.form.lora_enabled;
                let name_color = if enabled {
                    theme.foreground
                } else {
                    theme.muted_foreground
                };
                let mut info = div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .child(
                        div()
                            .text_size(px(11.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(name_color)
                            .truncate()
                            .child(name),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .text_size(px(9.5))
                            .text_color(theme.muted_foreground)
                            .truncate()
                            .child(relative),
                    );
                if let Some(trigger) = trigger {
                    info = info.child(
                        div()
                            .text_size(px(9.5))
                            .text_color(theme.muted_foreground)
                            .child(tr!("ui.lora_trigger", trigger.as_str())),
                    );
                }
                let controls = div()
                    .flex_shrink_0()
                    .flex()
                    .flex_col()
                    .items_end()
                    .gap(px(5.))
                    .child(
                        badge(cx, tr!("ui.lora_change"))
                            .id(format!("pick-{:?}", Slot::Lora))
                            .cursor_pointer()
                            .hover(move |s| s.bg(theme.button_secondary_hover))
                            .on_click(cx.listener(|u, _, w, cx| u.choose(Slot::Lora, w, cx))),
                    )
                    .child(
                        Checkbox::new("lora-enabled")
                            .checked(enabled)
                            .accessibility_label(tr!("ui.lora_enabled"))
                            .on_click(cx.listener(|u, checked: &bool, _, cx| {
                                u.form.lora_enabled = *checked;
                                cx.notify();
                            })),
                    );
                let card = div()
                    .flex()
                    .flex_col()
                    .gap(px(5.))
                    .w_full()
                    .py(px(8.))
                    .border_t_1()
                    .border_b_1()
                    .border_color(theme.border)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(5.))
                            .child(glyph(IconName::Sparkles, 12., theme.link))
                            .child(
                                div()
                                    .text_size(px(9.5))
                                    .text_color(theme.muted_foreground)
                                    .child(tr!("ui.lora_inventory")),
                            )
                            .child(div().flex_1())
                            .child(badge(cx, tr!("ui.lora_optional"))),
                    )
                    .child(
                        div()
                            .flex()
                            .items_start()
                            .gap(px(10.))
                            .child(info)
                            .child(controls),
                    );
                content = content.child(card);
            } else {
                content = content.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .w_full()
                        .py(px(8.))
                        .border_t_1()
                        .border_b_1()
                        .border_color(theme.border)
                        .child(glyph(IconName::Sparkles, 12., theme.muted_foreground))
                        .child(
                            div()
                                .flex_1()
                                .flex()
                                .flex_col()
                                .gap(px(2.))
                                .child(
                                    div()
                                        .text_size(px(10.))
                                        .text_color(theme.muted_foreground)
                                        .child(tr!("ui.lora_none")),
                                )
                                .child(
                                    div()
                                        .text_size(px(9.))
                                        .text_color(theme.muted_foreground)
                                        .child(tr!("ui.lora_help")),
                                ),
                        )
                        .child(btn(
                            format!("pick-{:?}", Slot::Lora),
                            tr!("ui.choose_lora"),
                            false,
                            cx,
                            |u, w, cx| u.choose(Slot::Lora, w, cx),
                        )),
                );
            }
        } else {
            content = content.child(label(cx, tr!("ui.lora_unsupported")));
        }
        let dwd_active = self.form.workflow.pih3_dwd;
        let v2_active = self.form.workflow.fasth3_v2;
        if self.form.family.supports_attention_tuning(self.form.mode) && !v2_active {
            let sol_enabled = self.form.workflow.attention == crate::model::AttentionMode::Sol;
            let veda_enabled = self.form.workflow.attention == crate::model::AttentionMode::Veda;
            let veda_present = backend::file(&self.settings.models.join(backend::VEDA));
            let int8_enabled = self.form.workflow.attention_int8;
            let draft_enabled = self.form.workflow.draft_steps > 0;
            let renoise_enabled = self.form.workflow.sampler == crate::model::SamplerMode::Renoise;
            let mut accel = div().flex().flex_col().gap(px(5.)).pt(px(4.));
            if !self.form.fast {
                accel = accel.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.))
                        .child(
                            div()
                                .text_size(px(10.5))
                                .text_color(theme.foreground)
                                .child(tr!("ui.attention_sol")),
                        )
                        .child(
                            Checkbox::new("attention-sol")
                                .checked(sol_enabled)
                                .accessibility_label(tr!("ui.attention_sol"))
                                .on_click(cx.listener(|u, checked: &bool, _, cx| {
                                    u.form.workflow.sol_turbo = false;
                                    u.form.workflow.attention = if *checked {
                                        crate::model::AttentionMode::Sol
                                    } else {
                                        crate::model::AttentionMode::Auto
                                    };
                                    cx.notify();
                                })),
                        ),
                );
                if self.form.family.supports_veda(self.form.mode) && !dwd_active {
                    accel = accel.child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(8.))
                            .child(
                                div()
                                    .text_size(px(10.5))
                                    .text_color(theme.foreground)
                                    .child(tr!("ui.attention_veda")),
                            )
                            .child(
                                Checkbox::new("attention-veda")
                                    .checked(veda_enabled)
                                    .accessibility_label(tr!("ui.attention_veda"))
                                    .on_click(cx.listener(|u, checked: &bool, _, cx| {
                                        u.form.workflow.sol_turbo = false;
                                        u.form.workflow.attention = if *checked {
                                            crate::model::AttentionMode::Veda
                                        } else {
                                            crate::model::AttentionMode::Auto
                                        };
                                        cx.notify();
                                    })),
                            ),
                    );
                    if veda_enabled && !veda_present {
                        accel = accel.child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(6.))
                                .child(inspector_label(cx, tr!("ui.veda_missing")))
                                .child(btn(
                                    "download-veda-predictor",
                                    tr!("ui.download"),
                                    false,
                                    cx,
                                    |u, _, cx| {
                                        u.workspace.setup_section = SetupSection::MiniMaxH3;
                                        u.download_weight(backend::VEDA, cx);
                                        u.open_aux(Page::Setup, cx);
                                    },
                                )),
                        );
                    }
                    if veda_enabled {
                        let w = self
                            .form
                            .width
                            .read(cx)
                            .value()
                            .trim()
                            .parse::<u32>()
                            .unwrap_or(0);
                        let h = self
                            .form
                            .height
                            .read(cx)
                            .value()
                            .trim()
                            .parse::<u32>()
                            .unwrap_or(0);
                        let ratio_ok =
                            h > 0 && ((w as f32 / h as f32) - (16.0 / 9.0)).abs() <= 0.25;
                        let size_ok = u64::from(w) * u64::from(h) >= 896 * 512;
                        if self.form.mode != Mode::TextVideo || !ratio_ok || !size_ok {
                            accel = accel.child(
                                div()
                                    .flex()
                                    .items_start()
                                    .gap(px(5.))
                                    .px(px(6.))
                                    .py(px(4.))
                                    .rounded(px(4.))
                                    .bg(theme.warning.opacity(0.10))
                                    .border_1()
                                    .border_color(theme.warning.opacity(0.35))
                                    .child(glyph(IconName::TriangleAlert, 11., theme.warning))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .text_size(px(9.5))
                                            .text_color(theme.warning)
                                            .child(tr!("ui.veda_canvas_hint")),
                                    ),
                            );
                        }
                    }
                }
            }
            accel = accel.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_size(px(10.5))
                            .text_color(theme.foreground)
                            .child(tr!("ui.attention_int8")),
                    )
                    .child(
                        Checkbox::new("attention-int8")
                            .checked(int8_enabled)
                            .accessibility_label(tr!("ui.attention_int8"))
                            .on_click(cx.listener(|u, checked: &bool, _, cx| {
                                u.form.workflow.attention_int8 = *checked;
                                cx.notify();
                            })),
                    ),
            );
            if self.form.family.supports_renoise(self.form.mode) && !dwd_active {
                accel = accel.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.))
                        .child(
                            div()
                                .text_size(px(10.5))
                                .text_color(theme.foreground)
                                .child(tr!("ui.sampler_renoise")),
                        )
                        .child(
                            Checkbox::new("sampler-renoise")
                                .checked(renoise_enabled)
                                .accessibility_label(tr!("ui.sampler_renoise"))
                                .on_click(cx.listener(|u, checked: &bool, _, cx| {
                                    u.form.workflow.sampler = if *checked {
                                        crate::model::SamplerMode::Renoise
                                    } else {
                                        crate::model::SamplerMode::Euler
                                    };
                                    cx.notify();
                                })),
                        ),
                );
            }
            if self.form.family.supports_draft_steps(self.form.mode)
                && !self.form.fast
                && !dwd_active
            {
                accel = accel.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.))
                        .child(
                            div()
                                .text_size(px(10.5))
                                .text_color(theme.foreground)
                                .child(tr!("ui.draft_upscale")),
                        )
                        .child(
                            Checkbox::new("draft-upscale")
                                .checked(draft_enabled)
                                .accessibility_label(tr!("ui.draft_upscale"))
                                .on_click(cx.listener(|u, checked: &bool, _, cx| {
                                    if *checked {
                                        let steps = u
                                            .form
                                            .steps
                                            .read(cx)
                                            .value()
                                            .trim()
                                            .parse::<u32>()
                                            .unwrap_or(16);
                                        u.form.workflow.draft_steps = ((steps * 5) / 8)
                                            .clamp(1, steps.saturating_sub(1).max(1));
                                    } else {
                                        u.form.workflow.draft_steps = 0;
                                    }
                                    cx.notify();
                                })),
                        ),
                );
            }
            content = content.child(accel);
        }
        if self.form.family == ModelFamily::LtxVideo {
            let pipeline = self.form.workflow.ltx_pipeline;
            let low_ram = self.form.workflow.ltx_low_ram;
            let refine_audio = self.form.workflow.ltx_refine_audio;
            let mut ltx = div().flex().flex_col().gap(px(5.)).pt(px(4.));
            ltx = ltx.child(
                div()
                    .text_size(px(10.5))
                    .text_color(theme.foreground)
                    .child(tr!("ui.ltx_pipeline")),
            );
            let mut choices = div().flex().flex_wrap().gap(px(4.));
            for (option, label) in [
                (
                    crate::model::LtxPipeline::OneStage,
                    "ui.ltx_pipeline_one_stage",
                ),
                (
                    crate::model::LtxPipeline::TwoStage,
                    "ui.ltx_pipeline_two_stage",
                ),
                (
                    crate::model::LtxPipeline::TwoStagesHq,
                    "ui.ltx_pipeline_two_stages_hq",
                ),
                (
                    crate::model::LtxPipeline::Distilled,
                    "ui.ltx_pipeline_distilled",
                ),
            ] {
                choices = choices.child(btn(
                    format!("ltx-pipeline-{label}"),
                    tr!(label),
                    pipeline == option,
                    cx,
                    move |u, w, cx| {
                        u.form.workflow.ltx_pipeline = option;
                        if option != crate::model::LtxPipeline::TwoStage {
                            u.form.workflow.ltx_refine_audio = false;
                        }
                        let steps = match option {
                            crate::model::LtxPipeline::OneStage
                            | crate::model::LtxPipeline::TwoStage => crate::ltx::DEFAULT_STEPS,
                            crate::model::LtxPipeline::TwoStagesHq => 15,
                            crate::model::LtxPipeline::Distilled => 8,
                        };
                        u.form.steps = field(steps, w, cx);
                        cx.notify();
                    },
                ));
            }
            ltx = ltx.child(choices).child(
                div()
                    .text_size(px(9.))
                    .text_color(theme.muted_foreground)
                    .child(tr!("ui.ltx_pipeline_help")),
            );
            ltx = ltx.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_size(px(10.5))
                            .text_color(theme.foreground)
                            .child(tr!("ui.ltx_low_ram")),
                    )
                    .child(
                        Checkbox::new("ltx-low-ram")
                            .checked(low_ram)
                            .accessibility_label(tr!("ui.ltx_low_ram"))
                            .on_click(cx.listener(|u, checked: &bool, _, cx| {
                                u.form.workflow.ltx_low_ram = *checked;
                                cx.notify();
                            })),
                    ),
            );
            if pipeline == crate::model::LtxPipeline::TwoStage {
                ltx = ltx.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.))
                        .child(
                            div()
                                .text_size(px(10.5))
                                .text_color(theme.foreground)
                                .child(tr!("ui.ltx_refine_audio")),
                        )
                        .child(
                            Checkbox::new("ltx-refine-audio")
                                .checked(refine_audio)
                                .accessibility_label(tr!("ui.ltx_refine_audio"))
                                .on_click(cx.listener(|u, checked: &bool, _, cx| {
                                    u.form.workflow.ltx_refine_audio = *checked;
                                    cx.notify();
                                })),
                        ),
                );
            }
            if pipeline != crate::model::LtxPipeline::Distilled {
                ltx = ltx.child(inspector_field(
                    cx,
                    tr!("ui.negative_prompt"),
                    inspector_input(&self.form.ltx_negative),
                ));
            }
            content = content.child(ltx);
        }
        if matches!(
            self.form.family,
            ModelFamily::Wan22 | ModelFamily::HunyuanVideo15
        ) {
            content = content.child(inspector_field(
                cx,
                tr!("ui.ltx_negative_prompt"),
                inspector_input(&self.form.ltx_negative),
            ));
        }
        let open = self.workspace.inspector_advanced_open;
        let mut active_tags: Vec<&str> = Vec::new();
        if dwd_active {
            active_tags.push("pi-H3 DWD");
        }
        if show_lora && !dwd_active && self.form.lora_enabled && self.form.lora.is_some() {
            active_tags.push("LoRA");
        }
        if self.form.family.supports_attention_tuning(self.form.mode) {
            if !self.form.fast {
                match self.form.workflow.attention {
                    crate::model::AttentionMode::Sol => active_tags.push("Sol"),
                    crate::model::AttentionMode::Veda => active_tags.push("Veda"),
                    crate::model::AttentionMode::Auto => {}
                }
            }
            if self.form.workflow.attention_int8 {
                active_tags.push("INT8");
            }
            if self.form.family.supports_renoise(self.form.mode)
                && self.form.workflow.sampler == crate::model::SamplerMode::Renoise
            {
                active_tags.push("Renoise");
            }
            if !self.form.fast
                && self.form.family.supports_draft_steps(self.form.mode)
                && self.form.workflow.draft_steps > 0
            {
                active_tags.push(tr!("ui.draft_short"));
            }
        }
        let summary = if active_tags.is_empty() {
            tr!("ui.inspector_advanced_meta").to_owned()
        } else {
            active_tags.join(" · ")
        };
        div()
            .flex()
            .flex_col()
            .gap(px(5.))
            .px(px(12.))
            .py(px(9.))
            .child(inspector_collapsible_head(
                "inspector-advanced-toggle",
                tr!("ui.inspector_advanced"),
                summary,
                open,
                cx,
                |u, _, cx| {
                    u.workspace.inspector_advanced_open = !u.workspace.inspector_advanced_open;
                    cx.notify();
                },
            ))
            .when(open, |section| section.child(content))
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
        } else if self.form.supports_fast() {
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

#[cfg(test)]
mod tests {
    use super::{lora_display_name, lora_trigger};
    use std::path::Path;

    #[test]
    fn catalog_lora_uses_its_display_name() {
        let model = &crate::download::lora_models()[0];
        let file = Path::new("/models").join(&model.files[0].path);
        assert_eq!(lora_display_name(&file), model.name);
        assert_eq!(
            lora_display_name(Path::new("/tmp/custom.safetensors")),
            "custom"
        );
        assert_eq!(lora_trigger(&file).as_deref(), Some(model.trigger.as_str()));
        assert!(lora_trigger(Path::new("/tmp/custom.safetensors")).is_none());
    }
}
