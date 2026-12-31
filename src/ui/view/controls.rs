use super::components::*;
use super::*;
use gpui_kit::prelude::FluentBuilder;

mod upscale;

impl Studio {
    pub(super) fn sr_mode(&self) -> Option<Mode> {
        if self.form.mode.upscale() {
            Some(self.form.mode)
        } else {
            self.form.workflow.post_upscale
        }
    }

    pub(super) fn source_controls(&self, mut prompt: Div, cx: &Context<Self>) -> Div {
        prompt = self.endpoint_controls(prompt, cx);
        if matches!(
            self.form.mode,
            Mode::Repaint | Mode::Replace | Mode::ViggleSwap
        ) || self.form.mode.upscale()
        {
            prompt = prompt.child(self.choose_row(
                Slot::Source,
                if self.form.mode.supports_still_source() {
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

    fn endpoint_controls(&self, mut prompt: Div, cx: &Context<Self>) -> Div {
        if !self.form.supports_endpoints() {
            return prompt;
        }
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
                |u, w, cx| {
                    u.form.first = None;
                    u.form.last = None;
                    u.form.first_frame_size = None;
                    u.refresh_resolution_items(w, cx);
                    cx.notify()
                },
            ));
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
                if self.form.workflow.extra_modules.len() >= 8 {
                    prompt = prompt.child(disabled_btn(
                        "more-refmods",
                        tr!("ui.add_modules"),
                        tr!("ui.modules_at_limit"),
                        cx,
                    ));
                } else {
                    prompt = prompt.child(btn(
                        "more-refmods",
                        tr!("ui.add_modules"),
                        false,
                        cx,
                        |u, w, cx| u.choose(Slot::Modules, w, cx),
                    ));
                }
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
        if self.form.mode != Mode::Repaint {
            return prompt;
        }
        let has_source = self.form.workflow.source.is_some();
        let still_source = self
            .form
            .mode
            .supports_outpaint(self.form.workflow.source.as_deref());
        let has_mask = self.form.workflow.mask.is_some() || self.mask_editor.unsaved;
        if still_source {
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
        } else {
            prompt = prompt
                .child(disabled_btn(
                    "outpaint",
                    tr!("ui.outpaint"),
                    tr!("ui.outpaint_still_only"),
                    cx,
                ))
                .child(inline_hint(cx, tr!("ui.outpaint_still_only")));
        }
        if has_mask {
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
        } else {
            prompt = prompt
                .child(disabled_btn(
                    "facefix",
                    tr!("ui.facefix"),
                    tr!("ui.facefix_needs_mask"),
                    cx,
                ))
                .child(inline_hint(cx, tr!("ui.facefix_needs_mask")));
        }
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
        self.repaint_mask_tools(prompt, has_source, still_source, cx)
    }

    fn repaint_mask_tools(
        &self,
        mut prompt: Div,
        has_source: bool,
        still_source: bool,
        cx: &Context<Self>,
    ) -> Div {
        let mut auto = row()
            .flex_wrap()
            .child(inspector_label(cx, tr!("mask.tools")));
        if has_source {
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
                ));
        } else {
            auto = auto
                .child(disabled_btn(
                    "detect-face-mask",
                    tr!("mask.auto_face"),
                    tr!("ui.mask_needs_source"),
                    cx,
                ))
                .child(disabled_btn(
                    "detect-person-mask",
                    tr!("mask.auto_person"),
                    tr!("ui.mask_needs_source"),
                    cx,
                ));
        }
        if !has_source || still_source {
            auto = auto.child(btn(
                "outpaint-mask",
                tr!("mask.outpaint_border"),
                false,
                cx,
                |u, _, cx| u.generate_outpaint_mask(cx),
            ));
        } else {
            auto = auto.child(disabled_btn(
                "outpaint-mask",
                tr!("mask.outpaint_border"),
                tr!("ui.outpaint_still_only"),
                cx,
            ));
        }
        if has_source {
            auto = auto.child(btn(
                "mask-brush",
                tr!("ui.mask_brush"),
                self.mask_editor.active,
                cx,
                |u, _, cx| u.toggle_mask_editor(cx),
            ));
        } else {
            auto = auto.child(disabled_btn(
                "mask-brush",
                tr!("ui.mask_brush"),
                tr!("ui.mask_needs_source"),
                cx,
            ));
        }
        prompt = prompt.child(auto);
        if !has_source {
            prompt = prompt.child(inline_hint(cx, tr!("ui.mask_needs_source")));
        }
        if self.form.workflow.mask.is_some() {
            prompt = prompt.child(btn(
                "clear-mask",
                tr!("ui.clear_mask"),
                false,
                cx,
                |u, _, cx| {
                    u.after_mask_close(cx, |u, cx| {
                        u.form.workflow.mask = None;
                        u.form.workflow.facefix = false;
                        cx.notify();
                    });
                },
            ));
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
            let has_pins = !self.form.pins.read(cx).value().trim().is_empty();
            let mut opts = row()
                .flex_wrap()
                .child(inspector_label(cx, tr!("ui.pin_release")));
            for n in [0, 50, 85, 90, 100] {
                if has_pins {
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
                } else {
                    opts = opts.child(disabled_btn(
                        format!("pin-until-{n}"),
                        format!("{n}%"),
                        tr!("ui.pin_release_needs_pins"),
                        cx,
                    ));
                }
            }
            prompt = prompt.child(opts);
            if !has_pins {
                prompt = prompt.child(inline_hint(cx, tr!("ui.pin_release_needs_pins")));
            }
        }
        prompt
    }

    pub(super) fn reference_controls(&self, mut prompt: Div, cx: &Context<Self>) -> Div {
        if matches!(
            self.form.mode,
            Mode::Reference | Mode::Image | Mode::RefModBake | Mode::ViggleSwap | Mode::Repaint
        ) {
            let max_refs = self.form.mode.max_references();
            let at_limit = self.form.refs.len() >= max_refs;
            let add_control = if at_limit {
                disabled_btn(
                    "add-ref",
                    tr!("ui.add_refs"),
                    tr!("ui.refs_at_limit", @max = max_refs),
                    cx,
                )
                .into_any_element()
            } else {
                btn("add-ref", tr!("ui.add_refs"), false, cx, |u, w, cx| {
                    u.choose(Slot::References, w, cx)
                })
                .into_any_element()
            };
            prompt = prompt.child(
                row().items_start().child(add_control).child(
                    label(
                        cx,
                        if self.form.mode == Mode::Image {
                            tr!("ui.optional_images")
                        } else if self.form.mode == Mode::Repaint {
                            tr!("ui.repaint_refs")
                        } else if self.form.mode == Mode::ViggleSwap {
                            tr!("ui.viggle_refs")
                        } else {
                            tr!("ui.numbered_refs")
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
