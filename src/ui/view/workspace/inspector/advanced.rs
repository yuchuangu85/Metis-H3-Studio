use super::*;
use crate::model::HunyuanBackend;
use gpui_kit::component::checkbox::Checkbox;

mod acceleration;
mod lora;
mod ltx;

impl Studio {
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
        } else {
            content = content.child(label(cx, tr!("ui.lora_unsupported")));
        }
        let v2_active = self.form.workflow.fasth3_v2;
        if self.form.family.supports_attention_tuning(self.form.mode) && !v2_active {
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
        let dwd_active = self.form.workflow.pih3_dwd;
        let mut active_tags: Vec<&str> = Vec::new();
        if dwd_active {
            active_tags.push("pi-H3 DWD");
        }
        if show_lora && self.form.lora_enabled && self.form.lora.is_some() {
            active_tags.push("LoRA");
        }
        if self.form.family.supports_attention_tuning(self.form.mode) {
            if !self.form.fast {
                match self.form.workflow.attention {
                    crate::model::AttentionMode::Sol => active_tags.push("Sol"),
                    crate::model::AttentionMode::Veda => active_tags.push("Veda"),
                    crate::model::AttentionMode::Auto => {}
                }
            }
            if self.form.workflow.attention_int8 {
                active_tags.push("INT8");
            }
            if self.form.family.supports_renoise(self.form.mode)
                && self.form.workflow.sampler == crate::model::SamplerMode::Renoise
            {
                active_tags.push("Renoise");
            }
            if !self.form.fast
                && self.form.family.supports_draft_steps(self.form.mode)
                && self.form.workflow.draft_steps > 0
            {
                active_tags.push(tr!("ui.draft_short"));
            }
        }
        if active_tags.is_empty() {
            tr!("ui.inspector_advanced_meta").to_owned()
        } else {
            active_tags.join(" · ")
        }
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
