use super::*;
use std::collections::VecDeque;

pub(in crate::ui::state::actions) enum Destination {
    Queue(Box<Settings>, Option<usize>),
    Board,
}

type Consumer = (Request, Destination);
type AfterClose = Box<dyn FnOnce(&mut Studio, &mut Context<Studio>)>;

// Only explicit consumers pin snapshots. Normal releases coalesce to the latest
// canvas while a write is running. Queue and board each reserve their busy flag.
#[derive(Default)]
pub(in crate::ui::state) struct Saves {
    writing: Option<u64>,
    requests: Vec<Consumer>,
    waiting: VecDeque<(u64, MaskCanvas, Vec<Consumer>)>,
    after_close: Option<AfterClose>,
}

pub(super) struct Completion {
    pub(super) current: bool,
    pub(super) requests: Vec<Consumer>,
}

impl MaskEditorState {
    pub(super) fn pin_request(&mut self, request: Request, destination: Destination) {
        let saves = &mut self.saves;
        let consumer = (request, destination);
        if saves.writing == Some(self.revision) {
            saves.requests.push(consumer);
        } else if let Some((revision, _, requests)) = saves.waiting.back_mut()
            && *revision == self.revision
        {
            requests.push(consumer);
        } else {
            saves.waiting.push_back((
                self.revision,
                self.canvas.as_ref().unwrap().clone(),
                vec![consumer],
            ));
        }
    }

    pub(super) fn begin_save(&mut self) -> Option<(u64, MaskCanvas)> {
        let saves = &mut self.saves;
        if saves.writing.is_some() {
            return None;
        }
        let (revision, canvas) =
            if let Some((revision, canvas, requests)) = saves.waiting.pop_front() {
                saves.requests = requests;
                (revision, canvas)
            } else {
                if self.drag.is_some() || !self.unsaved {
                    return None;
                }
                (self.revision, self.canvas.clone()?)
            };
        saves.writing = Some(revision);
        Some((revision, canvas))
    }

    pub(super) fn finish_save(&mut self, revision: u64, success: bool) -> Completion {
        if self.saves.writing != Some(revision) {
            return Completion {
                current: false,
                requests: vec![],
            };
        }
        self.saves.writing = None;
        let current = self.unsaved && revision == self.revision;
        if current && success {
            self.unsaved = false;
        }
        Completion {
            current,
            requests: std::mem::take(&mut self.saves.requests),
        }
    }
}

impl Destination {
    fn dispatch(self, studio: &mut Studio, request: Request, cx: &mut Context<Studio>) {
        match self {
            Self::Queue(settings, count) => studio.queue_request(request, *settings, count, cx),
            Self::Board => studio.append_shot(request, cx),
        }
    }
    fn cancel(self, studio: &mut Studio) {
        match self {
            Self::Queue(..) => studio.jobs.submitting = false,
            Self::Board => studio.board.busy = false,
        }
    }
}

impl Studio {
    pub(in crate::ui::state::actions) fn with_saved_mask(
        &mut self,
        request: Request,
        destination: Destination,
        cx: &mut Context<Self>,
    ) {
        if request.mode != Mode::Repaint || !self.mask_editor.unsaved {
            destination.dispatch(self, request, cx);
            return;
        }
        if !self.mask_editor.active
            || self.mask_editor.canvas.is_none()
            || request.advanced.source != self.mask_editor.source_key
            || self
                .mask_editor
                .output_size
                .is_some_and(|size| size != (request.width, request.height))
        {
            destination.cancel(self);
            self.notify_error(tr!("mask.invalid_canvas"));
        } else {
            self.mask_editor.pin_request(request, destination);
            self.release_brush(cx);
        }
        cx.notify();
    }

    pub(super) fn schedule_mask_save(&mut self, cx: &mut Context<Self>) {
        let Some((revision, canvas)) = self.mask_editor.begin_save() else {
            return;
        };
        let dir = self.state_dir.clone();
        let save = cx
            .background_executor()
            .spawn(async move { save_stroke(&dir, &canvas) });
        cx.spawn(async move |this, cx| {
            let result = save.await;
            let unused = this
                .update(cx, |u, cx| u.saved_mask(revision, &result, cx))
                .unwrap_or(true);
            if unused && let Ok(path) = result {
                cx.background_executor()
                    .spawn(async move {
                        let _ = std::fs::remove_file(path);
                    })
                    .detach();
            }
        })
        .detach();
    }

    // A stale result may still belong to a click, never to the live form.
    fn saved_mask(
        &mut self,
        revision: u64,
        result: &Result<PathBuf, String>,
        cx: &mut Context<Self>,
    ) -> bool {
        let done = self.mask_editor.finish_save(revision, result.is_ok());
        let publish = done.current
            && self.mask_editor.active
            && self.form.mode == Mode::Repaint
            && self.form.workflow.source == self.mask_editor.source_key;
        let unused = !publish && done.requests.is_empty();
        match result {
            Ok(path) => {
                for (mut request, destination) in done.requests {
                    request.advanced.mask = Some(path.clone());
                    destination.dispatch(self, request, cx);
                }
                if done.current {
                    if publish {
                        self.form.workflow.mask = Some(path.clone());
                    }
                    if let Some(next) = self.mask_editor.saves.after_close.take() {
                        self.discard_editor(cx);
                        next(self, cx);
                    } else if !self.mask_editor.active {
                        self.discard_editor(cx);
                    }
                }
            }
            Err(error) if done.current || !unused => {
                for (_, destination) in done.requests {
                    destination.cancel(self);
                }
                if done.current {
                    self.mask_editor.saves.after_close = None;
                }
                self.notify_error(error.clone());
            }
            Err(_) => {}
        }
        if !done.current {
            self.schedule_mask_save(cx);
        }
        cx.notify();
        unused
    }

    fn discard_editor(&mut self, cx: &mut Context<Self>) {
        self.form.mask_job = self.form.mask_job.wrapping_add(1);
        if self.mask_editor.canvas.is_some() {
            let images = self.mask_editor.reset_canvas();
            cx.defer(move |cx| {
                for image in images.into_iter().flatten() {
                    cx.drop_image(image, None);
                }
            });
            cx.notify();
        }
    }

    pub(in crate::ui) fn close_mask_editor(&mut self, cx: &mut Context<Self>) {
        // Another close click must not replace a pending picker or replay.
        if self.mask_editor.saves.after_close.is_none() {
            self.after_mask_close(cx, |_, _| {});
        }
    }

    pub(in crate::ui::state) fn after_mask_close_in(
        &mut self,
        w: &Window,
        cx: &mut Context<Self>,
        next: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let window = w.window_handle();
        self.after_mask_close(cx, move |_, cx| {
            let studio = cx.weak_entity();
            cx.defer(move |cx| {
                let _ = window.update(cx, |_, w, cx| {
                    let _ = studio.update(cx, |u, cx| next(u, w, cx));
                });
            });
        });
    }

    // Follow later strokes through release. On error keep the editor open and
    // drop the transition, not the canvas. A newer transition supersedes it.
    pub(in crate::ui) fn after_mask_close(
        &mut self,
        cx: &mut Context<Self>,
        next: impl FnOnce(&mut Self, &mut Context<Self>) + 'static,
    ) {
        if !self.mask_editor.unsaved {
            self.discard_editor(cx);
            next(self, cx);
        } else if self.mask_editor.canvas.is_none() {
            self.notify_error(tr!("mask.invalid_canvas"));
            cx.notify();
        } else {
            self.mask_editor.saves.after_close = Some(Box::new(next));
            self.release_brush(cx);
        }
    }

    // Compound gallery shortcuts synchronously set other fields after mode().
    // Hide the old editor, retaining the draft until its last write succeeds.
    pub(in crate::ui::state) fn suspend_brush(&mut self, cx: &mut Context<Self>) {
        if !self.mask_editor.unsaved {
            self.discard_editor(cx);
            return;
        }
        // A previously suspended, failed draft belongs to the repaint editor.
        // An unrelated family change must not retry it and discard the result.
        if !self.mask_editor.active {
            return;
        }
        self.form.mask_job = self.form.mask_job.wrapping_add(1);
        self.mask_editor.active = false;
        self.mask_editor.preview_epoch = self.mask_editor.preview_epoch.wrapping_add(1);
        self.mask_editor.preview_pending = false;
        self.mask_editor.preview_dirty = true;
        self.mask_editor.saves.after_close = None;
        self.release_brush(cx);
    }
}
