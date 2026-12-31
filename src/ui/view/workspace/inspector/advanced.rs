use super::*;
use crate::model::{HunyuanBackend, LtxPipeline};
use gpui_kit::component::{Disableable, checkbox::Checkbox};

mod acceleration;
mod lora;
mod ltx;

impl Studio {
    pub(super) fn show_advanced_section(&self) -> bool {
        let show_lora = self.form.supports_lora()
            && !self.form.workflow.pih3_dwd
            && !self.form.workflow.fasth3_v2;
        let show_accel = self.form.family.supports_attention_tuning(self.form.mode);
        let show_ltx = self.form.family == ModelFamily::LtxVideo;
        let show_neg = show_video_negative_prompt(self.form.family, self.settings.hunyuan.backend);
        show_lora || show_accel || show_ltx || show_neg
    }

    pub(super) fn inspector_advanced(&self, cx: &Context<Self>) -> Div {
        let show_lora = self.form.supports_lora()
            && !self.form.workflow.pih3_dwd
            && !self.form.workflow.fasth3_v2;
        let open = self.workspace.inspector_advanced_open;
        let summary = self.advanced_summary(show_lora);
        div()
            .flex()
            .flex_col()
            .gap(px(5.))
            .px(px(12.))
            .py(px(9.))
            .child(inspector_collapsible_head(
                "inspector-advanced-toggle",
                tr!("ui.inspector_advanced"),
                summary,
                open,
                cx,
                |u, _, cx| {
                    u.workspace.inspector_advanced_open = !u.workspace.inspector_advanced_open;
                    cx.notify();
                },
            ))
            .when(open, |section| {
                section.child(self.advanced_fields(show_lora, cx))
            })
    }

    fn advanced_fields(&self, show_lora: bool, cx: &Context<Self>) -> Div {
        let mut content = div().flex().flex_col().gap(px(6.));
        if show_lora {
            content = content.child(self.inspector_lora(cx));
        } else if self.form.family == ModelFamily::H3
            && !self.form.mode.upscale()
            && self.form.mode != Mode::RefModBake
        {
            content = content.child(label(cx, tr!("ui.lora_unsupported")));
        }
        if self.form.family.supports_attention_tuning(self.form.mode) {
            content = content.child(self.inspector_acceleration(cx));
        }
        if self.form.family == ModelFamily::LtxVideo {
            content = content.child(self.inspector_ltx(cx));
        }
        if show_video_negative_prompt(self.form.family, self.settings.hunyuan.backend) {
            content = content.child(inspector_field(
                cx,
                tr!("ui.ltx_negative_prompt"),
                inspector_input(&self.form.ltx_negative),
            ));
        }
        content
    }

    fn advanced_summary(&self, show_lora: bool) -> String {
        let mut active_tags: Vec<&str> = Vec::new();
        if self.form.workflow.pih3_dwd {
            active_tags.push("pi-H3 DWD");
        }
        if show_lora && self.form.lora_enabled && self.form.lora.is_some() {
            active_tags.push("LoRA");
        }
        self.push_h3_accel_tags(&mut active_tags);
        if !active_tags.is_empty() {
            return active_tags.join(" · ");
        }
        match self.form.family {
            ModelFamily::LtxVideo => ltx_pipeline_label(self.form.workflow.ltx_pipeline).to_owned(),
            ModelFamily::Wan22 | ModelFamily::HunyuanVideo15 => {
                tr!("ui.ltx_negative_prompt").to_owned()
            }
            ModelFamily::H3 => tr!("ui.inspector_advanced_h3_meta").to_owned(),
        }
    }

    fn push_h3_accel_tags(&self, tags: &mut Vec<&'static str>) {
        let workflow = &self.form.workflow;
        let (family, mode) = (self.form.family, self.form.mode);
        if !family.supports_attention_tuning(mode) {
            return;
        }
        if !self.form.fast && !workflow.fasth3_v2 {
            match workflow.attention {
                crate::model::AttentionMode::Sol => tags.push("Sol"),
                crate::model::AttentionMode::Veda => tags.push("Veda"),
                crate::model::AttentionMode::Auto => {}
            }
        }
        tags.extend(workflow.attention_int8.then_some("INT8"));
        let renoise = !workflow.pih3_dwd
            && !workflow.fasth3_v2
            && family.supports_renoise(mode)
            && workflow.sampler == crate::model::SamplerMode::Renoise;
        tags.extend(renoise.then_some("Renoise"));
        let draft = !self.form.fast
            && !workflow.pih3_dwd
            && !workflow.fasth3_v2
            && family.supports_draft_steps(mode)
            && workflow.draft_steps > 0;
        tags.extend(draft.then_some(tr!("ui.draft_short")));
    }
}

fn ltx_pipeline_label(pipeline: LtxPipeline) -> &'static str {
    match pipeline {
        LtxPipeline::OneStage => tr!("ui.ltx_pipeline_one_stage"),
        LtxPipeline::TwoStage => tr!("ui.ltx_pipeline_two_stage"),
        LtxPipeline::TwoStagesHq => tr!("ui.ltx_pipeline_two_stages_hq"),
        LtxPipeline::Distilled => tr!("ui.ltx_pipeline_distilled"),
    }
}

fn show_video_negative_prompt(family: ModelFamily, backend: HunyuanBackend) -> bool {
    // LTX owns its pipeline-specific input in inspector_ltx.
    family != ModelFamily::LtxVideo && family.supports_negative_prompt(Default::default(), backend)
}

fn advanced_checkbox(
    id: &'static str,
    label: &'static str,
    checked: bool,
    cx: &Context<Studio>,
    on_change: impl Fn(&mut Studio, bool, &mut Context<Studio>) + 'static,
) -> Div {
    let theme = cx.theme();
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(8.))
        .child(
            div()
                .text_size(px(10.5))
                .text_color(theme.foreground)
                .child(label),
        )
        .child(
            Checkbox::new(id)
                .checked(checked)
                .accessibility_label(label)
                .on_click(cx.listener(move |u, value: &bool, _, cx| {
                    on_change(u, *value, cx);
                    cx.notify();
                })),
        )
}

fn advanced_checkbox_disabled(
    id: &'static str,
    label: &'static str,
    reason: &'static str,
    cx: &Context<Studio>,
) -> Div {
    let theme = cx.theme();
    div()
        .flex()
        .flex_col()
        .gap(px(2.))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .opacity(0.55)
                .child(
                    div()
                        .text_size(px(10.5))
                        .text_color(theme.muted_foreground)
                        .child(label),
                )
                .child(
                    Checkbox::new(id)
                        .checked(false)
                        .disabled(true)
                        .accessibility_label(label),
                ),
        )
        .child(inline_hint(cx, reason))
}

#[cfg(test)]
mod tests {
    use super::{HunyuanBackend, ModelFamily, show_video_negative_prompt};

    #[test]
    fn video_negative_prompt_tracks_hunyuan_backend() {
        use HunyuanBackend::{OfficialMlx, PocketAiQ8};
        assert!(show_video_negative_prompt(
            ModelFamily::HunyuanVideo15,
            OfficialMlx
        ));
        assert!(!show_video_negative_prompt(
            ModelFamily::HunyuanVideo15,
            PocketAiQ8
        ));
        for backend in [OfficialMlx, PocketAiQ8] {
            assert!(show_video_negative_prompt(ModelFamily::Wan22, backend));
            assert!(!show_video_negative_prompt(ModelFamily::H3, backend));
            assert!(!show_video_negative_prompt(ModelFamily::LtxVideo, backend));
        }
    }
}
