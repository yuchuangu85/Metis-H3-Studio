use super::*;

struct ImageDragGhost;
impl Render for ImageDragGhost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

fn image_scrollbars(handle: &ScrollHandle) -> Div {
    div().absolute().inset_0().child(
        Scrollbar::new(handle)
            .id("image-scrollbars")
            .mode(ScrollbarMode::Always)
            .viewport_from_layout()
            .styles(thin_scrollbar_styles),
    )
}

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
            let fps = if self.preview.player.is_some() {
                self.preview.fps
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
        let target = if matches!(self.workspace.page, Page::Create | Page::Board) {
            self.preview_job()
                .and_then(|job| video_output(job).map(|path| (path, video_duration_hint(job))))
        } else {
            None
        };
        self.preview.set_target(target);
        if self.preview.path.is_none() {
            return;
        }
        let Some(player) = self.preview.player.as_ref() else {
            return;
        };
        let duration = player.duration();
        if duration.is_finite() && duration > 0.0 {
            self.preview.duration = duration;
        }
        let fps = player.fps();
        if fps.is_finite() && fps > 0.0 {
            self.preview.fps = fps;
        }
        if player.failed() {
            self.preview.player = None;
            self.preview.frame = None;
            self.preview.playing = false;
            self.preview.time = 0.0;
            self.preview.refresh = 0;
            self.notify_error(tr!("ui.video_failed"));
            return;
        }
        if player.ended() {
            self.preview.playing = false;
            if self.preview.duration > 0.0 {
                self.preview.time = self.preview.duration;
            }
            return;
        }
        if self.preview.playing {
            let time = player.time();
            if time.is_finite() {
                self.preview.time = time;
            }
            if let Some(frame) = player.next_frame() {
                self.preview.frame = Some(frame);
            }
            window.request_animation_frame();
        } else if self.preview.refresh > 0 {
            let target = self.preview.time;
            if let Some(frame) = player.frame_at(target) {
                self.preview.frame = Some(frame);
                self.preview.refresh = 0;
            } else {
                self.preview.refresh -= 1;
                if self.preview.refresh > 0 {
                    window.request_animation_frame();
                }
            }
        }
    }

    fn ensure_preview_player(&mut self) -> bool {
        if self.preview.player.is_some() {
            return true;
        }
        let Some(path) = self.preview.path.clone() else {
            return false;
        };
        let Some(player) = crate::video::Player::open(&path) else {
            self.notify_error(tr!("ui.video_failed"));
            return false;
        };
        player.set_muted(self.preview.muted);
        let duration = player.duration();
        if duration.is_finite() && duration > 0.0 {
            self.preview.duration = duration;
        }
        let fps = player.fps();
        if fps.is_finite() && fps > 0.0 {
            self.preview.fps = fps;
        }
        self.preview.player = Some(player);
        true
    }

    fn toggle_preview_video(&mut self, cx: &mut Context<Self>) {
        if !self.ensure_preview_player() {
            cx.notify();
            return;
        }
        if self.preview.playing {
            if let Some(player) = self.preview.player.as_ref() {
                let time = player.time();
                if time.is_finite() {
                    self.preview.time = time;
                }
                player.pause();
            }
            self.preview.playing = false;
        } else if let Some(player) = self.preview.player.as_ref() {
            if player.ended() {
                player.seek(0.0);
                self.preview.time = 0.0;
                self.preview.frame = None;
                self.preview.refresh = 0;
            }
            player.play();
            self.preview.playing = true;
        }
        cx.notify();
    }

    fn preview_seek_fraction(&mut self, fraction: f32, cx: &mut Context<Self>) {
        if !self.ensure_preview_player() {
            cx.notify();
            return;
        }
        let duration = if self.preview.duration > 0.0 {
            self.preview.duration
        } else {
            self.preview
                .player
                .as_ref()
                .map_or(0.0, |player| player.duration())
        };
        if duration <= 0.0 {
            self.preview.refresh = 16;
            cx.notify();
            return;
        }
        let target = (fraction.clamp(0.0, 1.0) as f64) * duration;
        if let Some(player) = self.preview.player.as_ref() {
            player.seek(target);
        }
        self.preview.time = target;
        if !self.preview.playing {
            self.preview.refresh = 24;
        }
        cx.notify();
    }

    fn preview_step_frame(&mut self, direction: i32, cx: &mut Context<Self>) {
        if !self.ensure_preview_player() {
            cx.notify();
            return;
        }
        let fps = if self.preview.fps > 0.5 {
            self.preview.fps
        } else {
            24.0
        };
        if self.preview.playing
            && let Some(player) = self.preview.player.as_ref()
        {
            player.pause();
        }
        self.preview.playing = false;
        let mut target = self.preview.time + direction as f64 / fps;
        if self.preview.duration > 0.0 {
            target = target.clamp(0.0, self.preview.duration);
        } else {
            target = target.max(0.0);
        }
        if let Some(player) = self.preview.player.as_ref() {
            player.seek(target);
        }
        self.preview.time = target;
        self.preview.refresh = 24;
        cx.notify();
    }

    fn toggle_preview_mute(&mut self, cx: &mut Context<Self>) {
        self.preview.muted = !self.preview.muted;
        if let Some(player) = self.preview.player.as_ref() {
            player.set_muted(self.preview.muted);
        }
        cx.notify();
    }

    fn toggle_preview_maximized(&mut self, cx: &mut Context<Self>) {
        let still_image = self
            .preview_job()
            .and_then(still_image_output)
            .is_some_and(|path| path.is_file());
        if self.preview.path.is_none() && !still_image {
            return;
        }
        self.preview.maximized = !self.preview.maximized;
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
        let duration = self.preview.duration.max(0.0);
        let fps = if self.preview.fps > 0.5 {
            self.preview.fps
        } else {
            24.0
        };
        let time = if self.preview.time.is_finite() {
            self.preview.time.max(0.0)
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
                        self.preview.playing,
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
                        if self.preview.muted {
                            IconName::VolumeX
                        } else {
                            IconName::Volume
                        },
                        self.preview.muted,
                        if self.preview.muted {
                            tr!("ui.unmute")
                        } else {
                            tr!("ui.mute")
                        },
                        cx,
                        |u, _, _, cx| u.toggle_preview_mute(cx),
                    ))
                    .child(self.viewer_maximize_button(cx)),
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

    fn viewer_maximize_button(&self, cx: &Context<Self>) -> impl IntoElement {
        transport_icon_button(
            "viewer-maximize",
            if self.preview.maximized {
                IconName::Minimize
            } else {
                IconName::Maximize
            },
            self.preview.maximized,
            if self.preview.maximized {
                tr!("ui.restore_preview")
            } else {
                tr!("ui.maximize_preview")
            },
            cx,
            |u, _, _, cx| u.toggle_preview_maximized(cx),
        )
    }

    fn set_image_zoom(&mut self, path: &Path, zoom: f32, cx: &mut Context<Self>) {
        self.preview.set_image_zoom(path, zoom);
        cx.notify();
    }

    fn zoom_image_by(&mut self, path: &Path, factor: f32, cx: &mut Context<Self>) {
        let zoom = self.preview.image_zoom(path) * factor;
        self.set_image_zoom(path, zoom, cx);
    }

    fn start_image_drag(&mut self, path: &Path, x: f32, y: f32) {
        self.preview.prepare_image(path);
        self.preview.image_drag = Some((x, y));
    }

    fn move_image_drag(&mut self, path: &Path, x: f32, y: f32, cx: &mut Context<Self>) {
        if self.preview.image_zoom(path) <= 1. {
            self.preview.image_drag = Some((x, y));
            return;
        }
        let Some((last_x, last_y)) = self.preview.image_drag else {
            self.preview.image_drag = Some((x, y));
            return;
        };
        let width = self.preview.image_width.get();
        let height = self.preview.image_height.get();
        if width > 0. && height > 0. {
            self.preview
                .pan_image(path, (x - last_x) / width, (y - last_y) / height);
            self.preview.image_drag = Some((x, y));
            cx.notify();
        }
    }

    fn end_image_drag(&mut self, cx: &mut Context<Self>) {
        if self.preview.image_drag.take().is_some() {
            cx.notify();
        }
    }

    fn image_zoom_slider(&self, path: &Path, zoom: f32, cx: &Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let max = crate::ui::state::IMAGE_ZOOM_MAX;
        let fraction = ((zoom - 1.) / (max - 1.)).clamp(0., 1.);
        let bounds: Rc<Cell<Option<Bounds<Pixels>>>> = Rc::new(Cell::new(None));
        let down = bounds.clone();
        let moving = bounds.clone();
        let remember = bounds.clone();
        let down_path = path.to_path_buf();
        let moving_path = path.to_path_buf();
        div()
            .id("image-zoom-slider")
            .relative()
            .w(px(96.))
            .h(px(18.))
            .flex_shrink_0()
            .cursor_pointer()
            .aria_label(tr!("ui.zoom"))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |u, event: &MouseDownEvent, _, cx| {
                    if let Some(bounds) = down.get() {
                        let width = f32::from(bounds.size.width);
                        if width > 0. {
                            let fraction = (f32::from(event.position.x - bounds.origin.x) / width)
                                .clamp(0., 1.);
                            u.set_image_zoom(&down_path, 1. + fraction * (max - 1.), cx);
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
                    if width > 0. {
                        let fraction =
                            (f32::from(event.position.x - bounds.origin.x) / width).clamp(0., 1.);
                        u.set_image_zoom(&moving_path, 1. + fraction * (max - 1.), cx);
                    }
                }
            }))
            .child(
                div()
                    .absolute()
                    .top(px(8.))
                    .left_0()
                    .right_0()
                    .h(px(2.))
                    .rounded_full()
                    .bg(theme.border),
            )
            .child(
                div()
                    .absolute()
                    .top(px(8.))
                    .left_0()
                    .h(px(2.))
                    .rounded_full()
                    .w(relative(fraction))
                    .bg(theme.link),
            )
            .child(
                div()
                    .absolute()
                    .top(px(4.))
                    .left(px(fraction * 96. - 4.))
                    .size(px(10.))
                    .rounded_full()
                    .bg(theme.link),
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

    /// Still images have no transport, but keep the same footer and maximize
    /// affordance as video previews, plus zoom and pan controls.
    fn image_viewer_controls(&self, path: &Path, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let zoom = self.preview.image_zoom(path);
        let zoom_out_path = path.to_path_buf();
        let zoom_in_path = path.to_path_buf();
        div()
            .h(px(50.))
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_end()
            .gap(px(4.))
            .px(px(12.))
            .bg(viewer_controls_bg(cx))
            .border_t_1()
            .border_color(theme.border)
            .child(transport_icon_button(
                "image-zoom-out",
                IconName::ZoomOut,
                false,
                tr!("ui.zoom_out"),
                cx,
                move |u, _, _, cx| u.zoom_image_by(&zoom_out_path, 1. / 1.25, cx),
            ))
            .child(
                div()
                    .w(px(34.))
                    .text_size(px(10.))
                    .text_color(theme.muted_foreground)
                    .text_center()
                    .child(format!("{:.0}%", zoom * 100.)),
            )
            .child(transport_icon_button(
                "image-zoom-in",
                IconName::ZoomIn,
                false,
                tr!("ui.zoom_in"),
                cx,
                move |u, _, _, cx| u.zoom_image_by(&zoom_in_path, 1.25, cx),
            ))
            .child(self.image_zoom_slider(path, zoom, cx))
            .child(self.viewer_maximize_button(cx))
    }

    pub(super) fn viewer_panel(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let job = self.preview_job();
        let video_path = job.and_then(video_output);
        let video_current = video_path
            .as_ref()
            .is_some_and(|path| self.preview.path.as_deref() == Some(path.as_path()));
        let still_image = job
            .and_then(still_image_output)
            .filter(|file| file.is_file());
        let meta = job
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

        if let Some(job) = job {
            let mut visual = div()
                .relative()
                .size_full()
                .flex()
                .items_center()
                .justify_center();
            if video_current && let Some(frame) = self.preview.frame.clone() {
                visual = visual.child(surface(frame).size_full().object_fit(ObjectFit::Contain));
            } else if let Some(file) = &still_image {
                let zoom = self.preview.image_zoom(file);
                let drag_path = file.clone();
                let drag_value = file.clone();
                let move_path = file.clone();
                let width = self.preview.image_width.clone();
                let height = self.preview.image_height.clone();
                let zoomed = div()
                    .id("image-preview-viewport")
                    .relative()
                    .size_full()
                    .overflow_scroll()
                    .track_scroll(&self.preview.image_scroll)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |u, event: &MouseDownEvent, _, _| {
                            u.start_image_drag(
                                &drag_path,
                                f32::from(event.position.x),
                                f32::from(event.position.y),
                            );
                        }),
                    )
                    .on_drag(drag_value, |_, _, _, cx| cx.new(|_| ImageDragGhost))
                    .on_drag_move::<PathBuf>(cx.listener(
                        move |u, event: &DragMoveEvent<PathBuf>, _, cx| {
                            u.move_image_drag(
                                &move_path,
                                f32::from(event.event.position.x),
                                f32::from(event.event.position.y),
                                cx,
                            );
                        },
                    ))
                    .on_mouse_up(
                        MouseButton::Left,
                        cx.listener(|u, _, _, cx| u.end_image_drag(cx)),
                    )
                    .on_prepaint(move |layout, _, _| {
                        width.set(f32::from(layout.size.width));
                        height.set(f32::from(layout.size.height));
                    })
                    .child(
                        div()
                            .relative()
                            .flex()
                            .items_center()
                            .justify_center()
                            .flex_shrink_0()
                            .w(relative(zoom))
                            .h(relative(zoom))
                            .child(img(file.clone()).size_full().object_fit(ObjectFit::Contain)),
                    );
                visual = visual.child(zoomed);
                if zoom > 1. {
                    visual = visual.child(image_scrollbars(&self.preview.image_scroll));
                }
            } else if let Some(file) = self.jobs.snapshot.poster(job) {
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

        let open = job.and_then(|job| {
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
        } else if still_image.is_some() {
            viewer = viewer.child(self.image_viewer_controls(still_image.as_deref().unwrap(), cx));
        }
        viewer
    }

    fn preview_job(&self) -> Option<&Job> {
        self.jobs
            .snapshot
            .preview(self.jobs.selected_job.as_deref())
    }
}
