use super::*;

impl Studio {
    pub(in crate::ui) fn notify_notice(&mut self, message: impl Into<String>) {
        self.notifications.push(NotificationKind::Notice, message);
    }

    pub(in crate::ui) fn notify_warning(&mut self, message: impl Into<String>) {
        self.notifications.push(NotificationKind::Warning, message);
    }

    pub(in crate::ui) fn notify_error(&mut self, message: impl Into<String>) {
        self.notifications.push(NotificationKind::Error, message);
    }

    pub(super) fn download_actions_for(&self, request: &Request) -> Vec<NotificationDownload> {
        let mut downloads = Vec::new();
        if request.family == ModelFamily::H3
            && let Ok(entries) = crate::download::plan(&self.settings.models, request)
            && !entries.is_empty()
        {
            downloads.push(NotificationDownload {
                label: tr!("ui.download_missing_weights").to_owned(),
                entries,
            });
        }
        let upscale_mode = if request.mode.upscale() {
            Some(request.mode)
        } else {
            request.advanced.post_upscale
        };
        if let Some(mode) = upscale_mode {
            for model in crate::download::mlx_models() {
                if model.mode != mode {
                    continue;
                }
                if let Ok(entries) = crate::download::plan_model(&self.settings.models, &model)
                    && !entries.is_empty()
                {
                    downloads.push(NotificationDownload {
                        label: format!("{} {}", tr!("ui.download"), model.name),
                        entries,
                    });
                }
            }
        }
        downloads
    }

    pub(in crate::ui) fn notify_error_with_downloads(
        &mut self,
        message: impl Into<String>,
        downloads: Vec<NotificationDownload>,
    ) {
        if downloads.is_empty() {
            self.notify_error(message);
        } else {
            self.notifications
                .push_with_downloads(NotificationKind::Error, message, downloads);
        }
    }

    pub(in crate::ui) fn start_missing_download(
        &mut self,
        entries: Vec<crate::download::Entry>,
        cx: &mut Context<Self>,
    ) {
        self.notifications.close();
        self.models.download_review = None;
        let root = self.settings.models.clone();
        let mlx_model = crate::download::mlx_model_for_entries(&entries);
        let ltx_model = crate::download::ltx_model_for_entries(&entries);
        self.workspace.setup_section = if mlx_model.is_some() {
            SetupSection::Upscale
        } else if ltx_model.is_some() {
            SetupSection::LtxVideo
        } else {
            SetupSection::MiniMaxH3
        };
        self.open_aux(Page::Setup, cx);
        self.models.pending_mlx_import =
            mlx_model.map(|model| (model.clone(), root.join("mlx").join(model.id)));
        self.models.pending_ltx_import =
            ltx_model.map(|model| (model.clone(), root.join("ltx").join(model.id)));
        if let Err(e) = self.models.downloads.start(root, entries) {
            self.models.pending_mlx_import = None;
            self.models.pending_ltx_import = None;
            self.notify_error(e);
        }
        cx.notify();
    }
}
