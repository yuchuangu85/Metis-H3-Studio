use super::components::*;
use super::*;
use gpui_kit::{assets::IconName, component::ActiveTheme, prelude::FluentBuilder};

impl Studio {
    pub(super) fn choose_row(
        &self,
        slot: Slot,
        name: &'static str,
        p: Option<&Path>,
        cx: &Context<Self>,
    ) -> Div {
        let val = shown(p);
        row()
            .child(btn(
                format!("pick-{slot:?}"),
                name,
                false,
                cx,
                move |u, _, cx| u.choose(slot, cx),
            ))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(10.5))
                    .text_color(cx.theme().muted_foreground)
                    .truncate()
                    .child(val),
            )
    }
    pub(super) fn preferences(&self, cx: &Context<Self>) -> Div {
        let modes = row().flex_wrap().children(
            [
                (Appearance::Dark, tr!("ui.dark")),
                (Appearance::Light, tr!("ui.light")),
                (Appearance::System, tr!("ui.system_appearance")),
            ]
            .into_iter()
            .map(|(mode, name)| appearance_option(mode, name, self.appearance == mode, cx)),
        );
        col()
            .gap(px(PAGE_GAP))
            .child(
                card(cx)
                    .child(tr!("ui.appearance"))
                    .child(label(cx, tr!("ui.appearance_help")))
                    .child(modes),
            )
            .child({
                let mut languages = row().flex_wrap();
                for (id, name) in crate::i18n::available() {
                    languages = languages.child(btn(
                        format!("locale-{id}"),
                        name,
                        crate::i18n::current() == id,
                        cx,
                        move |u, w, cx| u.set_language(id, w, cx),
                    ));
                }
                card(cx)
                    .child(
                        row()
                            .child(glyph(IconName::Languages, 18., cx.theme().foreground))
                            .child(tr!("locale.settings")),
                    )
                    .child(label(cx, tr!("locale.help")))
                    .child(languages)
            })
    }

    pub(super) fn guide(&self, cx: &Context<Self>) -> Div {
        let sections = super::guide::SECTIONS;
        let mut tabs = row().flex_wrap();
        for (i, section) in sections.iter().enumerate() {
            tabs = tabs.child(btn(
                format!("guide-tab-{i}"),
                tr!(section.title),
                i == self.guide_index,
                cx,
                move |u, _, cx| {
                    u.guide_index = i;
                    cx.notify()
                },
            ));
        }
        let section = &sections[self.guide_index];
        col()
            .gap(px(PAGE_GAP))
            .child(label(cx, tr!("ui.guide_help")))
            .child(tabs)
            .child(
                card(cx)
                    .child(title(tr!(section.title)))
                    .children(section.entries.iter().map(|(name, desc)| {
                        col()
                            .gap_1()
                            .py_2()
                            .border_t_1()
                            .border_color(cx.theme().border)
                            .child(tr!(*name))
                            .child(label(cx, tr!(*desc)))
                    })),
            )
    }
    pub(super) fn setup(&self, cx: &Context<Self>) -> Div {
        let mut inventory = card(cx)
            .child(title(tr!("ui.weights_readiness")))
            .child(label(cx, tr!("ui.inventory_help")));
        for path in [
            backend::FL,
            backend::RF,
            backend::VIGGLE,
            backend::VIGGLE_EDIT,
            backend::IM,
            backend::TE,
            backend::AV,
            backend::VV,
            backend::FV,
            backend::IV,
            backend::FAST,
        ] {
            let size = self
                .settings
                .models
                .join(path)
                .metadata()
                .ok()
                .filter(|m| m.is_file() && m.len() > 0)
                .map(|m| format!("{:.2} GB", m.len() as f64 / 1e9))
                .unwrap_or_else(|| tr!("ui.missing").into());
            inventory = inventory.child(
                row()
                    .justify_between()
                    .child(label(cx, path))
                    .child(label(cx, size)),
            );
        }
        col()
            .gap(px(PAGE_GAP))
            .child(
                card(cx)
                    .child(section_heading(cx, IconName::Cpu, tr!("studio.paths")))
                    .child(self.choose_row(
                        Slot::Engine,
                        tr!("ui.choose_engine"),
                        Some(&self.settings.engine),
                        cx,
                    ))
                    .child(self.choose_row(
                        Slot::Models,
                        tr!("ui.model_dir"),
                        Some(&self.settings.models),
                        cx,
                    ))
                    .child(self.choose_row(
                        Slot::Outputs,
                        tr!("ui.output_dir"),
                        Some(&self.settings.outputs),
                        cx,
                    ))
                    .child(
                        row()
                            .justify_between()
                            .child(label(cx, tr!("studio.model_reuse")))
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
                                    u.notice.clear();
                                    u.persist_settings(cx);
                                    cx.notify();
                                },
                            )),
                    )
                    .child(label(cx, tr!("studio.model_reuse_help"))),
            )
            .when(!self.mode.upscale(), |p| p.child(self.download_panel(cx)))
            .child(inventory)
    }
    pub(super) fn review_download(&mut self, cx: &mut Context<Self>) {
        match crate::download::plan(
            &self.settings.models,
            &Request {
                mode: self.mode,
                fast: self.fast,
                advanced: self.workflow.clone(),
                references: self.refs.clone(),
                ..Default::default()
            },
        ) {
            Ok(v) if v.is_empty() => self.notice = tr!("ui.download_ready").into(),
            Ok(v) => {
                self.notice.clear();
                self.download_review = Some((self.settings.models.clone(), v));
            }
            Err(e) => self.notice = e,
        }
        cx.notify()
    }
    pub(super) fn download_panel(&self, cx: &Context<Self>) -> Div {
        let (active, msg) = self.downloads.snapshot();
        let mut panel = card(cx).child(label(cx, tr!("ui.download_heading")));
        if active {
            panel = panel.child(btn(
                "stop-download",
                tr!("ui.cancel_download"),
                false,
                cx,
                |u, _, cx| {
                    u.downloads.cancel();
                    cx.notify()
                },
            ));
        } else if let Some((root, items)) = &self.download_review {
            let root = root.clone();
            let items = items.clone();
            let size = items.iter().map(|e| e.bytes).sum::<u64>();
            panel = panel.child(label(
                cx,
                tr!(
                    "ui.download_review",
                    root.display(),
                    items.len(),
                    format!("{:.2}", size as f64 / 1e9)
                ),
            ));
            for e in &items {
                panel = panel.child(label(cx, e.path.clone()));
            }
            let has_viggle = items
                .iter()
                .any(|e| e.path == backend::VIGGLE || e.path == backend::VIGGLE_EDIT);
            panel = panel.child(
                row()
                    .when(has_viggle, |r| {
                        r.child(btn(
                            "viggle-license",
                            tr!("ui.viggle_license"),
                            false,
                            cx,
                            |_, _, _| {
                                if let Ok(mut c) = Command::new("/usr/bin/open")
                                    .arg("https://huggingface.co/Viggle/Viggle-Remake")
                                    .spawn()
                                {
                                    std::thread::spawn(move || c.wait());
                                }
                            },
                        ))
                    })
                    .child(btn(
                        "download-license",
                        tr!("ui.model_license"),
                        false,
                        cx,
                        |_, _, _| {
                            if let Ok(mut c) = Command::new("/usr/bin/open")
                                .arg(
                                    "https://huggingface.co/MiniMaxAI/MiniMax-H3/blob/main/LICENSE",
                                )
                                .spawn()
                            {
                                std::thread::spawn(move || c.wait());
                            }
                        },
                    ))
                    .child(primary_btn(
                        "confirm-download",
                        tr!("ui.confirm_download"),
                        cx,
                        move |u, _, cx| {
                            u.download_review = None;
                            u.notice = u
                                .downloads
                                .start(root.clone(), items.clone())
                                .err()
                                .unwrap_or_default();
                            cx.notify()
                        },
                    ))
                    .child(btn(
                        "skip-download",
                        tr!("ui.back"),
                        false,
                        cx,
                        |u, _, cx| {
                            u.download_review = None;
                            cx.notify()
                        },
                    )),
            );
        } else {
            panel = panel.child(btn(
                "plan-download",
                tr!("ui.plan_download", self.mode.name()),
                false,
                cx,
                |u, _, cx| u.review_download(cx),
            ));
        }
        let profile = match self.mode {
            Mode::TextVideo | Mode::FirstLast | Mode::LongClip if self.fast => Some("fasth3"),
            Mode::TextVideo if !self.fast => Some("h3"),
            Mode::ViggleSwap if self.workflow.viggle_edit => Some("edit"),
            Mode::ViggleSwap => Some("swap"),
            _ => None,
        };
        if !active
            && !self.verifying_weights
            && let Some(profile) = profile
        {
            panel = panel.child(btn(
                "verify-production",
                tr!("ui.verify_weights", @profile = profile),
                false,
                cx,
                move |u, _, cx| u.verify_weights(profile, cx),
            ));
        }
        if !msg.is_empty() {
            panel = panel.child(label(cx, msg))
        };
        panel
    }
}
