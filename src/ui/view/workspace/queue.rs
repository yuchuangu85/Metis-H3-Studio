use super::*;

impl Studio {
    pub(super) fn queue_dock(&self, height: f32, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let (total, jobs) = self.jobs.snapshot.recent_jobs(usize::MAX, false);
        let head = row()
            .h(px(30.))
            .flex_shrink_0()
            .items_stretch()
            .bg(header_bg(cx))
            .border_b_1()
            .border_color(theme.border)
            .pr(px(4.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .px(px(10.))
                    .border_b_2()
                    .border_color(theme.link)
                    .child(glyph(IconName::ListVideo, 13., theme.muted_foreground))
                    .child(
                        div()
                            .text_size(px(11.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(tr!("ui.queue")),
                    )
                    .child(
                        div()
                            .text_size(px(10.))
                            .text_color(theme.muted_foreground)
                            .child(total.to_string()),
                    ),
            )
            .child(div().flex_1())
            .child(small_icon_button(
                "queue-open-jobs",
                IconName::Maximize2,
                tr!("ui.view_all_jobs"),
                cx,
                |u, _, _, cx| u.open_aux(Page::Jobs, cx),
            ))
            .child(small_icon_button(
                "queue-collapse",
                IconName::ChevronDown,
                tr!("ui.queue_collapse"),
                cx,
                |u, _, _, cx| {
                    u.workspace.queue_open = false;
                    cx.notify();
                },
            ));

        let mut rows = div()
            .id("queue-dock-list")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.jobs.queue_scroll);
        if jobs.is_empty() {
            rows = rows.child(
                div()
                    .h(px(110.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(11.))
                    .text_color(theme.muted_foreground)
                    .child(tr!("ui.queue_empty")),
            );
        }
        for (i, job) in jobs.into_iter().enumerate() {
            let id = job.id.clone();
            let cancel_id = job.id.clone();
            let cancel_button_id = format!("queue-cancel-{}", job.id);
            let cancellable = matches!(job.status, Status::Running | Status::Queued);
            let selected_job = self.jobs.selected_job.as_deref() == Some(job.id.as_str());
            let (resolution, steps) = Self::job_spec_columns(&job.request);
            let elapsed = elapsed_label(job);
            let (delete_title, delete_detail, delete_notice) = Self::delete_confirmation(job);
            let delete_id = job.id.clone();
            let regenerate_request = job.request.clone();
            rows = rows.child(
                div()
                    .id(format!("queue-row-{}", job.id))
                    .h(px(40.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .px(px(10.))
                    .border_b_1()
                    .border_color(theme.border)
                    .cursor_pointer()
                    .when(selected_job, |p| p.bg(theme.link.opacity(0.14)))
                    .hover(move |s| s.bg(theme.button_secondary_hover))
                    .on_click(cx.listener(move |u, _, _, cx| {
                        u.jobs.selected_job = Some(id.clone());
                        cx.notify();
                    }))
                    .child(
                        div()
                            .w(px(20.))
                            .text_size(px(10.))
                            .text_color(theme.muted_foreground)
                            .child(format!("{:02}", i + 1)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(180.))
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                div()
                                    .w(px(36.))
                                    .h(px(20.))
                                    .flex_shrink_0()
                                    .overflow_hidden()
                                    .rounded(px(2.))
                                    .bg(theme.muted)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .when_some(self.jobs.snapshot.poster(job), |p, file| {
                                        p.child(img(file).size_full().object_fit(poster_fit(job)))
                                    })
                                    .when(self.jobs.snapshot.poster(job).is_none(), |p| {
                                        p.child(glyph(
                                            mode_icon(job.request.mode),
                                            11.,
                                            theme.muted_foreground,
                                        ))
                                    }),
                            )
                            .child(
                                div()
                                    .min_w_0()
                                    .text_size(px(11.))
                                    .truncate()
                                    .child(job_title(job)),
                            ),
                    )
                    .child(
                        div()
                            .w(px(96.))
                            .flex_shrink_0()
                            .text_size(px(10.5))
                            .text_color(theme.muted_foreground)
                            .truncate()
                            .child(resolution),
                    )
                    .child(
                        div()
                            .w(px(66.))
                            .flex_shrink_0()
                            .text_size(px(10.5))
                            .text_color(theme.muted_foreground)
                            .truncate()
                            .child(steps),
                    )
                    .child(
                        div()
                            .w(px(88.))
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .text_size(px(10.5))
                            .text_color(theme.muted_foreground)
                            .when_some(elapsed, |p, elapsed| {
                                p.child(glyph(IconName::Clock, 11., theme.muted_foreground))
                                    .child(tr!("ui.elapsed", @time = elapsed))
                            }),
                    )
                    .child(
                        div()
                            .w(px(128.))
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .justify_end()
                            .gap(px(2.))
                            .when(cancellable, |p| {
                                p.child(small_icon_button(
                                    cancel_button_id,
                                    IconName::CircleX,
                                    tr!("ui.cancel_task"),
                                    cx,
                                    move |u, _, _, cx| u.cancel_job(cancel_id.clone(), cx),
                                ))
                            })
                            .child(
                                badge(cx, tr!("ui.regenerate"))
                                    .id(format!("queue-regenerate-{}", job.id))
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(theme.button_secondary_hover))
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                        cx.stop_propagation()
                                    })
                                    .on_click(cx.listener(move |u, _, w, cx| {
                                        u.load(&regenerate_request, w, cx);
                                    })),
                            )
                            .child(small_icon_button(
                                format!("queue-delete-{}", job.id),
                                IconName::Trash,
                                tr!("ui.delete_work"),
                                cx,
                                move |u, _, w, cx| {
                                    u.confirm_delete_job(
                                        delete_id.clone(),
                                        delete_title.clone(),
                                        delete_detail.clone(),
                                        delete_notice.clone(),
                                        w,
                                        cx,
                                    );
                                },
                            )),
                    ),
            );
        }

        div()
            .h(px(height))
            .flex_shrink_0()
            .flex()
            .flex_col()
            .bg(theme.group_box)
            .border_t_1()
            .border_color(theme.border)
            .child(head)
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(rows)
                    .child(thin_scrollbar("queue-scrollbar", &self.jobs.queue_scroll)),
            )
    }

    pub(super) fn queue_strip(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let (total, jobs) = self.jobs.snapshot.recent_jobs(1, false);
        let shown = jobs.into_iter().next();
        let mut left = row().gap(px(6.)).min_w_0().child(glyph(
            IconName::ListVideo,
            12.,
            theme.muted_foreground,
        ));
        if let Some(job) = shown {
            left = left.child(
                div()
                    .min_w_0()
                    .text_size(px(10.5))
                    .text_color(theme.foreground)
                    .truncate()
                    .child(job_title(job)),
            );
        } else {
            left = left.child(
                div()
                    .text_size(px(10.5))
                    .text_color(theme.muted_foreground)
                    .child(tr!("ui.queue_empty_short")),
            );
        }
        div()
            .h(px(QUEUE_STRIP_HEIGHT))
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_between()
            .px(px(10.))
            .bg(theme.group_box)
            .border_t_1()
            .border_color(theme.border)
            .child(left)
            .child(
                row()
                    .gap(px(2.))
                    .child(
                        div()
                            .text_size(px(10.))
                            .text_color(theme.muted_foreground)
                            .child(format!("{} · {}", tr!("ui.queue"), total)),
                    )
                    .child(small_icon_button(
                        "queue-expand",
                        IconName::ChevronUp,
                        tr!("ui.queue_expand"),
                        cx,
                        |u, _, _, cx| {
                            u.workspace.queue_open = true;
                            cx.notify();
                        },
                    ))
                    .child(small_icon_button(
                        "strip-open-jobs",
                        IconName::Maximize2,
                        tr!("ui.view_all_jobs"),
                        cx,
                        |u, _, _, cx| u.open_aux(Page::Jobs, cx),
                    )),
            )
    }
}
