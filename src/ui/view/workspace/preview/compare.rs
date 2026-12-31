use super::*;

impl Studio {
    pub(super) fn compare_preview(
        &self,
        source: &Path,
        output: &Path,
        cx: &Context<Self>,
    ) -> Option<Div> {
        let input = if crate::tools::is_image_path(source) {
            ImageSource::from(source)
        } else {
            let (key, frame) = self.preview.compare_frame.as_ref()?;
            if key != source {
                return None;
            }
            ImageSource::from(frame.read(cx).clone()?)
        };
        let compare_box = match self.preview.compare {
            CompareMode::SideBySide => div()
                .size_full()
                .flex()
                .gap(px(8.))
                .child(compare_image(input, tr!("compare.source"), cx))
                .child(compare_image(output, tr!("compare.result"), cx)),
            CompareMode::Split => self.split_comparison(input, output, cx),
            CompareMode::Off => return None,
        };
        if self.preview.compare != CompareMode::Split {
            return Some(compare_box);
        }
        let observed_width = self.preview.compare_width.clone();
        Some(compare_box.on_prepaint(move |bounds, window, _| {
            let measured = f32::from(bounds.size.width);
            if measured > 0.0 && (observed_width.get() - measured).abs() > 0.5 {
                observed_width.set(measured);
                // refresh() is ignored during prepaint. Rebuild this view once
                // with the measured width, even while the movie is covered.
                window.request_animation_frame();
            }
        }))
    }

    fn split_comparison(&self, src: ImageSource, out: &Path, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let ratio = self.preview.split_ratio.clamp(0.05, 0.95);
        let compare_width = &self.preview.compare_width;
        let fallback_width = self.preview.image_width.get();
        let panel_width = if compare_width.get() > 0.0 {
            compare_width.get()
        } else {
            fallback_width.max(1.0)
        };
        div()
            .relative()
            .size_full()
            .overflow_hidden()
            .child(img(src).size_full().object_fit(ObjectFit::Contain))
            .child(
                div()
                    .absolute()
                    .left_0()
                    .top_0()
                    .bottom_0()
                    .w(relative(ratio))
                    .overflow_hidden()
                    .border_r_2()
                    .border_color(theme.link)
                    .child(
                        div()
                            .absolute()
                            .left_0()
                            .top_0()
                            .h_full()
                            .w(px(panel_width))
                            .child(
                                img(out.to_path_buf())
                                    .size_full()
                                    .object_fit(ObjectFit::Contain),
                            ),
                    ),
            )
            .child(compare_label(tr!("compare.result"), cx).left(px(8.)))
            .child(compare_label(tr!("compare.source"), cx).right(px(8.)))
    }

    pub(super) fn compare_controls(&self, source: &Path, cx: &Context<Self>) -> Div {
        let side_source = source.to_path_buf();
        let split_source = source.to_path_buf();
        row()
            .items_center()
            .gap(px(4.))
            .child(btn(
                "compare-off",
                tr!("compare.off"),
                self.preview.compare == CompareMode::Off,
                cx,
                |u, _, cx| {
                    u.preview.compare = CompareMode::Off;
                    u.preview.compare_frame = None;
                    cx.notify();
                },
            ))
            .child(btn(
                "compare-side",
                tr!("compare.side_by_side"),
                self.preview.compare == CompareMode::SideBySide,
                cx,
                move |u, _, cx| {
                    u.set_compare_mode(CompareMode::SideBySide, side_source.clone(), cx);
                },
            ))
            .child(btn(
                "compare-split",
                tr!("compare.split"),
                self.preview.compare == CompareMode::Split,
                cx,
                move |u, _, cx| {
                    u.set_compare_mode(CompareMode::Split, split_source.clone(), cx);
                },
            ))
            .when(self.preview.compare == CompareMode::Split, |r| {
                let mut r = r;
                for (pct, label) in [(0.25f32, "25%"), (0.5, "50%"), (0.75, "75%")] {
                    r = r.child(btn(
                        format!("split-{label}"),
                        label,
                        (self.preview.split_ratio - pct).abs() < 0.05,
                        cx,
                        move |u, _, cx| {
                            u.preview.split_ratio = pct;
                            cx.notify();
                        },
                    ));
                }
                r
            })
    }
}

fn compare_image(file: impl Into<ImageSource>, label: &'static str, cx: &Context<Studio>) -> Div {
    div()
        .relative()
        .flex_1()
        .min_w_0()
        .h_full()
        .child(img(file).size_full().object_fit(ObjectFit::Contain))
        .child(compare_label(label, cx).left(px(8.)))
}

fn compare_label(label: &'static str, cx: &Context<Studio>) -> Div {
    let theme = cx.theme();
    div()
        .absolute()
        .top(px(8.))
        .px(px(6.))
        .py(px(2.))
        .rounded(px(3.))
        .bg(theme.background.opacity(0.78))
        .text_size(px(10.))
        .child(label)
}
