use super::*;

impl Studio {
    pub(super) fn setup_upscale_page(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let total = self.models.snapshot.view.mlx.len();
        let installed = self.models.snapshot.view.mlx_found;
        let model_color = if installed == total {
            theme.success
        } else if installed == 0 {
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
                IconName::Maximize2,
                tr!("ui.upscale_models"),
                format!("{installed} / {total}"),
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
                            IconName::Maximize2,
                            tr!("ui.upscale_models"),
                            tr!("ui.model_inventory_help"),
                        )
                        .flex_1(),
                    )
                    .child(badge(cx, format!("{installed} / {total}"))),
            )
            .child(summary)
            .child(self.scoped_download_status_panel("mlx/", None, cx))
            .child(self.model_inventory_panel(cx))
    }

    fn model_inventory_panel(&self, cx: &Context<Self>) -> Div {
        let models = &self.models.snapshot.view.mlx;
        let download_state = self.models.downloads.snapshot();
        let mut grid = inventory_grid();
        for (model, count) in models {
            let installed_files = *count;
            let file_count = model.files.len();
            let present = installed_files == file_count;
            let prefix = format!("mlx/{}/", model.id);
            let status =
                InventoryStatus::new(present, &download_state, |path| path.starts_with(&prefix));
            let total_bytes: u64 = model.files.iter().map(|file| file.bytes).sum();
            let title = inventory_title(
                cx,
                model.name.clone(),
                optional_badge(cx, tr!("ui.optional_weight")),
            );
            let details = format!(
                "{installed_files}/{file_count} · {:.2} GB · mlx/{}",
                total_bytes as f64 / 1e9,
                model.id
            );
            let row = status.row(cx, title, details, Some(mlx_description(&model.id)), false);
            let model_id = model.id.clone();
            let row = status.with_controls(
                cx,
                row,
                format_args!("model-download-{}", model.id),
                format_args!("download-model-{}", model.id),
                move |u, cx| u.download_model(&model_id, cx),
            );
            grid = grid.child(row.when(status.can_delete_bundle(installed_files), |p| {
                p.child(delete_button(
                    cx,
                    format!("delete-model-{}", model.id),
                    ModelDeleteTarget::MlxModel {
                        id: model.id.clone(),
                        name: model.name.clone(),
                    },
                ))
            }));
        }
        let header = settings_header(
            cx,
            IconName::Sparkles,
            tr!("ui.model_inventory"),
            tr!("ui.model_inventory_help"),
        );
        inventory_panel(
            cx,
            header,
            self.models.snapshot.view.mlx_found,
            models.len(),
            grid,
        )
    }
}
