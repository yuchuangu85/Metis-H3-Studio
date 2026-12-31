use super::*;

fn language_option(
    id: &'static str,
    name: &'static str,
    selected: bool,
    cx: &Context<Studio>,
) -> impl IntoElement {
    let theme = cx.theme();
    let accent = if selected {
        theme.link
    } else {
        theme.muted_foreground
    };
    div()
        .id(format!("locale-{id}"))
        .h(px(42.))
        .px(px(11.))
        .rounded(px(6.))
        .flex()
        .items_center()
        .gap(px(9.))
        .cursor_pointer()
        .border_1()
        .border_color(if selected {
            theme.link.opacity(0.55)
        } else {
            theme.border
        })
        .bg(if selected {
            theme.link.opacity(0.10)
        } else {
            theme.background
        })
        .hover(|s| s.border_color(theme.link))
        .on_click(cx.listener(move |u, _, w, cx| u.set_language(id, w, cx)))
        .child(glyph(IconName::Languages, 14., accent))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(11.5))
                .font_weight(if selected {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::NORMAL
                })
                .child(name),
        )
        .child(
            div()
                .text_size(px(9.5))
                .text_color(theme.muted_foreground)
                .child(id),
        )
        .when(selected, |p| {
            p.child(glyph(IconName::Check, 13., theme.link))
        })
}

impl Studio {
    pub(super) fn general_settings(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let modes = [
            (Appearance::Dark, tr!("ui.dark")),
            (Appearance::Light, tr!("ui.light")),
            (Appearance::System, tr!("ui.system_appearance")),
        ]
        .into_iter()
        .map(|(mode, name)| appearance_option(mode, name, self.workspace.appearance == mode, cx));
        let mut languages = div().grid().grid_cols(2).gap(px(8.));
        for (id, name) in crate::i18n::available() {
            languages =
                languages.child(language_option(id, name, crate::i18n::current() == id, cx));
        }
        let description = format!("{} {}", tr!("ui.appearance_help"), tr!("locale.help"));
        div()
            .flex()
            .flex_col()
            .gap(px(18.))
            .child(settings_header(
                cx,
                IconName::Settings,
                tr!("ui.general"),
                description,
            ))
            .child(
                settings_panel(cx).child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(10.))
                        .p(px(14.))
                        .child(
                            row()
                                .gap(px(6.))
                                .child(glyph(IconName::Palette, 13., theme.link))
                                .child(
                                    div()
                                        .text_size(px(12.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(tr!("ui.appearance")),
                                ),
                        )
                        .child(div().grid().grid_cols(3).gap(px(12.)).children(modes))
                        .child(div().h(px(1.)).w_full().bg(theme.border))
                        .child(
                            row()
                                .gap(px(6.))
                                .child(glyph(IconName::Languages, 13., theme.link))
                                .child(
                                    div()
                                        .text_size(px(12.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(tr!("locale.settings")),
                                ),
                        )
                        .child(languages),
                ),
            )
    }

    pub(super) fn about_settings(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let version = env!("CARGO_PKG_VERSION");
        let engine = &crate::config::MMH3_SHA[..7];
        let platform = tr!("ui.about_platform_value").to_owned();
        let device = crate::tools::hardware().map(|h| {
            tr!(
                "ui.about_device_value",
                @chip = h.chip,
                @memory = h.memory_gb()
            )
        });
        let info_row = |label: &str, value: String| {
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(16.))
                .px(px(16.))
                .py(px(10.))
                .border_b_1()
                .border_color(theme.border)
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(theme.muted_foreground)
                        .child(label.to_owned()),
                )
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(theme.foreground)
                        .child(value),
                )
        };
        div()
            .flex()
            .flex_col()
            .gap(px(18.))
            .child(settings_header(
                cx,
                IconName::Info,
                tr!("ui.about"),
                tr!("ui.about_description"),
            ))
            .child(
                settings_panel(cx)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(14.))
                            .p(px(18.))
                            .child(
                                div()
                                    .size(px(46.))
                                    .rounded(px(10.))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .flex_shrink_0()
                                    .bg(theme.link.opacity(0.12))
                                    .child(glyph(IconName::Sparkles, 22., theme.link)),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .gap(px(3.))
                                    .child(
                                        div()
                                            .text_size(px(18.))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child("Metis H3 Studio"),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(11.))
                                            .text_color(theme.muted_foreground)
                                            .child(tr!("ui.subtitle")),
                                    ),
                            )
                            .child(badge(cx, format!("v{version}"))),
                    )
                    .child(info_row(tr!("ui.about_version"), version.to_owned()))
                    .child(info_row(
                        tr!("ui.about_engine"),
                        format!("mmh3 · {engine}"),
                    ))
                    .child(info_row(tr!("ui.about_platform"), platform))
                    .when_some(device, |p, value| {
                        p.child(info_row(tr!("ui.about_device"), value))
                    })
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(8.))
                            .px(px(16.))
                            .py(px(12.))
                            .child(
                                div()
                                    .text_size(px(10.5))
                                    .text_color(theme.muted_foreground)
                                    .line_clamp(2)
                                    .child(tr!("ui.about_license_text")),
                            )
                            .child(row().child(btn(
                                "about-model-license",
                                tr!("ui.model_license"),
                                false,
                                cx,
                                |_, _, _| {
                                    if let Ok(mut c) = Command::new("/usr/bin/open")
                                        .arg("https://huggingface.co/MiniMaxAI/MiniMax-H3/blob/main/LICENSE")
                                        .spawn()
                                    {
                                        std::thread::spawn(move || {
                                            let _ = c.wait();
                                        });
                                    }
                                },
                            ))),
                    ),
            )
    }
}
