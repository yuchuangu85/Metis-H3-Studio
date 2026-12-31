use super::*;
use progress::{GenerationProgress, GenerationStage};

mod compact;
mod progress;
mod wide;

struct Reactor<'a> {
    request: &'a Request,
    progress: GenerationProgress<'a>,
    duration: String,
    is_image: bool,
    lora_active: bool,
    mono: SharedString,
    bg_top: Hsla,
    bg_bottom: Hsla,
    neon: Hsla,
    ice: Hsla,
    muted: Hsla,
    dim: Hsla,
    gold: Hsla,
}

impl Studio {
    pub(super) fn generating_preview(&self, job: &Job, width: f32, cx: &Context<Self>) -> Div {
        #[cfg(test)]
        self.renders
            .generation
            .set(self.renders.generation.get() + 1);
        let theme = cx.theme();
        let request = &job.request;
        let is_image = backend::image_output(request);
        let duration = if let Some(seconds) = request.advanced.duration_seconds {
            format!("{seconds} S")
        } else if is_image {
            tr!("ui.still").to_owned()
        } else {
            tr!("ui.frames_unit", @n = request.frames)
        };
        let reactor = Reactor {
            request,
            progress: GenerationProgress::parse(&job.message, request.steps),
            duration,
            is_image,
            lora_active: request.lora_enabled && request.lora.is_some(),
            mono: theme.mono_font_family.clone(),
            bg_top: rgb(0x03110e).into(),
            bg_bottom: rgb(0x05231c).into(),
            neon: rgb(0x5cffe1).into(),
            ice: rgb(0xd9fff8).into(),
            muted: rgb(0x5b968b).into(),
            dim: rgb(0x24544b).into(),
            gold: rgb(0xf1b966).into(),
        };
        if width < 1140. {
            div().size_full().child(reactor.compact(width))
        } else {
            reactor.wide()
        }
    }
}

impl Reactor<'_> {
    fn params(&self, compact: bool) -> Div {
        let chip = |text: String| {
            div()
                .px(px(if compact { 4. } else { 5. }))
                .py(px(if compact { 1. } else { 1.5 }))
                .border_1()
                .border_color(self.neon.opacity(0.16))
                .rounded(px(2.))
                .bg(self.neon.opacity(0.035))
                .font_family(self.mono.clone())
                .text_size(px(if compact { 8. } else { 8.5 }))
                .text_color(self.ice.opacity(0.78))
                .child(text)
        };
        let mut params_row = div()
            .flex()
            .items_center()
            .when(compact, |row| row.w_full().flex_wrap())
            .gap(px(if compact { 3. } else { 4. }));
        params_row = params_row.child(
            div()
                .font_family(self.mono.clone())
                .text_size(px(if compact { 8. } else { 8.5 }))
                .text_color(self.muted)
                .child(tr!("reactor.params_title")),
        );
        for value in [
            format!("{} × {}", self.request.width, self.request.height),
            "24 FPS".to_owned(),
            self.duration.clone(),
            tr!("ui.job_steps", self.request.steps),
            format!("SEED {}", self.request.seed),
            self.request.family.mode_label(self.request.mode).to_owned(),
        ] {
            params_row = params_row.child(chip(value));
        }
        if compact {
            params_row =
                params_row.child(chip(if self.is_image { "PNG" } else { "MP4" }.to_owned()));
        }
        if self.lora_active {
            params_row = params_row.child(chip(tr!("ui.lora_enabled").to_owned()));
        }
        params_row
    }

    fn process(&self, compact: bool) -> Div {
        let stage = self.progress.stage;
        let mut process = div()
            .flex()
            .when(compact, |row| row.flex_wrap())
            .items_center()
            .gap(px(if compact { 3. } else { 4. }));
        for item in GenerationStage::ALL {
            let current = item == stage;
            process = process.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(3.))
                    .child(div().size(px(5.)).rounded_full().bg(if item <= stage {
                        self.neon
                    } else {
                        self.neon.opacity(0.18)
                    }))
                    .child(
                        div()
                            .text_size(px(if compact { 8.3 } else { 8.8 }))
                            .font_weight(if current {
                                FontWeight::SEMIBOLD
                            } else {
                                FontWeight::NORMAL
                            })
                            .text_color(if current {
                                self.ice
                            } else if item < stage {
                                self.muted
                            } else {
                                self.dim
                            })
                            .child(item.label()),
                    ),
            );
            if item != GenerationStage::Packaging {
                process = process.child(
                    div()
                        .font_family(self.mono.clone())
                        .text_size(px(if compact { 10. } else { 11. }))
                        .text_color(self.dim)
                        .child("›"),
                );
            }
        }
        process
    }
}
