use super::*;
use crate::timed::Resolution;

fn manual_canvas_for_timed(seconds: u32, resolution: Resolution) -> Option<(u32, u32, u32)> {
    let (canvas, _) = resolution.sizes().ok()?;
    let frames = crate::timed::grid_frames(seconds).ok()?;
    Some((canvas.0, canvas.1, frames))
}

fn timed_canvas_from_manual(
    width: u32,
    height: u32,
    frames: u32,
    seconds: u32,
    resolution: Resolution,
) -> Option<(u32, Resolution)> {
    let (canvas, _) = resolution.sizes().ok()?;
    let grid = crate::timed::grid_frames(seconds).ok()?;
    ((width, height) == canvas && frames == grid).then_some((seconds, resolution))
}

fn aligned_custom_canvas(width: u32, height: u32) -> (u32, u32) {
    let align = |value: u32| value.clamp(32, 8192).div_ceil(32) * 32;
    (align(width), align(height))
}

/// Nearest MiniMax-H3 manual-window frame count (17n+5).
fn snap_h3_frames(frames: u32) -> u32 {
    let n = ((frames.max(5) - 5 + 8) / 17).min(60);
    5 + n * 17
}

/// A selected LoRA is only carried into a request when the recipe can use it.
fn effective_lora(
    family: ModelFamily,
    mode: Mode,
    fast: bool,
    lora: Option<PathBuf>,
) -> Option<PathBuf> {
    lora.filter(|_| family.supports_lora(mode, fast))
}

/// FastH3 owns its attention mode; a hidden Veda/Sol choice must not leak into the request.
fn effective_attention(
    fast: bool,
    attention: crate::model::AttentionMode,
) -> crate::model::AttentionMode {
    if fast {
        crate::model::AttentionMode::Auto
    } else {
        attention
    }
}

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

    pub(super) fn request(&self, cx: &Context<Studio>) -> Result<Request, String> {
        let number = |f: &Entity<InputState>, name: &str| -> Result<u32, String> {
            f.read(cx)
                .value()
                .trim()
                .parse()
                .map_err(|_| tr!("state.nonnegative", @name = name))
        };
        let fl = self.supports_endpoints();
        if self.mode.upscale() || self.mode == Mode::RefModBake {
            return Ok(Request {
                mode: self.mode,
                family: self.family,
                advanced: self.workflow.clone(),
                seed: if self.mode.upscale() {
                    self.seed
                        .read(cx)
                        .value()
                        .trim()
                        .parse()
                        .map_err(|_| tr!("state.upscale_seed"))?
                } else {
                    42
                },
                references: if self.mode == Mode::RefModBake {
                    self.refs.clone()
                } else {
                    vec![]
                },
                ..Default::default()
            });
        }
        let mut options = self.workflow.clone();
        match self.family {
            ModelFamily::LtxVideo => {
                options.negative_prompt = self.ltx_negative.read(cx).value().trim().to_owned();
                if options.ltx_pipeline != crate::model::LtxPipeline::TwoStage {
                    options.ltx_refine_audio = false;
                }
                if options.ltx_pipeline == crate::model::LtxPipeline::Distilled {
                    options.negative_prompt.clear();
                }
            }
            ModelFamily::Wan22 | ModelFamily::HunyuanVideo15 => {
                options.negative_prompt = self.ltx_negative.read(cx).value().trim().to_owned();
                options.ltx_pipeline = crate::model::LtxPipeline::OneStage;
                options.ltx_low_ram = false;
                options.ltx_refine_audio = false;
                options.attention = crate::model::AttentionMode::Auto;
                options.attention_int8 = false;
                options.sampler = crate::model::SamplerMode::Euler;
                options.draft_steps = 0;
                options.sol_turbo = false;
                options.pih3_dwd = false;
                options.fasth3_v2 = false;
                options.joint_window = false;
            }
            ModelFamily::H3 => {
                options.ltx_pipeline = crate::model::LtxPipeline::OneStage;
                options.ltx_low_ram = false;
                options.ltx_refine_audio = false;
                options.negative_prompt.clear();
            }
        }
        if !self.supports_duration() {
            options.duration_seconds = None;
        }
        if options.duration_seconds.is_some() {
            let seconds = if self.custom_duration
                || self
                    .duration_select
                    .read(cx)
                    .selected_value()
                    .is_some_and(|v| v == "custom")
            {
                number(&self.seconds, tr!("state.duration"))?
            } else {
                self.duration_select
                    .read(cx)
                    .selected_value()
                    .and_then(|value| value.parse().ok())
                    .unwrap_or_else(|| self.seconds.read(cx).value().parse().unwrap_or(5))
            };
            crate::timed::grid_frames(seconds)?;
            options.duration_seconds = Some(seconds);
        }
        let duration = options.duration_seconds;
        let (width, height) = (
            number(&self.width, tr!("state.width"))?,
            number(&self.height, tr!("state.height"))?,
        );
        if self.mode == Mode::ViggleSwap {
            options.pins = self.pins.read(cx).value().trim().to_owned();
        }
        if self.mode == Mode::LongClip {
            options.window = number(&self.window_frames, tr!("state.window"))?;
            options.overlap = number(&self.overlap, tr!("state.overlap"))?;
        }
        if !matches!(self.mode, Mode::TextVideo | Mode::FirstLast)
            || self.fast
            || self.family != ModelFamily::H3
        {
            options.pih3_dwd = false;
        }
        if self.mode != Mode::TextVideo
            || self.fast
            || options.pih3_dwd
            || self.family != ModelFamily::H3
        {
            options.fasth3_v2 = false;
        }
        let steps = if options.pih3_dwd {
            4
        } else if options.fasth3_v2 {
            8
        } else if self.supports_fast() {
            self.step_select
                .read(cx)
                .selected_value()
                .and_then(|value| value.parse().ok())
                .filter(|&value| Mode::step_enabled(value, self.fast))
                .unwrap_or_else(|| self.mode.recipe_steps(self.fast))
        } else {
            number(&self.steps, tr!("state.steps"))?
        };
        if !self.family.supports_attention_tuning(self.mode) {
            options.attention = crate::model::AttentionMode::Auto;
            options.attention_int8 = false;
        }
        if !self.family.supports_veda(self.mode) {
            options.attention = crate::model::AttentionMode::Auto;
        }
        options.attention = effective_attention(self.fast, options.attention);
        if !self.family.supports_renoise(self.mode) {
            options.sampler = crate::model::SamplerMode::Euler;
        }
        if options.pih3_dwd {
            options.draft_steps = 0;
            options.sampler = crate::model::SamplerMode::Euler;
            options.sol_turbo = false;
            options.joint_window = false;
            if options.attention == crate::model::AttentionMode::Veda {
                options.attention = crate::model::AttentionMode::Auto;
            }
        }
        if options.fasth3_v2 {
            options.draft_steps = 0;
            options.sampler = crate::model::SamplerMode::Euler;
            options.sol_turbo = false;
            options.attention = crate::model::AttentionMode::Auto;
        }
        if self.fast
            || !self.family.supports_draft_steps(self.mode)
            || !self.refs.is_empty()
            || (fl && (self.first.is_some() || self.last.is_some()))
            || steps <= 1
        {
            options.draft_steps = 0;
        } else if options.draft_steps >= steps {
            options.draft_steps = steps - 1;
        }
        let no_lora = options.pih3_dwd || options.fasth3_v2;
        Ok(Request {
            mode: self.mode,
            family: self.family,
            advanced: options,
            prompt: self.prompt.read(cx).value().trim().to_string(),
            width,
            height,
            frames: if let Some(seconds) = duration {
                seconds * 24
            } else if self.mode == Mode::Image {
                73
            } else {
                number(&self.frames, tr!("state.frames"))?
            },
            steps,
            seed: self
                .seed
                .read(cx)
                .value()
                .trim()
                .parse()
                .map_err(|_| tr!("state.seed"))?,
            first: if fl { self.first.clone() } else { None },
            last: if fl && self.family.supports_last_frame(self.mode) {
                self.last.clone()
            } else {
                None
            },
            references: if self.mode.max_references() > 0 {
                self.refs.clone()
            } else {
                vec![]
            },
            fast: self.fast && self.supports_fast(),
            lora: if no_lora {
                None
            } else {
                effective_lora(self.family, self.mode, self.fast, self.lora.clone())
            },
            lora_enabled: !no_lora && self.lora_enabled,
        })
    }
}

impl Studio {
    pub(in crate::ui) fn set_canvas_size(
        &mut self,
        width: u32,
        height: u32,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.form.syncing_size = true;
        self.form.width.update(cx, |state, cx| {
            state.set_value(width.to_string(), w, cx);
        });
        self.form.height.update(cx, |state, cx| {
            state.set_value(height.to_string(), w, cx);
        });
        self.form.syncing_size = false;
    }

    fn matching_resolution_preset(&self, width: u32, height: u32, timed: bool) -> CanvasPreset {
        let presets = Self::resolution_presets(self.form.family, self.form.mode);
        if let Some(exact) = presets
            .iter()
            .copied()
            .find(|preset| !preset.is_custom() && preset.size(timed) == (width, height))
        {
            return exact;
        }
        if self.form.mode == Mode::FirstLast
            && let Some((img_w, img_h)) = self.form.first_frame_size
        {
            let portrait = img_h > img_w;
            if let Some(matched) = presets.iter().copied().find(|preset| {
                preset.resolution.is_some_and(|res| {
                    res.portrait == portrait
                        && crate::timed::aspect_fit_for_preset(img_w, img_h, res.short_side, timed)
                            == (width, height)
                })
            }) {
                return matched;
            }
        }
        CanvasPreset::custom()
    }

    pub(in crate::ui) fn sync_first_frame_resolution(
        &mut self,
        path: &Path,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Ok((img_w, img_h)) = crate::media::image_dimensions(path) else {
            self.form.first_frame_size = None;
            return;
        };
        self.form.first_frame_size = Some((img_w, img_h));
        if self.form.mode != Mode::FirstLast {
            return;
        }
        let timed = self.form.supports_duration() && self.form.workflow.duration_seconds.is_some();
        let (width, height) = crate::timed::aspect_fit_for_image(img_w, img_h, timed);
        let (width, height) = self.form.family.clamp_resolution(width, height);
        self.set_canvas_size(width, height, w, cx);
        let preset = self.matching_resolution_preset(width, height, timed);
        self.form.resolution_select.update(cx, |state, cx| {
            state.set_selected_value(&preset, w, cx);
        });
        cx.notify();
    }

    pub(in crate::ui) fn on_canvas_dimension_edited(
        &mut self,
        edited_width: bool,
        commit: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.form.syncing_size {
            return;
        }
        let parse = |f: &Entity<InputState>| f.read(cx).value().trim().parse::<u32>().ok();
        let w_val = parse(&self.form.width);
        let h_val = parse(&self.form.height);
        let timed = self.form.supports_duration() && self.form.workflow.duration_seconds.is_some();

        if self.form.mode == Mode::FirstLast
            && let Some((img_w, img_h)) = self.form.first_frame_size
        {
            if edited_width {
                if let Some(mut cur_w) = w_val
                    && (32..=8192).contains(&cur_w)
                {
                    let mut matched_h =
                        crate::timed::aspect_match_height(img_w, img_h, cur_w, timed);
                    let valid = if timed {
                        crate::timed::sizes_for_output(cur_w, matched_h).is_some()
                    } else {
                        cur_w.is_multiple_of(32)
                            && matched_h.is_multiple_of(32)
                            && self.form.family.allows_resolution(cur_w, matched_h)
                    };
                    if commit && !valid {
                        cur_w = aligned_custom_canvas(cur_w, cur_w).0;
                        matched_h = crate::timed::aspect_match_height(img_w, img_h, cur_w, timed);
                        (cur_w, matched_h) = self.form.family.clamp_resolution(cur_w, matched_h);
                        self.set_canvas_size(cur_w, matched_h, w, cx);
                    } else {
                        self.form.syncing_size = true;
                        self.form.height.update(cx, |state, cx| {
                            state.set_value(matched_h.to_string(), w, cx);
                        });
                        self.form.syncing_size = false;
                    }
                    let preset = self.matching_resolution_preset(cur_w, matched_h, timed);
                    self.form.resolution_select.update(cx, |state, cx| {
                        state.set_selected_value(&preset, w, cx);
                    });
                    cx.notify();
                }
            } else if let Some(mut cur_h) = h_val
                && (32..=8192).contains(&cur_h)
            {
                let mut matched_w = crate::timed::aspect_match_width(img_w, img_h, cur_h, timed);
                let valid = if timed {
                    crate::timed::sizes_for_output(matched_w, cur_h).is_some()
                } else {
                    matched_w.is_multiple_of(32)
                        && cur_h.is_multiple_of(32)
                        && self.form.family.allows_resolution(matched_w, cur_h)
                };
                if commit && !valid {
                    cur_h = aligned_custom_canvas(cur_h, cur_h).1;
                    matched_w = crate::timed::aspect_match_width(img_w, img_h, cur_h, timed);
                    (matched_w, cur_h) = self.form.family.clamp_resolution(matched_w, cur_h);
                    self.set_canvas_size(matched_w, cur_h, w, cx);
                } else {
                    self.form.syncing_size = true;
                    self.form.width.update(cx, |state, cx| {
                        state.set_value(matched_w.to_string(), w, cx);
                    });
                    self.form.syncing_size = false;
                }
                let preset = self.matching_resolution_preset(matched_w, cur_h, timed);
                self.form.resolution_select.update(cx, |state, cx| {
                    state.set_selected_value(&preset, w, cx);
                });
                cx.notify();
            }
            return;
        }

        if let (Some(cur_w), Some(cur_h)) = (w_val, h_val) {
            let (mut cur_w, mut cur_h) = (cur_w, cur_h);
            if commit && !self.form.family.allows_resolution(cur_w, cur_h) {
                (cur_w, cur_h) = self.form.family.clamp_resolution(cur_w, cur_h);
                self.set_canvas_size(cur_w, cur_h, w, cx);
            }
            let preset = self.matching_resolution_preset(cur_w, cur_h, timed);
            self.form.resolution_select.update(cx, |state, cx| {
                state.set_selected_value(&preset, w, cx);
            });
            cx.notify();
        }
    }

    pub(in crate::ui) fn apply_resolution(
        &mut self,
        preset: CanvasPreset,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let timed = self.form.supports_duration() && self.form.workflow.duration_seconds.is_some();
        if self.form.mode == Mode::FirstLast
            && let Some((img_w, img_h)) = self.form.first_frame_size
        {
            if let Some(res) = preset.resolution {
                let (width, height) =
                    crate::timed::aspect_fit_for_preset(img_w, img_h, res.short_side, timed);
                let (width, height) = self.form.family.clamp_resolution(width, height);
                self.set_canvas_size(width, height, w, cx);
                let aligned_preset =
                    CanvasPreset::standard(Resolution::new(res.short_side, img_h > img_w));
                self.form.resolution_select.update(cx, |state, cx| {
                    state.set_selected_value(&aligned_preset, w, cx);
                });
                cx.notify();
                return;
            }
            if preset.is_custom() {
                let width = self.form.width.read(cx).value().trim().parse::<u32>().ok();
                if let Some(cur_w) = width {
                    let cur_w = aligned_custom_canvas(cur_w, cur_w).0;
                    let matched_h = crate::timed::aspect_match_height(img_w, img_h, cur_w, timed);
                    let (cur_w, matched_h) = self.form.family.clamp_resolution(cur_w, matched_h);
                    self.set_canvas_size(cur_w, matched_h, w, cx);
                }
                self.form.resolution_select.update(cx, |state, cx| {
                    state.set_selected_value(&preset, w, cx);
                });
                cx.notify();
                return;
            }
        }
        if preset.is_custom() {
            let width = self.form.width.read(cx).value().trim().parse::<u32>().ok();
            let height = self.form.height.read(cx).value().trim().parse::<u32>().ok();
            if let (Some(width), Some(height)) = (width, height) {
                let (width, height) = aligned_custom_canvas(width, height);
                let (width, height) = self.form.family.clamp_resolution(width, height);
                self.set_canvas_size(width, height, w, cx);
            }
            self.form.resolution_select.update(cx, |state, cx| {
                state.set_selected_value(&preset, w, cx);
            });
            cx.notify();
            return;
        }
        let (width, height) = self
            .form
            .family
            .clamp_resolution(preset.size(timed).0, preset.size(timed).1);
        self.set_canvas_size(width, height, w, cx);
        self.form.resolution_select.update(cx, |state, cx| {
            state.set_selected_value(&preset, w, cx);
        });
        cx.notify();
    }

    pub(in crate::ui) fn refresh_recipe(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.models.refresh_patch = false;
        self.models.fast_patch = backend::file(&self.settings.models.join(backend::FAST));
        self.models.fasth3_v2_model = backend::file(&self.settings.models.join(backend::FAST_V2));
        self.models.pih3_dwd_patch = backend::file(&self.settings.models.join(backend::PIH3_DWD));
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
                    self.models.pih3_dwd_patch,
                    self.models.fasth3_v2_model && self.form.mode == Mode::TextVideo,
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
        let fast = self.form.fast;
        let steps = self.form.step_select.read(cx).selected_value().cloned();
        self.form.step_select.update(cx, |state, cx| {
            state.set_items(Self::step_options(fast), w, cx);
            if let Some(steps) = steps {
                state.set_selected_value(&steps, w, cx);
            }
        });
        self.refresh_recipe(w, cx);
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

    pub(in crate::ui) fn mode(&mut self, m: Mode, w: &mut Window, cx: &mut Context<Self>) {
        if m == self.form.mode {
            return;
        }
        self.mask_editor.active = false;
        self.mask_editor.drag = None;
        let previous = self.form.mode;
        let was_timed = self.form.workflow.duration_seconds.is_some();
        let previous_seconds = self
            .form
            .seconds
            .read(cx)
            .value()
            .trim()
            .parse::<u32>()
            .ok();
        let previous_preset = self
            .form
            .resolution_select
            .read(cx)
            .selected_value()
            .copied()
            .unwrap_or_else(|| CanvasPreset::standard(Resolution::default()));
        let previous_resolution = previous_preset.resolution.unwrap_or_default();
        let previous_steps = if self.form.family.supports_fast(previous) {
            self.form
                .step_select
                .read(cx)
                .selected_value()
                .and_then(|value| value.parse::<u32>().ok())
                .or_else(|| self.form.steps.read(cx).value().trim().parse().ok())
        } else {
            self.form.steps.read(cx).value().trim().parse::<u32>().ok()
        };
        let keep_fast = self.form.fast
            && self.form.family.supports_fast(previous)
            && self.form.family.supports_fast(m);
        let timed_target = if !was_timed
            && self.form.family.supports_timeline(m)
            && previous_preset.resolution.is_some()
        {
            let width = self.form.width.read(cx).value().trim().parse::<u32>().ok();
            let height = self.form.height.read(cx).value().trim().parse::<u32>().ok();
            let frames = self.form.frames.read(cx).value().trim().parse::<u32>().ok();
            previous_seconds
                .zip(width)
                .zip(height)
                .zip(frames)
                .and_then(|(((seconds, width), height), frames)| {
                    timed_canvas_from_manual(width, height, frames, seconds, previous_resolution)
                })
        } else {
            None
        };
        if was_timed
            && !self.form.family.supports_duration(m)
            && let Some(seconds) = previous_seconds
        {
            if previous_preset.is_custom() {
                if let Ok(frames) = crate::timed::grid_frames(seconds) {
                    self.form.frames = field(frames, w, cx);
                }
            } else if let Some((width, height, frames)) =
                manual_canvas_for_timed(seconds, previous_resolution)
            {
                self.set_canvas_size(width, height, w, cx);
                self.form.frames = field(frames, w, cx);
            }
        }
        let steps = if self.form.family.supports_fast(m) {
            if keep_fast {
                Some(Mode::FAST_STEPS)
            } else {
                previous_steps.filter(|&value| Mode::step_enabled(value, false))
            }
        } else if m == Mode::ViggleSwap {
            Some(m.default_steps())
        } else {
            previous_steps.filter(|&value| (1..=200).contains(&value))
        }
        .unwrap_or_else(|| {
            if self.form.family == ModelFamily::LtxVideo {
                crate::ltx::DEFAULT_STEPS
            } else {
                m.default_steps()
            }
        });
        self.form.fast = keep_fast;
        if !matches!(m, Mode::TextVideo | Mode::FirstLast) || keep_fast {
            self.form.workflow.pih3_dwd = false;
        }
        if m != Mode::TextVideo || keep_fast || self.form.workflow.pih3_dwd {
            self.form.workflow.fasth3_v2 = false;
        }
        let dwd_active = self.form.workflow.pih3_dwd;
        let v2_active = self.form.workflow.fasth3_v2;
        let steps = if dwd_active {
            4
        } else if v2_active {
            8
        } else {
            steps
        };
        self.form.steps = field(steps, w, cx);
        self.form.step_select.update(cx, |state, cx| {
            state.set_items(Self::step_options(keep_fast || dwd_active), w, cx);
            state.set_selected_value(&steps.to_string(), w, cx);
        });
        self.form.recipe_select.update(cx, |state, cx| {
            state.set_items(
                Self::recipe_options(
                    self.models.fast_patch,
                    self.models.pih3_dwd_patch,
                    self.models.fasth3_v2_model && m == Mode::TextVideo,
                ),
                w,
                cx,
            );
            let value = if dwd_active {
                "pih3_dwd"
            } else if v2_active {
                "fasth3_v2"
            } else if keep_fast {
                "fasth3"
            } else {
                "base"
            };
            state.set_selected_value(&value, w, cx);
        });
        self.form.post_select.update(cx, |state, cx| {
            state.set_selected_value(&None, w, cx);
        });
        self.form.lora =
            if !dwd_active && !v2_active && self.form.family.supports_lora(m, keep_fast) {
                downloaded_lora(&self.settings.models)
            } else {
                None
            };
        // Auto-selected LoRAs stay off until the user ticks the checkbox.
        self.form.lora_enabled = false;
        self.form.refs.clear();
        self.form.workflow = Default::default();
        self.form.custom_duration = false;
        self.form.pins = field("", w, cx);
        self.form.workflow.joint_window = m == Mode::LongClip;
        self.form.workflow.helper = crate::upscale::built_helper(m);
        self.form.window_frames = field(self.form.workflow.window, w, cx);
        self.form.overlap = field(self.form.workflow.overlap, w, cx);
        if matches!(m, Mode::ViggleSwap | Mode::Replace)
            && self.form.prompt.read(cx).value().trim().is_empty()
        {
            self.form.prompt = prompt(tr!("state.default_swap_prompt").into(), w, cx);
        }
        self.models.download_review = None;
        self.form.mode = m;
        self.form.mode_select.update(cx, |state, cx| {
            state.set_selected_value(&m, w, cx);
        });
        let family = self.form.family;
        let presets = Self::resolution_presets(family, m);
        let selected = if let Some((_, resolution)) = timed_target {
            CanvasPreset::standard(resolution)
        } else if previous_preset.is_custom() {
            CanvasPreset::custom()
        } else if m == Mode::ViggleSwap {
            if previous_preset.resolution.is_none() && presets.contains(&previous_preset) {
                previous_preset
            } else {
                presets
                    .iter()
                    .copied()
                    .find(|preset| !preset.is_custom())
                    .unwrap_or(presets[0])
            }
        } else if previous_preset.resolution.is_some() {
            previous_preset
        } else {
            CanvasPreset::standard(Resolution::default())
        };
        self.form.resolution_select.update(cx, |state, cx| {
            state.set_items(Self::resolution_options(family, m), w, cx);
            state.set_selected_value(&selected, w, cx);
        });
        let timed_seconds = if let Some((seconds, _)) = timed_target {
            Some(seconds)
        } else if self.form.family.supports_duration(m)
            && (was_timed || matches!(m, Mode::FirstLast | Mode::Reference))
        {
            Some(
                previous_seconds
                    .filter(|seconds| (5..=300).contains(seconds))
                    .unwrap_or(5),
            )
        } else {
            None
        };
        if let Some(seconds) = timed_seconds {
            self.form.workflow.duration_seconds = Some(seconds);
            let custom = !crate::timed::DURATIONS.contains(&seconds);
            self.form.custom_duration = custom;
            self.form.seconds = field(seconds, w, cx);
            let family = self.form.family;
            self.form.duration_select.update(cx, |state, cx| {
                state.set_items(Self::duration_options(family), w, cx);
                let value = if custom {
                    "custom".to_owned()
                } else {
                    seconds.to_string()
                };
                state.set_selected_value(&value, w, cx);
            });
            self.form.frames = field(seconds * 24, w, cx);
        }
        if m == Mode::FirstLast {
            if self.form.family == ModelFamily::Wan22 {
                self.form.last = None;
            }
            if let Some(first) = self.form.first.clone() {
                self.sync_first_frame_resolution(&first, w, cx);
                return;
            }
            self.form.first_frame_size = None;
        } else {
            self.form.first_frame_size = None;
        }
        if !selected.is_custom() {
            let timed = self.form.workflow.duration_seconds.is_some();
            let (width, height) = selected.size(timed);
            self.set_canvas_size(width, height, w, cx);
        }
        cx.notify()
    }

    /// Switch the selected model family and carry over only what is still valid.
    ///
    /// A mode the target family does not offer falls back to text-to-video and
    /// H3-only recipe state (FastH3, LoRA, duration presets) is cleared. Frames
    /// are re-snapped to the target family's latent grid (H3 17n+5, LTX 8n+1).
    pub(in crate::ui) fn set_family(
        &mut self,
        family: ModelFamily,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if family == self.form.family {
            return;
        }
        self.mask_editor.active = false;
        self.mask_editor.drag = None;
        let value = |f: &Entity<InputState>| -> Option<u32> {
            f.read(cx).value().trim().parse::<u32>().ok()
        };
        let timed = self.form.workflow.duration_seconds.is_some();
        let seconds = value(&self.form.seconds).unwrap_or(5);
        let frames = value(&self.form.frames).unwrap_or(73);
        let width = value(&self.form.width).unwrap_or(864);
        let height = value(&self.form.height).unwrap_or(480);
        let preset = self
            .form
            .resolution_select
            .read(cx)
            .selected_value()
            .copied()
            .unwrap_or_else(|| CanvasPreset::standard(Resolution::default()));

        self.form.family = family;
        self.settings.family = family;
        self.persist_settings(cx);

        // FastH3 and LoRA stay H3-only. Duration presets and post-upscaling are
        // restored below when the target family and mode support them.
        self.form.fast = false;
        self.form.lora = if family == ModelFamily::H3 {
            downloaded_lora(&self.settings.models)
        } else {
            None
        };
        self.form.lora_enabled = false;
        self.form.workflow = Default::default();
        self.form.custom_duration = false;
        self.form.post_select.update(cx, |state, cx| {
            state.set_selected_value(&None, w, cx);
        });
        self.form.recipe_select.update(cx, |state, cx| {
            state.set_selected_value(&"base", w, cx);
        });

        // A mode that belongs to the other family must not stay selected.
        if !family.supports_mode(self.form.mode) {
            self.form.mode = Mode::TextVideo;
            self.form.first = None;
            self.form.last = None;
            self.form.first_frame_size = None;
            self.form.refs.clear();
        }
        if family == ModelFamily::Wan22 && self.form.mode == Mode::FirstLast {
            self.form.last = None;
        }
        let mode = self.form.mode;
        self.form.mode_select.update(cx, |state, cx| {
            state.set_items(Self::mode_options(family), w, cx);
            state.set_selected_value(&mode, w, cx);
        });

        let steps = match family {
            ModelFamily::LtxVideo => crate::ltx::DEFAULT_STEPS,
            ModelFamily::Wan22 => crate::wan::DEFAULT_STEPS,
            ModelFamily::HunyuanVideo15 => crate::hunyuan::DEFAULT_STEPS,
            ModelFamily::H3 => self.form.mode.recipe_steps(false),
        };
        self.form.steps = field(steps, w, cx);
        self.form.step_select.update(cx, |state, cx| {
            state.set_items(Self::step_options(false), w, cx);
            state.set_selected_value(&steps.to_string(), w, cx);
        });

        let keep_timed = timed && family.supports_duration(mode);
        let keep_seconds =
            if keep_timed && family == ModelFamily::LtxVideo && seconds > crate::ltx::MAX_SECONDS {
                let prompt = self.form.prompt.read(cx).value().to_string();
                let timeline_ok = crate::timeline::parse(&prompt).is_ok_and(|shots| {
                    !shots.is_empty()
                        && shots.last().is_some_and(|last| last.end == seconds)
                        && shots.iter().all(|shot| {
                            shot.end.saturating_sub(shot.start) <= crate::ltx::MAX_SECONDS
                        })
                });
                if timeline_ok {
                    seconds
                } else {
                    crate::ltx::MAX_SECONDS
                }
            } else {
                seconds
            };
        if keep_timed {
            self.form.workflow.duration_seconds = Some(keep_seconds);
            self.form.custom_duration = !crate::timed::DURATIONS.contains(&keep_seconds);
            self.form.seconds = field(keep_seconds, w, cx);
            self.form.duration_select.update(cx, |state, cx| {
                state.set_items(Self::duration_options(family), w, cx);
                let value = if self.form.custom_duration {
                    "custom".to_owned()
                } else {
                    keep_seconds.to_string()
                };
                state.set_selected_value(&value, w, cx);
            });
        }

        let next_frames = match (family, keep_timed) {
            (ModelFamily::LtxVideo, true) => crate::ltx::frames_for_seconds(keep_seconds),
            (ModelFamily::LtxVideo, false) => crate::ltx::snap_frames(frames),
            (ModelFamily::H3, true) => snap_h3_frames(keep_seconds.saturating_mul(24)),
            (ModelFamily::H3, false) => snap_h3_frames(frames),
            (ModelFamily::Wan22, _) => crate::wan::snap_frames(frames),
            (ModelFamily::HunyuanVideo15, _) => crate::hunyuan::snap_frames(frames),
        };
        self.form.frames = field(next_frames, w, cx);

        let (next_width, next_height) = if self.form.mode == Mode::FirstLast
            && let Some((img_w, img_h)) = self.form.first_frame_size
        {
            if let Some(res) = preset.resolution {
                crate::timed::aspect_fit_for_preset(img_w, img_h, res.short_side, keep_timed)
            } else {
                crate::timed::aspect_fit_for_image(img_w, img_h, keep_timed)
            }
        } else if preset.is_custom() {
            aligned_custom_canvas(width, height)
        } else {
            preset.size(keep_timed)
        };
        let (next_width, next_height) = family.clamp_resolution(next_width, next_height);
        self.set_canvas_size(next_width, next_height, w, cx);
        let next_preset = self.matching_resolution_preset(next_width, next_height, keep_timed);
        self.form.resolution_select.update(cx, |state, cx| {
            state.set_items(Self::resolution_options(family, self.form.mode), w, cx);
            state.set_selected_value(&next_preset, w, cx);
        });
        if keep_timed {
            self.form.seconds = field(keep_seconds, w, cx);
        }
        self.models.download_review = None;
        match family {
            ModelFamily::LtxVideo => {
                self.workspace.setup_section = SetupSection::LtxVideo;
                let mut missing = Vec::new();
                if !backend::executable(&self.settings.ltx.engine) {
                    missing.push(tr!("ltx.engine_label"));
                }
                let pack_ok = self.settings.ltx.model.is_dir()
                    && crate::ltx::REQUIRED_WEIGHTS
                        .iter()
                        .all(|name| backend::file(&self.settings.ltx.model.join(name)));
                if !pack_ok {
                    missing.push(tr!("ltx.checklist_pack_title"));
                }
                if !missing.is_empty() {
                    let items = missing.join(tr!("common.list_separator"));
                    self.notify_warning(tr!("ltx.switch_missing", @items = items));
                }
            }
            ModelFamily::Wan22 => {
                self.workspace.setup_section = SetupSection::Wan22;
                let mut missing = Vec::new();
                if !backend::executable(&self.settings.wan.engine) {
                    missing.push(tr!("wan.engine_label"));
                }
                let model_ok = self.settings.wan.model.is_dir()
                    && crate::wan::REQUIRED_WEIGHTS
                        .iter()
                        .all(|name| backend::file(&self.settings.wan.model.join(name)));
                if !model_ok {
                    missing.push(tr!("wan.model_label"));
                }
                if !missing.is_empty() {
                    let items = missing.join(tr!("common.list_separator"));
                    self.notify_warning(tr!("wan.switch_missing", @items = items));
                }
            }
            ModelFamily::HunyuanVideo15 => {
                self.workspace.setup_section = SetupSection::HunyuanVideo;
                let mut missing = Vec::new();
                if !backend::executable(&self.settings.hunyuan.engine) {
                    missing.push(tr!("hunyuan.engine_label"));
                }
                if !backend::file(&self.settings.hunyuan.runner) {
                    missing.push(tr!("hunyuan.runner_label"));
                }
                let model_ok = self.settings.hunyuan.model.is_dir()
                    && crate::hunyuan::REQUIRED_WEIGHTS
                        .iter()
                        .all(|name| backend::file(&self.settings.hunyuan.model.join(name)));
                if !model_ok {
                    missing.push(tr!("hunyuan.model_label"));
                }
                if !missing.is_empty() {
                    let items = missing.join(tr!("common.list_separator"));
                    self.notify_warning(tr!("hunyuan.switch_missing", @items = items));
                }
            }
            ModelFamily::H3 => {
                self.workspace.setup_section = SetupSection::MiniMaxH3;
            }
        }
        cx.notify()
    }

    /// Apply the MiniMax-H3 text-video quality baseline from the A/B comparison:
    /// 5 s, 720p landscape, 20 steps, base recipe, no LoRA, seed 42. Keeps the prompt.
    pub(in crate::ui) fn apply_quality_baseline(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.form.family != ModelFamily::H3 {
            self.set_family(ModelFamily::H3, w, cx);
        }
        if self.form.mode != Mode::TextVideo {
            self.mode(Mode::TextVideo, w, cx);
        }
        self.form.workflow = crate::model::Options {
            duration_seconds: Some(5),
            ..Default::default()
        };
        self.form.custom_duration = false;
        self.form.fast = false;
        self.form.lora = downloaded_lora(&self.settings.models);
        self.form.lora_enabled = false;
        self.form.first = None;
        self.form.last = None;
        self.form.first_frame_size = None;
        self.form.refs.clear();
        self.form.seconds = field(5, w, cx);
        self.form.frames = field(120, w, cx);
        self.set_canvas_size(1280, 720, w, cx);
        self.form.seed = field(42, w, cx);
        self.form.steps = field(20, w, cx);
        self.form.step_select.update(cx, |state, cx| {
            state.set_items(Self::step_options(false), w, cx);
            state.set_selected_value(&"20".to_string(), w, cx);
        });
        self.form.recipe_select.update(cx, |state, cx| {
            state.set_selected_value(&"base", w, cx);
        });
        self.form.post_select.update(cx, |state, cx| {
            state.set_selected_value(&None, w, cx);
        });
        let preset = CanvasPreset::standard(Resolution::new(720, false));
        self.form.resolution_select.update(cx, |state, cx| {
            state.set_items(
                Self::resolution_options(ModelFamily::H3, Mode::TextVideo),
                w,
                cx,
            );
            state.set_selected_value(&preset, w, cx);
        });
        self.form.duration_select.update(cx, |state, cx| {
            state.set_selected_value(&"5".to_string(), w, cx);
        });
        cx.notify()
    }

    /// Apply a balanced fast + high-quality MiniMax-H3 preset:
    /// 5 s, 720p landscape, 16 steps (10 half-res draft + 6 full-res), Sol-Attn + INT8-FP16.
    pub(in crate::ui) fn apply_fast_hq_preset(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.apply_quality_baseline(w, cx);
        self.form.steps = field(16, w, cx);
        self.form.step_select.update(cx, |state, cx| {
            state.set_selected_value(&"16".to_string(), w, cx);
        });
        self.form.workflow.attention = crate::model::AttentionMode::Sol;
        self.form.workflow.attention_int8 = true;
        self.form.workflow.draft_steps = 10;
        cx.notify()
    }

    pub(in crate::ui) fn toggle_turbo_preset(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        // Turning it off restores normal Sol without resetting subsequent edits.
        let enable = !self.form.workflow.sol_turbo;
        if enable {
            self.apply_fast_hq_preset(w, cx);
        }
        self.form.workflow.sol_turbo = enable;
        cx.notify();
    }

    pub(in crate::ui) fn timed_preset(
        &mut self,
        seconds: u32,
        resolution: Resolution,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (width, height, selected_preset) = if self.form.mode == Mode::FirstLast
            && let Some((img_w, img_h)) = self.form.first_frame_size
        {
            let (width, height) =
                crate::timed::aspect_fit_for_preset(img_w, img_h, resolution.short_side, true);
            (
                width,
                height,
                CanvasPreset::standard(Resolution::new(resolution.short_side, img_h > img_w)),
            )
        } else {
            let Ok((_, (width, height))) = resolution.sizes() else {
                return;
            };
            (width, height, CanvasPreset::standard(resolution))
        };
        self.form.workflow.duration_seconds = Some(seconds);
        self.form.custom_duration = false;
        self.form.seconds = field(seconds, w, cx);
        self.form.duration_select.update(cx, |state, cx| {
            state.set_selected_value(&seconds.to_string(), w, cx);
        });
        self.set_canvas_size(width, height, w, cx);
        self.form.resolution_select.update(cx, |state, cx| {
            state.set_selected_value(&selected_preset, w, cx);
        });
        self.form.frames = field(seconds * 24, w, cx);
    }

    pub(in crate::ui) fn manual_canvas(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        // Manual text-to-video uses one native H3 window, not a timed multi-window job.
        let preset = self
            .form
            .resolution_select
            .read(cx)
            .selected_value()
            .copied()
            .unwrap_or_else(|| CanvasPreset::standard(Resolution::default()));
        let frames = self
            .form
            .seconds
            .read(cx)
            .value()
            .parse()
            .ok()
            .and_then(|s| crate::timed::grid_frames(s).ok())
            .unwrap_or(124)
            .min(1025);
        self.form.workflow.duration_seconds = None;
        self.form.workflow.sol_turbo = false;
        if self.form.mode == Mode::FirstLast
            && let Some((img_w, img_h)) = self.form.first_frame_size
        {
            let (width, height) = if let Some(res) = preset.resolution {
                crate::timed::aspect_fit_for_preset(img_w, img_h, res.short_side, false)
            } else {
                crate::timed::aspect_fit_for_image(img_w, img_h, false)
            };
            self.set_canvas_size(width, height, w, cx);
        } else if preset.is_custom() {
            let width = self.form.width.read(cx).value().trim().parse::<u32>().ok();
            let height = self.form.height.read(cx).value().trim().parse::<u32>().ok();
            if let (Some(width), Some(height)) = (width, height) {
                let (width, height) = aligned_custom_canvas(width, height);
                self.set_canvas_size(width, height, w, cx);
            }
        } else {
            let canvas = preset.canvas;
            self.set_canvas_size(canvas.0, canvas.1, w, cx);
        }
        self.form.frames = field(frames, w, cx);
    }

    pub(in crate::ui) fn timed_custom_preset(
        &mut self,
        seconds: u32,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.form.workflow.duration_seconds = Some(seconds);
        self.form.custom_duration = false;
        self.form.seconds = field(seconds, w, cx);
        self.form.duration_select.update(cx, |state, cx| {
            state.set_selected_value(&seconds.to_string(), w, cx);
        });
        self.form.resolution_select.update(cx, |state, cx| {
            state.set_selected_value(&CanvasPreset::custom(), w, cx);
        });
        self.form.frames = field(seconds * 24, w, cx);
    }

    pub(in crate::ui) fn load(&mut self, r: &Request, w: &mut Window, cx: &mut Context<Self>) {
        if r.family != self.form.family {
            self.set_family(r.family, w, cx);
        }
        self.form.mode = r.mode;
        self.form.mode_select.update(cx, |state, cx| {
            state.set_selected_value(&r.mode, w, cx);
        });
        self.form.workflow = r.advanced.clone();
        self.form.post_select.update(cx, |state, cx| {
            state.set_selected_value(&r.advanced.post_upscale, w, cx);
        });
        self.form.seconds = field(r.advanced.duration_seconds.unwrap_or(5), w, cx);
        self.form.custom_duration = r
            .advanced
            .duration_seconds
            .is_some_and(|s| !crate::timed::DURATIONS.contains(&s));
        self.form.duration_select.update(cx, |state, cx| {
            let value = r
                .advanced
                .duration_seconds
                .filter(|seconds| crate::timed::DURATIONS.contains(seconds))
                .map_or_else(|| "custom".to_owned(), |seconds| seconds.to_string());
            state.set_selected_value(&value, w, cx);
        });
        self.form.pins = field(&r.advanced.pins, w, cx);
        if r.mode == Mode::RefModBake {
            self.form.workflow.source = None;
        }
        self.form.window_frames = field(r.advanced.window, w, cx);
        self.form.overlap = field(r.advanced.overlap, w, cx);
        self.form.ltx_negative = field(&r.advanced.negative_prompt, w, cx);
        self.models.download_review = None;
        self.form.fast = r.fast;
        let recipe = if r.advanced.pih3_dwd {
            "pih3_dwd"
        } else if r.advanced.fasth3_v2 {
            "fasth3_v2"
        } else if r.fast {
            "fasth3"
        } else {
            "base"
        };
        self.form.recipe_select.update(cx, |state, cx| {
            state.set_selected_value(&recipe, w, cx);
        });
        self.form.lora = effective_lora(r.family, r.mode, r.fast, r.lora.clone());
        self.form.lora_enabled = r.lora_enabled;
        self.form.prompt = prompt(r.prompt.clone(), w, cx);
        self.form.first_frame_size = if r.mode == Mode::FirstLast {
            r.first
                .as_deref()
                .and_then(|path| crate::media::image_dimensions(path).ok())
        } else {
            None
        };
        self.set_canvas_size(r.width, r.height, w, cx);
        let timed = r.family.supports_duration(r.mode) && r.advanced.duration_seconds.is_some();
        let selected = self.matching_resolution_preset(r.width, r.height, timed);
        self.form.resolution_select.update(cx, |state, cx| {
            state.set_items(Self::resolution_options(r.family, r.mode), w, cx);
            state.set_selected_value(&selected, w, cx);
        });
        self.form.steps = field(r.steps, w, cx);
        self.form.step_select.update(cx, |state, cx| {
            let value = if Mode::step_enabled(r.steps, r.fast) {
                r.steps
            } else {
                Mode::TextVideo.recipe_steps(r.fast)
            };
            state.set_items(Self::step_options(r.fast), w, cx);
            state.set_selected_value(&value.to_string(), w, cx);
        });
        self.form.seed = field(r.seed, w, cx);
        self.form.frames = field(r.frames, w, cx);
        self.form.first = r.first.clone();
        self.form.last = if r.family == ModelFamily::Wan22 {
            None
        } else {
            r.last.clone()
        };
        self.form.refs = if r.mode == Mode::RefModBake {
            backend::bake_sources(r)
                .into_iter()
                .map(Path::to_owned)
                .collect()
        } else {
            r.references.clone()
        };
        self.workspace.activate(Page::Create);
        self.notify_notice(tr!("state.reused"));
        cx.notify()
    }
}

#[cfg(test)]
mod tests {
    use super::{
        aligned_custom_canvas, effective_lora, manual_canvas_for_timed, snap_h3_frames,
        timed_canvas_from_manual,
    };
    use crate::model::ModelFamily;
    use crate::timed::Resolution;

    #[test]
    fn fast_recipe_drops_a_previously_selected_attention_mode() {
        use super::effective_attention;
        use crate::model::AttentionMode;
        assert_eq!(
            effective_attention(true, AttentionMode::Veda),
            AttentionMode::Auto
        );
        assert_eq!(
            effective_attention(true, AttentionMode::Sol),
            AttentionMode::Auto
        );
        assert_eq!(
            effective_attention(false, AttentionMode::Veda),
            AttentionMode::Veda
        );
    }

    #[test]
    fn timed_and_manual_canvas_settings_round_trip_for_the_same_canvas() {
        let resolution = Resolution::default();
        let (width, height, frames) = manual_canvas_for_timed(5, resolution).unwrap();
        assert_eq!((width, height, frames), (864, 480, 124));
        assert_eq!(
            timed_canvas_from_manual(width, height, frames, 5, resolution),
            Some((5, resolution))
        );
        assert_eq!(timed_canvas_from_manual(672, 384, 73, 5, resolution), None);
        assert_eq!(manual_canvas_for_timed(4, resolution), None);
    }

    #[test]
    fn custom_resolution_snaps_to_the_engine_grid() {
        assert_eq!(aligned_custom_canvas(854, 480), (864, 480));
        assert_eq!(aligned_custom_canvas(960, 544), (960, 544));
        assert_eq!(aligned_custom_canvas(0, 10000), (32, 8192));
    }

    #[test]
    fn unsupported_lora_is_dropped_instead_of_entering_the_request() {
        let lora = Some("adapter.safetensors".into());
        assert_eq!(
            effective_lora(
                ModelFamily::H3,
                crate::model::Mode::TextVideo,
                false,
                lora.clone()
            ),
            lora
        );
        assert_eq!(
            effective_lora(
                ModelFamily::H3,
                crate::model::Mode::TextVideo,
                true,
                lora.clone()
            ),
            None
        );
        assert_eq!(
            effective_lora(
                ModelFamily::H3,
                crate::model::Mode::ViggleSwap,
                false,
                lora.clone()
            ),
            None
        );
        assert_eq!(
            effective_lora(
                ModelFamily::LtxVideo,
                crate::model::Mode::TextVideo,
                false,
                lora
            ),
            None
        );
    }

    #[test]
    fn h3_frames_snap_to_the_17n5_grid() {
        assert_eq!(snap_h3_frames(121), 124);
        assert_eq!(snap_h3_frames(73), 73);
        assert_eq!(snap_h3_frames(1), 5);
        assert_eq!(snap_h3_frames(2000), 1025);
    }
}
