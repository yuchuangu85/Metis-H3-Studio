use super::components::*;
use super::*;
use gpui_kit::{assets::IconName, component::ActiveTheme, prelude::FluentBuilder};

const WEIGHT_INVENTORY: [&str; 11] = [
    backend::FL,
    backend::RF,
    backend::VIGGLE,
    backend::VIGGLE_EDIT,
    backend::IM,
    backend::TE,
    backend::AV,
    backend::VV,
    backend::FV,
    backend::IV,
    backend::FAST,
];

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
        .child(label)
}

fn settings_header(
    cx: &Context<Studio>,
    icon: IconName,
    title: impl Into<SharedString>,
    description: impl Into<SharedString>,
) -> Div {
    let theme = cx.theme();
    div()
        .flex()
        .items_start()
        .gap(px(12.))
        .min_w_0()
        .child(
            div()
                .size(px(38.))
                .rounded(px(8.))
                .flex()
                .items_center()
                .justify_center()
                .flex_shrink_0()
                .bg(theme.link.opacity(0.12))
                .child(glyph(icon, 18., theme.link)),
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
                        .text_size(px(16.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.foreground)
                        .child(title.into()),
                )
                .child(
                    div()
                        .text_size(px(11.))
                        .line_clamp(2)
                        .text_color(theme.muted_foreground)
                        .child(description.into()),
                ),
        )
}

fn settings_panel(cx: &Context<Studio>) -> Div {
    let theme = cx.theme();
    div()
        .flex()
        .flex_col()
        .rounded(px(8.))
        .border_1()
        .border_color(theme.border)
        .bg(theme.group_box)
        .overflow_hidden()
}

fn settings_summary_card(
    cx: &Context<Studio>,
    icon: IconName,
    label: impl Into<SharedString>,
    value: impl Into<SharedString>,
    color: Hsla,
    detail: impl Into<SharedString>,
) -> Div {
    let theme = cx.theme();
    div()
        .flex_1()
        .min_w_0()
        .rounded(px(8.))
        .border_1()
        .border_color(theme.border)
        .bg(theme.group_box)
        .p(px(13.))
        .flex()
        .flex_col()
        .gap(px(10.))
        .child(
            row()
                .items_center()
                .gap(px(7.))
                .child(
                    div()
                        .size(px(24.))
                        .rounded(px(5.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(color.opacity(0.12))
                        .child(glyph(icon, 13., color)),
                )
                .child(
                    div()
                        .text_size(px(10.5))
                        .text_color(theme.muted_foreground)
                        .child(label.into()),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(3.))
                .child(
                    div()
                        .text_size(px(15.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(color)
                        .child(value.into()),
                )
                .child(
                    div()
                        .text_size(px(10.))
                        .text_color(theme.muted_foreground)
                        .truncate()
                        .child(detail.into()),
                ),
        )
}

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

fn guide_icon(index: usize) -> IconName {
    match index {
        0 => IconName::Sparkles,
        1 => IconName::Layers,
        2 => IconName::SlidersHorizontal,
        3 => IconName::ListVideo,
        4 => IconName::Box,
        5 => IconName::Maximize2,
        6 => IconName::Cpu,
        _ => IconName::CircleQuestionMark,
    }
}

fn guide_nav_item(
    index: usize,
    icon: IconName,
    label: &'static str,
    count: usize,
    active: bool,
    cx: &Context<Studio>,
) -> impl IntoElement {
    let theme = cx.theme();
    let color = if active {
        theme.link
    } else {
        theme.muted_foreground
    };
    div()
        .id(format!("guide-tab-{index}"))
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
        .on_click(cx.listener(move |u, _, _, cx| {
            u.workspace.guide_index = index;
            cx.notify();
        }))
        .child(glyph(icon, 14., color))
        .child(div().flex_1().min_w_0().truncate().child(label))
        .child(div().text_size(px(9.5)).child(count.to_string()))
}

impl Studio {
    pub(super) fn choose_row(
        &self,
        slot: Slot,
        name: &'static str,
        p: Option<&Path>,
        cx: &Context<Self>,
    ) -> Div {
        let val = shown(p);
        row()
            .child(btn(
                format!("pick-{slot:?}"),
                name,
                false,
                cx,
                move |u, _, cx| u.choose(slot, cx),
            ))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(10.5))
                    .text_color(cx.theme().muted_foreground)
                    .truncate()
                    .child(val),
            )
    }
    pub(super) fn guide_view(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let index = self
            .workspace
            .guide_index
            .min(super::guide::SECTIONS.len().saturating_sub(1));
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .child(self.guide_sidebar(cx))
            .child(
                div()
                    .id(format!("guide-scroll-{index}"))
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .overflow_y_scroll()
                    .bg(theme.background)
                    .child(
                        div().w_full().flex().justify_center().child(
                            div()
                                .w_full()
                                .max_w(px(1080.))
                                .px(px(28.))
                                .py(px(22.))
                                .child(self.guide(cx)),
                        ),
                    ),
            )
    }

    fn guide_sidebar(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let sections = super::guide::SECTIONS;
        let index = self
            .workspace
            .guide_index
            .min(sections.len().saturating_sub(1));
        let mut nav = div().px(px(8.)).flex().flex_col().gap(px(2.));
        for (i, section) in sections.iter().enumerate() {
            nav = nav.child(guide_nav_item(
                i,
                guide_icon(i),
                tr!(section.title),
                section.entries.len(),
                i == index,
                cx,
            ));
        }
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
                            .child(glyph(IconName::CircleQuestionMark, 15., theme.link)),
                    )
                    .child(
                        div()
                            .text_size(px(14.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.foreground)
                            .child(tr!("ui.guide")),
                    ),
            )
            .child(nav)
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
                            .child(glyph(IconName::Info, 12., theme.link))
                            .child(
                                div()
                                    .text_size(px(10.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.foreground)
                                    .child(tr!("ui.info")),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(9.5))
                            .line_clamp(4)
                            .text_color(theme.muted_foreground)
                            .child(tr!("ui.guide_help")),
                    ),
            )
    }

    pub(super) fn guide(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let sections = super::guide::SECTIONS;
        let index = self
            .workspace
            .guide_index
            .min(sections.len().saturating_sub(1));
        let section = &sections[index];
        let mut entries = div().flex().flex_col();
        for (i, (name, desc)) in section.entries.iter().enumerate() {
            entries = entries.child(
                div()
                    .flex()
                    .items_start()
                    .gap(px(12.))
                    .px(px(14.))
                    .py(px(13.))
                    .when(i > 0, |p| p.border_t_1().border_color(theme.border))
                    .child(
                        div()
                            .w(px(28.))
                            .h(px(22.))
                            .rounded(px(4.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .flex_shrink_0()
                            .bg(theme.link.opacity(0.10))
                            .child(
                                div()
                                    .text_size(px(9.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.link)
                                    .child(format!("{:02}", i + 1)),
                            ),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(4.))
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.foreground)
                                    .child(tr!(*name)),
                            )
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .line_clamp(4)
                                    .text_color(theme.muted_foreground)
                                    .child(tr!(*desc)),
                            ),
                    ),
            );
        }
        div()
            .flex()
            .flex_col()
            .gap(px(18.))
            .child(
                row()
                    .items_start()
                    .gap(px(14.))
                    .child(
                        settings_header(
                            cx,
                            guide_icon(index),
                            tr!(section.title),
                            tr!("ui.guide_help"),
                        )
                        .flex_1(),
                    )
                    .child(
                        div()
                            .h(px(24.))
                            .px(px(9.))
                            .rounded_full()
                            .border_1()
                            .border_color(theme.border)
                            .bg(theme.group_box)
                            .flex()
                            .items_center()
                            .gap(px(5.))
                            .child(glyph(
                                IconName::CircleQuestionMark,
                                12.,
                                theme.muted_foreground,
                            ))
                            .child(
                                div()
                                    .text_size(px(10.))
                                    .text_color(theme.muted_foreground)
                                    .child(tr!(
                                        "guide.entry_count",
                                        @count = section.entries.len()
                                    )),
                            ),
                    ),
            )
            .child(settings_panel(cx).child(entries))
    }
    pub(super) fn settings_view(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let scroll_id = match self.workspace.page {
            Page::Setup => "settings-scroll-engine",
            Page::Preferences => "settings-scroll-general",
            _ => "settings-scroll",
        };
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .child(self.settings_sidebar(cx))
            .child(
                div()
                    .id(scroll_id)
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .overflow_y_scroll()
                    .bg(theme.background)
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
            )
    }

    fn settings_content(&self, cx: &Context<Self>) -> Div {
        if self.workspace.page == Page::Setup {
            return self.setup(cx);
        }
        match self.workspace.settings_section {
            SettingsSection::General => self.general_settings(cx),
        }
    }

    fn settings_sidebar(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let engine_ready = backend::executable(&self.settings.engine);
        let engine_color = if engine_ready {
            theme.success
        } else {
            theme.warning
        };
        let engine_status = if engine_ready {
            tr!("settings.engine_ready")
        } else {
            tr!("settings.engine_missing")
        };
        let general_active = self.workspace.page == Page::Preferences;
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
                        self.workspace.page == Page::Setup,
                        cx,
                        |u, _, _, cx| u.open_aux(Page::Setup, cx),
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
                            .child(shown(Some(&self.settings.engine))),
                    ),
            )
    }

    fn general_settings(&self, cx: &Context<Self>) -> Div {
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

    pub(super) fn setup(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let engine_ready = backend::executable(&self.settings.engine);
        let engine_color = if engine_ready {
            theme.success
        } else {
            theme.warning
        };
        let inventory: Vec<(&'static str, Option<u64>)> = WEIGHT_INVENTORY
            .into_iter()
            .map(|path| {
                let size = self
                    .settings
                    .models
                    .join(path)
                    .metadata()
                    .ok()
                    .filter(|m| m.is_file() && m.len() > 0)
                    .map(|m| m.len());
                (path, size)
            })
            .collect();
        let total = inventory.len();
        let found = inventory.iter().filter(|(_, size)| size.is_some()).count();
        let model_color = if found == total {
            theme.success
        } else if found == 0 {
            theme.warning
        } else {
            theme.link
        };
        let output_name = self
            .settings
            .outputs
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| self.settings.outputs.display().to_string());
        let engine_path = shown(Some(&self.settings.engine));
        let models_path = shown(Some(&self.settings.models));
        let outputs_path = shown(Some(&self.settings.outputs));
        let local_status = if engine_ready {
            tr!("studio.local")
        } else {
            tr!("ui.check_models")
        };
        let summary = div()
            .flex()
            .gap(px(12.))
            .child(settings_summary_card(
                cx,
                IconName::Cpu,
                tr!("settings.engine_label"),
                if engine_ready {
                    tr!("settings.engine_ready")
                } else {
                    tr!("settings.engine_missing")
                },
                engine_color,
                engine_path.clone(),
            ))
            .child(settings_summary_card(
                cx,
                IconName::HardDrive,
                tr!("ui.weights_readiness"),
                format!("{found} / {total}"),
                model_color,
                models_path.clone(),
            ))
            .child(settings_summary_card(
                cx,
                IconName::FolderOpen,
                tr!("ui.output_dir"),
                output_name,
                theme.foreground,
                outputs_path.clone(),
            ));
        let paths = settings_panel(cx)
            .child(
                div()
                    .px(px(14.))
                    .py(px(13.))
                    .border_b_1()
                    .border_color(theme.border)
                    .child(settings_header(
                        cx,
                        IconName::SlidersHorizontal,
                        tr!("studio.paths"),
                        tr!("settings.paths_help"),
                    )),
            )
            .child(self.settings_path_row(
                Slot::Engine,
                IconName::Cpu,
                tr!("settings.engine_label"),
                &self.settings.engine,
                cx,
            ))
            .child(self.settings_path_row(
                Slot::Models,
                IconName::HardDrive,
                tr!("ui.model_dir"),
                &self.settings.models,
                cx,
            ))
            .child(self.settings_path_row(
                Slot::Outputs,
                IconName::FolderOpen,
                tr!("ui.output_dir"),
                &self.settings.outputs,
                cx,
            ))
            .child(self.settings_reuse_row(cx));
        div()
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
                            IconName::Cpu,
                            tr!("ui.engine_models"),
                            tr!("ui.local_weights"),
                        )
                        .flex_1(),
                    )
                    .child(
                        div()
                            .h(px(24.))
                            .px(px(9.))
                            .rounded_full()
                            .border_1()
                            .border_color(theme.border)
                            .bg(theme.group_box)
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .child(div().size(px(5.)).rounded_full().bg(engine_color))
                            .child(
                                div()
                                    .text_size(px(10.))
                                    .text_color(theme.muted_foreground)
                                    .child(local_status),
                            ),
                    ),
            )
            .child(summary)
            .child(paths)
            .when(!self.form.mode.upscale(), |p| {
                p.child(self.download_panel(cx))
            })
            .child(self.weight_inventory_panel(&inventory, found, cx))
    }

    fn settings_path_row(
        &self,
        slot: Slot,
        icon: IconName,
        title: &'static str,
        path: &Path,
        cx: &Context<Self>,
    ) -> Div {
        let theme = cx.theme();
        let value = shown(Some(path));
        div()
            .flex()
            .items_center()
            .gap(px(10.))
            .px(px(14.))
            .py(px(10.))
            .border_b_1()
            .border_color(theme.border)
            .child(
                div()
                    .size(px(28.))
                    .rounded(px(5.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .flex_shrink_0()
                    .bg(theme.muted)
                    .child(glyph(icon, 14., theme.muted_foreground)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        div()
                            .text_size(px(11.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.foreground)
                            .child(title),
                    )
                    .child(
                        div()
                            .text_size(px(10.))
                            .text_color(theme.muted_foreground)
                            .truncate()
                            .child(value),
                    ),
            )
            .child(btn(
                format!("settings-pick-{slot:?}"),
                tr!("state.choose"),
                false,
                cx,
                move |u, _, cx| u.choose(slot, cx),
            ))
    }

    fn settings_reuse_row(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        div()
            .flex()
            .items_center()
            .gap(px(10.))
            .px(px(14.))
            .py(px(11.))
            .child(
                div()
                    .size(px(28.))
                    .rounded(px(5.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .flex_shrink_0()
                    .bg(theme.muted)
                    .child(glyph(IconName::Sparkles, 14., theme.muted_foreground)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        div()
                            .text_size(px(11.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.foreground)
                            .child(tr!("studio.model_reuse")),
                    )
                    .child(
                        div()
                            .text_size(px(10.))
                            .line_clamp(2)
                            .text_color(theme.muted_foreground)
                            .child(tr!("studio.model_reuse_help")),
                    ),
            )
            .child(btn(
                "reuse-model",
                if self.settings.reuse_model {
                    tr!("ui.on")
                } else {
                    tr!("ui.off")
                },
                self.settings.reuse_model,
                cx,
                |u, _, cx| {
                    u.settings.reuse_model = !u.settings.reuse_model;
                    u.persist_settings(cx);
                    cx.notify();
                },
            ))
    }

    fn weight_inventory_panel(
        &self,
        inventory: &[(&'static str, Option<u64>)],
        found: usize,
        cx: &Context<Self>,
    ) -> Div {
        let theme = cx.theme();
        let total = inventory.len();
        let ratio = if total == 0 {
            0.0
        } else {
            found as f32 / total as f32
        };
        let progress_color = if found == total {
            theme.success
        } else {
            theme.link
        };
        let catalog = crate::download::catalog();
        let download_state = self.models.downloads.snapshot();
        let downloading = download_state.active;
        let progress = download_state.progress;
        let mut grid = div().grid().grid_cols(2).gap(px(8.));
        for (path, size) in inventory {
            let path = *path;
            let name = backend::weight_name(path);
            let folder = path.rsplit_once('/').map_or("", |(folder, _)| folder);
            let present = size.is_some();
            let current_progress = progress.as_ref().filter(|p| p.path == path);
            let fraction = current_progress.map_or(0.0, |p| {
                if p.total == 0 {
                    0.0
                } else {
                    (p.downloaded as f32 / p.total as f32).clamp(0.0, 1.0)
                }
            });
            let icon_color = if present {
                theme.success
            } else {
                theme.warning
            };
            let status_color = if present {
                theme.success
            } else {
                theme.muted_foreground
            };
            let details = if let Some(size) = size {
                format!("{:.2} GB", *size as f64 / 1e9)
            } else {
                "—".to_string()
            };
            let details = if folder.is_empty() {
                details
            } else {
                format!("{folder} · {details}")
            };
            grid = grid.child(
                div()
                    .min_w_0()
                    .rounded(px(6.))
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.background)
                    .p(px(9.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .size(px(22.))
                            .rounded_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .flex_shrink_0()
                            .bg(icon_color.opacity(0.12))
                            .child(glyph(
                                if present {
                                    IconName::CircleCheck
                                } else {
                                    IconName::TriangleAlert
                                },
                                12.,
                                icon_color,
                            )),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(
                                div()
                                    .text_size(px(10.))
                                    .text_color(theme.foreground)
                                    .truncate()
                                    .child(name),
                            )
                            .child(
                                div()
                                    .text_size(px(9.5))
                                    .text_color(theme.muted_foreground)
                                    .child(details),
                            )
                            .when_some(current_progress, |column, p| {
                                column.child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(3.))
                                        .child(
                                            div()
                                                .h(px(4.))
                                                .w_full()
                                                .rounded_full()
                                                .bg(theme.muted)
                                                .child(
                                                    div()
                                                        .h_full()
                                                        .w(relative(fraction))
                                                        .rounded_full()
                                                        .bg(theme.link),
                                                ),
                                        )
                                        .child(
                                            div().text_size(px(9.5)).text_color(theme.link).child(
                                                tr!(
                                                    "ui.download_progress",
                                                    format!("{:.0}", fraction * 100.0),
                                                    format!("{:.2}", p.downloaded as f64 / 1e9),
                                                    format!("{:.2}", p.total as f64 / 1e9)
                                                ),
                                            ),
                                        ),
                                )
                            }),
                    )
                    .child(
                        div()
                            .text_size(px(9.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(status_color)
                            .child(if present {
                                tr!("main.15")
                            } else if current_progress.is_some() {
                                tr!("ui.downloading")
                            } else {
                                tr!("ui.missing")
                            }),
                    )
                    .when(
                        !present && !downloading && catalog.iter().any(|entry| entry.path == path),
                        |p| {
                            p.child(btn(
                                format!("download-weight-{path}"),
                                tr!("ui.download"),
                                false,
                                cx,
                                move |u, _, cx| u.download_weight(path, cx),
                            ))
                        },
                    )
                    .when(current_progress.is_some(), |p| {
                        p.child(btn(
                            format!("cancel-weight-download-{path}"),
                            tr!("common.cancel"),
                            false,
                            cx,
                            |u, _, cx| {
                                u.models.downloads.cancel();
                                cx.notify()
                            },
                        ))
                    }),
            );
        }
        settings_panel(cx)
            .child(
                div()
                    .px(px(14.))
                    .py(px(13.))
                    .border_b_1()
                    .border_color(theme.border)
                    .flex()
                    .flex_col()
                    .gap(px(11.))
                    .child(
                        row()
                            .items_center()
                            .gap(px(12.))
                            .child(
                                settings_header(
                                    cx,
                                    IconName::HardDrive,
                                    tr!("ui.weights_readiness"),
                                    tr!("ui.inventory_help"),
                                )
                                .flex_1(),
                            )
                            .child(badge(cx, format!("{found} / {total}"))),
                    )
                    .child(
                        div()
                            .h(px(4.))
                            .w_full()
                            .rounded_full()
                            .bg(theme.muted)
                            .child(
                                div()
                                    .h_full()
                                    .w(relative(ratio))
                                    .rounded_full()
                                    .bg(progress_color),
                            ),
                    ),
            )
            .child(div().p(px(12.)).child(grid))
    }
    pub(super) fn download_weight(&mut self, path: &str, cx: &mut Context<Self>) {
        match crate::download::plan_path(&self.settings.models, path) {
            Ok(v) if v.is_empty() => self.notify_notice(tr!("ui.download_ready")),
            Ok(v) => {
                self.models.download_review = None;
                if let Err(e) = self.models.downloads.start(self.settings.models.clone(), v) {
                    self.notify_error(e);
                }
            }
            Err(e) => self.notify_error(e),
        }
        cx.notify()
    }
    pub(super) fn review_download(&mut self, cx: &mut Context<Self>) {
        match crate::download::plan(
            &self.settings.models,
            &Request {
                mode: self.form.mode,
                fast: self.form.fast,
                advanced: self.form.workflow.clone(),
                references: self.form.refs.clone(),
                ..Default::default()
            },
        ) {
            Ok(v) if v.is_empty() => self.notify_notice(tr!("ui.download_ready")),
            Ok(v) => {
                self.models.download_review = Some((self.settings.models.clone(), v));
            }
            Err(e) => self.notify_error(e),
        }
        cx.notify()
    }
    pub(super) fn download_panel(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let state = self.models.downloads.snapshot();
        let active = state.active;
        let msg = state.text;
        let mut body = div().px(px(14.)).py(px(12.)).flex().flex_col().gap(px(9.));
        if active {
            body = body.child(btn(
                "stop-download",
                tr!("ui.cancel_download"),
                false,
                cx,
                |u, _, cx| {
                    u.models.downloads.cancel();
                    cx.notify()
                },
            ));
        } else if let Some((root, items)) = &self.models.download_review {
            let root = root.clone();
            let items = items.clone();
            let size = items.iter().map(|e| e.bytes).sum::<u64>();
            body = body.child(label(
                cx,
                tr!(
                    "ui.download_review",
                    root.display(),
                    items.len(),
                    format!("{:.2}", size as f64 / 1e9)
                ),
            ));
            let mut preview = div()
                .rounded(px(6.))
                .border_1()
                .border_color(theme.border)
                .bg(theme.background)
                .p(px(8.))
                .flex()
                .flex_col()
                .gap(px(3.));
            for e in &items {
                preview = preview.child(label(cx, e.path.clone()));
            }
            body = body.child(preview);
            let has_viggle = items
                .iter()
                .any(|e| e.path == backend::VIGGLE || e.path == backend::VIGGLE_EDIT);
            body = body.child(
                row()
                    .flex_wrap()
                    .when(has_viggle, |r| {
                        r.child(btn(
                            "viggle-license",
                            tr!("ui.viggle_license"),
                            false,
                            cx,
                            |_, _, _| {
                                if let Ok(mut c) = Command::new("/usr/bin/open")
                                    .arg("https://huggingface.co/Viggle/Viggle-Remake")
                                    .spawn()
                                {
                                    std::thread::spawn(move || c.wait());
                                }
                            },
                        ))
                    })
                    .child(btn(
                        "download-license",
                        tr!("ui.model_license"),
                        false,
                        cx,
                        |_, _, _| {
                            if let Ok(mut c) = Command::new("/usr/bin/open")
                                .arg(
                                    "https://huggingface.co/MiniMaxAI/MiniMax-H3/blob/main/LICENSE",
                                )
                                .spawn()
                            {
                                std::thread::spawn(move || c.wait());
                            }
                        },
                    ))
                    .child(primary_btn(
                        "confirm-download",
                        tr!("ui.confirm_download"),
                        cx,
                        move |u, _, cx| {
                            u.models.download_review = None;
                            if let Err(e) = u.models.downloads.start(root.clone(), items.clone()) {
                                u.notify_error(e);
                            }
                            cx.notify()
                        },
                    ))
                    .child(btn(
                        "skip-download",
                        tr!("ui.back"),
                        false,
                        cx,
                        |u, _, cx| {
                            u.models.download_review = None;
                            cx.notify()
                        },
                    )),
            );
        } else {
            body = body.child(primary_btn(
                "plan-download",
                tr!("ui.plan_download", self.form.mode.name()),
                cx,
                |u, _, cx| u.review_download(cx),
            ));
        }
        let profile = match self.form.mode {
            Mode::TextVideo | Mode::FirstLast | Mode::LongClip if self.form.fast => Some("fasth3"),
            Mode::TextVideo if !self.form.fast => Some("h3"),
            Mode::ViggleSwap if self.form.workflow.viggle_edit => Some("edit"),
            Mode::ViggleSwap => Some("swap"),
            _ => None,
        };
        if !active
            && !self.models.verifying_weights
            && let Some(profile) = profile
        {
            body = body.child(btn(
                "verify-production",
                tr!("ui.verify_weights", @profile = profile),
                false,
                cx,
                move |u, _, cx| u.verify_weights(profile, cx),
            ));
        }
        if !msg.is_empty() {
            body = body.child(label(cx, msg))
        };
        settings_panel(cx)
            .child(
                div()
                    .px(px(14.))
                    .py(px(13.))
                    .border_b_1()
                    .border_color(theme.border)
                    .child(settings_header(
                        cx,
                        IconName::Download,
                        tr!("ui.download_details"),
                        tr!("ui.download_heading"),
                    )),
            )
            .child(body)
    }
}

#[cfg(test)]
mod tests {
    use super::WEIGHT_INVENTORY;

    #[test]
    fn every_weight_inventory_file_has_a_download_entry() {
        let catalog = crate::download::catalog();
        for path in WEIGHT_INVENTORY {
            assert!(catalog.iter().any(|entry| entry.path == path), "{path}");
        }
    }
}
