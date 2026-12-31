use super::*;

impl Studio {
    pub(super) fn setup_hunyuan_page(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let backend = self.settings.hunyuan.backend;
        let snapshot = &self.models.snapshot.view;
        let ready = snapshot.hunyuan_ready;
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
                        ready,
                        if ready {
                            tr!("studio.local")
                        } else {
                            tr!("ui.check_models")
                        },
                        cx,
                    )),
            )
            .child(self.hunyuan_backend_panel(cx))
            .child(self.hunyuan_summary(cx))
            .child(
                div()
                    .text_size(px(10.))
                    .text_color(theme.muted_foreground)
                    .child(format!("{} · {}", tr!("hunyuan.hint"), backend.name())),
            );
        if backend == crate::model::HunyuanBackend::OfficialMlx {
            if let Some((model, count)) = &snapshot.hunyuan {
                page = page.child(self.external_model_panel(
                    ModelFamily::HunyuanVideo15,
                    model,
                    *count,
                    cx,
                ));
            }
        } else {
            page = page.child(self.pocketai_setup_panel(cx));
        }
        page
    }

    fn hunyuan_backend_panel(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let backend = self.settings.hunyuan.backend;
        let backend_description = match backend {
            crate::model::HunyuanBackend::OfficialMlx => tr!("hunyuan.backend_official_desc"),
            crate::model::HunyuanBackend::PocketAiQ8 => tr!("hunyuan.backend_pocketai_desc"),
        };
        settings_section(
            cx,
            IconName::Layers,
            tr!("hunyuan.backend_label"),
            tr!("hunyuan.backend_help"),
        )
        .child(
            div()
                .p(px(12.))
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(
                    row()
                        .items_center()
                        .gap(px(8.))
                        .child(btn(
                            "hunyuan-backend-official",
                            tr!("hunyuan.backend_official"),
                            backend == crate::model::HunyuanBackend::OfficialMlx,
                            cx,
                            |u, _, cx| {
                                u.set_hunyuan_backend(
                                    crate::model::HunyuanBackend::OfficialMlx,
                                    cx,
                                );
                            },
                        ))
                        .child(btn(
                            "hunyuan-backend-pocketai",
                            tr!("hunyuan.backend_pocketai"),
                            backend == crate::model::HunyuanBackend::PocketAiQ8,
                            cx,
                            |u, _, cx| {
                                u.set_hunyuan_backend(crate::model::HunyuanBackend::PocketAiQ8, cx);
                            },
                        )),
                )
                .child(
                    div()
                        .text_size(px(10.))
                        .text_color(theme.muted_foreground)
                        .child(backend_description),
                ),
        )
    }

    fn hunyuan_summary(&self, cx: &Context<Self>) -> Div {
        let snapshot = &self.models.snapshot.view;
        let summary = div().flex().gap(px(12.));
        if self.settings.hunyuan.backend == crate::model::HunyuanBackend::OfficialMlx {
            summary
                .child(path_summary_card(
                    cx,
                    IconName::Cpu,
                    tr!("hunyuan.engine_label"),
                    snapshot.hunyuan_engine,
                    tr!("settings.engine_missing"),
                    &self.settings.hunyuan.engine,
                ))
                .child(path_summary_card(
                    cx,
                    IconName::FolderOpen,
                    tr!("hunyuan.runner_label"),
                    snapshot.hunyuan_runner,
                    tr!("ui.missing"),
                    &self.settings.hunyuan.runner,
                ))
                .child(path_summary_card(
                    cx,
                    IconName::HardDrive,
                    tr!("hunyuan.model_label"),
                    snapshot.hunyuan_model,
                    tr!("ui.missing"),
                    &self.settings.hunyuan.model,
                ))
        } else {
            let exe = crate::hunyuan::pocketai_executable(&self.settings.hunyuan.pocketai_model);
            summary
                .child(path_summary_card(
                    cx,
                    IconName::Cpu,
                    tr!("hunyuan.pocketai_engine_label"),
                    snapshot.hunyuan_engine,
                    tr!("settings.engine_missing"),
                    &exe,
                ))
                .child(path_summary_card(
                    cx,
                    IconName::FolderOpen,
                    tr!("hunyuan.pocketai_dir_label"),
                    snapshot.hunyuan_model,
                    tr!("ui.missing"),
                    &self.settings.hunyuan.pocketai_model,
                ))
        }
    }

    fn pocketai_setup_panel(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let mono = theme.mono_font_family.clone();
        let repo = crate::hunyuan::POCKETAI_REPO;
        let revision = crate::hunyuan::POCKETAI_REVISION;
        let commands = [
            "hf auth login".to_owned(),
            format!("hf download {repo} --revision {revision} --local-dir <dir>"),
            "cd <dir> && python3.11 -m venv .venv && .venv/bin/pip install .".to_owned(),
        ];
        let mut body = div().p(px(12.)).flex().flex_col().gap(px(7.));
        for command in commands {
            body = body.child(
                div()
                    .w_full()
                    .px(px(8.))
                    .py(px(5.))
                    .rounded(px(4.))
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.background)
                    .font_family(mono.clone())
                    .text_size(px(9.5))
                    .text_color(theme.foreground)
                    .child(command),
            );
        }
        body = body
            .child(
                div()
                    .text_size(px(10.))
                    .text_color(theme.muted_foreground)
                    .child(tr!("hunyuan.pocketai_install_note")),
            )
            .child(
                row()
                    .flex_wrap()
                    .gap(px(8.))
                    .child(btn(
                        "choose-pocketai-model",
                        tr!("state.choose"),
                        false,
                        cx,
                        |u, w, cx| u.choose(Slot::HunyuanPocketAiModel, w, cx),
                    ))
                    .child(btn(
                        "open-pocketai-model",
                        tr!("hunyuan.pocketai_open_model"),
                        false,
                        cx,
                        |_, _, _| {
                            let url =
                                format!("https://huggingface.co/{}", crate::hunyuan::POCKETAI_REPO);
                            if let Ok(mut child) =
                                std::process::Command::new("/usr/bin/open").arg(url).spawn()
                            {
                                std::thread::spawn(move || {
                                    let _ = child.wait();
                                });
                            }
                        },
                    )),
            );
        settings_section(
            cx,
            IconName::Download,
            tr!("hunyuan.pocketai_install_title"),
            tr!("hunyuan.pocketai_install_desc"),
        )
        .child(body)
    }
}
