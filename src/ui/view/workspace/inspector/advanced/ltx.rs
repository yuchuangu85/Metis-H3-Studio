use super::*;

impl Studio {
    pub(super) fn inspector_ltx(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let pipeline = self.form.workflow.ltx_pipeline;
        let low_ram = self.form.workflow.ltx_low_ram;
        let refine_audio = self.form.workflow.ltx_refine_audio;
        let mut ltx = div().flex().flex_col().gap(px(5.)).pt(px(4.));
        ltx = ltx.child(
            div()
                .text_size(px(10.5))
                .text_color(theme.foreground)
                .child(tr!("ui.ltx_pipeline")),
        );
        let mut choices = div().flex().flex_wrap().gap(px(4.));
        for (option, label) in [
            (
                crate::model::LtxPipeline::OneStage,
                "ui.ltx_pipeline_one_stage",
            ),
            (
                crate::model::LtxPipeline::TwoStage,
                "ui.ltx_pipeline_two_stage",
            ),
            (
                crate::model::LtxPipeline::TwoStagesHq,
                "ui.ltx_pipeline_two_stages_hq",
            ),
            (
                crate::model::LtxPipeline::Distilled,
                "ui.ltx_pipeline_distilled",
            ),
        ] {
            choices = choices.child(btn(
                format!("ltx-pipeline-{label}"),
                tr!(label),
                pipeline == option,
                cx,
                move |u, w, cx| {
                    u.form.workflow.ltx_pipeline = option;
                    if option != crate::model::LtxPipeline::TwoStage {
                        u.form.workflow.ltx_refine_audio = false;
                    }
                    let steps = match option {
                        crate::model::LtxPipeline::OneStage
                        | crate::model::LtxPipeline::TwoStage => crate::ltx::DEFAULT_STEPS,
                        crate::model::LtxPipeline::TwoStagesHq => 15,
                        crate::model::LtxPipeline::Distilled => 8,
                    };
                    u.form.steps = field(steps, w, cx);
                    cx.notify();
                },
            ));
        }
        ltx = ltx.child(choices).child(
            div()
                .text_size(px(9.))
                .text_color(theme.muted_foreground)
                .child(tr!("ui.ltx_pipeline_help")),
        );
        ltx = ltx.child(advanced_checkbox(
            "ltx-low-ram",
            tr!("ui.ltx_low_ram"),
            low_ram,
            cx,
            |u, checked, _| {
                u.form.workflow.ltx_low_ram = checked;
            },
        ));
        if pipeline == crate::model::LtxPipeline::TwoStage {
            ltx = ltx.child(advanced_checkbox(
                "ltx-refine-audio",
                tr!("ui.ltx_refine_audio"),
                refine_audio,
                cx,
                |u, checked, _| {
                    u.form.workflow.ltx_refine_audio = checked;
                },
            ));
        }
        if pipeline != crate::model::LtxPipeline::Distilled {
            ltx = ltx.child(inspector_field(
                cx,
                tr!("ui.negative_prompt"),
                inspector_input(&self.form.ltx_negative),
            ));
        }
        ltx
    }
}
