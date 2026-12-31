use super::*;

impl Studio {
    pub(super) fn setup_ltx_page(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let snapshot = &self.models.snapshot.view;
        let engine_ready = snapshot.ltx_engine;
        let engine_color = if engine_ready {
            theme.success
        } else {
            theme.warning
        };
        let pack_total = crate::ltx::REQUIRED_WEIGHTS.len();
        let pack_found = snapshot.ltx_found;
        let pack_ready = snapshot.ltx_ready;
        let pack_color = if pack_ready {
            theme.success
        } else if pack_found == 0 {
            theme.warning
        } else {
            theme.link
        };
        let encoder_configured = !self.settings.ltx.text_encoder.as_os_str().is_empty();
        let encoder_ready = snapshot.encoder_ready;
        let encoder_color = if encoder_ready {
            theme.success
        } else if !encoder_configured {
            theme.muted_foreground
        } else {
            theme.warning
        };
        let summary = div()
            .flex()
            .gap(px(12.))
            .child(settings_summary_card(
                cx,
                IconName::Cpu,
                tr!("ltx.engine_label"),
                if engine_ready {
                    tr!("settings.engine_ready")
                } else {
                    tr!("settings.engine_missing")
                },
                engine_color,
                shown(Some(&self.settings.ltx.engine)),
            ))
            .child(settings_summary_card(
                cx,
                IconName::HardDrive,
                tr!("ltx.model_label"),
                format!("{pack_found} / {pack_total}"),
                pack_color,
                shown(Some(&self.settings.ltx.model)),
            ))
            .child(settings_summary_card(
                cx,
                IconName::FolderOpen,
                tr!("ltx.text_encoder_label"),
                if encoder_ready {
                    tr!("settings.engine_ready")
                } else if !encoder_configured {
                    tr!("ltx.hf_default")
                } else {
                    tr!("ui.missing")
                },
                encoder_color,
                if encoder_configured {
                    shown(Some(&self.settings.ltx.text_encoder))
                } else {
                    "mlx-community/gemma-3-12b-it-4bit".to_owned()
                },
            ));
        div()
            .flex()
            .flex_col()
            .gap(px(18.))
            .child(
                row()
                    .items_center()
                    .gap(px(14.))
                    .child(
                        settings_header(
                            cx,
                            IconName::Clapperboard,
                            tr!("family.ltx_video"),
                            tr!("ltx.page_help"),
                        )
                        .flex_1(),
                    )
                    .child(self.status_pill(
                        snapshot.ltx_runnable,
                        if snapshot.ltx_runnable {
                            tr!("studio.local")
                        } else {
                            tr!("ui.check_models")
                        },
                        cx,
                    )),
            )
            .child(summary)
            .child(self.ltx_requirements_panel(
                engine_ready,
                pack_ready,
                encoder_configured,
                encoder_ready,
                cx,
            ))
            .child(self.ltx_download_status_panel(cx))
            .child(self.ltx_model_inventory_panel(
                crate::download::LtxModelKind::Pack,
                IconName::HardDrive,
                tr!("ltx.pack_inventory"),
                tr!("ltx.pack_inventory_help"),
                cx,
            ))
            .child(self.ltx_model_inventory_panel(
                crate::download::LtxModelKind::TextEncoder,
                IconName::Sparkles,
                tr!("ltx.text_encoder_inventory"),
                tr!("ltx.text_encoder_inventory_help"),
                cx,
            ))
            .child(self.ltx_weights_checklist_panel(cx))
    }

    fn ltx_requirements_panel(
        &self,
        engine_ready: bool,
        pack_ready: bool,
        encoder_configured: bool,
        encoder_ready: bool,
        cx: &Context<Self>,
    ) -> Div {
        let theme = cx.theme();
        let req_row = |icon_ok: bool,
                       icon_warn: bool,
                       title: &'static str,
                       badge_el: Div,
                       desc: &'static str,
                       status: &'static str,
                       action: Option<AnyElement>| {
            let color = if icon_ok {
                theme.success
            } else if icon_warn {
                theme.warning
            } else {
                theme.muted_foreground
            };
            div()
                .flex()
                .items_center()
                .gap(px(10.))
                .px(px(14.))
                .py(px(10.))
                .border_t_1()
                .border_color(theme.border)
                .child(
                    div()
                        .size(px(22.))
                        .rounded_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .flex_shrink_0()
                        .bg(color.opacity(0.12))
                        .child(glyph(
                            if icon_ok {
                                IconName::CircleCheck
                            } else if icon_warn {
                                IconName::TriangleAlert
                            } else {
                                IconName::Info
                            },
                            12.,
                            color,
                        )),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(5.))
                                .child(
                                    div()
                                        .text_size(px(11.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme.foreground)
                                        .child(title),
                                )
                                .child(badge_el),
                        )
                        .child(
                            div()
                                .text_size(px(9.5))
                                .text_color(theme.muted_foreground)
                                .child(desc),
                        ),
                )
                .child(
                    div()
                        .text_size(px(9.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(color)
                        .flex_shrink_0()
                        .child(status),
                )
                .when_some(action, |r, el| r.child(el))
        };
        let pick_engine_btn = (!engine_ready).then(|| {
            btn(
                "ltx-req-open-paths",
                tr!("ltx.open_paths"),
                false,
                cx,
                |u, _, cx| {
                    u.workspace.setup_section = SetupSection::Paths;
                    cx.notify();
                },
            )
            .into_any_element()
        });
        settings_panel(cx)
            .child(div().px(px(14.)).py(px(13.)).child(settings_header(
                cx,
                IconName::Info,
                tr!("ltx.checklist_title"),
                tr!("ltx.checklist_help"),
            )))
            .child(req_row(
                engine_ready,
                !engine_ready,
                tr!("ltx.engine_label"),
                required_badge(cx, tr!("ui.required_weight")),
                tr!("ltx.checklist_engine_desc"),
                if engine_ready {
                    tr!("settings.engine_ready")
                } else {
                    tr!("settings.engine_missing")
                },
                pick_engine_btn,
            ))
            .child(req_row(
                pack_ready,
                !pack_ready,
                tr!("ltx.checklist_pack_title"),
                required_badge(cx, tr!("ui.required_pick_one")),
                tr!("ltx.checklist_pack_desc"),
                if pack_ready {
                    tr!("main.15")
                } else {
                    tr!("ui.missing")
                },
                None,
            ))
            .child(req_row(
                encoder_ready,
                encoder_configured && !encoder_ready,
                tr!("ltx.checklist_encoder_title"),
                optional_badge(cx, tr!("ui.optional_weight")),
                tr!("ltx.checklist_encoder_desc"),
                if encoder_ready {
                    tr!("main.15")
                } else if !encoder_configured {
                    tr!("ltx.hf_default")
                } else {
                    tr!("ui.missing")
                },
                None,
            ))
    }

    fn ltx_download_status_panel(&self, cx: &Context<Self>) -> Div {
        self.scoped_download_status_panel(
            "ltx/",
            Some((
                tr!("ltx.license"),
                "https://github.com/Lightricks/LTX-2/blob/main/LICENSE-2",
            )),
            cx,
        )
    }
}
