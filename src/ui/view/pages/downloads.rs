use super::*;

#[derive(Clone)]
pub(super) enum ModelDeleteTarget {
    Weight {
        path: &'static str,
        name: String,
        required: bool,
    },
    Pih3Dwd {
        name: String,
        required: bool,
    },
    LtxModel {
        id: String,
        name: String,
        kind: crate::download::LtxModelKind,
    },
    LtxFile {
        name: String,
    },
    MlxModel {
        id: String,
        name: String,
    },
    Lora {
        id: String,
        name: String,
    },
    WanModel {
        name: String,
    },
    HunyuanModel {
        name: String,
    },
}

impl ModelDeleteTarget {
    fn required(&self) -> bool {
        match self {
            Self::Weight { required, .. } | Self::Pih3Dwd { required, .. } => *required,
            Self::LtxModel { kind, .. } => *kind == crate::download::LtxModelKind::Pack,
            Self::LtxFile { .. } | Self::WanModel { .. } | Self::HunyuanModel { .. } => true,
            Self::MlxModel { .. } | Self::Lora { .. } => false,
        }
    }

    fn display_name(&self) -> &str {
        match self {
            Self::Weight { name, .. }
            | Self::Pih3Dwd { name, .. }
            | Self::LtxModel { name, .. }
            | Self::LtxFile { name }
            | Self::MlxModel { name, .. }
            | Self::Lora { name, .. }
            | Self::WanModel { name }
            | Self::HunyuanModel { name } => name,
        }
    }
}

struct ModelDeletePlan {
    root: PathBuf,
    relative: Vec<String>,
    absolute: Vec<PathBuf>,
}

impl ModelDeletePlan {
    fn execute(self) -> Result<(), String> {
        for relative in &self.relative {
            crate::download::remove_model_entry(&self.root, relative)?;
        }
        for path in &self.absolute {
            crate::download::remove_path(path)?;
        }
        Ok(())
    }
}

impl Studio {
    pub(super) fn confirm_model_delete(
        &mut self,
        target: ModelDeleteTarget,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.models.deleting_model {
            return;
        }
        let name = target.display_name().to_owned();
        let (title, detail) = if target.required() {
            (
                tr!("models.delete_required_title").to_string(),
                tr!("models.delete_required_detail", @name = name.clone()),
            )
        } else {
            (
                tr!("models.delete_optional_title").to_string(),
                tr!("models.delete_optional_detail", @name = name.clone()),
            )
        };
        let mut relatives = Vec::new();
        let mut absolute = Vec::new();
        match &target {
            ModelDeleteTarget::Weight { path, .. } => relatives.push((*path).to_owned()),
            ModelDeleteTarget::Pih3Dwd { .. } => relatives.push(backend::PIH3_DWD.to_owned()),
            ModelDeleteTarget::WanModel { .. } => relatives.push("wan22".to_owned()),
            ModelDeleteTarget::HunyuanModel { .. } => relatives.push("hunyuan".to_owned()),
            ModelDeleteTarget::LtxModel { id, .. } => relatives.push(format!("ltx/{id}")),
            ModelDeleteTarget::LtxFile { name: file } => {
                if !crate::ltx::REQUIRED_WEIGHTS.contains(&file.as_str())
                    || !self.settings.ltx.model.is_absolute()
                {
                    self.notify_error(tr!(
                        "models.delete_error",
                        @name = name,
                        @e = tr!("download.01")
                    ));
                    cx.notify();
                    return;
                }
                absolute.push(self.settings.ltx.model.join(file));
            }
            ModelDeleteTarget::MlxModel { id, .. } => relatives.push(format!("mlx/{id}")),
            ModelDeleteTarget::Lora { id, .. } => {
                let files: Vec<String> = crate::download::lora_models()
                    .into_iter()
                    .filter(|model| model.id == *id)
                    .flat_map(|model| model.files.into_iter().map(|file| file.path))
                    .collect();
                if files.is_empty() {
                    self.notify_error(tr!(
                        "models.delete_error",
                        @name = name,
                        @e = tr!("download.02", @name = id)
                    ));
                    cx.notify();
                    return;
                }
                relatives.extend(files);
            }
        }
        if relatives.is_empty() && absolute.is_empty() {
            return;
        }
        self.models.deleting_model = true;
        let choice = w.prompt(
            PromptLevel::Warning,
            &title,
            Some(&detail),
            &[
                PromptButton::cancel(tr!("common.cancel")),
                PromptButton::new(tr!("ui.delete_work")),
            ],
            cx,
        );
        let plan = ModelDeletePlan {
            root: self.settings.models.clone(),
            relative: relatives,
            absolute,
        };
        let target_for_update = target;
        cx.spawn(async move |this, cx| {
            let result = if choice.await == Ok(1) {
                Some(
                    cx.background_executor()
                        .spawn(async move { plan.execute() })
                        .await,
                )
            } else {
                None
            };
            let _ = this.update(cx, move |u, cx| {
                u.models.deleting_model = false;
                if let Some(result) = result {
                    u.models.refresh_patch = true;
                    match result {
                        Ok(()) => {
                            u.after_model_deleted(&target_for_update, cx);
                            u.notify_notice(tr!("models.deleted", @name = name));
                        }
                        Err(e) => {
                            u.notify_error(tr!("models.delete_error", @name = name, @e = e));
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn after_model_deleted(&mut self, target: &ModelDeleteTarget, cx: &mut Context<Self>) {
        match target {
            ModelDeleteTarget::Weight { .. }
            | ModelDeleteTarget::Pih3Dwd { .. }
            | ModelDeleteTarget::LtxFile { .. } => {}
            ModelDeleteTarget::WanModel { .. } => {
                let dir = self.settings.models.join("wan22");
                if self.settings.wan.model == dir {
                    self.settings.wan.model = PathBuf::new();
                    self.persist_settings(cx);
                }
            }
            ModelDeleteTarget::HunyuanModel { .. } => {
                let dir = self.settings.models.join("hunyuan");
                if self.settings.hunyuan.model == dir {
                    self.settings.hunyuan.model = PathBuf::new();
                    self.persist_settings(cx);
                }
            }
            ModelDeleteTarget::LtxModel { id, kind, .. } => {
                let dir = self.settings.models.join("ltx").join(id);
                let mut changed = false;
                match kind {
                    crate::download::LtxModelKind::Pack if self.settings.ltx.model == dir => {
                        self.settings.ltx.model = PathBuf::new();
                        changed = true;
                    }
                    crate::download::LtxModelKind::TextEncoder
                        if self.settings.ltx.text_encoder == dir =>
                    {
                        self.settings.ltx.text_encoder = PathBuf::new();
                        changed = true;
                    }
                    _ => {}
                }
                if changed {
                    self.persist_settings(cx);
                }
            }
            ModelDeleteTarget::MlxModel { id, .. } => {
                let dir = self.settings.models.join("mlx").join(id);
                if self.form.workflow.weights.as_deref() == Some(dir.as_path()) {
                    (self.form.workflow.weights, self.form.detected_seed_fp16) = (None, None);
                }
            }
            ModelDeleteTarget::Lora { id, .. } => {
                let removed: Vec<PathBuf> = crate::download::lora_models()
                    .into_iter()
                    .filter(|model| model.id == *id)
                    .flat_map(|model| {
                        model
                            .files
                            .into_iter()
                            .map(|file| self.settings.models.join(file.path))
                    })
                    .collect();
                if let Some(current) = &self.form.lora
                    && removed.contains(current)
                {
                    self.form.lora = None;
                    self.form.lora_enabled = false;
                }
            }
        }
    }
}

impl Studio {
    fn notify_download_ready(&mut self) {
        // The live plan may have found files installed outside Studio since the last scan.
        self.models.refresh_patch = true;
        self.notify_notice(tr!("ui.download_ready"));
    }

    /// Download the pinned Wan or HunyuanVideo pack into its fixed model directory.
    pub(super) fn download_external_model(
        &mut self,
        family: crate::model::ModelFamily,
        cx: &mut Context<Self>,
    ) {
        let (models, root, dir_name) = match family {
            crate::model::ModelFamily::Wan22 => (
                crate::download::wan_models(),
                self.settings.models.clone(),
                "wan22",
            ),
            crate::model::ModelFamily::HunyuanVideo15 => (
                crate::download::hunyuan_models(),
                self.settings.models.clone(),
                "hunyuan",
            ),
            _ => return,
        };
        let Some(model) = models.into_iter().next() else {
            return;
        };
        let target = root.join(dir_name);
        match crate::download::plan_ltx_model(&self.settings.models, &model) {
            Ok(v) if v.is_empty() => {
                self.apply_external_model_path(family, target.clone(), cx);
                self.notify_download_ready();
            }
            Ok(v) => {
                self.models.download_review = None;
                match self.models.downloads.start(self.settings.models.clone(), v) {
                    Ok(()) => self.apply_external_model_path(family, target, cx),
                    Err(e) => self.notify_error(e),
                }
            }
            Err(e) => self.notify_error(e),
        }
        cx.notify();
    }

    pub(super) fn apply_external_model_path(
        &mut self,
        family: crate::model::ModelFamily,
        dir: PathBuf,
        cx: &mut Context<Self>,
    ) {
        match family {
            crate::model::ModelFamily::Wan22 => self.settings.wan.model = dir,
            crate::model::ModelFamily::HunyuanVideo15 => self.settings.hunyuan.model = dir,
            _ => return,
        }
        self.persist_settings(cx);
    }

    pub(super) fn download_lora(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(model) = crate::download::lora_models()
            .into_iter()
            .find(|model| model.id == id)
        else {
            return;
        };
        match crate::download::plan_entries(&self.settings.models, &model.files) {
            Ok(v) if v.is_empty() => self.notify_download_ready(),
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
            Ok(v) if v.is_empty() => self.notify_download_ready(),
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
                self.notify_download_ready();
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
                self.notify_download_ready();
                if self.form.mode == mode || self.form.workflow.post_upscale == Some(mode) {
                    self.form.workflow.weights =
                        Some(self.settings.models.join("mlx").join(&model.id));
                    self.probe_seedvr2_weights(cx);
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
            Ok(v) if v.is_empty() => self.notify_download_ready(),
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
        match crate::download::plan(&self.settings.models, &self.model_requirements()) {
            Ok(v) if v.is_empty() => self.notify_download_ready(),
            Ok(v) => {
                self.models.download_review = Some((self.settings.models.clone(), v));
            }
            Err(e) => self.notify_error(e),
        }
        cx.notify()
    }
}
