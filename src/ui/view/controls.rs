use super::components::*;
use super::*;
use gpui_kit::prelude::FluentBuilder;

impl Studio {
    pub(super) fn sr_mode(&self) -> Option<Mode> {
        if self.mode.upscale() {
            Some(self.mode)
        } else {
            self.workflow.post_upscale
        }
    }

    pub(super) fn source_controls(&self, mut prompt: Div, cx: &Context<Self>) -> Div {
        if matches!(self.mode, Mode::FirstLast | Mode::LongClip) {
            prompt = prompt
                .child(self.choose_row(
                    Slot::First,
                    tr!("ui.choose_first"),
                    self.first.as_deref(),
                    cx,
                ))
                .child(self.choose_row(
                    Slot::Last,
                    tr!("ui.choose_last"),
                    self.last.as_deref(),
                    cx,
                ));
            if self.first.is_some() || self.last.is_some() {
                prompt = prompt.child(btn(
                    "clear-fl",
                    tr!("ui.clear_keyframes"),
                    false,
                    cx,
                    |u, _, cx| {
                        u.first = None;
                        u.last = None;
                        cx.notify()
                    },
                ));
            }
        }
        if matches!(self.mode, Mode::Repaint | Mode::Replace | Mode::ViggleSwap)
            || self.mode.upscale()
        {
            prompt = prompt.child(self.choose_row(
                Slot::Source,
                if self.mode.upscale() {
                    tr!("ui.source_media")
                } else {
                    tr!("ui.source_video")
                },
                self.workflow.source.as_deref(),
                cx,
            ));
        }
        match self.mode {
            Mode::RefModBake => prompt = prompt.child(label(cx, tr!("ui.bake_refmod_help"))),
            Mode::RefModVideo => {
                prompt = prompt
                    .child(label(cx, tr!("ui.use_refmod_help")))
                    .child(self.choose_row(
                        Slot::Source,
                        tr!("ui.choose_refmod"),
                        self.workflow.source.as_deref(),
                        cx,
                    ))
            }
            Mode::Repaint => {
                prompt = prompt
                    .child(label(cx, tr!("ui.repaint_help")))
                    .child(self.choose_row(
                        Slot::Mask,
                        tr!("ui.mask"),
                        self.workflow.mask.as_deref(),
                        cx,
                    ))
            }
            Mode::ViggleSwap => {
                prompt = prompt.child(label(cx, tr!("ui.viggle_help"))).child(num(
                    cx,
                    tr!("ui.pins"),
                    &self.pins,
                ))
            }
            Mode::Replace => {
                prompt = prompt
                    .child(label(cx, tr!("ui.replace_help")))
                    .child(self.choose_row(
                        Slot::Character,
                        tr!("ui.character"),
                        self.refs.first().map(|p| p.as_path()),
                        cx,
                    ))
            }
            Mode::LongClip => {
                prompt = prompt.child(label(cx, tr!("ui.longclip_help"))).child(
                    row()
                        .child(num(cx, tr!("ui.total_frames"), &self.frames))
                        .child(num(cx, tr!("ui.window_frames"), &self.window_frames))
                        .child(num(cx, tr!("ui.overlap_frames"), &self.overlap)),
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
                    self.workflow.helper.as_deref(),
                    cx,
                ))
                .child(self.choose_row(
                    Slot::Weights,
                    tr!("ui.mlx_weights"),
                    self.workflow.weights.as_deref(),
                    cx,
                ))
                .child(
                    row()
                        .child(label(cx, tr!("ui.upscale_help")))
                        .child(btn(
                            "sr2",
                            "2×",
                            self.workflow.scale == 2,
                            cx,
                            |u, _, cx| {
                                u.workflow.scale = 2;
                                cx.notify()
                            },
                        ))
                        .child(btn(
                            "sr4",
                            "4×",
                            self.workflow.scale == 4,
                            cx,
                            |u, _, cx| {
                                u.workflow.scale = 4;
                                cx.notify()
                            },
                        )),
                );
        }
        prompt
    }

    pub(super) fn refmod_controls(&self, mut prompt: Div, cx: &Context<Self>) -> Div {
        if matches!(self.mode, Mode::RefModVideo | Mode::RefModBake) {
            let mut weights = row().child(label(
                cx,
                if self.mode == Mode::RefModBake {
                    tr!("ui.retention")
                } else {
                    tr!("ui.refmod_strength")
                },
            ));
            for n in [15, 40, 70, 100] {
                weights = weights.child(btn(
                    format!("ref-strength-{n}"),
                    format!("{n}%"),
                    self.workflow.ref_strength == n,
                    cx,
                    move |u, _, cx| {
                        u.workflow.ref_strength = n;
                        cx.notify()
                    },
                ));
            }
            prompt = prompt.child(weights);
            if self.mode == Mode::RefModVideo {
                prompt = prompt.child(btn(
                    "more-refmods",
                    tr!("ui.add_modules"),
                    false,
                    cx,
                    |u, _, cx| u.choose(Slot::Modules, cx),
                ));
                for (i, (p, level)) in self.workflow.extra_modules.iter().enumerate() {
                    let mut r = row().child(label(cx, p.display().to_string()));
                    for n in [15, 40, 70, 100] {
                        r = r.child(btn(
                            format!("extra-mod-{i}-{n}"),
                            format!("{n}%"),
                            *level == n,
                            cx,
                            move |u, _, cx| {
                                if let Some(m) = u.workflow.extra_modules.get_mut(i) {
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
                            if i < u.workflow.extra_modules.len() {
                                u.workflow.extra_modules.remove(i);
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
        if self.mode == Mode::Repaint {
            prompt = prompt.child(btn(
                "facefix",
                tr!("ui.facefix"),
                self.workflow.facefix,
                cx,
                |u, _, cx| {
                    u.workflow.facefix = !u.workflow.facefix;
                    cx.notify()
                },
            ));
            let mut r = row().flex_wrap().child(label(cx, tr!("ui.denoise")));
            for n in [25, 50, 75, 85, 100] {
                r = r.child(btn(
                    format!("denoise-{n}"),
                    format!("{n}%"),
                    self.workflow.denoise == n,
                    cx,
                    move |u, _, cx| {
                        u.workflow.denoise = n;
                        cx.notify()
                    },
                ));
            }
            prompt = prompt.child(r);
            if self.workflow.mask.is_some() {
                prompt = prompt.child(btn(
                    "clear-mask",
                    tr!("ui.clear_mask"),
                    false,
                    cx,
                    |u, _, cx| {
                        u.workflow.mask = None;
                        cx.notify()
                    },
                ));
            }
        }
        prompt
    }

    pub(super) fn longclip_controls(&self, mut prompt: Div, cx: &Context<Self>) -> Div {
        if self.mode == Mode::LongClip {
            prompt = prompt.child(
                row()
                    .child(btn(
                        "joint",
                        tr!("ui.joint"),
                        self.workflow.joint_window,
                        cx,
                        |u, _, cx| {
                            u.workflow.joint_window = true;
                            cx.notify()
                        },
                    ))
                    .child(btn(
                        "carry",
                        tr!("ui.sequential"),
                        !self.workflow.joint_window,
                        cx,
                        |u, _, cx| {
                            u.workflow.joint_window = false;
                            cx.notify()
                        },
                    )),
            );
        }
        prompt
    }

    pub(super) fn viggle_controls(&self, mut prompt: Div, cx: &Context<Self>) -> Div {
        if self.mode == Mode::ViggleSwap {
            prompt = prompt.child(
                row()
                    .child(btn(
                        "use-swap",
                        tr!("ui.swap"),
                        !self.workflow.viggle_edit,
                        cx,
                        |u, _, cx| {
                            u.workflow.viggle_edit = false;
                            u.download_review = None;
                            cx.notify()
                        },
                    ))
                    .child(btn(
                        "use-edit",
                        tr!("ui.edit"),
                        self.workflow.viggle_edit,
                        cx,
                        |u, _, cx| {
                            u.workflow.viggle_edit = true;
                            u.download_review = None;
                            cx.notify()
                        },
                    )),
            );
            for (name, sizes) in [
                (
                    "0.38 MP",
                    [(832, 480), (480, 832), (704, 544), (544, 704), (608, 608)],
                ),
                (
                    "0.57 MP",
                    [(1024, 576), (576, 1024), (864, 640), (640, 864), (768, 768)],
                ),
            ] {
                let mut r = row().child(label(cx, name));
                for ((x, y), ratio) in sizes.into_iter().zip(["16:9", "9:16", "4:3", "3:4", "1:1"])
                {
                    r = r.child(btn(
                        format!("viggle-{x}-{y}"),
                        ratio,
                        self.width.read(cx).value().as_ref() == x.to_string()
                            && self.height.read(cx).value().as_ref() == y.to_string(),
                        cx,
                        move |u, w, cx| {
                            u.width = field(x, w, cx);
                            u.height = field(y, w, cx);
                            cx.notify()
                        },
                    ));
                }
                prompt = prompt.child(r);
            }
            let mut opts = row().flex_wrap().child(label(cx, tr!("ui.pin_release")));
            for n in [0, 50, 85, 90, 100] {
                opts = opts.child(btn(
                    format!("pin-until-{n}"),
                    format!("{n}%"),
                    self.workflow.keyframe_until == n,
                    cx,
                    move |u, _, cx| {
                        u.workflow.keyframe_until = n;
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
                .child(label(cx, tr!("ui.keyframe_interval")));
            for n in [1, 7, 15, 31] {
                presets = presets.child(btn(
                    format!("relay-{n}"),
                    tr!("ui.frames_unit", @n = n),
                    self.workflow.relay_interval == n,
                    cx,
                    move |u, _, cx| {
                        u.workflow.relay_interval = n;
                        cx.notify()
                    },
                ));
            }
            let mut detail = row()
                .flex_wrap()
                .child(label(cx, tr!("ui.residual_detail")));
            for n in [0, 50, 85, 100] {
                detail = detail.child(btn(
                    format!("detail-{n}"),
                    format!("{n}%"),
                    self.workflow.relay_detail == n,
                    cx,
                    move |u, _, cx| {
                        u.workflow.relay_detail = n;
                        cx.notify()
                    },
                ));
            }
            prompt = prompt.child(presets).child(detail).child(num(
                cx,
                tr!("ui.upscale_seed"),
                &self.seed,
            ));
        } else if sr_mode == Some(Mode::SeedVR2) {
            let mut windows = row()
                .flex_wrap()
                .child(label(cx, tr!("ui.temporal_window")));
            for n in [1, 5, 9, 13] {
                windows = windows.child(btn(
                    format!("srw-{n}"),
                    n.to_string(),
                    self.workflow.sr_window == n,
                    cx,
                    move |u, _, cx| {
                        u.workflow.sr_window = n;
                        cx.notify()
                    },
                ));
            }
            let mut tiles = row().flex_wrap().child(label(cx, tr!("ui.tiles")));
            for (n, k) in [(128, 16), (256, 32), (512, 64)] {
                tiles = tiles.child(btn(
                    format!("srt-{n}"),
                    format!("{n}/{k}"),
                    self.workflow.tile_size == n,
                    cx,
                    move |u, _, cx| {
                        u.workflow.tile_size = n;
                        u.workflow.tile_overlap = k;
                        cx.notify()
                    },
                ));
            }
            prompt = prompt.child(windows).child(tiles).child(num(
                cx,
                tr!("ui.upscale_seed"),
                &self.seed,
            ));
            prompt = prompt.child(
                row()
                    .child(btn(
                        "seed-quant",
                        if self.workflow.seed_fp16 {
                            tr!("ui.fp16")
                        } else {
                            tr!("ui.int8")
                        },
                        true,
                        cx,
                        |u, _, cx| {
                            u.workflow.seed_fp16 = !u.workflow.seed_fp16;
                            cx.notify()
                        },
                    ))
                    .child(btn(
                        "seed-color",
                        tr!("ui.color_correction"),
                        !self.workflow.no_color_correct,
                        cx,
                        |u, _, cx| {
                            u.workflow.no_color_correct = !u.workflow.no_color_correct;
                            cx.notify()
                        },
                    )),
            );
        }
        prompt
    }

    pub(super) fn reference_controls(&self, mut prompt: Div, cx: &Context<Self>) -> Div {
        if matches!(
            self.mode,
            Mode::Reference | Mode::Image | Mode::RefModBake | Mode::ViggleSwap | Mode::Repaint
        ) {
            prompt = prompt.child(
                row()
                    .child(btn("add-ref", tr!("ui.add_refs"), false, cx, |u, _, cx| {
                        u.choose(Slot::References, cx)
                    }))
                    .child(label(
                        cx,
                        if self.mode == Mode::Image {
                            tr!("ui.optional_images")
                        } else {
                            if self.mode == Mode::Repaint {
                                tr!("ui.repaint_refs")
                            } else if self.mode == Mode::ViggleSwap {
                                tr!("ui.viggle_refs")
                            } else {
                                tr!("ui.numbered_refs")
                            }
                        },
                    )),
            );
            for (i, p) in self.refs.iter().enumerate() {
                prompt = prompt.child(
                    row()
                        .child(label(cx, format!("{:02}   {}", i + 1, p.display())))
                        .when(i > 0, |r| {
                            r.child(btn(
                                format!("up-ref-{i}"),
                                "↑",
                                false,
                                cx,
                                move |u, w, cx| {
                                    if i < u.refs.len() {
                                        u.refs.swap(i - 1, i);
                                        u.clear_pins(w, cx);
                                    }
                                    cx.notify()
                                },
                            ))
                        })
                        .when(i + 1 < self.refs.len(), |r| {
                            r.child(btn(
                                format!("down-ref-{i}"),
                                "↓",
                                false,
                                cx,
                                move |u, w, cx| {
                                    if i + 1 < u.refs.len() {
                                        u.refs.swap(i, i + 1);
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
                                if i < u.refs.len() {
                                    u.refs.remove(i);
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
