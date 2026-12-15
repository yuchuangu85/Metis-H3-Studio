use super::*;

impl Studio {
    pub(in crate::ui) fn set_language(&mut self, id: &str, w: &mut Window, cx: &mut Context<Self>) {
        if crate::i18n::current() == id {
            return;
        }
        match crate::i18n::set(id, &self.state_dir) {
            Ok(()) => {
                self.prompt.update(cx, |state, cx| {
                    state.set_placeholder(tr!("common.prompt_placeholder"), w, cx);
                });
                self.refresh_select_labels(w, cx);
                self.notice.clear();
                w.refresh();
            }
            Err(e) => self.notice = tr!("locale.save_error", @e = e),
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
                self.appearance = mode;
                mode.apply(w, cx);
                self.notice.clear();
            }
            Err(e) => self.notice = tr!("state.appearance_error", @e = e),
        }
        cx.notify();
    }
    /// Switch the top-level work area and restore its default panel layout.
    /// Panel toggles remain available afterwards, so the defaults are only a
    /// starting point rather than a restriction.
    pub(in crate::ui) fn go_workspace(&mut self, page: Page, cx: &mut Context<Self>) {
        if !page.workspace() {
            return;
        }
        self.page = page;
        self.last_workspace = page;
        self.preview_maximized = false;
        self.browser_open = page == Page::Create;
        self.inspector_open = true;
        self.queue_open = page == Page::Create;
        self.notice.clear();
        cx.notify();
    }

    /// Settings, guide and the expanded task list are utility surfaces. They
    /// keep the previous workspace so Back returns to where the user was.
    pub(in crate::ui) fn open_aux(&mut self, page: Page, cx: &mut Context<Self>) {
        if self.page.workspace() {
            self.last_workspace = self.page;
        }
        self.page = page;
        self.preview_maximized = false;
        self.notice.clear();
        cx.notify();
    }

    pub(in crate::ui) fn back_to_workspace(&mut self, cx: &mut Context<Self>) {
        self.go_workspace(self.last_workspace, cx);
    }

    pub(in crate::ui) fn save_current_shot(&mut self, cx: &mut Context<Self>) {
        let request = match self.request(cx) {
            Ok(request) => request,
            Err(e) => {
                self.notice = e;
                cx.notify();
                return;
            }
        };
        if !(request.mode.upscale() || request.mode == Mode::RefModBake)
            && request.prompt.trim().is_empty()
        {
            self.notice = tr!("ui.prompt_needed").into();
            cx.notify();
            return;
        }
        self.edit_board(cx, move |v| v.push(request), Some(tr!("ui.shot_saved")));
    }

    pub(in crate::ui) fn verify_weights(&mut self, profile: &'static str, cx: &mut Context<Self>) {
        if self.verifying_weights {
            return;
        }
        self.verifying_weights = true;
        let root = self.settings.models.clone();
        self.notice = tr!("state.verifying", @profile = profile, root.display());
        let job = cx
            .background_executor()
            .spawn(async move { crate::production::summary(profile, &root) });
        cx.spawn(async move |this, cx| {
            let message = job.await.unwrap_or_else(|e| e);
            let _ = this.update(cx, |u, cx| {
                u.verifying_weights = false;
                u.notice = message;
                cx.notify();
            });
        })
        .detach();
        cx.notify()
    }

    pub(in crate::ui) fn choose(&mut self, slot: Slot, cx: &mut Context<Self>) {
        let dir = matches!(slot, Slot::Models | Slot::Outputs | Slot::Weights);
        let pick = cx.prompt_for_paths(PathPromptOptions {
            files: !dir,
            directories: dir,
            multiple: matches!(slot, Slot::References | Slot::Modules),
            prompt: Some(tr!("state.choose").into()),
        });
        cx.spawn(async move |this, cx| {
            let result = pick.await;
            let _ = this.update(cx, |u, cx| {
                match result {
                    Ok(Ok(Some(paths))) if !paths.is_empty() => {
                        let p = paths[0].clone();
                        let mut s = u.settings.clone();
                        match slot {
                            Slot::Engine => s.engine = p,
                            Slot::Models => s.models = p,
                            Slot::Outputs => s.outputs = p,
                            Slot::Source => u.workflow.source = Some(p),
                            Slot::Mask => u.workflow.mask = Some(p),
                            Slot::Character => u.refs = vec![p],
                            Slot::Helper => u.workflow.helper = Some(p),
                            Slot::Modules => u
                                .workflow
                                .extra_modules
                                .extend(paths.into_iter().map(|p| (p, 100))),
                            Slot::Weights => u.workflow.weights = Some(p),
                            Slot::First => u.first = Some(p),
                            Slot::Last => u.last = Some(p),
                            Slot::References => u.refs.extend(paths),
                            Slot::Lora => u.lora = Some(p),
                        }
                        if matches!(slot, Slot::Models | Slot::Engine | Slot::Outputs) {
                            u.download_review = None;
                            u.settings = s;
                            u.notice.clear();
                            u.persist_settings(cx);
                        }
                    }
                    Ok(Ok(_)) => {}
                    _ => u.notice = tr!("state.picker_error").into(),
                }
                cx.notify()
            });
        })
        .detach();
    }
    /// Persist settings without blocking the UI thread on fsync.
    pub(in crate::ui) fn persist_settings(&mut self, cx: &mut Context<Self>) {
        let dir = self.state_dir.clone();
        let settings = self.settings.clone();
        let job = cx
            .background_executor()
            .spawn(async move { crate::storage::save_settings(&dir, &settings) });
        cx.spawn(async move |this, cx| {
            let result = job.await;
            let _ = this.update(cx, |u, cx| {
                u.notice = match result {
                    Ok(()) => tr!("state.config_saved").into(),
                    Err(e) => e,
                };
                cx.notify();
            });
        })
        .detach();
    }

    pub(in crate::ui) fn drop_media(&mut self, paths: &[PathBuf], cx: &mut Context<Self>) {
        match self.mode {
            Mode::FirstLast | Mode::LongClip => {
                if let Some(p) = paths.first() {
                    self.first = Some(p.clone())
                }
                if let Some(p) = paths.get(1) {
                    self.last = Some(p.clone())
                }
                self.notice = tr!("ui.dropped_keyframes").into();
            }
            Mode::Image | Mode::Reference => {
                self.refs.extend_from_slice(paths);
                self.notice = tr!("ui.dropped_refs", paths.len());
            }
            Mode::Repaint | Mode::ViggleSwap | Mode::Replace | Mode::SeedVR2 | Mode::RelayVSR => {
                for p in paths {
                    let ext = p
                        .extension()
                        .and_then(|s| s.to_str())
                        .unwrap_or("")
                        .to_ascii_lowercase();
                    match ext.as_str() {
                        "mp4" | "m4v" | "mov"
                            if self.mode == Mode::Repaint && self.workflow.source.is_some() =>
                        {
                            if self.workflow.mask.is_none() {
                                self.workflow.mask = Some(p.clone())
                            } else {
                                self.notice = tr!("ui.drop_full").into()
                            }
                        }
                        "mp4" | "m4v" | "mov" => self.workflow.source = Some(p.clone()),
                        "png" | "jpg" | "jpeg" if self.mode.upscale() => {
                            self.workflow.source = Some(p.clone())
                        }
                        "png" | "jpg" | "jpeg" if self.mode == Mode::Repaint => {
                            self.workflow.mask = Some(p.clone())
                        }
                        "png" | "jpg" | "jpeg"
                            if matches!(self.mode, Mode::ViggleSwap | Mode::Replace) =>
                        {
                            if self.mode == Mode::ViggleSwap {
                                self.refs.push(p.clone())
                            } else {
                                self.refs = vec![p.clone()]
                            }
                        }
                        _ => {
                            self.notice = tr!("ui.drop_media_bad").into();
                        }
                    }
                }
            }
            Mode::RefModBake => self.refs.extend_from_slice(paths),
            Mode::RefModVideo => {
                self.workflow.source = paths.first().cloned();
            }
            Mode::TextVideo => {
                self.notice = tr!("ui.drop_switch_mode").into();
            }
        }
        cx.notify()
    }

    pub(in crate::ui) fn clear_pins(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.mode == Mode::ViggleSwap && !self.pins.read(cx).value().is_empty() {
            self.pins = field("", w, cx);
            self.notice = tr!("state.reordered").into();
        }
    }

    pub(in crate::ui) fn confirm_delete_work(
        &mut self,
        id: String,
        file: String,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.deleting_work {
            return;
        }
        self.deleting_work = true;
        let detail = tr!("ui.delete_work_detail", file.as_str());
        let choice = w.prompt(
            PromptLevel::Warning,
            tr!("ui.delete_work_title"),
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
                        .spawn(async move { queue.delete_work(&id) })
                        .await,
                )
            } else {
                None
            };
            let _ = this.update(cx, move |u, cx| {
                u.deleting_work = false;
                if let Some(result) = result {
                    if result.is_ok() && u.selected_job.as_deref() == Some(deleted_id.as_str()) {
                        u.selected_job = None;
                    }
                    u.notice = match result {
                        Ok(()) => tr!("ui.work_deleted").into(),
                        Err(e) => tr!("ui.delete_work_error", @e = e),
                    };
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(in crate::ui) fn submit(&mut self, cx: &mut Context<Self>) {
        if self.submitting {
            return;
        }
        if !(self.mode.upscale() || self.mode == Mode::RefModBake)
            && self.prompt.read(cx).value().trim().is_empty()
        {
            self.notice = tr!("ui.prompt_needed").into();
            cx.notify();
            return;
        }
        let request = match self.request(cx) {
            Ok(request) => request,
            Err(e) => {
                self.notice = e;
                cx.notify();
                return;
            }
        };
        self.submitting = true;
        self.notice = tr!("state.queueing").into();
        let queue = self.queue.clone();
        let settings = self.settings.clone();
        let job = cx
            .background_executor()
            .spawn(async move { queue.submit(settings, request) });
        cx.spawn(async move |this, cx| {
            let result = job.await;
            let _ = this.update(cx, |u, cx| {
                u.submitting = false;
                match result {
                    Ok(_) => {
                        u.notice = tr!("state.queued").into();
                    }
                    Err(e) => u.notice = e,
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(in crate::ui) fn submit_board(&mut self, cx: &mut Context<Self>) {
        if self.submitting || self.shots.is_empty() {
            return;
        }
        self.submitting = true;
        self.notice = tr!("state.queueing").into();
        let queue = self.queue.clone();
        let settings = self.settings.clone();
        let shots = self.shots.clone();
        let job = cx
            .background_executor()
            .spawn(async move { queue.submit_batch(settings, shots) });
        cx.spawn(async move |this, cx| {
            let result = job.await;
            let _ = this.update(cx, |u, cx| {
                u.submitting = false;
                match result {
                    Ok(ids) => {
                        u.notice = tr!("ui.queued_shots", ids.len());
                    }
                    Err(e) => u.notice = e,
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(in crate::ui) fn edit_board(
        &mut self,
        cx: &mut Context<Self>,
        edit: impl FnOnce(&mut Vec<Request>) + Send + 'static,
        saved: Option<&'static str>,
    ) {
        if self.board_busy {
            return;
        }
        self.board_busy = true;
        let dir = self.state_dir.clone();
        let shots = self.shots.clone();
        let job = cx
            .background_executor()
            .spawn(async move { crate::board::apply(&dir, &shots, edit) });
        cx.spawn(async move |this, cx| {
            let result = job.await;
            let _ = this.update(cx, |u, cx| {
                u.board_busy = false;
                match result {
                    Ok(next) => {
                        u.shots = next;
                        if let Some(message) = saved {
                            u.notice = message.into();
                        } else {
                            u.notice.clear();
                        }
                    }
                    Err(e) => u.notice = e,
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(in crate::ui) fn cancel_job(&mut self, id: String, cx: &mut Context<Self>) {
        self.notice = tr!("ui.cancel_requested").into();
        let queue = self.queue.clone();
        let job = cx
            .background_executor()
            .spawn(async move { queue.cancel(&id) });
        cx.spawn(async move |this, cx| {
            let result = job.await;
            let _ = this.update(cx, |u, cx| {
                if let Err(e) = result {
                    u.notice = e;
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(in crate::ui) fn open(&mut self, p: &Path, image: bool, cx: &mut Context<Self>) {
        self.stop_preview_video();
        let result = if image {
            p.canonicalize()
                .and_then(|p| Command::new("/usr/bin/open").arg(p).spawn())
                .map(|mut c| {
                    std::thread::spawn(move || c.wait());
                })
                .map_err(|e| e.to_string())
        } else {
            crate::media::play(p)
        };
        if let Err(e) = result {
            self.notice = e;
        }
        cx.notify();
    }
}
