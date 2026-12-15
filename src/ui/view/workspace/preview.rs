use super::*;

impl Studio {
    fn viewer_meta(&self, job: &Job) -> String {
        let request = &job.request;
        if request.mode.upscale() || request.mode == Mode::RefModBake {
            return Self::job_specs(job);
        }
        let aspect = aspect_ratio_label(request.width, request.height);
        let dimensions = format!("{} × {}", request.width, request.height);
        if backend::image_output(request) {
            format!("{dimensions} · {aspect}")
        } else {
            let fps = if self.preview_video.is_some() {
                self.preview_video_fps
            } else {
                24.0
            };
            format!("{dimensions} · {aspect} · {:.0} fps", fps.max(1.0))
        }
    }

    /// Keep the inline AVPlayer attached to exactly the video shown in the
    /// preview. Frames are pulled while playing; metadata follows the player
    /// so the transport never crosses files.
    pub(crate) fn sync_preview_video(&mut self, window: &mut Window) {
        let target = if matches!(self.page, Page::Create | Page::Board) {
            self.preview_job()
                .as_ref()
                .and_then(|job| video_output(job).map(|path| (path, video_duration_hint(job))))
        } else {
            None
        };
        let same_target = match (&target, &self.preview_video_path) {
            (Some((path, _)), Some(current)) => path == current,
            (None, None) => true,
            _ => false,
        };
        if !same_target {
            self.stop_preview_video();
            if let Some((path, hint)) = target {
                self.preview_video_path = Some(path);
                self.preview_video_duration = hint;
                self.preview_video_fps = 24.0;
                self.preview_video_time = 0.0;
            }
        }
        if self.preview_video_path.is_none() {
            return;
        }
        let Some(player) = self.preview_video.as_ref() else {
            return;
        };
        let duration = player.duration();
        if duration.is_finite() && duration > 0.0 {
            self.preview_video_duration = duration;
        }
        let fps = player.fps();
        if fps.is_finite() && fps > 0.0 {
            self.preview_video_fps = fps;
        }
        if player.failed() {
            self.preview_video = None;
            self.preview_video_frame = None;
            self.preview_video_playing = false;
            self.preview_video_time = 0.0;
            self.preview_video_refresh = 0;
            self.notice = tr!("ui.video_failed").into();
            return;
        }
        if player.ended() {
            self.preview_video_playing = false;
            if self.preview_video_duration > 0.0 {
                self.preview_video_time = self.preview_video_duration;
            }
            return;
        }
        if self.preview_video_playing {
            let time = player.time();
            if time.is_finite() {
                self.preview_video_time = time;
            }
            if let Some(frame) = player.next_frame() {
                self.preview_video_frame = Some(frame);
            }
            window.request_animation_frame();
        } else if self.preview_video_refresh > 0 {
            let target = self.preview_video_time;
            if let Some(frame) = player.frame_at(target) {
                self.preview_video_frame = Some(frame);
                self.preview_video_refresh = 0;
            } else {
                self.preview_video_refresh -= 1;
                if self.preview_video_refresh > 0 {
                    window.request_animation_frame();
                }
            }
        }
    }

    pub(crate) fn stop_preview_video(&mut self) {
        self.preview_video = None;
        self.preview_video_path = None;
        self.preview_video_frame = None;
        self.preview_video_playing = false;
        self.preview_video_time = 0.0;
        self.preview_video_duration = 0.0;
        self.preview_video_fps = 24.0;
        self.preview_video_refresh = 0;
        self.preview_maximized = false;
    }

    fn ensure_preview_player(&mut self) -> bool {
        if self.preview_video.is_some() {
            return true;
        }
        let Some(path) = self.preview_video_path.clone() else {
            return false;
        };
        let Some(player) = crate::video::Player::open(&path) else {
            self.notice = tr!("ui.video_failed").into();
            return false;
        };
        player.set_muted(self.preview_video_muted);
        let duration = player.duration();
        if duration.is_finite() && duration > 0.0 {
            self.preview_video_duration = duration;
        }
        let fps = player.fps();
        if fps.is_finite() && fps > 0.0 {
            self.preview_video_fps = fps;
        }
        self.preview_video = Some(player);
        true
    }

    fn toggle_preview_video(&mut self, cx: &mut Context<Self>) {
        if !self.ensure_preview_player() {
            cx.notify();
            return;
        }
        if self.preview_video_playing {
            if let Some(player) = self.preview_video.as_ref() {
                let time = player.time();
                if time.is_finite() {
                    self.preview_video_time = time;
                }
                player.pause();
            }
            self.preview_video_playing = false;
        } else if let Some(player) = self.preview_video.as_ref() {
            if player.ended() {
                player.seek(0.0);
                self.preview_video_time = 0.0;
                self.preview_video_frame = None;
                self.preview_video_refresh = 0;
            }
            player.play();
            self.preview_video_playing = true;
        }
        cx.notify();
    }

    fn preview_seek_fraction(&mut self, fraction: f32, cx: &mut Context<Self>) {
        if !self.ensure_preview_player() {
            cx.notify();
            return;
        }
        let duration = if self.preview_video_duration > 0.0 {
            self.preview_video_duration
        } else {
            self.preview_video
                .as_ref()
                .map_or(0.0, |player| player.duration())
        };
        if duration <= 0.0 {
            self.preview_video_refresh = 16;
            cx.notify();
            return;
        }
        let target = (fraction.clamp(0.0, 1.0) as f64) * duration;
        if let Some(player) = self.preview_video.as_ref() {
            player.seek(target);
        }
        self.preview_video_time = target;
        if !self.preview_video_playing {
            self.preview_video_refresh = 24;
        }
        cx.notify();
    }

    fn preview_step_frame(&mut self, direction: i32, cx: &mut Context<Self>) {
        if !self.ensure_preview_player() {
            cx.notify();
            return;
        }
        let fps = if self.preview_video_fps > 0.5 {
            self.preview_video_fps
        } else {
            24.0
        };
        if self.preview_video_playing
            && let Some(player) = self.preview_video.as_ref()
        {
            player.pause();
        }
        self.preview_video_playing = false;
        let mut target = self.preview_video_time + direction as f64 / fps;
        if self.preview_video_duration > 0.0 {
            target = target.clamp(0.0, self.preview_video_duration);
        } else {
            target = target.max(0.0);
        }
        if let Some(player) = self.preview_video.as_ref() {
            player.seek(target);
        }
        self.preview_video_time = target;
        self.preview_video_refresh = 24;
        cx.notify();
    }

    fn toggle_preview_mute(&mut self, cx: &mut Context<Self>) {
        self.preview_video_muted = !self.preview_video_muted;
        if let Some(player) = self.preview_video.as_ref() {
            player.set_muted(self.preview_video_muted);
        }
        cx.notify();
    }

    fn toggle_preview_maximized(&mut self, cx: &mut Context<Self>) {
        if self.preview_video_path.is_none() {
            return;
        }
        self.preview_maximized = !self.preview_maximized;
        cx.notify();
    }

    fn viewer_scrub(&self, fraction: f32, cx: &Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let bounds: Rc<Cell<Option<Bounds<Pixels>>>> = Rc::new(Cell::new(None));
        let down = bounds.clone();
        let moving = bounds.clone();
        let remember = bounds.clone();
        div()
            .id("viewer-scrub")
            .relative()
            .h(px(14.))
            .w_full()
            .cursor_pointer()
            .aria_label(tr!("ui.playback_position"))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |u, event: &MouseDownEvent, _, cx| {
                    if let Some(bounds) = down.get() {
                        let width = f32::from(bounds.size.width);
                        if width > 0.0 {
                            let fraction = (f32::from(event.position.x - bounds.origin.x) / width)
                                .clamp(0., 1.);
                            u.preview_seek_fraction(fraction, cx);
                        }
                    }
                }),
            )
            .on_mouse_move(cx.listener(move |u, event: &MouseMoveEvent, _, cx| {
                if !event.dragging() {
                    return;
                }
                if let Some(bounds) = moving.get() {
                    let width = f32::from(bounds.size.width);
                    if width > 0.0 {
                        let fraction =
                            (f32::from(event.position.x - bounds.origin.x) / width).clamp(0., 1.);
                        u.preview_seek_fraction(fraction, cx);
                    }
                }
            }))
            .child(
                div()
                    .absolute()
                    .top(px(5.))
                    .left_0()
                    .right_0()
                    .h(px(4.))
                    .flex()
                    .justify_between()
                    .children(
                        (0..16)
                            .map(|_| div().w(px(1.)).h_full().bg(theme.foreground.opacity(0.16))),
                    ),
            )
            .child(
                div()
                    .absolute()
                    .top(px(6.))
                    .left_0()
                    .right_0()
                    .h(px(2.))
                    .rounded(px(1.))
                    .bg(theme.border),
            )
            .child(
                div()
                    .absolute()
                    .top(px(6.))
                    .left_0()
                    .h(px(2.))
                    .rounded(px(1.))
                    .w(relative(fraction))
                    .bg(theme.link.opacity(0.86)),
            )
            .child(
                div()
                    .absolute()
                    .top(px(2.))
                    .left(relative(fraction))
                    .w(px(1.))
                    .h(px(10.))
                    .bg(theme.link_active),
            )
            .child(
                canvas(
                    move |bounds, _, _| remember.set(Some(bounds)),
                    |_, _, _, _| {},
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            )
    }

    fn viewer_controls(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let duration = self.preview_video_duration.max(0.0);
        let fps = if self.preview_video_fps > 0.5 {
            self.preview_video_fps
        } else {
            24.0
        };
        let time = if self.preview_video_time.is_finite() {
            self.preview_video_time.max(0.0)
        } else {
            0.0
        };
        let time = if duration > 0.0 {
            time.min(duration)
        } else {
            time
        };
        let fraction = if duration > 0.0 {
            (time / duration).clamp(0.0, 1.0) as f32
        } else {
            0.0
        };
        let timecode = div()
            .flex()
            .items_center()
            .gap(px(6.))
            .font_family(theme.mono_font_family.clone())
            .text_size(px(10.5))
            .child(
                div()
                    .text_color(theme.button_secondary_foreground)
                    .child(video_timecode(time, fps)),
            )
            .child(div().text_color(theme.muted_foreground).child("/"))
            .child(
                div()
                    .text_color(theme.muted_foreground)
                    .child(video_timecode(duration, fps)),
            );
        let transport = div()
            .h(px(32.))
            .flex()
            .items_center()
            .gap(px(8.))
            .px(px(12.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .child(timecode),
            )
            .child(
                row()
                    .items_center()
                    .gap(px(5.))
                    .child(transport_icon_button(
                        "viewer-previous-frame",
                        IconName::SkipBack,
                        false,
                        tr!("ui.previous_frame"),
                        cx,
                        |u, _, _, cx| u.preview_step_frame(-1, cx),
                    ))
                    .child(viewer_play_button(
                        self.preview_video_playing,
                        cx,
                        |u, _, _, cx| u.toggle_preview_video(cx),
                    ))
                    .child(transport_icon_button(
                        "viewer-next-frame",
                        IconName::SkipForward,
                        false,
                        tr!("ui.next_frame"),
                        cx,
                        |u, _, _, cx| u.preview_step_frame(1, cx),
                    )),
            )
            .child(
                row()
                    .flex_1()
                    .min_w_0()
                    .justify_end()
                    .gap(px(1.))
                    .child(transport_icon_button(
                        "viewer-volume",
                        if self.preview_video_muted {
                            IconName::VolumeX
                        } else {
                            IconName::Volume
                        },
                        self.preview_video_muted,
                        if self.preview_video_muted {
                            tr!("ui.unmute")
                        } else {
                            tr!("ui.mute")
                        },
                        cx,
                        |u, _, _, cx| u.toggle_preview_mute(cx),
                    ))
                    .child(transport_icon_button(
                        "viewer-maximize",
                        if self.preview_maximized {
                            IconName::Minimize
                        } else {
                            IconName::Maximize
                        },
                        self.preview_maximized,
                        if self.preview_maximized {
                            tr!("ui.restore_preview")
                        } else {
                            tr!("ui.maximize_preview")
                        },
                        cx,
                        |u, _, _, cx| u.toggle_preview_maximized(cx),
                    )),
            );
        div()
            .h(px(50.))
            .flex_shrink_0()
            .flex()
            .flex_col()
            .justify_center()
            .bg(viewer_controls_bg(cx))
            .border_t_1()
            .border_color(theme.border)
            .child(
                div()
                    .mx(px(12.))
                    .w_full()
                    .child(self.viewer_scrub(fraction, cx)),
            )
            .child(transport)
    }

    pub(super) fn viewer_panel(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let job = self.preview_job();
        let video_path = job.as_ref().and_then(video_output);
        let video_current = video_path
            .as_ref()
            .is_some_and(|path| self.preview_video_path.as_deref() == Some(path.as_path()));
        let meta = job
            .as_ref()
            .map(|job| self.viewer_meta(job))
            .unwrap_or_else(|| tr!("ui.no_preview").to_owned());
        let mut stage = div()
            .flex_1()
            .min_h_0()
            .flex()
            .items_center()
            .justify_center()
            .px(px(14.))
            .py(px(10.))
            .bg(viewer_bg(cx));

        if let Some(job) = &job {
            let mut visual = div()
                .relative()
                .size_full()
                .flex()
                .items_center()
                .justify_center();
            if video_current && let Some(frame) = self.preview_video_frame.clone() {
                visual = visual.child(surface(frame).size_full().object_fit(ObjectFit::Contain));
            } else if let Some(file) = poster(job) {
                visual = visual.child(img(file).size_full().object_fit(ObjectFit::Contain));
            } else {
                visual = visual.child(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(7.))
                        .child(glyph(
                            mode_icon(job.request.mode),
                            28.,
                            theme.muted_foreground,
                        ))
                        .child(
                            div()
                                .text_size(px(11.))
                                .text_color(theme.muted_foreground)
                                .child(tr!("ui.viewer_empty")),
                        ),
                );
            }
            stage = stage.child(visual);
        } else {
            stage = stage.child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(7.))
                    .child(glyph(IconName::ImageOff, 28., theme.muted_foreground))
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(theme.muted_foreground)
                            .child(tr!("ui.viewer_empty")),
                    ),
            );
        }

        let open = job.as_ref().and_then(|job| {
            job.output.as_ref().map(|output| {
                (
                    output.clone(),
                    backend::image_output(&job.request),
                    job.request.mode != Mode::RefModBake,
                )
            })
        });

        let mut head = row()
            .h(px(30.))
            .items_stretch()
            .bg(header_bg(cx))
            .border_b_1()
            .border_color(theme.border)
            .pr(px(6.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .px(px(11.))
                    .border_b_2()
                    .border_color(theme.link)
                    .child(
                        div()
                            .text_size(px(11.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(tr!("ui.preview")),
                    ),
            )
            .child(div().flex_1())
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(7.))
                    .text_size(px(10.5))
                    .text_color(theme.muted_foreground)
                    .child(meta),
            );
        if let Some((output, image, true)) = open {
            head = head.child(icon_button(
                "viewer-open",
                IconName::ExternalLink,
                false,
                if image {
                    tr!("ui.view_image")
                } else {
                    tr!("ui.open_in_player")
                },
                cx,
                move |u, _, _, cx| u.open(&output, image, cx),
            ));
        }

        let mut viewer = div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(head)
            .child(stage);
        if video_current {
            viewer = viewer.child(self.viewer_controls(cx));
        }
        viewer
    }

    fn preview_job(&self) -> Option<Job> {
        let (_, jobs) = self.queue.recent_jobs(120, false);
        if let Some(id) = &self.selected_job
            && let Some(job) = jobs.iter().find(|job| &job.id == id)
        {
            return Some(job.clone());
        }
        jobs.into_iter().find(|job| job.status == Status::Done)
    }
}
