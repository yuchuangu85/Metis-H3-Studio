use super::*;
use crate::timed::Resolution;

impl Studio {
    pub(super) fn request(&self, cx: &Context<Self>) -> Result<Request, String> {
        let number = |f: &Entity<InputState>, name: &str| -> Result<u32, String> {
            f.read(cx)
                .value()
                .trim()
                .parse()
                .map_err(|_| tr!("state.nonnegative", @name = name))
        };
        let fl = matches!(self.mode, Mode::FirstLast | Mode::LongClip);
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
        let steps = if matches!(
            self.mode,
            Mode::TextVideo | Mode::FirstLast | Mode::LongClip
        ) {
            self.step_select
                .read(cx)
                .selected_value()
                .and_then(|value| value.parse().ok())
                .filter(|value| *value != 4 || self.fast)
                .unwrap_or(20)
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
            references: if matches!(
                self.mode,
                Mode::Image | Mode::Reference | Mode::Replace | Mode::ViggleSwap | Mode::Repaint
            ) {
                self.refs.clone()
            } else {
                vec![]
            },
            fast: self.fast,
            lora: self.lora.clone(),
        })
    }

    pub(super) fn refresh_select_labels(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let mode = self.mode_select.read(cx).selected_value().copied();
        self.mode_select.update(cx, |state, cx| {
            state.set_items(Self::mode_options(), w, cx);
            if let Some(mode) = mode {
                state.set_selected_value(&mode, w, cx);
            }
        });
        let fast = self.fast;
        let steps = self.step_select.read(cx).selected_value().cloned();
        self.step_select.update(cx, |state, cx| {
            state.set_items(Self::step_options(fast), w, cx);
            if let Some(steps) = steps {
                state.set_selected_value(&steps, w, cx);
            }
        });
        let patch = backend::file(&self.settings.models.join(backend::FAST));
        let recipe = self.recipe_select.read(cx).selected_value().copied();
        self.recipe_select.update(cx, |state, cx| {
            state.set_items(Self::recipe_options(patch), w, cx);
            if let Some(recipe) = recipe {
                state.set_selected_value(&recipe, w, cx);
            }
        });
        let post = self.post_select.read(cx).selected_value().copied();
        self.post_select.update(cx, |state, cx| {
            state.set_items(Self::post_options(), w, cx);
            if let Some(post) = post {
                state.set_selected_value(&post, w, cx);
            }
        });
        let duration = self.duration_select.read(cx).selected_value().cloned();
        self.duration_select.update(cx, |state, cx| {
            state.set_items(Self::duration_options(), w, cx);
            if let Some(duration) = duration {
                state.set_selected_value(&duration, w, cx);
            }
        });
        let resolution = self.resolution_select.read(cx).selected_value().cloned();
        self.resolution_select.update(cx, |state, cx| {
            state.set_items(Self::resolution_options(), w, cx);
            if let Some(resolution) = resolution {
                state.set_selected_value(&resolution, w, cx);
            }
        });
    }

    pub(in crate::ui) fn mode(&mut self, m: Mode, w: &mut Window, cx: &mut Context<Self>) {
        if m == self.mode {
            return;
        }
        if self.workflow.duration_seconds.is_some() {
            self.width = field(672, w, cx);
            self.height = field(384, w, cx);
            self.frames = field(73, w, cx);
        }
        if m == Mode::Image || self.mode == Mode::Image {
            let (x, y) = if m == Mode::Image {
                (2048, 2048)
            } else {
                (672, 384)
            };
            self.width = field(x, w, cx);
            self.height = field(y, w, cx);
        }
        self.steps = field(
            if matches!(m, Mode::Image | Mode::ViggleSwap) {
                6
            } else {
                20
            },
            w,
            cx,
        );
        self.step_select.update(cx, |state, cx| {
            state.set_items(Self::step_options(false), w, cx);
            state.set_selected_value(&"20".to_owned(), w, cx);
        });
        self.recipe_select.update(cx, |state, cx| {
            state.set_selected_value(&"base", w, cx);
        });
        self.post_select.update(cx, |state, cx| {
            state.set_selected_value(&None, w, cx);
        });
        self.duration_select.update(cx, |state, cx| {
            state.set_selected_value(&"5".to_owned(), w, cx);
        });
        self.resolution_select.update(cx, |state, cx| {
            state.set_selected_value(&Resolution::default(), w, cx);
        });
        if m == Mode::ViggleSwap {
            self.width = field(1024, w, cx);
            self.height = field(576, w, cx);
        }
        self.fast = false;
        self.lora = None;
        self.refs.clear();
        self.workflow = Default::default();
        self.pins = field("", w, cx);
        self.workflow.joint_window = m == Mode::LongClip;
        self.workflow.helper = crate::upscale::built_helper(m);
        self.window_frames = field(self.workflow.window, w, cx);
        self.overlap = field(self.workflow.overlap, w, cx);
        if m == Mode::LongClip || self.mode == Mode::LongClip {
            self.frames = field(if m == Mode::LongClip { 141 } else { 73 }, w, cx);
        }
        if matches!(m, Mode::ViggleSwap | Mode::Replace)
            && self.prompt.read(cx).value().trim().is_empty()
        {
            self.prompt = prompt(tr!("state.default_swap_prompt").into(), w, cx);
        }
        if m == Mode::TextVideo {
            self.timed_preset(5, Resolution::default(), w, cx);
        }
        self.download_review = None;
        self.mode = m;
        self.mode_select.update(cx, |state, cx| {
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
        self.workflow.duration_seconds = Some(seconds);
        self.custom_duration = false;
        self.seconds = field(seconds, w, cx);
        self.duration_select.update(cx, |state, cx| {
            state.set_selected_value(&seconds.to_string(), w, cx);
        });
        self.width = field(width, w, cx);
        self.height = field(height, w, cx);
        self.resolution_select.update(cx, |state, cx| {
            state.set_selected_value(&resolution, w, cx);
        });
        self.frames = field(seconds * 24, w, cx);
    }

    pub(in crate::ui) fn manual_canvas(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        // Manual text-to-video uses one native H3 window, not a timed multi-window job.
        let resolution = self
            .resolution_select
            .read(cx)
            .selected_value()
            .copied()
            .unwrap_or_default();
        let Ok((canvas, _)) = resolution.sizes() else {
            return;
        };
        let frames = self
            .seconds
            .read(cx)
            .value()
            .parse()
            .ok()
            .and_then(|s| crate::timed::grid_frames(s).ok())
            .unwrap_or(124)
            .min(1025);
        self.workflow.duration_seconds = None;
        self.width = field(canvas.0, w, cx);
        self.height = field(canvas.1, w, cx);
        self.frames = field(frames, w, cx);
    }

    pub(in crate::ui) fn load(&mut self, r: &Request, w: &mut Window, cx: &mut Context<Self>) {
        self.mode = r.mode;
        self.mode_select.update(cx, |state, cx| {
            state.set_selected_value(&r.mode, w, cx);
        });
        self.workflow = r.advanced.clone();
        self.post_select.update(cx, |state, cx| {
            state.set_selected_value(&r.advanced.post_upscale, w, cx);
        });
        self.seconds = field(r.advanced.duration_seconds.unwrap_or(5), w, cx);
        self.custom_duration = r
            .advanced
            .duration_seconds
            .is_some_and(|s| !crate::timed::DURATIONS.contains(&s));
        self.duration_select.update(cx, |state, cx| {
            let value = r
                .advanced
                .duration_seconds
                .filter(|seconds| crate::timed::DURATIONS.contains(seconds))
                .map_or_else(|| "custom".to_owned(), |seconds| seconds.to_string());
            state.set_selected_value(&value, w, cx);
        });
        self.pins = field(&r.advanced.pins, w, cx);
        if r.mode == Mode::RefModBake {
            self.workflow.source = None;
        }
        self.window_frames = field(r.advanced.window, w, cx);
        self.overlap = field(r.advanced.overlap, w, cx);
        self.download_review = None;
        self.fast = r.fast;
        self.recipe_select.update(cx, |state, cx| {
            state.set_selected_value(if r.fast { &"fasth3" } else { &"base" }, w, cx);
        });
        self.lora = r.lora.clone();
        self.prompt = prompt(r.prompt.clone(), w, cx);
        self.width = field(r.width, w, cx);
        self.height = field(r.height, w, cx);
        self.resolution_select.update(cx, |state, cx| {
            let value = crate::timed::resolution(r.width, r.height).unwrap_or_default();
            state.set_selected_value(&value, w, cx);
        });
        self.steps = field(r.steps, w, cx);
        self.step_select.update(cx, |state, cx| {
            let value = if r.fast && r.steps == 4 {
                4
            } else if [8, 12, 16, 20].contains(&r.steps) {
                r.steps
            } else {
                20
            };
            state.set_items(Self::step_options(r.fast), w, cx);
            state.set_selected_value(&value.to_string(), w, cx);
        });
        self.seed = field(r.seed, w, cx);
        self.frames = field(r.frames, w, cx);
        self.first = r.first.clone();
        self.last = r.last.clone();
        self.refs = if r.mode == Mode::RefModBake {
            backend::bake_sources(r)
                .into_iter()
                .map(Path::to_owned)
                .collect()
        } else {
            r.references.clone()
        };
        self.page = Page::Create;
        self.last_workspace = Page::Create;
        self.browser_open = true;
        self.inspector_open = true;
        self.queue_open = true;
        self.advanced = true;
        self.notice = tr!("state.reused").into();
        cx.notify()
    }
}
