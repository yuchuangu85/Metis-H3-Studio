use super::*;

fn remove_unused_mask(path: PathBuf, cx: &Context<Studio>) {
    cx.background_executor()
        .spawn(async move {
            let _ = std::fs::remove_file(path);
        })
        .detach();
}

impl Studio {
    pub(in crate::ui) fn detect_subject_mask(&mut self, face_only: bool, cx: &mut Context<Self>) {
        let Some(source) = self.form.workflow.source.clone() else {
            self.notify_warning(tr!("advanced.03"));
            cx.notify();
            return;
        };
        if self.mask_editor.unsaved {
            self.after_mask_close(cx, move |u, cx| u.detect_subject_mask(face_only, cx));
            return;
        }
        self.close_mask_editor(cx);
        let dir = self.state_dir.join("auto-masks");
        let kind = if face_only { "face" } else { "person" };
        let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S-%3f");
        let out = dir.join(format!("{kind}-{stamp}.png"));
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
                        remove_unused_mask(path.clone(), cx);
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
        if self.mask_editor.unsaved {
            self.after_mask_close(cx, Self::generate_outpaint_mask);
            return;
        }
        self.close_mask_editor(cx);
        let (width, height) = self.mask_canvas_size(cx);
        let out = self.state_dir.join("auto-masks").join(format!(
            "outpaint-{}.png",
            chrono::Local::now().format("%Y%m%d-%H%M%S-%3f")
        ));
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
                        remove_unused_mask(path.clone(), cx);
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
        let (width, height) = self.mask_output_size(cx);
        (width.clamp(32, 4096), height.clamp(32, 4096))
    }

    // The brush texture is capped at 4096; a larger delivery size must still
    // be restored exactly when reopening a suspended draft.
    pub(super) fn mask_output_size(&self, cx: &Context<Self>) -> (u32, u32) {
        let parse = |f: &Entity<InputState>, default: u32| {
            f.read(cx).value().trim().parse::<u32>().unwrap_or(default)
        };
        (parse(&self.form.width, 672), parse(&self.form.height, 384))
    }
}
