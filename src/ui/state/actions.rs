use super::*;

fn board_ready(shot_count: usize, board_busy: bool, submitting: bool) -> bool {
    !board_busy && !submitting && shot_count > 0
}

pub(super) fn expand_seed_batch(base: &Request, count: usize) -> Vec<Request> {
    (0..count)
        .map(|i| {
            let mut next = base.clone();
            next.seed = base.seed.wrapping_add(i as u64);
            next
        })
        .collect()
}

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

    fn download_actions_for(&self, request: &Request) -> Vec<NotificationDownload> {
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
    /// Switch the top-level work area and restore its default panel layout.
    /// Panel toggles remain available afterwards, so the defaults are only a
    /// starting point rather than a restriction.
    pub(in crate::ui) fn go_workspace(&mut self, page: Page, cx: &mut Context<Self>) {
        if !self.workspace.activate(page) {
            return;
        }
        self.preview.maximized = false;
        cx.notify();
    }

    /// Settings, guide and the expanded task list are utility surfaces. They
    /// keep the previous workspace so Back returns to where the user was.
    pub(in crate::ui) fn open_aux(&mut self, page: Page, cx: &mut Context<Self>) {
        self.workspace.open_aux(page);
        if page == Page::Jobs {
            self.jobs.page_index = 0;
        }
        self.preview.maximized = false;
        cx.notify();
    }

    pub(in crate::ui) fn back_to_workspace(&mut self, cx: &mut Context<Self>) {
        self.go_workspace(self.workspace.last_workspace, cx);
    }

    pub(in crate::ui) fn save_current_shot(&mut self, cx: &mut Context<Self>) {
        let request = match self.form.request(cx) {
            Ok(request) => request,
            Err(e) => {
                self.notify_error(e);
                cx.notify();
                return;
            }
        };
        if !(request.mode.upscale() || request.mode == Mode::RefModBake)
            && request.prompt.trim().is_empty()
        {
            self.notify_warning(tr!("ui.prompt_needed"));
            cx.notify();
            return;
        }
        self.edit_board(cx, move |v| v.push(request), Some(tr!("ui.shot_saved")));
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
            .spawn(async move { crate::production::summary(profile, &root) });
        cx.spawn(async move |this, cx| {
            let result = job.await;
            let _ = this.update(cx, |u, cx| {
                u.models.verifying_weights = false;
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

    pub(in crate::ui) fn choose(&mut self, slot: Slot, w: &mut Window, cx: &mut Context<Self>) {
        let dir = matches!(
            slot,
            Slot::Models
                | Slot::Outputs
                | Slot::Weights
                | Slot::LtxModel
                | Slot::LtxTextEncoder
                | Slot::WanModel
                | Slot::HunyuanModel
        );
        let pick = cx.prompt_for_paths(PathPromptOptions {
            files: !dir,
            directories: dir,
            multiple: matches!(slot, Slot::References | Slot::Modules),
            prompt: Some(tr!("state.choose").into()),
        });
        cx.spawn_in(w, async move |this, cx| {
            let result = pick.await;
            let _ = this.update_in(cx, |u, w, cx| {
                match result {
                    Ok(Ok(Some(paths))) if !paths.is_empty() => {
                        let p = paths[0].clone();
                        let mut s = u.settings.clone();
                        match slot {
                            Slot::Engine => s.engine = p,
                            Slot::LtxEngine => s.ltx.engine = p,
                            Slot::LtxModel => s.ltx.model = p,
                            Slot::LtxTextEncoder => s.ltx.text_encoder = p,
                            Slot::WanEngine => s.wan.engine = p,
                            Slot::WanModel => s.wan.model = p,
                            Slot::HunyuanEngine => s.hunyuan.engine = p,
                            Slot::HunyuanRunner => s.hunyuan.runner = p,
                            Slot::HunyuanModel => s.hunyuan.model = p,
                            Slot::Models => {
                                s.models = p;
                                u.models.refresh_patch = true;
                            }
                            Slot::Outputs => s.outputs = p,
                            Slot::Source => u.form.workflow.source = Some(p),
                            Slot::Mask => u.form.workflow.mask = Some(p),
                            Slot::Character => u.form.refs = vec![p],
                            Slot::Helper => u.form.workflow.helper = Some(p),
                            Slot::Modules => u
                                .form
                                .workflow
                                .extra_modules
                                .extend(paths.into_iter().map(|p| (p, 100))),
                            Slot::Weights => u.form.workflow.weights = Some(p),
                            Slot::First => {
                                u.form.first = Some(p.clone());
                                u.sync_first_frame_resolution(&p, w, cx);
                            }
                            Slot::Last => u.form.last = Some(p),
                            Slot::References => u.form.refs.extend(paths),
                            Slot::Lora => {
                                u.form.lora = Some(p);
                                u.form.lora_enabled = true;
                            }
                        }
                        if matches!(
                            slot,
                            Slot::Models
                                | Slot::Engine
                                | Slot::Outputs
                                | Slot::LtxEngine
                                | Slot::LtxModel
                                | Slot::LtxTextEncoder
                                | Slot::WanEngine
                                | Slot::WanModel
                                | Slot::HunyuanEngine
                                | Slot::HunyuanRunner
                                | Slot::HunyuanModel
                        ) {
                            u.models.download_review = None;
                            u.models.verify_result = None;
                            u.settings = s;
                            u.persist_settings(cx);
                        }
                    }
                    Ok(Ok(_)) => {}
                    _ => u.notify_error(tr!("state.picker_error")),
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
                match result {
                    Ok(()) => u.notify_notice(tr!("state.config_saved")),
                    Err(e) => u.notify_error(e),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(in crate::ui) fn drop_media(
        &mut self,
        paths: &[PathBuf],
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self.form.mode {
            Mode::FirstLast | Mode::LongClip => {
                if let Some(p) = paths.first() {
                    self.form.first = Some(p.clone());
                    self.sync_first_frame_resolution(p, w, cx);
                }
                if let Some(p) = paths.get(1) {
                    self.form.last = Some(p.clone())
                }
                self.notify_notice(tr!("ui.dropped_keyframes"));
            }
            Mode::Image | Mode::Reference => {
                self.form.refs.extend_from_slice(paths);
                self.notify_notice(tr!("ui.dropped_refs", paths.len()));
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
                            if self.form.mode == Mode::Repaint
                                && self.form.workflow.source.is_some() =>
                        {
                            if self.form.workflow.mask.is_none() {
                                self.form.workflow.mask = Some(p.clone())
                            } else {
                                self.notify_warning(tr!("ui.drop_full"));
                            }
                        }
                        "mp4" | "m4v" | "mov" => self.form.workflow.source = Some(p.clone()),
                        "png" | "jpg" | "jpeg" if self.form.mode.upscale() => {
                            self.form.workflow.source = Some(p.clone())
                        }
                        "png" | "jpg" | "jpeg" if self.form.mode == Mode::Repaint => {
                            if self.form.workflow.source.is_none() {
                                self.form.workflow.source = Some(p.clone())
                            } else {
                                self.form.workflow.mask = Some(p.clone())
                            }
                        }
                        "png" | "jpg" | "jpeg"
                            if matches!(self.form.mode, Mode::ViggleSwap | Mode::Replace) =>
                        {
                            if self.form.mode == Mode::ViggleSwap {
                                self.form.refs.push(p.clone())
                            } else {
                                self.form.refs = vec![p.clone()]
                            }
                        }
                        _ => {
                            self.notify_error(tr!("ui.drop_media_bad"));
                        }
                    }
                }
            }
            Mode::RefModBake => self.form.refs.extend_from_slice(paths),
            Mode::RefModVideo => {
                self.form.workflow.source = paths.first().cloned();
            }
            Mode::TextVideo => {
                self.notify_warning(tr!("ui.drop_switch_mode"));
            }
        }
        cx.notify()
    }

    pub(in crate::ui) fn clear_pins(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.form.mode == Mode::ViggleSwap && !self.form.pins.read(cx).value().is_empty() {
            self.form.pins = field("", w, cx);
            self.notify_notice(tr!("state.reordered"));
        }
    }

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

    pub(in crate::ui) fn use_image_as_endpoint(
        &mut self,
        path: PathBuf,
        first: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.mode(Mode::FirstLast, w, cx);
        if first {
            self.form.first = Some(path.clone());
            self.sync_first_frame_resolution(&path, w, cx);
        } else {
            self.form.last = Some(path);
        }
        self.go_workspace(Page::Create, cx);
    }

    pub(in crate::ui) fn use_image_as_reference(
        &mut self,
        path: PathBuf,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.form.family.supports_mode(Mode::Reference) {
            return;
        }
        if !matches!(self.form.mode, Mode::Image | Mode::Reference) {
            self.mode(Mode::Reference, w, cx);
        }
        if !self.form.refs.iter().any(|existing| existing == &path) {
            self.form.refs.push(path);
        }
        self.go_workspace(Page::Create, cx);
    }

    pub(in crate::ui) fn bake_refmod_from_image(
        &mut self,
        path: PathBuf,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.form.family.supports_mode(Mode::RefModBake) {
            return;
        }
        self.mode(Mode::RefModBake, w, cx);
        self.form.workflow.source = None;
        self.form.refs = vec![path];
        self.go_workspace(Page::Create, cx);
    }

    pub(in crate::ui) fn mount_refmod_on_board(&mut self, refmod: PathBuf, cx: &mut Context<Self>) {
        if self.board.shots.is_empty() {
            return;
        }
        let compatible = self.board.shots.iter().any(|shot| {
            shot.family == ModelFamily::H3
                && matches!(
                    shot.mode,
                    Mode::TextVideo
                        | Mode::FirstLast
                        | Mode::Reference
                        | Mode::LongClip
                        | Mode::RefModVideo
                )
        });
        if !compatible {
            self.notify_warning(tr!("ui.board_no_video_shots"));
            cx.notify();
            return;
        }
        self.edit_board(
            cx,
            move |shots| {
                crate::board::apply_refmod_to_shots(shots, &refmod);
            },
            Some(tr!("ui.refmod_mounted_board")),
        );
    }

    pub(in crate::ui) fn keyframe_for_shot(&self, shot: &Request) -> Option<PathBuf> {
        let (_, jobs) = self.jobs.snapshot.recent_jobs(usize::MAX, true);
        let candidates = jobs.into_iter().filter_map(|job| {
            if job.status != crate::queue::Status::Done || job.request.mode != Mode::Image {
                return None;
            }
            let path = job.output.as_deref()?;
            backend::file(path).then_some((job.request.as_ref(), path))
        });
        crate::board::matching_keyframe(shot, candidates).map(Path::to_path_buf)
    }

    pub(in crate::ui) fn convertible_keyframe_count(&self) -> usize {
        self.board
            .shots
            .iter()
            .filter(|shot| shot.mode == Mode::Image && self.keyframe_for_shot(shot).is_some())
            .count()
    }

    pub(in crate::ui) fn convert_board_keyframes_to_video(&mut self, cx: &mut Context<Self>) {
        if self.board.busy || self.jobs.submitting {
            return;
        }
        let keyframes: Vec<Option<PathBuf>> = self
            .board
            .shots
            .iter()
            .map(|shot| self.keyframe_for_shot(shot))
            .collect();
        if !keyframes.iter().any(Option::is_some) {
            self.notify_warning(tr!("ui.board_no_keyframes"));
            cx.notify();
            return;
        }
        self.board.busy = true;
        self.jobs.submitting = true;
        self.notify_notice(tr!("state.queueing"));
        let dir = self.state_dir.clone();
        let shots = self.board.shots.clone();
        let queue = self.queue.clone();
        let settings = self.settings.clone();
        let job = cx.background_executor().spawn(async move {
            let mut next = shots.clone();
            let mut converted = Vec::new();
            for (shot, keyframe) in next.iter_mut().zip(keyframes) {
                if let Some(video) = crate::board::image_shot_to_video(shot, keyframe) {
                    *shot = video.clone();
                    converted.push(video);
                }
            }
            if converted.is_empty() {
                return Ok((next, Vec::new()));
            }
            let ids = queue.submit_batch(settings, converted)?;
            let saved = crate::board::apply(&dir, &shots, |target| *target = next.clone())?;
            Ok::<_, String>((saved, ids))
        });
        cx.spawn(async move |this, cx| {
            let result = job.await;
            let _ = this.update(cx, |u, cx| {
                u.board.busy = false;
                u.jobs.submitting = false;
                match result {
                    Ok((next, ids)) => {
                        u.board.shots = next;
                        let running = u.jobs.snapshot.running_job().map(|job| job.id.clone());
                        if let Some(id) = running.or_else(|| ids.first().cloned()) {
                            u.jobs.selected_job = Some(id);
                        }
                        if ids.is_empty() {
                            u.notify_warning(tr!("ui.board_no_keyframes"));
                        } else {
                            u.notify_notice(tr!("ui.queued_shots", ids.len()));
                        }
                    }
                    Err(e) => u.notify_error(e),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(in crate::ui) fn detect_subject_mask(&mut self, face_only: bool, cx: &mut Context<Self>) {
        let Some(source) = self.form.workflow.source.clone() else {
            self.notify_warning(tr!("advanced.03"));
            cx.notify();
            return;
        };
        let dir = self.state_dir.join("auto-masks");
        let kind = if face_only { "face" } else { "person" };
        let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S-%3f");
        let out = dir.join(format!("{kind}-{stamp}.png"));
        self.form.mask_job = self.form.mask_job.wrapping_add(1);
        let token = self.form.mask_job;
        let watched = source.clone();
        self.notify_notice(tr!("mask.detecting"));
        let job = cx.background_executor().spawn(async move {
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            crate::media::detect_subject_mask(&source, face_only, &out)
                .map(|found| found.then_some(out))
        });
        cx.spawn(async move |this, cx| {
            let result = job.await;
            let _ = this.update(cx, |u, cx| {
                if u.form.mask_job != token
                    || u.form.mode != Mode::Repaint
                    || u.form.workflow.source.as_deref() != Some(watched.as_path())
                {
                    if let Ok(Some(path)) = &result {
                        let _ = std::fs::remove_file(path);
                    }
                    return;
                }
                match result {
                    Ok(Some(path)) => {
                        u.form.workflow.mask = Some(path);
                        u.notify_notice(tr!("mask.detected"));
                    }
                    Ok(None) => u.notify_warning(tr!("mask.not_found")),
                    Err(e) => u.notify_error(e),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(in crate::ui) fn generate_outpaint_mask(&mut self, cx: &mut Context<Self>) {
        let (width, height) = self.mask_canvas_size(cx);
        let out = self.state_dir.join("auto-masks").join(format!(
            "outpaint-{}.png",
            chrono::Local::now().format("%Y%m%d-%H%M%S-%3f")
        ));
        self.form.mask_job = self.form.mask_job.wrapping_add(1);
        let token = self.form.mask_job;
        let job = cx.background_executor().spawn(async move {
            let mask = crate::repaint::mask::MaskCanvas::border_mask(width, height, 0.15, 16.0);
            mask.save_png(&out)?;
            Ok::<_, String>(out)
        });
        cx.spawn(async move |this, cx| {
            let result = job.await;
            let _ = this.update(cx, |u, cx| {
                if u.form.mask_job != token
                    || u.form.mode != Mode::Repaint
                    || u.mask_canvas_size(cx) != (width, height)
                {
                    if let Ok(path) = &result {
                        let _ = std::fs::remove_file(path);
                    }
                    return;
                }
                match result {
                    Ok(path) => {
                        u.form.workflow.mask = Some(path);
                        u.notify_notice(tr!("mask.outpaint_created"));
                    }
                    Err(e) => u.notify_error(e),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(in crate::ui) fn mask_canvas_size(&self, cx: &Context<Self>) -> (u32, u32) {
        let parse = |f: &Entity<InputState>, default: u32| {
            f.read(cx)
                .value()
                .trim()
                .parse::<u32>()
                .unwrap_or(default)
                .clamp(32, 4096)
        };
        (parse(&self.form.width, 672), parse(&self.form.height, 384))
    }

    pub(in crate::ui) fn set_compare_mode(
        &mut self,
        mode: CompareMode,
        source: PathBuf,
        cx: &mut Context<Self>,
    ) {
        if mode == CompareMode::Off {
            self.preview.compare = CompareMode::Off;
            cx.notify();
            return;
        }
        self.preview.compare = mode;
        let is_image = source
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ["png", "jpg", "jpeg"].contains(&ext.to_ascii_lowercase().as_str()));
        if is_image {
            self.preview.compare_key = Some(source.clone());
            self.preview.compare_source_frame = Some(source);
            cx.notify();
            return;
        }
        if self.preview.compare_key.as_deref() == Some(source.as_path())
            && self
                .preview
                .compare_source_frame
                .as_ref()
                .is_some_and(|path| path.is_file())
        {
            cx.notify();
            return;
        }
        self.preview.compare_key = Some(source.clone());
        self.preview.compare_source_frame = None;
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        source.hash(&mut hasher);
        let out = self
            .state_dir
            .join("compare-cache")
            .join(format!("source-{:016x}.jpg", hasher.finish()));
        if out.is_file() {
            self.preview.compare_source_frame = Some(out);
            cx.notify();
            return;
        }
        let key = source.clone();
        let job = cx
            .background_executor()
            .spawn(async move { crate::tools::extract_frame(&source, &out).map(|()| out) });
        cx.spawn(async move |this, cx| {
            let result = job.await;
            let _ = this.update(cx, |u, cx| {
                if u.preview.compare != CompareMode::Off
                    && u.preview.compare_key.as_deref() == Some(key.as_path())
                {
                    match result {
                        Ok(path) => u.preview.compare_source_frame = Some(path),
                        Err(e) => u.notify_error(e),
                    }
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }

    pub(in crate::ui) fn toggle_mask_editor(&mut self, cx: &mut Context<Self>) {
        if self.form.mode != Mode::Repaint {
            return;
        }
        let Some(source) = self.form.workflow.source.clone() else {
            self.notify_warning(tr!("advanced.03"));
            cx.notify();
            return;
        };
        if self.mask_editor.active
            && self.mask_editor.source_key.as_deref() == Some(source.as_path())
        {
            self.mask_editor.active = false;
            self.mask_editor.drag = None;
            cx.notify();
            return;
        }
        self.mask_editor.active = false;
        self.mask_editor.drag = None;
        self.form.mask_job = self.form.mask_job.wrapping_add(1);
        let token = self.form.mask_job;
        let (width, height) = self.mask_canvas_size(cx);
        let existing = self.form.workflow.mask.clone();
        let dir = self.state_dir.join("auto-masks");
        let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S-%3f");
        let background = dir.join(format!("brush-bg-{stamp}.png"));
        let preview = dir.join(format!("brush-preview-{stamp}.png"));
        let watched = source.clone();
        self.notify_notice(tr!("mask.preparing"));
        let job = cx.background_executor().spawn(async move {
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            crate::repaint::mask::prepare_background(&source, width, height, &background)?;
            let canvas = match existing {
                Some(path) => crate::repaint::mask::load_grayscale(&path, width, height)?,
                None => crate::repaint::mask::MaskCanvas::new(width, height),
            };
            canvas.save_png(&preview)?;
            Ok::<_, String>((canvas, background, preview))
        });
        cx.spawn(async move |this, cx| {
            let result = job.await;
            let _ = this.update(cx, |u, cx| {
                if u.form.mask_job != token
                    || u.form.mode != Mode::Repaint
                    || u.form.workflow.source.as_deref() != Some(watched.as_path())
                {
                    if let Ok((_, background, preview)) = &result {
                        let _ = std::fs::remove_file(background);
                        let _ = std::fs::remove_file(preview);
                    }
                    return;
                }
                match result {
                    Ok((canvas, background, preview)) => {
                        u.mask_editor.canvas = Some(canvas);
                        u.mask_editor.background = Some(background);
                        u.mask_editor.preview = Some(preview);
                        u.mask_editor.source_key = Some(watched);
                        u.mask_editor.drag = None;
                        u.mask_editor.bounds.set([0.0; 4]);
                        u.mask_editor.active = true;
                    }
                    Err(e) => u.notify_error(e),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn mask_point(&self, x: f32, y: f32) -> Option<(f32, f32)> {
        let canvas = self.mask_editor.canvas.as_ref()?;
        let [origin_x, origin_y, width, height] = self.mask_editor.bounds.get();
        if width <= 0.0 || height <= 0.0 {
            return None;
        }
        let aspect = canvas.width as f32 / canvas.height as f32;
        let (mut fitted_w, mut fitted_h) = (width, width / aspect);
        if fitted_h > height {
            fitted_h = height;
            fitted_w = height * aspect;
        }
        let left = origin_x + (width - fitted_w) / 2.0;
        let top = origin_y + (height - fitted_h) / 2.0;
        if x < left || x > left + fitted_w || y < top || y > top + fitted_h {
            return None;
        }
        Some((
            ((x - left) / fitted_w).clamp(0.0, 1.0),
            ((y - top) / fitted_h).clamp(0.0, 1.0),
        ))
    }

    fn save_mask_preview(&mut self) {
        let Some(canvas) = &self.mask_editor.canvas else {
            return;
        };
        self.mask_editor.preview_flip = !self.mask_editor.preview_flip;
        let name = if self.mask_editor.preview_flip {
            "brush-preview-a.png"
        } else {
            "brush-preview-b.png"
        };
        let path = self.state_dir.join("auto-masks").join(name);
        if canvas.save_png(&path).is_ok() {
            self.mask_editor.preview = Some(path);
        }
    }

    pub(in crate::ui) fn mask_editor_down(&mut self, x: f32, y: f32, cx: &mut Context<Self>) {
        let Some((nx, ny)) = self.mask_point(x, y) else {
            return;
        };
        let value = if self.mask_editor.erase { 0 } else { 255 };
        let radius = self.mask_editor.radius;
        let feather = self.mask_editor.feather;
        if let Some(canvas) = &mut self.mask_editor.canvas {
            canvas.paint_dot(nx, ny, radius, value, feather);
        }
        self.mask_editor.drag = Some((nx, ny));
        self.save_mask_preview();
        cx.notify();
    }

    pub(in crate::ui) fn mask_editor_move(&mut self, x: f32, y: f32, cx: &mut Context<Self>) {
        let Some(last) = self.mask_editor.drag else {
            return;
        };
        let Some((nx, ny)) = self.mask_point(x, y) else {
            return;
        };
        let value = if self.mask_editor.erase { 0 } else { 255 };
        let radius = self.mask_editor.radius;
        let feather = self.mask_editor.feather;
        if let Some(canvas) = &mut self.mask_editor.canvas {
            canvas.paint_stroke(last.0, last.1, nx, ny, radius, value, feather);
        }
        self.mask_editor.drag = Some((nx, ny));
        self.save_mask_preview();
        cx.notify();
    }

    pub(in crate::ui) fn mask_editor_end(&mut self, cx: &mut Context<Self>) {
        if self.mask_editor.drag.take().is_none() {
            return;
        }
        let Some(canvas) = &self.mask_editor.canvas else {
            return;
        };
        let path = self.state_dir.join("auto-masks").join(format!(
            "brush-{}.png",
            chrono::Local::now().format("%Y%m%d-%H%M%S-%3f")
        ));
        if let Err(e) = canvas.save_png(&path) {
            self.notify_error(e);
            return;
        }
        self.mask_editor.preview = Some(path.clone());
        self.form.workflow.mask = Some(path);
        cx.notify();
    }

    pub(in crate::ui) fn start_audio_drive(
        &mut self,
        media: PathBuf,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.form.family.supports_mode(Mode::Reference) {
            return;
        }
        self.mode(Mode::Reference, w, cx);
        self.form.refs = vec![media];
        if self.form.prompt.read(cx).value().trim().is_empty() {
            self.form.prompt.update(cx, |state, cx| {
                state.set_value(tr!("audio.drive_prompt"), w, cx);
            });
        }
        self.go_workspace(Page::Create, cx);
        let pick = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(tr!("audio.pick_drive").into()),
        });
        cx.spawn(async move |this, cx| {
            let result = pick.await;
            let _ = this.update(cx, |u, cx| {
                if let Ok(Ok(Some(paths))) = result
                    && let Some(audio) = paths.into_iter().next()
                {
                    if backend::flag(&audio).ok() == Some("--reference-audio") {
                        if u.form.mode == Mode::Reference {
                            u.form.refs.push(audio);
                            u.notify_notice(tr!("audio.drive_ready"));
                        }
                    } else {
                        u.notify_error(tr!("audio.invalid_audio"));
                    }
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(in crate::ui) fn remux_job_audio(
        &mut self,
        video: PathBuf,
        mix: bool,
        cx: &mut Context<Self>,
    ) {
        let pick = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(
                if mix {
                    tr!("audio.pick_mix")
                } else {
                    tr!("audio.pick_replace")
                }
                .into(),
            ),
        });
        cx.spawn(async move |this, cx| {
            let result = pick.await;
            let _ = this.update(cx, |u, cx| {
                let Ok(Ok(Some(paths))) = result else {
                    return;
                };
                let Some(audio) = paths.into_iter().next() else {
                    return;
                };
                if backend::flag(&audio).ok() != Some("--reference-audio") {
                    u.notify_error(tr!("audio.invalid_audio"));
                    cx.notify();
                    return;
                }
                let stem = video
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("video");
                let suffix = if mix { "mixed" } else { "dubbed" };
                let dir = video.parent().unwrap_or(u.settings.outputs.as_path());
                let base = format!("{stem}-{suffix}");
                let mut out = dir.join(format!("{base}.mp4"));
                let mut next = 2;
                while out.exists() {
                    out = dir.join(format!("{base}-{next}.mp4"));
                    next += 1;
                }
                u.notify_notice(tr!("audio.exporting"));
                let job = cx.background_executor().spawn(async move {
                    let vol = mix.then_some(0.8);
                    crate::tools::remux_audio(&video, &audio, &out, vol).map(|()| out)
                });
                cx.spawn(async move |this, cx| {
                    let done = job.await;
                    let _ = this.update(cx, |u, cx| {
                        match done {
                            Ok(path) => u.notify_notice(tr!("audio.exported", path.display())),
                            Err(e) => u.notify_error(e),
                        }
                        cx.notify();
                    });
                })
                .detach();
                cx.notify();
            });
        })
        .detach();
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

    pub(in crate::ui) fn can_submit_board(&self) -> bool {
        board_ready(
            self.board.shots.len(),
            self.board.busy,
            self.jobs.submitting,
        )
    }

    pub(in crate::ui) fn submit_board(&mut self, cx: &mut Context<Self>) {
        if !self.can_submit_board() {
            return;
        }
        self.jobs.submitting = true;
        self.notify_notice(tr!("state.queueing"));
        let queue = self.queue.clone();
        let settings = self.settings.clone();
        let shots = self.board.shots.clone();
        let submitted = shots.first().cloned();
        let job = cx
            .background_executor()
            .spawn(async move { queue.submit_batch(settings, shots) });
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
                        let downloads = submitted
                            .as_ref()
                            .map(|request| u.download_actions_for(request))
                            .unwrap_or_default();
                        u.notify_error_with_downloads(e, downloads);
                    }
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
        if self.board.busy {
            return;
        }
        self.board.busy = true;
        let dir = self.state_dir.clone();
        let shots = self.board.shots.clone();
        let job = cx
            .background_executor()
            .spawn(async move { crate::board::apply(&dir, &shots, edit) });
        cx.spawn(async move |this, cx| {
            let result = job.await;
            let _ = this.update(cx, |u, cx| {
                u.board.busy = false;
                match result {
                    Ok(next) => {
                        u.board.shots = next;
                        if let Some(message) = saved {
                            u.notify_notice(message);
                        }
                    }
                    Err(e) => u.notify_error(e),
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

    pub(in crate::ui) fn open(&mut self, p: &Path, image: bool, cx: &mut Context<Self>) {
        self.preview.stop();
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
            self.notify_error(e);
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::board_ready;

    #[test]
    fn storyboard_submission_requires_saved_shots_and_idle_queue_action() {
        assert!(board_ready(1, false, false));
        assert!(!board_ready(0, false, false));
        assert!(!board_ready(1, true, false));
        assert!(!board_ready(1, false, true));
    }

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
