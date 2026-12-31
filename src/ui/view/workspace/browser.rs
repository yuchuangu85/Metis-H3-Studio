use super::*;

impl Studio {
    pub(super) fn browser_panel(&self, width: f32, cx: &Context<Self>) -> Div {
        #[cfg(test)]
        self.renders.browser.set(self.renders.browser.get() + 1);
        let theme = cx.theme();
        let scroll = &self.workspace.browser_scroll;
        let (total, recent) = self.jobs.snapshot.recent_browser_jobs(20);
        let mut list = div()
            .id("shot-browser-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(scroll)
            .px(px(4.))
            .pb(px(6.));

        if !self.board.shots.is_empty() {
            list = list.child(section_label(
                cx,
                tr!("ui.board_shots"),
                Some(self.board.shots.len()),
            ));
            for (i, shot) in self.board.shots.iter().enumerate() {
                let title = title_from_prompt(&shot.prompt, shot.mode);
                let request = shot.clone();
                list = list.child(
                    browser_row(
                        format!("browser-shot-{i}"),
                        false,
                        row_thumbnail(shot, None, ThumbnailSize::Browser, cx),
                        format!("{:02} · {}", i + 1, title),
                        tr!("ui.job_specs", shot.width, shot.height, shot.steps),
                        cx,
                        cx.listener(move |u, _, w, cx| u.load(&request, w, cx)),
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
        if recent.len() == 0 {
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
            list = list.child(browser_row(
                format!("browser-job-{}", job.id),
                self.jobs.selected_job.as_deref() == Some(job.id.as_str()),
                row_thumbnail(
                    &job.request,
                    self.jobs.snapshot.poster(job),
                    ThumbnailSize::Browser,
                    cx,
                ),
                job_title(job),
                format!(
                    "{} · {}",
                    job.request.family.mode_label(job.request.mode),
                    Self::job_specs(job)
                ),
                cx,
                cx.listener(select_job_on_click(job.id.clone())),
            ));
        }

        browser_frame(width, scroll, list, cx)
    }
}

fn browser_frame(
    width: f32,
    scroll: &ScrollHandle,
    list: Stateful<Div>,
    cx: &Context<Studio>,
) -> Div {
    let theme = cx.theme();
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
        .child(browser_header(cx))
        .child(
            div()
                .relative()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .child(list)
                .child(thin_scrollbar("shot-browser-scrollbar", scroll)),
        )
}

fn browser_header(cx: &Context<Studio>) -> Div {
    let theme = cx.theme();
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
        )
}

fn browser_row(
    id: impl Into<SharedString>,
    selected: bool,
    thumbnail: Div,
    title: String,
    spec: String,
    cx: &App,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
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
        .on_click(on_click)
        .child(thumbnail)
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
                        .child(title),
                )
                .child(
                    div()
                        .text_size(px(10.))
                        .text_color(theme.muted_foreground)
                        .truncate()
                        .child(spec),
                ),
        )
}
