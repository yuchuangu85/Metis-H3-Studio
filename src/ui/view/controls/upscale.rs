use super::super::components::*;
use super::super::*;

impl Studio {
    pub(in crate::ui::view) fn sr_device_controls(
        &self,
        mut prompt: Div,
        cx: &Context<Self>,
    ) -> Div {
        let Some(m) = self.sr_mode() else {
            return prompt;
        };
        prompt = prompt
            .child(label(
                cx,
                if m == Mode::SeedVR2 {
                    tr!("ui.seed_help")
                } else {
                    tr!("ui.relay_help")
                },
            ))
            .child(self.choose_row(
                Slot::Helper,
                tr!("ui.mlx_executable"),
                self.form.workflow.helper.as_deref(),
                cx,
            ))
            .child(self.choose_row(
                Slot::Weights,
                tr!("ui.mlx_weights"),
                self.form.workflow.weights.as_deref(),
                cx,
            ))
            .child(
                row()
                    .child(inspector_label(cx, tr!("ui.upscale_help")))
                    .child(btn(
                        "sr2",
                        "2×",
                        self.form.workflow.scale == 2,
                        cx,
                        |u, _, cx| {
                            u.form.workflow.scale = 2;
                            cx.notify()
                        },
                    ))
                    .child(btn(
                        "sr4",
                        "4×",
                        self.form.workflow.scale == 4,
                        cx,
                        |u, _, cx| {
                            u.form.workflow.scale = 4;
                            cx.notify()
                        },
                    )),
            );
        prompt
    }

    pub(in crate::ui::view) fn sr_params_controls(
        &self,
        mut prompt: Div,
        cx: &Context<Self>,
    ) -> Div {
        let still = self.form.is_still_output();
        match self.sr_mode() {
            Some(Mode::RelayVSR) => {
                if !still {
                    let mut presets = row()
                        .flex_wrap()
                        .child(inspector_label(cx, tr!("ui.keyframe_interval")));
                    for n in [1, 7, 15, 31] {
                        presets = presets.child(btn(
                            format!("relay-{n}"),
                            tr!("ui.frames_unit", @n = n),
                            self.form.workflow.relay_interval == n,
                            cx,
                            move |u, _, cx| {
                                u.form.workflow.relay_interval = n;
                                cx.notify()
                            },
                        ));
                    }
                    prompt = prompt.child(presets);
                }
                let mut detail = row()
                    .flex_wrap()
                    .child(inspector_label(cx, tr!("ui.residual_detail")));
                for n in [0, 50, 85, 100] {
                    detail = detail.child(btn(
                        format!("detail-{n}"),
                        format!("{n}%"),
                        self.form.workflow.relay_detail == n,
                        cx,
                        move |u, _, cx| {
                            u.form.workflow.relay_detail = n;
                            cx.notify()
                        },
                    ));
                }
                prompt =
                    prompt
                        .child(detail)
                        .child(num(cx, tr!("ui.upscale_seed"), &self.form.seed));
            }
            Some(Mode::SeedVR2) => {
                if !still {
                    let mut windows = row()
                        .flex_wrap()
                        .child(inspector_label(cx, tr!("ui.temporal_window")));
                    for n in [1, 5, 9, 13] {
                        windows = windows.child(btn(
                            format!("srw-{n}"),
                            n.to_string(),
                            self.form.workflow.sr_window == n,
                            cx,
                            move |u, _, cx| {
                                u.form.workflow.sr_window = n;
                                cx.notify()
                            },
                        ));
                    }
                    prompt = prompt.child(windows);
                }
                let mut tiles = row()
                    .flex_wrap()
                    .child(inspector_label(cx, tr!("ui.tiles")));
                for (n, k) in [(128, 16), (256, 32), (512, 64)] {
                    tiles = tiles.child(btn(
                        format!("srt-{n}"),
                        format!("{n}/{k}"),
                        self.form.workflow.tile_size == n,
                        cx,
                        move |u, _, cx| {
                            u.form.workflow.tile_size = n;
                            u.form.workflow.tile_overlap = k;
                            cx.notify()
                        },
                    ));
                }
                prompt = prompt
                    .child(tiles)
                    .child(num(cx, tr!("ui.upscale_seed"), &self.form.seed))
                    .child(self.seedvr2_flags_row(cx));
            }
            _ => {}
        }
        prompt
    }

    fn seedvr2_flags_row(&self, cx: &Context<Self>) -> Div {
        let quant_label = if self.form.workflow.seed_fp16 {
            tr!("ui.fp16")
        } else {
            tr!("ui.int8")
        };
        let quant_control = if self.form.detected_seed_fp16.is_some() {
            disabled_btn("seed-quant", quant_label, tr!("ui.seed_quant_locked"), cx)
                .into_any_element()
        } else {
            btn("seed-quant", quant_label, true, cx, |u, _, cx| {
                u.form.workflow.seed_fp16 = !u.form.workflow.seed_fp16;
                cx.notify()
            })
            .into_any_element()
        };
        let mut group =
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(row().child(quant_control).child(btn(
                    "seed-color",
                    tr!("ui.color_correction"),
                    !self.form.workflow.no_color_correct,
                    cx,
                    |u, _, cx| {
                        u.form.workflow.no_color_correct = !u.form.workflow.no_color_correct;
                        cx.notify()
                    },
                )));
        if self.form.detected_seed_fp16.is_some() {
            group = group.child(inline_hint(cx, tr!("ui.seed_quant_locked")));
        }
        group
    }
}
