use super::*;

impl Studio {
    pub(super) fn external_model_panel(
        &self,
        family: crate::model::ModelFamily,
        model: &crate::download::LtxModel,
        installed_files: usize,
        cx: &Context<Self>,
    ) -> Div {
        let theme = cx.theme();
        let (prefix, description, target_dir) = match family {
            crate::model::ModelFamily::Wan22 => (
                "wan22/",
                tr!("wan.model_desc"),
                self.settings.models.join("wan22"),
            ),
            crate::model::ModelFamily::HunyuanVideo15 => (
                "hunyuan/",
                tr!("hunyuan.model_desc"),
                self.settings.models.join("hunyuan"),
            ),
            _ => return div(),
        };
        let state = self.models.downloads.snapshot();
        let file_count = model.files.len();
        let present = installed_files == file_count;
        let status = InventoryStatus::new(present, &state, |path| path.starts_with(prefix));
        let total_bytes: u64 = model.files.iter().map(|file| file.bytes).sum();
        let selected = match family {
            crate::model::ModelFamily::Wan22 => self.settings.wan.model == target_dir,
            crate::model::ModelFamily::HunyuanVideo15 => self.settings.hunyuan.model == target_dir,
            _ => false,
        };
        let column = div()
            .min_w_0()
            .flex_1()
            .flex()
            .flex_col()
            .gap(px(3.))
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
                            .child(model.name.clone()),
                    )
                    .when(present && !selected, |p| {
                        p.child(badge(cx, tr!("ui.use_model")))
                    })
                    .when(selected, |p| p.child(badge(cx, tr!("ui.in_use")))),
            )
            .child(
                div()
                    .text_size(px(9.5))
                    .text_color(theme.muted_foreground)
                    .child(format!(
                        "{installed_files}/{file_count} · {:.2} GB",
                        total_bytes as f64 / 1e9
                    )),
            );
        let row = div()
            .p(px(12.))
            .flex()
            .items_center()
            .gap(px(8.))
            .child(status.with_progress(cx, column))
            .child(status.status(cx))
            .when(present && !selected, |p| {
                let dir = target_dir.clone();
                p.child(btn(
                    format!("use-{}-model", family.name()),
                    tr!("ui.use_model"),
                    false,
                    cx,
                    move |u, _, cx| {
                        u.apply_external_model_path(family, dir.clone(), cx);
                        cx.notify();
                    },
                ))
            })
            .when(status.can_delete_bundle(installed_files), |p| {
                let name = model.name.clone();
                let target = match family {
                    ModelFamily::Wan22 => ModelDeleteTarget::WanModel { name },
                    _ => ModelDeleteTarget::HunyuanModel { name },
                };
                p.child(delete_button(
                    cx,
                    format!("delete-{}-model", family.name()),
                    target,
                ))
            });
        let row = status.with_controls(
            cx,
            row,
            format_args!("{}-download", family.name()),
            format_args!("download-{}-model", family.name()),
            move |u, cx| u.download_external_model(family, cx),
        );
        settings_section(cx, IconName::HardDrive, family.name(), description).child(row)
    }
}
