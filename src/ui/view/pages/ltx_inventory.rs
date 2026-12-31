use super::*;

impl Studio {
    pub(super) fn ltx_model_inventory_panel(
        &self,
        kind: crate::download::LtxModelKind,
        icon: IconName,
        title: &'static str,
        description: &'static str,
        cx: &Context<Self>,
    ) -> Div {
        let models = self
            .models
            .snapshot
            .view
            .ltx
            .iter()
            .filter(|(model, _)| model.kind == kind);
        let download_state = self.models.downloads.snapshot();
        let mut total = 0;
        let mut installed = 0usize;
        let mut grid = inventory_grid();
        for (model, installed_files) in models {
            total += 1;
            let installed_files = *installed_files;
            let file_count = model.files.len();
            let present = installed_files == file_count;
            if present {
                installed += 1;
            }
            let target_dir = self.settings.models.join("ltx").join(&model.id);
            let selected = match model.kind {
                crate::download::LtxModelKind::Pack => self.settings.ltx.model == target_dir,
                crate::download::LtxModelKind::TextEncoder => {
                    self.settings.ltx.text_encoder == target_dir
                }
            };
            let prefix = format!("ltx/{}/", model.id);
            let status =
                InventoryStatus::new(present, &download_state, |path| path.starts_with(&prefix));
            let total_bytes: u64 = model.files.iter().map(|file| file.bytes).sum();
            let role = match model.kind {
                crate::download::LtxModelKind::Pack => {
                    required_badge(cx, tr!("ui.required_pick_one"))
                }
                crate::download::LtxModelKind::TextEncoder => {
                    optional_badge(cx, tr!("ui.optional_weight"))
                }
            };
            let title = inventory_title(cx, model.name.clone(), role)
                .when(model.id == "ltx-2.3-mlx-q4", |p| {
                    p.child(badge(cx, tr!("ui.recommended")))
                })
                .when(selected, |p| p.child(badge(cx, tr!("ui.in_use"))));
            let details = format!(
                "{installed_files}/{file_count} · {:.2} GB · ltx/{}",
                total_bytes as f64 / 1e9,
                model.id
            );
            let row = status
                .row(
                    cx,
                    title,
                    details,
                    Some(ltx_description(&model.id)),
                    selected,
                )
                .when(present && !selected, |p| {
                    let use_id = model.id.clone();
                    p.child(btn(
                        format!("use-ltx-model-{}", model.id),
                        tr!("ui.use_model"),
                        false,
                        cx,
                        move |u, _, cx| u.use_ltx_model(&use_id, cx),
                    ))
                });
            let model_id = model.id.clone();
            let row = status.with_controls(
                cx,
                row,
                format_args!("ltx-download-{}", model.id),
                format_args!("download-ltx-model-{}", model.id),
                move |u, cx| u.download_ltx_model(&model_id, cx),
            );
            grid = grid.child(row.when(status.can_delete_bundle(installed_files), |p| {
                p.child(delete_button(
                    cx,
                    format!("delete-ltx-model-{}", model.id),
                    ModelDeleteTarget::LtxModel {
                        id: model.id.clone(),
                        name: model.name.clone(),
                        kind: model.kind,
                    },
                ))
            }));
        }
        let header = settings_header(cx, icon, title, description);
        inventory_panel(cx, header, installed, total, grid)
    }

    pub(super) fn ltx_weights_checklist_panel(&self, cx: &Context<Self>) -> Div {
        let snapshot = &self.models.snapshot.view;
        let download_state = self.models.downloads.snapshot();
        let mut grid = inventory_grid();
        for &(name, size) in &snapshot.ltx_files {
            let present = size.is_some();
            let pack_entry = snapshot.active_pack.as_ref().and_then(|pack| {
                let path = format!("ltx/{}/{name}", pack.id);
                pack.files.iter().find(|file| file.path == path)
            });
            let status = InventoryStatus::new(present, &download_state, |path| {
                path == name || pack_entry.is_some_and(|entry| path == entry.path)
            });
            let details = file_size_label(size.or_else(|| pack_entry.map(|entry| entry.bytes)));
            let title = inventory_title(cx, name, required_badge(cx, tr!("ui.required_weight")));
            let row = status.row(cx, title, details, None, false);
            let row = status.with_controls(
                cx,
                row,
                format_args!("ltx-file-{name}"),
                format_args!("download-ltx-file-{name}"),
                move |u, cx| u.download_ltx_file(name, cx),
            );
            grid = grid.child(row.when(present, |p| {
                p.child(delete_button(
                    cx,
                    format!("delete-ltx-file-{name}"),
                    ModelDeleteTarget::LtxFile {
                        name: name.to_owned(),
                    },
                ))
            }));
        }
        let header = settings_header(
            cx,
            IconName::CircleCheck,
            tr!("ltx.required_files"),
            tr!("ltx.required_files_help"),
        );
        inventory_panel(
            cx,
            header,
            snapshot.ltx_found,
            snapshot.ltx_files.len(),
            grid,
        )
    }
}
