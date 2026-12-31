use super::*;

pub(super) fn pause_button(cx: &Context<Studio>, id: impl Into<SharedString>) -> impl IntoElement {
    btn(id, tr!("ui.pause_download"), false, cx, |u, _, cx| {
        u.models.downloads.pause();
        cx.notify()
    })
}

pub(super) fn resume_button(cx: &Context<Studio>, id: impl Into<SharedString>) -> impl IntoElement {
    btn(id, tr!("ui.resume_download"), false, cx, |u, _, cx| {
        if let Err(e) = u.models.downloads.resume() {
            u.notify_error(e);
        }
        cx.notify()
    })
}

pub(super) fn cancel_button(cx: &Context<Studio>, id: impl Into<SharedString>) -> impl IntoElement {
    btn(id, tr!("common.cancel"), false, cx, |u, _, cx| {
        u.models.downloads.cancel();
        cx.notify()
    })
}

impl Studio {
    pub(super) fn download_panel(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let state = self.models.downloads.snapshot();
        let active = state.active;
        let paused = state.paused;
        let msg = state.text;
        let mut body = div().px(px(14.)).py(px(12.)).flex().flex_col().gap(px(9.));
        if active || paused {
            let controls = row().flex_wrap();
            let controls = if active {
                controls.child(pause_button(cx, "pause-download"))
            } else {
                controls.child(resume_button(cx, "resume-download"))
            };
            body = body.child(controls.child(cancel_button(cx, "cancel-download")));
        } else if let Some((root, items)) = &self.models.download_review {
            let root = root.clone();
            let items = items.clone();
            let size = items.iter().map(|e| e.bytes).sum::<u64>();
            body = body.child(label(
                cx,
                tr!(
                    "ui.download_review",
                    root.display(),
                    items.len(),
                    format!("{:.2}", size as f64 / 1e9)
                ),
            ));
            let mut preview = div()
                .rounded(px(6.))
                .border_1()
                .border_color(theme.border)
                .bg(theme.background)
                .p(px(8.))
                .flex()
                .flex_col()
                .gap(px(3.));
            for e in &items {
                preview = preview.child(label(cx, e.path.clone()));
            }
            body = body.child(preview);
            let has_viggle = items
                .iter()
                .any(|e| e.path == backend::VIGGLE || e.path == backend::VIGGLE_EDIT);
            body = body.child(
                row()
                    .flex_wrap()
                    .when(has_viggle, |r| {
                        r.child(btn(
                            "viggle-license",
                            tr!("ui.viggle_license"),
                            false,
                            cx,
                            |_, _, _| {
                                if let Ok(mut c) = Command::new("/usr/bin/open")
                                    .arg("https://huggingface.co/Viggle/Viggle-Remake")
                                    .spawn()
                                {
                                    std::thread::spawn(move || c.wait());
                                }
                            },
                        ))
                    })
                    .child(btn(
                        "download-license",
                        tr!("ui.model_license"),
                        false,
                        cx,
                        |_, _, _| {
                            if let Ok(mut c) = Command::new("/usr/bin/open")
                                .arg(
                                    "https://huggingface.co/MiniMaxAI/MiniMax-H3/blob/main/LICENSE",
                                )
                                .spawn()
                            {
                                std::thread::spawn(move || c.wait());
                            }
                        },
                    ))
                    .child(primary_btn(
                        "confirm-download",
                        tr!("ui.confirm_download"),
                        cx,
                        move |u, _, cx| {
                            u.models.download_review = None;
                            if let Err(e) = u.models.downloads.start(root.clone(), items.clone()) {
                                u.notify_error(e);
                            }
                            cx.notify()
                        },
                    ))
                    .child(btn(
                        "skip-download",
                        tr!("ui.back"),
                        false,
                        cx,
                        |u, _, cx| {
                            u.models.download_review = None;
                            cx.notify()
                        },
                    )),
            );
        }

        let profile = match self.form.mode {
            Mode::TextVideo | Mode::FirstLast | Mode::LongClip if self.form.fast => Some("fasth3"),
            Mode::TextVideo if !self.form.fast => Some("h3"),
            Mode::ViggleSwap if self.form.workflow.viggle_edit => Some("edit"),
            Mode::ViggleSwap => Some("swap"),
            _ => None,
        };
        if !active
            && !paused
            && !self.models.verifying_weights
            && let Some(profile) = profile
        {
            body = body.child(btn(
                "verify-production",
                tr!("ui.verify_weights", @profile = profile),
                false,
                cx,
                move |u, _, cx| u.verify_weights(profile, cx),
            ));
        }
        if self.models.verifying_weights
            && let Some(profile) = profile
        {
            body = body.child(label(
                cx,
                tr!(
                    "state.verifying",
                    @profile = profile,
                    self.settings.models.display()
                ),
            ));
        } else if let Some(result) = &self.models.verify_result {
            body = body.child(label(cx, result.clone()));
        }
        if !msg.is_empty() {
            body = body.child(label(cx, msg))
        };
        settings_section(
            cx,
            IconName::Download,
            tr!("ui.download_status"),
            tr!("ui.download_status_help"),
        )
        .child(body)
    }

    pub(super) fn scoped_download_status_panel(
        &self,
        prefix: &'static str,
        license_button: Option<(&'static str, &'static str)>,
        cx: &Context<Self>,
    ) -> Div {
        let state = self.models.downloads.snapshot();
        let matching = state.progress.as_ref().is_some_and(|p| {
            p.path.starts_with(prefix)
                || (prefix == "ltx/" && crate::ltx::REQUIRED_WEIGHTS.contains(&p.path.as_str()))
        });
        let active = state.active && matching;
        let paused = state.paused && matching;
        let mut body = div().px(px(14.)).py(px(12.)).flex().flex_col().gap(px(9.));
        let mut controls = row().flex_wrap().gap(px(6.));
        if active {
            controls = controls.child(pause_button(cx, format!("pause-scoped-{prefix}")));
        } else if paused {
            controls = controls.child(resume_button(cx, format!("resume-scoped-{prefix}")));
        }
        if active || paused {
            controls = controls.child(cancel_button(cx, format!("cancel-scoped-{prefix}")));
        }
        if let Some((label, url)) = license_button {
            let url = url.to_owned();
            controls = controls.child(btn(
                format!("license-scoped-{prefix}"),
                label,
                false,
                cx,
                move |_, _, _| {
                    if let Ok(mut c) = Command::new("/usr/bin/open").arg(&url).spawn() {
                        std::thread::spawn(move || {
                            let _ = c.wait();
                        });
                    }
                },
            ));
        }
        if active || paused || license_button.is_some() {
            body = body.child(controls);
        }
        let show_text = (matching || (!state.active && !state.paused)) && !state.text.is_empty();
        if show_text {
            body = body.child(label(cx, state.text));
        }
        let show_body = active || paused || license_button.is_some() || show_text;
        if !show_body {
            return div();
        }
        settings_section(
            cx,
            IconName::Download,
            tr!("ui.download_status"),
            if prefix == "ltx/" {
                tr!("ltx.download_status_help")
            } else {
                tr!("ui.download_status_help")
            },
        )
        .child(body)
    }
}
