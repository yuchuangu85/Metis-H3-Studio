use super::*;

impl Studio {
    pub(super) fn setup_wan_page(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let engine_ready = self.models.snapshot.view.wan_engine;
        let engine_color = if engine_ready {
            theme.success
        } else {
            theme.warning
        };
        let model_ready = self.models.snapshot.view.wan_ready;
        let model_color = if model_ready {
            theme.success
        } else {
            theme.warning
        };
        let mut page = div()
            .flex()
            .flex_col()
            .gap(px(18.))
            .child(
                row()
                    .items_center()
                    .gap(px(14.))
                    .child(
                        settings_header(
                            cx,
                            IconName::Clapperboard,
                            tr!("family.wan22"),
                            tr!("wan.page_help"),
                        )
                        .flex_1(),
                    )
                    .child(self.status_pill(
                        engine_ready && model_ready,
                        if engine_ready && model_ready {
                            tr!("studio.local")
                        } else {
                            tr!("ui.check_models")
                        },
                        cx,
                    )),
            )
            .child(
                div()
                    .flex()
                    .gap(px(12.))
                    .child(settings_summary_card(
                        cx,
                        IconName::Cpu,
                        tr!("wan.engine_label"),
                        if engine_ready {
                            tr!("settings.engine_ready")
                        } else {
                            tr!("settings.engine_missing")
                        },
                        engine_color,
                        shown(Some(&self.settings.wan.engine)),
                    ))
                    .child(settings_summary_card(
                        cx,
                        IconName::HardDrive,
                        tr!("wan.model_label"),
                        if model_ready {
                            tr!("settings.engine_ready")
                        } else {
                            tr!("ui.missing")
                        },
                        model_color,
                        shown(Some(&self.settings.wan.model)),
                    )),
            )
            .child(
                div()
                    .text_size(px(10.))
                    .text_color(theme.muted_foreground)
                    .child(tr!("wan.hint")),
            );
        if let Some((model, count)) = &self.models.snapshot.view.wan {
            page = page.child(self.external_model_panel(ModelFamily::Wan22, model, *count, cx));
        }
        page
    }
}
