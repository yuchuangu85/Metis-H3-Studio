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
                    if let Some(fraction) = slider_fraction(down.get(), event.position.x) {
                        u.set_image_zoom(&down_path, 1. + fraction * (max - 1.), cx);
                    }
                }),
            )
            .on_mouse_move(cx.listener(move |u, event: &MouseMoveEvent, _, cx| {
                if !event.dragging() {
                    return;
                }
                if let Some(fraction) = slider_fraction(moving.get(), event.position.x) {
                    u.set_image_zoom(&moving_path, 1. + fraction * (max - 1.), cx);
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
    pub(super) fn image_viewer_controls(&self, path: &Path, cx: &Context<Self>) -> Div {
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

    pub(super) fn image_viewport(&self, mut visual: Div, file: &Path, cx: &Context<Self>) -> Div {
        let zoom = self.preview.image_zoom(file);
        let drag_path = file.to_path_buf();
        let drag_value = file.to_path_buf();
        let move_path = file.to_path_buf();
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
                    .child(
                        img(file.to_path_buf())
                            .size_full()
                            .object_fit(ObjectFit::Contain),
                    ),
            );
        visual = visual.child(zoomed);
        if zoom > 1. {
            visual = visual.child(image_scrollbars(&self.preview.image_scroll));
        }
        visual
    }
}
