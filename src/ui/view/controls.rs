use super::components::*;
use super::*;
use gpui_kit::prelude::FluentBuilder;

impl Studio {
    pub(super) fn sr_mode(&self) -> Option<Mode> {
        if self.form.mode.upscale() {
            Some(self.form.mode)
        } else {
            self.form.workflow.post_upscale
        }
    }

    pub(super) fn source_controls(&self, mut prompt: Div, cx: &Context<Self>) -> Div {
        if self.form.supports_endpoints() {
            let last_supported = self.form.family.supports_last_frame(self.form.mode);
            prompt = prompt.child(self.choose_row(
                Slot::First,
                tr!("ui.choose_first"),
                self.form.first.as_deref(),
                cx,
            ));
            if last_supported {
                prompt = prompt.child(self.choose_row(
                    Slot::Last,
                    tr!("ui.choose_last"),
                    self.form.last.as_deref(),
                    cx,
                ));
            }
            if self.form.first.is_some() || self.form.last.is_some() {
                prompt = prompt.child(btn(
                    "clear-fl",
                    if last_supported {
                        tr!("ui.clear_keyframes")
                    } else {
                        tr!("ui.clear_first_frame")
                    },
                    false,
                    cx,
                    |u, _, cx| {
                        u.form.first = None;
                        u.form.last = None;
                        u.form.first_frame_size = None;
                        cx.notify()
                    },
                ));
            }
        }
        if matches!(
            self.form.mode,
            Mode::Repaint | Mode::Replace | Mode::ViggleSwap
        ) || self.form.mode.upscale()
        {
            prompt = prompt.child(self.choose_row(
                Slot::Source,
                if self.form.mode.upscale() {
                    tr!("ui.source_media")
                } else {
                    tr!("ui.source_video")
                },
                self.form.workflow.source.as_deref(),
                cx,
            ));
        }
        match self.form.mode {
            Mode::RefModBake => {
                prompt = prompt.child(inspector_label(cx, tr!("ui.bake_refmod_help")))
            }
            Mode::RefModVideo => {
                prompt = prompt
                    .child(inspector_label(cx, tr!("ui.use_refmod_help")))
                    .child(self.choose_row(
                        Slot::Source,
                        tr!("ui.choose_refmod"),
                        self.form.workflow.source.as_deref(),
                        cx,
                    ))
            }
            Mode::Repaint => {
                prompt = prompt
                    .child(inspector_label(cx, tr!("ui.repaint_help")))
                    .child(self.choose_row(
                        Slot::Mask,
                        tr!("ui.mask"),
                        self.form.workflow.mask.as_deref(),
                        cx,
                    ))
            }
            Mode::ViggleSwap => {
                prompt = prompt
                    .child(inspector_label(cx, tr!("ui.viggle_help")))
                    .child(num(cx, tr!("ui.pins"), &self.form.pins))
            }
            Mode::Replace => {
                prompt = prompt
                    .child(inspector_label(cx, tr!("ui.replace_help")))
                    .child(self.choose_row(
                        Slot::Character,
                        tr!("ui.character"),
                        self.form.refs.first().map(|p| p.as_path()),
                        cx,
                    ))
            }
            Mode::LongClip => {
                prompt = prompt
                    .child(inspector_label(cx, tr!("ui.longclip_help")))
                    .child(
                        row()
                            .child(num(cx, tr!("ui.total_frames"), &self.form.frames))
                            .child(num(cx, tr!("ui.window_frames"), &self.form.window_frames))
                            .child(num(cx, tr!("ui.overlap_frames"), &self.form.overlap)),
                    )
            }
            _ => {}
        }
        prompt
    }

    pub(super) fn sr_device_controls(&self, mut prompt: Div, cx: &Context<Self>) -> Div {
        let sr_mode = self.sr_mode();
        if let Some(m) = sr_mode {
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
        }
        prompt
    }

    pub(super) fn refmod_controls(&self, mut prompt: Div, cx: &Context<Self>) -> Div {
        if matches!(self.form.mode, Mode::RefModVideo | Mode::RefModBake) {
            let mut weights = row().child(label(
                cx,
                if self.form.mode == Mode::RefModBake {
                    tr!("ui.retention")
                } else {
                    tr!("ui.refmod_strength")
                },
            ));
            for n in [15, 40, 70, 100] {
                weights = weights.child(btn(
                    format!("ref-strength-{n}"),
                    format!("{n}%"),
                    self.form.workflow.ref_strength == n,
                    cx,
                    move |u, _, cx| {
                        u.form.workflow.ref_strength = n;
                        cx.notify()
                    },
                ));
            }
            prompt = prompt.child(weights);
            if self.form.mode == Mode::RefModVideo {
                prompt = prompt.child(btn(
                    "more-refmods",
                    tr!("ui.add_modules"),
                    false,
                    cx,
                    |u, w, cx| u.choose(Slot::Modules, w, cx),
                ));
                for (i, (p, level)) in self.form.workflow.extra_modules.iter().enumerate() {
                    let mut r = row().child(inspector_label(cx, p.display().to_string()));
                    for n in [15, 40, 70, 100] {
                        r = r.child(btn(
                            format!("extra-mod-{i}-{n}"),
                            format!("{n}%"),
                            *level == n,
                            cx,
                            move |u, _, cx| {
                                if let Some(m) = u.form.workflow.extra_modules.get_mut(i) {
                                    m.1 = n;
                                }
                                cx.notify()
                            },
                        ));
                    }
                    prompt = prompt.child(r.child(btn(
                        format!("rm-mod-{i}"),
                        tr!("ui.remove"),
                        false,
                        cx,
                        move |u, _, cx| {
                            if i < u.form.workflow.extra_modules.len() {
                                u.form.workflow.extra_modules.remove(i);
                            }
                            cx.notify()
                        },
                    )));
                }
            }
        }
        prompt
    }

    pub(super) fn repaint_controls(&self, mut prompt: Div, cx: &Context<Self>) -> Div {
        if self.form.mode == Mode::Repaint {
            prompt = prompt.child(btn(
                "outpaint",
                tr!("ui.outpaint"),
                self.form.workflow.outpaint,
                cx,
                |u, _, cx| {
                    u.form.workflow.outpaint = !u.form.workflow.outpaint;
                    cx.notify();
                },
            ));
            prompt = prompt.child(btn(
                "facefix",
                tr!("ui.facefix"),
                self.form.workflow.facefix,
                cx,
                |u, _, cx| {
                    u.form.workflow.facefix = !u.form.workflow.facefix;
                    cx.notify()
                },
            ));
            let mut r = row()
                .flex_wrap()
                .child(inspector_label(cx, tr!("ui.denoise")));
            for n in [25, 50, 75, 85, 100] {
                r = r.child(btn(
                    format!("denoise-{n}"),
                    format!("{n}%"),
                    self.form.workflow.denoise == n,
                    cx,
                    move |u, _, cx| {
                        u.form.workflow.denoise = n;
                        cx.notify()
                    },
                ));
            }
            prompt = prompt.child(r);
            let mut auto = row()
                .flex_wrap()
                .child(inspector_label(cx, tr!("mask.tools")));
            auto = auto
                .child(btn(
                    "detect-face-mask",
                    tr!("mask.auto_face"),
                    false,
                    cx,
                    |u, _, cx| u.detect_subject_mask(true, cx),
                ))
                .child(btn(
                    "detect-person-mask",
                    tr!("mask.auto_person"),
                    false,
                    cx,
                    |u, _, cx| u.detect_subject_mask(false, cx),
                ))
                .child(btn(
                    "outpaint-mask",
                    tr!("mask.outpaint_border"),
                    false,
                    cx,
                    |u, _, cx| u.generate_outpaint_mask(cx),
                ));
            auto = auto.child(btn(
                "mask-brush",
                tr!("ui.mask_brush"),
                self.mask_editor.active,
                cx,
                |u, _, cx| u.toggle_mask_editor(cx),
            ));
            prompt = prompt.child(auto);
            if self.form.workflow.mask.is_some() {
                prompt = prompt.child(btn(
                    "clear-mask",
                    tr!("ui.clear_mask"),
                    false,
                    cx,
                    |u, _, cx| {
                        if !u.close_mask_editor(cx) {
                            return;
                        }
                        u.form.workflow.mask = None;
                        cx.notify()
                    },
                ));
            }
        }
        prompt
    }

    pub(super) fn longclip_controls(&self, mut prompt: Div, cx: &Context<Self>) -> Div {
        if self.form.mode == Mode::LongClip {
            prompt = prompt.child(
                row()
                    .child(btn(
                        "joint",
                        tr!("ui.joint"),
                        self.form.workflow.joint_window,
                        cx,
                        |u, _, cx| {
                            u.form.workflow.joint_window = true;
                            cx.notify()
                        },
                    ))
                    .child(btn(
                        "carry",
                        tr!("ui.sequential"),
                        !self.form.workflow.joint_window,
                        cx,
                        |u, _, cx| {
                            u.form.workflow.joint_window = false;
                            cx.notify()
                        },
                    )),
            );
        }
        prompt
    }

    pub(super) fn viggle_controls(&self, mut prompt: Div, cx: &Context<Self>) -> Div {
        if self.form.mode == Mode::ViggleSwap {
            prompt = prompt.child(
                row()
                    .child(btn(
                        "use-swap",
                        tr!("ui.swap"),
                        !self.form.workflow.viggle_edit,
                        cx,
                        |u, _, cx| {
                            u.form.workflow.viggle_edit = false;
                            u.models.download_review = None;
                            cx.notify()
                        },
                    ))
                    .child(btn(
                        "use-edit",
                        tr!("ui.edit"),
                        self.form.workflow.viggle_edit,
                        cx,
                        |u, _, cx| {
                            u.form.workflow.viggle_edit = true;
                            u.models.download_review = None;
                            cx.notify()
                        },
                    )),
            );
            let mut opts = row()
                .flex_wrap()
                .child(inspector_label(cx, tr!("ui.pin_release")));
            for n in [0, 50, 85, 90, 100] {
                opts = opts.child(btn(
                    format!("pin-until-{n}"),
                    format!("{n}%"),
                    self.form.workflow.keyframe_until == n,
                    cx,
                    move |u, _, cx| {
                        u.form.workflow.keyframe_until = n;
                        cx.notify()
                    },
                ));
            }
            prompt = prompt.child(opts);
        }
        prompt
    }

    pub(super) fn sr_params_controls(&self, mut prompt: Div, cx: &Context<Self>) -> Div {
        let sr_mode = self.sr_mode();
        if sr_mode == Some(Mode::RelayVSR) {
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
            prompt = prompt.child(presets).child(detail).child(num(
                cx,
                tr!("ui.upscale_seed"),
                &self.form.seed,
            ));
        } else if sr_mode == Some(Mode::SeedVR2) {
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
            prompt = prompt.child(windows).child(tiles).child(num(
                cx,
                tr!("ui.upscale_seed"),
                &self.form.seed,
            ));
            prompt = prompt.child(
                row()
                    .child(btn(
                        "seed-quant",
                        if self.form.workflow.seed_fp16 {
                            tr!("ui.fp16")
                        } else {
                            tr!("ui.int8")
                        },
                        true,
                        cx,
                        |u, _, cx| {
                            u.form.workflow.seed_fp16 = !u.form.workflow.seed_fp16;
                            cx.notify()
                        },
                    ))
                    .child(btn(
                        "seed-color",
                        tr!("ui.color_correction"),
                        !self.form.workflow.no_color_correct,
                        cx,
                        |u, _, cx| {
                            u.form.workflow.no_color_correct = !u.form.workflow.no_color_correct;
                            cx.notify()
                        },
                    )),
            );
        }
        prompt
    }

    pub(super) fn reference_controls(&self, mut prompt: Div, cx: &Context<Self>) -> Div {
        if matches!(
            self.form.mode,
            Mode::Reference | Mode::Image | Mode::RefModBake | Mode::ViggleSwap | Mode::Repaint
        ) {
            prompt = prompt.child(
                row()
                    .items_start()
                    .child(btn("add-ref", tr!("ui.add_refs"), false, cx, |u, w, cx| {
                        u.choose(Slot::References, w, cx)
                    }))
                    .child(
                        label(
                            cx,
                            if self.form.mode == Mode::Image {
                                tr!("ui.optional_images")
                            } else {
                                if self.form.mode == Mode::Repaint {
                                    tr!("ui.repaint_refs")
                                } else if self.form.mode == Mode::ViggleSwap {
                                    tr!("ui.viggle_refs")
                                } else {
                                    tr!("ui.numbered_refs")
                                }
                            },
                        )
                        .flex_1()
                        .min_w_0(),
                    ),
            );
            for (i, p) in self.form.refs.iter().enumerate() {
                prompt = prompt.child(
                    row()
                        .child(inspector_label(
                            cx,
                            format!("{:02}   {}", i + 1, p.display()),
                        ))
                        .when(i > 0, |r| {
                            r.child(btn(
                                format!("up-ref-{i}"),
                                "↑",
                                false,
                                cx,
                                move |u, w, cx| {
                                    if i < u.form.refs.len() {
                                        u.form.refs.swap(i - 1, i);
                                        u.clear_pins(w, cx);
                                    }
                                    cx.notify()
                                },
                            ))
                        })
                        .when(i + 1 < self.form.refs.len(), |r| {
                            r.child(btn(
                                format!("down-ref-{i}"),
                                "↓",
                                false,
                                cx,
                                move |u, w, cx| {
                                    if i + 1 < u.form.refs.len() {
                                        u.form.refs.swap(i, i + 1);
                                        u.clear_pins(w, cx);
                                    }
                                    cx.notify()
                                },
                            ))
                        })
                        .child(btn(
                            format!("rm-ref-{i}"),
                            tr!("ui.remove"),
                            false,
                            cx,
                            move |u, w, cx| {
                                if i < u.form.refs.len() {
                                    u.form.refs.remove(i);
                                    u.clear_pins(w, cx);
                                }
                                cx.notify()
                            },
                        )),
                );
            }
        }
        prompt
    }
}
