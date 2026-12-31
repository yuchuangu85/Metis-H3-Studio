use super::*;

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

impl Studio {
    pub(super) fn setup_tabs(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let snapshot = &self.models.snapshot.view;
        let h3_total = snapshot.required.len();
        let h3_found = snapshot.required_found;
        let (ltx_found, ltx_total) = (usize::from(snapshot.ltx_ready), 1);
        let wan_ready = snapshot.wan_ready;
        let hunyuan_ready = snapshot.hunyuan_ready;
        let mlx_total = snapshot.mlx.len();
        let mlx_found = snapshot.mlx_found;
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
                        "setup-tab-wan",
                        IconName::Clapperboard,
                        tr!("family.wan22"),
                        Some(format!("{}/1", usize::from(wan_ready))),
                        self.workspace.setup_section == SetupSection::Wan22,
                        cx,
                        |u, _, _, cx| {
                            u.workspace.setup_section = SetupSection::Wan22;
                            cx.notify();
                        },
                    ))
                    .child(setup_tab_item(
                        "setup-tab-hunyuan",
                        IconName::Film,
                        tr!("family.hunyuan_video"),
                        Some(format!("{}/1", usize::from(hunyuan_ready))),
                        self.workspace.setup_section == SetupSection::HunyuanVideo,
                        cx,
                        |u, _, _, cx| {
                            u.workspace.setup_section = SetupSection::HunyuanVideo;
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
    pub(super) fn setup(&self, cx: &Context<Self>) -> Div {
        match self.workspace.setup_section {
            SetupSection::Paths => self.setup_paths_page(cx),
            SetupSection::MiniMaxH3 => self.setup_h3_page(cx),
            SetupSection::LtxVideo => self.setup_ltx_page(cx),
            SetupSection::Wan22 => self.setup_wan_page(cx),
            SetupSection::HunyuanVideo => self.setup_hunyuan_page(cx),
            SetupSection::Upscale => self.setup_upscale_page(cx),
        }
    }

    pub(super) fn status_pill(&self, ready: bool, text: &'static str, cx: &Context<Self>) -> Div {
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
}
