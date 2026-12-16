use super::*;

impl Studio {
    pub(super) fn browser_panel(&self, width: f32, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let (total, recent) = self.jobs.snapshot.recent_browser_jobs(8);
        let mut list = div()
            .id("shot-browser-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.workspace.browser_scroll)
            .px(px(4.))
            .pb(px(6.))
            .child(self.current_workbench_row(cx));

        if !self.board.shots.is_empty() {
            list = list.child(section_label(
                cx,
                tr!("ui.board_shots"),
                Some(self.board.shots.len()),
            ));
            for (i, shot) in self.board.shots.iter().enumerate() {
                let title = title_from_prompt(&shot.prompt, shot.mode);
                let spec = tr!("ui.job_specs", shot.width, shot.height, shot.steps);
                let request = shot.clone();
                list = list.child(
                    self.browser_row(
                        format!("browser-shot-{i}"),
                        false,
                        cx,
                        move |u, _, w, cx| u.load(&request, w, cx),
                    )
                    .child(
                        div()
                            .w(px(54.))
                            .h(px(31.))
                            .flex_shrink_0()
                            .overflow_hidden()
                            .rounded(px(2.))
                            .bg(theme.muted)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(glyph(mode_icon(shot.mode), 15., theme.muted_foreground)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(theme.foreground)
                                    .truncate()
                                    .child(format!("{:02} · {}", i + 1, title)),
                            )
                            .child(
                                div()
                                    .text_size(px(10.))
                                    .text_color(theme.muted_foreground)
                                    .truncate()
                                    .child(spec),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(10.))
                            .text_color(theme.muted_foreground)
                            .child(tr!("ui.load")),
                    ),
                );
            }
        }

        list = list.child(section_label(cx, tr!("ui.recent_results"), Some(total)));
        if recent.is_empty() {
            list = list.child(
                div()
                    .px(px(6.))
                    .py(px(10.))
                    .text_size(px(10.5))
                    .text_color(theme.muted_foreground)
                    .child(tr!("ui.queue_empty_short")),
            );
        }
        for job in recent {
            let id = job.id.clone();
            let row = self
                .browser_row(
                    format!("browser-job-{}", job.id),
                    self.jobs.selected_job.as_deref() == Some(job.id.as_str()),
                    cx,
                    move |u, _, _, cx| {
                        u.jobs.selected_job = Some(id.clone());
                        cx.notify();
                    },
                )
                .child(
                    div()
                        .w(px(54.))
                        .h(px(31.))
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
                                15.,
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
                        .gap(px(2.))
                        .child(
                            div()
                                .text_size(px(11.))
                                .text_color(theme.foreground)
                                .truncate()
                                .child(job_title(job)),
                        )
                        .child(
                            div()
                                .text_size(px(10.))
                                .text_color(theme.muted_foreground)
                                .truncate()
                                .child(format!(
                                    "{} · {}",
                                    job.request.mode.name(),
                                    Self::job_specs(job)
                                )),
                        ),
                );
            list = list.child(row);
        }

        div()
            .w(px(width))
            .h_full()
            .min_h_0()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .bg(theme.group_box)
            .border_r_1()
            .border_color(theme.border)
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
                            .child(glyph(IconName::PanelLeft, 13., theme.muted_foreground))
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(tr!("ui.shots")),
                            ),
                    ),
            )
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(list)
                    .child(thin_scrollbar(
                        "shot-browser-scrollbar",
                        &self.workspace.browser_scroll,
                    )),
            )
    }

    fn current_workbench_row(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        div()
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(8.))
            .px(px(6.))
            .py(px(6.))
            .rounded(px(4.))
            .bg(theme.link.opacity(0.12))
            .child(
                div()
                    .w(px(54.))
                    .h(px(31.))
                    .flex_shrink_0()
                    .rounded(px(2.))
                    .bg(theme.muted)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(glyph(mode_icon(self.form.mode), 15., theme.link)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        div()
                            .text_size(px(11.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .truncate()
                            .child(tr!("ui.workbench")),
                    )
                    .child(
                        div()
                            .text_size(px(10.))
                            .text_color(theme.muted_foreground)
                            .truncate()
                            .child(format!("{} · {}", self.form.mode.name(), tr!("ui.draft"))),
                    ),
            )
    }

    fn browser_row(
        &self,
        id: impl Into<SharedString>,
        selected: bool,
        cx: &Context<Self>,
        f: impl Fn(&mut Studio, &ClickEvent, &mut Window, &mut Context<Studio>) + 'static,
    ) -> Stateful<Div> {
        let theme = cx.theme();
        div()
            .id(id.into())
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(8.))
            .px(px(6.))
            .py(px(6.))
            .rounded(px(4.))
            .cursor_pointer()
            .when(selected, |p| p.bg(theme.link.opacity(0.14)))
            .hover(move |s| s.bg(theme.button_secondary_hover))
            .on_click(cx.listener(move |u, event, w, cx| f(u, event, w, cx)))
    }
}
