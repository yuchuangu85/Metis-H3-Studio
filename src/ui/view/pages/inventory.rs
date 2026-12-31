use super::*;
use crate::download::{Progress, Snapshot};

pub(super) fn inventory_grid() -> Div {
    div().grid().grid_cols(2).gap(px(8.))
}

pub(super) fn inventory_panel(
    cx: &Context<Studio>,
    header: Div,
    installed: usize,
    total: usize,
    grid: Div,
) -> Div {
    let theme = cx.theme();
    let ratio = if total == 0 {
        0.0
    } else {
        installed as f32 / total as f32
    };
    let progress_color = if installed == total {
        theme.success
    } else {
        theme.link
    };
    settings_panel(cx)
        .child(
            div()
                .px(px(14.))
                .py(px(13.))
                .border_b_1()
                .border_color(theme.border)
                .flex()
                .flex_col()
                .gap(px(11.))
                .child(
                    row()
                        .items_center()
                        .gap(px(12.))
                        .child(header.flex_1())
                        .child(badge(cx, format!("{installed} / {total}"))),
                )
                .child(progress_bar(cx, ratio, progress_color)),
        )
        .child(div().p(px(12.)).child(grid))
}

fn progress_bar(cx: &Context<Studio>, fraction: f32, color: Hsla) -> Div {
    div()
        .h(px(4.))
        .w_full()
        .rounded_full()
        .bg(cx.theme().muted)
        .child(
            div()
                .h_full()
                .w(relative(fraction))
                .rounded_full()
                .bg(color),
        )
}

fn progress_fraction(progress: &Progress) -> f32 {
    if progress.total == 0 {
        0.0
    } else {
        (progress.downloaded as f32 / progress.total as f32).clamp(0.0, 1.0)
    }
}

fn progress_row(cx: &Context<Studio>, progress: &Progress, paused: bool) -> Div {
    let fraction = progress_fraction(progress);
    let theme = cx.theme();
    let progress_key = if paused {
        "ui.download_paused"
    } else {
        "ui.download_progress"
    };
    div()
        .flex()
        .flex_col()
        .gap(px(3.))
        .child(progress_bar(cx, fraction, theme.link))
        .child(div().text_size(px(9.5)).text_color(theme.link).child(tr!(
            progress_key,
            format!("{:.0}", fraction * 100.0),
            format!("{:.2}", progress.downloaded as f64 / 1e9),
            format!("{:.2}", progress.total as f64 / 1e9)
        )))
}

/// Shared readiness marker used by inventory cards.
fn inventory_icon(cx: &Context<Studio>, ok: bool) -> Div {
    let theme = cx.theme();
    let color = if ok { theme.success } else { theme.warning };
    div()
        .size(px(22.))
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .flex_shrink_0()
        .bg(color.opacity(0.12))
        .child(glyph(
            if ok {
                IconName::CircleCheck
            } else {
                IconName::TriangleAlert
            },
            12.,
            color,
        ))
}

pub(super) fn inventory_title(
    cx: &Context<Studio>,
    name: impl Into<SharedString>,
    role: Div,
) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(4.))
        .child(
            div()
                .min_w_0()
                .text_size(px(10.))
                .text_color(cx.theme().foreground)
                .truncate()
                .child(name.into()),
        )
        .child(role)
}

/// One row borrows the panel snapshot. A matching progress record can outlive
/// its active flag, so progress visibility is independent of the status text.
pub(super) struct InventoryStatus<'a> {
    present: bool,
    progress: Option<&'a Progress>,
    active: bool,
    paused: bool,
}

impl<'a> InventoryStatus<'a> {
    pub(super) fn new(
        present: bool,
        snapshot: &'a Snapshot,
        matches: impl FnOnce(&str) -> bool,
    ) -> Self {
        let progress = snapshot.progress.as_ref().filter(|p| matches(&p.path));
        Self {
            present,
            progress,
            active: snapshot.active && progress.is_some(),
            paused: snapshot.paused && progress.is_some(),
        }
    }

    pub(super) fn can_delete_bundle(&self, installed_files: usize) -> bool {
        installed_files > 0 && self.progress.is_none()
    }

    fn label(&self) -> &'static str {
        if self.present {
            tr!("main.15")
        } else if self.active {
            tr!("ui.downloading")
        } else if self.paused {
            tr!("ui.download_paused_label")
        } else {
            tr!("ui.missing")
        }
    }

    pub(super) fn status(&self, cx: &Context<Studio>) -> Div {
        let theme = cx.theme();
        let status_color = if self.present {
            theme.success
        } else {
            theme.muted_foreground
        };
        div()
            .text_size(px(9.5))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(status_color)
            .child(self.label())
    }

    pub(super) fn with_progress(&self, cx: &Context<Studio>, column: Div) -> Div {
        column.when_some(self.progress, |column, p| {
            column.child(progress_row(cx, p, self.paused))
        })
    }

    pub(super) fn row(
        &self,
        cx: &Context<Studio>,
        title: Div,
        details: String,
        description: Option<&'static str>,
        selected: bool,
    ) -> Div {
        let theme = cx.theme();
        let column = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(2.))
            .child(title)
            .child(
                div()
                    .text_size(px(9.5))
                    .text_color(theme.muted_foreground)
                    .child(details),
            )
            .when_some(description, |column, text| {
                column.child(
                    div()
                        .text_size(px(9.))
                        .text_color(theme.muted_foreground)
                        .line_clamp(2)
                        .child(text),
                )
            });
        div()
            .min_w_0()
            .rounded(px(6.))
            .border_1()
            .border_color(if selected {
                theme.link.opacity(0.55)
            } else {
                theme.border
            })
            .bg(theme.background)
            .p(px(9.))
            .flex()
            .items_center()
            .gap(px(8.))
            .child(inventory_icon(cx, self.present))
            .child(self.with_progress(cx, column))
            .child(self.status(cx))
    }

    pub(super) fn with_controls(
        &self,
        cx: &Context<Studio>,
        row: Div,
        transfer_id: std::fmt::Arguments<'_>,
        download_id: std::fmt::Arguments<'_>,
        download: impl Fn(&mut Studio, &mut Context<Studio>) + 'static,
    ) -> Div {
        row.when(self.active, |p| {
            p.child(pause_button(cx, format!("pause-{transfer_id}")))
        })
        .when(self.paused, |p| {
            p.child(resume_button(cx, format!("resume-{transfer_id}")))
        })
        .when(!self.present && !self.active && !self.paused, |p| {
            p.child(btn(
                download_id.to_string(),
                tr!("ui.download"),
                false,
                cx,
                move |u, _, cx| download(u, cx),
            ))
        })
        .when(self.progress.is_some(), |p| {
            p.child(cancel_button(cx, format!("cancel-{transfer_id}")))
        })
    }
}

pub(super) fn delete_button(
    cx: &Context<Studio>,
    id: impl Into<SharedString>,
    target: ModelDeleteTarget,
) -> impl IntoElement {
    btn(id, tr!("ui.delete_work"), false, cx, move |u, w, cx| {
        u.confirm_model_delete(target.clone(), w, cx)
    })
}

pub(super) fn file_size_label(size: Option<u64>) -> String {
    size.map_or_else(
        || "—".to_owned(),
        |bytes| format!("{:.2} GB", bytes as f64 / 1e9),
    )
}

impl Studio {
    pub(super) fn weight_inventory_panel(&self, cx: &Context<Self>) -> Div {
        let snapshot = &self.models.snapshot.view;
        let state = self.models.downloads.snapshot();
        let mut grid = inventory_grid();
        for &(path, size) in &snapshot.weights {
            let required = snapshot.required.contains(&path);
            let name = weight_display_name(path);
            let present = size.is_some();
            let status = InventoryStatus::new(present, &state, |p| p == path);
            let role = if required {
                required_badge(cx, tr!("ui.required_weight"))
            } else {
                optional_badge(cx, tr!("ui.optional_weight"))
            };
            let title = inventory_title(cx, name.clone(), role);
            let folder = path.rsplit_once('/').map_or("", |(folder, _)| folder);
            let details = file_size_label(size);
            let details = if folder.is_empty() {
                details
            } else {
                format!("{folder} · {details}")
            };
            let row = status.row(cx, title, details, Some(weight_description(path)), false);
            // WEIGHT_INVENTORY is checked against the catalog in pages::tests.
            let row = status.with_controls(
                cx,
                row,
                format_args!("weight-download-{path}"),
                format_args!("download-weight-{path}"),
                move |u, cx| u.download_weight(path, cx),
            );
            grid = grid.child(row.when(present, |p| {
                p.child(delete_button(
                    cx,
                    format!("delete-weight-{path}"),
                    ModelDeleteTarget::Weight {
                        path,
                        name,
                        required,
                    },
                ))
            }));
        }
        let header = settings_header(
            cx,
            IconName::HardDrive,
            tr!("ui.weights_readiness"),
            tr!("ui.inventory_help"),
        );
        inventory_panel(
            cx,
            header,
            snapshot.required_found,
            snapshot.required.len(),
            grid,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{InventoryStatus, Progress, Snapshot, progress_fraction};

    #[test]
    fn scoped_download_only_blocks_deletion_of_its_own_bundle() {
        let mut snapshot = Snapshot {
            active: true,
            progress: Some(Progress {
                path: "ltx/q4/weights".into(),
                ..Default::default()
            }),
            ..Default::default()
        };
        let matches = |path: &str| path.starts_with("ltx/q4/");
        let downloading = InventoryStatus::new(false, &snapshot, matches);
        assert_eq!(downloading.label(), tr!("ui.downloading"));
        assert!(!downloading.can_delete_bundle(1));
        let other = InventoryStatus::new(false, &snapshot, |p| p.starts_with("ltx/q8/"));
        assert_eq!(other.label(), tr!("ui.missing"));
        assert!(other.can_delete_bundle(1));
        assert!(!other.can_delete_bundle(0));

        snapshot.active = false;
        snapshot.paused = true;
        let paused = InventoryStatus::new(false, &snapshot, matches);
        assert_eq!(paused.label(), tr!("ui.download_paused_label"));
        assert!(!paused.can_delete_bundle(1));
        let installed = InventoryStatus::new(true, &snapshot, matches);
        assert_eq!(installed.label(), tr!("main.15"));
        assert!(installed.paused);
        assert!(!installed.can_delete_bundle(1));
    }

    #[test]
    fn progress_bar_handles_unknown_totals_and_excess_bytes() {
        let mut progress = Progress {
            downloaded: 3,
            ..Default::default()
        };
        assert_eq!(progress_fraction(&progress), 0.0);
        progress.total = 4;
        assert_eq!(progress_fraction(&progress), 0.75);
        progress.total = 2;
        assert_eq!(progress_fraction(&progress), 1.0);
    }
}
