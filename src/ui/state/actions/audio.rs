use super::*;

impl Studio {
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
        if self.form.mode != Mode::Reference {
            return;
        }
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
}
