use super::*;

impl Studio {
    pub(in crate::ui::view::workspace) fn toolbar(&self, width: f32, cx: &Context<Self>) -> Div {
        match self.workspace.page {
            Page::Create => self.generate_toolbar(width, cx),
            Page::Board => self.storyboard_toolbar(width, cx),
            Page::Library => self.gallery_toolbar(cx),
            // Settings pages have their own sidebar title; keep the titlebar as the way back.
            Page::Setup | Page::Preferences => div(),
            _ => self.aux_toolbar(cx),
        }
    }

    fn toolbar_root(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        div()
            .h(px(TOOLBAR_HEIGHT))
            .flex()
            .items_center()
            .gap(px(8.))
            .px(px(10.))
            .bg(header_bg(cx))
            .border_b_1()
            .border_color(theme.border)
    }

    fn generate_toolbar(&self, _width: f32, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        self.toolbar_root(cx)
            .child(
                // A bare Select fills the whole free toolbar width. The row
                // wrapper keeps it content-sized and vertically centred.
                row().child(
                    Select::new(&self.form.family_select)
                        .id("family-select")
                        .appearance(false)
                        .small()
                        .h(px(28.))
                        .text_size(px(12.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.foreground)
                        .bg(theme.transparent)
                        .border_1()
                        .border_color(theme.border)
                        .rounded(px(4.))
                        .accessibility_label(tr!("family.label"))
                        // Wide enough for the longest label both in the trigger
                        // and in the menu row (which adds a check icon).
                        .w(px(126.)),
                ),
            )
            .child(divider(cx))
            .child(
                row()
                    .gap(px(4.))
                    .child(glyph(IconName::Clapperboard, 13., theme.muted_foreground))
                    .child(
                        Select::new(&self.form.mode_select)
                            .id("mode-select")
                            .appearance(false)
                            .small()
                            .h(px(28.))
                            .text_size(px(12.))
                            .font_weight(FontWeight::NORMAL)
                            .text_color(theme.foreground)
                            .bg(theme.transparent)
                            .border_1()
                            .border_color(theme.border)
                            .rounded(px(4.))
                            .accessibility_label(tr!("ui.mode_label"))
                            .w(px(220.)),
                    ),
            )
            .child(div().flex_1())
            .child(icon_button(
                "toolbar-save",
                IconName::BookmarkPlus,
                false,
                tr!("ui.save_shot"),
                cx,
                |u, _, _, cx| u.save_current_shot(cx),
            ))
            .when(
                !self.form.mode.upscale() && self.form.mode != Mode::RefModBake,
                |bar| {
                    bar.child(btn(
                        "submit-seed-batch",
                        tr!("ui.seed_batch_4"),
                        false,
                        cx,
                        |u, _, cx| u.submit_seed_matrix(4, cx),
                    ))
                },
            )
            .child(primary_action(
                "submit",
                IconName::Sparkles,
                tr!("ui.submit"),
                !self.jobs.submitting,
                cx,
                |u, _, _, cx| u.submit(cx),
            ))
            .child(self.panel_toggles(cx))
    }

    fn storyboard_toolbar(&self, _width: f32, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        self.toolbar_root(cx)
            .child(
                row()
                    .gap(px(7.))
                    .child(glyph(IconName::Layers, 13., theme.muted_foreground)),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tr!("ui.storyboard")),
            )
            .child(badge(cx, self.board.shots.len().to_string()))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(px(10.5))
                    .text_color(theme.muted_foreground)
                    .child(tr!("ui.storyboard_note")),
            )
            .child(div().flex_1())
            .when(self.has_convertible_keyframe(), |bar| {
                bar.child(btn(
                    "board-convert-video",
                    tr!("ui.keyframes_to_video"),
                    false,
                    cx,
                    |u, _, cx| u.convert_board_keyframes_to_video(cx),
                ))
            })
            .child(icon_button(
                "board-save",
                IconName::BookmarkPlus,
                false,
                tr!("ui.save_shot"),
                cx,
                |u, _, _, cx| u.save_current_shot(cx),
            ))
            .child(primary_action(
                "board-submit",
                IconName::ListVideo,
                tr!("ui.queue_board"),
                self.can_submit_board(),
                cx,
                |u, _, _, cx| u.submit_board(cx),
            ))
            .child(self.panel_toggles(cx))
    }

    fn gallery_toolbar(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let (count, _) = self.jobs.snapshot.recent_jobs(0, true);
        self.toolbar_root(cx)
            .child(
                row()
                    .gap(px(7.))
                    .child(glyph(IconName::Image, 13., theme.muted_foreground)),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tr!("ui.all_works")),
            )
            .child(badge(cx, count.to_string()))
            .child(div().flex_1())
            .child(tooltip_slot(cx, tr!("ui.gallery_summary")))
            .child(self.panel_toggles(cx))
    }

    fn panel_toggles(&self, cx: &Context<Self>) -> Div {
        row()
            .gap(px(2.))
            .child(divider(cx))
            .child(icon_button(
                "panel-browser",
                IconName::PanelLeft,
                self.workspace.browser_open,
                tr!("ui.panel_browser"),
                cx,
                |u, _, _, cx| {
                    u.workspace.browser_open = !u.workspace.browser_open;
                    cx.notify();
                },
            ))
            .child(icon_button(
                "panel-queue",
                IconName::PanelBottom,
                self.workspace.queue_open,
                tr!("ui.panel_queue"),
                cx,
                |u, _, _, cx| {
                    u.workspace.queue_open = !u.workspace.queue_open;
                    cx.notify();
                },
            ))
            .child(icon_button(
                "panel-inspector",
                IconName::PanelRight,
                self.workspace.inspector_open,
                tr!("ui.panel_inspector"),
                cx,
                |u, _, _, cx| {
                    u.workspace.inspector_open = !u.workspace.inspector_open;
                    cx.notify();
                },
            ))
    }

    fn aux_toolbar(&self, cx: &Context<Self>) -> Div {
        self.toolbar_root(cx)
            .child(icon_button(
                "aux-back",
                IconName::ArrowLeft,
                false,
                tr!("ui.back"),
                cx,
                |u, _, _, cx| u.back_to_workspace(cx),
            ))
            .child(divider(cx))
            .child(
                div()
                    .text_size(px(12.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.page_title()),
            )
            .child(div().flex_1())
    }
}
