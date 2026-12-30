use super::components::*;
use super::*;
use gpui_kit::{assets::IconName, component::ActiveTheme, prelude::FluentBuilder};

mod downloads;
mod inventory;
mod setup;

const WEIGHT_INVENTORY: [&str; 14] = [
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
    backend::FAST_V2,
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
        backend::FAST_V2 => tr!("guide.modelroles.fast_v2").to_owned(),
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
        backend::FAST_V2 => tr!("guide.modelroles.fast_v2_desc"),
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
        let engine_path = if on_setup {
            match self.workspace.setup_section {
                SetupSection::LtxVideo => &self.settings.ltx.engine,
                SetupSection::Wan22 => &self.settings.wan.engine,
                SetupSection::HunyuanVideo => &self.settings.hunyuan.engine,
                _ => &self.settings.engine,
            }
        } else {
            match self.settings.family {
                ModelFamily::LtxVideo => &self.settings.ltx.engine,
                ModelFamily::Wan22 => &self.settings.wan.engine,
                ModelFamily::HunyuanVideo15 => &self.settings.hunyuan.engine,
                ModelFamily::H3 => &self.settings.engine,
            }
        };
        let engine_ready = backend::executable(engine_path);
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
                            .child(shown(Some(engine_path))),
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
