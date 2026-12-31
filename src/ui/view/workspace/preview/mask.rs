use super::*;

impl Studio {
    pub(super) fn mask_editor_panel(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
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
                    .child(self.mask_tools(cx))
                    .child(div().flex_1())
                    .child(btn("mask-close", tr!("ui.close"), false, cx, |u, _, cx| {
                        u.close_mask_editor(cx);
                    })),
            )
            .child(self.mask_stage(cx))
    }

    fn mask_tools(&self, cx: &Context<Self>) -> Div {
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
        tools
    }

    fn mask_stage(&self, cx: &Context<Self>) -> Div {
        let background = self.mask_editor.background.clone();
        let preview = self.mask_editor.preview.clone();
        let bounds = self.mask_editor.bounds.clone();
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
                if event.pressed_button != Some(MouseButton::Left) {
                    if u.mask_editor.drag.is_some() {
                        u.release_brush(cx);
                    }
                    return;
                }
                u.mask_editor_move(f32::from(event.position.x), f32::from(event.position.y), cx);
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(end_brush_stroke))
            .on_mouse_up_out(MouseButton::Left, cx.listener(end_brush_stroke));
        let stage = if let Some(background) = background {
            stage.child(img(background).size_full().object_fit(ObjectFit::Contain))
        } else {
            stage
        };
        if let Some(preview) = preview {
            stage.child(
                img(preview)
                    .size_full()
                    .object_fit(ObjectFit::Contain)
                    .opacity(0.45),
            )
        } else {
            stage
        }
    }
}

fn end_brush_stroke(u: &mut Studio, _: &MouseUpEvent, _: &mut Window, cx: &mut Context<Studio>) {
    if u.mask_editor.drag.is_some() {
        u.release_brush(cx);
    }
}
