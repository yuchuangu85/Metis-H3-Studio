use super::*;

fn bind_frames(form: &GenerationForm, w: &mut Window, cx: &mut Context<Studio>) -> Subscription {
    cx.subscribe_in(
        &form.frames,
        w,
        |this, _, event: &InputEvent, window, cx| match event {
            InputEvent::Change => this.clamp_frames(false, window, cx),
            InputEvent::Blur | InputEvent::PressEnter { .. } => {
                this.clamp_frames(true, window, cx);
            }
            InputEvent::Focus => {}
        },
    )
}

fn bind_seconds(form: &GenerationForm, w: &mut Window, cx: &mut Context<Studio>) -> Subscription {
    cx.subscribe_in(
        &form.seconds,
        w,
        |this, _, event: &InputEvent, window, cx| {
            if matches!(event, InputEvent::Blur | InputEvent::PressEnter { .. }) {
                this.clamp_custom_seconds(window, cx);
            }
        },
    )
}

fn bind_step_select(
    form: &GenerationForm,
    w: &mut Window,
    cx: &mut Context<Studio>,
) -> Subscription {
    cx.subscribe_in(
        &form.step_select,
        w,
        |this, _, event: &SelectEvent<SearchableVec<StepChoice>>, window, cx| {
            if let SelectEvent::Confirm(Some(value)) = event {
                this.form.steps.update(cx, |state, cx| {
                    state.set_value(value.clone(), window, cx);
                });
                cx.notify();
            }
        },
    )
}

fn bind_dimension(
    input: &Entity<InputState>,
    is_width: bool,
    w: &mut Window,
    cx: &mut Context<Studio>,
) -> Subscription {
    cx.subscribe_in(
        input,
        w,
        move |this, _, event: &InputEvent, window, cx| match event {
            InputEvent::Change => this.on_canvas_dimension_edited(is_width, false, window, cx),
            InputEvent::Blur | InputEvent::PressEnter { .. } => {
                this.on_canvas_dimension_edited(is_width, true, window, cx)
            }
            InputEvent::Focus => {}
        },
    )
}

impl Studio {
    fn select_duration(&mut self, value: &str, window: &mut Window, cx: &mut Context<Self>) {
        if value != "5" {
            self.form.workflow.sol_turbo = false;
        }
        let max = self.form.max_duration_seconds();
        if value == "custom" {
            if !self
                .form
                .family
                .allows_custom_duration(self.form.mode, &self.form.workflow)
            {
                self.refresh_duration_items(window, cx);
                return;
            }
            self.form.custom_duration = true;
            let parsed = self
                .form
                .seconds
                .read(cx)
                .value()
                .trim()
                .parse::<u32>()
                .ok();
            let next = parsed.map(|s| max.map_or(s, |m| s.min(m))).unwrap_or(5);
            self.set_seconds_value(next, window, cx);
            let focus = self.form.seconds.read(cx).focus_handle(cx);
            window.focus(&focus, cx);
        } else if let Ok(seconds) = value.parse::<u32>() {
            let seconds = max.map_or(seconds, |max| seconds.min(max));
            self.form.custom_duration = false;
            self.set_seconds_value(seconds, window, cx);
            self.form.duration_select.update(cx, |state, cx| {
                state.set_selected_value(&seconds.to_string(), window, cx);
            });
            if seconds > ModelFamily::SINGLE_PASS_MAX_SECONDS {
                self.form.workflow.draft_steps = 0;
            }
        }
        cx.notify();
    }

    fn select_recipe(&mut self, value: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.form.workflow.sol_turbo = false;
        let use_dwd = self.form.family.supports_pih3_dwd(self.form.mode) && value == "pih3_dwd";
        let use_v2 = self.form.family.supports_fasth3_v2(self.form.mode) && value == "fasth3_v2";
        self.form.workflow.pih3_dwd = use_dwd;
        self.form.workflow.fasth3_v2 = use_v2;
        self.form.fast = self.form.supports_fast() && value == "fasth3";
        let steps = if use_dwd {
            4
        } else if use_v2 {
            8
        } else {
            self.form.mode.recipe_steps(self.form.fast)
        };
        self.form.sync_steps(steps, window, cx);
        self.form.steps = field(steps, window, cx);
        if use_dwd || use_v2 {
            self.form.workflow.draft_steps = 0;
            self.form.workflow.sampler = crate::model::SamplerMode::Euler;
            if use_dwd {
                self.form.workflow.joint_window = false;
                if self.form.workflow.attention == crate::model::AttentionMode::Veda {
                    self.form.workflow.attention = crate::model::AttentionMode::Auto;
                }
                self.constrain_dwd_recipe(window, cx);
            } else {
                self.form.workflow.attention = crate::model::AttentionMode::Auto;
            }
            self.form.lora = None;
            self.form.lora_enabled = false;
        } else if self.form.fast {
            self.form.lora = None;
            self.form.lora_enabled = false;
        } else if self.form.lora.is_none() {
            self.form.lora = downloaded_lora(&self.settings.models);
            self.form.lora_enabled = false;
        }
        self.refresh_duration_items(window, cx);
        self.sync_recipe(window, cx);
        cx.notify();
    }

    fn constrain_dwd_recipe(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.form.workflow.duration_seconds.is_some() {
            let max_shot = ModelFamily::SINGLE_PASS_MAX_TIMED_SECONDS;
            let seconds = self
                .form
                .seconds
                .read(cx)
                .value()
                .trim()
                .parse::<u32>()
                .ok()
                .or(self.form.workflow.duration_seconds)
                .unwrap_or(5);
            if seconds > max_shot {
                let prompt = self.form.prompt.read(cx).value().to_string();
                let timeline_ok = self.form.mode == Mode::TextVideo
                    && crate::timeline::parse(&prompt).is_ok_and(|shots| {
                        !shots.is_empty()
                            && shots.last().is_some_and(|last| last.end == seconds)
                            && shots.iter().all(|shot| shot.end - shot.start <= max_shot)
                    });
                let next = if timeline_ok { seconds } else { max_shot };
                self.form.workflow.duration_seconds = Some(next);
                self.sync_duration(next, window, cx);
            }
        }
        if self.form.workflow.duration_seconds.is_none() {
            self.clamp_frames(true, window, cx);
        }
    }

    pub(super) fn bind_form(
        form: &GenerationForm,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<Subscription> {
        let family_subscription = cx.subscribe_in(
            &form.family_select,
            w,
            |this, _, event: &SelectEvent<SearchableVec<FamilyChoice>>, window, cx| {
                if let SelectEvent::Confirm(Some(family)) = event {
                    this.set_family(*family, window, cx);
                }
            },
        );
        let mode_subscription = cx.subscribe_in(
            &form.mode_select,
            w,
            |this, _, event: &SelectEvent<SearchableVec<ModeChoice>>, window, cx| {
                if let SelectEvent::Confirm(Some(mode)) = event {
                    this.mode(*mode, window, cx);
                }
            },
        );
        let duration_subscription = cx.subscribe_in(
            &form.duration_select,
            w,
            |this, _, event: &SelectEvent<SearchableVec<DurationChoice>>, window, cx| {
                if let SelectEvent::Confirm(Some(value)) = event {
                    this.select_duration(value, window, cx);
                }
            },
        );
        let resolution_subscription = cx.subscribe_in(
            &form.resolution_select,
            w,
            |this, _, event: &SelectEvent<SearchableVec<ResolutionChoice>>, window, cx| {
                if let SelectEvent::Confirm(Some(value)) = event {
                    this.apply_resolution(*value, window, cx);
                }
            },
        );
        let recipe_subscription = cx.subscribe_in(
            &form.recipe_select,
            w,
            |this, _, event: &SelectEvent<SearchableVec<RecipeChoice>>, window, cx| {
                if let SelectEvent::Confirm(Some(value)) = event {
                    this.select_recipe(value, window, cx);
                }
            },
        );
        let post_subscription = cx.subscribe_in(
            &form.post_select,
            w,
            |this, _, event: &SelectEvent<SearchableVec<PostChoice>>, _, cx| {
                if let SelectEvent::Confirm(Some(value)) = event {
                    let value = *value;
                    if this.form.workflow.post_upscale != value {
                        this.form.workflow.post_upscale = value;
                        this.form.workflow.weights = None;
                        this.form.detected_seed_fp16 = None;
                        this.form.workflow.helper = value.and_then(crate::upscale::built_helper);
                        cx.notify();
                    }
                }
            },
        );
        vec![
            family_subscription,
            mode_subscription,
            duration_subscription,
            resolution_subscription,
            recipe_subscription,
            post_subscription,
            bind_dimension(&form.width, true, w, cx),
            bind_dimension(&form.height, false, w, cx),
            bind_frames(form, w, cx),
            bind_seconds(form, w, cx),
            bind_step_select(form, w, cx),
        ]
    }
}
