use super::*;

fn settings_nav_item(
    id: &'static str,
    icon: IconName,
    label: &'static str,
    active: bool,
    cx: &Context<Studio>,
    f: impl Fn(&mut Studio, &ClickEvent, &mut Window, &mut Context<Studio>) + 'static,
) -> impl IntoElement {
    let theme = cx.theme();
    let color = if active {
        theme.link
    } else {
        theme.muted_foreground
    };
    div()
        .id(id)
        .h(px(36.))
        .px(px(10.))
        .rounded(px(6.))
        .flex()
        .items_center()
        .gap(px(9.))
        .cursor_pointer()
        .text_size(px(11.5))
        .text_color(color)
        .font_weight(if active {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::NORMAL
        })
        .when(active, |p| p.bg(theme.link.opacity(0.12)))
        .when(!active, |p| {
            p.hover(move |s| s.bg(theme.button_secondary_hover))
        })
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(cx.listener(move |u, event, w, cx| f(u, event, w, cx)))
        .child(glyph(icon, 14., color))
        .child(div().flex_1().min_w_0().truncate().child(label))
}

impl Studio {
    pub(in crate::ui::view) fn settings_view(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let on_setup = self.workspace.page == Page::Setup;
        let scroll_id = match self.workspace.page {
            Page::Setup => match self.workspace.setup_section {
                SetupSection::Paths => "settings-scroll-paths",
                SetupSection::MiniMaxH3 => "settings-scroll-h3",
                SetupSection::LtxVideo => "settings-scroll-ltx",
                SetupSection::Wan22 => "settings-scroll-wan",
                SetupSection::HunyuanVideo => "settings-scroll-hunyuan",
                SetupSection::Upscale => "settings-scroll-upscale",
            },
            Page::Preferences => match self.workspace.settings_section {
                SettingsSection::General => "settings-scroll-general",
                SettingsSection::About => "settings-scroll-about",
            },
            _ => "settings-scroll",
        };
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .child(self.settings_sidebar(cx))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .bg(theme.background)
                    .when(on_setup && self.models.snapshot.view.loaded, |p| {
                        p.child(self.setup_tabs(cx))
                    })
                    .child(
                        div()
                            .id(scroll_id)
                            .flex_1()
                            .min_w_0()
                            .min_h_0()
                            .overflow_y_scroll()
                            .child(
                                div().w_full().flex().justify_center().child(
                                    div()
                                        .w_full()
                                        .max_w(px(1080.))
                                        .px(px(28.))
                                        .py(px(22.))
                                        .child(self.settings_content(cx)),
                                ),
                            ),
                    ),
            )
    }

    fn settings_content(&self, cx: &Context<Self>) -> Div {
        if self.workspace.page == Page::Setup {
            if !self.models.snapshot.view.loaded {
                return div().text_color(cx.theme().muted_foreground).child("…");
            }
            return self.setup(cx);
        }
        match self.workspace.settings_section {
            SettingsSection::General => self.general_settings(cx),
            SettingsSection::About => self.about_settings(cx),
        }
    }

    fn settings_sidebar(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let on_setup = self.workspace.page == Page::Setup;
        let snapshot = &self.models.snapshot.view;
        let family = if on_setup {
            match self.workspace.setup_section {
                SetupSection::LtxVideo => ModelFamily::LtxVideo,
                SetupSection::Wan22 => ModelFamily::Wan22,
                SetupSection::HunyuanVideo => ModelFamily::HunyuanVideo15,
                _ => ModelFamily::H3,
            }
        } else {
            self.settings.family
        };
        let (engine_path, engine_ready) = match family {
            ModelFamily::LtxVideo => (self.settings.ltx.engine.clone(), snapshot.ltx_engine),
            ModelFamily::Wan22 => (self.settings.wan.engine.clone(), snapshot.wan_engine),
            ModelFamily::HunyuanVideo15 => (
                crate::hunyuan::active_engine(&self.settings),
                snapshot.hunyuan_engine,
            ),
            ModelFamily::H3 => (self.settings.engine.clone(), snapshot.h3_engine),
        };
        let engine_color = if !snapshot.loaded {
            theme.muted_foreground
        } else if engine_ready {
            theme.success
        } else {
            theme.warning
        };
        let engine_status = if !snapshot.loaded {
            "…"
        } else if engine_ready {
            tr!("settings.engine_ready")
        } else {
            tr!("settings.engine_missing")
        };
        let general_active = self.workspace.page == Page::Preferences
            && self.workspace.settings_section == SettingsSection::General;
        let about_active = self.workspace.page == Page::Preferences
            && self.workspace.settings_section == SettingsSection::About;
        div()
            .w(px(208.))
            .h_full()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .bg(theme.sidebar)
            .border_r_1()
            .border_color(theme.sidebar_border)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .px(px(14.))
                    .pt(px(18.))
                    .pb(px(14.))
                    .child(
                        div()
                            .size(px(30.))
                            .rounded(px(7.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .bg(theme.link.opacity(0.12))
                            .child(glyph(IconName::Settings, 15., theme.link)),
                    )
                    .child(
                        div()
                            .text_size(px(14.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.foreground)
                            .child(tr!("ui.settings")),
                    ),
            )
            .child(
                div()
                    .px(px(8.))
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(settings_nav_item(
                        "settings-general",
                        IconName::Settings,
                        tr!("ui.general"),
                        general_active,
                        cx,
                        |u, _, _, cx| {
                            u.workspace.settings_section = SettingsSection::General;
                            u.open_aux(Page::Preferences, cx);
                        },
                    ))
                    .child(settings_nav_item(
                        "settings-engine",
                        IconName::Cpu,
                        tr!("ui.engine_models"),
                        on_setup,
                        cx,
                        |u, _, _, cx| u.open_aux(Page::Setup, cx),
                    ))
                    .child(settings_nav_item(
                        "settings-about",
                        IconName::Info,
                        tr!("ui.about"),
                        about_active,
                        cx,
                        |u, _, _, cx| {
                            u.workspace.settings_section = SettingsSection::About;
                            u.open_aux(Page::Preferences, cx);
                        },
                    )),
            )
            .child(div().flex_1())
            .child(
                div()
                    .m(px(10.))
                    .p(px(11.))
                    .rounded(px(7.))
                    .border_1()
                    .border_color(theme.sidebar_border)
                    .bg(theme.group_box)
                    .flex()
                    .flex_col()
                    .gap(px(5.))
                    .child(
                        row()
                            .gap(px(6.))
                            .child(div().size(px(6.)).rounded_full().bg(engine_color))
                            .child(
                                div()
                                    .text_size(px(10.5))
                                    .text_color(theme.foreground)
                                    .truncate()
                                    .child(engine_status),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(9.5))
                            .text_color(theme.muted_foreground)
                            .truncate()
                            .child(shown(Some(&engine_path))),
                    ),
            )
    }
}
