use super::*;
use crate::ui::state::CompareMode;

mod compare;
mod generation;
mod image;
mod mask;
mod playback;

fn slider_fraction(bounds: Option<Bounds<Pixels>>, x: Pixels) -> Option<f32> {
    let bounds = bounds?;
    let width = f32::from(bounds.size.width);
    (width > 0.).then(|| (f32::from(x - bounds.origin.x) / width).clamp(0., 1.))
}

impl Studio {
    pub(in crate::ui) fn mask_editor_visible(&self) -> bool {
        self.mask_editor.active
            && self.form.mode == Mode::Repaint
            && self.mask_editor.source_key.as_deref() == self.form.workflow.source.as_deref()
            && self.mask_editor.canvas.is_some()
    }

    pub(super) fn viewer_panel(&self, width: f32, cx: &Context<Self>) -> Div {
        if self.mask_editor_visible() {
            return self.mask_editor_panel(cx);
        }
        let live = if self.preview.path.is_some() {
            &self.panels.playback
        } else if self
            .preview_job()
            .is_some_and(|job| job.status == Status::Running)
        {
            &self.panels.generation
        } else {
            return self.viewer_content(width, cx);
        };
        div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .child(panels::cached(
                live,
                width,
                StyleRefinement::default().size_full(),
                cx,
            ))
    }

    pub(super) fn viewer_content(&self, width: f32, cx: &Context<Self>) -> Div {
        let job = self.preview_job();
        let video_current = job
            .and_then(video_output)
            .is_some_and(|path| self.preview.path.as_ref() == Some(path));
        let still_image = job
            .and_then(|job| still_image_output(job).filter(|_| self.jobs.snapshot.has_output(job)));
        let comparison = job
            .filter(|job| job.status == Status::Done && job.output.is_some())
            .and_then(|job| {
                let source = self.jobs.snapshot.comparison_source(job)?;
                let output = still_image
                    .clone()
                    .or_else(|| self.jobs.snapshot.poster(job))?;
                Some((source, output))
            });
        let head = self.viewer_header(job, comparison.as_ref().map(|(source, _)| *source), cx);
        let mut stage = div()
            .flex_1()
            .min_h_0()
            .flex()
            .items_center()
            .justify_center()
            .px(px(14.))
            .py(px(10.))
            .bg(viewer_bg(cx));
        if let Some(job) = job {
            let compared =
                comparison.and_then(|(source, output)| self.compare_preview(source, &output, cx));
            if video_current {
                self.preview.set_covered(compared.is_some());
                // Schedule only after the actual visual is known, including the
                // first frame back from a mask or a resolved comparison.
                if self.preview.needs_frame() {
                    stage = stage.on_prepaint(|_, window, _| window.request_animation_frame());
                }
            }
            let visual = compared.unwrap_or_else(|| {
                self.viewer_visual(job, video_current, still_image.as_deref(), width, cx)
            });
            // Scope path-backed originals, stills and posters to this job. GPUI
            // drops the previous element cache (and its atlas images) on switch.
            stage = stage.child(
                image_cache(retain_all(("viewer-images", hash(&job.id))))
                    .size_full()
                    .child(visual),
            );
        } else {
            stage = stage.child(self.empty_preview(IconName::ImageOff, cx));
        }
        let mut viewer = div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(head)
            .child(stage);
        if video_current {
            viewer = viewer.child(self.viewer_controls(cx));
        } else if let Some(file) = still_image {
            viewer = viewer.child(self.image_viewer_controls(&file, cx));
        }
        viewer
    }

    fn viewer_visual(
        &self,
        job: &Job,
        video_current: bool,
        still_image: Option<&Path>,
        width: f32,
        cx: &Context<Self>,
    ) -> Div {
        let visual = div()
            .relative()
            .size_full()
            .flex()
            .items_center()
            .justify_center();
        if video_current && let Some(frame) = self.preview.frame.clone() {
            visual.child(surface(frame).size_full().object_fit(ObjectFit::Contain))
        } else if let Some(file) = still_image {
            self.image_viewport(visual, file, cx)
        } else if job.status == Status::Running {
            visual.child(self.generating_preview(job, width, cx))
        } else if let Some(file) = self.jobs.snapshot.poster(job) {
            visual.child(img(file).size_full().object_fit(ObjectFit::Contain))
        } else {
            visual.child(self.empty_preview(mode_icon(job.request.mode), cx))
        }
    }

    fn empty_preview(&self, icon: IconName, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(7.))
            .child(glyph(icon, 28., theme.muted_foreground))
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(theme.muted_foreground)
                    .child(tr!("ui.viewer_empty")),
            )
    }

    fn viewer_header(&self, job: Option<&Job>, source: Option<&Path>, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let meta = job
            .map(|job| self.viewer_meta(job))
            .unwrap_or_else(|| tr!("ui.no_preview").to_owned());

        let mut head = row()
            .h(px(30.))
            .items_stretch()
            .bg(header_bg(cx))
            .border_b_1()
            .border_color(theme.border)
            .pr(px(6.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .px(px(11.))
                    .border_b_2()
                    .border_color(theme.link)
                    .child(
                        div()
                            .text_size(px(11.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(tr!("ui.preview")),
                    ),
            )
            .child(div().flex_1())
            .when_some(source, |head, source| {
                head.child(self.compare_controls(source, cx))
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(7.))
                    .text_size(px(10.5))
                    .text_color(theme.muted_foreground)
                    .child(meta),
            );
        if let Some(job) = job.filter(|job| job.request.mode != Mode::RefModBake)
            && let Some(output) = job.output.clone()
        {
            let image = backend::image_output(&job.request);
            head = head.child(icon_button(
                "viewer-open",
                IconName::ExternalLink,
                false,
                if image {
                    tr!("ui.view_image")
                } else {
                    tr!("ui.open_in_player")
                },
                cx,
                move |u, _, _, cx| u.open(&output, image, cx),
            ));
        }
        head
    }

    fn viewer_meta(&self, job: &Job) -> String {
        let request = &job.request;
        if request.mode.upscale() || request.mode == Mode::RefModBake {
            return Self::job_specs(job);
        }
        let aspect = aspect_ratio_label(request.width, request.height);
        let dimensions = format!("{} × {}", request.width, request.height);
        if backend::image_output(request) {
            format!("{dimensions} · {aspect}")
        } else {
            let fps = if self.preview.player.is_some() {
                self.preview.fps
            } else {
                24.0
            };
            format!("{dimensions} · {aspect} · {:.0} fps", fps.max(1.0))
        }
    }

    fn toggle_preview_maximized(&mut self, cx: &mut Context<Self>) {
        let still_image = self
            .preview_job()
            .and_then(still_image_output)
            .is_some_and(|path| path.is_file());
        if self.preview.path.is_none() && !still_image {
            return;
        }
        self.preview.maximized = !self.preview.maximized;
        cx.notify();
    }

    fn viewer_maximize_button(&self, cx: &Context<Self>) -> impl IntoElement {
        transport_icon_button(
            "viewer-maximize",
            if self.preview.maximized {
                IconName::Minimize
            } else {
                IconName::Maximize
            },
            self.preview.maximized,
            if self.preview.maximized {
                tr!("ui.restore_preview")
            } else {
                tr!("ui.maximize_preview")
            },
            cx,
            |u, _, _, cx| u.toggle_preview_maximized(cx),
        )
    }

    fn preview_job(&self) -> Option<&Job> {
        self.jobs
            .snapshot
            .preview(self.jobs.selected_job.as_deref())
    }
}

#[cfg(test)]
mod tests {
    use super::{Bounds, px, slider_fraction};

    #[test]
    fn preview_sliders_require_layout_and_clamp_to_track() {
        let mut bounds = Bounds::default();
        bounds.origin.x = px(30.);
        assert_eq!(slider_fraction(None, px(40.)), None);
        assert_eq!(slider_fraction(Some(bounds), px(40.)), None);
        bounds.size.width = px(100.);
        assert_eq!(slider_fraction(Some(bounds), px(10.)), Some(0.));
        assert_eq!(slider_fraction(Some(bounds), px(55.)), Some(0.25));
        assert_eq!(slider_fraction(Some(bounds), px(140.)), Some(1.));
    }
}
