use super::downloads::ModelDeleteTarget;
use super::*;
use gpui_kit::{assets::IconName, component::ActiveTheme, prelude::FluentBuilder};

use super::inventory::{inventory_icon, progress_row};

impl Studio {
    pub(super) fn setup_tabs(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let required = self.required_weights();
        let h3_total = required.len();
        let h3_found = required
            .iter()
            .filter(|path| backend::file(&self.settings.models.join(path)))
            .count();
        let ltx_pack_ready = self.settings.ltx.model.is_dir()
            && crate::ltx::REQUIRED_WEIGHTS
                .iter()
                .all(|name| backend::file(&self.settings.ltx.model.join(name)));
        let (ltx_found, ltx_total) = (usize::from(ltx_pack_ready), 1);
        let wan_ready = self.settings.wan.model.is_dir()
            && crate::wan::REQUIRED_WEIGHTS
                .iter()
                .all(|name| backend::file(&self.settings.wan.model.join(name)));
        let hunyuan_ready = self.settings.hunyuan.model.is_dir()
            && crate::hunyuan::REQUIRED_WEIGHTS
                .iter()
                .all(|name| backend::file(&self.settings.hunyuan.model.join(name)));
        let mlx_models = crate::download::mlx_models();
        let mlx_total = mlx_models.len();
        let mlx_found = mlx_models
            .iter()
            .filter(|model| {
                model
                    .files
                    .iter()
                    .all(|file| backend::file(&self.settings.models.join(&file.path)))
            })
            .count();
        div()
            .w_full()
            .flex_shrink_0()
            .flex()
            .justify_center()
            .bg(theme.background)
            .border_b_1()
            .border_color(theme.border)
            .child(
                div()
                    .w_full()
                    .max_w(px(1080.))
                    .px(px(16.))
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .overflow_hidden()
                    .child(setup_tab_item(
                        "setup-tab-paths",
                        IconName::SlidersHorizontal,
                        tr!("ui.paths_config"),
                        None,
                        self.workspace.setup_section == SetupSection::Paths,
                        cx,
                        |u, _, _, cx| {
                            u.workspace.setup_section = SetupSection::Paths;
                            cx.notify();
                        },
                    ))
                    .child(setup_tab_item(
                        "setup-tab-h3",
                        IconName::Film,
                        tr!("family.h3"),
                        Some(format!("{h3_found}/{h3_total}")),
                        self.workspace.setup_section == SetupSection::MiniMaxH3,
                        cx,
                        |u, _, _, cx| {
                            u.workspace.setup_section = SetupSection::MiniMaxH3;
                            cx.notify();
                        },
                    ))
                    .child(setup_tab_item(
                        "setup-tab-ltx",
                        IconName::Clapperboard,
                        tr!("family.ltx_video"),
                        Some(format!("{ltx_found}/{ltx_total}")),
                        self.workspace.setup_section == SetupSection::LtxVideo,
                        cx,
                        |u, _, _, cx| {
                            u.workspace.setup_section = SetupSection::LtxVideo;
                            cx.notify();
                        },
                    ))
                    .child(setup_tab_item(
                        "setup-tab-wan",
                        IconName::Clapperboard,
                        tr!("family.wan22"),
                        Some(format!("{}/1", usize::from(wan_ready))),
                        self.workspace.setup_section == SetupSection::Wan22,
                        cx,
                        |u, _, _, cx| {
                            u.workspace.setup_section = SetupSection::Wan22;
                            cx.notify();
                        },
                    ))
                    .child(setup_tab_item(
                        "setup-tab-hunyuan",
                        IconName::Film,
                        tr!("family.hunyuan_video"),
                        Some(format!("{}/1", usize::from(hunyuan_ready))),
                        self.workspace.setup_section == SetupSection::HunyuanVideo,
                        cx,
                        |u, _, _, cx| {
                            u.workspace.setup_section = SetupSection::HunyuanVideo;
                            cx.notify();
                        },
                    ))
                    .child(setup_tab_item(
                        "setup-tab-upscale",
                        IconName::Maximize2,
                        tr!("ui.upscale_models"),
                        Some(format!("{mlx_found}/{mlx_total}")),
                        self.workspace.setup_section == SetupSection::Upscale,
                        cx,
                        |u, _, _, cx| {
                            u.workspace.setup_section = SetupSection::Upscale;
                            cx.notify();
                        },
                    )),
            )
    }
    pub(super) fn setup(&self, cx: &Context<Self>) -> Div {
        match self.workspace.setup_section {
            SetupSection::Paths => self.setup_paths_page(cx),
            SetupSection::MiniMaxH3 => self.setup_h3_page(cx),
            SetupSection::LtxVideo => self.setup_ltx_page(cx),
            SetupSection::Wan22 => self.setup_wan_page(cx),
            SetupSection::HunyuanVideo => self.setup_hunyuan_page(cx),
            SetupSection::Upscale => self.setup_upscale_page(cx),
        }
    }

    /// Required weights for the current recipe, with a stable fallback when the
    /// selected workflow needs no engine checkpoint (e.g. upscale-only modes).
    fn required_weights(&self) -> Vec<&'static str> {
        let request = Request {
            mode: self.form.mode,
            fast: self.form.fast,
            advanced: crate::model::Options {
                attention: self.form.workflow.attention,
                viggle_edit: self.form.workflow.viggle_edit,
                source: self.form.workflow.source.clone(),
                ..Default::default()
            },
            references: self.form.refs.clone(),
            ..Default::default()
        };
        let mut required = backend::components(&self.settings, &request);
        if required.is_empty() {
            required = backend::components(&self.settings, &Request::default());
        }
        required
    }

    fn status_pill(&self, ready: bool, text: &'static str, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let color = if ready { theme.success } else { theme.warning };
        div()
            .h(px(24.))
            .px(px(9.))
            .rounded_full()
            .border_1()
            .border_color(theme.border)
            .bg(theme.group_box)
            .flex()
            .items_center()
            .gap(px(6.))
            .child(div().size(px(5.)).rounded_full().bg(color))
            .child(
                div()
                    .text_size(px(10.))
                    .text_color(theme.muted_foreground)
                    .child(text),
            )
    }

    fn setup_paths_page(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let h3_ready = backend::executable(&self.settings.engine);
        let ltx_ready = backend::executable(&self.settings.ltx.engine);
        let wan_ready = backend::executable(&self.settings.wan.engine);
        let hunyuan_ready = backend::executable(&self.settings.hunyuan.engine);
        let h3_color = if h3_ready {
            theme.success
        } else {
            theme.warning
        };
        let ltx_color = if ltx_ready {
            theme.success
        } else {
            theme.warning
        };
        let output_name = self
            .settings
            .outputs
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| self.settings.outputs.display().to_string());
        let summary = div()
            .flex()
            .gap(px(12.))
            .child(settings_summary_card(
                cx,
                IconName::Cpu,
                tr!("settings.engine_label"),
                if h3_ready {
                    tr!("settings.engine_ready")
                } else {
                    tr!("settings.engine_missing")
                },
                h3_color,
                shown(Some(&self.settings.engine)),
            ))
            .child(settings_summary_card(
                cx,
                IconName::Clapperboard,
                tr!("ltx.engine_label"),
                if ltx_ready {
                    tr!("settings.engine_ready")
                } else {
                    tr!("settings.engine_missing")
                },
                ltx_color,
                shown(Some(&self.settings.ltx.engine)),
            ))
            .child(settings_summary_card(
                cx,
                IconName::FolderOpen,
                tr!("ui.output_dir"),
                output_name,
                theme.foreground,
                shown(Some(&self.settings.outputs)),
            ));
        let h3_paths = settings_panel(cx)
            .child(
                div()
                    .px(px(14.))
                    .py(px(13.))
                    .border_b_1()
                    .border_color(theme.border)
                    .child(settings_header(
                        cx,
                        IconName::Film,
                        tr!("ui.paths_h3_section"),
                        tr!("settings.paths_help"),
                    )),
            )
            .child(self.settings_path_row(
                Slot::Engine,
                IconName::Cpu,
                tr!("settings.engine_label"),
                &self.settings.engine,
                cx,
            ))
            .child(self.settings_path_row(
                Slot::Models,
                IconName::HardDrive,
                tr!("ui.model_dir"),
                &self.settings.models,
                cx,
            ))
            .child(self.settings_path_row(
                Slot::Outputs,
                IconName::FolderOpen,
                tr!("ui.output_dir"),
                &self.settings.outputs,
                cx,
            ))
            .child(self.settings_reuse_row(cx))
            .child(self.settings_mirror_row(cx));
        let ltx_paths = settings_panel(cx)
            .child(
                div()
                    .px(px(14.))
                    .py(px(13.))
                    .border_b_1()
                    .border_color(theme.border)
                    .child(settings_header(
                        cx,
                        IconName::Clapperboard,
                        tr!("family.ltx_video"),
                        tr!("ltx.settings_help"),
                    )),
            )
            .child(self.settings_path_row(
                Slot::LtxEngine,
                IconName::Cpu,
                tr!("ltx.engine_label"),
                &self.settings.ltx.engine,
                cx,
            ))
            .child(self.settings_path_row(
                Slot::LtxModel,
                IconName::HardDrive,
                tr!("ltx.model_label"),
                &self.settings.ltx.model,
                cx,
            ))
            .child(self.settings_path_row(
                Slot::LtxTextEncoder,
                IconName::FolderOpen,
                tr!("ltx.text_encoder_label"),
                &self.settings.ltx.text_encoder,
                cx,
            ));
        let wan_paths = settings_panel(cx)
            .child(
                div()
                    .px(px(14.))
                    .py(px(13.))
                    .border_b_1()
                    .border_color(theme.border)
                    .child(settings_header(
                        cx,
                        IconName::Clapperboard,
                        tr!("family.wan22"),
                        tr!("wan.settings_help"),
                    )),
            )
            .child(self.settings_path_row(
                Slot::WanEngine,
                IconName::Cpu,
                tr!("wan.engine_label"),
                &self.settings.wan.engine,
                cx,
            ))
            .child(self.settings_path_row(
                Slot::WanModel,
                IconName::HardDrive,
                tr!("wan.model_label"),
                &self.settings.wan.model,
                cx,
            ));
        let hunyuan_paths = settings_panel(cx)
            .child(
                div()
                    .px(px(14.))
                    .py(px(13.))
                    .border_b_1()
                    .border_color(theme.border)
                    .child(settings_header(
                        cx,
                        IconName::Film,
                        tr!("family.hunyuan_video"),
                        tr!("hunyuan.settings_help"),
                    )),
            )
            .child(self.settings_path_row(
                Slot::HunyuanEngine,
                IconName::Cpu,
                tr!("hunyuan.engine_label"),
                &self.settings.hunyuan.engine,
                cx,
            ))
            .child(self.settings_path_row(
                Slot::HunyuanRunner,
                IconName::FolderOpen,
                tr!("hunyuan.runner_label"),
                &self.settings.hunyuan.runner,
                cx,
            ))
            .child(self.settings_path_row(
                Slot::HunyuanModel,
                IconName::HardDrive,
                tr!("hunyuan.model_label"),
                &self.settings.hunyuan.model,
                cx,
            ));
        let any_ready = h3_ready || ltx_ready || wan_ready || hunyuan_ready;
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
                            IconName::SlidersHorizontal,
                            tr!("ui.paths_config"),
                            tr!("settings.paths_help"),
                        )
                        .flex_1(),
                    )
                    .child(self.status_pill(
                        any_ready,
                        if any_ready {
                            tr!("studio.local")
                        } else {
                            tr!("ui.check_models")
                        },
                        cx,
                    )),
            )
            .child(summary)
            .child(h3_paths)
            .child(ltx_paths)
            .child(wan_paths)
            .child(hunyuan_paths)
    }

    fn setup_h3_page(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let engine_ready = backend::executable(&self.settings.engine);
        let engine_color = if engine_ready {
            theme.success
        } else {
            theme.warning
        };
        let inventory: Vec<(&'static str, Option<u64>)> = WEIGHT_INVENTORY
            .into_iter()
            .map(|path| {
                let size = self
                    .settings
                    .models
                    .join(path)
                    .metadata()
                    .ok()
                    .filter(|m| m.is_file() && m.len() > 0)
                    .map(|m| m.len());
                (path, size)
            })
            .collect();
        let required = self.required_weights();
        let required_total = required.len();
        let required_found = inventory
            .iter()
            .filter(|(path, size)| required.contains(path) && size.is_some())
            .count();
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
            .child(self.weight_inventory_panel(&inventory, &required, cx))
            .child(self.pih3_dwd_panel(cx))
            .child(self.lora_inventory_panel(cx))
    }

    fn pih3_dwd_panel(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let path = self.settings.models.join(backend::PIH3_DWD);
        let size = path
            .metadata()
            .ok()
            .filter(|m| m.is_file() && m.len() > 0)
            .map(|m| m.len());
        let present = size.is_some();
        let delete_name = tr!("ui.pih3_dwd_title").to_owned();
        let delete_required = self.form.workflow.pih3_dwd;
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
                                .child(optional_badge(cx, tr!("ui.optional_weight")))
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

    fn setup_wan_page(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let engine_ready = backend::executable(&self.settings.wan.engine);
        let engine_color = if engine_ready {
            theme.success
        } else {
            theme.warning
        };
        let model_ready = self.settings.wan.model.is_dir()
            && crate::wan::REQUIRED_WEIGHTS
                .iter()
                .all(|name| backend::file(&self.settings.wan.model.join(name)));
        let model_color = if model_ready {
            theme.success
        } else {
            theme.warning
        };
        let model = crate::download::wan_models().into_iter().next();
        let mut page = div()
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
                            tr!("family.wan22"),
                            tr!("wan.page_help"),
                        )
                        .flex_1(),
                    )
                    .child(self.status_pill(
                        engine_ready && model_ready,
                        if engine_ready && model_ready {
                            tr!("studio.local")
                        } else {
                            tr!("ui.check_models")
                        },
                        cx,
                    )),
            )
            .child(
                div()
                    .flex()
                    .gap(px(12.))
                    .child(settings_summary_card(
                        cx,
                        IconName::Cpu,
                        tr!("wan.engine_label"),
                        if engine_ready {
                            tr!("settings.engine_ready")
                        } else {
                            tr!("settings.engine_missing")
                        },
                        engine_color,
                        shown(Some(&self.settings.wan.engine)),
                    ))
                    .child(settings_summary_card(
                        cx,
                        IconName::HardDrive,
                        tr!("wan.model_label"),
                        if model_ready {
                            tr!("settings.engine_ready")
                        } else {
                            tr!("ui.missing")
                        },
                        model_color,
                        shown(Some(&self.settings.wan.model)),
                    )),
            )
            .child(
                div()
                    .text_size(px(10.))
                    .text_color(theme.muted_foreground)
                    .child(tr!("wan.hint")),
            );
        if let Some(model) = model {
            page =
                page.child(self.external_model_panel(crate::model::ModelFamily::Wan22, &model, cx));
        }
        page
    }

    fn setup_hunyuan_page(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let engine_ready = backend::executable(&self.settings.hunyuan.engine);
        let runner_ready = backend::file(&self.settings.hunyuan.runner);
        let engine_color = if engine_ready {
            theme.success
        } else {
            theme.warning
        };
        let runner_color = if runner_ready {
            theme.success
        } else {
            theme.warning
        };
        let model_ready = self.settings.hunyuan.model.is_dir()
            && crate::hunyuan::REQUIRED_WEIGHTS
                .iter()
                .all(|name| backend::file(&self.settings.hunyuan.model.join(name)));
        let model_color = if model_ready {
            theme.success
        } else {
            theme.warning
        };
        let model = crate::download::hunyuan_models().into_iter().next();
        let mut page = div()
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
                            tr!("family.hunyuan_video"),
                            tr!("hunyuan.page_help"),
                        )
                        .flex_1(),
                    )
                    .child(self.status_pill(
                        engine_ready && runner_ready && model_ready,
                        if engine_ready && runner_ready && model_ready {
                            tr!("studio.local")
                        } else {
                            tr!("ui.check_models")
                        },
                        cx,
                    )),
            )
            .child(
                div()
                    .flex()
                    .gap(px(12.))
                    .child(settings_summary_card(
                        cx,
                        IconName::Cpu,
                        tr!("hunyuan.engine_label"),
                        if engine_ready {
                            tr!("settings.engine_ready")
                        } else {
                            tr!("settings.engine_missing")
                        },
                        engine_color,
                        shown(Some(&self.settings.hunyuan.engine)),
                    ))
                    .child(settings_summary_card(
                        cx,
                        IconName::FolderOpen,
                        tr!("hunyuan.runner_label"),
                        if runner_ready {
                            tr!("settings.engine_ready")
                        } else {
                            tr!("ui.missing")
                        },
                        runner_color,
                        shown(Some(&self.settings.hunyuan.runner)),
                    ))
                    .child(settings_summary_card(
                        cx,
                        IconName::HardDrive,
                        tr!("hunyuan.model_label"),
                        if model_ready {
                            tr!("settings.engine_ready")
                        } else {
                            tr!("ui.missing")
                        },
                        model_color,
                        shown(Some(&self.settings.hunyuan.model)),
                    )),
            )
            .child(
                div()
                    .text_size(px(10.))
                    .text_color(theme.muted_foreground)
                    .child(tr!("hunyuan.hint")),
            );
        if let Some(model) = model {
            page = page.child(self.external_model_panel(
                crate::model::ModelFamily::HunyuanVideo15,
                &model,
                cx,
            ));
        }
        page
    }

    fn external_model_panel(
        &self,
        family: crate::model::ModelFamily,
        model: &crate::download::LtxModel,
        cx: &Context<Self>,
    ) -> Div {
        let theme = cx.theme();
        let (prefix, target, description, target_dir) = match family {
            crate::model::ModelFamily::Wan22 => (
                "wan22/",
                "wan22",
                tr!("wan.model_desc"),
                self.settings.models.join("wan22"),
            ),
            crate::model::ModelFamily::HunyuanVideo15 => (
                "hunyuan/",
                "hunyuan",
                tr!("hunyuan.model_desc"),
                self.settings.models.join("hunyuan"),
            ),
            _ => return div(),
        };
        let _ = target;
        let state = self.models.downloads.snapshot();
        let active = state.active;
        let paused = state.paused;
        let progress = state.progress;
        let file_count = model.files.len();
        let installed_files = model
            .files
            .iter()
            .filter(|file| backend::file(&self.settings.models.join(&file.path)))
            .count();
        let present = installed_files == file_count;
        let current_progress = progress.as_ref().filter(|p| p.path.starts_with(prefix));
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
        let selected = match family {
            crate::model::ModelFamily::Wan22 => self.settings.wan.model == target_dir,
            crate::model::ModelFamily::HunyuanVideo15 => self.settings.hunyuan.model == target_dir,
            _ => false,
        };
        let status_color = if present {
            theme.success
        } else {
            theme.muted_foreground
        };
        settings_panel(cx)
            .child(
                div()
                    .px(px(14.))
                    .py(px(13.))
                    .border_b_1()
                    .border_color(theme.border)
                    .child(settings_header(
                        cx,
                        IconName::HardDrive,
                        family.name(),
                        description,
                    )),
            )
            .child(
                div()
                    .p(px(12.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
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
                    .when(installed_files > 0 && current_progress.is_none(), |p| {
                        let name = model.name.clone();
                        p.child(btn(
                            format!("delete-{}-model", family.name()),
                            tr!("ui.delete_work"),
                            false,
                            cx,
                            move |u, w, cx| {
                                let target = match family {
                                    crate::model::ModelFamily::Wan22 => {
                                        ModelDeleteTarget::WanModel { name: name.clone() }
                                    }
                                    _ => ModelDeleteTarget::HunyuanModel { name: name.clone() },
                                };
                                u.confirm_model_delete(target, w, cx)
                            },
                        ))
                    })
                    .when(downloading_here, |p| {
                        p.child(btn(
                            format!("pause-{}-download", family.name()),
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
                            format!("resume-{}-download", family.name()),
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
                            format!("download-{}-model", family.name()),
                            tr!("ui.download"),
                            false,
                            cx,
                            move |u, _, cx| u.download_external_model(family, cx),
                        ))
                    })
                    .when(current_progress.is_some(), |p| {
                        p.child(btn(
                            format!("cancel-{}-download", family.name()),
                            tr!("common.cancel"),
                            false,
                            cx,
                            |u, _, cx| {
                                u.models.downloads.cancel();
                                cx.notify()
                            },
                        ))
                    }),
            )
    }

    fn setup_ltx_page(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let engine_ready = backend::executable(&self.settings.ltx.engine);
        let engine_color = if engine_ready {
            theme.success
        } else {
            theme.warning
        };
        let missing_required = crate::ltx::REQUIRED_WEIGHTS
            .iter()
            .filter(|name| !backend::file(&self.settings.ltx.model.join(name)))
            .count();
        let pack_total = crate::ltx::REQUIRED_WEIGHTS.len();
        let pack_found = pack_total - missing_required;
        let pack_ready = self.settings.ltx.model.is_dir() && missing_required == 0;
        let pack_color = if pack_ready {
            theme.success
        } else if pack_found == 0 {
            theme.warning
        } else {
            theme.link
        };
        let encoder_configured = !self.settings.ltx.text_encoder.as_os_str().is_empty();
        let encoder_ready = encoder_configured && self.settings.ltx.text_encoder.is_dir();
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
                        engine_ready && pack_ready,
                        if engine_ready && pack_ready {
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

    fn setup_upscale_page(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let models = crate::download::mlx_models();
        let total = models.len();
        let installed = models
            .iter()
            .filter(|model| {
                model
                    .files
                    .iter()
                    .all(|file| backend::file(&self.settings.models.join(&file.path)))
            })
            .count();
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

    fn scoped_download_status_panel(
        &self,
        prefix: &'static str,
        license_button: Option<(&'static str, &'static str)>,
        cx: &Context<Self>,
    ) -> Div {
        let theme = cx.theme();
        let state = self.models.downloads.snapshot();
        let matching = state.progress.as_ref().is_some_and(|p| {
            p.path.starts_with(prefix)
                || (prefix == "ltx/" && crate::ltx::REQUIRED_WEIGHTS.contains(&p.path.as_str()))
        });
        let active = state.active && matching;
        let paused = state.paused && matching;
        let mut body = div().px(px(14.)).py(px(12.)).flex().flex_col().gap(px(9.));
        let mut controls = row().flex_wrap().gap(px(6.));
        if active {
            controls = controls
                .child(btn(
                    format!("pause-scoped-{prefix}"),
                    tr!("ui.pause_download"),
                    false,
                    cx,
                    |u, _, cx| {
                        u.models.downloads.pause();
                        cx.notify()
                    },
                ))
                .child(btn(
                    format!("cancel-scoped-{prefix}"),
                    tr!("common.cancel"),
                    false,
                    cx,
                    |u, _, cx| {
                        u.models.downloads.cancel();
                        cx.notify()
                    },
                ));
        } else if paused {
            controls = controls
                .child(btn(
                    format!("resume-scoped-{prefix}"),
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
                .child(btn(
                    format!("cancel-scoped-{prefix}"),
                    tr!("common.cancel"),
                    false,
                    cx,
                    |u, _, cx| {
                        u.models.downloads.cancel();
                        cx.notify()
                    },
                ));
        }
        if let Some((label, url)) = license_button {
            let url = url.to_owned();
            controls = controls.child(btn(
                format!("license-scoped-{prefix}"),
                label,
                false,
                cx,
                move |_, _, _| {
                    if let Ok(mut c) = Command::new("/usr/bin/open").arg(&url).spawn() {
                        std::thread::spawn(move || {
                            let _ = c.wait();
                        });
                    }
                },
            ));
        }
        if active || paused || license_button.is_some() {
            body = body.child(controls);
        }
        let show_text = (matching || (!state.active && !state.paused)) && !state.text.is_empty();
        if show_text {
            body = body.child(label(cx, state.text));
        }
        let show_body = active || paused || license_button.is_some() || show_text;
        if !show_body {
            return div();
        }
        settings_panel(cx)
            .child(
                div()
                    .px(px(14.))
                    .py(px(13.))
                    .border_b_1()
                    .border_color(theme.border)
                    .child(settings_header(
                        cx,
                        IconName::Download,
                        tr!("ui.download_status"),
                        if prefix == "ltx/" {
                            tr!("ltx.download_status_help")
                        } else {
                            tr!("ui.download_status_help")
                        },
                    )),
            )
            .child(body)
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

    fn ltx_model_inventory_panel(
        &self,
        kind: crate::download::LtxModelKind,
        icon: IconName,
        title: &'static str,
        description: &'static str,
        cx: &Context<Self>,
    ) -> Div {
        let theme = cx.theme();
        let models: Vec<_> = crate::download::ltx_models()
            .into_iter()
            .filter(|model| model.kind == kind)
            .collect();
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
            let target_dir = self.settings.models.join("ltx").join(&model.id);
            let selected = match model.kind {
                crate::download::LtxModelKind::Pack => self.settings.ltx.model == target_dir,
                crate::download::LtxModelKind::TextEncoder => {
                    self.settings.ltx.text_encoder == target_dir
                }
            };
            let prefix = format!("ltx/{}/", model.id);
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
            let use_id = model.id.clone();
            let delete_id = model.id.clone();
            let delete_name = model.name.clone();
            let delete_kind = model.kind;
            grid = grid.child(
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
                                    .child(match model.kind {
                                        crate::download::LtxModelKind::Pack => {
                                            required_badge(cx, tr!("ui.required_pick_one"))
                                        }
                                        crate::download::LtxModelKind::TextEncoder => {
                                            optional_badge(cx, tr!("ui.optional_weight"))
                                        }
                                    })
                                    .when(model.id == "ltx-2.3-mlx-q4", |p| {
                                        p.child(badge(cx, tr!("ui.recommended")))
                                    })
                                    .when(selected, |p| p.child(badge(cx, tr!("ui.in_use")))),
                            )
                            .child(
                                div()
                                    .text_size(px(9.5))
                                    .text_color(theme.muted_foreground)
                                    .child(format!(
                                        "{installed_files}/{file_count} · {:.2} GB · ltx/{}",
                                        total_bytes as f64 / 1e9,
                                        model.id
                                    )),
                            )
                            .child(
                                div()
                                    .text_size(px(9.))
                                    .text_color(theme.muted_foreground)
                                    .line_clamp(2)
                                    .child(ltx_description(&model.id)),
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
                    .when(present && !selected, |p| {
                        p.child(btn(
                            format!("use-ltx-model-{}", model.id),
                            tr!("ui.use_model"),
                            false,
                            cx,
                            move |u, _, cx| u.use_ltx_model(&use_id, cx),
                        ))
                    })
                    .when(downloading_here, |p| {
                        p.child(btn(
                            format!("pause-ltx-download-{}", model.id),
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
                            format!("resume-ltx-download-{}", model.id),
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
                            format!("download-ltx-model-{}", model.id),
                            tr!("ui.download"),
                            false,
                            cx,
                            move |u, _, cx| u.download_ltx_model(&model_id, cx),
                        ))
                    })
                    .when(current_progress.is_some(), |p| {
                        p.child(btn(
                            format!("cancel-ltx-download-{}", model.id),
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
                            format!("delete-ltx-model-{}", model.id),
                            tr!("ui.delete_work"),
                            false,
                            cx,
                            move |u, w, cx| {
                                u.confirm_model_delete(
                                    ModelDeleteTarget::LtxModel {
                                        id: delete_id.clone(),
                                        name: delete_name.clone(),
                                        kind: delete_kind,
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
                            .child(settings_header(cx, icon, title, description).flex_1())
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

    fn ltx_weights_checklist_panel(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let files = crate::ltx::REQUIRED_WEIGHTS;
        let active_pack = self.active_ltx_pack();
        let download_state = self.models.downloads.snapshot();
        let active = download_state.active;
        let paused = download_state.paused;
        let progress = download_state.progress;
        let total = files.len();
        let mut found = 0usize;
        let mut grid = div().grid().grid_cols(2).gap(px(8.));
        for name in files {
            let size = self
                .settings
                .ltx
                .model
                .join(name)
                .metadata()
                .ok()
                .filter(|m| m.is_file() && m.len() > 0)
                .map(|m| m.len());
            let present = size.is_some();
            if present {
                found += 1;
            }
            let pack_entry = active_pack.as_ref().and_then(|pack| {
                pack.files
                    .iter()
                    .find(|file| file.path == format!("ltx/{}/{name}", pack.id))
            });
            let current_progress = progress
                .as_ref()
                .filter(|p| p.path == name || pack_entry.is_some_and(|entry| p.path == entry.path));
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
            let details = size.map_or_else(
                || {
                    pack_entry.map_or_else(
                        || "—".to_owned(),
                        |entry| format!("{:.2} GB", entry.bytes as f64 / 1e9),
                    )
                },
                |bytes| format!("{:.2} GB", bytes as f64 / 1e9),
            );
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
                                    .child(required_badge(cx, tr!("ui.required_weight"))),
                            )
                            .child(
                                div()
                                    .text_size(px(9.5))
                                    .text_color(theme.muted_foreground)
                                    .child(details),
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
                            format!("pause-ltx-file-{name}"),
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
                            format!("resume-ltx-file-{name}"),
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
                            format!("download-ltx-file-{name}"),
                            tr!("ui.download"),
                            false,
                            cx,
                            move |u, _, cx| u.download_ltx_file(name, cx),
                        ))
                    })
                    .when(current_progress.is_some(), |p| {
                        p.child(btn(
                            format!("cancel-ltx-file-{name}"),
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
                            format!("delete-ltx-file-{name}"),
                            tr!("ui.delete_work"),
                            false,
                            cx,
                            move |u, w, cx| {
                                u.confirm_model_delete(
                                    ModelDeleteTarget::LtxFile {
                                        name: name.to_owned(),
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
            found as f32 / total as f32
        };
        let progress_color = if found == total {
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
                                    IconName::CircleCheck,
                                    tr!("ltx.required_files"),
                                    tr!("ltx.required_files_help"),
                                )
                                .flex_1(),
                            )
                            .child(badge(cx, format!("{found} / {total}"))),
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
