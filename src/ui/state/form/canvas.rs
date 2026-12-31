use super::rules::aligned_custom_canvas;
use super::*;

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

    pub(in crate::ui) fn clamp_frames(
        &mut self,
        commit: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Ok(frames) = self.form.frames.read(cx).value().trim().parse::<u32>() else {
            return;
        };
        if let Some(max) = self.form.max_frames()
            && frames > max
        {
            self.set_frames_value(max, w, cx);
            return;
        }
        if commit
            && self.form.mode != Mode::LongClip
            && !self.form.family.valid_frames(frames, &self.form.workflow)
        {
            let snapped = self.form.family.snap_frames(frames, &self.form.workflow);
            self.set_frames_value(snapped, w, cx);
        }
    }

    pub(in crate::ui) fn clamp_custom_seconds(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Ok(seconds) = self.form.seconds.read(cx).value().trim().parse::<u32>() else {
            return;
        };
        let max = self.form.max_duration_seconds().unwrap_or(300);
        let clamped = seconds.clamp(1, max);
        if clamped != seconds {
            self.set_seconds_value(clamped, w, cx);
        }
        if clamped > ModelFamily::SINGLE_PASS_MAX_SECONDS {
            self.form.workflow.draft_steps = 0;
        }
        cx.notify();
    }

    pub(super) fn matching_resolution_preset(
        &self,
        width: u32,
        height: u32,
        timed: bool,
    ) -> CanvasPreset {
        let presets =
            Self::resolution_presets(self.form.family, self.form.mode, self.form.first_frame_size);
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
        let items =
            Self::resolution_options(self.form.family, self.form.mode, self.form.first_frame_size);
        self.form.resolution_select.update(cx, |state, cx| {
            state.set_items(items, w, cx);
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
                    let multiple = self.form.family.resolution_multiple();
                    let valid = if timed {
                        crate::timed::sizes_for_output(cur_w, matched_h).is_some()
                    } else {
                        cur_w.is_multiple_of(multiple)
                            && matched_h.is_multiple_of(multiple)
                            && self.form.family.allows_resolution(cur_w, matched_h)
                    };
                    if commit && !valid {
                        cur_w = aligned_custom_canvas(self.form.family, cur_w, cur_w).0;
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
                let multiple = self.form.family.resolution_multiple();
                let valid = if timed {
                    crate::timed::sizes_for_output(matched_w, cur_h).is_some()
                } else {
                    matched_w.is_multiple_of(multiple)
                        && cur_h.is_multiple_of(multiple)
                        && self.form.family.allows_resolution(matched_w, cur_h)
                };
                if commit && !valid {
                    cur_h = aligned_custom_canvas(self.form.family, cur_h, cur_h).1;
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
                    let cur_w = aligned_custom_canvas(self.form.family, cur_w, cur_w).0;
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
                let (width, height) = aligned_custom_canvas(self.form.family, width, height);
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
}
