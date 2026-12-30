use super::components::*;
use super::*;
use gpui_kit::{assets::IconName, component::ActiveTheme, prelude::FluentBuilder};

const WEIGHT_INVENTORY: [&str; 13] = [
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
    backend::LATENT_UPSCALER,
    backend::VEDA,
];

/// Match the model inventory: show a readable role name, not the raw filename.
fn weight_display_name(path: &str) -> String {
    match path {
        backend::FL => tr!("guide.modelroles.fl").to_owned(),
        backend::RF => tr!("guide.modelroles.rf").to_owned(),
        backend::VIGGLE => tr!("guide.modelroles.viggle").to_owned(),
        backend::VIGGLE_EDIT => tr!("guide.modelroles.viggle_edit").to_owned(),
        backend::IM => tr!("guide.modelroles.image").to_owned(),
        backend::TE => tr!("guide.modelroles.te").to_owned(),
        backend::AV => tr!("guide.modelroles.av").to_owned(),
        backend::VV => tr!("guide.modelroles.vv").to_owned(),
        backend::FV => tr!("guide.modelroles.fv").to_owned(),
        backend::IV => tr!("guide.modelroles.iv").to_owned(),
        backend::FAST => tr!("guide.modelroles.fast").to_owned(),
        backend::LATENT_UPSCALER => tr!("guide.modelroles.latent_upscaler").to_owned(),
        backend::VEDA => tr!("guide.modelroles.veda").to_owned(),
        _ => backend::weight_name(path).to_owned(),
    }
}
fn weight_description(path: &str) -> &'static str {
    match path {
        backend::FL => tr!("guide.modelroles.fl_desc"),
        backend::RF => tr!("guide.modelroles.rf_desc"),
        backend::VIGGLE => tr!("guide.modelroles.viggle_desc"),
        backend::VIGGLE_EDIT => tr!("guide.modelroles.viggle_edit_desc"),
        backend::IM => tr!("guide.modelroles.image_desc"),
        backend::TE => tr!("guide.modelroles.te_desc"),
        backend::AV => tr!("guide.modelroles.av_desc"),
        backend::VV => tr!("guide.modelroles.vv_desc"),
        backend::FV => tr!("guide.modelroles.fv_desc"),
        backend::IV => tr!("guide.modelroles.iv_desc"),
        backend::FAST => tr!("guide.modelroles.fast_desc"),
        backend::LATENT_UPSCALER => tr!("guide.modelroles.latent_upscaler_desc"),
        backend::VEDA => tr!("guide.modelroles.veda_desc"),
        _ => "",
    }
}
fn mlx_description(id: &str) -> &'static str {
    match id {
        "relayvsr-bf16" => tr!("guide.modelroles.relayvsr_desc"),
        "seedvr2-3b-int8" => tr!("guide.modelroles.seedvr2_3b_desc"),
        "seedvr2-7b-int8" => tr!("guide.modelroles.seedvr2_7b_desc"),
        "seedvr2-7b-sharp-fp16" => tr!("guide.modelroles.seedvr2_7b_sharp_desc"),
        _ => "",
    }
}
fn ltx_description(id: &str) -> &'static str {
    match id {
        "ltx-2.3-mlx-q4" => tr!("guide.modelroles.ltx_q4_desc"),
        "ltx-2.3-mlx-q8" => tr!("guide.modelroles.ltx_q8_desc"),
        "gemma-3-12b-it-4bit" => tr!("guide.modelroles.ltx_gemma_desc"),
        _ => "",
    }
}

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

fn setup_tab_item(
    id: &'static str,
    icon: IconName,
    label: &'static str,
    trailing: Option<String>,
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
        .relative()
        .h(px(40.))
        .px(px(12.))
        .flex()
        .items_center()
        .gap(px(7.))
        .flex_shrink_0()
        .cursor_pointer()
        .text_size(px(11.5))
        .text_color(color)
        .font_weight(if active {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::NORMAL
        })
        .when(!active, |p| {
            p.hover(move |s| s.text_color(theme.foreground))
        })
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(cx.listener(move |u, event, w, cx| f(u, event, w, cx)))
        .child(glyph(icon, 13.5, color))
        .child(label)
        .when_some(trailing, |p, text| {
            p.child(
                div()
                    .px(px(5.))
                    .py(px(1.))
                    .rounded(px(3.))
                    .bg(if active {
                        theme.link.opacity(0.14)
                    } else {
                        theme.button_secondary
                    })
                    .text_size(px(9.5))
                    .text_color(if active {
                        theme.link
                    } else {
                        theme.muted_foreground
                    })
                    .child(text),
            )
        })
        .when(active, |p| {
            p.child(
                div()
                    .absolute()
                    .bottom(px(0.))
                    .left(px(8.))
                    .right(px(8.))
                    .h(px(2.))
                    .rounded(px(1.))
                    .bg(theme.link),
            )
        })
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

fn required_badge(cx: &Context<Studio>, text: impl Into<SharedString>) -> Div {
    let theme = cx.theme();
    div()
        .px(px(5.))
        .py(px(1.))
        .flex_shrink_0()
        .rounded(px(3.))
        .border_1()
        .border_color(theme.warning.opacity(0.45))
        .bg(theme.warning.opacity(0.14))
        .text_size(px(9.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(theme.warning)
        .child(text.into())
}

fn optional_badge(cx: &Context<Studio>, text: impl Into<SharedString>) -> Div {
    let theme = cx.theme();
    div()
        .px(px(5.))
        .py(px(1.))
        .flex_shrink_0()
        .rounded(px(3.))
        .bg(theme.button_secondary)
        .text_size(px(9.))
        .text_color(theme.muted_foreground)
        .child(text.into())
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
        7 => IconName::HardDrive,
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
                move |u, w, cx| u.choose(slot, w, cx),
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
        let on_setup = self.workspace.page == Page::Setup;
        let scroll_id = match self.workspace.page {
            Page::Setup => match self.workspace.setup_section {
                SetupSection::Paths => "settings-scroll-paths",
                SetupSection::MiniMaxH3 => "settings-scroll-h3",
                SetupSection::LtxVideo => "settings-scroll-ltx",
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
                    .when(on_setup, |p| p.child(self.setup_tabs(cx)))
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

    fn setup_tabs(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let h3_total = WEIGHT_INVENTORY.len();
        let h3_found = WEIGHT_INVENTORY
            .iter()
            .filter(|path| backend::file(&self.settings.models.join(path)))
            .count();
        let ltx_models = crate::download::ltx_models();
        let ltx_total = ltx_models.len();
        let ltx_found = ltx_models
            .iter()
            .filter(|model| {
                model
                    .files
                    .iter()
                    .all(|file| backend::file(&self.settings.models.join(&file.path)))
            })
            .count();
        let mlx_models = crate::download::mlx_models();
        let mlx_total = mlx_models.len();
        let mlx_found = mlx_models
            .iter()
            .filter(|model| {
                model
                    .files
                    .iter()
                    .all(|file| backend::file(&self.settings.models.join(&file.path)))
            })
            .count();
        div()
            .w_full()
            .flex_shrink_0()
            .flex()
            .justify_center()
            .bg(theme.background)
            .border_b_1()
            .border_color(theme.border)
            .child(
                div()
                    .w_full()
                    .max_w(px(1080.))
                    .px(px(16.))
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .overflow_hidden()
                    .child(setup_tab_item(
                        "setup-tab-paths",
                        IconName::SlidersHorizontal,
                        tr!("ui.paths_config"),
                        None,
                        self.workspace.setup_section == SetupSection::Paths,
                        cx,
                        |u, _, _, cx| {
                            u.workspace.setup_section = SetupSection::Paths;
                            cx.notify();
                        },
                    ))
                    .child(setup_tab_item(
                        "setup-tab-h3",
                        IconName::Film,
                        tr!("family.h3"),
                        Some(format!("{h3_found}/{h3_total}")),
                        self.workspace.setup_section == SetupSection::MiniMaxH3,
                        cx,
                        |u, _, _, cx| {
                            u.workspace.setup_section = SetupSection::MiniMaxH3;
                            cx.notify();
                        },
                    ))
                    .child(setup_tab_item(
                        "setup-tab-ltx",
                        IconName::Clapperboard,
                        tr!("family.ltx_video"),
                        Some(format!("{ltx_found}/{ltx_total}")),
                        self.workspace.setup_section == SetupSection::LtxVideo,
                        cx,
                        |u, _, _, cx| {
                            u.workspace.setup_section = SetupSection::LtxVideo;
                            cx.notify();
                        },
                    ))
                    .child(setup_tab_item(
                        "setup-tab-upscale",
                        IconName::Maximize2,
                        tr!("ui.upscale_models"),
                        Some(format!("{mlx_found}/{mlx_total}")),
                        self.workspace.setup_section == SetupSection::Upscale,
                        cx,
                        |u, _, _, cx| {
                            u.workspace.setup_section = SetupSection::Upscale;
                            cx.notify();
                        },
                    )),
            )
    }

    fn settings_content(&self, cx: &Context<Self>) -> Div {
        if self.workspace.page == Page::Setup {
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
        let show_ltx_engine = (on_setup && self.workspace.setup_section == SetupSection::LtxVideo)
            || (!on_setup && self.settings.family == ModelFamily::LtxVideo);
        let engine_ready = if show_ltx_engine {
            backend::executable(&self.settings.ltx.engine)
        } else {
            backend::executable(&self.settings.engine)
        };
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
                            .child(shown(Some(if show_ltx_engine {
                                self.settings.ltx.engine.as_path()
                            } else {
                                self.settings.engine.as_path()
                            }))),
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

    fn about_settings(&self, cx: &Context<Self>) -> Div {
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
    pub(super) fn setup(&self, cx: &Context<Self>) -> Div {
        match self.workspace.setup_section {
            SetupSection::Paths => self.setup_paths_page(cx),
            SetupSection::MiniMaxH3 => self.setup_h3_page(cx),
            SetupSection::LtxVideo => self.setup_ltx_page(cx),
            SetupSection::Upscale => self.setup_upscale_page(cx),
        }
    }

    fn status_pill(&self, ready: bool, text: &'static str, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let color = if ready { theme.success } else { theme.warning };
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
            .child(div().size(px(5.)).rounded_full().bg(color))
            .child(
                div()
                    .text_size(px(10.))
                    .text_color(theme.muted_foreground)
                    .child(text),
            )
    }

    fn setup_paths_page(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let h3_ready = backend::executable(&self.settings.engine);
        let ltx_ready = backend::executable(&self.settings.ltx.engine);
        let h3_color = if h3_ready {
            theme.success
        } else {
            theme.warning
        };
        let ltx_color = if ltx_ready {
            theme.success
        } else {
            theme.warning
        };
        let output_name = self
            .settings
            .outputs
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| self.settings.outputs.display().to_string());
        let summary = div()
            .flex()
            .gap(px(12.))
            .child(settings_summary_card(
                cx,
                IconName::Cpu,
                tr!("settings.engine_label"),
                if h3_ready {
                    tr!("settings.engine_ready")
                } else {
                    tr!("settings.engine_missing")
                },
                h3_color,
                shown(Some(&self.settings.engine)),
            ))
            .child(settings_summary_card(
                cx,
                IconName::Clapperboard,
                tr!("ltx.engine_label"),
                if ltx_ready {
                    tr!("settings.engine_ready")
                } else {
                    tr!("settings.engine_missing")
                },
                ltx_color,
                shown(Some(&self.settings.ltx.engine)),
            ))
            .child(settings_summary_card(
                cx,
                IconName::FolderOpen,
                tr!("ui.output_dir"),
                output_name,
                theme.foreground,
                shown(Some(&self.settings.outputs)),
            ));
        let h3_paths = settings_panel(cx)
            .child(
                div()
                    .px(px(14.))
                    .py(px(13.))
                    .border_b_1()
                    .border_color(theme.border)
                    .child(settings_header(
                        cx,
                        IconName::Film,
                        tr!("ui.paths_h3_section"),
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
            .child(self.settings_reuse_row(cx))
            .child(self.settings_mirror_row(cx));
        let ltx_paths = settings_panel(cx)
            .child(
                div()
                    .px(px(14.))
                    .py(px(13.))
                    .border_b_1()
                    .border_color(theme.border)
                    .child(settings_header(
                        cx,
                        IconName::Clapperboard,
                        tr!("family.ltx_video"),
                        tr!("ltx.settings_help"),
                    )),
            )
            .child(self.settings_path_row(
                Slot::LtxEngine,
                IconName::Cpu,
                tr!("ltx.engine_label"),
                &self.settings.ltx.engine,
                cx,
            ))
            .child(self.settings_path_row(
                Slot::LtxModel,
                IconName::HardDrive,
                tr!("ltx.model_label"),
                &self.settings.ltx.model,
                cx,
            ))
            .child(self.settings_path_row(
                Slot::LtxTextEncoder,
                IconName::FolderOpen,
                tr!("ltx.text_encoder_label"),
                &self.settings.ltx.text_encoder,
                cx,
            ));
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
                            IconName::SlidersHorizontal,
                            tr!("ui.paths_config"),
                            tr!("settings.paths_help"),
                        )
                        .flex_1(),
                    )
                    .child(self.status_pill(
                        h3_ready || ltx_ready,
                        if h3_ready || ltx_ready {
                            tr!("studio.local")
                        } else {
                            tr!("ui.check_models")
                        },
                        cx,
                    )),
            )
            .child(summary)
            .child(h3_paths)
            .child(ltx_paths)
    }

    fn setup_h3_page(&self, cx: &Context<Self>) -> Div {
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
        let mut required = backend::components(
            &self.settings,
            &Request {
                mode: self.form.mode,
                fast: self.form.fast,
                advanced: self.form.workflow.clone(),
                references: self.form.refs.clone(),
                ..Default::default()
            },
        );
        if required.is_empty() {
            required = backend::components(&self.settings, &Request::default());
        }
        let total = inventory.len();
        let found = inventory.iter().filter(|(_, size)| size.is_some()).count();
        let model_color = if found == total {
            theme.success
        } else if found == 0 {
            theme.warning
        } else {
            theme.link
        };
        let models_path = shown(Some(&self.settings.models));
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
                shown(Some(&self.settings.engine)),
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
                tr!("ui.model_dir"),
                self.settings
                    .models
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .filter(|name| !name.is_empty())
                    .unwrap_or_else(|| models_path.clone()),
                theme.foreground,
                models_path,
            ));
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
                            IconName::Film,
                            tr!("family.h3"),
                            tr!("ui.local_weights"),
                        )
                        .flex_1(),
                    )
                    .child(self.status_pill(
                        engine_ready,
                        if engine_ready {
                            tr!("studio.local")
                        } else {
                            tr!("ui.check_models")
                        },
                        cx,
                    )),
            )
            .child(summary)
            .child(self.download_panel(cx))
            .child(self.weight_inventory_panel(&inventory, found, &required, cx))
            .child(self.pih3_dwd_panel(cx))
            .child(self.lora_inventory_panel(cx))
    }

    fn pih3_dwd_panel(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let path = self.settings.models.join(backend::PIH3_DWD);
        let size = path
            .metadata()
            .ok()
            .filter(|m| m.is_file() && m.len() > 0)
            .map(|m| m.len());
        let present = size.is_some();
        let color = if present {
            theme.success
        } else {
            theme.warning
        };
        let details = match size {
            Some(bytes) => format!("{:.2} GB · {}", bytes as f64 / 1e9, backend::PIH3_DWD),
            None => backend::PIH3_DWD.to_owned(),
        };
        let convert_cmd = format!(
            "uv run tools/models/pih3_patch.py --adapter pi_h3_1_5_4step_dwd_adapter_int8_convrot.safetensors --base {} --out {}",
            self.settings.models.join(backend::FL).display(),
            path.display()
        );
        settings_panel(cx).child(
            div()
                .flex()
                .items_center()
                .gap(px(10.))
                .px(px(14.))
                .py(px(12.))
                .child(
                    div()
                        .size(px(26.))
                        .rounded_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .flex_shrink_0()
                        .bg(color.opacity(0.12))
                        .child(glyph(
                            if present {
                                IconName::CircleCheck
                            } else {
                                IconName::TriangleAlert
                            },
                            13.,
                            color,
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
                                .flex()
                                .items_center()
                                .gap(px(5.))
                                .child(
                                    div()
                                        .text_size(px(11.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme.foreground)
                                        .child(tr!("ui.pih3_dwd_title")),
                                )
                                .child(optional_badge(cx, tr!("ui.optional_weight")))
                                .child(badge(cx, tr!("ui.recommended"))),
                        )
                        .child(
                            div()
                                .text_size(px(9.5))
                                .text_color(theme.muted_foreground)
                                .truncate()
                                .child(details),
                        )
                        .child(
                            div()
                                .text_size(px(9.5))
                                .text_color(theme.muted_foreground)
                                .child(tr!("ui.pih3_dwd_desc")),
                        ),
                )
                .child(
                    div()
                        .text_size(px(9.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(if present {
                            theme.success
                        } else {
                            theme.muted_foreground
                        })
                        .flex_shrink_0()
                        .child(if present {
                            tr!("main.15")
                        } else {
                            tr!("ui.pih3_dwd_needs_convert")
                        }),
                )
                .when(!present, |p| {
                    p.child(btn(
                        "copy-pih3-dwd-cmd",
                        tr!("ui.pih3_dwd_copy_cmd"),
                        false,
                        cx,
                        move |u, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(convert_cmd.clone()));
                            u.notify_notice(tr!("ui.copied"));
                            cx.notify();
                        },
                    ))
                }),
        )
    }

    fn setup_ltx_page(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let engine_ready = backend::executable(&self.settings.ltx.engine);
        let engine_color = if engine_ready {
            theme.success
        } else {
            theme.warning
        };
        let missing_required = crate::ltx::REQUIRED_WEIGHTS
            .iter()
            .filter(|name| !backend::file(&self.settings.ltx.model.join(name)))
            .count();
        let pack_total = crate::ltx::REQUIRED_WEIGHTS.len();
        let pack_found = pack_total - missing_required;
        let pack_ready = self.settings.ltx.model.is_dir() && missing_required == 0;
        let pack_color = if pack_ready {
            theme.success
        } else if pack_found == 0 {
            theme.warning
        } else {
            theme.link
        };
        let encoder_configured = !self.settings.ltx.text_encoder.as_os_str().is_empty();
        let encoder_ready = encoder_configured && self.settings.ltx.text_encoder.is_dir();
        let encoder_color = if encoder_ready {
            theme.success
        } else if !encoder_configured {
            theme.muted_foreground
        } else {
            theme.warning
        };
        let summary = div()
            .flex()
            .gap(px(12.))
            .child(settings_summary_card(
                cx,
                IconName::Cpu,
                tr!("ltx.engine_label"),
                if engine_ready {
                    tr!("settings.engine_ready")
                } else {
                    tr!("settings.engine_missing")
                },
                engine_color,
                shown(Some(&self.settings.ltx.engine)),
            ))
            .child(settings_summary_card(
                cx,
                IconName::HardDrive,
                tr!("ltx.model_label"),
                format!("{pack_found} / {pack_total}"),
                pack_color,
                shown(Some(&self.settings.ltx.model)),
            ))
            .child(settings_summary_card(
                cx,
                IconName::FolderOpen,
                tr!("ltx.text_encoder_label"),
                if encoder_ready {
                    tr!("settings.engine_ready")
                } else if !encoder_configured {
                    tr!("ltx.hf_default")
                } else {
                    tr!("ui.missing")
                },
                encoder_color,
                if encoder_configured {
                    shown(Some(&self.settings.ltx.text_encoder))
                } else {
                    "mlx-community/gemma-3-12b-it-4bit".to_owned()
                },
            ));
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
                            IconName::Clapperboard,
                            tr!("family.ltx_video"),
                            tr!("ltx.page_help"),
                        )
                        .flex_1(),
                    )
                    .child(self.status_pill(
                        engine_ready && pack_ready,
                        if engine_ready && pack_ready {
                            tr!("studio.local")
                        } else {
                            tr!("ui.check_models")
                        },
                        cx,
                    )),
            )
            .child(summary)
            .child(self.ltx_requirements_panel(
                engine_ready,
                pack_ready,
                encoder_configured,
                encoder_ready,
                cx,
            ))
            .child(self.ltx_download_status_panel(cx))
            .child(self.ltx_model_inventory_panel(
                crate::download::LtxModelKind::Pack,
                IconName::HardDrive,
                tr!("ltx.pack_inventory"),
                tr!("ltx.pack_inventory_help"),
                cx,
            ))
            .child(self.ltx_model_inventory_panel(
                crate::download::LtxModelKind::TextEncoder,
                IconName::Sparkles,
                tr!("ltx.text_encoder_inventory"),
                tr!("ltx.text_encoder_inventory_help"),
                cx,
            ))
            .child(self.ltx_weights_checklist_panel(cx))
    }

    fn setup_upscale_page(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let models = crate::download::mlx_models();
        let total = models.len();
        let installed = models
            .iter()
            .filter(|model| {
                model
                    .files
                    .iter()
                    .all(|file| backend::file(&self.settings.models.join(&file.path)))
            })
            .count();
        let model_color = if installed == total {
            theme.success
        } else if installed == 0 {
            theme.warning
        } else {
            theme.link
        };
        let models_path = shown(Some(&self.settings.models));
        let summary = div()
            .flex()
            .gap(px(12.))
            .child(settings_summary_card(
                cx,
                IconName::Maximize2,
                tr!("ui.upscale_models"),
                format!("{installed} / {total}"),
                model_color,
                models_path.clone(),
            ))
            .child(settings_summary_card(
                cx,
                IconName::FolderOpen,
                tr!("ui.model_dir"),
                self.settings
                    .models
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .filter(|name| !name.is_empty())
                    .unwrap_or_else(|| models_path.clone()),
                theme.foreground,
                models_path,
            ));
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
                            IconName::Maximize2,
                            tr!("ui.upscale_models"),
                            tr!("ui.model_inventory_help"),
                        )
                        .flex_1(),
                    )
                    .child(badge(cx, format!("{installed} / {total}"))),
            )
            .child(summary)
            .child(self.scoped_download_status_panel("mlx/", None, cx))
            .child(self.model_inventory_panel(cx))
    }

    fn scoped_download_status_panel(
        &self,
        prefix: &'static str,
        license_button: Option<(&'static str, &'static str)>,
        cx: &Context<Self>,
    ) -> Div {
        let theme = cx.theme();
        let state = self.models.downloads.snapshot();
        let matching = state.progress.as_ref().is_some_and(|p| {
            p.path.starts_with(prefix)
                || (prefix == "ltx/" && crate::ltx::REQUIRED_WEIGHTS.contains(&p.path.as_str()))
        });
        let active = state.active && matching;
        let paused = state.paused && matching;
        let mut body = div().px(px(14.)).py(px(12.)).flex().flex_col().gap(px(9.));
        let mut controls = row().flex_wrap().gap(px(6.));
        if active {
            controls = controls
                .child(btn(
                    format!("pause-scoped-{prefix}"),
                    tr!("ui.pause_download"),
                    false,
                    cx,
                    |u, _, cx| {
                        u.models.downloads.pause();
                        cx.notify()
                    },
                ))
                .child(btn(
                    format!("cancel-scoped-{prefix}"),
                    tr!("common.cancel"),
                    false,
                    cx,
                    |u, _, cx| {
                        u.models.downloads.cancel();
                        cx.notify()
                    },
                ));
        } else if paused {
            controls = controls
                .child(btn(
                    format!("resume-scoped-{prefix}"),
                    tr!("ui.resume_download"),
                    false,
                    cx,
                    |u, _, cx| {
                        if let Err(e) = u.models.downloads.resume() {
                            u.notify_error(e);
                        }
                        cx.notify()
                    },
                ))
                .child(btn(
                    format!("cancel-scoped-{prefix}"),
                    tr!("common.cancel"),
                    false,
                    cx,
                    |u, _, cx| {
                        u.models.downloads.cancel();
                        cx.notify()
                    },
                ));
        }
        if let Some((label, url)) = license_button {
            let url = url.to_owned();
            controls = controls.child(btn(
                format!("license-scoped-{prefix}"),
                label,
                false,
                cx,
                move |_, _, _| {
                    if let Ok(mut c) = Command::new("/usr/bin/open").arg(&url).spawn() {
                        std::thread::spawn(move || {
                            let _ = c.wait();
                        });
                    }
                },
            ));
        }
        if active || paused || license_button.is_some() {
            body = body.child(controls);
        }
        let show_text = (matching || (!state.active && !state.paused)) && !state.text.is_empty();
        if show_text {
            body = body.child(label(cx, state.text));
        }
        let show_body = active || paused || license_button.is_some() || show_text;
        if !show_body {
            return div();
        }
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
                        tr!("ui.download_status"),
                        if prefix == "ltx/" {
                            tr!("ltx.download_status_help")
                        } else {
                            tr!("ui.download_status_help")
                        },
                    )),
            )
            .child(body)
    }

    fn ltx_requirements_panel(
        &self,
        engine_ready: bool,
        pack_ready: bool,
        encoder_configured: bool,
        encoder_ready: bool,
        cx: &Context<Self>,
    ) -> Div {
        let theme = cx.theme();
        let req_row = |icon_ok: bool,
                       icon_warn: bool,
                       title: &'static str,
                       badge_el: Div,
                       desc: &'static str,
                       status: &'static str,
                       action: Option<AnyElement>| {
            let color = if icon_ok {
                theme.success
            } else if icon_warn {
                theme.warning
            } else {
                theme.muted_foreground
            };
            div()
                .flex()
                .items_center()
                .gap(px(10.))
                .px(px(14.))
                .py(px(10.))
                .border_t_1()
                .border_color(theme.border)
                .child(
                    div()
                        .size(px(22.))
                        .rounded_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .flex_shrink_0()
                        .bg(color.opacity(0.12))
                        .child(glyph(
                            if icon_ok {
                                IconName::CircleCheck
                            } else if icon_warn {
                                IconName::TriangleAlert
                            } else {
                                IconName::Info
                            },
                            12.,
                            color,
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
                                .flex()
                                .items_center()
                                .gap(px(5.))
                                .child(
                                    div()
                                        .text_size(px(11.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme.foreground)
                                        .child(title),
                                )
                                .child(badge_el),
                        )
                        .child(
                            div()
                                .text_size(px(9.5))
                                .text_color(theme.muted_foreground)
                                .child(desc),
                        ),
                )
                .child(
                    div()
                        .text_size(px(9.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(color)
                        .flex_shrink_0()
                        .child(status),
                )
                .when_some(action, |r, el| r.child(el))
        };
        let pick_engine_btn = (!engine_ready).then(|| {
            btn(
                "ltx-req-open-paths",
                tr!("ltx.open_paths"),
                false,
                cx,
                |u, _, cx| {
                    u.workspace.setup_section = SetupSection::Paths;
                    cx.notify();
                },
            )
            .into_any_element()
        });
        settings_panel(cx)
            .child(div().px(px(14.)).py(px(13.)).child(settings_header(
                cx,
                IconName::Info,
                tr!("ltx.checklist_title"),
                tr!("ltx.checklist_help"),
            )))
            .child(req_row(
                engine_ready,
                !engine_ready,
                tr!("ltx.engine_label"),
                required_badge(cx, tr!("ui.required_weight")),
                tr!("ltx.checklist_engine_desc"),
                if engine_ready {
                    tr!("settings.engine_ready")
                } else {
                    tr!("settings.engine_missing")
                },
                pick_engine_btn,
            ))
            .child(req_row(
                pack_ready,
                !pack_ready,
                tr!("ltx.checklist_pack_title"),
                required_badge(cx, tr!("ui.required_pick_one")),
                tr!("ltx.checklist_pack_desc"),
                if pack_ready {
                    tr!("main.15")
                } else {
                    tr!("ui.missing")
                },
                None,
            ))
            .child(req_row(
                encoder_ready,
                encoder_configured && !encoder_ready,
                tr!("ltx.checklist_encoder_title"),
                optional_badge(cx, tr!("ui.optional_weight")),
                tr!("ltx.checklist_encoder_desc"),
                if encoder_ready {
                    tr!("main.15")
                } else if !encoder_configured {
                    tr!("ltx.hf_default")
                } else {
                    tr!("ui.missing")
                },
                None,
            ))
    }

    fn ltx_download_status_panel(&self, cx: &Context<Self>) -> Div {
        self.scoped_download_status_panel(
            "ltx/",
            Some((
                tr!("ltx.license"),
                "https://github.com/Lightricks/LTX-2/blob/main/LICENSE-2",
            )),
            cx,
        )
    }

    fn ltx_model_inventory_panel(
        &self,
        kind: crate::download::LtxModelKind,
        icon: IconName,
        title: &'static str,
        description: &'static str,
        cx: &Context<Self>,
    ) -> Div {
        let theme = cx.theme();
        let models: Vec<_> = crate::download::ltx_models()
            .into_iter()
            .filter(|model| model.kind == kind)
            .collect();
        let download_state = self.models.downloads.snapshot();
        let active = download_state.active;
        let paused = download_state.paused;
        let progress = download_state.progress;
        let total = models.len();
        let mut installed = 0usize;
        let mut grid = div().grid().grid_cols(2).gap(px(8.));
        for model in &models {
            let file_count = model.files.len();
            let installed_files = model
                .files
                .iter()
                .filter(|file| crate::backend::file(&self.settings.models.join(&file.path)))
                .count();
            let present = installed_files == file_count;
            if present {
                installed += 1;
            }
            let target_dir = self.settings.models.join("ltx").join(&model.id);
            let selected = match model.kind {
                crate::download::LtxModelKind::Pack => self.settings.ltx.model == target_dir,
                crate::download::LtxModelKind::TextEncoder => {
                    self.settings.ltx.text_encoder == target_dir
                }
            };
            let prefix = format!("ltx/{}/", model.id);
            let current_progress = progress.as_ref().filter(|p| p.path.starts_with(&prefix));
            let downloading_here = active && current_progress.is_some();
            let paused_here = paused && current_progress.is_some();
            let progress_key = if paused_here {
                "ui.download_paused"
            } else {
                "ui.download_progress"
            };
            let fraction = current_progress.map_or(0.0, |p| {
                if p.total == 0 {
                    0.0
                } else {
                    (p.downloaded as f32 / p.total as f32).clamp(0.0, 1.0)
                }
            });
            let total_bytes: u64 = model.files.iter().map(|file| file.bytes).sum();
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
            let model_id = model.id.clone();
            let use_id = model.id.clone();
            grid = grid.child(
                div()
                    .min_w_0()
                    .rounded(px(6.))
                    .border_1()
                    .border_color(if selected {
                        theme.link.opacity(0.55)
                    } else {
                        theme.border
                    })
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
                                    .flex()
                                    .items_center()
                                    .gap(px(4.))
                                    .child(
                                        div()
                                            .min_w_0()
                                            .text_size(px(10.))
                                            .text_color(theme.foreground)
                                            .truncate()
                                            .child(model.name.clone()),
                                    )
                                    .child(match model.kind {
                                        crate::download::LtxModelKind::Pack => {
                                            required_badge(cx, tr!("ui.required_pick_one"))
                                        }
                                        crate::download::LtxModelKind::TextEncoder => {
                                            optional_badge(cx, tr!("ui.optional_weight"))
                                        }
                                    })
                                    .when(model.id == "ltx-2.3-mlx-q4", |p| {
                                        p.child(badge(cx, tr!("ui.recommended")))
                                    })
                                    .when(selected, |p| p.child(badge(cx, tr!("ui.in_use")))),
                            )
                            .child(
                                div()
                                    .text_size(px(9.5))
                                    .text_color(theme.muted_foreground)
                                    .child(format!(
                                        "{installed_files}/{file_count} · {:.2} GB · ltx/{}",
                                        total_bytes as f64 / 1e9,
                                        model.id
                                    )),
                            )
                            .child(
                                div()
                                    .text_size(px(9.))
                                    .text_color(theme.muted_foreground)
                                    .line_clamp(2)
                                    .child(ltx_description(&model.id)),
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
                                                    progress_key,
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
                            } else if downloading_here {
                                tr!("ui.downloading")
                            } else if paused_here {
                                tr!("ui.download_paused_label")
                            } else {
                                tr!("ui.missing")
                            }),
                    )
                    .when(present && !selected, |p| {
                        p.child(btn(
                            format!("use-ltx-model-{}", model.id),
                            tr!("ui.use_model"),
                            false,
                            cx,
                            move |u, _, cx| u.use_ltx_model(&use_id, cx),
                        ))
                    })
                    .when(downloading_here, |p| {
                        p.child(btn(
                            format!("pause-ltx-download-{}", model.id),
                            tr!("ui.pause_download"),
                            false,
                            cx,
                            |u, _, cx| {
                                u.models.downloads.pause();
                                cx.notify()
                            },
                        ))
                    })
                    .when(paused_here, |p| {
                        p.child(btn(
                            format!("resume-ltx-download-{}", model.id),
                            tr!("ui.resume_download"),
                            false,
                            cx,
                            |u, _, cx| {
                                if let Err(e) = u.models.downloads.resume() {
                                    u.notify_error(e);
                                }
                                cx.notify()
                            },
                        ))
                    })
                    .when(!present && !downloading_here && !paused_here, |p| {
                        p.child(btn(
                            format!("download-ltx-model-{}", model.id),
                            tr!("ui.download"),
                            false,
                            cx,
                            move |u, _, cx| u.download_ltx_model(&model_id, cx),
                        ))
                    })
                    .when(current_progress.is_some(), |p| {
                        p.child(btn(
                            format!("cancel-ltx-download-{}", model.id),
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
        let ratio = if total == 0 {
            0.0
        } else {
            installed as f32 / total as f32
        };
        let progress_color = if installed == total {
            theme.success
        } else {
            theme.link
        };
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
                            .child(settings_header(cx, icon, title, description).flex_1())
                            .child(badge(cx, format!("{installed} / {total}"))),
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

    fn ltx_weights_checklist_panel(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let files = crate::ltx::REQUIRED_WEIGHTS;
        let active_pack = self.active_ltx_pack();
        let download_state = self.models.downloads.snapshot();
        let active = download_state.active;
        let paused = download_state.paused;
        let progress = download_state.progress;
        let total = files.len();
        let mut found = 0usize;
        let mut grid = div().grid().grid_cols(2).gap(px(8.));
        for name in files {
            let size = self
                .settings
                .ltx
                .model
                .join(name)
                .metadata()
                .ok()
                .filter(|m| m.is_file() && m.len() > 0)
                .map(|m| m.len());
            let present = size.is_some();
            if present {
                found += 1;
            }
            let pack_entry = active_pack.as_ref().and_then(|pack| {
                pack.files
                    .iter()
                    .find(|file| file.path == format!("ltx/{}/{name}", pack.id))
            });
            let current_progress = progress
                .as_ref()
                .filter(|p| p.path == name || pack_entry.is_some_and(|entry| p.path == entry.path));
            let downloading_here = active && current_progress.is_some();
            let paused_here = paused && current_progress.is_some();
            let progress_key = if paused_here {
                "ui.download_paused"
            } else {
                "ui.download_progress"
            };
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
            let details = size.map_or_else(
                || {
                    pack_entry.map_or_else(
                        || "—".to_owned(),
                        |entry| format!("{:.2} GB", entry.bytes as f64 / 1e9),
                    )
                },
                |bytes| format!("{:.2} GB", bytes as f64 / 1e9),
            );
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
                                    .flex()
                                    .items_center()
                                    .gap(px(4.))
                                    .child(
                                        div()
                                            .min_w_0()
                                            .text_size(px(10.))
                                            .text_color(theme.foreground)
                                            .truncate()
                                            .child(name),
                                    )
                                    .child(required_badge(cx, tr!("ui.required_weight"))),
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
                                                    progress_key,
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
                            } else if downloading_here {
                                tr!("ui.downloading")
                            } else if paused_here {
                                tr!("ui.download_paused_label")
                            } else {
                                tr!("ui.missing")
                            }),
                    )
                    .when(downloading_here, |p| {
                        p.child(btn(
                            format!("pause-ltx-file-{name}"),
                            tr!("ui.pause_download"),
                            false,
                            cx,
                            |u, _, cx| {
                                u.models.downloads.pause();
                                cx.notify()
                            },
                        ))
                    })
                    .when(paused_here, |p| {
                        p.child(btn(
                            format!("resume-ltx-file-{name}"),
                            tr!("ui.resume_download"),
                            false,
                            cx,
                            |u, _, cx| {
                                if let Err(e) = u.models.downloads.resume() {
                                    u.notify_error(e);
                                }
                                cx.notify()
                            },
                        ))
                    })
                    .when(
                        !present && !downloading_here && !paused_here && pack_entry.is_some(),
                        |p| {
                            p.child(btn(
                                format!("download-ltx-file-{name}"),
                                tr!("ui.download"),
                                false,
                                cx,
                                move |u, _, cx| u.download_ltx_file(name, cx),
                            ))
                        },
                    )
                    .when(current_progress.is_some(), |p| {
                        p.child(btn(
                            format!("cancel-ltx-file-{name}"),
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
                                    IconName::CircleCheck,
                                    tr!("ltx.required_files"),
                                    tr!("ltx.required_files_help"),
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
                move |u, w, cx| u.choose(slot, w, cx),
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

    fn settings_mirror_row(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        div()
            .flex()
            .items_center()
            .gap(px(10.))
            .px(px(14.))
            .py(px(11.))
            .border_t_1()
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
                    .child(glyph(IconName::Download, 14., theme.muted_foreground)),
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
                            .child(tr!("studio.download_mirror")),
                    )
                    .child(
                        div()
                            .text_size(px(10.))
                            .line_clamp(2)
                            .text_color(theme.muted_foreground)
                            .child(tr!("studio.download_mirror_help")),
                    ),
            )
            .child(btn(
                "download-mirror",
                if self.settings.hf_mirror {
                    tr!("ui.on")
                } else {
                    tr!("ui.off")
                },
                self.settings.hf_mirror,
                cx,
                |u, _, cx| {
                    u.settings.hf_mirror = !u.settings.hf_mirror;
                    u.models.downloads.set_mirror(u.settings.hf_mirror);
                    u.persist_settings(cx);
                    cx.notify();
                },
            ))
    }

    fn weight_inventory_panel(
        &self,
        inventory: &[(&'static str, Option<u64>)],
        found: usize,
        required: &[&'static str],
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
        let active = download_state.active;
        let paused = download_state.paused;
        let progress = download_state.progress;
        let mut grid = div().grid().grid_cols(2).gap(px(8.));
        for (path, size) in inventory {
            let path = *path;
            let required = required.contains(&path);
            let name = weight_display_name(path);
            let folder = path.rsplit_once('/').map_or("", |(folder, _)| folder);
            let present = size.is_some();
            let current_progress = progress.as_ref().filter(|p| p.path == path);
            let downloading_here = active && current_progress.is_some();
            let paused_here = paused && current_progress.is_some();
            let progress_key = if paused_here {
                "ui.download_paused"
            } else {
                "ui.download_progress"
            };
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
                                    .flex()
                                    .items_center()
                                    .gap(px(4.))
                                    .child(
                                        div()
                                            .min_w_0()
                                            .text_size(px(10.))
                                            .text_color(theme.foreground)
                                            .truncate()
                                            .child(name),
                                    )
                                    .child(if required {
                                        required_badge(cx, tr!("ui.required_weight"))
                                    } else {
                                        optional_badge(cx, tr!("ui.optional_weight"))
                                    }),
                            )
                            .child(
                                div()
                                    .text_size(px(9.5))
                                    .text_color(theme.muted_foreground)
                                    .child(details),
                            )
                            .child(
                                div()
                                    .text_size(px(9.))
                                    .text_color(theme.muted_foreground)
                                    .line_clamp(2)
                                    .child(weight_description(path)),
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
                                                    progress_key,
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
                            } else if downloading_here {
                                tr!("ui.downloading")
                            } else if paused_here {
                                tr!("ui.download_paused_label")
                            } else {
                                tr!("ui.missing")
                            }),
                    )
                    .when(downloading_here, |p| {
                        p.child(btn(
                            format!("pause-weight-download-{path}"),
                            tr!("ui.pause_download"),
                            false,
                            cx,
                            |u, _, cx| {
                                u.models.downloads.pause();
                                cx.notify()
                            },
                        ))
                    })
                    .when(paused_here, |p| {
                        p.child(btn(
                            format!("resume-weight-download-{path}"),
                            tr!("ui.resume_download"),
                            false,
                            cx,
                            |u, _, cx| {
                                if let Err(e) = u.models.downloads.resume() {
                                    u.notify_error(e);
                                }
                                cx.notify()
                            },
                        ))
                    })
                    .when(
                        !present
                            && !downloading_here
                            && !paused_here
                            && catalog.iter().any(|entry| entry.path == path),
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
    fn model_inventory_panel(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let models = crate::download::mlx_models();
        let download_state = self.models.downloads.snapshot();
        let active = download_state.active;
        let paused = download_state.paused;
        let progress = download_state.progress;
        let total = models.len();
        let mut installed = 0usize;
        let mut grid = div().grid().grid_cols(2).gap(px(8.));
        for model in &models {
            let file_count = model.files.len();
            let installed_files = model
                .files
                .iter()
                .filter(|file| crate::backend::file(&self.settings.models.join(&file.path)))
                .count();
            let present = installed_files == file_count;
            if present {
                installed += 1;
            }
            let prefix = format!("mlx/{}/", model.id);
            let current_progress = progress.as_ref().filter(|p| p.path.starts_with(&prefix));
            let downloading_here = active && current_progress.is_some();
            let paused_here = paused && current_progress.is_some();
            let progress_key = if paused_here {
                "ui.download_paused"
            } else {
                "ui.download_progress"
            };
            let fraction = current_progress.map_or(0.0, |p| {
                if p.total == 0 {
                    0.0
                } else {
                    (p.downloaded as f32 / p.total as f32).clamp(0.0, 1.0)
                }
            });
            let total_bytes: u64 = model.files.iter().map(|file| file.bytes).sum();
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
            let model_id = model.id.clone();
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
                                    .flex()
                                    .items_center()
                                    .gap(px(4.))
                                    .child(
                                        div()
                                            .min_w_0()
                                            .text_size(px(10.))
                                            .text_color(theme.foreground)
                                            .truncate()
                                            .child(model.name.clone()),
                                    )
                                    .child(optional_badge(cx, tr!("ui.optional_weight"))),
                            )
                            .child(
                                div()
                                    .text_size(px(9.5))
                                    .text_color(theme.muted_foreground)
                                    .child(format!(
                                        "{installed_files}/{file_count} · {:.2} GB · mlx/{}",
                                        total_bytes as f64 / 1e9,
                                        model.id
                                    )),
                            )
                            .child(
                                div()
                                    .text_size(px(9.))
                                    .text_color(theme.muted_foreground)
                                    .line_clamp(2)
                                    .child(mlx_description(&model.id)),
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
                                                    progress_key,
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
                            } else if downloading_here {
                                tr!("ui.downloading")
                            } else if paused_here {
                                tr!("ui.download_paused_label")
                            } else {
                                tr!("ui.missing")
                            }),
                    )
                    .when(downloading_here, |p| {
                        p.child(btn(
                            format!("pause-model-download-{}", model.id),
                            tr!("ui.pause_download"),
                            false,
                            cx,
                            |u, _, cx| {
                                u.models.downloads.pause();
                                cx.notify()
                            },
                        ))
                    })
                    .when(paused_here, |p| {
                        p.child(btn(
                            format!("resume-model-download-{}", model.id),
                            tr!("ui.resume_download"),
                            false,
                            cx,
                            |u, _, cx| {
                                if let Err(e) = u.models.downloads.resume() {
                                    u.notify_error(e);
                                }
                                cx.notify()
                            },
                        ))
                    })
                    .when(!present && !downloading_here && !paused_here, |p| {
                        p.child(btn(
                            format!("download-model-{}", model.id),
                            tr!("ui.download"),
                            false,
                            cx,
                            move |u, _, cx| u.download_model(&model_id, cx),
                        ))
                    })
                    .when(current_progress.is_some(), |p| {
                        p.child(btn(
                            format!("cancel-model-download-{}", model.id),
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
        let ratio = if total == 0 {
            0.0
        } else {
            installed as f32 / total as f32
        };
        let progress_color = if installed == total {
            theme.success
        } else {
            theme.link
        };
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
                                    IconName::Sparkles,
                                    tr!("ui.model_inventory"),
                                    tr!("ui.model_inventory_help"),
                                )
                                .flex_1(),
                            )
                            .child(badge(cx, format!("{installed} / {total}"))),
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

    fn lora_inventory_panel(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let models = crate::download::lora_models();
        let state = self.models.downloads.snapshot();
        let active = state.active;
        let paused = state.paused;
        let progress = state.progress;
        let total = models.len();
        let mut installed = 0usize;
        let mut grid = div().grid().grid_cols(2).gap(px(8.));
        for model in &models {
            let ready = model
                .files
                .iter()
                .all(|file| crate::backend::file(&self.settings.models.join(&file.path)));
            if ready {
                installed += 1;
            }
            let current_progress = progress
                .as_ref()
                .filter(|p| model.files.iter().any(|file| file.path == p.path));
            let downloading_here = active && current_progress.is_some();
            let paused_here = paused && current_progress.is_some();
            let progress_key = if paused_here {
                "ui.download_paused"
            } else {
                "ui.download_progress"
            };
            let fraction = current_progress.map_or(0.0, |p| {
                if p.total == 0 {
                    0.0
                } else {
                    (p.downloaded as f32 / p.total as f32).clamp(0.0, 1.0)
                }
            });
            let total_bytes: u64 = model.files.iter().map(|file| file.bytes).sum();
            let icon_color = if ready { theme.success } else { theme.warning };
            let status_color = if ready {
                theme.success
            } else {
                theme.muted_foreground
            };
            let model_id = model.id.clone();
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
                                if ready {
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
                                    .flex()
                                    .items_center()
                                    .gap(px(4.))
                                    .child(
                                        div()
                                            .min_w_0()
                                            .text_size(px(10.))
                                            .text_color(theme.foreground)
                                            .truncate()
                                            .child(model.name.clone()),
                                    )
                                    .child(optional_badge(cx, tr!("ui.optional_weight"))),
                            )
                            .child(
                                div()
                                    .text_size(px(9.5))
                                    .text_color(theme.muted_foreground)
                                    .child(format!(
                                        "{:.2} GB · {} · {}",
                                        total_bytes as f64 / 1e9,
                                        model.files.first().map_or("", |file| file.path.as_str()),
                                        tr!("ui.lora_trigger", model.trigger.clone())
                                    )),
                            )
                            .child(
                                div()
                                    .text_size(px(9.))
                                    .text_color(theme.muted_foreground)
                                    .line_clamp(2)
                                    .child(tr!("guide.modelroles.lora_desc")),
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
                                                    progress_key,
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
                            .child(if ready {
                                tr!("main.15")
                            } else if downloading_here {
                                tr!("ui.downloading")
                            } else if paused_here {
                                tr!("ui.download_paused_label")
                            } else {
                                tr!("ui.missing")
                            }),
                    )
                    .when(downloading_here, |p| {
                        p.child(btn(
                            format!("pause-lora-download-{}", model.id),
                            tr!("ui.pause_download"),
                            false,
                            cx,
                            |u, _, cx| {
                                u.models.downloads.pause();
                                cx.notify()
                            },
                        ))
                    })
                    .when(paused_here, |p| {
                        p.child(btn(
                            format!("resume-lora-download-{}", model.id),
                            tr!("ui.resume_download"),
                            false,
                            cx,
                            |u, _, cx| {
                                if let Err(e) = u.models.downloads.resume() {
                                    u.notify_error(e);
                                }
                                cx.notify()
                            },
                        ))
                    })
                    .when(!ready && !downloading_here && !paused_here, |p| {
                        p.child(btn(
                            format!("download-lora-{}", model.id),
                            tr!("ui.download"),
                            false,
                            cx,
                            move |u, _, cx| u.download_lora(&model_id, cx),
                        ))
                    })
                    .when(current_progress.is_some(), |p| {
                        p.child(btn(
                            format!("cancel-lora-download-{}", model.id),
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
        let ratio = if total == 0 {
            0.0
        } else {
            installed as f32 / total as f32
        };
        let progress_color = if installed == total {
            theme.success
        } else {
            theme.link
        };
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
                                    IconName::Sparkles,
                                    tr!("ui.lora_inventory"),
                                    tr!("ui.lora_inventory_help"),
                                )
                                .flex_1(),
                            )
                            .child(badge(cx, format!("{installed} / {total}"))),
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
    pub(super) fn download_lora(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(model) = crate::download::lora_models()
            .into_iter()
            .find(|model| model.id == id)
        else {
            return;
        };
        match crate::download::plan_entries(&self.settings.models, &model.files) {
            Ok(v) if v.is_empty() => self.notify_notice(tr!("ui.download_ready")),
            Ok(v) => {
                self.models.download_review = None;
                match self.models.downloads.start(self.settings.models.clone(), v) {
                    Ok(()) => {
                        if self.form.supports_lora() {
                            self.form.lora = model
                                .files
                                .first()
                                .map(|file| self.settings.models.join(&file.path));
                            self.form.lora_enabled = false;
                        }
                    }
                    Err(e) => self.notify_error(e),
                }
            }
            Err(e) => self.notify_error(e),
        }
        cx.notify()
    }
    fn active_ltx_pack(&self) -> Option<crate::download::LtxModel> {
        let packs: Vec<_> = crate::download::ltx_models()
            .into_iter()
            .filter(|m| m.kind == crate::download::LtxModelKind::Pack)
            .collect();
        packs
            .iter()
            .find(|m| self.settings.ltx.model == self.settings.models.join("ltx").join(&m.id))
            .cloned()
            .or_else(|| packs.into_iter().find(|m| m.id == "ltx-2.3-mlx-q4"))
    }
    pub(super) fn download_ltx_file(&mut self, name: &str, cx: &mut Context<Self>) {
        let Some(pack) = self.active_ltx_pack() else {
            return;
        };
        let Some(mut entry) = pack
            .files
            .iter()
            .find(|file| file.path == format!("ltx/{}/{name}", pack.id))
            .cloned()
        else {
            return;
        };
        let default_pack_dir = self.settings.models.join("ltx").join(&pack.id);
        let custom_dir = !self.settings.ltx.model.as_os_str().is_empty()
            && self.settings.ltx.model.is_absolute()
            && self.settings.ltx.model != default_pack_dir;
        let root = if custom_dir {
            entry.path = name.to_owned();
            self.settings.ltx.model.clone()
        } else {
            self.settings.models.clone()
        };
        match crate::download::plan_entries(&root, &[entry]) {
            Ok(v) if v.is_empty() => self.notify_notice(tr!("ui.download_ready")),
            Ok(v) => {
                self.models.download_review = None;
                match self.models.downloads.start(root, v) {
                    Ok(()) => {
                        if !custom_dir && self.settings.ltx.model.as_os_str().is_empty() {
                            self.apply_ltx_model_path(&pack, default_pack_dir, cx);
                        }
                    }
                    Err(e) => self.notify_error(e),
                }
            }
            Err(e) => self.notify_error(e),
        }
        cx.notify();
    }
    pub(super) fn download_ltx_model(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(model) = crate::download::ltx_models()
            .into_iter()
            .find(|model| model.id == id)
        else {
            return;
        };
        let target_dir = self.settings.models.join("ltx").join(&model.id);
        match crate::download::plan_ltx_model(&self.settings.models, &model) {
            Ok(v) if v.is_empty() => {
                self.apply_ltx_model_path(&model, target_dir, cx);
                self.notify_notice(tr!("ui.download_ready"));
            }
            Ok(v) => {
                self.models.download_review = None;
                self.models.pending_ltx_import = Some((model.clone(), target_dir));
                if let Err(e) = self.models.downloads.start(self.settings.models.clone(), v) {
                    self.models.pending_ltx_import = None;
                    self.notify_error(e);
                }
            }
            Err(e) => self.notify_error(e),
        }
        cx.notify();
    }
    pub(super) fn use_ltx_model(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(model) = crate::download::ltx_models()
            .into_iter()
            .find(|model| model.id == id)
        else {
            return;
        };
        let target_dir = self.settings.models.join("ltx").join(&model.id);
        self.apply_ltx_model_path(&model, target_dir, cx);
        cx.notify();
    }
    fn apply_ltx_model_path(
        &mut self,
        model: &crate::download::LtxModel,
        dir: PathBuf,
        cx: &mut Context<Self>,
    ) {
        match model.kind {
            crate::download::LtxModelKind::Pack => self.settings.ltx.model = dir,
            crate::download::LtxModelKind::TextEncoder => self.settings.ltx.text_encoder = dir,
        }
        self.persist_settings(cx);
    }
    pub(super) fn download_model(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(model) = crate::download::mlx_models()
            .into_iter()
            .find(|model| model.id == id)
        else {
            return;
        };
        let mode = model.mode;
        match crate::download::plan_model(&self.settings.models, &model) {
            Ok(v) if v.is_empty() => {
                self.notify_notice(tr!("ui.download_ready"));
                if self.form.mode == mode || self.form.workflow.post_upscale == Some(mode) {
                    self.form.workflow.weights =
                        Some(self.settings.models.join("mlx").join(&model.id));
                }
            }
            Ok(v) => {
                self.models.download_review = None;
                self.models.pending_mlx_import = Some((
                    model.clone(),
                    self.settings.models.join("mlx").join(&model.id),
                ));
                if let Err(e) = self.models.downloads.start(self.settings.models.clone(), v) {
                    self.models.pending_mlx_import = None;
                    self.notify_error(e);
                } else if self.form.mode == mode || self.form.workflow.post_upscale == Some(mode) {
                    self.form.workflow.weights =
                        Some(self.settings.models.join("mlx").join(&model.id));
                }
            }
            Err(e) => self.notify_error(e),
        }
        cx.notify()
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
        let paused = state.paused;
        let msg = state.text;
        let mut body = div().px(px(14.)).py(px(12.)).flex().flex_col().gap(px(9.));
        if active {
            body = body.child(
                row()
                    .flex_wrap()
                    .child(btn(
                        "pause-download",
                        tr!("ui.pause_download"),
                        false,
                        cx,
                        |u, _, cx| {
                            u.models.downloads.pause();
                            cx.notify()
                        },
                    ))
                    .child(btn(
                        "cancel-download",
                        tr!("common.cancel"),
                        false,
                        cx,
                        |u, _, cx| {
                            u.models.downloads.cancel();
                            cx.notify()
                        },
                    )),
            );
        } else if paused {
            body = body.child(
                row()
                    .flex_wrap()
                    .child(btn(
                        "resume-download",
                        tr!("ui.resume_download"),
                        false,
                        cx,
                        |u, _, cx| {
                            if let Err(e) = u.models.downloads.resume() {
                                u.notify_error(e);
                            }
                            cx.notify()
                        },
                    ))
                    .child(btn(
                        "cancel-download",
                        tr!("common.cancel"),
                        false,
                        cx,
                        |u, _, cx| {
                            u.models.downloads.cancel();
                            cx.notify()
                        },
                    )),
            );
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
        }
        let profile = match self.form.mode {
            Mode::TextVideo | Mode::FirstLast | Mode::LongClip if self.form.fast => Some("fasth3"),
            Mode::TextVideo if !self.form.fast => Some("h3"),
            Mode::ViggleSwap if self.form.workflow.viggle_edit => Some("edit"),
            Mode::ViggleSwap => Some("swap"),
            _ => None,
        };
        if !active
            && !paused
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
        if self.models.verifying_weights
            && let Some(profile) = profile
        {
            body = body.child(label(
                cx,
                tr!(
                    "state.verifying",
                    @profile = profile,
                    self.settings.models.display()
                ),
            ));
        } else if let Some(result) = &self.models.verify_result {
            body = body.child(label(cx, result.clone()));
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
                        tr!("ui.download_status"),
                        tr!("ui.download_status_help"),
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

    #[test]
    fn every_weight_inventory_file_has_a_readable_display_name() {
        for path in super::WEIGHT_INVENTORY {
            let name = super::weight_display_name(path);
            assert!(!name.is_empty());
            assert_ne!(name, path.rsplit('/').next().unwrap(), "{path}");
        }
    }

    #[test]
    fn every_inventory_item_has_a_description() {
        for path in super::WEIGHT_INVENTORY {
            assert!(!super::weight_description(path).is_empty(), "{path}");
        }
        for model in crate::download::mlx_models() {
            assert!(
                !super::mlx_description(&model.id).is_empty(),
                "{}",
                model.id
            );
        }
        for model in crate::download::ltx_models() {
            assert!(
                !super::ltx_description(&model.id).is_empty(),
                "{}",
                model.id
            );
        }
        assert!(!tr!("guide.modelroles.lora_desc").is_empty());
    }
}
