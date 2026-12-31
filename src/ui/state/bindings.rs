use super::*;

impl Studio {
    fn select_duration(&mut self, value: &str, window: &mut Window, cx: &mut Context<Self>) {
        if value != "5" {
            self.form.workflow.sol_turbo = false;
        }
        if value == "custom" {
            self.form.custom_duration = true;
            if self
                .form
                .seconds
                .read(cx)
                .value()
                .trim()
                .parse::<u32>()
                .is_err()
            {
                self.form.seconds = field(5, window, cx);
            }
            let focus = self.form.seconds.read(cx).focus_handle(cx);
            window.focus(&focus, cx);
        } else if let Ok(seconds) = value.parse::<u32>() {
            self.form.custom_duration = false;
            self.form.seconds = field(seconds, window, cx);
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
                if self.form.workflow.duration_seconds.is_some_and(|s| s > 5) {
                    self.form.workflow.duration_seconds = Some(5);
                    self.form.custom_duration = false;
                    self.form.seconds = field(5, window, cx);
                    self.form.duration_select.update(cx, |state, cx| {
                        state.set_selected_value(&"5".to_owned(), window, cx);
                    });
                }
                if self.form.workflow.duration_seconds.is_none()
                    && self
                        .form
                        .frames
                        .read(cx)
                        .value()
                        .trim()
                        .parse::<u32>()
                        .is_ok_and(|f| f > 124)
                {
                    self.form.frames = field(124, window, cx);
                }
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
        cx.notify();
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
                        this.form.workflow.helper = value.and_then(crate::upscale::built_helper);
                        cx.notify();
                    }
                }
            },
        );
        let width_subscription = cx.subscribe_in(
            &form.width,
            w,
            |this, _, event: &InputEvent, window, cx| match event {
                InputEvent::Change => this.on_canvas_dimension_edited(true, false, window, cx),
                InputEvent::Blur | InputEvent::PressEnter { .. } => {
                    this.on_canvas_dimension_edited(true, true, window, cx)
                }
                InputEvent::Focus => {}
            },
        );
        let height_subscription = cx.subscribe_in(
            &form.height,
            w,
            |this, _, event: &InputEvent, window, cx| match event {
                InputEvent::Change => this.on_canvas_dimension_edited(false, false, window, cx),
                InputEvent::Blur | InputEvent::PressEnter { .. } => {
                    this.on_canvas_dimension_edited(false, true, window, cx)
                }
                InputEvent::Focus => {}
            },
        );
        vec![
            family_subscription,
            mode_subscription,
            duration_subscription,
            resolution_subscription,
            recipe_subscription,
            post_subscription,
            width_subscription,
            height_subscription,
        ]
    }
}
