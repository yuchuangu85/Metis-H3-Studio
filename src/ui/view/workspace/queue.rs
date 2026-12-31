use super::*;
use crate::ui::view::job_actions::delete_job_on_click;

impl Studio {
    pub(super) fn queue_dock(&self, height: f32, cx: &Context<Self>) -> Div {
        #[cfg(test)]
        self.renders.queue.set(self.renders.queue.get() + 1);
        let theme = cx.theme();
        let (total, _) = self.jobs.snapshot.recent_jobs(0, false);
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

        let rows = if total == 0 {
            div()
                .h(px(110.))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(11.))
                .text_color(theme.muted_foreground)
                .child(tr!("ui.queue_empty"))
                .into_any_element()
        } else {
            // Rows have a fixed height. Build controls only for the visible range,
            // not for every historical job on each progress update.
            uniform_list(
                "queue-dock-list",
                total,
                cx.processor(|studio, range: std::ops::Range<usize>, _, cx| {
                    let (_, jobs) = studio.jobs.snapshot.recent_jobs(range.end, false);
                    range
                        .filter_map(|i| {
                            let job = jobs.get(i)?;
                            Some(
                                queue_row(
                                    i,
                                    job,
                                    studio.jobs.snapshot.poster(job),
                                    studio.jobs.selected_job.as_deref() == Some(job.id.as_str()),
                                    queue_actions(job, cx),
                                    cx,
                                    cx.listener(select_job_on_click(job.id.clone())),
                                )
                                .test_support(),
                            )
                        })
                        .collect::<Vec<_>>()
                }),
            )
            .track_scroll(&self.jobs.queue_scroll)
            .size_full()
            .into_any_element()
        };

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
                    .child(thin_scrollbar(
                        "queue-scrollbar",
                        &self.jobs.queue_scroll.0.borrow().base_handle,
                    )),
            )
    }

    pub(super) fn queue_strip(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let (total, jobs) = self.jobs.snapshot.recent_jobs(1, false);
        let shown = jobs.first();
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
            .w_full()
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

fn queue_row(
    i: usize,
    job: &Job,
    poster: Option<PathBuf>,
    selected_job: bool,
    actions: Div,
    cx: &App,
    on_select: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let theme = cx.theme();
    let (resolution, steps) = job_spec_columns(&job.request);
    div()
        .id(format!("queue-row-{}", job.id))
        .w_full()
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
        .on_click(on_select)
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
                .child(row_thumbnail(
                    &job.request,
                    poster,
                    ThumbnailSize::Queue,
                    cx,
                ))
                .child(
                    div()
                        .min_w_0()
                        .text_size(px(11.))
                        .truncate()
                        .child(job_title(job)),
                ),
        )
        .child(queue_spec(96., resolution, cx))
        .child(queue_spec(66., steps, cx))
        .child(queue_elapsed(job, cx))
        .child(actions)
}

fn queue_spec(width: f32, text: String, cx: &App) -> Div {
    div()
        .w(px(width))
        .flex_shrink_0()
        .text_size(px(10.5))
        .text_color(cx.theme().muted_foreground)
        .truncate()
        .child(text)
}

fn queue_elapsed(job: &Job, cx: &App) -> Div {
    let theme = cx.theme();
    div()
        .w(px(88.))
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap(px(4.))
        .text_size(px(10.5))
        .text_color(theme.muted_foreground)
        .when_some(elapsed_label(job), |p, elapsed| {
            p.child(glyph(IconName::Clock, 11., theme.muted_foreground))
                .child(tr!("ui.elapsed", @time = elapsed))
        })
}

fn queue_actions(job: &Job, cx: &Context<Studio>) -> Div {
    let theme = cx.theme();
    let regenerate_request = job.request.clone();
    div()
        .w(px(128.))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_end()
        .gap(px(2.))
        .when(
            matches!(job.status, Status::Running | Status::Queued),
            |p| {
                let cancel_id = job.id.clone();
                p.child(small_icon_button(
                    format!("queue-cancel-{}", job.id),
                    IconName::CircleX,
                    tr!("ui.cancel_task"),
                    cx,
                    move |u, _, _, cx| u.cancel_job(cancel_id.clone(), cx),
                ))
            },
        )
        .child(
            badge(cx, tr!("ui.regenerate"))
                .id(format!("queue-regenerate-{}", job.id))
                .cursor_pointer()
                .hover(move |s| s.bg(theme.button_secondary_hover))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(move |u, _, w, cx| {
                    u.load(&regenerate_request, w, cx);
                })),
        )
        .child(small_icon_button(
            format!("queue-delete-{}", job.id),
            IconName::Trash,
            tr!("ui.delete_work"),
            cx,
            delete_job_on_click(job),
        ))
}
