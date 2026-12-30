use super::*;

impl Studio {
    pub(super) fn gallery_selected_job(&self) -> Option<Job> {
        let (_, jobs) = self.jobs.snapshot.recent_jobs(120, true);
        if let Some(id) = &self.jobs.selected_job
            && let Some(job) = jobs.iter().copied().find(|job| &job.id == id)
        {
            return Some(job.clone());
        }
        jobs.into_iter().next().cloned()
    }

    pub(super) fn gallery_grid(
        &self,
        selected: Option<&Job>,
        width: f32,
        cx: &Context<Self>,
    ) -> Div {
        let theme = cx.theme();
        let (count, jobs) = self.jobs.snapshot.recent_jobs(120, true);
        if count == 0 {
            return div()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .flex()
                .items_center()
                .justify_center()
                .p(px(24.))
                .child(
                    empty_state(
                        cx,
                        IconName::Image,
                        tr!("studio.gallery_empty"),
                        tr!("studio.gallery_hint"),
                    )
                    .w(px(380.))
                    .child(primary_action(
                        "start-creating",
                        IconName::Clapperboard,
                        tr!("studio.start"),
                        true,
                        cx,
                        |u, _, _, cx| u.go_workspace(Page::Create, cx),
                    )),
                );
        }
        let columns = gallery_columns(width - 24.);
        let mut cards = div()
            .grid()
            .grid_cols(columns)
            .gap(px(GALLERY_GAP))
            .w_full();
        for job in jobs {
            let selected = selected.is_some_and(|current| current.id == job.id);
            let id = job.id.clone();
            let duration = duration_label(job);
            let mut cover = div()
                .relative()
                .w_full()
                .aspect_ratio(16. / 9.)
                .overflow_hidden()
                .rounded(px(4.))
                .bg(theme.muted)
                .border_1()
                .border_color(if selected { theme.link } else { theme.border });
            if let Some(file) = self.jobs.snapshot.poster(job) {
                cover = cover.child(img(file).size_full().object_fit(poster_fit(job)));
            } else {
                cover = cover.child(
                    div()
                        .size_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(glyph(
                            mode_icon(job.request.mode),
                            22.,
                            theme.muted_foreground,
                        )),
                );
            }
            if selected {
                cover = cover.child(
                    div()
                        .absolute()
                        .left(px(6.))
                        .top(px(6.))
                        .size(px(18.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_full()
                        .bg(theme.link)
                        .child(glyph(IconName::Check, 11., theme.background)),
                );
            }
            if let Some(duration) = duration {
                cover = cover.child(
                    div()
                        .absolute()
                        .right(px(6.))
                        .bottom(px(6.))
                        .px(px(5.))
                        .py(px(2.))
                        .rounded(px(2.))
                        .bg(theme.background.opacity(0.8))
                        .text_size(px(10.))
                        .text_color(theme.foreground)
                        .child(duration),
                );
            }
            cards = cards.child(
                div()
                    .id(format!("work-{}", job.id))
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .cursor_pointer()
                    .on_click(cx.listener(move |u, _, _, cx| {
                        u.jobs.selected_job = Some(id.clone());
                        cx.notify();
                    }))
                    .child(cover)
                    .child(
                        div().flex().items_center().gap(px(6.)).px(px(2.)).child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap(px(2.))
                                .child(
                                    div()
                                        .text_size(px(11.5))
                                        .text_color(theme.foreground)
                                        .font_weight(if selected {
                                            FontWeight::SEMIBOLD
                                        } else {
                                            FontWeight::NORMAL
                                        })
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
                                            job.request.family.mode_label(job.request.mode),
                                            Self::job_specs(job)
                                        )),
                                ),
                        ),
                    ),
            );
        }

        div()
            .relative()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .overflow_hidden()
            .bg(theme.background)
            .child(
                div()
                    .id("gallery-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&self.jobs.gallery_scroll)
                    .p(px(12.))
                    .child(cards)
                    .when(count > 120, |p| {
                        p.child(
                            div()
                                .pt(px(8.))
                                .text_size(px(10.5))
                                .text_color(theme.muted_foreground)
                                .child(tr!("ui.recent_count_named", @count = count)),
                        )
                    }),
            )
            .child(thin_scrollbar(
                "gallery-scrollbar",
                &self.jobs.gallery_scroll,
            ))
    }
}
