use super::*;

impl GenerationForm {
    pub(in crate::ui::state) fn request(&self, cx: &Context<Studio>) -> Result<Request, String> {
        let number = |f: &Entity<InputState>, name: &str| -> Result<u32, String> {
            f.read(cx)
                .value()
                .trim()
                .parse()
                .map_err(|_| tr!("state.nonnegative", @name = name))
        };
        if self.mode.upscale() || self.mode == Mode::RefModBake {
            return Ok(rules::normalize(Request {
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
            }));
        }
        let mut options = self.workflow.clone();
        if self.family != ModelFamily::H3 {
            options.negative_prompt = self.ltx_negative.read(cx).value().trim().to_owned();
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
        let steps = if self.has_recipe_step_constraint() {
            let selected = self
                .step_select
                .read(cx)
                .selected_value()
                .and_then(|value| value.parse().ok())
                .unwrap_or_else(|| self.mode.recipe_steps(self.fast));
            options::sampling_steps(self.fast, &options, selected)
        } else {
            number(&self.steps, tr!("state.steps"))?
        };
        Ok(rules::normalize(Request {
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
            first: self.first.clone(),
            last: self.last.clone(),
            references: self.refs.clone(),
            fast: self.fast,
            lora: self.lora.clone(),
            lora_enabled: self.lora_enabled,
        }))
    }
}
