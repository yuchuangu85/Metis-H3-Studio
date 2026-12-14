use gpui_kit::{assets::IconName, component::ActiveTheme, prelude::FluentBuilder};

use super::*;
use crate::queue::Job;

const SIDEBAR_WIDTH: f32 = 184.;
const BODY_PADDING: f32 = 12.;
const BODY_TOP: f32 = 8.;
const PAGE_GAP: f32 = 8.;
const BUTTON_HEIGHT: f32 = 28.;
const INSPECTOR_WIDTH: f32 = 362.;
const SPLIT_AT: f32 = 1140.;
const GALLERY_GAP: f32 = 10.;
const GALLERY_TARGET_WIDTH: f32 = 224.;

fn gallery_columns(window_width: f32) -> u16 {
    let available = window_width - SIDEBAR_WIDTH - 2. * BODY_PADDING;
    (((available + GALLERY_GAP) / (GALLERY_TARGET_WIDTH + GALLERY_GAP)).floor() as u16).max(3)
}
fn col() -> Div {
    div().flex().flex_col().gap_2()
}
fn row() -> Div {
    div().flex().items_center().gap_1()
}
fn card(cx: &Context<Studio>) -> Div {
    col()
        .p_3()
        .rounded_lg()
        .bg(cx.theme().group_box)
        .border_1()
        .border_color(cx.theme().border)
}
fn label(cx: &Context<Studio>, t: impl Into<SharedString>) -> Div {
    div()
        .text_sm()
        .text_color(cx.theme().muted_foreground)
        .child(t.into())
}
fn title(t: &'static str) -> Div {
    div().text_2xl().font_weight(FontWeight::SEMIBOLD).child(t)
}

fn page_header(cx: &Context<Studio>, detail: impl Into<SharedString>) -> Div {
    div()
        .pb_3()
        .border_b_1()
        .border_color(cx.theme().border)
        .child(label(cx, detail))
}

fn section_heading(cx: &Context<Studio>, icon: IconName, name: &'static str) -> Div {
    row()
        .min_w_0()
        .child(glyph(icon, 16., cx.theme().link))
        .child(div().font_weight(FontWeight::SEMIBOLD).child(name))
}

fn badge(cx: &Context<Studio>, text: impl Into<SharedString>) -> Div {
    div()
        .px_2()
        .py_1()
        .text_xs()
        .rounded_md()
        .bg(cx.theme().button_secondary)
        .text_color(cx.theme().muted_foreground)
        .child(text.into())
}

fn empty_state(
    cx: &Context<Studio>,
    icon: IconName,
    name: &'static str,
    description: &'static str,
) -> Div {
    card(cx)
        .items_center()
        .justify_center()
        .min_h(px(210.))
        .child(
            div()
                .size(px(44.))
                .rounded_lg()
                .flex()
                .items_center()
                .justify_center()
                .bg(cx.theme().button_secondary)
                .child(glyph(icon, 22., cx.theme().link)),
        )
        .child(
            div()
                .text_lg()
                .font_weight(FontWeight::SEMIBOLD)
                .child(name),
        )
        .child(label(cx, description).text_center())
}

fn btn(
    id: impl Into<SharedString>,
    text: impl Into<SharedString>,
    on: bool,
    cx: &Context<Studio>,
    f: impl Fn(&mut Studio, &mut Window, &mut Context<Studio>) + 'static,
) -> impl IntoElement {
    let theme = cx.theme();
    let hover = if on {
        theme.button_primary_hover
    } else {
        theme.button_secondary_hover
    };
    div()
        .id(id.into())
        .h(px(BUTTON_HEIGHT))
        .px_3()
        .rounded_md()
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .text_sm()
        .bg(if on {
            theme.button_primary
        } else {
            theme.button_secondary
        })
        .text_color(if on {
            theme.button_primary_foreground
        } else {
            theme.button_secondary_foreground
        })
        .hover(move |s| s.bg(hover))
        .on_click(cx.listener(move |u, _, w, cx| f(u, w, cx)))
        .child(text.into())
}
fn num(cx: &Context<Studio>, name: &'static str, f: &Entity<InputState>) -> Div {
    col()
        .w(px(106.))
        .gap_1()
        .child(label(cx, name))
        .child(Input::new(f))
}
fn glyph(name: IconName, size: f32, color: Hsla) -> Svg {
    svg()
        .path(name.path())
        .size(px(size))
        .text_color(color)
        .flex_shrink_0()
}

fn theme_sample(dark: bool) -> Div {
    use super::appearance::{DARK_PANEL, DARK_SIDEBAR, DARK_SURFACE};
    let (surface, rail, panel, ink) = if dark {
        (DARK_SURFACE, DARK_SIDEBAR, DARK_PANEL, 0x7590a7)
    } else {
        (0xffffff, 0xe6edf4, 0xf2f5f8, 0x8a9eb0)
    };
    div()
        .min_w_0()
        .h_full()
        .flex_1()
        .bg(rgb(surface))
        .flex()
        .child(div().w(px(10.)).h_full().bg(rgb(rail)))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .flex_1()
                .px(px(6.))
                .py(px(5.))
                .child(div().w_full().h(px(2.)).rounded_sm().bg(rgb(ink)))
                .child(div().w_full().flex_1().rounded_sm().bg(rgb(panel))),
        )
}

fn appearance_option(
    mode: Appearance,
    name: &'static str,
    selected: bool,
    cx: &Context<Studio>,
) -> impl IntoElement {
    let theme = cx.theme();
    let foreground = if selected {
        theme.button_primary_foreground
    } else {
        theme.foreground
    };
    let (icon, show_dark, show_light) = match mode {
        Appearance::Dark => (IconName::Moon, true, false),
        Appearance::Light => (IconName::Sun, false, true),
        Appearance::System => (IconName::Monitor, true, true),
    };
    let preview = div()
        .flex()
        .w_full()
        .h(px(38.))
        .border_1()
        .border_color(theme.border)
        .rounded_md()
        .overflow_hidden()
        .when(show_dark, |p| p.child(theme_sample(true)))
        .when(show_light, |p| p.child(theme_sample(false)));
    col()
        .id(format!("appearance-{mode:?}"))
        .gap_2()
        .p_2()
        .w(px(156.))
        .cursor_pointer()
        .rounded_lg()
        .border_1()
        .border_color(if selected {
            theme.button_primary_hover
        } else {
            theme.border
        })
        .bg(if selected {
            theme.button_primary
        } else {
            theme.background
        })
        .text_color(foreground)
        .hover(|s| s.border_color(theme.link))
        .on_click(cx.listener(move |u, _, w, cx| u.set_appearance(mode, w, cx)))
        .child(
            row()
                .h(px(20.))
                .text_sm()
                .child(glyph(icon, 16., foreground))
                .child(div().flex_1().child(name))
                .when(selected, |p| {
                    p.child(glyph(IconName::Check, 14., foreground))
                }),
        )
        .child(preview)
}

impl Studio {
    fn choose_row(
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
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .truncate()
                    .child(val),
            )
    }
    fn preferences(&self, cx: &Context<Self>) -> Div {
        let modes = row().flex_wrap().children(
            [
                (Appearance::Dark, tr!("ui.dark")),
                (Appearance::Light, tr!("ui.light")),
                (Appearance::System, tr!("ui.system_appearance")),
            ]
            .into_iter()
            .map(|(mode, name)| appearance_option(mode, name, self.appearance == mode, cx)),
        );
        col()
            .gap(px(PAGE_GAP))
            .child(page_header(cx, tr!("studio.settings")))
            .child(
                card(cx)
                    .child(tr!("ui.appearance"))
                    .child(label(cx, tr!("ui.appearance_help")))
                    .child(modes),
            )
            .child({
                let mut languages = row().flex_wrap();
                for (id, name) in crate::i18n::available() {
                    languages = languages.child(btn(
                        format!("locale-{id}"),
                        name,
                        crate::i18n::current() == id,
                        cx,
                        move |u, w, cx| u.set_language(id, w, cx),
                    ));
                }
                card(cx)
                    .child(
                        row()
                            .child(glyph(IconName::Languages, 18., cx.theme().foreground))
                            .child(tr!("locale.settings")),
                    )
                    .child(label(cx, tr!("locale.help")))
                    .child(languages)
            })
    }

    fn guide(&self, cx: &Context<Self>) -> Div {
        let sections = super::guide::SECTIONS;
        let mut tabs = row().flex_wrap();
        for (i, section) in sections.iter().enumerate() {
            tabs = tabs.child(btn(
                format!("guide-tab-{i}"),
                tr!(section.title),
                i == self.guide_index,
                cx,
                move |u, _, cx| {
                    u.guide_index = i;
                    cx.notify()
                },
            ));
        }
        let section = &sections[self.guide_index];
        col()
            .gap(px(PAGE_GAP))
            .child(page_header(cx, tr!("ui.guide_help")))
            .child(tabs)
            .child(
                card(cx)
                    .child(title(tr!(section.title)))
                    .children(section.entries.iter().map(|(name, desc)| {
                        col()
                            .gap_1()
                            .py_2()
                            .border_t_1()
                            .border_color(cx.theme().border)
                            .child(tr!(*name))
                            .child(label(cx, tr!(*desc)))
                    })),
            )
    }
    fn setup(&self, cx: &Context<Self>) -> Div {
        let mut inventory = card(cx)
            .child(title(tr!("ui.weights_readiness")))
            .child(label(cx, tr!("ui.inventory_help")));
        for path in [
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
        ] {
            let size = self
                .settings
                .models
                .join(path)
                .metadata()
                .ok()
                .filter(|m| m.is_file() && m.len() > 0)
                .map(|m| format!("{:.2} GB", m.len() as f64 / 1e9))
                .unwrap_or_else(|| tr!("ui.missing").into());
            inventory = inventory.child(
                row()
                    .justify_between()
                    .child(label(cx, path))
                    .child(label(cx, size)),
            );
        }
        col()
            .gap(px(PAGE_GAP))
            .child(page_header(cx, tr!("ui.local_weights")))
            .child(
                card(cx)
                    .child(section_heading(cx, IconName::Cpu, tr!("studio.paths")))
                    .child(self.choose_row(
                        Slot::Engine,
                        tr!("ui.choose_engine"),
                        Some(&self.settings.engine),
                        cx,
                    ))
                    .child(self.choose_row(
                        Slot::Models,
                        tr!("ui.model_dir"),
                        Some(&self.settings.models),
                        cx,
                    ))
                    .child(self.choose_row(
                        Slot::Outputs,
                        tr!("ui.output_dir"),
                        Some(&self.settings.outputs),
                        cx,
                    ))
                    .child(
                        row()
                            .justify_between()
                            .child(label(cx, tr!("studio.model_reuse")))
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
                                    u.notice.clear();
                                    u.persist_settings(cx);
                                    cx.notify();
                                },
                            )),
                    )
                    .child(label(cx, tr!("studio.model_reuse_help"))),
            )
            .when(!self.mode.upscale(), |p| p.child(self.download_panel(cx)))
            .child(inventory)
    }
    fn review_download(&mut self, cx: &mut Context<Self>) {
        match crate::download::plan(
            &self.settings.models,
            &Request {
                mode: self.mode,
                fast: self.fast,
                advanced: self.workflow.clone(),
                references: self.refs.clone(),
                ..Default::default()
            },
        ) {
            Ok(v) if v.is_empty() => self.notice = tr!("ui.download_ready").into(),
            Ok(v) => {
                self.notice.clear();
                self.download_review = Some((self.settings.models.clone(), v));
            }
            Err(e) => self.notice = e,
        }
        cx.notify()
    }
    fn download_panel(&self, cx: &Context<Self>) -> Div {
        let (active, msg) = self.downloads.snapshot();
        let mut panel = card(cx).child(label(cx, tr!("ui.download_heading")));
        if active {
            panel = panel.child(btn(
                "stop-download",
                tr!("ui.cancel_download"),
                false,
                cx,
                |u, _, cx| {
                    u.downloads.cancel();
                    cx.notify()
                },
            ));
        } else if let Some((root, items)) = &self.download_review {
            let root = root.clone();
            let items = items.clone();
            let size = items.iter().map(|e| e.bytes).sum::<u64>();
            panel = panel.child(label(
                cx,
                tr!(
                    "ui.download_review",
                    root.display(),
                    items.len(),
                    format!("{:.2}", size as f64 / 1e9)
                ),
            ));
            for e in &items {
                panel = panel.child(label(cx, e.path.clone()));
            }
            let has_viggle = items
                .iter()
                .any(|e| e.path == backend::VIGGLE || e.path == backend::VIGGLE_EDIT);
            panel = panel.child(
                row()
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
                    .child(btn(
                        "confirm-download",
                        tr!("ui.confirm_download"),
                        true,
                        cx,
                        move |u, _, cx| {
                            u.download_review = None;
                            u.notice = u
                                .downloads
                                .start(root.clone(), items.clone())
                                .err()
                                .unwrap_or_default();
                            cx.notify()
                        },
                    ))
                    .child(btn(
                        "skip-download",
                        tr!("ui.back"),
                        false,
                        cx,
                        |u, _, cx| {
                            u.download_review = None;
                            cx.notify()
                        },
                    )),
            );
        } else {
            panel = panel.child(btn(
                "plan-download",
                tr!("ui.plan_download", self.mode.name()),
                false,
                cx,
                |u, _, cx| u.review_download(cx),
            ));
        }
        let profile = match self.mode {
            Mode::TextVideo | Mode::FirstLast | Mode::LongClip if self.fast => Some("fasth3"),
            Mode::TextVideo if !self.fast => Some("h3"),
            Mode::ViggleSwap if self.workflow.viggle_edit => Some("edit"),
            Mode::ViggleSwap => Some("swap"),
            _ => None,
        };
        if !active
            && !self.verifying_weights
            && let Some(profile) = profile
        {
            panel = panel.child(btn(
                "verify-production",
                tr!("ui.verify_weights", @profile = profile),
                false,
                cx,
                move |u, _, cx| u.verify_weights(profile, cx),
            ));
        }
        if !msg.is_empty() {
            panel = panel.child(label(cx, msg))
        };
        panel
    }
    fn workflow_modes(&self, width: f32, cx: &Context<Self>) -> Div {
        card(cx)
            .gap_3()
            .child(section_heading(
                cx,
                IconName::Layers,
                tr!("studio.workflows"),
            ))
            .children(
                [
                    (
                        tr!("studio.make"),
                        &[
                            Mode::TextVideo,
                            Mode::FirstLast,
                            Mode::Reference,
                            Mode::Image,
                            Mode::LongClip,
                        ][..],
                    ),
                    (
                        tr!("studio.edit"),
                        &[
                            Mode::ViggleSwap,
                            Mode::Replace,
                            Mode::Repaint,
                            Mode::SeedVR2,
                            Mode::RelayVSR,
                        ],
                    ),
                    (
                        tr!("studio.reference"),
                        &[Mode::RefModBake, Mode::RefModVideo],
                    ),
                ]
                .into_iter()
                .map(|(group, modes)| {
                    let theme = cx.theme();
                    let wide = width >= SPLIT_AT;
                    div()
                        .flex()
                        .gap_2()
                        .when(wide, |p| p.items_start())
                        .when(!wide, |p| p.flex_col())
                        .child(
                            div()
                                .when(wide, |p| p.w(px(128.)).flex_shrink_0().pt_1())
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.muted_foreground)
                                .child(group),
                        )
                        .child(row().flex_1().min_w_0().flex_wrap().children(
                            modes.iter().copied().map(|m| {
                                btn(
                                    format!("mode-{m:?}"),
                                    m.name(),
                                    m == self.mode,
                                    cx,
                                    move |u, w, cx| u.mode(m, w, cx),
                                )
                            }),
                        ))
                }),
            )
    }

    fn input_card(&self, cx: &Context<Self>) -> Div {
        let prompt = card(cx)
            .on_drop(cx.listener(|u, drag: &ExternalPaths, _, cx| u.drop_media(drag.paths(), cx)))
            .child(section_heading(
                cx,
                IconName::Clapperboard,
                tr!("studio.input"),
            ))
            .when(self.mode != Mode::TextVideo, |p| {
                p.child(label(cx, tr!("studio.input_hint")))
            })
            .when(
                !(self.mode.upscale() || self.mode == Mode::RefModBake),
                |p| p.child(Textarea::new(&self.prompt)),
            );
        let prompt = self.source_controls(prompt, cx);
        let prompt = self.post_upscale_controls(prompt, cx);
        let prompt = self.sr_device_controls(prompt, cx);
        let prompt = self.refmod_controls(prompt, cx);
        let prompt = self.repaint_controls(prompt, cx);
        let prompt = self.longclip_controls(prompt, cx);
        let prompt = self.viggle_controls(prompt, cx);
        let prompt = self.sr_params_controls(prompt, cx);
        self.reference_controls(prompt, cx)
    }

    fn sr_mode(&self) -> Option<Mode> {
        if self.mode.upscale() {
            Some(self.mode)
        } else {
            self.workflow.post_upscale
        }
    }

    fn create(&self, width: f32, cx: &Context<Self>) -> Div {
        let modes = self.workflow_modes(width, cx);
        let prompt = self.input_card(cx);
        let spec = self.output_card(cx);
        let inspector = !(self.mode.upscale() || self.mode == Mode::RefModBake);
        let side_by_side = inspector && width >= SPLIT_AT;
        let mut panels = div().flex().items_start().gap(px(PAGE_GAP));
        if side_by_side {
            panels = panels
                .child(div().flex_1().min_w_0().child(prompt))
                .child(div().w(px(INSPECTOR_WIDTH)).flex_shrink_0().child(spec));
        } else {
            panels = panels.flex_col().child(div().w_full().child(prompt));
            if inspector {
                panels = panels.child(div().w_full().child(spec));
            }
        }
        col()
            .gap(px(PAGE_GAP))
            .child(page_header(cx, tr!("ui.workspace_intro")))
            .child(modes)
            .child(panels)
    }

    fn source_controls(&self, mut prompt: Div, cx: &Context<Self>) -> Div {
        if matches!(self.mode, Mode::FirstLast | Mode::LongClip) {
            prompt = prompt
                .child(self.choose_row(
                    Slot::First,
                    tr!("ui.choose_first"),
                    self.first.as_deref(),
                    cx,
                ))
                .child(self.choose_row(
                    Slot::Last,
                    tr!("ui.choose_last"),
                    self.last.as_deref(),
                    cx,
                ));
            if self.first.is_some() || self.last.is_some() {
                prompt = prompt.child(btn(
                    "clear-fl",
                    tr!("ui.clear_keyframes"),
                    false,
                    cx,
                    |u, _, cx| {
                        u.first = None;
                        u.last = None;
                        cx.notify()
                    },
                ));
            }
        }
        if matches!(self.mode, Mode::Repaint | Mode::Replace | Mode::ViggleSwap)
            || self.mode.upscale()
        {
            prompt = prompt.child(self.choose_row(
                Slot::Source,
                if self.mode.upscale() {
                    tr!("ui.source_media")
                } else {
                    tr!("ui.source_video")
                },
                self.workflow.source.as_deref(),
                cx,
            ));
        }
        match self.mode {
            Mode::RefModBake => prompt = prompt.child(label(cx, tr!("ui.bake_refmod_help"))),
            Mode::RefModVideo => {
                prompt = prompt
                    .child(label(cx, tr!("ui.use_refmod_help")))
                    .child(self.choose_row(
                        Slot::Source,
                        tr!("ui.choose_refmod"),
                        self.workflow.source.as_deref(),
                        cx,
                    ))
            }
            Mode::Repaint => {
                prompt = prompt
                    .child(label(cx, tr!("ui.repaint_help")))
                    .child(self.choose_row(
                        Slot::Mask,
                        tr!("ui.mask"),
                        self.workflow.mask.as_deref(),
                        cx,
                    ))
            }
            Mode::ViggleSwap => {
                prompt = prompt.child(label(cx, tr!("ui.viggle_help"))).child(num(
                    cx,
                    tr!("ui.pins"),
                    &self.pins,
                ))
            }
            Mode::Replace => {
                prompt = prompt
                    .child(label(cx, tr!("ui.replace_help")))
                    .child(self.choose_row(
                        Slot::Character,
                        tr!("ui.character"),
                        self.refs.first().map(|p| p.as_path()),
                        cx,
                    ))
            }
            Mode::LongClip => {
                prompt = prompt.child(label(cx, tr!("ui.longclip_help"))).child(
                    row()
                        .child(num(cx, tr!("ui.total_frames"), &self.frames))
                        .child(num(cx, tr!("ui.window_frames"), &self.window_frames))
                        .child(num(cx, tr!("ui.overlap_frames"), &self.overlap)),
                )
            }
            _ => {}
        }
        prompt
    }

    fn post_upscale_controls(&self, mut prompt: Div, cx: &Context<Self>) -> Div {
        if !self.mode.upscale() && self.mode != Mode::RefModBake {
            let mut controls = row().flex_wrap().child(label(cx, tr!("ui.post_upscale")));
            for (i, m) in [None, Some(Mode::RelayVSR), Some(Mode::SeedVR2)]
                .into_iter()
                .enumerate()
            {
                controls = controls.child(btn(
                    format!("post-model-{i}"),
                    m.map_or(tr!("ui.off"), Mode::name),
                    self.workflow.post_upscale == m,
                    cx,
                    move |u, _, cx| {
                        if u.workflow.post_upscale != m {
                            u.workflow.post_upscale = m;
                            u.workflow.weights = None;
                            u.workflow.helper = m.and_then(crate::upscale::built_helper);
                        }
                        cx.notify()
                    },
                ));
            }
            prompt = prompt.child(controls);
        }
        prompt
    }

    fn sr_device_controls(&self, mut prompt: Div, cx: &Context<Self>) -> Div {
        let sr_mode = self.sr_mode();
        if let Some(m) = sr_mode {
            prompt = prompt
                .child(label(
                    cx,
                    if m == Mode::SeedVR2 {
                        tr!("ui.seed_help")
                    } else {
                        tr!("ui.relay_help")
                    },
                ))
                .child(self.choose_row(
                    Slot::Helper,
                    tr!("ui.mlx_executable"),
                    self.workflow.helper.as_deref(),
                    cx,
                ))
                .child(self.choose_row(
                    Slot::Weights,
                    tr!("ui.mlx_weights"),
                    self.workflow.weights.as_deref(),
                    cx,
                ))
                .child(
                    row()
                        .child(label(cx, tr!("ui.upscale_help")))
                        .child(btn(
                            "sr2",
                            "2×",
                            self.workflow.scale == 2,
                            cx,
                            |u, _, cx| {
                                u.workflow.scale = 2;
                                cx.notify()
                            },
                        ))
                        .child(btn(
                            "sr4",
                            "4×",
                            self.workflow.scale == 4,
                            cx,
                            |u, _, cx| {
                                u.workflow.scale = 4;
                                cx.notify()
                            },
                        )),
                );
        }
        prompt
    }

    fn refmod_controls(&self, mut prompt: Div, cx: &Context<Self>) -> Div {
        if matches!(self.mode, Mode::RefModVideo | Mode::RefModBake) {
            let mut weights = row().child(label(
                cx,
                if self.mode == Mode::RefModBake {
                    tr!("ui.retention")
                } else {
                    tr!("ui.refmod_strength")
                },
            ));
            for n in [15, 40, 70, 100] {
                weights = weights.child(btn(
                    format!("ref-strength-{n}"),
                    format!("{n}%"),
                    self.workflow.ref_strength == n,
                    cx,
                    move |u, _, cx| {
                        u.workflow.ref_strength = n;
                        cx.notify()
                    },
                ));
            }
            prompt = prompt.child(weights);
            if self.mode == Mode::RefModVideo {
                prompt = prompt.child(btn(
                    "more-refmods",
                    tr!("ui.add_modules"),
                    false,
                    cx,
                    |u, _, cx| u.choose(Slot::Modules, cx),
                ));
                for (i, (p, level)) in self.workflow.extra_modules.iter().enumerate() {
                    let mut r = row().child(label(cx, p.display().to_string()));
                    for n in [15, 40, 70, 100] {
                        r = r.child(btn(
                            format!("extra-mod-{i}-{n}"),
                            format!("{n}%"),
                            *level == n,
                            cx,
                            move |u, _, cx| {
                                if let Some(m) = u.workflow.extra_modules.get_mut(i) {
                                    m.1 = n;
                                }
                                cx.notify()
                            },
                        ));
                    }
                    prompt = prompt.child(r.child(btn(
                        format!("rm-mod-{i}"),
                        tr!("ui.remove"),
                        false,
                        cx,
                        move |u, _, cx| {
                            if i < u.workflow.extra_modules.len() {
                                u.workflow.extra_modules.remove(i);
                            }
                            cx.notify()
                        },
                    )));
                }
            }
        }
        prompt
    }

    fn repaint_controls(&self, mut prompt: Div, cx: &Context<Self>) -> Div {
        if self.mode == Mode::Repaint {
            prompt = prompt.child(btn(
                "facefix",
                tr!("ui.facefix"),
                self.workflow.facefix,
                cx,
                |u, _, cx| {
                    u.workflow.facefix = !u.workflow.facefix;
                    cx.notify()
                },
            ));
            let mut r = row().flex_wrap().child(label(cx, tr!("ui.denoise")));
            for n in [25, 50, 75, 85, 100] {
                r = r.child(btn(
                    format!("denoise-{n}"),
                    format!("{n}%"),
                    self.workflow.denoise == n,
                    cx,
                    move |u, _, cx| {
                        u.workflow.denoise = n;
                        cx.notify()
                    },
                ));
            }
            prompt = prompt.child(r);
            if self.workflow.mask.is_some() {
                prompt = prompt.child(btn(
                    "clear-mask",
                    tr!("ui.clear_mask"),
                    false,
                    cx,
                    |u, _, cx| {
                        u.workflow.mask = None;
                        cx.notify()
                    },
                ));
            }
        }
        prompt
    }

    fn longclip_controls(&self, mut prompt: Div, cx: &Context<Self>) -> Div {
        if self.mode == Mode::LongClip {
            prompt = prompt.child(
                row()
                    .child(btn(
                        "joint",
                        tr!("ui.joint"),
                        self.workflow.joint_window,
                        cx,
                        |u, _, cx| {
                            u.workflow.joint_window = true;
                            cx.notify()
                        },
                    ))
                    .child(btn(
                        "carry",
                        tr!("ui.sequential"),
                        !self.workflow.joint_window,
                        cx,
                        |u, _, cx| {
                            u.workflow.joint_window = false;
                            cx.notify()
                        },
                    )),
            );
        }
        prompt
    }

    fn viggle_controls(&self, mut prompt: Div, cx: &Context<Self>) -> Div {
        if self.mode == Mode::ViggleSwap {
            prompt = prompt.child(
                row()
                    .child(btn(
                        "use-swap",
                        tr!("ui.swap"),
                        !self.workflow.viggle_edit,
                        cx,
                        |u, _, cx| {
                            u.workflow.viggle_edit = false;
                            u.download_review = None;
                            cx.notify()
                        },
                    ))
                    .child(btn(
                        "use-edit",
                        tr!("ui.edit"),
                        self.workflow.viggle_edit,
                        cx,
                        |u, _, cx| {
                            u.workflow.viggle_edit = true;
                            u.download_review = None;
                            cx.notify()
                        },
                    )),
            );
            for (name, sizes) in [
                (
                    "0.38 MP",
                    [(832, 480), (480, 832), (704, 544), (544, 704), (608, 608)],
                ),
                (
                    "0.57 MP",
                    [(1024, 576), (576, 1024), (864, 640), (640, 864), (768, 768)],
                ),
            ] {
                let mut r = row().child(label(cx, name));
                for ((x, y), ratio) in sizes.into_iter().zip(["16:9", "9:16", "4:3", "3:4", "1:1"])
                {
                    r = r.child(btn(
                        format!("viggle-{x}-{y}"),
                        ratio,
                        self.width.read(cx).value().as_ref() == x.to_string()
                            && self.height.read(cx).value().as_ref() == y.to_string(),
                        cx,
                        move |u, w, cx| {
                            u.width = field(x, w, cx);
                            u.height = field(y, w, cx);
                            cx.notify()
                        },
                    ));
                }
                prompt = prompt.child(r);
            }
            let mut opts = row().flex_wrap().child(label(cx, tr!("ui.pin_release")));
            for n in [0, 50, 85, 90, 100] {
                opts = opts.child(btn(
                    format!("pin-until-{n}"),
                    format!("{n}%"),
                    self.workflow.keyframe_until == n,
                    cx,
                    move |u, _, cx| {
                        u.workflow.keyframe_until = n;
                        cx.notify()
                    },
                ));
            }
            prompt = prompt.child(opts);
        }
        prompt
    }

    fn sr_params_controls(&self, mut prompt: Div, cx: &Context<Self>) -> Div {
        let sr_mode = self.sr_mode();
        if sr_mode == Some(Mode::RelayVSR) {
            let mut presets = row()
                .flex_wrap()
                .child(label(cx, tr!("ui.keyframe_interval")));
            for n in [1, 7, 15, 31] {
                presets = presets.child(btn(
                    format!("relay-{n}"),
                    tr!("ui.frames_unit", @n = n),
                    self.workflow.relay_interval == n,
                    cx,
                    move |u, _, cx| {
                        u.workflow.relay_interval = n;
                        cx.notify()
                    },
                ));
            }
            let mut detail = row()
                .flex_wrap()
                .child(label(cx, tr!("ui.residual_detail")));
            for n in [0, 50, 85, 100] {
                detail = detail.child(btn(
                    format!("detail-{n}"),
                    format!("{n}%"),
                    self.workflow.relay_detail == n,
                    cx,
                    move |u, _, cx| {
                        u.workflow.relay_detail = n;
                        cx.notify()
                    },
                ));
            }
            prompt = prompt.child(presets).child(detail).child(num(
                cx,
                tr!("ui.upscale_seed"),
                &self.seed,
            ));
        } else if sr_mode == Some(Mode::SeedVR2) {
            let mut windows = row()
                .flex_wrap()
                .child(label(cx, tr!("ui.temporal_window")));
            for n in [1, 5, 9, 13] {
                windows = windows.child(btn(
                    format!("srw-{n}"),
                    n.to_string(),
                    self.workflow.sr_window == n,
                    cx,
                    move |u, _, cx| {
                        u.workflow.sr_window = n;
                        cx.notify()
                    },
                ));
            }
            let mut tiles = row().flex_wrap().child(label(cx, tr!("ui.tiles")));
            for (n, k) in [(128, 16), (256, 32), (512, 64)] {
                tiles = tiles.child(btn(
                    format!("srt-{n}"),
                    format!("{n}/{k}"),
                    self.workflow.tile_size == n,
                    cx,
                    move |u, _, cx| {
                        u.workflow.tile_size = n;
                        u.workflow.tile_overlap = k;
                        cx.notify()
                    },
                ));
            }
            prompt = prompt.child(windows).child(tiles).child(num(
                cx,
                tr!("ui.upscale_seed"),
                &self.seed,
            ));
            prompt = prompt.child(
                row()
                    .child(btn(
                        "seed-quant",
                        if self.workflow.seed_fp16 {
                            tr!("ui.fp16")
                        } else {
                            tr!("ui.int8")
                        },
                        true,
                        cx,
                        |u, _, cx| {
                            u.workflow.seed_fp16 = !u.workflow.seed_fp16;
                            cx.notify()
                        },
                    ))
                    .child(btn(
                        "seed-color",
                        tr!("ui.color_correction"),
                        !self.workflow.no_color_correct,
                        cx,
                        |u, _, cx| {
                            u.workflow.no_color_correct = !u.workflow.no_color_correct;
                            cx.notify()
                        },
                    )),
            );
        }
        prompt
    }

    fn reference_controls(&self, mut prompt: Div, cx: &Context<Self>) -> Div {
        if matches!(
            self.mode,
            Mode::Reference | Mode::Image | Mode::RefModBake | Mode::ViggleSwap | Mode::Repaint
        ) {
            prompt = prompt.child(
                row()
                    .child(btn("add-ref", tr!("ui.add_refs"), false, cx, |u, _, cx| {
                        u.choose(Slot::References, cx)
                    }))
                    .child(label(
                        cx,
                        if self.mode == Mode::Image {
                            tr!("ui.optional_images")
                        } else {
                            if self.mode == Mode::Repaint {
                                tr!("ui.repaint_refs")
                            } else if self.mode == Mode::ViggleSwap {
                                tr!("ui.viggle_refs")
                            } else {
                                tr!("ui.numbered_refs")
                            }
                        },
                    )),
            );
            for (i, p) in self.refs.iter().enumerate() {
                prompt = prompt.child(
                    row()
                        .child(label(cx, format!("{:02}   {}", i + 1, p.display())))
                        .when(i > 0, |r| {
                            r.child(btn(
                                format!("up-ref-{i}"),
                                "↑",
                                false,
                                cx,
                                move |u, w, cx| {
                                    if i < u.refs.len() {
                                        u.refs.swap(i - 1, i);
                                        u.clear_pins(w, cx);
                                    }
                                    cx.notify()
                                },
                            ))
                        })
                        .when(i + 1 < self.refs.len(), |r| {
                            r.child(btn(
                                format!("down-ref-{i}"),
                                "↓",
                                false,
                                cx,
                                move |u, w, cx| {
                                    if i + 1 < u.refs.len() {
                                        u.refs.swap(i, i + 1);
                                        u.clear_pins(w, cx);
                                    }
                                    cx.notify()
                                },
                            ))
                        })
                        .child(btn(
                            format!("rm-ref-{i}"),
                            tr!("ui.remove"),
                            false,
                            cx,
                            move |u, w, cx| {
                                if i < u.refs.len() {
                                    u.refs.remove(i);
                                    u.clear_pins(w, cx);
                                }
                                cx.notify()
                            },
                        )),
                );
            }
        }
        prompt
    }

    fn output_card(&self, cx: &Context<Self>) -> Div {
        let spec = card(cx).child(
            row()
                .justify_between()
                .flex_wrap()
                .child(section_heading(
                    cx,
                    IconName::SlidersHorizontal,
                    tr!("studio.output"),
                ))
                .child(btn(
                    "adv",
                    if self.advanced {
                        tr!("ui.easy_mode")
                    } else {
                        tr!("ui.advanced_mode")
                    },
                    self.advanced,
                    cx,
                    |u, _, cx| {
                        u.advanced = !u.advanced;
                        cx.notify()
                    },
                )),
        );
        let spec = self.duration_controls(spec, cx);
        let spec = self.sampling_controls(spec, cx);
        self.recipe_controls(spec, cx)
    }

    fn duration_controls(&self, mut spec: Div, cx: &Context<Self>) -> Div {
        let timed = self.mode == Mode::TextVideo && self.workflow.duration_seconds.is_some();
        if self.mode == Mode::TextVideo {
            if timed {
                let selected = self.seconds.read(cx).value().trim().parse::<u32>().ok();
                let custom = self.custom_duration
                    || selected.is_some_and(|s| !crate::timed::DURATIONS.contains(&s));
                let times = row()
                    .flex_wrap()
                    .justify_between()
                    .w_full()
                    .child(label(cx, tr!("ui.duration")))
                    .child(
                        Select::new(&self.duration_select)
                            .id("duration-select")
                            .w(px(132.)),
                    );
                let sizes = row()
                    .flex_wrap()
                    .justify_between()
                    .w_full()
                    .child(label(cx, tr!("ui.landscape_resolution")))
                    .child(
                        Select::new(&self.resolution_select)
                            .id("resolution-select")
                            .w(px(132.)),
                    );
                spec = spec
                    .child(times)
                    .child(sizes)
                    .child(label(cx, tr!("ui.duration_help")))
                    .child(label(cx, tr!("timeline.hint")));
                if custom || self.advanced {
                    let mut entry = row()
                        .child(num(cx, tr!("ui.custom_seconds"), &self.seconds))
                        .child(label(cx, tr!("ui.seconds_range")));
                    if self.advanced {
                        entry = entry.child(btn(
                            "manual-canvas",
                            tr!("ui.native_grid"),
                            false,
                            cx,
                            |u, w, cx| {
                                u.manual_canvas(w, cx);
                                cx.notify()
                            },
                        ));
                    }
                    spec = spec.child(entry);
                }
            } else {
                spec = spec.child(btn(
                    "timed-canvas",
                    tr!("ui.preset_grid"),
                    false,
                    cx,
                    |u, w, cx| {
                        u.timed_preset(5, 480, w, cx);
                        cx.notify()
                    },
                ));
            }
        }
        spec
    }

    fn sampling_controls(&self, mut spec: Div, cx: &Context<Self>) -> Div {
        let timed = self.mode == Mode::TextVideo && self.workflow.duration_seconds.is_some();
        if self.advanced {
            let mut fields = row().flex_wrap();
            if !timed {
                fields = fields
                    .child(num(cx, tr!("ui.width"), &self.width))
                    .child(num(cx, tr!("ui.height"), &self.height));
                if !matches!(self.mode, Mode::Image | Mode::LongClip) {
                    fields = fields.child(num(cx, tr!("ui.frames"), &self.frames));
                }
            }
            spec = spec.child(
                fields
                    .when(self.mode != Mode::ViggleSwap, |p| {
                        if matches!(
                            self.mode,
                            Mode::TextVideo | Mode::FirstLast | Mode::LongClip
                        ) {
                            p.child(
                                col().w(px(180.)).gap_1().child(
                                    row()
                                        .justify_between()
                                        .w_full()
                                        .child(label(cx, tr!("ui.sampling_steps")))
                                        .child(
                                            Select::new(&self.step_select)
                                                .id("steps-select")
                                                .w(px(106.)),
                                        ),
                                ),
                            )
                        } else {
                            p.child(num(cx, tr!("ui.sampling_steps"), &self.steps))
                        }
                    })
                    .child(num(cx, tr!("ui.seed"), &self.seed)),
            );
            if !self.fast && self.mode != Mode::ViggleSwap {
                spec = spec.child(self.choose_row(
                    Slot::Lora,
                    tr!("ui.choose_lora"),
                    self.lora.as_deref(),
                    cx,
                ));
                if self.lora.is_some() {
                    spec = spec.child(btn(
                        "clear-lora",
                        tr!("ui.clear_lora"),
                        false,
                        cx,
                        |u, _, cx| {
                            u.lora = None;
                            cx.notify()
                        },
                    ));
                }
            }
        } else {
            let display_steps = if matches!(
                self.mode,
                Mode::TextVideo | Mode::FirstLast | Mode::LongClip
            ) {
                self.step_select
                    .read(cx)
                    .selected_value()
                    .and_then(|value| value.parse::<u32>().ok())
                    .unwrap_or(20)
            } else {
                self.steps.read(cx).value().parse::<u32>().unwrap_or(20)
            };
            spec = spec.child(label(
                cx,
                tr!(
                    "ui.canvas_summary",
                    self.width.read(cx).value(),
                    self.height.read(cx).value(),
                    display_steps,
                    if self.mode == Mode::Image {
                        tr!("ui.still").to_string()
                    } else if timed {
                        tr!("ui.duration_summary", self.seconds.read(cx).value())
                    } else {
                        tr!("ui.frame_summary", self.frames.read(cx).value())
                    }
                ),
            ));
        }
        spec
    }

    fn recipe_controls(&self, mut spec: Div, cx: &Context<Self>) -> Div {
        if matches!(
            self.mode,
            Mode::TextVideo | Mode::FirstLast | Mode::LongClip
        ) {
            let patch_present = backend::file(&self.settings.models.join(backend::FAST));
            spec = spec.child(
                row()
                    .flex_wrap()
                    .child(label(cx, tr!("ui.recipe")))
                    .child(
                        Select::new(&self.recipe_select)
                            .id("recipe-select")
                            .w(px(168.)),
                    )
                    .child(label(
                        cx,
                        if self.fast && patch_present {
                            tr!("ui.patch_found")
                        } else if self.fast {
                            tr!("ui.patch_missing")
                        } else {
                            tr!("ui.no_patch")
                        },
                    ))
                    .when(self.fast && !patch_present, |row| {
                        row.child(btn(
                            "review-fast-patch",
                            tr!("ui.download_details"),
                            false,
                            cx,
                            |u, _, cx| {
                                u.page = Page::Setup;
                                u.review_download(cx);
                            },
                        ))
                    }),
            );
        }
        spec
    }

    fn create_toolbar(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let action = row()
            .id("submit")
            .h(px(BUTTON_HEIGHT))
            .px_3()
            .rounded_md()
            .cursor_pointer()
            .bg(theme.button_primary)
            .text_color(theme.button_primary_foreground)
            .hover(|s| s.bg(theme.button_primary_hover))
            .on_click(cx.listener(|u, _, _, cx| u.submit(cx)))
            .child(glyph(
                IconName::Sparkles,
                16.,
                theme.button_primary_foreground,
            ))
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tr!("ui.submit")),
            );
        row()
            .flex_wrap()
            .justify_between()
            .gap_3()
            .px(px(BODY_PADDING))
            .py_3()
            .border_t_1()
            .border_color(theme.border)
            .bg(theme.background)
            .child(
                row()
                    .min_w_0()
                    .child(glyph(IconName::Cpu, 14., theme.link))
                    .child(label(cx, self.mode.name())),
            )
            .child(
                row()
                    .flex_wrap()
                    .child(btn(
                        "setup",
                        tr!("ui.check_models"),
                        false,
                        cx,
                        |u, _, cx| {
                            u.page = Page::Setup;
                            u.notice.clear();
                            cx.notify();
                        },
                    ))
                    .child(action),
            )
    }
    fn board(&self, cx: &Context<Self>) -> Div {
        let mut pane = col()
            .gap(px(PAGE_GAP))
            .child(page_header(cx, tr!("ui.storyboard_help")));
        let mut actions = row().child(btn(
            "shot-add",
            tr!("ui.save_shot"),
            true,
            cx,
            |u, _, cx| {
                let request = match u.request(cx) {
                    Ok(request) => request,
                    Err(e) => {
                        u.notice = e;
                        cx.notify();
                        return;
                    }
                };
                if !(request.mode.upscale() || request.mode == Mode::RefModBake)
                    && request.prompt.trim().is_empty()
                {
                    u.notice = tr!("ui.prompt_needed").into();
                    cx.notify();
                    return;
                }
                u.edit_board(cx, move |v| v.push(request), Some(tr!("ui.shot_saved")));
            },
        ));
        if !self.shots.is_empty() {
            actions = actions.child(btn(
                "shot-submit",
                tr!("ui.queue_board"),
                false,
                cx,
                |u, _, cx| u.submit_board(cx),
            ));
        }
        pane = pane.child(actions);
        if self.shots.is_empty() {
            pane = pane.child(empty_state(
                cx,
                IconName::Layers,
                tr!("studio.board_empty"),
                tr!("studio.board_hint"),
            ));
        }
        for (i, r) in self.shots.iter().enumerate() {
            let shot = r.clone();
            let mut bar = row().child(btn(
                format!("shot-load-{i}"),
                tr!("ui.copy_to_workspace"),
                false,
                cx,
                move |u, w, cx| u.load(&shot, w, cx),
            ));
            for (label, diff) in [
                (tr!("ui.up"), -1isize),
                (tr!("ui.down"), 1),
                (tr!("ui.remove"), 0),
            ] {
                let dest = i as isize + diff;
                if dest < 0 || dest >= self.shots.len() as isize {
                    continue;
                }
                bar = bar.child(btn(
                    format!("shot-{diff}-{i}"),
                    label,
                    false,
                    cx,
                    move |u, _, cx| {
                        u.edit_board(
                            cx,
                            move |v| {
                                if diff == 0 {
                                    v.remove(i);
                                } else {
                                    v.swap(i, dest as usize)
                                }
                            },
                            None,
                        );
                    },
                ));
            }
            pane = pane.child(
                card(cx)
                    .child(label(
                        cx,
                        tr!(
                            "ui.shot_summary",
                            format!("{:02}", i + 1),
                            r.mode.name(),
                            if r.mode.upscale() {
                                format!("{}×", r.advanced.scale)
                            } else if r.mode == Mode::RefModBake {
                                "RefMod".into()
                            } else {
                                format!("{} × {}", r.width, r.height)
                            }
                        ),
                    ))
                    .child(r.prompt.chars().take(350).collect::<String>())
                    .child(bar),
            );
        }
        pane
    }
    fn job_actions(&self, j: &Job, gallery: bool, cx: &Context<Self>) -> Div {
        let r = j.request.clone();
        let mut actions = row().flex_wrap().child(btn(
            format!("reuse-{}", j.id),
            tr!("ui.reuse"),
            false,
            cx,
            move |u, w, cx| u.load(&r, w, cx),
        ));
        if matches!(j.status, Status::Running | Status::Queued) {
            let id = j.id.clone();
            actions = actions.child(btn(
                format!("cancel-{id}"),
                tr!("ui.cancel_task"),
                false,
                cx,
                move |u, _, cx| u.cancel_job(id.clone(), cx),
            ));
        }
        if let Some(p) = j
            .output
            .clone()
            .filter(|_| j.status == Status::Done && j.request.mode == Mode::RefModBake)
        {
            actions = actions.child(btn(
                format!("apply-{}", j.id),
                tr!("ui.apply_refmod"),
                true,
                cx,
                move |u, w, cx| {
                    u.mode(Mode::RefModVideo, w, cx);
                    u.workflow.source = Some(p.clone());
                    u.page = Page::Create;
                    cx.notify()
                },
            ));
        }
        if let Some(p) = j
            .output
            .clone()
            .filter(|_| j.status == Status::Done && j.request.mode != Mode::RefModBake)
        {
            let image = backend::image_output(&j.request);
            actions = actions.child(btn(
                format!("open-{}", j.id),
                if image {
                    tr!("ui.view_image")
                } else {
                    tr!("ui.play_video")
                },
                true,
                cx,
                move |u, _, cx| u.open(&p, image, cx),
            ));
        }
        if gallery
            && j.request.mode != Mode::RefModBake
            && let Some(p) = &j.output
        {
            for m in [Mode::SeedVR2, Mode::RelayVSR] {
                let src = p.clone();
                actions = actions.child(btn(
                    format!("post-{}-{m:?}", j.id),
                    m.name(),
                    false,
                    cx,
                    move |u, w, cx| {
                        u.mode(m, w, cx);
                        u.workflow.source = Some(src.clone());
                        u.page = Page::Create;
                        cx.notify()
                    },
                ));
            }
        }
        if !gallery && j.status == Status::Done {
            actions = actions.child(self.delete_work_button(j, cx));
        }
        actions
    }

    fn delete_work_button(&self, j: &Job, cx: &Context<Self>) -> Div {
        let Some(output) = &j.output else {
            return div();
        };
        let id = j.id.clone();
        let file = output.display().to_string();
        let theme = cx.theme();
        let color = theme.button_danger_foreground;
        let hover = theme.button_danger_hover;
        div().child(
            row()
                .id(format!("delete-work-{id}"))
                .h(px(BUTTON_HEIGHT))
                .px_3()
                .rounded_md()
                .cursor_pointer()
                .text_sm()
                .text_color(color)
                .hover(move |s| s.bg(hover))
                .on_click(cx.listener(move |u, _, w, cx| {
                    u.confirm_delete_work(id.clone(), file.clone(), w, cx);
                }))
                .child(glyph(IconName::Trash, 14., color))
                .child(tr!("ui.delete_work")),
        )
    }

    fn copy_prompt_button(&self, j: &Job, cx: &Context<Self>) -> impl IntoElement {
        let request = j.request.clone();
        btn(
            format!("copy-prompt-{}", j.id),
            tr!("ui.copy_prompt"),
            false,
            cx,
            move |u, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(request.prompt.clone()));
                u.notice = tr!("ui.prompt_copied").into();
                cx.notify();
            },
        )
    }

    fn job_specs(j: &Job) -> String {
        if j.request.mode.upscale() {
            format!(
                "{}× · {}",
                j.request.advanced.scale,
                if backend::image_output(&j.request) {
                    "PNG"
                } else {
                    tr!("ui.keep_fps")
                }
            )
        } else if j.request.mode == Mode::RefModBake {
            tr!("ui.reusable_refmod").into()
        } else {
            tr!(
                "ui.job_specs",
                j.request.width,
                j.request.height,
                j.request.steps
            )
        }
    }

    fn jobs_view(&self, cx: &Context<Self>) -> Div {
        let (total, jobs) = self.queue.recent_jobs(120, false);
        let mut list = col()
            .gap(px(PAGE_GAP))
            .child(page_header(cx, tr!("ui.jobs_help")));
        if jobs.is_empty() {
            return list.child(empty_state(
                cx,
                IconName::ListVideo,
                tr!("studio.tasks_empty"),
                tr!("studio.tasks_hint"),
            ));
        }
        for j in &jobs {
            list = list.child(
                card(cx)
                    .child(
                        row()
                            .justify_between()
                            .gap_3()
                            .flex_wrap()
                            .child(
                                row().child(badge(cx, status(j.status))).child(
                                    div()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(j.request.mode.name()),
                                ),
                            )
                            .child(label(cx, Self::job_specs(j))),
                    )
                    .child(j.request.prompt.chars().take(400).collect::<String>())
                    .child(label(
                        cx,
                        j.message
                            .lines()
                            .rev()
                            .take(4)
                            .collect::<Vec<_>>()
                            .into_iter()
                            .rev()
                            .collect::<Vec<_>>()
                            .join("\n"),
                    ))
                    .child(self.job_actions(j, false, cx)),
            );
        }
        if total > 120 {
            list = list.child(label(cx, tr!("ui.recent_count", total)));
        }
        list
    }

    fn gallery(&self, window_width: f32, cx: &Context<Self>) -> Div {
        let (count, done) = self.queue.recent_jobs(120, true);
        let pane = col()
            .gap(px(PAGE_GAP))
            .child(page_header(cx, tr!("ui.gallery_summary", count)));
        if count == 0 {
            return pane.child(
                empty_state(
                    cx,
                    IconName::Image,
                    tr!("studio.gallery_empty"),
                    tr!("studio.gallery_hint"),
                )
                .child(btn(
                    "start-creating",
                    tr!("studio.start"),
                    true,
                    cx,
                    |u, _, cx| {
                        u.page = Page::Create;
                        u.notice.clear();
                        cx.notify();
                    },
                )),
            );
        }
        let mut grid = div()
            .grid()
            .grid_cols(gallery_columns(window_width))
            .gap(px(GALLERY_GAP))
            .w_full();
        for j in &done {
            let poster = j.poster_path();
            let mut cover = div()
                .w_full()
                .aspect_ratio(16. / 9.)
                .flex_shrink_0()
                .rounded_md()
                .overflow_hidden()
                .bg(cx.theme().background)
                .flex()
                .items_center()
                .justify_center();
            if poster.is_file() {
                cover = cover.child(img(poster).size_full().object_fit(ObjectFit::Contain));
            } else {
                cover = cover.child(
                    col()
                        .gap_1()
                        .items_center()
                        .child(glyph(
                            if j.request.mode == Mode::RefModBake {
                                IconName::Layers
                            } else {
                                IconName::ImageOff
                            },
                            23.,
                            cx.theme().muted_foreground,
                        ))
                        .child(label(
                            cx,
                            if j.request.mode == Mode::RefModBake {
                                tr!("ui.refmod_cover")
                            } else {
                                tr!("ui.no_preview")
                            },
                        )),
                );
            }
            let cover = if let Some(path) = j
                .output
                .as_ref()
                .filter(|_| j.request.mode != Mode::RefModBake)
            {
                let path = path.clone();
                let image = backend::image_output(&j.request);
                cover
                    .id(format!("preview-{}", j.id))
                    .relative()
                    .cursor_pointer()
                    .on_click(cx.listener(move |u, _, _, cx| u.open(&path, image, cx)))
                    .child(
                        div()
                            .absolute()
                            .bottom_2()
                            .right_2()
                            .size(px(26.))
                            .rounded_md()
                            .flex()
                            .items_center()
                            .justify_center()
                            .bg(cx.theme().background)
                            .child(glyph(
                                if image {
                                    IconName::Image
                                } else {
                                    IconName::CirclePlay
                                },
                                17.,
                                cx.theme().foreground,
                            )),
                    )
                    .into_any_element()
            } else {
                cover.into_any_element()
            };
            let tile = card(cx)
                .min_w_0()
                .p_3()
                .gap_2()
                .child(cover)
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .truncate()
                        .child(j.request.mode.name()),
                )
                .child(label(cx, Self::job_specs(j)).truncate())
                .child(
                    row()
                        .items_start()
                        .child(
                            div()
                                .flex_1()
                                .text_sm()
                                .line_clamp(2)
                                .child(j.request.prompt.chars().take(400).collect::<String>()),
                        )
                        .child(self.copy_prompt_button(j, cx)),
                )
                .child(label(cx, j.message.lines().last().unwrap_or("").to_owned()).truncate())
                .child(div().flex_1())
                .child(self.job_actions(j, true, cx))
                .child(self.delete_work_button(j, cx));
            grid = grid.child(tile);
        }
        pane.child(grid).when(count > 120, |p| {
            p.child(label(cx, tr!("ui.recent_count_named", @count = count)))
        })
    }
}
impl Studio {
    fn page_title(&self) -> &'static str {
        match self.page {
            Page::Create => tr!("ui.workspace"),
            Page::Board => tr!("ui.storyboard"),
            Page::Jobs => tr!("ui.jobs"),
            Page::Library => tr!("ui.gallery"),
            Page::Setup => tr!("ui.engine_models"),
            Page::Guide => tr!("ui.guide"),
            Page::Preferences => tr!("ui.settings"),
        }
    }
}
impl Render for Studio {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let nav_button = |p, t: &'static str, icon| {
            let active = self.page == p;
            let fg = if active {
                theme.foreground
            } else {
                theme.muted_foreground
            };
            row()
                .id(format!("nav-{p:?}"))
                .h(px(36.))
                .px_2()
                .rounded_md()
                .bg(if active {
                    theme.button_secondary
                } else {
                    theme.background
                })
                .text_sm()
                .text_color(fg)
                .cursor_pointer()
                .hover(|s| s.bg(theme.button_secondary_hover))
                .on_click(cx.listener(move |u, _, _, cx| {
                    u.page = p;
                    u.notice.clear();
                    cx.notify();
                }))
                .child(div().w(px(3.)).h(px(15.)).rounded_full().bg(if active {
                    theme.link
                } else {
                    theme.background
                }))
                .child(glyph(icon, 16., if active { theme.link } else { fg }))
                .child(div().truncate().child(t))
        };
        let nav = col()
            .gap_1()
            .child(
                div()
                    .px_2()
                    .py_1()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.muted_foreground)
                    .child(tr!("studio.rail")),
            )
            .children(
                [
                    (Page::Create, tr!("ui.workspace"), IconName::Clapperboard),
                    (Page::Board, tr!("ui.storyboard"), IconName::Layers),
                    (Page::Jobs, tr!("ui.jobs"), IconName::ListVideo),
                    (Page::Library, tr!("ui.gallery"), IconName::Image),
                    (Page::Setup, tr!("ui.engine_models"), IconName::Cpu),
                ]
                .into_iter()
                .map(|(p, t, icon)| nav_button(p, t, icon)),
            );
        let utilities = col()
            .gap_1()
            .pt_2()
            .border_t_1()
            .border_color(theme.border)
            .child(nav_button(Page::Guide, tr!("ui.guide"), IconName::BookOpen))
            .child(nav_button(
                Page::Preferences,
                tr!("ui.settings"),
                IconName::Settings2,
            ));
        let content = match self.page {
            Page::Preferences => self.preferences(cx),
            Page::Guide => self.guide(cx),
            Page::Create => self.create(window.viewport_size().width.into(), cx),
            Page::Setup => self.setup(cx),
            Page::Board => self.board(cx),
            Page::Jobs => self.jobs_view(cx),
            Page::Library => self.gallery(window.viewport_size().width.into(), cx),
        };
        let mut body = div().flex().flex_col().flex_1().min_w_0().min_h_0().child(
            div()
                .id("studio-scroll")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .px(px(BODY_PADDING))
                .pt(px(BODY_TOP))
                .pb(px(BODY_PADDING))
                .child(content),
        );
        if !self.notice.is_empty() {
            body = body.child(
                div()
                    .px(px(BODY_PADDING))
                    .py_2()
                    .border_t_1()
                    .border_color(theme.border)
                    .bg(theme.muted)
                    .text_sm()
                    .line_clamp(3)
                    .child(self.notice.clone()),
            );
        }
        if self.page == Page::Create {
            body = body.child(self.create_toolbar(cx));
        }
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(
                TitleBar::new()
                    .bg(cx.theme().background)
                    .border_color(cx.theme().border)
                    .text_color(cx.theme().foreground)
                    .pl(px(0.))
                    .child(
                        div()
                            .relative()
                            .w_full()
                            .h_full()
                            .child(
                                div()
                                    .absolute()
                                    .top_0()
                                    .left_0()
                                    .size_full()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(self.page_title()),
                                    ),
                            )
                            .child(
                                row()
                                    .w_full()
                                    .h_full()
                                    .justify_between()
                                    .pl(px(80.))
                                    .pr_4()
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child("Metis H3 Studio"),
                                    )
                                    .child(
                                        row()
                                            .gap_1()
                                            .child(glyph(IconName::Cpu, 13., theme.link))
                                            .child(label(cx, tr!("studio.local"))),
                                    ),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .bg(cx.theme().background)
                    .text_color(cx.theme().foreground)
                    .child(
                        col()
                            .w(px(SIDEBAR_WIDTH))
                            .flex_shrink_0()
                            .h_full()
                            .bg(theme.background)
                            .border_r_1()
                            .border_color(theme.border)
                            .p_3()
                            .child(
                                row()
                                    .px_2()
                                    .py_2()
                                    .gap_2()
                                    .child(
                                        div()
                                            .size(px(31.))
                                            .rounded_md()
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .bg(theme.button_primary)
                                            .child(glyph(
                                                IconName::Film,
                                                17.,
                                                theme.button_primary_foreground,
                                            )),
                                    )
                                    .child(
                                        div()
                                            .min_w_0()
                                            .flex()
                                            .flex_col()
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .child("Metis"),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(theme.muted_foreground)
                                                    .child("H3 Studio"),
                                            ),
                                    ),
                            )
                            .child(nav)
                            .child(div().flex_1())
                            .child(utilities),
                    )
                    .child(body),
            )
    }
}

#[cfg(test)]
mod gallery_tests {
    use super::{BODY_PADDING, GALLERY_GAP, GALLERY_TARGET_WIDTH, SIDEBAR_WIDTH, gallery_columns};
    #[test]
    fn adapts_to_window_not_library_size() {
        for (width, expected) in [(810., 3), (1120., 3), (1200., 4), (1440., 5), (1920., 7)] {
            assert_eq!(gallery_columns(width), expected);
        }
        let four = SIDEBAR_WIDTH + 2. * BODY_PADDING + 4. * GALLERY_TARGET_WIDTH + 3. * GALLERY_GAP;
        assert_eq!(gallery_columns(four - 1.), 3);
        assert_eq!(gallery_columns(four), 4);
    }
}
