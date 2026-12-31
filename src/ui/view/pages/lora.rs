use super::*;

impl Studio {
    pub(super) fn lora_inventory_panel(&self, cx: &Context<Self>) -> Div {
        let models = &self.models.snapshot.view.lora;
        let state = self.models.downloads.snapshot();
        let mut installed = 0;
        let mut grid = inventory_grid();
        for (model, count) in models {
            let ready = *count == model.files.len();
            if ready {
                installed += 1;
            }
            let status = InventoryStatus::new(ready, &state, |path| {
                model.files.iter().any(|file| file.path == path)
            });
            let total_bytes: u64 = model.files.iter().map(|file| file.bytes).sum();
            let title = inventory_title(
                cx,
                model.name.clone(),
                optional_badge(cx, tr!("ui.optional_weight")),
            );
            let details = format!(
                "{:.2} GB · {} · {}",
                total_bytes as f64 / 1e9,
                model.files.first().map_or("", |file| file.path.as_str()),
                tr!("ui.lora_trigger", model.trigger.clone())
            );
            let row = status.row(
                cx,
                title,
                details,
                Some(tr!("guide.modelroles.lora_desc")),
                false,
            );
            let model_id = model.id.clone();
            let row = status.with_controls(
                cx,
                row,
                format_args!("lora-download-{}", model.id),
                format_args!("download-lora-{}", model.id),
                move |u, cx| u.download_lora(&model_id, cx),
            );
            grid = grid.child(row.when(ready, |p| {
                p.child(delete_button(
                    cx,
                    format!("delete-lora-{}", model.id),
                    ModelDeleteTarget::Lora {
                        id: model.id.clone(),
                        name: model.name.clone(),
                    },
                ))
            }));
        }
        let header = settings_header(
            cx,
            IconName::Sparkles,
            tr!("ui.lora_inventory"),
            tr!("ui.lora_inventory_help"),
        );
        inventory_panel(cx, header, installed, models.len(), grid)
    }
}
