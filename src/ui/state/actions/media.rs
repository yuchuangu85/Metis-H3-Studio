use super::*;

impl Studio {
    fn set_repaint_source(&mut self, path: PathBuf) {
        if !self.form.mode.supports_outpaint(Some(path.as_path())) {
            self.form.workflow.outpaint = false;
        }
        self.form.workflow.source = Some(path);
    }

    fn text_video_drop_warning(&self) -> &'static str {
        match self.form.family {
            ModelFamily::HunyuanVideo15 => tr!("ui.drop_unsupported_hunyuan"),
            ModelFamily::LtxVideo | ModelFamily::Wan22 => tr!("ui.drop_switch_first_last"),
            ModelFamily::H3 => tr!("ui.drop_switch_mode"),
        }
    }

    fn append_references(&mut self, paths: Vec<PathBuf>) {
        let limit = self.form.mode.max_references();
        let remaining = limit.saturating_sub(self.form.refs.len());
        self.form.refs.extend(paths.into_iter().take(remaining));
    }

    fn append_extra_modules(&mut self, paths: Vec<PathBuf>) {
        let remaining = 8usize.saturating_sub(self.form.workflow.extra_modules.len());
        self.form
            .workflow
            .extra_modules
            .extend(paths.into_iter().take(remaining).map(|p| (p, 100)));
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
                | Slot::HunyuanPocketAiModel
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
                            Slot::HunyuanPocketAiModel => s.hunyuan.pocketai_model = p,
                            Slot::Models => {
                                s.models = p;
                                u.models.refresh_patch = true;
                            }
                            Slot::Outputs => s.outputs = p,
                            Slot::Source if u.form.mode != Mode::Repaint => {
                                u.form.workflow.source = Some(p)
                            }
                            Slot::Source | Slot::Mask => u.after_mask_close(cx, move |u, cx| {
                                if matches!(slot, Slot::Source) {
                                    u.set_repaint_source(p);
                                } else {
                                    u.form.workflow.mask = Some(p);
                                }
                                cx.notify();
                            }),
                            Slot::Character => u.form.refs = vec![p],
                            Slot::Helper => u.form.workflow.helper = Some(p),
                            Slot::Modules => u.append_extra_modules(paths),
                            Slot::Weights => {
                                u.form.workflow.weights = Some(p);
                                u.probe_seedvr2_weights(cx);
                            }
                            Slot::First => {
                                u.form.first = Some(p.clone());
                                u.sync_first_frame_resolution(&p, w, cx);
                            }
                            Slot::Last => u.form.last = Some(p),
                            Slot::References => u.append_references(paths),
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
                                | Slot::HunyuanPocketAiModel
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
                if self.form.family.supports_last_frame(self.form.mode)
                    && let Some(p) = paths.get(1)
                {
                    self.form.last = Some(p.clone())
                }
                self.notify_notice(tr!("ui.dropped_keyframes"));
            }
            Mode::Image | Mode::Reference => {
                self.form.refs.extend_from_slice(paths);
                self.notify_notice(tr!("ui.dropped_refs", paths.len()));
            }
            Mode::Repaint | Mode::ViggleSwap | Mode::Replace | Mode::SeedVR2 | Mode::RelayVSR => {
                for (index, p) in paths.iter().enumerate() {
                    let ext = p
                        .extension()
                        .and_then(|s| s.to_str())
                        .unwrap_or("")
                        .to_ascii_lowercase();
                    if self.form.mode == Mode::Repaint
                        && matches!(ext.as_str(), "mp4" | "m4v" | "mov" | "png" | "jpg" | "jpeg")
                    {
                        if self.mask_editor.unsaved {
                            let remaining = paths[index..].to_vec();
                            self.after_mask_close_in(w, cx, move |u, w, cx| {
                                u.drop_media(&remaining, w, cx)
                            });
                            return;
                        }
                        self.close_mask_editor(cx);
                    }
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
                        "mp4" | "m4v" | "mov" => self.set_repaint_source(p.clone()),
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
                self.notify_warning(self.text_video_drop_warning());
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

    pub(in crate::ui) fn use_image_as_endpoint(
        &mut self,
        path: PathBuf,
        first: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.mode(Mode::FirstLast, w, cx);
        if self.form.mode != Mode::FirstLast {
            return;
        }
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
            if self.form.mode != Mode::Reference {
                return;
            }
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
        if self.form.mode != Mode::RefModBake {
            return;
        }
        self.form.workflow.source = None;
        self.form.refs = vec![path];
        self.go_workspace(Page::Create, cx);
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
