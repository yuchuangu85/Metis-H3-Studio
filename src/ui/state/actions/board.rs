use super::*;

fn board_ready(shot_count: usize, board_busy: bool, submitting: bool) -> bool {
    !board_busy && !submitting && shot_count > 0
}

impl Studio {
    pub(in crate::ui) fn save_current_shot(&mut self, cx: &mut Context<Self>) {
        if self.board.busy {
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
        if !(request.mode.upscale() || request.mode == Mode::RefModBake)
            && request.prompt.trim().is_empty()
        {
            self.notify_warning(tr!("ui.prompt_needed"));
            cx.notify();
            return;
        }
        self.board.busy = true;
        self.with_saved_mask(request, brush::Destination::Board, cx);
    }

    pub(super) fn append_shot(&mut self, request: Request, cx: &mut Context<Self>) {
        self.board.busy = false;
        self.edit_board(cx, move |v| v.push(request), Some(tr!("ui.shot_saved")));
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
        let candidates = self.jobs.snapshot.keyframe_candidates(shot.seed);
        crate::board::matching_keyframe(shot, candidates, backend::file).map(Path::to_path_buf)
    }

    pub(in crate::ui) fn has_convertible_keyframe(&self) -> bool {
        self.board
            .shots
            .iter()
            .any(|shot| self.keyframe_for_shot(shot).is_some())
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

    pub(in crate::ui) fn convert_board_shot(
        &mut self,
        i: usize,
        frame: PathBuf,
        cx: &mut Context<Self>,
    ) {
        self.edit_board(
            cx,
            move |shots| {
                if let Some(slot) = shots.get_mut(i)
                    && let Some(video) = crate::board::image_shot_to_video(slot, Some(frame))
                {
                    *slot = video;
                }
            },
            Some(tr!("ui.board_keyframes_converted")),
        );
    }

    pub(in crate::ui) fn swap_board_shots(&mut self, i: usize, j: usize, cx: &mut Context<Self>) {
        self.edit_board(
            cx,
            move |shots| {
                if i < shots.len() && j < shots.len() {
                    shots.swap(i, j);
                }
            },
            None,
        );
    }

    pub(in crate::ui) fn remove_board_shot(&mut self, i: usize, cx: &mut Context<Self>) {
        self.edit_board(
            cx,
            move |shots| {
                if i < shots.len() {
                    shots.remove(i);
                }
            },
            None,
        );
    }

    fn edit_board(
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
}
