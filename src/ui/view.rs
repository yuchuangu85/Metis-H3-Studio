use gpui_kit::{
    assets::IconName,
    component::{ActiveTheme, Sizable},
    prelude::FluentBuilder,
};

use super::*;
use crate::queue::Job;

const PAGE_GAP: f32 = 8.;
const BUTTON_HEIGHT: f32 = 26.;
mod workspace;
fn col() -> Div {
    div().flex().flex_col().gap_2()
}
fn row() -> Div {
    div().flex().items_center().gap_1()
}
fn card(cx: &Context<Studio>) -> Div {
    col()
        .p_3()
        .rounded(px(4.))
        .bg(cx.theme().group_box)
        .border_1()
        .border_color(cx.theme().border)
}
fn label(cx: &Context<Studio>, t: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(11.5))
        .text_color(cx.theme().muted_foreground)
        .child(t.into())
}
fn title(t: &'static str) -> Div {
    div()
        .text_size(px(14.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(t)
}

fn section_heading(cx: &Context<Studio>, icon: IconName, name: &'static str) -> Div {
    row()
        .min_w_0()
        .child(glyph(icon, 13., cx.theme().muted_foreground))
        .child(
            div()
                .text_size(px(11.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(cx.theme().foreground)
                .child(name),
        )
}

fn badge(cx: &Context<Studio>, text: impl Into<SharedString>) -> Div {
    div()
        .px(px(6.))
        .py(px(2.))
        .text_size(px(10.))
        .rounded(px(3.))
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
        .min_h(px(190.))
        .p(px(18.))
        .child(
            div()
                .size(px(38.))
                .rounded(px(6.))
                .flex()
                .items_center()
                .justify_center()
                .bg(cx.theme().button_secondary)
                .child(glyph(icon, 20., cx.theme().link)),
        )
        .child(
            div()
                .text_size(px(13.))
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
        theme.link.opacity(0.2)
    } else {
        theme.button_secondary_hover
    };
    let bg = if on {
        theme.link.opacity(0.14)
    } else {
        theme.button_secondary
    };
    let fg = if on {
        theme.link
    } else {
        theme.button_secondary_foreground
    };
    let border = if on {
        theme.link.opacity(0.45)
    } else {
        theme.border
    };
    div()
        .id(id.into())
        .h(px(BUTTON_HEIGHT))
        .px(px(8.))
        .rounded(px(4.))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .border_1()
        .border_color(border)
        .text_size(px(11.))
        .bg(bg)
        .text_color(fg)
        .hover(move |s| s.bg(hover))
        .on_click(cx.listener(move |u, _, w, cx| f(u, w, cx)))
        .child(text.into())
}
fn primary_btn(
    id: impl Into<SharedString>,
    text: impl Into<SharedString>,
    cx: &Context<Studio>,
    f: impl Fn(&mut Studio, &mut Window, &mut Context<Studio>) + 'static,
) -> impl IntoElement {
    let theme = cx.theme();
    div()
        .id(id.into())
        .h(px(BUTTON_HEIGHT))
        .px(px(10.))
        .rounded(px(4.))
        .flex()
        .items_center()
        .justify_center()
        .gap_1()
        .border_1()
        .border_color(theme.button_primary)
        .bg(theme.button_primary)
        .text_color(theme.button_primary_foreground)
        .text_size(px(11.5))
        .font_weight(FontWeight::SEMIBOLD)
        .cursor_pointer()
        .hover(move |s| s.bg(theme.button_primary_hover))
        .on_click(cx.listener(move |u, _, w, cx| f(u, w, cx)))
        .child(text.into())
}
fn num(cx: &Context<Studio>, name: &'static str, f: &Entity<InputState>) -> Div {
    col()
        .w(px(92.))
        .gap_1()
        .child(label(cx, name))
        .child(Input::new(f).small())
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
        (0xf2f3f1, 0xe8e9e6, 0xffffff, 0x8e939a)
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
                    .text_size(px(10.5))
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
            .child(label(cx, tr!("ui.guide_help")))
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
                    .child(primary_btn(
                        "confirm-download",
                        tr!("ui.confirm_download"),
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

    fn sr_mode(&self) -> Option<Mode> {
        if self.mode.upscale() {
            Some(self.mode)
        } else {
            self.workflow.post_upscale
        }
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
            actions = actions.child(primary_btn(
                format!("apply-{}", j.id),
                tr!("ui.apply_refmod"),
                cx,
                move |u, w, cx| {
                    u.mode(Mode::RefModVideo, w, cx);
                    u.workflow.source = Some(p.clone());
                    u.go_workspace(Page::Create, cx);
                },
            ));
        }
        if let Some(p) = j
            .output
            .clone()
            .filter(|_| j.status == Status::Done && j.request.mode != Mode::RefModBake)
        {
            let image = backend::image_output(&j.request);
            actions = actions.child(primary_btn(
                format!("open-{}", j.id),
                if image {
                    tr!("ui.view_image")
                } else {
                    tr!("ui.play_video")
                },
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
                        u.go_workspace(Page::Create, cx);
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
        self.sync_preview_video(window);
        self.shell(window, cx)
    }
}
