use super::rules::{ModeRecipe, manual_canvas_for_timed, mode_duration, mode_preset, mode_recipe};
use super::*;

impl GenerationForm {
    fn mode_steps(&self, cx: &Context<Studio>) -> Option<u32> {
        if self.has_recipe_step_constraint()
            && let Some(steps) = self
                .step_select
                .read(cx)
                .selected_value()
                .and_then(|s| s.parse().ok())
        {
            return Some(steps);
        }
        self.steps.read(cx).value().trim().parse().ok()
    }
}

impl Studio {
    pub(in crate::ui) fn mode(&mut self, m: Mode, w: &mut Window, cx: &mut Context<Self>) {
        // Gallery shortcuts can invoke standalone upscale or RefMod even when
        // the current generator only exposes video modes in its selector.
        if !self.form.family.supports_mode(m) {
            self.set_family(ModelFamily::H3, w, cx);
            if !self.form.family.supports_mode(m) {
                return;
            }
        }
        if m == self.form.mode {
            return;
        }
        self.suspend_brush(cx);
        let family = self.form.family;
        let was_timed = self.form.workflow.duration_seconds.is_some();
        let number = |input: &Entity<InputState>| input.read(cx).value().trim().parse::<u32>().ok();
        let previous_seconds = number(&self.form.seconds);
        let previous_preset = self
            .form
            .resolution_select
            .read(cx)
            .selected_value()
            .copied()
            .unwrap_or_else(|| CanvasPreset::standard(Resolution::default()));
        let manual = match (
            was_timed,
            family.supports_timeline(m),
            previous_preset.resolution,
        ) {
            (false, true, Some(_)) => number(&self.form.width)
                .zip(number(&self.form.height))
                .zip(number(&self.form.frames))
                .map(|((width, height), frames)| (width, height, frames)),
            _ => None,
        };
        let timed_seconds = mode_duration(
            family,
            m,
            was_timed,
            previous_seconds,
            previous_preset,
            manual,
        );
        let recipe = mode_recipe(
            family,
            self.form.mode,
            m,
            self.form.fast,
            &self.form.workflow,
            self.form.mode_steps(cx),
        );

        if was_timed
            && !family.supports_duration(m)
            && let Some(seconds) = previous_seconds
        {
            self.restore_manual_canvas(previous_preset, seconds, w, cx);
        }
        self.reset_mode_workflow(m, recipe, w, cx);
        self.apply_mode_canvas(previous_preset, timed_seconds, w, cx);
    }

    fn apply_mode_canvas(
        &mut self,
        previous_preset: CanvasPreset,
        timed_seconds: Option<u32>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (family, m) = (self.form.family, self.form.mode);
        let draft_size = (m == Mode::Repaint && self.mask_editor.unsaved)
            .then_some(self.mask_editor.output_size)
            .flatten();
        let selected = if let Some((width, height)) = draft_size {
            self.matching_resolution_preset(width, height, false)
        } else {
            mode_preset(
                m,
                previous_preset,
                &Self::resolution_presets(family, m, None),
            )
        };
        self.form.resolution_select.update(cx, |state, cx| {
            state.set_items(Self::resolution_options(family, m, None), w, cx);
            state.set_selected_value(&selected, w, cx);
        });
        if let Some(seconds) = timed_seconds {
            let seconds = self
                .form
                .max_duration_seconds()
                .map_or(seconds, |max| seconds.min(max));
            self.form.workflow.duration_seconds = Some(seconds);
            self.sync_duration(seconds, w, cx);
            self.set_frames_value(seconds * 24, w, cx);
        }
        if m == Mode::FirstLast {
            if !self.form.family.supports_last_frame(m) {
                self.form.last = None;
            }
            if let Some(first) = self.form.first.clone() {
                self.sync_first_frame_resolution(&first, w, cx);
                return;
            }
        }
        self.form.first_frame_size = None;
        if let Some((width, height)) = draft_size {
            self.set_canvas_size(width, height, w, cx);
        } else if !selected.is_custom() {
            let timed = self.form.workflow.duration_seconds.is_some();
            let (width, height) = selected.size(timed);
            self.set_canvas_size(width, height, w, cx);
        }
        cx.notify()
    }

    fn restore_manual_canvas(
        &mut self,
        preset: CanvasPreset,
        seconds: u32,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if preset.is_custom() {
            if let Ok(frames) = crate::timed::grid_frames(seconds) {
                self.set_frames_value(frames, w, cx);
            }
        } else if let Some((width, height, frames)) =
            manual_canvas_for_timed(seconds, preset.resolution.unwrap_or_default())
        {
            self.set_canvas_size(width, height, w, cx);
            self.set_frames_value(frames, w, cx);
        }
    }

    fn reset_mode_workflow(
        &mut self,
        m: Mode,
        recipe: ModeRecipe,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let ModeRecipe {
            fast,
            steps,
            mut workflow,
        } = recipe;
        self.form.fast = fast;
        self.form.steps = field(steps, w, cx);
        self.form.post_select.update(cx, |state, cx| {
            state.set_selected_value(&None, w, cx);
        });
        self.form.lora =
            if !workflow.pih3_dwd && !workflow.fasth3_v2 && self.form.family.supports_lora(m, fast)
            {
                downloaded_lora(&self.settings.models)
            } else {
                None
            };
        // Auto-selected LoRAs stay off until the user ticks the checkbox.
        self.form.lora_enabled = false;
        self.form.refs.clear();
        workflow.helper = crate::upscale::built_helper(m);
        self.form.workflow = workflow;
        self.form.detected_seed_fp16 = None;
        self.form.custom_duration = false;
        self.form.pins = field("", w, cx);
        self.form.window_frames = field(self.form.workflow.window, w, cx);
        self.form.overlap = field(self.form.workflow.overlap, w, cx);
        if matches!(m, Mode::ViggleSwap | Mode::Replace)
            && self.form.prompt.read(cx).value().trim().is_empty()
        {
            self.form.prompt = prompt(tr!("state.default_swap_prompt").into(), w, cx);
        }
        self.models.download_review = None;
        self.form.mode = m;
        if m == Mode::Repaint && self.mask_editor.unsaved {
            self.form.workflow.source = self.mask_editor.source_key.clone();
            self.mask_editor.active = true;
            self.schedule_mask_preview(cx);
        }
        self.form.sync_steps(steps, w, cx);
        self.sync_recipe(w, cx);
        self.form.mode_select.update(cx, |state, cx| {
            state.set_selected_value(&m, w, cx);
        });
    }
}
