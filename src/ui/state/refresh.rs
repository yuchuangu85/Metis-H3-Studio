use super::*;
use crate::changes::{GALLERY, JOBS, MODELS, PROGRESS};

impl JobViewState {
    // A tick changes only message text. Keep the snapshot current even if no
    // visible panel consumes it; status and selection changes use a full refresh.
    fn apply_progress(&mut self, page: Page, id: &str, message: String) -> bool {
        if !self.snapshot.update_progress(id, message) {
            return false;
        }
        match page {
            Page::Create | Page::Board => self
                .snapshot
                .preview(self.selected_job.as_deref())
                .is_some_and(|job| job.id == id),
            Page::Jobs => {
                let page = self.snapshot.job_page(self.page_index);
                self.selected_job
                    .as_deref()
                    .and_then(|selected| page.jobs.iter().find(|job| job.id == selected))
                    .or_else(|| page.jobs.first())
                    .is_some_and(|job| job.id == id)
            }
            Page::Library | Page::Preferences | Page::Guide | Page::Setup => false,
        }
    }
}

impl Studio {
    pub(super) fn start_refresh(queue: &Queue, cx: &mut Context<Self>) -> Task<()> {
        let changes = queue.changes();
        let source = queue.clone();
        changes.mark(crate::changes::JOBS);
        cx.spawn(async move |this, cx| {
            let mut initial = true;
            loop {
                let changed = changes.next().await;
                let mut snapshot = None;
                let mut progress = None;
                if changed & (JOBS | GALLERY) != 0 {
                    let queue = source.clone();
                    snapshot = Some(
                        cx.background_executor()
                            .spawn(async move { queue.snapshot() })
                            .await,
                    );
                } else if changed & PROGRESS != 0 {
                    let queue = source.clone();
                    progress = cx
                        .background_executor()
                        .spawn(async move { queue.progress() })
                        .await;
                }
                if this
                    .update(cx, |studio, cx| {
                        let mut redraw = changed & MODELS != 0 && studio.apply_download_change(cx);
                        if let Some(view) = snapshot {
                            studio.apply_snapshot(view, initial);
                            initial = false;
                            redraw = true;
                        } else if let Some((id, message)) = progress {
                            studio.refresh_progress(&id, message, cx);
                        }
                        if redraw {
                            cx.notify();
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
    }

    pub(super) fn refresh_progress(&mut self, id: &str, message: String, cx: &mut Context<Self>) {
        let page = self.workspace.page;
        if self.jobs.apply_progress(page, id, message)
            && (page == Page::Jobs || !self.mask_editor_visible())
        {
            self.panels.progress(page, cx);
        }
    }

    fn apply_download_change(&mut self, cx: &mut Context<Self>) -> bool {
        let status = self.models.downloads.snapshot();
        self.models.snapshot.download_changed(&status);
        if status.active {
            return self.workspace.page == Page::Setup;
        }
        self.models.refresh_patch = true;
        if status.paused {
            return true;
        }
        if let Some((model, weights)) = self.models.pending_mlx_import.take()
            && model.files.iter().all(|file| {
                crate::backend::file(
                    &weights.join(file.path.rsplit('/').next().unwrap_or_default()),
                )
            })
            && (self.form.mode == model.mode || self.form.workflow.post_upscale == Some(model.mode))
        {
            self.form.workflow.weights = Some(weights);
            self.probe_seedvr2_weights(cx);
        }
        if let Some((model, dir)) = self.models.pending_ltx_import.take()
            && model.files.iter().all(|file| {
                crate::backend::file(&dir.join(file.path.rsplit('/').next().unwrap_or_default()))
            })
        {
            match model.kind {
                crate::download::LtxModelKind::Pack => {
                    self.settings.ltx.model = dir;
                }
                crate::download::LtxModelKind::TextEncoder => {
                    self.settings.ltx.text_encoder = dir;
                }
            }
            self.persist_settings(cx);
        }
        true
    }

    fn apply_snapshot(&mut self, view: crate::queue::QueueSnapshot, initial: bool) {
        if !initial {
            for detail in view.new_failures(&self.jobs.snapshot) {
                let detail = detail.trim();
                if detail.is_empty() {
                    self.notify_error(tr!("ui.generation_failed"));
                } else {
                    self.notify_error(tr!("ui.generation_failed_detail", detail));
                }
            }
        }
        if initial && self.jobs.selected_job.is_none() {
            self.jobs.selected_job = view
                .recent_jobs(1, true)
                .1
                .first()
                .map(|job| job.id.clone());
        }
        self.jobs.snapshot = view;
    }
}
