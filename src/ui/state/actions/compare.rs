use super::*;
use std::sync::Arc;

impl Studio {
    pub(in crate::ui) fn set_compare_mode(
        &mut self,
        mode: CompareMode,
        source: PathBuf,
        cx: &mut Context<Self>,
    ) {
        self.preview.compare = mode;
        cx.notify();
        if mode == CompareMode::Off || crate::tools::is_image_path(&source) {
            self.preview.compare_frame = None;
            return;
        }
        if self
            .preview
            .compare_frame
            .as_ref()
            .is_some_and(|(key, _)| key == &source)
        {
            return;
        }
        // One entity per request. The async task holds only its ID, so even
        // switching A -> B -> A cannot publish a stale result or keep a texture.
        let frame = cx.new(|cx: &mut Context<Option<Arc<RenderImage>>>| {
            cx.on_release(|frame, cx| {
                if let Some(image) = frame.take() {
                    cx.drop_image(image, None);
                }
            })
            .detach();
            None
        });
        let id = frame.entity_id();
        self.preview.compare_frame = Some((source.clone(), frame));
        let renderer = cx.svg_renderer();
        let job = cx.background_executor().spawn(async move {
            let bytes = crate::tools::extract_frame(&source)?;
            Image::from_bytes(ImageFormat::Pnm, bytes)
                .to_image_data(renderer)
                .map_err(|e| e.to_string())
        });
        cx.spawn(async move |this, cx| {
            let result = job.await;
            let _ = this.update(cx, |u, cx| {
                let Some((_, frame)) = &u.preview.compare_frame else {
                    return;
                };
                if frame.entity_id() != id {
                    return;
                }
                match result {
                    Ok(image) => frame.update(cx, |slot, _| *slot = Some(image)),
                    Err(error) => {
                        u.preview.compare_frame = None;
                        u.notify_error(error);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}
