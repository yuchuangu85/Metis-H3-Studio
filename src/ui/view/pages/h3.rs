use super::*;

impl Studio {
    pub(super) fn setup_h3_page(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let snapshot = &self.models.snapshot.view;
        let engine_ready = snapshot.h3_engine;
        let engine_color = if engine_ready {
            theme.success
        } else {
            theme.warning
        };
        let required_total = snapshot.required.len();
        let required_found = snapshot.required_found;
        let model_color = if required_found == required_total {
            theme.success
        } else if required_found == 0 {
            theme.warning
        } else {
            theme.link
        };
        let models_path = shown(Some(&self.settings.models));
        let summary = div()
            .flex()
            .gap(px(12.))
            .child(settings_summary_card(
                cx,
                IconName::Cpu,
                tr!("settings.engine_label"),
                if engine_ready {
                    tr!("settings.engine_ready")
                } else {
                    tr!("settings.engine_missing")
                },
                engine_color,
                shown(Some(&self.settings.engine)),
            ))
            .child(settings_summary_card(
                cx,
                IconName::HardDrive,
                tr!("ui.weights_readiness"),
                format!("{required_found} / {required_total}"),
                model_color,
                models_path.clone(),
            ))
            .child(settings_summary_card(
                cx,
                IconName::FolderOpen,
                tr!("ui.model_dir"),
                self.settings
                    .models
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .filter(|name| !name.is_empty())
                    .unwrap_or_else(|| models_path.clone()),
                theme.foreground,
                models_path,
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
                            IconName::Film,
                            tr!("family.h3"),
                            tr!("ui.local_weights"),
                        )
                        .flex_1(),
                    )
                    .child(self.status_pill(
                        engine_ready,
                        if engine_ready {
                            tr!("studio.local")
                        } else {
                            tr!("ui.check_models")
                        },
                        cx,
                    )),
            )
            .child(summary)
            .child(self.download_panel(cx))
            .child(self.weight_inventory_panel(cx))
            .child(self.pih3_dwd_panel(cx))
            .child(self.lora_inventory_panel(cx))
    }

    fn pih3_dwd_panel(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let path = self.settings.models.join(backend::PIH3_DWD);
        let size = self.models.snapshot.view.pih3_dwd;
        let present = size.is_some();
        let delete_name = tr!("ui.pih3_dwd_title").to_owned();
        let delete_required = self
            .models
            .snapshot
            .view
            .required
            .contains(&backend::PIH3_DWD);
        let color = if present {
            theme.success
        } else {
            theme.warning
        };
        let details = match size {
            Some(bytes) => format!("{:.2} GB · {}", bytes as f64 / 1e9, backend::PIH3_DWD),
            None => backend::PIH3_DWD.to_owned(),
        };
        let convert_cmd = format!(
            "uv run tools/models/pih3_patch.py --adapter pi_h3_1_5_4step_dwd_adapter_int8_convrot.safetensors --base {} --out {}",
            self.settings.models.join(backend::FL).display(),
            path.display()
        );
        settings_panel(cx).child(
            div()
                .flex()
                .items_center()
                .gap(px(10.))
                .px(px(14.))
                .py(px(12.))
                .child(
                    div()
                        .size(px(26.))
                        .rounded_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .flex_shrink_0()
                        .bg(color.opacity(0.12))
                        .child(glyph(
                            if present {
                                IconName::CircleCheck
                            } else {
                                IconName::TriangleAlert
                            },
                            13.,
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
                                        .child(tr!("ui.pih3_dwd_title")),
                                )
                                .child(if delete_required {
                                    required_badge(cx, tr!("ui.required_weight"))
                                } else {
                                    optional_badge(cx, tr!("ui.optional_weight"))
                                })
                                .child(badge(cx, tr!("ui.recommended"))),
                        )
                        .child(
                            div()
                                .text_size(px(9.5))
                                .text_color(theme.muted_foreground)
                                .truncate()
                                .child(details),
                        )
                        .child(
                            div()
                                .text_size(px(9.5))
                                .text_color(theme.muted_foreground)
                                .child(tr!("ui.pih3_dwd_desc")),
                        ),
                )
                .child(
                    div()
                        .text_size(px(9.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(if present {
                            theme.success
                        } else {
                            theme.muted_foreground
                        })
                        .flex_shrink_0()
                        .child(if present {
                            tr!("main.15")
                        } else {
                            tr!("ui.pih3_dwd_needs_convert")
                        }),
                )
                .when(!present, |p| {
                    p.child(btn(
                        "copy-pih3-dwd-cmd",
                        tr!("ui.pih3_dwd_copy_cmd"),
                        false,
                        cx,
                        move |u, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(convert_cmd.clone()));
                            u.notify_notice(tr!("ui.copied"));
                            cx.notify();
                        },
                    ))
                })
                .when(present, |p| {
                    p.child(btn(
                        "delete-pih3-dwd",
                        tr!("ui.delete_work"),
                        false,
                        cx,
                        move |u, w, cx| {
                            u.confirm_model_delete(
                                ModelDeleteTarget::Pih3Dwd {
                                    name: delete_name.clone(),
                                    required: delete_required,
                                },
                                w,
                                cx,
                            )
                        },
                    ))
                }),
        )
    }
}
