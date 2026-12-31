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
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let path = dir.join("auto-masks").join(format!(
        "brush-{}-{}-{}.png",
        chrono::Local::now().format("%Y%m%d-%H%M%S-%9f"),
        std::process::id(),
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    if let Err(error) = canvas.save_png(&path) {
        let _ = std::fs::remove_file(path);
        return Err(error);
    }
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
        self.output_size = None;
        self.canvas = None;
        images
    }
}

mod save;
pub(super) use save::Destination;
pub(in crate::ui::state) use save::Saves;

impl Studio {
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
        if closing {
            self.close_mask_editor(cx);
            return;
        }
        if self.mask_editor.unsaved {
            self.after_mask_close(cx, Self::toggle_mask_editor);
            return;
        }
        self.close_mask_editor(cx);
        let token = self.form.mask_job;
        let output_size = self.mask_output_size(cx);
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
                    || u.mask_output_size(cx) != output_size
                {
                    return;
                }
                match result {
                    Ok((canvas, background, preview)) => {
                        u.mask_editor.canvas = Some(canvas);
                        u.mask_editor.background = Some(background);
                        u.mask_editor.preview = Some(preview);
                        u.mask_editor.source_key = Some(watched);
                        u.mask_editor.output_size = Some(output_size);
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
    pub(in crate::ui::state) fn schedule_mask_preview(&mut self, cx: &mut Context<Self>) {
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
}

#[cfg(test)]
mod tests;
