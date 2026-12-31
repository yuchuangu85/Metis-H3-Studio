use super::*;

impl Studio {
    pub(in crate::ui) fn set_language(&mut self, id: &str, w: &mut Window, cx: &mut Context<Self>) {
        if crate::i18n::current() == id {
            return;
        }
        match crate::i18n::set(id, &self.state_dir) {
            Ok(()) => {
                self.form.prompt.update(cx, |state, cx| {
                    state.set_placeholder(tr!("common.prompt_placeholder"), w, cx);
                });
                self.refresh_select_labels(w, cx);
                w.refresh();
            }
            Err(e) => self.notify_error(tr!("locale.save_error", @e = e)),
        }
        cx.notify();
    }

    pub(in crate::ui) fn set_appearance(
        &mut self,
        mode: Appearance,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match mode.save(&self.state_dir) {
            Ok(()) => {
                self.workspace.appearance = mode;
                mode.apply(w, cx);
            }
            Err(e) => self.notify_error(tr!("state.appearance_error", @e = e)),
        }
        cx.notify();
    }

    pub(in crate::ui) fn verify_weights(&mut self, profile: &'static str, cx: &mut Context<Self>) {
        if self.models.verifying_weights {
            return;
        }
        self.models.verifying_weights = true;
        self.models.verify_result = None;
        let root = self.settings.models.clone();
        self.notify_notice(tr!("state.verifying", @profile = profile, root.display()));
        let job = cx
            .background_executor()
            .spawn(async move { (crate::production::summary(profile, &root), root) });
        cx.spawn(async move |this, cx| {
            let (result, checked_root) = job.await;
            let _ = this.update(cx, |u, cx| {
                u.models.verifying_weights = false;
                // Refresh the checklist even on failed verification (a file may
                // have disappeared). Never label another directory with this result.
                u.models.refresh_patch = true;
                if u.settings.models != checked_root {
                    cx.notify();
                    return;
                }
                match result {
                    Ok(message) => {
                        u.models.verify_result = Some(message.clone());
                        u.notify_notice(message);
                    }
                    Err(error) => {
                        u.models.verify_result = Some(error.clone());
                        u.notify_error(error);
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify()
    }

    pub(in crate::ui) fn set_hunyuan_backend(
        &mut self,
        backend: crate::model::HunyuanBackend,
        cx: &mut Context<Self>,
    ) {
        if self.settings.hunyuan.backend == backend {
            return;
        }
        self.settings.hunyuan.backend = backend;
        self.persist_settings(cx);
        cx.notify();
    }

    /// Persist settings without blocking the UI thread on fsync.
    pub(in crate::ui) fn persist_settings(&mut self, cx: &mut Context<Self>) {
        // Invalidate the status bar once per settings change, not once per video frame.
        self.models.refresh_patch = true;
        if !self.settings_writes.stage(self.settings.clone()) {
            return;
        }
        let dir = self.state_dir.clone();
        let writes = self.settings_writes.clone();
        let job = cx
            .background_executor()
            .spawn(async move { writes.flush(&dir) });
        cx.spawn(async move |this, cx| {
            let Some(result) = job.await else { return };
            let _ = this.update(cx, |u, cx| {
                match result {
                    Ok(()) => u.notify_notice(tr!("state.config_saved")),
                    Err(e) => u.notify_error(e),
                }
                cx.notify();
            });
        })
        .detach();
    }
}

impl Drop for Studio {
    fn drop(&mut self) {
        // Keep queue.lock until the last requested settings change is durable.
        if let Some(Err(error)) = self.settings_writes.flush(&self.state_dir) {
            eprintln!("Metis H3 Studio: {error}");
        }
    }
}
