use super::*;

impl Studio {
    fn selected_or_latest_job(&self, jobs: &[Job]) -> Option<Job> {
        if let Some(id) = &self.selected_job
            && let Some(job) = jobs.iter().find(|job| &job.id == id)
        {
            return Some(job.clone());
        }
        jobs.first().cloned()
    }

    pub(super) fn job_side_panel(
        &self,
        job: Option<&Job>,
        gallery: bool,
        width: f32,
        cx: &Context<Self>,
    ) -> Div {
        let theme = cx.theme();
        let title = if gallery {
            tr!("ui.info")
        } else {
            tr!("ui.task_detail")
        };
        div()
            .w(px(width))
            .h_full()
            .min_h_0()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .bg(theme.group_box)
            .border_l_1()
            .border_color(theme.border)
            .child(
                div()
                    .h(px(30.))
                    .flex()
                    .items_stretch()
                    .bg(header_bg(cx))
                    .border_b_1()
                    .border_color(theme.border)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .px(px(11.))
                            .border_b_2()
                            .border_color(theme.link)
                            .child(glyph(
                                if gallery {
                                    IconName::Info
                                } else {
                                    IconName::ListVideo
                                },
                                13.,
                                theme.muted_foreground,
                            ))
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(title),
                            ),
                    ),
            )
            .child(
                div()
                    .id(if gallery {
                        "gallery-inspector-scroll"
                    } else {
                        "job-inspector-scroll"
                    })
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .when_some(job, |p, job| p.child(self.job_detail(job, gallery, cx)))
                    .when(job.is_none(), |p| {
                        p.child(
                            div()
                                .p(px(12.))
                                .text_size(px(11.))
                                .text_color(theme.muted_foreground)
                                .child(tr!("ui.queue_empty")),
                        )
                    }),
            )
    }

    fn job_detail(&self, job: &Job, gallery: bool, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let mut panel = div().flex().flex_col().child(
            div().px(px(10.)).pt(px(10.)).child(
                div()
                    .w_full()
                    .aspect_ratio(16. / 9.)
                    .overflow_hidden()
                    .rounded(px(4.))
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.background)
                    .flex()
                    .items_center()
                    .justify_center()
                    .when_some(poster(job), |p, file| {
                        p.child(img(file).size_full().object_fit(ObjectFit::Contain))
                    })
                    .when(poster(job).is_none(), |p| {
                        p.child(glyph(
                            mode_icon(job.request.mode),
                            24.,
                            theme.muted_foreground,
                        ))
                    }),
            ),
        );
        panel = panel.child(
            div()
                .flex()
                .items_start()
                .justify_between()
                .gap(px(8.))
                .px(px(10.))
                .pt(px(8.))
                .pb(px(7.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(3.))
                        .child(
                            div()
                                .text_size(px(12.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .truncate()
                                .child(job_title(job)),
                        )
                        .child(
                            div()
                                .text_size(px(10.5))
                                .text_color(theme.muted_foreground)
                                .truncate()
                                .child(format!(
                                    "{} · {}",
                                    job.request.mode.name(),
                                    Self::job_specs(job)
                                )),
                        ),
                ),
        );
        let mut actions = div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .px(px(10.))
            .pb(px(9.))
            .child(self.job_actions(job, gallery, cx));
        if gallery {
            actions = actions.child(
                row()
                    .flex_wrap()
                    .child(self.copy_prompt_button(job, cx))
                    .child(self.delete_work_button(job, cx)),
            );
        }
        panel = panel.child(actions);
        panel = panel.child(
            div()
                .px(px(10.))
                .pb(px(9.))
                .child(
                    div()
                        .text_size(px(10.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.muted_foreground)
                        .child(tr!("ui.prompt_label")),
                )
                .child(
                    div()
                        .pt(px(3.))
                        .text_size(px(11.))
                        .text_color(theme.foreground)
                        .max_h(px(86.))
                        .overflow_hidden()
                        .child(job.request.prompt.clone()),
                ),
        );
        if !job.message.is_empty() {
            panel = panel.child(
                div()
                    .px(px(10.))
                    .pb(px(9.))
                    .child(
                        div()
                            .text_size(px(10.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.muted_foreground)
                            .child(tr!("ui.info")),
                    )
                    .child(
                        div()
                            .pt(px(3.))
                            .text_size(px(10.5))
                            .text_color(theme.muted_foreground)
                            .max_h(px(72.))
                            .overflow_hidden()
                            .child(
                                job.message
                                    .lines()
                                    .rev()
                                    .take(6)
                                    .collect::<Vec<_>>()
                                    .into_iter()
                                    .rev()
                                    .collect::<Vec<_>>()
                                    .join("\n"),
                            ),
                    ),
            );
        }
        panel
    }

    pub(super) fn jobs_page(&self, width: f32, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let (total, jobs) = self.queue.recent_jobs(120, false);
        let selected = self.selected_or_latest_job(&jobs);
        let inspector_width = if width < 1120. {
            INSPECTOR_COMPACT_WIDTH
        } else {
            INSPECTOR_WIDTH
        };
        let list: AnyElement = if jobs.is_empty() {
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .items_center()
                .justify_center()
                .p(px(24.))
                .child(empty_state(
                    cx,
                    IconName::ListVideo,
                    tr!("studio.tasks_empty"),
                    tr!("studio.tasks_hint"),
                ))
                .into_any_element()
        } else {
            let mut rows = div().flex().flex_col();
            for job in &jobs {
                let id = job.id.clone();
                let selected_job = selected
                    .as_ref()
                    .is_some_and(|current| current.id == job.id);
                let row = div()
                    .id(format!("job-row-{}", job.id))
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .px(px(10.))
                    .py(px(8.))
                    .border_b_1()
                    .border_color(theme.border)
                    .cursor_pointer()
                    .when(selected_job, |p| p.bg(theme.link.opacity(0.14)))
                    .hover(move |s| s.bg(theme.button_secondary_hover))
                    .on_click(cx.listener(move |u, _, _, cx| {
                        u.selected_job = Some(id.clone());
                        cx.notify();
                    }))
                    .child(
                        div()
                            .w(px(64.))
                            .h(px(36.))
                            .flex_shrink_0()
                            .overflow_hidden()
                            .rounded(px(2.))
                            .bg(theme.muted)
                            .flex()
                            .items_center()
                            .justify_center()
                            .when_some(poster(job), |p, file| {
                                p.child(img(file).size_full().object_fit(poster_fit(job)))
                            })
                            .when(poster(job).is_none(), |p| {
                                p.child(glyph(
                                    mode_icon(job.request.mode),
                                    17.,
                                    theme.muted_foreground,
                                ))
                            }),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(3.))
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .font_weight(if selected_job {
                                        FontWeight::SEMIBOLD
                                    } else {
                                        FontWeight::NORMAL
                                    })
                                    .truncate()
                                    .child(job_title(job)),
                            )
                            .child(
                                div()
                                    .text_size(px(10.5))
                                    .text_color(theme.muted_foreground)
                                    .truncate()
                                    .child(format!(
                                        "{} · {}",
                                        job.request.mode.name(),
                                        Self::job_specs(job)
                                    )),
                            ),
                    );
                rows = rows.child(row);
            }
            div()
                .id("jobs-scroll")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .child(
                    div()
                        .h(px(30.))
                        .flex()
                        .items_center()
                        .justify_between()
                        .px(px(10.))
                        .bg(header_bg(cx))
                        .border_b_1()
                        .border_color(theme.border)
                        .child(
                            row()
                                .gap(px(6.))
                                .child(glyph(IconName::ListVideo, 13., theme.muted_foreground))
                                .child(
                                    div()
                                        .text_size(px(11.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(tr!("ui.jobs")),
                                ),
                        )
                        .child(badge(cx, total.to_string())),
                )
                .child(rows)
                .when(total > 120, |p| {
                    p.child(
                        div()
                            .p(px(10.))
                            .text_size(px(10.5))
                            .text_color(theme.muted_foreground)
                            .child(tr!("ui.recent_count", total)),
                    )
                })
                .into_any_element()
        };

        div()
            .flex_1()
            .min_h_0()
            .flex()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .bg(theme.background)
                    .child(list),
            )
            .child(self.job_side_panel(selected.as_ref(), false, inspector_width, cx))
    }
}
