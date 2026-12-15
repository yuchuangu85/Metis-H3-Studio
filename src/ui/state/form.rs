use super::*;
use crate::timed::Resolution;

pub(in crate::ui) struct GenerationForm {
    pub(in crate::ui) advanced: bool,
    pub(in crate::ui) custom_duration: bool,
    pub(in crate::ui) mode: Mode,
    pub(in crate::ui) workflow: crate::model::Options,
    pub(in crate::ui) window_frames: Entity<InputState>,
    pub(in crate::ui) overlap: Entity<InputState>,
    pub(in crate::ui) pins: Entity<InputState>,
    pub(in crate::ui) prompt: Entity<TextareaState>,
    pub(in crate::ui) width: Entity<InputState>,
    pub(in crate::ui) height: Entity<InputState>,
    pub(in crate::ui) frames: Entity<InputState>,
    pub(in crate::ui) seconds: Entity<InputState>,
    pub(in crate::ui) steps: Entity<InputState>,
    pub(in crate::ui) step_select: Entity<SelectState<SearchableVec<StepChoice>>>,
    pub(in crate::ui) mode_select: Entity<SelectState<SearchableVec<ModeChoice>>>,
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
    pub(in crate::ui) _subscriptions: Vec<Subscription>,
}

impl GenerationForm {
    pub(super) fn request(&self, cx: &Context<Studio>) -> Result<Request, String> {
        let number = |f: &Entity<InputState>, name: &str| -> Result<u32, String> {
            f.read(cx)
                .value()
                .trim()
                .parse()
                .map_err(|_| tr!("state.nonnegative", @name = name))
        };
        let fl = self.mode.supports_endpoints();
        if self.mode.upscale() || self.mode == Mode::RefModBake {
            return Ok(Request {
                mode: self.mode,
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
        let (width, height) = if duration.is_some() {
            let resolution = self
                .resolution_select
                .read(cx)
                .selected_value()
                .copied()
                .unwrap_or_default();
            let (_, output) = resolution.sizes()?;
            output
        } else {
            (
                number(&self.width, tr!("state.width"))?,
                number(&self.height, tr!("state.height"))?,
            )
        };
        if self.mode == Mode::ViggleSwap {
            options.pins = self.pins.read(cx).value().trim().to_owned();
        }
        if self.mode == Mode::LongClip {
            options.window = number(&self.window_frames, tr!("state.window"))?;
            options.overlap = number(&self.overlap, tr!("state.overlap"))?;
        }
        let steps = if self.mode.supports_fast() {
            self.step_select
                .read(cx)
                .selected_value()
                .and_then(|value| value.parse().ok())
                .filter(|&value| Mode::step_enabled(value, self.fast))
                .unwrap_or_else(|| self.mode.recipe_steps(self.fast))
        } else {
            number(&self.steps, tr!("state.steps"))?
        };
        Ok(Request {
            mode: self.mode,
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
            last: if fl { self.last.clone() } else { None },
            references: if self.mode.max_references() > 0 {
                self.refs.clone()
            } else {
                vec![]
            },
            fast: self.fast,
            lora: self.lora.clone(),
        })
    }
}

impl Studio {
    pub(in crate::ui) fn refresh_recipe(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.models.refresh_patch = false;
        self.models.fast_patch = backend::file(&self.settings.models.join(backend::FAST));
        let recipe = if self.form.fast { "fasth3" } else { "base" };
        self.form.recipe_select.update(cx, |state, cx| {
            state.set_items(Self::recipe_options(self.models.fast_patch), w, cx);
            state.set_selected_value(&recipe, w, cx);
        });
    }

    pub(super) fn refresh_select_labels(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let mode = self.form.mode_select.read(cx).selected_value().copied();
        self.form.mode_select.update(cx, |state, cx| {
            state.set_items(Self::mode_options(), w, cx);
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
            state.set_items(Self::duration_options(), w, cx);
            if let Some(duration) = duration {
                state.set_selected_value(&duration, w, cx);
            }
        });
        let resolution = self
            .form
            .resolution_select
            .read(cx)
            .selected_value()
            .cloned();
        self.form.resolution_select.update(cx, |state, cx| {
            state.set_items(Self::resolution_options(), w, cx);
            if let Some(resolution) = resolution {
                state.set_selected_value(&resolution, w, cx);
            }
        });
    }

    pub(in crate::ui) fn mode(&mut self, m: Mode, w: &mut Window, cx: &mut Context<Self>) {
        if m == self.form.mode {
            return;
        }
        if self.form.workflow.duration_seconds.is_some() {
            self.form.width = field(672, w, cx);
            self.form.height = field(384, w, cx);
            self.form.frames = field(73, w, cx);
        }
        if m == Mode::Image || self.form.mode == Mode::Image {
            let (x, y) = if m == Mode::Image {
                (2048, 2048)
            } else {
                (672, 384)
            };
            self.form.width = field(x, w, cx);
            self.form.height = field(y, w, cx);
        }
        self.form.steps = field(m.default_steps(), w, cx);
        self.form.step_select.update(cx, |state, cx| {
            state.set_items(Self::step_options(false), w, cx);
            state.set_selected_value(&Mode::TextVideo.default_steps().to_string(), w, cx);
        });
        self.form.recipe_select.update(cx, |state, cx| {
            state.set_selected_value(&"base", w, cx);
        });
        self.form.post_select.update(cx, |state, cx| {
            state.set_selected_value(&None, w, cx);
        });
        self.form.duration_select.update(cx, |state, cx| {
            state.set_selected_value(&"5".to_owned(), w, cx);
        });
        self.form.resolution_select.update(cx, |state, cx| {
            state.set_selected_value(&Resolution::default(), w, cx);
        });
        if m == Mode::ViggleSwap {
            self.form.width = field(1024, w, cx);
            self.form.height = field(576, w, cx);
        }
        self.form.fast = false;
        self.form.lora = None;
        self.form.refs.clear();
        self.form.workflow = Default::default();
        self.form.pins = field("", w, cx);
        self.form.workflow.joint_window = m == Mode::LongClip;
        self.form.workflow.helper = crate::upscale::built_helper(m);
        self.form.window_frames = field(self.form.workflow.window, w, cx);
        self.form.overlap = field(self.form.workflow.overlap, w, cx);
        if m == Mode::LongClip || self.form.mode == Mode::LongClip {
            self.form.frames = field(if m == Mode::LongClip { 141 } else { 73 }, w, cx);
        }
        if matches!(m, Mode::ViggleSwap | Mode::Replace)
            && self.form.prompt.read(cx).value().trim().is_empty()
        {
            self.form.prompt = prompt(tr!("state.default_swap_prompt").into(), w, cx);
        }
        if m.supports_timeline() {
            self.timed_preset(5, Resolution::default(), w, cx);
        }
        self.models.download_review = None;
        self.form.mode = m;
        self.form.mode_select.update(cx, |state, cx| {
            state.set_selected_value(&m, w, cx);
        });
        self.notice.clear();
        cx.notify()
    }

    pub(in crate::ui) fn timed_preset(
        &mut self,
        seconds: u32,
        resolution: Resolution,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Ok((_, (width, height))) = resolution.sizes() else {
            return;
        };
        self.form.workflow.duration_seconds = Some(seconds);
        self.form.custom_duration = false;
        self.form.seconds = field(seconds, w, cx);
        self.form.duration_select.update(cx, |state, cx| {
            state.set_selected_value(&seconds.to_string(), w, cx);
        });
        self.form.width = field(width, w, cx);
        self.form.height = field(height, w, cx);
        self.form.resolution_select.update(cx, |state, cx| {
            state.set_selected_value(&resolution, w, cx);
        });
        self.form.frames = field(seconds * 24, w, cx);
    }

    pub(in crate::ui) fn manual_canvas(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        // Manual text-to-video uses one native H3 window, not a timed multi-window job.
        let resolution = self
            .form
            .resolution_select
            .read(cx)
            .selected_value()
            .copied()
            .unwrap_or_default();
        let Ok((canvas, _)) = resolution.sizes() else {
            return;
        };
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
        self.form.width = field(canvas.0, w, cx);
        self.form.height = field(canvas.1, w, cx);
        self.form.frames = field(frames, w, cx);
    }

    pub(in crate::ui) fn load(&mut self, r: &Request, w: &mut Window, cx: &mut Context<Self>) {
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
        self.models.download_review = None;
        self.form.fast = r.fast;
        self.form.recipe_select.update(cx, |state, cx| {
            state.set_selected_value(if r.fast { &"fasth3" } else { &"base" }, w, cx);
        });
        self.form.lora = r.lora.clone();
        self.form.prompt = prompt(r.prompt.clone(), w, cx);
        self.form.width = field(r.width, w, cx);
        self.form.height = field(r.height, w, cx);
        self.form.resolution_select.update(cx, |state, cx| {
            let value = crate::timed::resolution(r.width, r.height).unwrap_or_default();
            state.set_selected_value(&value, w, cx);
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
        self.form.last = r.last.clone();
        self.form.refs = if r.mode == Mode::RefModBake {
            backend::bake_sources(r)
                .into_iter()
                .map(Path::to_owned)
                .collect()
        } else {
            r.references.clone()
        };
        self.workspace.activate(Page::Create);
        self.form.advanced = true;
        self.notice = tr!("state.reused").into();
        cx.notify()
    }
}
