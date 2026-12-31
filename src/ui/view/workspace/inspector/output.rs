use super::*;

impl Studio {
    pub(super) fn inspector_output(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let open = self.workspace.inspector_output_open;
        let timed = self.form.supports_duration() && self.form.workflow.duration_seconds.is_some();
        let width = self.form.width.read(cx).value();
        let height = self.form.height.read(cx).value();
        let seconds_text = self.form.seconds.read(cx).value();
        let frames_text = self.form.frames.read(cx).value();
        let summary = if self.form.mode == Mode::Image {
            format!("{width}×{height} · {}", tr!("ui.still"))
        } else if timed {
            format!(
                "{width}×{height} · {}",
                tr!("ui.seconds", @sec = seconds_text.as_ref())
            )
        } else {
            format!(
                "{width}×{height} · {}",
                tr!("ui.frames_unit", @n = frames_text.as_ref())
            )
        };

        let mut section = div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .px(px(12.))
            .py(px(9.))
            .border_b_1()
            .border_color(theme.border)
            .child(inspector_collapsible_head(
                "inspector-output-toggle",
                tr!("ui.inspector_output"),
                summary,
                open,
                cx,
                |u, _, cx| {
                    u.workspace.inspector_output_open = !u.workspace.inspector_output_open;
                    cx.notify();
                },
            ));

        if !open {
            return section;
        }

        let selected = seconds_text.trim().parse::<u32>().ok();
        let custom_duration = self.form.custom_duration
            || selected.is_some_and(|seconds| !crate::timed::DURATIONS.contains(&seconds));
        section = section.child(self.resolution_controls(cx));
        section = self.timing_fields(section, timed, custom_duration, cx);
        if self.form.supports_duration() {
            section = section.child(self.canvas_toggle(timed, cx));
        }
        let hint = match self.form.family {
            ModelFamily::LtxVideo => tr!("ltx.hint").to_owned(),
            ModelFamily::Wan22 => tr!("wan.hint").to_owned(),
            ModelFamily::HunyuanVideo15 => format!(
                "{} · {}",
                tr!("hunyuan.hint"),
                self.settings.hunyuan.backend.name()
            ),
            _ => return section,
        };
        section.child(
            div()
                .pt(px(2.))
                .text_size(px(9.5))
                .text_color(theme.muted_foreground)
                .child(hint),
        )
    }

    fn resolution_controls(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let first_frame_hint = (self.form.mode == Mode::FirstLast)
            .then_some(self.form.first_frame_size)
            .flatten();
        let resolution_header = div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(6.))
            .child(inspector_label(cx, tr!("ui.landscape_resolution")))
            .child(
                div()
                    .text_size(px(9.))
                    .text_color(theme.muted_foreground)
                    .child(tr!(
                        "ui.max_resolution",
                        @value = self.form.family.resolution_hint()
                    )),
            )
            .when_some(first_frame_hint, |row, (img_w, img_h)| {
                row.child(div().text_size(px(9.5)).text_color(theme.link).child(tr!(
                    "ui.first_frame_aspect_hint",
                    @w = img_w,
                    @h = img_h
                )))
            });
        div()
            .flex()
            .flex_col()
            .gap(px(3.))
            .w_full()
            .child(resolution_header)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .w_full()
                    .child(div().flex_1().min_w(px(108.)).child(inspector_select(
                        Select::new(&self.form.resolution_select).id("resolution-select"),
                        cx,
                    )))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .flex_shrink_0()
                            .child(div().w(px(64.)).child(inspector_input(&self.form.width)))
                            .child(
                                div()
                                    .text_size(px(10.))
                                    .text_color(theme.muted_foreground)
                                    .child("×"),
                            )
                            .child(div().w(px(64.)).child(inspector_input(&self.form.height))),
                    ),
            )
    }

    fn timing_fields(
        &self,
        mut section: Div,
        timed: bool,
        custom_duration: bool,
        cx: &Context<Self>,
    ) -> Div {
        let theme = cx.theme();
        let mut timing_fields: Vec<AnyElement> = Vec::new();
        if timed {
            timing_fields.push(
                inspector_field(
                    cx,
                    tr!("ui.duration"),
                    inspector_select(
                        Select::new(&self.form.duration_select).id("duration-select"),
                        cx,
                    ),
                )
                .into_any_element(),
            );
            if custom_duration {
                let unit = tr!("ui.seconds", @sec = "").trim().to_owned();
                timing_fields.push(
                    inspector_field(
                        cx,
                        tr!("ui.custom_seconds"),
                        inspector_input(&self.form.seconds).suffix(
                            div()
                                .text_size(px(10.))
                                .text_color(theme.muted_foreground)
                                .child(unit),
                        ),
                    )
                    .into_any_element(),
                );
            }
        } else if !matches!(self.form.mode, Mode::Image | Mode::LongClip) {
            timing_fields.push(
                inspector_field(cx, tr!("ui.frames"), inspector_input(&self.form.frames))
                    .into_any_element(),
            );
        }
        if !timing_fields.is_empty() {
            section = section.child(
                div()
                    .grid()
                    .grid_cols(2)
                    .gap(px(10.))
                    .w_full()
                    .children(timing_fields),
            );
        }
        section
    }

    fn canvas_toggle(&self, timed: bool, cx: &Context<Self>) -> Div {
        if timed {
            div().pt(px(2.)).child(btn(
                "manual-canvas",
                tr!("ui.native_grid"),
                false,
                cx,
                |u, w, cx| {
                    u.manual_canvas(w, cx);
                    cx.notify();
                },
            ))
        } else {
            div().pt(px(2.)).child(btn(
                "timed-canvas",
                tr!("ui.preset_grid"),
                false,
                cx,
                |u, w, cx| {
                    let selected = u
                        .form
                        .resolution_select
                        .read(cx)
                        .selected_value()
                        .copied()
                        .unwrap_or_else(CanvasPreset::custom);
                    let seconds = u
                        .form
                        .seconds
                        .read(cx)
                        .value()
                        .trim()
                        .parse::<u32>()
                        .ok()
                        .filter(|seconds| (5..=300).contains(seconds))
                        .unwrap_or(5);
                    if let Some(resolution) = selected.resolution {
                        u.timed_preset(seconds, resolution, w, cx);
                    } else {
                        u.timed_custom_preset(seconds, w, cx);
                    }
                    cx.notify();
                },
            ))
        }
    }
}
