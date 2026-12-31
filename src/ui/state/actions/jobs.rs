use super::*;

fn expand_seed_batch(base: &Request, count: usize) -> Vec<Request> {
    (0..count)
        .map(|i| {
            let mut next = base.clone();
            next.seed = base.seed.wrapping_add(i as u64);
            next
        })
        .collect()
}

impl Studio {
    pub(in crate::ui) fn confirm_delete_job(
        &mut self,
        id: String,
        title: String,
        detail: String,
        notice: String,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.jobs.deleting_work {
            return;
        }
        self.jobs.deleting_work = true;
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
        let queue = self.queue.clone();
        let deleted_id = id.clone();
        cx.spawn(async move |this, cx| {
            let result = if choice.await == Ok(1) {
                Some(
                    cx.background_executor()
                        .spawn(async move { queue.delete_job(&id) })
                        .await,
                )
            } else {
                None
            };
            let _ = this.update(cx, move |u, cx| {
                u.jobs.deleting_work = false;
                if let Some(result) = result {
                    if result.is_ok() && u.jobs.selected_job.as_deref() == Some(deleted_id.as_str())
                    {
                        u.jobs.selected_job = None;
                    }
                    match result {
                        Ok(()) => u.notify_notice(notice),
                        Err(e) => u.notify_error(tr!("ui.delete_work_error", @e = e)),
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(in crate::ui) fn submit(&mut self, cx: &mut Context<Self>) {
        if self.jobs.submitting {
            return;
        }
        if !(self.form.mode.upscale() || self.form.mode == Mode::RefModBake)
            && self.form.prompt.read(cx).value().trim().is_empty()
        {
            self.notify_warning(tr!("ui.prompt_needed"));
            cx.notify();
            return;
        }
        if !self.mask_editor_end(cx) {
            return;
        }
        let request = match self.form.request(cx) {
            Ok(request) => request,
            Err(e) => {
                self.notify_error(e);
                cx.notify();
                return;
            }
        };
        self.jobs.submitting = true;
        self.notify_notice(tr!("state.queueing"));
        let queue = self.queue.clone();
        let settings = self.settings.clone();
        let submitted = request.clone();
        let job = cx
            .background_executor()
            .spawn(async move { queue.submit(settings, request) });
        cx.spawn(async move |this, cx| {
            let result = job.await;
            let _ = this.update(cx, |u, cx| {
                u.jobs.submitting = false;
                match result {
                    Ok(id) => {
                        // Land the preview on the item that is generating now (the
                        // just-submitted one when the queue was idle).
                        u.jobs.selected_job = Some(
                            u.jobs
                                .snapshot
                                .running_job()
                                .map(|job| job.id.clone())
                                .unwrap_or(id),
                        );
                        u.notify_notice(tr!("state.queued"));
                    }
                    Err(e) => {
                        let downloads = u.download_actions_for(&submitted);
                        u.notify_error_with_downloads(e, downloads);
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(in crate::ui) fn submit_seed_matrix(&mut self, count: usize, cx: &mut Context<Self>) {
        if self.jobs.submitting || count == 0 {
            return;
        }
        if !(self.form.mode.upscale() || self.form.mode == Mode::RefModBake)
            && self.form.prompt.read(cx).value().trim().is_empty()
        {
            self.notify_warning(tr!("ui.prompt_needed"));
            cx.notify();
            return;
        }
        if !self.mask_editor_end(cx) {
            return;
        }
        let base = match self.form.request(cx) {
            Ok(request) => request,
            Err(e) => {
                self.notify_error(e);
                cx.notify();
                return;
            }
        };
        let batch = expand_seed_batch(&base, count);
        self.jobs.submitting = true;
        self.notify_notice(tr!("state.queueing"));
        let queue = self.queue.clone();
        let settings = self.settings.clone();
        let job = cx
            .background_executor()
            .spawn(async move { queue.submit_batch(settings, batch) });
        cx.spawn(async move |this, cx| {
            let result = job.await;
            let _ = this.update(cx, |u, cx| {
                u.jobs.submitting = false;
                match result {
                    Ok(ids) => {
                        let running = u.jobs.snapshot.running_job().map(|job| job.id.clone());
                        if let Some(id) = running.or_else(|| ids.first().cloned()) {
                            u.jobs.selected_job = Some(id);
                        }
                        u.notify_notice(tr!("ui.queued_shots", ids.len()));
                    }
                    Err(e) => {
                        let downloads = u.download_actions_for(&base);
                        u.notify_error_with_downloads(e, downloads);
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(in crate::ui) fn cancel_job(&mut self, id: String, cx: &mut Context<Self>) {
        self.notify_notice(tr!("ui.cancel_requested"));
        let queue = self.queue.clone();
        let job = cx
            .background_executor()
            .spawn(async move { queue.cancel(&id) });
        cx.spawn(async move |this, cx| {
            let result = job.await;
            let _ = this.update(cx, |u, cx| {
                if let Err(e) = result {
                    u.notify_error(e);
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn seed_batch_expands_consecutive_seeds_without_mutating_other_fields() {
        let base = crate::model::Request {
            prompt: "matrix shot".into(),
            seed: 42,
            ..Default::default()
        };
        let batch = super::expand_seed_batch(&base, 4);
        assert_eq!(batch.len(), 4);
        assert_eq!(
            batch.iter().map(|r| r.seed).collect::<Vec<_>>(),
            [42, 43, 44, 45]
        );
        assert!(batch.iter().all(|r| r.prompt == "matrix shot"));
    }
}
