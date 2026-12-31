use super::*;
use crate::model::capabilities::{DraftCheck, DraftSupport};

impl Studio {
    pub(super) fn inspector_acceleration(&self, cx: &Context<Self>) -> Div {
        let dwd_active = self.form.workflow.pih3_dwd;
        let v2_active = self.form.workflow.fasth3_v2;
        let sol_enabled = self.form.workflow.attention == crate::model::AttentionMode::Sol;
        let int8_enabled = self.form.workflow.attention_int8;
        let renoise_enabled = self.form.workflow.sampler == crate::model::SamplerMode::Renoise;
        let mut accel = div().flex().flex_col().gap(px(5.)).pt(px(4.));
        if !self.form.fast && !v2_active {
            accel = accel.child(advanced_checkbox(
                "attention-sol",
                tr!("ui.attention_sol"),
                sol_enabled,
                cx,
                |u, checked, _| {
                    u.form.workflow.sol_turbo = false;
                    u.form.workflow.attention = if checked {
                        crate::model::AttentionMode::Sol
                    } else {
                        crate::model::AttentionMode::Auto
                    };
                },
            ));
            if self.form.mode == Mode::TextVideo && !dwd_active {
                accel = self.veda_controls(accel, cx);
            }
        }
        accel = accel.child(advanced_checkbox(
            "attention-int8",
            tr!("ui.attention_int8"),
            int8_enabled,
            cx,
            |u, checked, _| {
                u.form.workflow.attention_int8 = checked;
            },
        ));
        if self.form.family.supports_renoise(self.form.mode) && !dwd_active && !v2_active {
            accel = accel.child(advanced_checkbox(
                "sampler-renoise",
                tr!("ui.sampler_renoise"),
                renoise_enabled,
                cx,
                |u, checked, _| {
                    u.form.workflow.sampler = if checked {
                        crate::model::SamplerMode::Renoise
                    } else {
                        crate::model::SamplerMode::Euler
                    };
                },
            ));
        }
        self.draft_controls(accel, cx)
    }

    fn draft_controls(&self, mut accel: Div, cx: &Context<Self>) -> Div {
        let parse = |f: &Entity<InputState>| f.read(cx).value().trim().parse::<u32>().unwrap_or(0);
        let timed = self.form.supports_duration() && self.form.workflow.duration_seconds.is_some();
        let duration_seconds = timed.then(|| {
            if self.form.custom_duration {
                parse(&self.form.seconds)
            } else {
                self.form
                    .duration_select
                    .read(cx)
                    .selected_value()
                    .and_then(|v| v.parse::<u32>().ok())
                    .unwrap_or_else(|| parse(&self.form.seconds))
            }
        });
        let check = DraftCheck {
            mode: self.form.mode,
            fast: self.form.fast,
            pih3_dwd: self.form.workflow.pih3_dwd,
            fasth3_v2: self.form.workflow.fasth3_v2,
            duration_seconds,
            width: parse(&self.form.width),
            height: parse(&self.form.height),
            steps: self.inspector_steps(cx).unwrap_or(0),
            has_inputs: !self.form.refs.is_empty()
                || self.form.first.is_some()
                || self.form.last.is_some(),
        };
        let draft_enabled = self.form.workflow.draft_steps > 0;
        match self.form.family.draft_support(check) {
            DraftSupport::Hidden => accel,
            DraftSupport::Available => {
                accel = accel.child(advanced_checkbox(
                    "draft-upscale",
                    tr!("ui.draft_upscale"),
                    draft_enabled,
                    cx,
                    |u, checked, cx| {
                        if checked {
                            let steps = u.inspector_steps(cx).unwrap_or(16);
                            u.form.workflow.draft_steps =
                                ((steps * 5) / 8).clamp(1, steps.saturating_sub(1).max(1));
                        } else {
                            u.form.workflow.draft_steps = 0;
                        }
                    },
                ));
                accel
            }
            DraftSupport::HasInputs => accel.child(advanced_checkbox_disabled(
                "draft-upscale",
                tr!("ui.draft_upscale"),
                tr!("ui.draft_disabled_inputs"),
                cx,
            )),
            DraftSupport::LongDuration => accel.child(advanced_checkbox_disabled(
                "draft-upscale",
                tr!("ui.draft_upscale"),
                tr!("ui.draft_disabled_long"),
                cx,
            )),
            DraftSupport::StepsTooLow => accel.child(advanced_checkbox_disabled(
                "draft-upscale",
                tr!("ui.draft_upscale"),
                tr!("ui.draft_disabled_steps"),
                cx,
            )),
            DraftSupport::CanvasNotAligned64 => accel.child(advanced_checkbox_disabled(
                "draft-upscale",
                tr!("ui.draft_upscale"),
                tr!("ui.draft_disabled_canvas"),
                cx,
            )),
        }
    }

    fn veda_controls(&self, mut accel: Div, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        if !self.models.veda_patch {
            return accel
                .child(advanced_checkbox_disabled(
                    "attention-veda",
                    tr!("ui.attention_veda"),
                    tr!("ui.veda_missing"),
                    cx,
                ))
                .child(div().flex().justify_end().child(btn(
                    "download-veda-predictor",
                    tr!("ui.download"),
                    false,
                    cx,
                    |u, _, cx| {
                        u.workspace.setup_section = SetupSection::MiniMaxH3;
                        u.download_weight(backend::VEDA, cx);
                        u.open_aux(Page::Setup, cx);
                    },
                )));
        }
        let veda_enabled = self.form.workflow.attention == crate::model::AttentionMode::Veda;
        accel = accel.child(advanced_checkbox(
            "attention-veda",
            tr!("ui.attention_veda"),
            veda_enabled,
            cx,
            |u, checked, _| {
                u.form.workflow.sol_turbo = false;
                u.form.workflow.attention = if checked {
                    crate::model::AttentionMode::Veda
                } else {
                    crate::model::AttentionMode::Auto
                };
            },
        ));
        if !veda_enabled {
            return accel;
        }
        let w = self
            .form
            .width
            .read(cx)
            .value()
            .trim()
            .parse::<u32>()
            .unwrap_or(0);
        let h = self
            .form
            .height
            .read(cx)
            .value()
            .trim()
            .parse::<u32>()
            .unwrap_or(0);
        if !veda_canvas_supported(self.form.mode, w, h) {
            accel = accel.child(
                div()
                    .flex()
                    .items_start()
                    .gap(px(5.))
                    .px(px(6.))
                    .py(px(4.))
                    .rounded(px(4.))
                    .bg(theme.warning.opacity(0.10))
                    .border_1()
                    .border_color(theme.warning.opacity(0.35))
                    .child(glyph(IconName::TriangleAlert, 11., theme.warning))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(9.5))
                            .text_color(theme.warning)
                            .child(tr!("ui.veda_canvas_hint")),
                    ),
            );
        }
        accel
    }
}

fn veda_canvas_supported(mode: Mode, w: u32, h: u32) -> bool {
    let ratio_ok = h > 0 && ((w as f32 / h as f32) - (16.0 / 9.0)).abs() <= 0.25;
    let size_ok = u64::from(w) * u64::from(h) >= 896 * 512;
    mode == Mode::TextVideo && ratio_ok && size_ok
}

#[cfg(test)]
mod tests {
    use super::{Mode, veda_canvas_supported};

    #[test]
    fn veda_canvas_hint_requires_video_aspect_and_minimum_area() {
        assert!(veda_canvas_supported(Mode::TextVideo, 896, 512));
        assert!(!veda_canvas_supported(Mode::Image, 896, 512));
        assert!(!veda_canvas_supported(Mode::TextVideo, 895, 512));
        assert!(!veda_canvas_supported(Mode::TextVideo, 1024, 1024));
        assert!(!veda_canvas_supported(Mode::TextVideo, 896, 0));
    }
}
