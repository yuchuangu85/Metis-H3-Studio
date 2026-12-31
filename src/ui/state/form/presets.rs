use super::rules::aligned_custom_canvas;
use super::*;

impl Studio {
    /// Apply the MiniMax-H3 text-video quality baseline from the A/B comparison:
    /// 5 s, 720p landscape, 20 steps, base recipe, no LoRA, seed 42. Keeps the prompt.
    pub(in crate::ui) fn apply_quality_baseline(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.suspend_brush(cx);
        self.form.first_frame_size = None;
        let baseline = Request {
            width: 1280,
            height: 720,
            frames: 120,
            steps: 20,
            seed: 42,
            lora: downloaded_lora(&self.settings.models),
            lora_enabled: false,
            advanced: crate::model::Options {
                duration_seconds: Some(5),
                ..Default::default()
            },
            ..Default::default()
        };
        self.form.seed = field(baseline.seed, w, cx);
        self.apply_form_request(baseline, w, cx);
        cx.notify()
    }

    /// Apply a balanced fast + high-quality MiniMax-H3 preset:
    /// 5 s, 720p landscape, 16 steps (10 half-res draft + 6 full-res), Sol-Attn + INT8-FP16.
    pub(in crate::ui) fn apply_fast_hq_preset(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.apply_quality_baseline(w, cx);
        if self.form.family != ModelFamily::H3 || self.form.mode != Mode::TextVideo {
            return;
        }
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
            if self.form.family != ModelFamily::H3 || self.form.mode != Mode::TextVideo {
                return;
            }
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
        let seconds = self
            .form
            .max_duration_seconds()
            .map_or(seconds, |max| seconds.min(max));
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
        self.set_seconds_value(seconds, w, cx);
        self.form.duration_select.update(cx, |state, cx| {
            state.set_selected_value(&seconds.to_string(), w, cx);
        });
        self.set_canvas_size(width, height, w, cx);
        self.form.resolution_select.update(cx, |state, cx| {
            state.set_selected_value(&selected_preset, w, cx);
        });
        self.set_frames_value(seconds * 24, w, cx);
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
        let frames = self.form.max_frames().map_or(frames, |max| frames.min(max));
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
                let (width, height) = aligned_custom_canvas(self.form.family, width, height);
                self.set_canvas_size(width, height, w, cx);
            }
        } else {
            let canvas = preset.canvas;
            self.set_canvas_size(canvas.0, canvas.1, w, cx);
        }
        self.set_frames_value(frames, w, cx);
    }

    pub(in crate::ui) fn timed_custom_preset(
        &mut self,
        seconds: u32,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let seconds = self
            .form
            .max_duration_seconds()
            .map_or(seconds, |max| seconds.min(max));
        self.form.workflow.duration_seconds = Some(seconds);
        self.form.custom_duration = false;
        self.set_seconds_value(seconds, w, cx);
        self.form.duration_select.update(cx, |state, cx| {
            state.set_selected_value(&seconds.to_string(), w, cx);
        });
        self.form.resolution_select.update(cx, |state, cx| {
            state.set_selected_value(&CanvasPreset::custom(), w, cx);
        });
        self.set_frames_value(seconds * 24, w, cx);
    }
}
