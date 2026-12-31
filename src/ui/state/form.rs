use super::*;
use crate::timed::Resolution;

mod canvas;
mod family;
mod mode;
mod presets;
mod request;
mod rules;
#[cfg(test)]
mod tests;

pub(in crate::ui) struct GenerationForm {
    pub(in crate::ui) custom_duration: bool,
    pub(in crate::ui) first_frame_size: Option<(u32, u32)>,
    pub(in crate::ui) syncing_size: bool,
    pub(in crate::ui) mode: Mode,
    pub(in crate::ui) family: ModelFamily,
    pub(in crate::ui) workflow: crate::model::Options,
    pub(in crate::ui) window_frames: Entity<InputState>,
    pub(in crate::ui) overlap: Entity<InputState>,
    pub(in crate::ui) pins: Entity<InputState>,
    pub(in crate::ui) ltx_negative: Entity<InputState>,
    pub(in crate::ui) prompt: Entity<TextareaState>,
    pub(in crate::ui) width: Entity<InputState>,
    pub(in crate::ui) height: Entity<InputState>,
    pub(in crate::ui) frames: Entity<InputState>,
    pub(in crate::ui) seconds: Entity<InputState>,
    pub(in crate::ui) steps: Entity<InputState>,
    pub(in crate::ui) step_select: Entity<SelectState<SearchableVec<StepChoice>>>,
    pub(in crate::ui) mode_select: Entity<SelectState<SearchableVec<ModeChoice>>>,
    pub(in crate::ui) family_select: Entity<SelectState<SearchableVec<FamilyChoice>>>,
    pub(in crate::ui) recipe_select: Entity<SelectState<SearchableVec<RecipeChoice>>>,
    pub(in crate::ui) post_select: Entity<SelectState<SearchableVec<PostChoice>>>,
    pub(in crate::ui) duration_select: Entity<SelectState<SearchableVec<DurationChoice>>>,
    pub(in crate::ui) resolution_select: Entity<SelectState<SearchableVec<ResolutionChoice>>>,
    pub(in crate::ui) seed: Entity<InputState>,
    pub(in crate::ui) first: Option<PathBuf>,
    pub(in crate::ui) last: Option<PathBuf>,
    pub(in crate::ui) refs: Vec<PathBuf>,
    pub(in crate::ui) fast: bool,
    pub(in crate::ui) lora: Option<PathBuf>,
    pub(in crate::ui) lora_enabled: bool,
    pub(in crate::ui) mask_job: u64,
    pub(in crate::ui) _subscriptions: Vec<Subscription>,
}

impl GenerationForm {
    pub(super) fn sync_steps(&self, steps: u32, w: &mut Window, cx: &mut Context<Studio>) {
        let steps = options::sampling_steps(self.fast, &self.workflow, steps);
        self.step_select.update(cx, |state, cx| {
            state.set_items(
                Studio::step_options(self.fast, &self.workflow, steps),
                w,
                cx,
            );
            state.set_selected_value(&steps.to_string(), w, cx);
        });
    }

    pub(in crate::ui) fn supports_fast(&self) -> bool {
        self.family.supports_fast(self.mode)
    }
    pub(in crate::ui) fn supports_lora(&self) -> bool {
        self.family.supports_lora(self.mode, self.fast)
    }
    pub(in crate::ui) fn supports_duration(&self) -> bool {
        self.family.supports_duration(self.mode)
    }
    pub(in crate::ui) fn supports_timeline(&self) -> bool {
        self.family.supports_timeline(self.mode)
    }
    pub(in crate::ui) fn supports_endpoints(&self) -> bool {
        self.family.supports_endpoints(self.mode)
    }
    pub(in crate::ui) fn supports_post_upscale(&self) -> bool {
        self.family.supports_post_upscale(self.mode)
    }
}

impl Studio {
    pub(in crate::ui) fn refresh_recipe(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.models.refresh_patch = false;
        self.models.recipe_scan = self.models.recipe_scan.wrapping_add(1);
        let scan = self.models.recipe_scan;
        let settings = self.settings.clone();
        let check = cx.background_executor().spawn(async move {
            let patches = [
                backend::FAST,
                backend::FAST_V2,
                backend::PIH3_DWD,
                backend::VEDA,
            ]
            .map(|name| backend::file(&settings.models.join(name)));
            (patches, ModelManagerState::check_engine(&settings))
        });
        cx.spawn_in(w, async move |this, cx| {
            let (ready, engine_ready) = check.await;
            let _ = this.update_in(cx, |studio, w, cx| {
                let models = &mut studio.models;
                if models.recipe_scan != scan || models.refresh_patch {
                    return;
                }
                models.engine_ready = engine_ready;
                [
                    models.fast_patch,
                    models.fasth3_v2_model,
                    models.pih3_dwd_patch,
                    models.veda_patch,
                ] = ready;
                studio.sync_recipe(w, cx);
                cx.notify();
            });
        })
        .detach();
    }

    fn sync_recipe(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let recipe = if self.form.workflow.pih3_dwd {
            "pih3_dwd"
        } else if self.form.workflow.fasth3_v2 {
            "fasth3_v2"
        } else if self.form.fast {
            "fasth3"
        } else {
            "base"
        };
        self.form.recipe_select.update(cx, |state, cx| {
            state.set_items(
                Self::recipe_options(
                    self.models.fast_patch,
                    self.models.pih3_dwd_patch
                        && self.form.family.supports_pih3_dwd(self.form.mode),
                    self.models.fasth3_v2_model
                        && self.form.family.supports_fasth3_v2(self.form.mode),
                ),
                w,
                cx,
            );
            state.set_selected_value(&recipe, w, cx);
        });
    }

    pub(super) fn refresh_select_labels(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let family = self.form.family_select.read(cx).selected_value().copied();
        self.form.family_select.update(cx, |state, cx| {
            state.set_items(Self::family_options(), w, cx);
            if let Some(family) = family {
                state.set_selected_value(&family, w, cx);
            }
        });
        let mode = self.form.mode_select.read(cx).selected_value().copied();
        self.form.mode_select.update(cx, |state, cx| {
            state.set_items(Self::mode_options(self.form.family), w, cx);
            if let Some(mode) = mode {
                state.set_selected_value(&mode, w, cx);
            }
        });
        // Sampling choices are numeric; preserve the exact selection on language changes.
        self.sync_recipe(w, cx);
        let post = self.form.post_select.read(cx).selected_value().copied();
        self.form.post_select.update(cx, |state, cx| {
            state.set_items(Self::post_options(), w, cx);
            if let Some(post) = post {
                state.set_selected_value(&post, w, cx);
            }
        });
        let duration = self.form.duration_select.read(cx).selected_value().cloned();
        self.form.duration_select.update(cx, |state, cx| {
            state.set_items(Self::duration_options(self.form.family), w, cx);
            if let Some(duration) = duration {
                state.set_selected_value(&duration, w, cx);
            }
        });
        let resolution = self
            .form
            .resolution_select
            .read(cx)
            .selected_value()
            .copied();
        self.form.resolution_select.update(cx, |state, cx| {
            state.set_items(
                Self::resolution_options(self.form.family, self.form.mode),
                w,
                cx,
            );
            if let Some(resolution) = resolution {
                state.set_selected_value(&resolution, w, cx);
            }
        });
    }
}
