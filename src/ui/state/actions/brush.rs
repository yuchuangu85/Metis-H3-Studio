use super::*;
use crate::repaint::mask::MaskCanvas;
use std::{sync::Arc, time::Duration};

// Binary PGM is a short header plus the original 8-bit plane. GPUI decodes
// it off-thread without a temporary file or a PNG compression pass.
fn preview_image(canvas: &MaskCanvas, renderer: SvgRenderer) -> Result<Arc<RenderImage>, String> {
    let mut bytes = Vec::with_capacity(canvas.data.len() + 32);
    bytes.extend_from_slice(format!("P5\n{} {}\n255\n", canvas.width, canvas.height).as_bytes());
    bytes.extend_from_slice(&canvas.data);
    Image::from_bytes(ImageFormat::Pnm, bytes)
        .to_image_data(renderer)
        .map_err(|e| e.to_string())
}

fn save_stroke(dir: &Path, canvas: &MaskCanvas) -> Result<PathBuf, String> {
    // A foreground submit can race a background save of the same revision.
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let path = dir.join("auto-masks").join(format!(
        "brush-{}-{}-{}.png",
        chrono::Local::now().format("%Y%m%d-%H%M%S-%9f"),
        std::process::id(),
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    canvas.save_png(&path)?;
    Ok(path)
}

impl MaskEditorState {
    fn mask_point(&self, x: f32, y: f32) -> Option<(f32, f32)> {
        let canvas = self.canvas.as_ref()?;
        let [origin_x, origin_y, width, height] = self.bounds.get();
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

    fn paint(&mut self, x: f32, y: f32, start: bool) -> bool {
        if !self.active || (!start && self.drag.is_none()) {
            return false;
        }
        let Some((nx, ny)) = self.mask_point(x, y) else {
            return false;
        };
        let Some(canvas) = self.canvas.as_mut() else {
            return false;
        };
        let value = if self.erase { 0 } else { 255 };
        if !start && let Some((lx, ly)) = self.drag {
            canvas.paint_stroke(lx, ly, nx, ny, self.radius, value, self.feather);
        } else {
            canvas.paint_dot(nx, ny, self.radius, value, self.feather);
        }
        self.drag = Some((nx, ny));
        self.revision = self.revision.wrapping_add(1);
        self.unsaved = true;
        self.preview_dirty = true;
        true
    }

    fn begin_preview(&mut self) -> Option<u64> {
        if !self.active || self.preview_pending || !self.preview_dirty {
            return None;
        }
        self.preview_pending = true;
        Some(self.preview_epoch)
    }

    fn snapshot(&mut self, epoch: u64) -> Option<MaskCanvas> {
        if epoch != self.preview_epoch || !self.active {
            return None;
        }
        self.preview_dirty = false;
        self.canvas.clone()
    }

    fn finish_preview(&mut self, epoch: u64) -> bool {
        if epoch != self.preview_epoch || !self.active {
            return false;
        }
        self.preview_pending = false;
        true
    }

    // Hand the two atlas entries back to the UI before invalidating the canvas.
    fn reset_canvas(&mut self) -> [Option<Arc<RenderImage>>; 2] {
        let images = [self.background.take(), self.preview.take()];
        self.preview_epoch = self.preview_epoch.wrapping_add(1);
        self.preview_pending = false;
        self.preview_dirty = false;
        self.active = false;
        self.drag = None;
        self.source_key = None;
        self.canvas = None;
        images
    }

    fn begin_save(&mut self) -> Option<(u64, MaskCanvas)> {
        if self.save_pending || self.drag.is_some() || !self.unsaved {
            return None;
        }
        let canvas = self.canvas.clone()?;
        self.save_pending = true;
        Some((self.revision, canvas))
    }

    fn finish_save(
        &mut self,
        revision: u64,
        result: Result<PathBuf, String>,
    ) -> Result<Option<PathBuf>, String> {
        self.save_pending = false;
        if self.revision != revision || !self.unsaved {
            // This file was never published to a form, board or queue.
            if let Ok(path) = result {
                let _ = std::fs::remove_file(path);
            }
            return Ok(None);
        }
        let path = result?;
        self.unsaved = false;
        Ok(Some(path))
    }

    // Consumers that need an immutable file *now* must never read a stale mask.
    // Only publish an immutable path after ImageIO has finalized the full mask.
    // A failed write ends the drag but keeps the dirty canvas for another try.
    fn commit(&mut self, dir: &Path) -> Result<Option<PathBuf>, String> {
        self.drag = None;
        if !self.unsaved {
            return Ok(None);
        }
        let canvas = self
            .canvas
            .as_ref()
            .ok_or_else(|| tr!("mask.invalid_canvas").to_string())?;
        let path = save_stroke(dir, canvas)?;
        self.unsaved = false;
        Ok(Some(path))
    }
}

impl Studio {
    pub(in crate::ui) fn close_mask_editor(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.mask_editor_end(cx) {
            return false;
        }
        // Also invalidate editor preparation and other pending mask producers.
        self.form.mask_job = self.form.mask_job.wrapping_add(1);
        if self.mask_editor.active {
            let images = self.mask_editor.reset_canvas();
            cx.defer(move |cx| {
                for image in images.into_iter().flatten() {
                    cx.drop_image(image, None);
                }
            });
            cx.notify();
        }
        true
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
        let closing =
            self.mask_editor.active && self.mask_editor.source_key.as_ref() == Some(&source);
        if !self.close_mask_editor(cx) || closing {
            return;
        }
        let token = self.form.mask_job;
        let (width, height) = self.mask_canvas_size(cx);
        let existing = self.form.workflow.mask.clone();
        let renderer = cx.svg_renderer();
        let watched = source.clone();
        self.notify_notice(tr!("mask.preparing"));
        let job = cx.background_executor().spawn(async move {
            let bytes = crate::repaint::mask::prepare_background(&source, width, height)?;
            let background = Image::from_bytes(ImageFormat::Pnm, bytes)
                .to_image_data(renderer.clone())
                .map_err(|e| e.to_string())?;
            let canvas = match existing {
                Some(path) => crate::repaint::mask::load_grayscale(&path, width, height)?,
                None => MaskCanvas::new(width, height),
            };
            let preview = preview_image(&canvas, renderer)?;
            Ok::<_, String>((canvas, background, preview))
        });
        cx.spawn(async move |this, cx| {
            let result = job.await;
            let _ = this.update(cx, |u, cx| {
                if u.form.mask_job != token
                    || u.form.mode != Mode::Repaint
                    || u.form.workflow.source.as_deref() != Some(watched.as_path())
                    || u.mask_canvas_size(cx) != (width, height)
                {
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

    // Coalesce moves before copying the canvas. Only one frame can be in flight;
    // moves during decode request one more snapshot, including the last stroke.
    fn schedule_mask_preview(&mut self, cx: &mut Context<Self>) {
        let Some(epoch) = self.mask_editor.begin_preview() else {
            return;
        };
        let frame = cx.background_executor().timer(Duration::from_millis(16));
        let renderer = cx.svg_renderer();
        cx.spawn(async move |this, cx| {
            frame.await;
            let Ok(Some(snapshot)) = this.update(cx, |u, _| u.mask_editor.snapshot(epoch)) else {
                return;
            };
            let result = cx
                .background_executor()
                .spawn(async move { preview_image(&snapshot, renderer) })
                .await;
            let _ = this.update(cx, |u, cx| {
                if !u.mask_editor.finish_preview(epoch) {
                    return;
                }
                match result {
                    Ok(image) => {
                        if let Some(old) = u.mask_editor.preview.replace(image) {
                            cx.drop_image(old, None);
                        }
                    }
                    Err(error) => u.notify_error(error),
                }
                u.schedule_mask_preview(cx);
                cx.notify();
            });
        })
        .detach();
    }

    pub(in crate::ui) fn mask_editor_down(&mut self, x: f32, y: f32, cx: &mut Context<Self>) {
        if self.mask_editor.paint(x, y, true) {
            self.schedule_mask_preview(cx);
        }
    }

    pub(in crate::ui) fn mask_editor_move(&mut self, x: f32, y: f32, cx: &mut Context<Self>) {
        if self.mask_editor.paint(x, y, false) {
            self.schedule_mask_preview(cx);
        }
    }

    pub(in crate::ui) fn release_brush(&mut self, cx: &mut Context<Self>) {
        self.mask_editor.drag = None;
        self.schedule_mask_save(cx);
    }

    fn schedule_mask_save(&mut self, cx: &mut Context<Self>) {
        let Some((revision, canvas)) = self.mask_editor.begin_save() else {
            return;
        };
        let dir = self.state_dir.clone();
        let save = cx
            .background_executor()
            .spawn(async move { save_stroke(&dir, &canvas) });
        cx.spawn(async move |this, cx| {
            let result = save.await;
            let _ = this.update(cx, |u, cx| {
                match u.mask_editor.finish_save(revision, result) {
                    Ok(Some(path)) => u.form.workflow.mask = Some(path),
                    Ok(None) => return u.schedule_mask_save(cx),
                    Err(error) => u.notify_error(error),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(in crate::ui) fn mask_editor_end(&mut self, cx: &mut Context<Self>) -> bool {
        match self.mask_editor.commit(&self.state_dir) {
            Ok(None) => return true,
            Ok(Some(path)) => self.form.workflow.mask = Some(path),
            Err(error) => {
                self.notify_error(error);
                cx.notify();
                return false;
            }
        }
        cx.notify();
        true
    }
}

#[cfg(test)]
mod tests;
