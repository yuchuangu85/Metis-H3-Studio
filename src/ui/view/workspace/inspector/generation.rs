use super::*;

impl Studio {
    pub(super) fn show_generation_section(&self) -> bool {
        self.sr_mode().is_some() || self.form.supports_post_upscale()
    }

    pub(super) fn inspector_generation(&self, cx: &Context<Self>) -> Div {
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
            let any_recipe_missing = (!patch_present && self.form.supports_fast())
                || (!self.models.pih3_dwd_patch
                    && self.form.family.supports_pih3_dwd(self.form.mode))
                || (!self.models.fasth3_v2_model
                    && self.form.family.supports_fasth3_v2(self.form.mode));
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
            } else if any_recipe_missing {
                rows = rows.child(
                    div()
                        .pl(px(78.))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(6.))
                        .child(inline_hint(cx, tr!("ui.recipe_weights_hint")))
                        .child(btn(
                            "open-h3-weights",
                            tr!("ui.engine_models"),
                            false,
                            cx,
                            |u, _, cx| {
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

    pub(super) fn inspector_steps(&self, cx: &Context<Self>) -> Option<u32> {
        if self.form.has_recipe_step_constraint() {
            self.form
                .step_select
                .read(cx)
                .selected_value()
                .and_then(|value| value.parse::<u32>().ok())
        } else {
            self.form.steps.read(cx).value().trim().parse::<u32>().ok()
        }
    }

    pub(super) fn inspector_sampling(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let open = self.workspace.inspector_sampling_open;
        let seed_text = self.form.seed.read(cx).value();
        let steps_value = if self.form.mode == Mode::ViggleSwap {
            None
        } else {
            self.inspector_steps(cx)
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

        if self.form.family.supports_quality_presets(self.form.mode) {
            section = self.quality_controls(section, cx);
        }
        section.child(self.sampling_fields(cx))
    }

    fn quality_controls(&self, mut section: Div, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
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
        section
    }

    fn sampling_fields(&self, cx: &Context<Self>) -> Div {
        let mut fields: Vec<AnyElement> = Vec::new();
        if self.form.mode != Mode::ViggleSwap {
            if self.form.has_recipe_step_constraint() {
                let fixed_steps = self.form.fast || self.form.workflow.fasth3_v2;
                let mut field = inspector_field(
                    cx,
                    tr!("ui.sampling_steps"),
                    inspector_select(
                        Select::new(&self.form.step_select)
                            .id("steps-select")
                            .disabled(fixed_steps),
                        cx,
                    ),
                );
                if fixed_steps {
                    field = field.child(inline_hint(cx, tr!("ui.steps_fixed_by_recipe")));
                }
                fields.push(field.into_any_element());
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
        div()
            .grid()
            .grid_cols(2)
            .gap(px(10.))
            .w_full()
            .children(fields)
    }
}
