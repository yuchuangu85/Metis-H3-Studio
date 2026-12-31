use super::*;

impl Studio {
    /// Keep the inline AVPlayer attached to exactly the video shown in the
    /// preview. Frames are pulled while playing; metadata follows the player
    /// so the transport never crosses files.
    pub(crate) fn sync_preview_video(&mut self) {
        let target = if matches!(self.workspace.page, Page::Create | Page::Board) {
            self.preview_job()
                .and_then(|job| video_output(job).map(|path| (path, video_duration_hint(job))))
        } else {
            None
        };
        let changed = target.map(|(path, _)| path) != self.preview.path.as_ref();
        if changed {
            self.preview
                .set_target(target.map(|(path, duration)| (path.clone(), duration)));
        }
        if self.preview.path.is_none() {
            return;
        }
        // Decode a full-resolution opening frame instead of leaving the 320px
        // sidebar poster stretched over the preview until the user presses play.
        // Only on a target change, so a failed player is not retried every frame.
        if changed {
            if !self.ensure_preview_player() {
                return;
            }
            self.preview.refresh = 24;
        }
        if self.mask_editor_visible() {
            self.preview.set_covered(true);
        }
    }

    pub(in crate::ui::view::workspace) fn refresh_preview_frame(&mut self, cx: &mut Context<Self>) {
        self.preview.refresh_metadata();
        let Some(player) = self.preview.player.as_ref() else {
            return;
        };
        if player.failed() {
            self.preview.player = None;
            self.preview.frame = None;
            self.preview.playing = false;
            self.preview.time = 0.0;
            self.preview.refresh = 0;
            self.notify_error(tr!("ui.video_failed"));
            let owner = cx.weak_entity();
            cx.defer(move |cx| {
                let _ = owner.update(cx, |_, cx| cx.notify());
            });
            return;
        }
        if player.ended() {
            self.preview.playing = false;
            self.preview.refresh = 0;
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
                if let Some(stats) = &mut self.frame_stats {
                    stats.received_frame();
                }
                self.preview.frame = Some(frame);
            }
        } else if self.preview.refresh > 0 {
            let target = self.preview.time;
            if let Some(frame) = player.frame_at(target) {
                self.preview.frame = Some(frame);
                self.preview.refresh = 0;
            } else {
                self.preview.refresh -= 1;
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
            if self.preview.video_visible() {
                player.play();
            }
            self.preview.playing = true;
        }
        self.panels.playback_changed(cx);
    }

    fn preview_seek_fraction(&mut self, fraction: f32, cx: &mut Context<Self>) {
        if !self.ensure_preview_player() {
            cx.notify();
            return;
        }
        self.preview.refresh_metadata();
        let duration = self.preview.duration;
        if duration <= 0.0 {
            self.preview.refresh = 16;
            self.panels.playback_changed(cx);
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
        self.panels.playback_changed(cx);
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
        self.panels.playback_changed(cx);
    }

    fn toggle_preview_mute(&mut self, cx: &mut Context<Self>) {
        self.preview.muted = !self.preview.muted;
        if let Some(player) = self.preview.player.as_ref() {
            player.set_muted(self.preview.muted);
        }
        self.panels.playback_changed(cx);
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
                    if let Some(fraction) = slider_fraction(down.get(), event.position.x) {
                        u.preview_seek_fraction(fraction, cx);
                    }
                }),
            )
            .on_mouse_move(cx.listener(move |u, event: &MouseMoveEvent, _, cx| {
                if !event.dragging() {
                    return;
                }
                if let Some(fraction) = slider_fraction(moving.get(), event.position.x) {
                    u.preview_seek_fraction(fraction, cx);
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

    pub(super) fn viewer_controls(&self, cx: &Context<Self>) -> Div {
        #[cfg(test)]
        self.renders.playback.set(self.renders.playback.get() + 1);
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
        let timecode = self.preview_timecode(time, duration, fps, cx);
        let transport = self.preview_transport(timecode, cx);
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

    fn preview_transport(&self, timecode: Div, cx: &Context<Self>) -> Div {
        div()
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
            )
    }

    fn preview_timecode(&self, time: f64, duration: f64, fps: f64, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        div()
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
            )
    }
}
