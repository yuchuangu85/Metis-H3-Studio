use super::*;
use gpui_kit::{assets::IconName, component::ActiveTheme, prelude::FluentBuilder};

impl Studio {
    pub(super) fn download_lora(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(model) = crate::download::lora_models()
            .into_iter()
            .find(|model| model.id == id)
        else {
            return;
        };
        match crate::download::plan_entries(&self.settings.models, &model.files) {
            Ok(v) if v.is_empty() => self.notify_notice(tr!("ui.download_ready")),
            Ok(v) => {
                self.models.download_review = None;
                match self.models.downloads.start(self.settings.models.clone(), v) {
                    Ok(()) => {
                        if self.form.supports_lora() {
                            self.form.lora = model
                                .files
                                .first()
                                .map(|file| self.settings.models.join(&file.path));
                            self.form.lora_enabled = false;
                        }
                    }
                    Err(e) => self.notify_error(e),
                }
            }
            Err(e) => self.notify_error(e),
        }
        cx.notify()
    }
    /// Display-only pack hint; never spawns a checksum process during render.
    pub(super) fn active_ltx_pack(&self) -> Option<crate::download::LtxModel> {
        crate::download::resolve_ltx_pack(&self.settings.models, &self.settings.ltx.model, false)
    }
    pub(super) fn download_ltx_file(&mut self, name: &str, cx: &mut Context<Self>) {
        let Some(pack) = crate::download::resolve_ltx_pack(
            &self.settings.models,
            &self.settings.ltx.model,
            true,
        ) else {
            self.notify_error(tr!("ltx.pack_unknown"));
            return;
        };
        let Some(mut entry) = pack
            .files
            .iter()
            .find(|file| file.path == format!("ltx/{}/{name}", pack.id))
            .cloned()
        else {
            return;
        };
        let default_pack_dir = self.settings.models.join("ltx").join(&pack.id);
        let custom_dir = !self.settings.ltx.model.as_os_str().is_empty()
            && self.settings.ltx.model.is_absolute()
            && self.settings.ltx.model != default_pack_dir;
        let root = if custom_dir {
            entry.path = name.to_owned();
            self.settings.ltx.model.clone()
        } else {
            self.settings.models.clone()
        };
        match crate::download::plan_entries(&root, &[entry]) {
            Ok(v) if v.is_empty() => self.notify_notice(tr!("ui.download_ready")),
            Ok(v) => {
                self.models.download_review = None;
                match self.models.downloads.start(root, v) {
                    Ok(()) => {
                        if !custom_dir && self.settings.ltx.model.as_os_str().is_empty() {
                            self.apply_ltx_model_path(&pack, default_pack_dir, cx);
                        }
                    }
                    Err(e) => self.notify_error(e),
                }
            }
            Err(e) => self.notify_error(e),
        }
        cx.notify();
    }
    pub(super) fn download_ltx_model(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(model) = crate::download::ltx_models()
            .into_iter()
            .find(|model| model.id == id)
        else {
            return;
        };
        let target_dir = self.settings.models.join("ltx").join(&model.id);
        match crate::download::plan_ltx_model(&self.settings.models, &model) {
            Ok(v) if v.is_empty() => {
                self.apply_ltx_model_path(&model, target_dir, cx);
                self.notify_notice(tr!("ui.download_ready"));
            }
            Ok(v) => {
                self.models.download_review = None;
                self.models.pending_ltx_import = Some((model.clone(), target_dir));
                if let Err(e) = self.models.downloads.start(self.settings.models.clone(), v) {
                    self.models.pending_ltx_import = None;
                    self.notify_error(e);
                }
            }
            Err(e) => self.notify_error(e),
        }
        cx.notify();
    }
    pub(super) fn use_ltx_model(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(model) = crate::download::ltx_models()
            .into_iter()
            .find(|model| model.id == id)
        else {
            return;
        };
        let target_dir = self.settings.models.join("ltx").join(&model.id);
        self.apply_ltx_model_path(&model, target_dir, cx);
        cx.notify();
    }
    fn apply_ltx_model_path(
        &mut self,
        model: &crate::download::LtxModel,
        dir: PathBuf,
        cx: &mut Context<Self>,
    ) {
        match model.kind {
            crate::download::LtxModelKind::Pack => self.settings.ltx.model = dir,
            crate::download::LtxModelKind::TextEncoder => self.settings.ltx.text_encoder = dir,
        }
        self.persist_settings(cx);
    }
    pub(super) fn download_model(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(model) = crate::download::mlx_models()
            .into_iter()
            .find(|model| model.id == id)
        else {
            return;
        };
        let mode = model.mode;
        match crate::download::plan_model(&self.settings.models, &model) {
            Ok(v) if v.is_empty() => {
                self.notify_notice(tr!("ui.download_ready"));
                if self.form.mode == mode || self.form.workflow.post_upscale == Some(mode) {
                    self.form.workflow.weights =
                        Some(self.settings.models.join("mlx").join(&model.id));
                }
            }
            Ok(v) => {
                self.models.download_review = None;
                self.models.pending_mlx_import = Some((
                    model.clone(),
                    self.settings.models.join("mlx").join(&model.id),
                ));
                if let Err(e) = self.models.downloads.start(self.settings.models.clone(), v) {
                    self.models.pending_mlx_import = None;
                    self.notify_error(e);
                } else if self.form.mode == mode || self.form.workflow.post_upscale == Some(mode) {
                    self.form.workflow.weights =
                        Some(self.settings.models.join("mlx").join(&model.id));
                }
            }
            Err(e) => self.notify_error(e),
        }
        cx.notify()
    }
    pub(in crate::ui::view) fn download_weight(&mut self, path: &str, cx: &mut Context<Self>) {
        match crate::download::plan_path(&self.settings.models, path) {
            Ok(v) if v.is_empty() => self.notify_notice(tr!("ui.download_ready")),
            Ok(v) => {
                self.models.download_review = None;
                if let Err(e) = self.models.downloads.start(self.settings.models.clone(), v) {
                    self.notify_error(e);
                }
            }
            Err(e) => self.notify_error(e),
        }
        cx.notify()
    }
    pub(in crate::ui::view) fn review_download(&mut self, cx: &mut Context<Self>) {
        match crate::download::plan(
            &self.settings.models,
            &Request {
                mode: self.form.mode,
                fast: self.form.fast,
                advanced: self.form.workflow.clone(),
                references: self.form.refs.clone(),
                ..Default::default()
            },
        ) {
            Ok(v) if v.is_empty() => self.notify_notice(tr!("ui.download_ready")),
            Ok(v) => {
                self.models.download_review = Some((self.settings.models.clone(), v));
            }
            Err(e) => self.notify_error(e),
        }
        cx.notify()
    }
    pub(super) fn download_panel(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let state = self.models.downloads.snapshot();
        let active = state.active;
        let paused = state.paused;
        let msg = state.text;
        let mut body = div().px(px(14.)).py(px(12.)).flex().flex_col().gap(px(9.));
        if active {
            body = body.child(
                row()
                    .flex_wrap()
                    .child(btn(
                        "pause-download",
                        tr!("ui.pause_download"),
                        false,
                        cx,
                        |u, _, cx| {
                            u.models.downloads.pause();
                            cx.notify()
                        },
                    ))
                    .child(btn(
                        "cancel-download",
                        tr!("common.cancel"),
                        false,
                        cx,
                        |u, _, cx| {
                            u.models.downloads.cancel();
                            cx.notify()
                        },
                    )),
            );
        } else if paused {
            body = body.child(
                row()
                    .flex_wrap()
                    .child(btn(
                        "resume-download",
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
                        "cancel-download",
                        tr!("common.cancel"),
                        false,
                        cx,
                        |u, _, cx| {
                            u.models.downloads.cancel();
                            cx.notify()
                        },
                    )),
            );
        } else if let Some((root, items)) = &self.models.download_review {
            let root = root.clone();
            let items = items.clone();
            let size = items.iter().map(|e| e.bytes).sum::<u64>();
            body = body.child(label(
                cx,
                tr!(
                    "ui.download_review",
                    root.display(),
                    items.len(),
                    format!("{:.2}", size as f64 / 1e9)
                ),
            ));
            let mut preview = div()
                .rounded(px(6.))
                .border_1()
                .border_color(theme.border)
                .bg(theme.background)
                .p(px(8.))
                .flex()
                .flex_col()
                .gap(px(3.));
            for e in &items {
                preview = preview.child(label(cx, e.path.clone()));
            }
            body = body.child(preview);
            let has_viggle = items
                .iter()
                .any(|e| e.path == backend::VIGGLE || e.path == backend::VIGGLE_EDIT);
            body = body.child(
                row()
                    .flex_wrap()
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
                            u.models.download_review = None;
                            if let Err(e) = u.models.downloads.start(root.clone(), items.clone()) {
                                u.notify_error(e);
                            }
                            cx.notify()
                        },
                    ))
                    .child(btn(
                        "skip-download",
                        tr!("ui.back"),
                        false,
                        cx,
                        |u, _, cx| {
                            u.models.download_review = None;
                            cx.notify()
                        },
                    )),
            );
        }
        let profile = match self.form.mode {
            Mode::TextVideo | Mode::FirstLast | Mode::LongClip if self.form.fast => Some("fasth3"),
            Mode::TextVideo if !self.form.fast => Some("h3"),
            Mode::ViggleSwap if self.form.workflow.viggle_edit => Some("edit"),
            Mode::ViggleSwap => Some("swap"),
            _ => None,
        };
        if !active
            && !paused
            && !self.models.verifying_weights
            && let Some(profile) = profile
        {
            body = body.child(btn(
                "verify-production",
                tr!("ui.verify_weights", @profile = profile),
                false,
                cx,
                move |u, _, cx| u.verify_weights(profile, cx),
            ));
        }
        if self.models.verifying_weights
            && let Some(profile) = profile
        {
            body = body.child(label(
                cx,
                tr!(
                    "state.verifying",
                    @profile = profile,
                    self.settings.models.display()
                ),
            ));
        } else if let Some(result) = &self.models.verify_result {
            body = body.child(label(cx, result.clone()));
        }
        if !msg.is_empty() {
            body = body.child(label(cx, msg))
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
                        IconName::Download,
                        tr!("ui.download_status"),
                        tr!("ui.download_status_help"),
                    )),
            )
            .child(body)
    }
}
