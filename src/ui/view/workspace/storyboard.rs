use super::*;

impl Studio {
    pub(super) fn storyboard_center(&self, width: f32, cx: &Context<Self>) -> Div {
        div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .child(self.viewer_panel(width, cx)),
            )
            .child(self.storyboard_panel(cx))
    }

    fn storyboard_panel(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let mut strip = div()
            .id("storyboard-strip")
            .flex_1()
            .min_h_0()
            .overflow_x_scroll()
            .flex()
            .items_center()
            .gap(px(10.))
            .p(px(10.));
        if self.board.shots.is_empty() {
            strip = strip.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .min_w_0()
                    .child(
                        div()
                            .text_size(px(11.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(tr!("studio.board_empty")),
                    )
                    .child(
                        div()
                            .text_size(px(10.5))
                            .text_color(theme.muted_foreground)
                            .child(tr!("studio.board_hint")),
                    ),
            );
        }
        for (i, shot) in self.board.shots.iter().enumerate() {
            let position = i;
            let load = shot.clone();
            let keyframe = (shot.mode == Mode::Image)
                .then(|| self.keyframe_for_shot(shot))
                .flatten();
            let thumb = keyframe.clone().or_else(|| {
                (shot.mode == Mode::FirstLast)
                    .then(|| shot.first.clone())
                    .flatten()
                    .filter(|path| backend::file(path))
            });
            let mut footer = row()
                .h(px(28.))
                .items_center()
                .gap(px(2.))
                .px(px(4.))
                .border_t_1()
                .border_color(theme.border);
            footer = footer
                .child(btn(
                    format!("shot-load-{i}"),
                    tr!("ui.load"),
                    false,
                    cx,
                    move |u, w, cx| u.load(&load, w, cx),
                ))
                .child(div().flex_1());
            if let Some(frame) = keyframe {
                footer = footer.child(small_icon_button(
                    format!("shot-to-video-{i}"),
                    IconName::Clapperboard,
                    tr!("ui.shot_to_video"),
                    cx,
                    move |u, _, _, cx| {
                        let frame = frame.clone();
                        u.edit_board(
                            cx,
                            move |shots| {
                                if let Some(slot) = shots.get_mut(position)
                                    && let Some(next) =
                                        crate::board::image_shot_to_video(slot, Some(frame))
                                {
                                    *slot = next;
                                }
                            },
                            Some(tr!("ui.board_keyframes_converted")),
                        );
                    },
                ));
            }
            if i > 0 {
                footer = footer.child(small_icon_button(
                    format!("shot-up-{i}"),
                    IconName::ArrowUp,
                    tr!("ui.up"),
                    cx,
                    move |u, _, _, cx| {
                        u.edit_board(
                            cx,
                            move |shots| {
                                if position < shots.len() {
                                    shots.swap(position - 1, position);
                                }
                            },
                            None,
                        );
                    },
                ));
            }
            if i + 1 < self.board.shots.len() {
                footer = footer.child(small_icon_button(
                    format!("shot-down-{i}"),
                    IconName::ArrowDown,
                    tr!("ui.down"),
                    cx,
                    move |u, _, _, cx| {
                        u.edit_board(
                            cx,
                            move |shots| {
                                if position + 1 < shots.len() {
                                    shots.swap(position, position + 1);
                                }
                            },
                            None,
                        );
                    },
                ));
            }
            footer = footer.child(small_icon_button(
                format!("shot-remove-{i}"),
                IconName::Trash,
                tr!("ui.remove"),
                cx,
                move |u, _, _, cx| {
                    u.edit_board(
                        cx,
                        move |shots| {
                            if position < shots.len() {
                                shots.remove(position);
                            }
                        },
                        None,
                    );
                },
            ));
            let card = div()
                .h(px(164.))
                .w(px(188.))
                .flex_shrink_0()
                .flex()
                .flex_col()
                .overflow_hidden()
                .rounded(px(4.))
                .border_1()
                .border_color(theme.border)
                .bg(theme.group_box)
                .child(
                    div()
                        .h(px(76.))
                        .overflow_hidden()
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(theme.muted)
                        .child(if let Some(path) = thumb {
                            img(path)
                                .size_full()
                                .object_fit(ObjectFit::Cover)
                                .into_any_element()
                        } else {
                            glyph(mode_icon(shot.mode), 23., theme.muted_foreground)
                                .into_any_element()
                        }),
                )
                .child(
                    div()
                        .px(px(7.))
                        .pt(px(5.))
                        .text_size(px(10.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .truncate()
                        .child(format!(
                            "{:02} · {}",
                            i + 1,
                            shot.family.mode_label(shot.mode)
                        )),
                )
                .child(
                    div()
                        .px(px(7.))
                        .pt(px(2.))
                        .flex_1()
                        .min_h_0()
                        .text_size(px(10.))
                        .text_color(theme.muted_foreground)
                        .line_clamp(2)
                        .child(title_from_prompt(&shot.prompt, shot.mode)),
                )
                .child(footer);
            strip = strip.child(card);
        }
        strip = strip.child(
            div()
                .id("shot-add")
                .w(px(126.))
                .h(px(164.))
                .flex_shrink_0()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(6.))
                .rounded(px(4.))
                .border_1()
                .border_dashed()
                .border_color(theme.border)
                .cursor_pointer()
                .text_color(theme.muted_foreground)
                .hover(move |s| s.bg(theme.button_secondary_hover))
                .on_click(cx.listener(|u, _, _, cx| u.save_current_shot(cx)))
                .child(glyph(IconName::Plus, 18., theme.muted_foreground))
                .child(div().text_size(px(10.5)).child(tr!("ui.add_shot"))),
        );

        div()
            .h(px(BOARD_HEIGHT))
            .flex_shrink_0()
            .flex()
            .flex_col()
            .bg(theme.group_box)
            .border_t_1()
            .border_color(theme.border)
            .child(
                div()
                    .h(px(30.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .px(px(10.))
                    .bg(header_bg(cx))
                    .border_b_1()
                    .border_color(theme.border)
                    .child(
                        row()
                            .gap(px(6.))
                            .child(glyph(IconName::Layers, 13., theme.muted_foreground))
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(tr!("ui.storyboard")),
                            ),
                    )
                    .child(badge(cx, self.board.shots.len().to_string()))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_size(px(10.5))
                            .text_color(theme.muted_foreground)
                            .child(tr!("ui.storyboard_note")),
                    ),
            )
            .child(strip)
    }
}
