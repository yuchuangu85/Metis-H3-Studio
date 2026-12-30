use super::*;
use gpui_kit::component::{WindowExt, notification::Notification};

fn notification_tone(kind: NotificationKind, cx: &Context<Studio>) -> (IconName, Hsla) {
    let theme = cx.theme();
    match kind {
        NotificationKind::Notice => (IconName::Info, theme.success),
        NotificationKind::Warning => (IconName::TriangleAlert, theme.warning),
        NotificationKind::Error => (IconName::CircleX, theme.danger),
    }
}

impl Studio {
    pub(super) fn status_bar(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let ready = backend::executable(match self.settings.family {
            ModelFamily::LtxVideo => &self.settings.ltx.engine,
            ModelFamily::Wan22 => &self.settings.wan.engine,
            ModelFamily::HunyuanVideo15 => &self.settings.hunyuan.engine,
            ModelFamily::H3 => &self.settings.engine,
        });
        let engine_label = if ready {
            tr!("studio.local")
        } else {
            tr!("ui.check_models")
        };
        let (counts, current) = self.jobs.snapshot.status_overview(
            self.jobs.selected_job.as_deref(),
            self.workspace.page == Page::Jobs,
        );
        // While a job runs, the status bar follows it instead of showing a
        // previously selected or completed task.
        let current = if counts
            .iter()
            .any(|(status, count)| *status == Status::Running && *count > 0)
        {
            Some(Status::Running)
        } else {
            current
        };
        let mut counts_row = row().items_center().gap(px(9.));
        for (status, count) in counts {
            let color = status_color(status, cx);
            counts_row = counts_row.child(
                row()
                    .items_center()
                    .gap(px(4.))
                    .flex_shrink_0()
                    .child(div().size(px(5.)).rounded_full().bg(color))
                    .child(
                        div()
                            .text_size(px(10.))
                            .text_color(theme.muted_foreground)
                            .child(crate::ui::status(status)),
                    )
                    .child(
                        div()
                            .text_size(px(10.))
                            .text_color(theme.foreground)
                            .child(count.to_string()),
                    ),
            );
        }
        let engine_status = div()
            .id("status-engine")
            .h_full()
            .flex()
            .items_center()
            .gap(px(6.))
            .px(px(10.))
            .flex_shrink_0()
            .cursor_pointer()
            .aria_label(tr!("ui.engine_models"))
            .hover(move |s| s.bg(theme.button_secondary_hover))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(|u, _, _, cx| u.open_aux(Page::Setup, cx)))
            .child(div().size(px(6.)).rounded_full().bg(if ready {
                theme.success
            } else {
                theme.warning
            }))
            .child(
                div()
                    .text_size(px(10.5))
                    .text_color(theme.muted_foreground)
                    .child(engine_label),
            );
        let current = row()
            .items_center()
            .gap(px(5.))
            .flex_shrink_0()
            .pr(px(10.))
            .child(
                div()
                    .text_size(px(10.))
                    .text_color(theme.muted_foreground)
                    .child(tr!("ui.current_task")),
            )
            .when_some(current, |p, status| {
                let color = status_color(status, cx);
                p.child(div().size(px(5.)).rounded_full().bg(color)).child(
                    div()
                        .text_size(px(10.))
                        .text_color(color)
                        .child(crate::ui::status(status)),
                )
            })
            .when(current.is_none(), |p| {
                p.child(
                    div()
                        .text_size(px(10.))
                        .text_color(theme.muted_foreground)
                        .child(tr!("common.not_selected")),
                )
            });
        div()
            .h(px(26.))
            .flex_shrink_0()
            .flex()
            .items_center()
            .bg(header_bg(cx))
            .border_t_1()
            .border_color(theme.border)
            .child(engine_status)
            .child(div().w(px(1.)).h(px(12.)).bg(theme.border))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .overflow_hidden()
                    .px(px(10.))
                    .child(counts_row),
            )
            .child(current)
    }

    pub(super) fn titlebar(&self, cx: &Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        TitleBar::new()
            .bg(theme.title_bar)
            .border_color(theme.title_bar_border)
            .text_color(theme.foreground)
            .pl(px(0.))
            .child(
                div()
                    .grid()
                    .grid_cols(3)
                    .items_center()
                    .w_full()
                    .h_full()
                    .pl(px(80.))
                    .pr(px(8.))
                    .child(
                        row()
                            .gap(px(8.))
                            .child(
                                div()
                                    .size(px(20.))
                                    .rounded(px(4.))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .bg(theme.button_primary)
                                    .child(glyph(
                                        IconName::Film,
                                        12.,
                                        theme.button_primary_foreground,
                                    )),
                            )
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child("Metis H3 Studio"),
                            ),
                    )
                    .child(
                        row()
                            .justify_center()
                            .gap(px(2.))
                            .children(self.workspace_tabs(cx)),
                    )
                    .child(
                        row()
                            .justify_end()
                            .gap(px(4.))
                            .child(
                                div()
                                    .id("top-models")
                                    .h(px(22.))
                                    .px(px(7.))
                                    .rounded(px(4.))
                                    .flex()
                                    .items_center()
                                    .gap(px(4.))
                                    .cursor_pointer()
                                    .text_size(px(10.5))
                                    .text_color(theme.muted_foreground)
                                    .hover(move |s| s.bg(theme.button_secondary_hover))
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                        cx.stop_propagation()
                                    })
                                    .on_click(
                                        cx.listener(|u, _, _, cx| u.open_aux(Page::Setup, cx)),
                                    )
                                    .child(glyph(IconName::Cpu, 12., theme.muted_foreground))
                                    .child(tr!("ui.engine_models")),
                            )
                            .child(self.notification_button(cx))
                            .child(icon_button(
                                "top-preferences",
                                IconName::Settings,
                                false,
                                tr!("ui.settings"),
                                cx,
                                |u, _, _, cx| u.open_aux(Page::Preferences, cx),
                            ))
                            .child(icon_button(
                                "top-guide",
                                IconName::CircleQuestionMark,
                                false,
                                tr!("ui.guide"),
                                cx,
                                |u, _, _, cx| u.open_aux(Page::Guide, cx),
                            )),
                    ),
            )
    }

    fn notification_button(&self, cx: &Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let active = self.notifications.open;
        let severity = self.notifications.highest_kind();
        let severity_color = severity.map(|kind| match kind {
            NotificationKind::Notice => theme.success,
            NotificationKind::Warning => theme.warning,
            NotificationKind::Error => theme.danger,
        });
        let color = severity_color.unwrap_or(if active {
            theme.link
        } else {
            theme.muted_foreground
        });
        let badge_text = match severity {
            Some(NotificationKind::Error) => theme.danger_foreground,
            Some(NotificationKind::Warning) => theme.warning_foreground,
            Some(NotificationKind::Notice) => theme.success_foreground,
            None => theme.danger_foreground,
        };
        let label = tr!("ui.notifications");
        let unread = self.notifications.unread;
        div()
            .id("top-notifications")
            .relative()
            .size(px(26.))
            .rounded(px(4.))
            .flex()
            .items_center()
            .justify_center()
            .flex_shrink_0()
            .cursor_pointer()
            .text_color(color)
            .aria_label(label)
            .tooltip(move |window, cx| Tooltip::new(label).build(window, cx))
            .when(active, |p| p.bg(theme.link.opacity(0.14)))
            .hover(move |s| s.bg(theme.button_secondary_hover))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(|u, _, _, cx| {
                u.notifications.toggle();
                cx.notify();
            }))
            .child(glyph(IconName::Bell, 14., color))
            .when(unread > 0, |p| {
                let count = if unread > 99 {
                    "99+".to_owned()
                } else {
                    unread.to_string()
                };
                p.child(
                    div()
                        .absolute()
                        .top(px(1.))
                        .right(px(0.))
                        .min_w(px(14.))
                        .h(px(14.))
                        .px(px(3.))
                        .rounded_full()
                        .bg(severity_color.unwrap_or(theme.danger))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            div()
                                .text_size(px(8.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(badge_text)
                                .child(count),
                        ),
                )
            })
    }

    pub(super) fn notification_overlay(&self, cx: &Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let mut list = div()
            .id("notification-list")
            .flex()
            .flex_col()
            .min_h_0()
            .max_h(px(390.))
            .overflow_y_scroll();
        if self.notifications.items.is_empty() {
            list = list.child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(px(7.))
                    .px(px(16.))
                    .py(px(38.))
                    .child(glyph(IconName::Bell, 24., theme.muted_foreground))
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(theme.muted_foreground)
                            .child(tr!("ui.notifications_empty")),
                    ),
            );
        } else {
            for (index, item) in self.notifications.items.iter().enumerate().rev() {
                let (icon, color) = notification_tone(item.kind, cx);
                let message = item.message.clone();
                let level = tr!(item.kind.label_key());
                let mut message_box = div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(5.))
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(theme.foreground)
                            .child(message.clone()),
                    );
                if !item.downloads.is_empty() {
                    let mut actions = div().flex().flex_wrap().gap(px(4.));
                    for (download_index, download) in item.downloads.iter().enumerate() {
                        let entries = download.entries.clone();
                        actions = actions.child(btn(
                            format!("notification-download-{index}-{download_index}"),
                            download.label.clone(),
                            false,
                            cx,
                            move |u, _, cx| u.start_missing_download(entries.clone(), cx),
                        ));
                    }
                    message_box = message_box.child(actions);
                }
                list = list.child(
                    div()
                        .flex()
                        .items_start()
                        .gap(px(9.))
                        .px(px(12.))
                        .py(px(10.))
                        .when(index != 0, |p| p.border_b_1().border_color(theme.border))
                        .child(
                            div()
                                .flex_shrink_0()
                                .flex()
                                .items_center()
                                .gap(px(4.))
                                .px(px(6.))
                                .py(px(4.))
                                .rounded(px(4.))
                                .bg(color.opacity(0.12))
                                .child(glyph(icon, 12., color))
                                .child(
                                    div()
                                        .text_size(px(9.5))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(color)
                                        .child(level),
                                ),
                        )
                        .child(message_box)
                        .child(small_icon_button(
                            format!("notification-copy-{index}"),
                            IconName::Copy,
                            tr!("ui.copy"),
                            cx,
                            move |_, _, window, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(message.clone()));
                                window.push_notification(
                                    Notification::success(tr!("ui.copied")).id::<CopiedToast>(),
                                    cx,
                                );
                                cx.notify();
                            },
                        )),
                );
            }
        }
        let panel = div()
            .id("notification-panel")
            .absolute()
            .top(px(38.))
            .right(px(8.))
            .w(px(380.))
            .max_h(px(470.))
            .flex()
            .flex_col()
            .rounded(px(8.))
            .border_1()
            .border_color(theme.border)
            .bg(theme.group_box)
            .overflow_hidden()
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .h(px(38.))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .px(px(12.))
                    .border_b_1()
                    .border_color(theme.border)
                    .child(glyph(
                        IconName::Bell,
                        14.,
                        self.notifications
                            .highest_kind()
                            .map(|kind| notification_tone(kind, cx).1)
                            .unwrap_or(theme.link),
                    ))
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(12.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(tr!("ui.notifications")),
                    )
                    .when(!self.notifications.items.is_empty(), |p| {
                        p.child(badge(cx, self.notifications.items.len().to_string()))
                    })
                    .child(icon_button(
                        "notifications-close",
                        IconName::X,
                        false,
                        tr!("ui.close"),
                        cx,
                        |u, _, _, cx| {
                            u.notifications.close();
                            cx.notify();
                        },
                    )),
            )
            .child(list);
        div()
            .id("notification-backdrop")
            .absolute()
            .inset_0()
            .occlude()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|u, _, _, cx| {
                    u.notifications.close();
                    cx.notify();
                }),
            )
            .child(panel)
    }

    fn workspace_tabs(&self, cx: &Context<Self>) -> Vec<AnyElement> {
        [
            (
                Page::Create,
                tr!("ui.workspace_generate"),
                IconName::Clapperboard,
            ),
            (
                Page::Board,
                tr!("ui.workspace_storyboard"),
                IconName::Layers,
            ),
            (Page::Library, tr!("ui.workspace_gallery"), IconName::Image),
        ]
        .into_iter()
        .map(|(page, label, icon)| {
            let active = self.workspace.page == page;
            let theme = cx.theme();
            let color = if active {
                theme.foreground
            } else {
                theme.muted_foreground
            };
            div()
                .id(format!("workspace-{page:?}"))
                .relative()
                .h_full()
                .flex()
                .items_center()
                .gap(px(5.))
                .px(px(13.))
                .text_size(px(11.5))
                .text_color(color)
                .cursor_pointer()
                .when(active, |p| p.font_weight(FontWeight::SEMIBOLD))
                .hover(move |s| s.text_color(theme.foreground))
                .on_click(cx.listener(move |u, _, _, cx| u.go_workspace(page, cx)))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(glyph(icon, 12., color))
                .child(label)
                .when(active, |p| {
                    p.child(
                        div()
                            .absolute()
                            .bottom(px(0.))
                            .left(px(12.))
                            .right(px(12.))
                            .h(px(2.))
                            .rounded(px(1.))
                            .bg(theme.link),
                    )
                })
                .into_any_element()
        })
        .collect()
    }

    pub(super) fn toolbar(&self, width: f32, cx: &Context<Self>) -> Div {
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
            .when(self.convertible_keyframe_count() > 0, |bar| {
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
