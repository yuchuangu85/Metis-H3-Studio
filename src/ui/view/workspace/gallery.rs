use super::*;

impl Studio {
    pub(super) fn gallery_selected_job(&self) -> Option<&Job> {
        let (_, jobs) = self.jobs.snapshot.recent_jobs(120, true);
        if let Some(id) = &self.jobs.selected_job
            && let Some(job) = jobs.iter().find(|job| &job.id == id)
        {
            return Some(job);
        }
        jobs.first().map(AsRef::as_ref)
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
        let row_count = jobs.len().div_ceil(usize::from(columns));
        let selected_id = selected.map(|job| job.id.clone());
        // Supply a definite width for GPUI’s intrinsic row measurement. Otherwise
        // the aspect-ratio covers can measure at their text’s preferred width.
        let cards = uniform_list(
            "gallery-scroll",
            row_count,
            cx.processor(move |studio, range: std::ops::Range<usize>, _, cx| {
                let (_, jobs) = studio.jobs.snapshot.recent_jobs(120, true);
                let cols = usize::from(columns);
                range
                    .map(|index| {
                        let mut row = div()
                            .w(px((width - 24.).max(1.)))
                            .grid()
                            .grid_cols(columns)
                            .gap(px(GALLERY_GAP))
                            .pb(px(GALLERY_GAP));
                        for job in jobs.iter().skip(index * cols).take(cols) {
                            row = row.child(
                                studio
                                    .gallery_card(job, selected_id.as_ref() == Some(&job.id), cx)
                                    .test_support(),
                            );
                        }
                        row
                    })
                    .collect::<Vec<_>>()
            }),
        )
        .track_scroll(&self.jobs.gallery_scroll)
        .size_full();
        div()
            .relative()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .overflow_hidden()
            .bg(theme.background)
            .p(px(12.))
            .child(div().flex_1().min_h_0().child(cards))
            .when(count > 120, |p| {
                p.child(
                    div()
                        .pt(px(8.))
                        .text_size(px(10.5))
                        .text_color(theme.muted_foreground)
                        .child(tr!("ui.recent_count_named", @count = count)),
                )
            })
            .child(thin_scrollbar(
                "gallery-scrollbar",
                &self.jobs.gallery_scroll.0.borrow().base_handle,
            ))
    }

    fn gallery_card(&self, job: &Job, selected: bool, cx: &Context<Self>) -> Stateful<Div> {
        let theme = cx.theme();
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
            )
    }
}
