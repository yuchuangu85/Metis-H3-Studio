use super::*;
use crate::ui::state::CompareMode;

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum GenerationStage {
    Loading,
    Encoding,
    Denoising,
    Decoding,
    Packaging,
}

impl GenerationStage {
    fn index(self) -> usize {
        match self {
            Self::Loading => 0,
            Self::Encoding => 1,
            Self::Denoising => 2,
            Self::Decoding => 3,
            Self::Packaging => 4,
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Loading => tr!("reactor.stage_load"),
            Self::Encoding => tr!("reactor.stage_encode"),
            Self::Denoising => tr!("reactor.stage_denoise"),
            Self::Decoding => tr!("reactor.stage_decode"),
            Self::Packaging => tr!("reactor.stage_package"),
        }
    }
}

fn generation_step(message: &str) -> Option<(u32, u32)> {
    message.lines().rev().find_map(|line| {
        let rest = line.trim_start().strip_prefix("step ")?;
        let (done, total) = rest.split_whitespace().next()?.split_once('/')?;
        Some((done.parse().ok()?, total.parse().ok()?))
    })
}

fn generation_stage(message: &str) -> GenerationStage {
    if message.contains("wrote ") {
        GenerationStage::Packaging
    } else if message.contains("decoded") || message.contains("frames from a worker") {
        GenerationStage::Decoding
    } else if generation_step(message).is_some() {
        GenerationStage::Denoising
    } else if message.contains("encoded") {
        GenerationStage::Encoding
    } else {
        GenerationStage::Loading
    }
}

fn prompt_token_count(message: &str) -> Option<u32> {
    message.lines().rev().find_map(|line| {
        if !line.contains("prompt tokens") {
            return None;
        }
        let (before, _) = line.split_once("prompt tokens")?;
        before.rsplit_once("encoded ")?.1.trim().parse().ok()
    })
}

fn reactor_tokens(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for word in text.split_whitespace() {
        let chars: Vec<char> = word.chars().collect();
        let width = if chars.iter().any(|c| ('\u{4e00}'..='\u{9fff}').contains(c)) {
            4
        } else {
            18
        };
        for part in chars.chunks(width) {
            out.push(part.iter().collect());
            if out.len() >= 60 {
                return out;
            }
        }
    }
    out
}

fn reactor_token_hot(token: &str) -> bool {
    [
        "水墨", "重彩", "齐天", "凤翅", "红绸", "泼墨", "飞白", "泥金", "金光", "云海",
    ]
    .iter()
    .any(|word| token.contains(word))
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
        let previous_path = self.preview.path.clone();
        self.preview.set_target(target);
        if self.preview.path.is_none() {
            return;
        }
        // Decode a full-resolution opening frame instead of leaving the 320px
        // sidebar poster stretched over the preview until the user presses play.
        // Only on a target change, so a failed player is not retried every frame.
        if self.preview.path != previous_path {
            if !self.ensure_preview_player() {
                return;
            }
            self.preview.refresh = 24;
            window.request_animation_frame();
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

    fn generating_preview(&self, job: &Job, width: f32, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let request = &job.request;
        let is_image = backend::image_output(request);
        let message = job.message.as_str();
        let stage = generation_stage(message);
        let step = generation_step(message);
        let (step_done, step_total) = step.unwrap_or((0, request.steps.max(1)));

        if width < 1140. {
            return div()
                .size_full()
                .child(self.generating_preview_compact(job, width, cx));
        }

        let bg_top: Hsla = rgb(0x03110e).into();
        let bg_bottom: Hsla = rgb(0x05231c).into();
        let neon: Hsla = rgb(0x5cffe1).into();
        let ice: Hsla = rgb(0xd9fff8).into();
        let muted: Hsla = rgb(0x5b968b).into();
        let dim: Hsla = rgb(0x24544b).into();
        let gold: Hsla = rgb(0xf1b966).into();
        let mono = theme.mono_font_family.clone();

        let duration = if let Some(seconds) = request.advanced.duration_seconds {
            format!("{seconds} S")
        } else if is_image {
            tr!("ui.still").to_owned()
        } else {
            tr!("ui.frames_unit", @n = request.frames)
        };
        let step_text = step
            .map(|(done, total)| format!("{done:02} / {total:02}"))
            .unwrap_or_else(|| format!("— / {:02}", request.steps.max(1)));
        let kick = |number: &'static str, label: &'static str| {
            div()
                .flex()
                .items_center()
                .gap(px(5.))
                .child(
                    div()
                        .font_family(mono.clone())
                        .text_size(px(8.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(neon)
                        .child(number),
                )
                .child(div().w(px(16.)).h(px(1.)).bg(neon.opacity(0.3)))
                .child(
                    div()
                        .font_family(mono.clone())
                        .text_size(px(8.5))
                        .text_color(muted)
                        .child(label),
                )
        };

        let header = div()
            .flex()
            .items_start()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(1.))
                    .child(
                        div()
                            .font_family(mono.clone())
                            .text_size(px(8.5))
                            .text_color(muted)
                            .child("METIS H3  //  NEURAL SYNTHESIS CORE"),
                    )
                    .child(
                        div()
                            .flex()
                            .items_baseline()
                            .gap(px(6.))
                            .child(
                                div()
                                    .text_size(px(24.))
                                    .font_weight(FontWeight::LIGHT)
                                    .text_color(ice)
                                    .child("LATENT"),
                            )
                            .child(
                                div()
                                    .text_size(px(24.))
                                    .font_weight(FontWeight::LIGHT)
                                    .text_color(neon)
                                    .child("REACTOR"),
                            ),
                    )
                    .child(
                        div()
                            .font_family(mono.clone())
                            .text_size(px(9.))
                            .text_color(muted)
                            .child(format!(
                                "{}  /  {} × {}  /  {}  /  {} STEPS  /  SEED {}",
                                request.family.mode_label(request.mode),
                                request.width,
                                request.height,
                                duration,
                                request.steps,
                                request.seed
                            )),
                    ),
            )
            .child(div().flex_1())
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_end()
                    .gap(px(5.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(5.))
                            .px(px(7.))
                            .py(px(3.))
                            .border_1()
                            .border_color(neon.opacity(0.35))
                            .rounded(px(2.))
                            .bg(neon.opacity(0.05))
                            .child(div().size(px(5.)).rounded_full().bg(neon))
                            .child(
                                div()
                                    .font_family(mono.clone())
                                    .text_size(px(8.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(neon.opacity(0.9))
                                    .child("SYNTHESIS ACTIVE"),
                            ),
                    )
                    .child(
                        div()
                            .font_family(mono.clone())
                            .text_size(px(9.5))
                            .text_color(muted)
                            .child(format!("{}  ·  {}", stage.label(), step_text)),
                    ),
            );

        let token_count = prompt_token_count(message)
            .map(|count| count.to_string())
            .unwrap_or_else(|| "—".to_owned());
        let mut token_cloud = div()
            .flex()
            .flex_wrap()
            .justify_center()
            .gap(px(3.))
            .w_full()
            .h(px(270.))
            .overflow_hidden();
        for token in reactor_tokens(&request.prompt).into_iter().take(52) {
            let hot = reactor_token_hot(&token);
            token_cloud = token_cloud.child(
                div()
                    .px(px(4.))
                    .py(px(1.5))
                    .rounded(px(2.))
                    .border_1()
                    .border_color(if hot {
                        neon.opacity(0.45)
                    } else {
                        neon.opacity(0.12)
                    })
                    .bg(if hot {
                        neon.opacity(0.14)
                    } else {
                        neon.opacity(0.035)
                    })
                    .text_size(px(9.))
                    .line_height(relative(1.25))
                    .text_color(if hot { ice } else { ice.opacity(0.66) })
                    .child(token),
            );
        }
        let prompt_panel = div()
            .w(px(210.))
            .flex_shrink_0()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(5.))
            .child(kick("01", "PROMPT INGRESS"))
            .child(token_cloud)
            .child(div().w_full().h(px(1.)).bg(neon.opacity(0.16)))
            .child(
                div()
                    .font_family(mono.clone())
                    .text_size(px(8.))
                    .text_color(muted)
                    .text_center()
                    .child(format!(
                        "{token_count} TOKENS   {} × {}   {}   SEED {}",
                        request.width, request.height, duration, request.seed
                    )),
            );

        let mut embed_grid = div().grid().grid_cols(7).gap(px(4.)).w(px(104.));
        for row in 0..19 {
            let rowf = row as f32;
            for col in 0..7 {
                let ridge = (-((rowf - (col as f32 * 2.5 + 3.0)).powi(2)) / 28.0).exp();
                let brightness = (0.08
                    + 0.82 * ridge * (0.55 + ((row * 17 + col * 29) % 11) as f32 / 24.))
                    .clamp(0.04, 0.95);
                embed_grid = embed_grid.child(
                    div()
                        .size(px(8.))
                        .rounded_full()
                        .bg(neon.opacity(brightness)),
                );
            }
        }
        let encoder_panel = div()
            .w(px(114.))
            .flex_shrink_0()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(4.))
            .child(kick("02", "ENCODE"))
            .child(embed_grid)
            .child(
                div()
                    .text_size(px(10.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(ice)
                    .child("TEXT ENCODER"),
            )
            .child(
                div()
                    .font_family(mono.clone())
                    .text_size(px(8.))
                    .text_color(muted)
                    .child("INT8 · CONDITION"),
            );

        let lora_active = request.lora_enabled && request.lora.is_some();
        let core_box = div()
            .relative()
            .w(px(500.))
            .h(px(500.))
            .child(
                div()
                    .absolute()
                    .inset(px(70.))
                    .rounded_full()
                    .bg(neon.opacity(0.045)),
            )
            .child(
                svg()
                    .data(include_bytes!("../../../../assets/reactor-core.svg"))
                    .size_full(),
            )
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .font_family(mono.clone())
                            .text_size(px(8.5))
                            .text_color(muted)
                            .child("DIFFUSION CORE"),
                    )
                    .child(
                        div()
                            .text_size(px(64.))
                            .font_weight(FontWeight::LIGHT)
                            .text_color(ice)
                            .child("DiT"),
                    )
                    .child(
                        div()
                            .text_size(px(14.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(ice)
                            .child(tr!("reactor.core")),
                    )
                    .child(
                        div()
                            .font_family(mono.clone())
                            .text_size(px(8.5))
                            .text_color(muted)
                            .child("INT8 · ConvRot"),
                    ),
            )
            .child(
                div()
                    .absolute()
                    .bottom(px(48.))
                    .left(px(0.))
                    .right(px(0.))
                    .flex()
                    .justify_center()
                    .when(lora_active, |p| {
                        p.child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .px(px(8.))
                                .py(px(4.))
                                .border_1()
                                .border_color(gold.opacity(0.42))
                                .rounded(px(2.))
                                .bg(gold.opacity(0.08))
                                .child(
                                    div()
                                        .font_family(mono.clone())
                                        .text_size(px(8.))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(gold)
                                        .child("◆"),
                                )
                                .child(
                                    div()
                                        .text_size(px(9.))
                                        .text_color(gold)
                                        .child(tr!("ui.lora_inventory")),
                                )
                                .child(
                                    div()
                                        .font_family(mono.clone())
                                        .text_size(px(8.))
                                        .text_color(gold.opacity(0.55))
                                        .child("ENABLED"),
                                ),
                        )
                    }),
            );
        let core = div()
            .flex_1()
            .min_w(px(400.))
            .h_full()
            .flex()
            .items_center()
            .justify_center()
            .child(core_box);

        let vae = div()
            .w(px(88.))
            .flex_shrink_0()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(4.))
            .child(
                div()
                    .font_family(mono.clone())
                    .text_size(px(8.))
                    .text_color(muted)
                    .child("05  DECODE"),
            )
            .child(
                div()
                    .size(px(62.))
                    .rounded_full()
                    .border_1()
                    .border_color(neon.opacity(0.45))
                    .bg(neon.opacity(0.05))
                    .flex()
                    .items_center()
                    .justify_center()
                    .font_family(mono.clone())
                    .text_size(px(17.))
                    .text_color(ice)
                    .child("VAE"),
            )
            .child(
                div()
                    .text_size(px(9.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(ice)
                    .child(if is_image { "IMAGE" } else { "VIDEO" }),
            )
            .child(
                div()
                    .font_family(mono.clone())
                    .text_size(px(8.))
                    .text_color(muted)
                    .child("→ RGB"),
            );

        let out_codec = if is_image {
            "PNG"
        } else {
            "MP4 · H.264 + AAC"
        };
        let out_kind = if is_image { "IMAGE" } else { "VIDEO STREAM" };
        let out_spec = if is_image {
            format!("{} × {}", request.width, request.height)
        } else {
            format!(
                "{} × {} · 24 FPS · {}",
                request.width, request.height, duration
            )
        };
        let mut out_frame = div()
            .relative()
            .w_full()
            .h(px(126.))
            .overflow_hidden()
            .rounded(px(3.))
            .border_1()
            .border_color(neon.opacity(0.5))
            .bg(linear_gradient(
                135.,
                linear_color_stop(rgb(0x07221a), 0.),
                linear_color_stop(neon.opacity(0.18), 1.),
            ))
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(2.))
                    .child(glyph(
                        if is_image {
                            IconName::Image
                        } else {
                            IconName::Play
                        },
                        26.,
                        neon.opacity(0.8),
                    ))
                    .child(
                        div()
                            .text_size(px(9.5))
                            .text_color(ice.opacity(0.85))
                            .child(tr!("common.running")),
                    ),
            )
            .child(
                div()
                    .absolute()
                    .top(px(4.))
                    .left(px(6.))
                    .font_family(mono.clone())
                    .text_size(px(7.))
                    .text_color(ice.opacity(0.55))
                    .child(out_kind),
            )
            .child(
                div()
                    .absolute()
                    .bottom(px(4.))
                    .right(px(6.))
                    .font_family(mono.clone())
                    .text_size(px(8.))
                    .text_color(ice.opacity(0.7))
                    .child(request.advanced.duration_seconds.map_or_else(
                        || "00:00.00".to_string(),
                        |seconds| format!("00:{seconds:02}.00"),
                    )),
            );
        for corner in [
            div()
                .absolute()
                .top(px(3.))
                .left(px(3.))
                .size(px(10.))
                .border_t_1()
                .border_l_1()
                .border_color(neon.opacity(0.8)),
            div()
                .absolute()
                .top(px(3.))
                .right(px(3.))
                .size(px(10.))
                .border_t_1()
                .border_r_1()
                .border_color(neon.opacity(0.8)),
            div()
                .absolute()
                .bottom(px(3.))
                .left(px(3.))
                .size(px(10.))
                .border_b_1()
                .border_l_1()
                .border_color(neon.opacity(0.8)),
            div()
                .absolute()
                .bottom(px(3.))
                .right(px(3.))
                .size(px(10.))
                .border_b_1()
                .border_r_1()
                .border_color(neon.opacity(0.8)),
        ] {
            out_frame = out_frame.child(corner);
        }
        let mut output_panel = div()
            .w(px(224.))
            .flex_shrink_0()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(4.))
            .child(kick("06", "OUTPUT EMIT"))
            .child(out_frame)
            .child(
                div()
                    .font_family(mono.clone())
                    .text_size(px(8.5))
                    .text_color(muted)
                    .text_center()
                    .child(out_codec),
            )
            .child(
                div()
                    .font_family(mono.clone())
                    .text_size(px(8.5))
                    .text_color(ice.opacity(0.8))
                    .text_center()
                    .child(out_spec),
            );
        if !is_image {
            output_panel = output_panel.child(
                div()
                    .w_full()
                    .flex()
                    .justify_center()
                    .pt(px(5.))
                    .border_t_1()
                    .border_color(neon.opacity(0.13))
                    .child(
                        div()
                            .font_family(mono.clone())
                            .text_size(px(8.))
                            .text_color(muted)
                            .child(tr!("guide.modelroles.av")),
                    ),
            );
        }

        let main = div()
            .flex_1()
            .min_h_0()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(prompt_panel)
            .child(encoder_panel)
            .child(core)
            .child(vae)
            .child(output_panel);

        let mut trace_tiles = div().flex().items_center().gap(px(4.));
        let ticks = ["20", "15", "10", "05", "00"];
        let clarity_now = step_done as f32 / step_total.max(1) as f32;
        for (i, tick) in ticks.iter().enumerate() {
            let clarity = i as f32 / 4.;
            let active = clarity_now >= clarity * 0.9;
            let mut pixels = div()
                .absolute()
                .inset(px(3.))
                .flex()
                .flex_wrap()
                .gap(px(2.));
            for k in 0..20 {
                let alpha = (0.05 + clarity * 0.55)
                    * (((k * 37 + i * 29) % 10) as f32 / 10.)
                    * if active { 1. } else { 0.55 };
                pixels = pixels.child(
                    div()
                        .w(px(3.))
                        .h(px(3.))
                        .rounded(px(1.))
                        .bg(neon.opacity(alpha.clamp(0., 0.8))),
                );
            }
            trace_tiles = trace_tiles.child(
                div()
                    .relative()
                    .w(px(46.))
                    .h(px(26.))
                    .rounded(px(2.))
                    .overflow_hidden()
                    .border_1()
                    .border_color(if i == 4 || active {
                        neon.opacity(0.55)
                    } else {
                        neon.opacity(0.16)
                    })
                    .bg(rgb(0x061a15))
                    .child(pixels)
                    .child(
                        div()
                            .absolute()
                            .bottom(px(1.))
                            .right(px(2.))
                            .font_family(mono.clone())
                            .text_size(px(6.5))
                            .text_color(ice.opacity(0.62))
                            .child(*tick),
                    ),
            );
        }
        let trace = div()
            .flex()
            .items_center()
            .justify_center()
            .gap(px(8.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_end()
                    .child(
                        div()
                            .font_family(mono.clone())
                            .text_size(px(8.))
                            .text_color(muted)
                            .child("04  LATENT TRACE"),
                    )
                    .child(
                        div()
                            .flex()
                            .items_baseline()
                            .gap(px(3.))
                            .child(
                                div()
                                    .font_family(mono.clone())
                                    .text_size(px(24.))
                                    .font_weight(FontWeight::LIGHT)
                                    .text_color(neon)
                                    .child(format!("{step_done:02}")),
                            )
                            .child(
                                div()
                                    .font_family(mono.clone())
                                    .text_size(px(9.))
                                    .text_color(muted)
                                    .child(format!("/ {step_total:02}  DENOISE")),
                            ),
                    ),
            )
            .child(trace_tiles);

        let chip = |text: String| {
            div()
                .px(px(5.))
                .py(px(1.5))
                .border_1()
                .border_color(neon.opacity(0.16))
                .rounded(px(2.))
                .bg(neon.opacity(0.035))
                .font_family(mono.clone())
                .text_size(px(8.5))
                .text_color(ice.opacity(0.78))
                .child(text)
        };
        let mut params_row = div().flex().items_center().gap(px(4.));
        params_row = params_row.child(
            div()
                .font_family(mono.clone())
                .text_size(px(8.5))
                .text_color(muted)
                .child(tr!("reactor.params_title")),
        );
        for value in [
            format!("{} × {}", request.width, request.height),
            "24 FPS".to_owned(),
            duration.clone(),
            tr!("ui.job_steps", request.steps),
            format!("SEED {}", request.seed),
            request.family.mode_label(request.mode).to_owned(),
        ] {
            params_row = params_row.child(chip(value));
        }
        if lora_active {
            params_row = params_row.child(chip(tr!("ui.lora_enabled").to_owned()));
        }

        let stage_labels = [
            tr!("reactor.stage_load"),
            tr!("reactor.stage_encode"),
            tr!("reactor.stage_denoise"),
            tr!("reactor.stage_decode"),
            tr!("reactor.stage_package"),
        ];
        let mut process = div().flex().items_center().gap(px(4.));
        for (i, label) in stage_labels.iter().enumerate() {
            let current = i == stage.index();
            process = process.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(3.))
                    .child(div().size(px(5.)).rounded_full().bg(if i <= stage.index() {
                        neon
                    } else {
                        neon.opacity(0.18)
                    }))
                    .child(
                        div()
                            .text_size(px(8.8))
                            .font_weight(if current {
                                FontWeight::SEMIBOLD
                            } else {
                                FontWeight::NORMAL
                            })
                            .text_color(if current {
                                ice
                            } else if i < stage.index() {
                                muted
                            } else {
                                dim
                            })
                            .child(*label),
                    ),
            );
            if i < 4 {
                process = process.child(
                    div()
                        .font_family(mono.clone())
                        .text_size(px(11.))
                        .text_color(dim)
                        .child("›"),
                );
            }
        }
        let detail = message
            .lines()
            .rev()
            .find(|line| !line.trim().is_empty())
            .map(|line| line.trim().chars().take(140).collect::<String>())
            .unwrap_or_default();
        let process_row = div()
            .w_full()
            .flex()
            .items_center()
            .gap(px(5.))
            .child(
                div()
                    .font_family(mono.clone())
                    .text_size(px(8.5))
                    .text_color(muted)
                    .child(tr!("reactor.process_title")),
            )
            .child(process)
            .child(div().flex_1())
            .child(
                div()
                    .max_w(px(430.))
                    .truncate()
                    .font_family(mono.clone())
                    .text_size(px(8.5))
                    .text_color(muted.opacity(0.78))
                    .child(detail),
            );

        div()
            .size_full()
            .relative()
            .overflow_hidden()
            .rounded(px(12.))
            .border_1()
            .border_color(neon.opacity(0.18))
            .bg(linear_gradient(
                135.,
                linear_color_stop(bg_top, 0.),
                linear_color_stop(bg_bottom, 1.),
            ))
            .p(px(16.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(header)
            .child(main)
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap(px(5.))
                    .pt(px(5.))
                    .border_t_1()
                    .border_color(neon.opacity(0.18))
                    .child(trace)
                    .child(params_row)
                    .child(process_row),
            )
    }

    fn generating_preview_compact(&self, job: &Job, width: f32, cx: &Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let request = &job.request;
        let is_image = backend::image_output(request);
        let message = job.message.as_str();
        let stage = generation_stage(message);
        let step = generation_step(message);
        let (step_done, step_total) = step.unwrap_or((0, request.steps.max(1)));

        let bg_top: Hsla = rgb(0x03110e).into();
        let bg_bottom: Hsla = rgb(0x05231c).into();
        let neon: Hsla = rgb(0x5cffe1).into();
        let ice: Hsla = rgb(0xd9fff8).into();
        let muted: Hsla = rgb(0x5b968b).into();
        let dim: Hsla = rgb(0x24544b).into();
        let mono = theme.mono_font_family.clone();

        let duration = if let Some(seconds) = request.advanced.duration_seconds {
            format!("{seconds} S")
        } else if is_image {
            tr!("ui.still").to_owned()
        } else {
            tr!("ui.frames_unit", @n = request.frames)
        };
        let step_text = step
            .map(|(done, total)| format!("{done:02} / {total:02}"))
            .unwrap_or_else(|| format!("— / {:02}", request.steps.max(1)));
        let core_size = (width * 0.42).clamp(180., 270.);

        let header = div()
            .w_full()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(4.))
            .child(
                div()
                    .flex()
                    .items_baseline()
                    .gap(px(4.))
                    .child(
                        div()
                            .text_size(px(19.))
                            .font_weight(FontWeight::LIGHT)
                            .text_color(ice)
                            .child("LATENT"),
                    )
                    .child(
                        div()
                            .text_size(px(19.))
                            .font_weight(FontWeight::LIGHT)
                            .text_color(neon)
                            .child("REACTOR"),
                    ),
            )
            .child(
                div()
                    .font_family(mono.clone())
                    .text_size(px(8.5))
                    .text_color(neon.opacity(0.9))
                    .child(format!("{} · {}", stage.label(), step_text)),
            );

        let prompt_limit = if width < 520. {
            70
        } else if width < 800. {
            120
        } else {
            170
        };
        let prompt_snippet: String = request.prompt.trim().chars().take(prompt_limit).collect();
        let prompt_box = div()
            .w_full()
            .px(px(8.))
            .py(px(5.))
            .rounded(px(2.))
            .border_1()
            .border_color(neon.opacity(0.15))
            .bg(neon.opacity(0.035))
            .text_size(px(9.))
            .line_height(relative(1.35))
            .text_color(ice.opacity(0.74))
            .child(prompt_snippet);

        let core = div()
            .relative()
            .w(px(core_size))
            .h(px(core_size))
            .child(
                svg()
                    .data(include_bytes!("../../../../assets/reactor-core-small.svg"))
                    .size_full(),
            )
            .child(
                div()
                    .absolute()
                    .inset(px(8.))
                    .rounded_full()
                    .border_1()
                    .border_color(neon.opacity(0.28)),
            )
            .child(
                div()
                    .absolute()
                    .inset(px(30.))
                    .rounded_full()
                    .border_1()
                    .border_color(neon.opacity(0.16)),
            )
            .child(
                div()
                    .absolute()
                    .top(px(core_size / 2.))
                    .left(px(0.))
                    .right(px(0.))
                    .h(px(1.))
                    .bg(neon.opacity(0.12)),
            )
            .child(
                div()
                    .absolute()
                    .left(px(core_size / 2.))
                    .top(px(0.))
                    .bottom(px(0.))
                    .w(px(1.))
                    .bg(neon.opacity(0.12)),
            )
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .font_family(mono.clone())
                            .text_size(px(7.5))
                            .text_color(muted)
                            .child("DIFFUSION CORE"),
                    )
                    .child(
                        div()
                            .text_size(px(if core_size < 220. { 40. } else { 52. }))
                            .font_weight(FontWeight::LIGHT)
                            .text_color(ice)
                            .child("DiT"),
                    )
                    .child(
                        div()
                            .text_size(px(if core_size < 220. { 11. } else { 13. }))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(ice)
                            .child(tr!("reactor.core")),
                    )
                    .child(
                        div()
                            .font_family(mono.clone())
                            .text_size(px(7.5))
                            .text_color(muted)
                            .child("INT8 · ConvRot"),
                    ),
            );

        let ratio = (step_done as f32 / step_total.max(1) as f32).clamp(0., 1.);
        let progress = div()
            .w_full()
            .h(px(2.))
            .rounded_full()
            .bg(neon.opacity(0.14))
            .child(
                div()
                    .h_full()
                    .w(relative(ratio.max(0.02)))
                    .rounded_full()
                    .bg(neon),
            );

        let chip = |text: String| {
            div()
                .px(px(4.))
                .py(px(1.))
                .border_1()
                .border_color(neon.opacity(0.16))
                .rounded(px(2.))
                .bg(neon.opacity(0.035))
                .font_family(mono.clone())
                .text_size(px(8.))
                .text_color(ice.opacity(0.78))
                .child(text)
        };
        let mut params = div()
            .w_full()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(3.))
            .child(
                div()
                    .font_family(mono.clone())
                    .text_size(px(8.))
                    .text_color(muted)
                    .child(tr!("reactor.params_title")),
            );
        for value in [
            format!("{} × {}", request.width, request.height),
            "24 FPS".to_owned(),
            duration,
            tr!("ui.job_steps", request.steps),
            format!("SEED {}", request.seed),
            request.family.mode_label(request.mode).to_owned(),
            if is_image {
                "PNG".to_owned()
            } else {
                "MP4".to_owned()
            },
        ] {
            params = params.child(chip(value));
        }
        if request.lora_enabled && request.lora.is_some() {
            params = params.child(chip(tr!("ui.lora_enabled").to_owned()));
        }

        let stage_labels = [
            tr!("reactor.stage_load"),
            tr!("reactor.stage_encode"),
            tr!("reactor.stage_denoise"),
            tr!("reactor.stage_decode"),
            tr!("reactor.stage_package"),
        ];
        let mut process = div().flex().flex_wrap().items_center().gap(px(3.));
        for (i, label) in stage_labels.iter().enumerate() {
            let current = i == stage.index();
            process = process.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(3.))
                    .child(div().size(px(5.)).rounded_full().bg(if i <= stage.index() {
                        neon
                    } else {
                        neon.opacity(0.18)
                    }))
                    .child(
                        div()
                            .text_size(px(8.3))
                            .font_weight(if current {
                                FontWeight::SEMIBOLD
                            } else {
                                FontWeight::NORMAL
                            })
                            .text_color(if current {
                                ice
                            } else if i < stage.index() {
                                muted
                            } else {
                                dim
                            })
                            .child(*label),
                    ),
            );
            if i < 4 {
                process = process.child(
                    div()
                        .font_family(mono.clone())
                        .text_size(px(10.))
                        .text_color(dim)
                        .child("›"),
                );
            }
        }
        let process_row = div()
            .w_full()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(4.))
            .child(
                div()
                    .font_family(mono.clone())
                    .text_size(px(8.))
                    .text_color(muted)
                    .child(tr!("reactor.process_title")),
            )
            .child(process);
        let detail = message
            .lines()
            .rev()
            .find(|line| !line.trim().is_empty())
            .map(|line| line.trim().chars().take(120).collect::<String>())
            .unwrap_or_default();
        let detail_line = div()
            .w_full()
            .min_w_0()
            .truncate()
            .font_family(mono.clone())
            .text_size(px(8.))
            .text_color(muted.opacity(0.72))
            .child(detail);

        div()
            .id("reactor-compact-scroll")
            .size_full()
            .overflow_y_scroll()
            .rounded(px(10.))
            .border_1()
            .border_color(neon.opacity(0.18))
            .bg(linear_gradient(
                135.,
                linear_color_stop(bg_top, 0.),
                linear_color_stop(bg_bottom, 1.),
            ))
            .p(px(12.))
            .flex()
            .flex_col()
            .gap(px(5.))
            .child(header)
            .child(prompt_box)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(core),
            )
            .child(progress)
            .child(params)
            .child(process_row)
            .child(detail_line)
            .into_any_element()
    }

    fn mask_editor_panel(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let background = self.mask_editor.background.clone();
        let preview = self.mask_editor.preview.clone();
        let bounds = self.mask_editor.bounds.clone();
        let radius = self.mask_editor.radius;
        let feather = self.mask_editor.feather;
        let erase = self.mask_editor.erase;
        let mut tools = row().items_center().gap(px(4.)).flex_wrap();
        tools = tools
            .child(btn(
                "mask-paint",
                tr!("mask.paint"),
                !erase,
                cx,
                |u, _, cx| {
                    u.mask_editor.erase = false;
                    cx.notify();
                },
            ))
            .child(btn(
                "mask-erase",
                tr!("mask.erase"),
                erase,
                cx,
                |u, _, cx| {
                    u.mask_editor.erase = true;
                    cx.notify();
                },
            ))
            .child(inspector_label(cx, tr!("mask.size")));
        for (label, value) in [("S", 0.025f32), ("M", 0.05), ("L", 0.1)] {
            tools = tools.child(btn(
                format!("mask-size-{label}"),
                label,
                (radius - value).abs() < 0.005,
                cx,
                move |u, _, cx| {
                    u.mask_editor.radius = value;
                    cx.notify();
                },
            ));
        }
        tools = tools.child(inspector_label(cx, tr!("mask.feather")));
        for (label, value) in [("0%", 0.0f32), ("40%", 0.4), ("75%", 0.75)] {
            tools = tools.child(btn(
                format!("mask-feather-{label}"),
                label,
                (feather - value).abs() < 0.05,
                cx,
                move |u, _, cx| {
                    u.mask_editor.feather = value;
                    cx.notify();
                },
            ));
        }
        let stage = div()
            .relative()
            .flex_1()
            .min_h_0()
            .flex()
            .items_center()
            .justify_center()
            .overflow_hidden()
            .on_prepaint(move |layout, _, _| {
                bounds.set([
                    f32::from(layout.origin.x),
                    f32::from(layout.origin.y),
                    f32::from(layout.size.width),
                    f32::from(layout.size.height),
                ]);
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|u, event: &MouseDownEvent, _, cx| {
                    u.mask_editor_down(
                        f32::from(event.position.x),
                        f32::from(event.position.y),
                        cx,
                    );
                }),
            )
            .on_mouse_move(cx.listener(|u, event: &MouseMoveEvent, _, cx| {
                u.mask_editor_move(f32::from(event.position.x), f32::from(event.position.y), cx);
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|u, _: &MouseUpEvent, _, cx| u.mask_editor_end(cx)),
            );
        let stage = if let Some(background) = background {
            stage.child(img(background).size_full().object_fit(ObjectFit::Contain))
        } else {
            stage
        };
        let stage = if let Some(preview) = preview {
            stage.child(
                img(preview)
                    .size_full()
                    .object_fit(ObjectFit::Contain)
                    .opacity(0.45),
            )
        } else {
            stage
        };
        div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(
                row()
                    .h(px(30.))
                    .items_center()
                    .gap(px(4.))
                    .px(px(8.))
                    .bg(header_bg(cx))
                    .border_b_1()
                    .border_color(theme.border)
                    .child(
                        div()
                            .text_size(px(11.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(tr!("ui.mask_brush")),
                    )
                    .child(tools)
                    .child(div().flex_1())
                    .child(btn("mask-close", tr!("ui.close"), false, cx, |u, _, cx| {
                        u.mask_editor.active = false;
                        u.mask_editor.drag = None;
                        cx.notify();
                    })),
            )
            .child(stage)
    }

    pub(super) fn viewer_panel(&self, width: f32, cx: &Context<Self>) -> Div {
        if self.mask_editor.active
            && self.form.mode == Mode::Repaint
            && self.mask_editor.source_key.as_deref() == self.form.workflow.source.as_deref()
            && self.mask_editor.canvas.is_some()
        {
            return self.mask_editor_panel(cx);
        }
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

        let compare_source = job
            .filter(|job| job.status == Status::Done && job.output.is_some())
            .and_then(|job| {
                job.request
                    .advanced
                    .source
                    .as_deref()
                    .filter(|p| p.is_file())
                    .map(Path::to_path_buf)
            });
        let compare_output = still_image.clone().or_else(|| {
            job.and_then(|job| self.jobs.snapshot.poster(job))
                .filter(|path| path.is_file())
        });
        let compare_input = compare_source.as_ref().and_then(|source| {
            let image = source
                .extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| {
                    ["png", "jpg", "jpeg"].contains(&ext.to_ascii_lowercase().as_str())
                });
            if image {
                Some(source.clone())
            } else {
                self.preview.compare_source_frame.clone().filter(|path| {
                    path.is_file() && self.preview.compare_key.as_deref() == Some(source.as_path())
                })
            }
        });
        let compare_active = compare_source.is_some()
            && compare_input.is_some()
            && compare_output.is_some()
            && self.preview.compare != CompareMode::Off;

        if let Some(job) = job {
            let mut visual = div()
                .relative()
                .size_full()
                .flex()
                .items_center()
                .justify_center();
            if compare_active && let (Some(src), Some(out)) = (&compare_input, &compare_output) {
                let ratio = self.preview.split_ratio.clamp(0.05, 0.95);
                let compare_width = self.preview.compare_width.clone();
                let fallback_width = self.preview.image_width.get();
                let panel_width = if compare_width.get() > 0.0 {
                    compare_width.get()
                } else {
                    fallback_width.max(1.0)
                };
                let observed_width = compare_width.clone();
                let compare_box = match self.preview.compare {
                    CompareMode::SideBySide => div()
                        .size_full()
                        .flex()
                        .gap(px(8.))
                        .child(
                            div()
                                .relative()
                                .flex_1()
                                .min_w_0()
                                .h_full()
                                .child(img(src.clone()).size_full().object_fit(ObjectFit::Contain))
                                .child(
                                    div()
                                        .absolute()
                                        .left(px(8.))
                                        .top(px(8.))
                                        .px(px(6.))
                                        .py(px(2.))
                                        .rounded(px(3.))
                                        .bg(theme.background.opacity(0.78))
                                        .text_size(px(10.))
                                        .child(tr!("compare.source")),
                                ),
                        )
                        .child(
                            div()
                                .relative()
                                .flex_1()
                                .min_w_0()
                                .h_full()
                                .child(img(out.clone()).size_full().object_fit(ObjectFit::Contain))
                                .child(
                                    div()
                                        .absolute()
                                        .left(px(8.))
                                        .top(px(8.))
                                        .px(px(6.))
                                        .py(px(2.))
                                        .rounded(px(3.))
                                        .bg(theme.background.opacity(0.78))
                                        .text_size(px(10.))
                                        .child(tr!("compare.result")),
                                ),
                        ),
                    CompareMode::Split => div()
                        .relative()
                        .size_full()
                        .overflow_hidden()
                        .child(img(src.clone()).size_full().object_fit(ObjectFit::Contain))
                        .child(
                            div()
                                .absolute()
                                .left_0()
                                .top_0()
                                .bottom_0()
                                .w(relative(ratio))
                                .overflow_hidden()
                                .border_r_2()
                                .border_color(theme.link)
                                .child(
                                    div()
                                        .absolute()
                                        .left_0()
                                        .top_0()
                                        .h_full()
                                        .w(px(panel_width))
                                        .child(
                                            img(out.clone())
                                                .size_full()
                                                .object_fit(ObjectFit::Contain),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .absolute()
                                .left(px(8.))
                                .top(px(8.))
                                .px(px(6.))
                                .py(px(2.))
                                .rounded(px(3.))
                                .bg(theme.background.opacity(0.78))
                                .text_size(px(10.))
                                .child(tr!("compare.result")),
                        )
                        .child(
                            div()
                                .absolute()
                                .right(px(8.))
                                .top(px(8.))
                                .px(px(6.))
                                .py(px(2.))
                                .rounded(px(3.))
                                .bg(theme.background.opacity(0.78))
                                .text_size(px(10.))
                                .child(tr!("compare.source")),
                        ),
                    CompareMode::Off => visual,
                };
                visual = compare_box.on_prepaint(move |bounds, window, _| {
                    let measured = f32::from(bounds.size.width);
                    if measured > 0.0 && (observed_width.get() - measured).abs() > 0.5 {
                        observed_width.set(measured);
                        window.refresh();
                    }
                });
            } else if video_current && let Some(frame) = self.preview.frame.clone() {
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
            } else if job.status == Status::Running {
                visual = visual.child(self.generating_preview(job, width, cx));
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
            .when(compare_source.is_some() && compare_output.is_some(), {
                let source = compare_source.clone();
                move |head| {
                    let side_source = source.clone().unwrap_or_default();
                    let split_source = source.clone().unwrap_or_default();
                    head.child(
                        row()
                            .items_center()
                            .gap(px(4.))
                            .child(btn(
                                "compare-off",
                                tr!("compare.off"),
                                self.preview.compare == CompareMode::Off,
                                cx,
                                |u, _, cx| {
                                    u.preview.compare = CompareMode::Off;
                                    cx.notify();
                                },
                            ))
                            .child(btn(
                                "compare-side",
                                tr!("compare.side_by_side"),
                                self.preview.compare == CompareMode::SideBySide,
                                cx,
                                move |u, _, cx| {
                                    u.set_compare_mode(
                                        CompareMode::SideBySide,
                                        side_source.clone(),
                                        cx,
                                    );
                                },
                            ))
                            .child(btn(
                                "compare-split",
                                tr!("compare.split"),
                                self.preview.compare == CompareMode::Split,
                                cx,
                                move |u, _, cx| {
                                    u.set_compare_mode(
                                        CompareMode::Split,
                                        split_source.clone(),
                                        cx,
                                    );
                                },
                            ))
                            .when(self.preview.compare == CompareMode::Split, |r| {
                                let mut r = r;
                                for (pct, label) in [(0.25f32, "25%"), (0.5, "50%"), (0.75, "75%")]
                                {
                                    r = r.child(btn(
                                        format!("split-{label}"),
                                        label,
                                        (self.preview.split_ratio - pct).abs() < 0.05,
                                        cx,
                                        move |u, _, cx| {
                                            u.preview.split_ratio = pct;
                                            cx.notify();
                                        },
                                    ));
                                }
                                r
                            }),
                    )
                }
            })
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

#[cfg(test)]
mod reactor_tests {
    use super::{GenerationStage, generation_stage, generation_step, prompt_token_count};

    #[test]
    fn parses_the_live_denoise_step_and_stage() {
        assert_eq!(generation_step(""), None);
        assert_eq!(
            generation_step("step 7/20 at sigma 0.5000 in 1.2 s"),
            Some((7, 20))
        );
        assert_eq!(
            generation_stage(
                "encoded 449 prompt tokens with 0 pictures, 0 clips and 0 sounds in 8.2 s"
            ),
            GenerationStage::Encoding
        );
        assert_eq!(
            generation_stage("step 7/20 at sigma 0.5000 in 1.2 s"),
            GenerationStage::Denoising
        );
        assert_eq!(
            generation_stage("decoded and submitted the video with video_vae.safetensors in 8.1 s"),
            GenerationStage::Decoding
        );
        assert_eq!(
            generation_stage("wrote /tmp/out.mp4 in 0.2 s"),
            GenerationStage::Packaging
        );
        assert_eq!(generation_stage(""), GenerationStage::Loading);
    }

    #[test]
    fn reads_the_encoded_prompt_token_count() {
        assert_eq!(
            prompt_token_count(
                "encoded 449 prompt tokens with 0 pictures, 0 clips and 0 sounds in 8.2 s"
            ),
            Some(449)
        );
        assert_eq!(
            prompt_token_count("encoded 2 pictures with image-vae.safetensors in 0.6 s"),
            None
        );
    }
}
