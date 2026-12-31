use super::*;

impl Studio {
    pub(super) fn setup_paths_page(&self, cx: &Context<Self>) -> Div {
        let snapshot = &self.models.snapshot.view;
        let h3_ready = snapshot.h3_engine;
        let ltx_ready = snapshot.ltx_engine;
        let wan_ready = snapshot.wan_engine;
        let hunyuan_ready = snapshot.hunyuan_ready;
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
            .child(self.paths_summary(cx))
            .child(self.h3_paths_panel(cx))
            .child(self.ltx_paths_panel(cx))
            .child(self.wan_paths_panel(cx))
            .child(self.hunyuan_paths_panel(cx))
    }

    fn paths_summary(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let snapshot = &self.models.snapshot.view;
        let output_name = self
            .settings
            .outputs
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| self.settings.outputs.display().to_string());
        div()
            .flex()
            .gap(px(12.))
            .child(path_summary_card(
                cx,
                IconName::Cpu,
                tr!("settings.engine_label"),
                snapshot.h3_engine,
                tr!("settings.engine_missing"),
                &self.settings.engine,
            ))
            .child(path_summary_card(
                cx,
                IconName::Clapperboard,
                tr!("ltx.engine_label"),
                snapshot.ltx_engine,
                tr!("settings.engine_missing"),
                &self.settings.ltx.engine,
            ))
            .child(settings_summary_card(
                cx,
                IconName::FolderOpen,
                tr!("ui.output_dir"),
                output_name,
                theme.foreground,
                shown(Some(&self.settings.outputs)),
            ))
    }

    fn h3_paths_panel(&self, cx: &Context<Self>) -> Div {
        settings_section(
            cx,
            IconName::Film,
            tr!("ui.paths_h3_section"),
            tr!("settings.paths_help"),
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
        .child(self.settings_mirror_row(cx))
    }

    fn ltx_paths_panel(&self, cx: &Context<Self>) -> Div {
        settings_section(
            cx,
            IconName::Clapperboard,
            tr!("family.ltx_video"),
            tr!("ltx.settings_help"),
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
        ))
    }

    fn wan_paths_panel(&self, cx: &Context<Self>) -> Div {
        settings_section(
            cx,
            IconName::Clapperboard,
            tr!("family.wan22"),
            tr!("wan.settings_help"),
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
        ))
    }

    fn hunyuan_paths_panel(&self, cx: &Context<Self>) -> Div {
        match self.settings.hunyuan.backend {
            crate::model::HunyuanBackend::OfficialMlx => settings_section(
                cx,
                IconName::Film,
                tr!("family.hunyuan_video"),
                tr!("hunyuan.settings_help"),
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
            )),
            crate::model::HunyuanBackend::PocketAiQ8 => settings_section(
                cx,
                IconName::Film,
                tr!("family.hunyuan_video"),
                tr!("hunyuan.pocketai_paths_help"),
            )
            .child(self.settings_path_row(
                Slot::HunyuanPocketAiModel,
                IconName::HardDrive,
                tr!("hunyuan.pocketai_dir_label"),
                &self.settings.hunyuan.pocketai_model,
                cx,
            )),
        }
    }

    fn settings_path_row(
        &self,
        slot: Slot,
        icon: IconName,
        title: &'static str,
        path: &Path,
        cx: &Context<Self>,
    ) -> Div {
        let theme = cx.theme();
        let value = shown(Some(path));
        div()
            .flex()
            .items_center()
            .gap(px(10.))
            .px(px(14.))
            .py(px(10.))
            .border_b_1()
            .border_color(theme.border)
            .child(
                div()
                    .size(px(28.))
                    .rounded(px(5.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .flex_shrink_0()
                    .bg(theme.muted)
                    .child(glyph(icon, 14., theme.muted_foreground)),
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
                            .text_size(px(11.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.foreground)
                            .child(title),
                    )
                    .child(
                        div()
                            .text_size(px(10.))
                            .text_color(theme.muted_foreground)
                            .truncate()
                            .child(value),
                    ),
            )
            .child(btn(
                format!("settings-pick-{slot:?}"),
                tr!("state.choose"),
                false,
                cx,
                move |u, w, cx| u.choose(slot, w, cx),
            ))
    }

    fn settings_reuse_row(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        div()
            .flex()
            .items_center()
            .gap(px(10.))
            .px(px(14.))
            .py(px(11.))
            .child(
                div()
                    .size(px(28.))
                    .rounded(px(5.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .flex_shrink_0()
                    .bg(theme.muted)
                    .child(glyph(IconName::Sparkles, 14., theme.muted_foreground)),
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
                            .text_size(px(11.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.foreground)
                            .child(tr!("studio.model_reuse")),
                    )
                    .child(
                        div()
                            .text_size(px(10.))
                            .line_clamp(2)
                            .text_color(theme.muted_foreground)
                            .child(tr!("studio.model_reuse_help")),
                    ),
            )
            .child(btn(
                "reuse-model",
                if self.settings.reuse_model {
                    tr!("ui.on")
                } else {
                    tr!("ui.off")
                },
                self.settings.reuse_model,
                cx,
                |u, _, cx| {
                    u.settings.reuse_model = !u.settings.reuse_model;
                    u.persist_settings(cx);
                    cx.notify();
                },
            ))
    }

    fn settings_mirror_row(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        div()
            .flex()
            .items_center()
            .gap(px(10.))
            .px(px(14.))
            .py(px(11.))
            .border_t_1()
            .border_color(theme.border)
            .child(
                div()
                    .size(px(28.))
                    .rounded(px(5.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .flex_shrink_0()
                    .bg(theme.muted)
                    .child(glyph(IconName::Download, 14., theme.muted_foreground)),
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
                            .text_size(px(11.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.foreground)
                            .child(tr!("studio.download_mirror")),
                    )
                    .child(
                        div()
                            .text_size(px(10.))
                            .line_clamp(2)
                            .text_color(theme.muted_foreground)
                            .child(tr!("studio.download_mirror_help")),
                    ),
            )
            .child(btn(
                "download-mirror",
                if self.settings.hf_mirror {
                    tr!("ui.on")
                } else {
                    tr!("ui.off")
                },
                self.settings.hf_mirror,
                cx,
                |u, _, cx| {
                    u.settings.hf_mirror = !u.settings.hf_mirror;
                    u.models.downloads.set_mirror(u.settings.hf_mirror);
                    u.persist_settings(cx);
                    cx.notify();
                },
            ))
    }
}
