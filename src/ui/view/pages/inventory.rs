use super::downloads::ModelDeleteTarget;
use super::*;
use gpui_kit::{assets::IconName, component::ActiveTheme, prelude::FluentBuilder};

/// Shared progress bar + byte counter used by every inventory card.
pub(super) fn progress_row(
    cx: &Context<Studio>,
    fraction: f32,
    progress: &crate::download::Progress,
    paused: bool,
) -> Div {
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
        .child(
            div()
                .h(px(4.))
                .w_full()
                .rounded_full()
                .bg(theme.muted)
                .child(
                    div()
                        .h_full()
                        .w(relative(fraction))
                        .rounded_full()
                        .bg(theme.link),
                ),
        )
        .child(div().text_size(px(9.5)).text_color(theme.link).child(tr!(
            progress_key,
            format!("{:.0}", fraction * 100.0),
            format!("{:.2}", progress.downloaded as f64 / 1e9),
            format!("{:.2}", progress.total as f64 / 1e9)
        )))
}

/// Shared readiness marker used by inventory cards.
pub(super) fn inventory_icon(cx: &Context<Studio>, ok: bool) -> Div {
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

impl Studio {
    pub(super) fn weight_inventory_panel(
        &self,
        inventory: &[(&'static str, Option<u64>)],
        required: &[&'static str],
        cx: &Context<Self>,
    ) -> Div {
        let theme = cx.theme();
        let required_total = required.len();
        let required_found = inventory
            .iter()
            .filter(|(path, size)| required.contains(path) && size.is_some())
            .count();
        let ratio = if required_total == 0 {
            0.0
        } else {
            required_found as f32 / required_total as f32
        };
        let progress_color = if required_found == required_total {
            theme.success
        } else {
            theme.link
        };
        let catalog = crate::download::catalog();
        let download_state = self.models.downloads.snapshot();
        let active = download_state.active;
        let paused = download_state.paused;
        let progress = download_state.progress;
        let mut grid = div().grid().grid_cols(2).gap(px(8.));
        for (path, size) in inventory {
            let path = *path;
            let is_required = required.contains(&path);
            let name = weight_display_name(path);
            let delete_name = name.clone();
            let folder = path.rsplit_once('/').map_or("", |(folder, _)| folder);
            let present = size.is_some();
            let current_progress = progress.as_ref().filter(|p| p.path == path);
            let downloading_here = active && current_progress.is_some();
            let paused_here = paused && current_progress.is_some();
            let fraction = current_progress.map_or(0.0, |p| {
                if p.total == 0 {
                    0.0
                } else {
                    (p.downloaded as f32 / p.total as f32).clamp(0.0, 1.0)
                }
            });
            let status_color = if present {
                theme.success
            } else {
                theme.muted_foreground
            };
            let details = if let Some(size) = size {
                format!("{:.2} GB", *size as f64 / 1e9)
            } else {
                "—".to_string()
            };
            let details = if folder.is_empty() {
                details
            } else {
                format!("{folder} · {details}")
            };
            grid = grid.child(
                div()
                    .min_w_0()
                    .rounded(px(6.))
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.background)
                    .p(px(9.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(inventory_icon(cx, present))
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
                                    .gap(px(4.))
                                    .child(
                                        div()
                                            .min_w_0()
                                            .text_size(px(10.))
                                            .text_color(theme.foreground)
                                            .truncate()
                                            .child(name),
                                    )
                                    .child(if is_required {
                                        required_badge(cx, tr!("ui.required_weight"))
                                    } else {
                                        optional_badge(cx, tr!("ui.optional_weight"))
                                    }),
                            )
                            .child(
                                div()
                                    .text_size(px(9.5))
                                    .text_color(theme.muted_foreground)
                                    .child(details),
                            )
                            .child(
                                div()
                                    .text_size(px(9.))
                                    .text_color(theme.muted_foreground)
                                    .line_clamp(2)
                                    .child(weight_description(path)),
                            )
                            .when_some(current_progress, |column, p| {
                                column.child(progress_row(cx, fraction, p, paused_here))
                            }),
                    )
                    .child(
                        div()
                            .text_size(px(9.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(status_color)
                            .child(if present {
                                tr!("main.15")
                            } else if downloading_here {
                                tr!("ui.downloading")
                            } else if paused_here {
                                tr!("ui.download_paused_label")
                            } else {
                                tr!("ui.missing")
                            }),
                    )
                    .when(downloading_here, |p| {
                        p.child(btn(
                            format!("pause-weight-download-{path}"),
                            tr!("ui.pause_download"),
                            false,
                            cx,
                            |u, _, cx| {
                                u.models.downloads.pause();
                                cx.notify()
                            },
                        ))
                    })
                    .when(paused_here, |p| {
                        p.child(btn(
                            format!("resume-weight-download-{path}"),
                            tr!("ui.resume_download"),
                            false,
                            cx,
                            |u, _, cx| {
                                if let Err(e) = u.models.downloads.resume() {
                                    u.notify_error(e);
                                }
                                cx.notify()
                            },
                        ))
                    })
                    .when(
                        !present
                            && !downloading_here
                            && !paused_here
                            && catalog.iter().any(|entry| entry.path == path),
                        |p| {
                            p.child(btn(
                                format!("download-weight-{path}"),
                                tr!("ui.download"),
                                false,
                                cx,
                                move |u, _, cx| u.download_weight(path, cx),
                            ))
                        },
                    )
                    .when(current_progress.is_some(), |p| {
                        p.child(btn(
                            format!("cancel-weight-download-{path}"),
                            tr!("common.cancel"),
                            false,
                            cx,
                            |u, _, cx| {
                                u.models.downloads.cancel();
                                cx.notify()
                            },
                        ))
                    })
                    .when(present, |p| {
                        p.child(btn(
                            format!("delete-weight-{path}"),
                            tr!("ui.delete_work"),
                            false,
                            cx,
                            move |u, w, cx| {
                                u.confirm_model_delete(
                                    ModelDeleteTarget::Weight {
                                        path,
                                        name: delete_name.clone(),
                                        required: is_required,
                                    },
                                    w,
                                    cx,
                                )
                            },
                        ))
                    }),
            );
        }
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
                            .child(
                                settings_header(
                                    cx,
                                    IconName::HardDrive,
                                    tr!("ui.weights_readiness"),
                                    tr!("ui.inventory_help"),
                                )
                                .flex_1(),
                            )
                            .child(badge(cx, format!("{required_found} / {required_total}"))),
                    )
                    .child(
                        div()
                            .h(px(4.))
                            .w_full()
                            .rounded_full()
                            .bg(theme.muted)
                            .child(
                                div()
                                    .h_full()
                                    .w(relative(ratio))
                                    .rounded_full()
                                    .bg(progress_color),
                            ),
                    ),
            )
            .child(div().p(px(12.)).child(grid))
    }
    pub(super) fn model_inventory_panel(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let models = crate::download::mlx_models();
        let download_state = self.models.downloads.snapshot();
        let active = download_state.active;
        let paused = download_state.paused;
        let progress = download_state.progress;
        let total = models.len();
        let mut installed = 0usize;
        let mut grid = div().grid().grid_cols(2).gap(px(8.));
        for model in &models {
            let file_count = model.files.len();
            let installed_files = model
                .files
                .iter()
                .filter(|file| crate::backend::file(&self.settings.models.join(&file.path)))
                .count();
            let present = installed_files == file_count;
            if present {
                installed += 1;
            }
            let prefix = format!("mlx/{}/", model.id);
            let current_progress = progress.as_ref().filter(|p| p.path.starts_with(&prefix));
            let downloading_here = active && current_progress.is_some();
            let paused_here = paused && current_progress.is_some();
            let fraction = current_progress.map_or(0.0, |p| {
                if p.total == 0 {
                    0.0
                } else {
                    (p.downloaded as f32 / p.total as f32).clamp(0.0, 1.0)
                }
            });
            let total_bytes: u64 = model.files.iter().map(|file| file.bytes).sum();
            let status_color = if present {
                theme.success
            } else {
                theme.muted_foreground
            };
            let model_id = model.id.clone();
            let delete_id = model.id.clone();
            let delete_name = model.name.clone();
            grid = grid.child(
                div()
                    .min_w_0()
                    .rounded(px(6.))
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.background)
                    .p(px(9.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(inventory_icon(cx, present))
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
                                    .gap(px(4.))
                                    .child(
                                        div()
                                            .min_w_0()
                                            .text_size(px(10.))
                                            .text_color(theme.foreground)
                                            .truncate()
                                            .child(model.name.clone()),
                                    )
                                    .child(optional_badge(cx, tr!("ui.optional_weight"))),
                            )
                            .child(
                                div()
                                    .text_size(px(9.5))
                                    .text_color(theme.muted_foreground)
                                    .child(format!(
                                        "{installed_files}/{file_count} · {:.2} GB · mlx/{}",
                                        total_bytes as f64 / 1e9,
                                        model.id
                                    )),
                            )
                            .child(
                                div()
                                    .text_size(px(9.))
                                    .text_color(theme.muted_foreground)
                                    .line_clamp(2)
                                    .child(mlx_description(&model.id)),
                            )
                            .when_some(current_progress, |column, p| {
                                column.child(progress_row(cx, fraction, p, paused_here))
                            }),
                    )
                    .child(
                        div()
                            .text_size(px(9.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(status_color)
                            .child(if present {
                                tr!("main.15")
                            } else if downloading_here {
                                tr!("ui.downloading")
                            } else if paused_here {
                                tr!("ui.download_paused_label")
                            } else {
                                tr!("ui.missing")
                            }),
                    )
                    .when(downloading_here, |p| {
                        p.child(btn(
                            format!("pause-model-download-{}", model.id),
                            tr!("ui.pause_download"),
                            false,
                            cx,
                            |u, _, cx| {
                                u.models.downloads.pause();
                                cx.notify()
                            },
                        ))
                    })
                    .when(paused_here, |p| {
                        p.child(btn(
                            format!("resume-model-download-{}", model.id),
                            tr!("ui.resume_download"),
                            false,
                            cx,
                            |u, _, cx| {
                                if let Err(e) = u.models.downloads.resume() {
                                    u.notify_error(e);
                                }
                                cx.notify()
                            },
                        ))
                    })
                    .when(!present && !downloading_here && !paused_here, |p| {
                        p.child(btn(
                            format!("download-model-{}", model.id),
                            tr!("ui.download"),
                            false,
                            cx,
                            move |u, _, cx| u.download_model(&model_id, cx),
                        ))
                    })
                    .when(current_progress.is_some(), |p| {
                        p.child(btn(
                            format!("cancel-model-download-{}", model.id),
                            tr!("common.cancel"),
                            false,
                            cx,
                            |u, _, cx| {
                                u.models.downloads.cancel();
                                cx.notify()
                            },
                        ))
                    })
                    .when(installed_files > 0 && current_progress.is_none(), |p| {
                        p.child(btn(
                            format!("delete-model-{}", model.id),
                            tr!("ui.delete_work"),
                            false,
                            cx,
                            move |u, w, cx| {
                                u.confirm_model_delete(
                                    ModelDeleteTarget::MlxModel {
                                        id: delete_id.clone(),
                                        name: delete_name.clone(),
                                    },
                                    w,
                                    cx,
                                )
                            },
                        ))
                    }),
            );
        }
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
                            .child(
                                settings_header(
                                    cx,
                                    IconName::Sparkles,
                                    tr!("ui.model_inventory"),
                                    tr!("ui.model_inventory_help"),
                                )
                                .flex_1(),
                            )
                            .child(badge(cx, format!("{installed} / {total}"))),
                    )
                    .child(
                        div()
                            .h(px(4.))
                            .w_full()
                            .rounded_full()
                            .bg(theme.muted)
                            .child(
                                div()
                                    .h_full()
                                    .w(relative(ratio))
                                    .rounded_full()
                                    .bg(progress_color),
                            ),
                    ),
            )
            .child(div().p(px(12.)).child(grid))
    }

    pub(super) fn lora_inventory_panel(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let models = crate::download::lora_models();
        let state = self.models.downloads.snapshot();
        let active = state.active;
        let paused = state.paused;
        let progress = state.progress;
        let total = models.len();
        let mut installed = 0usize;
        let mut grid = div().grid().grid_cols(2).gap(px(8.));
        for model in &models {
            let ready = model
                .files
                .iter()
                .all(|file| crate::backend::file(&self.settings.models.join(&file.path)));
            if ready {
                installed += 1;
            }
            let current_progress = progress
                .as_ref()
                .filter(|p| model.files.iter().any(|file| file.path == p.path));
            let downloading_here = active && current_progress.is_some();
            let paused_here = paused && current_progress.is_some();
            let fraction = current_progress.map_or(0.0, |p| {
                if p.total == 0 {
                    0.0
                } else {
                    (p.downloaded as f32 / p.total as f32).clamp(0.0, 1.0)
                }
            });
            let total_bytes: u64 = model.files.iter().map(|file| file.bytes).sum();
            let status_color = if ready {
                theme.success
            } else {
                theme.muted_foreground
            };
            let model_id = model.id.clone();
            let delete_id = model.id.clone();
            let delete_name = model.name.clone();
            grid = grid.child(
                div()
                    .min_w_0()
                    .rounded(px(6.))
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.background)
                    .p(px(9.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(inventory_icon(cx, ready))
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
                                    .gap(px(4.))
                                    .child(
                                        div()
                                            .min_w_0()
                                            .text_size(px(10.))
                                            .text_color(theme.foreground)
                                            .truncate()
                                            .child(model.name.clone()),
                                    )
                                    .child(optional_badge(cx, tr!("ui.optional_weight"))),
                            )
                            .child(
                                div()
                                    .text_size(px(9.5))
                                    .text_color(theme.muted_foreground)
                                    .child(format!(
                                        "{:.2} GB · {} · {}",
                                        total_bytes as f64 / 1e9,
                                        model.files.first().map_or("", |file| file.path.as_str()),
                                        tr!("ui.lora_trigger", model.trigger.clone())
                                    )),
                            )
                            .child(
                                div()
                                    .text_size(px(9.))
                                    .text_color(theme.muted_foreground)
                                    .line_clamp(2)
                                    .child(tr!("guide.modelroles.lora_desc")),
                            )
                            .when_some(current_progress, |column, p| {
                                column.child(progress_row(cx, fraction, p, paused_here))
                            }),
                    )
                    .child(
                        div()
                            .text_size(px(9.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(status_color)
                            .child(if ready {
                                tr!("main.15")
                            } else if downloading_here {
                                tr!("ui.downloading")
                            } else if paused_here {
                                tr!("ui.download_paused_label")
                            } else {
                                tr!("ui.missing")
                            }),
                    )
                    .when(downloading_here, |p| {
                        p.child(btn(
                            format!("pause-lora-download-{}", model.id),
                            tr!("ui.pause_download"),
                            false,
                            cx,
                            |u, _, cx| {
                                u.models.downloads.pause();
                                cx.notify()
                            },
                        ))
                    })
                    .when(paused_here, |p| {
                        p.child(btn(
                            format!("resume-lora-download-{}", model.id),
                            tr!("ui.resume_download"),
                            false,
                            cx,
                            |u, _, cx| {
                                if let Err(e) = u.models.downloads.resume() {
                                    u.notify_error(e);
                                }
                                cx.notify()
                            },
                        ))
                    })
                    .when(!ready && !downloading_here && !paused_here, |p| {
                        p.child(btn(
                            format!("download-lora-{}", model.id),
                            tr!("ui.download"),
                            false,
                            cx,
                            move |u, _, cx| u.download_lora(&model_id, cx),
                        ))
                    })
                    .when(current_progress.is_some(), |p| {
                        p.child(btn(
                            format!("cancel-lora-download-{}", model.id),
                            tr!("common.cancel"),
                            false,
                            cx,
                            |u, _, cx| {
                                u.models.downloads.cancel();
                                cx.notify()
                            },
                        ))
                    })
                    .when(ready, |p| {
                        p.child(btn(
                            format!("delete-lora-{}", model.id),
                            tr!("ui.delete_work"),
                            false,
                            cx,
                            move |u, w, cx| {
                                u.confirm_model_delete(
                                    ModelDeleteTarget::Lora {
                                        id: delete_id.clone(),
                                        name: delete_name.clone(),
                                    },
                                    w,
                                    cx,
                                )
                            },
                        ))
                    }),
            );
        }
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
                            .child(
                                settings_header(
                                    cx,
                                    IconName::Sparkles,
                                    tr!("ui.lora_inventory"),
                                    tr!("ui.lora_inventory_help"),
                                )
                                .flex_1(),
                            )
                            .child(badge(cx, format!("{installed} / {total}"))),
                    )
                    .child(
                        div()
                            .h(px(4.))
                            .w_full()
                            .rounded_full()
                            .bg(theme.muted)
                            .child(
                                div()
                                    .h_full()
                                    .w(relative(ratio))
                                    .rounded_full()
                                    .bg(progress_color),
                            ),
                    ),
            )
            .child(div().p(px(12.)).child(grid))
    }
}
