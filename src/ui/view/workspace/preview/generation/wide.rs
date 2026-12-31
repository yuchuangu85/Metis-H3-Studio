use super::*;

impl Reactor<'_> {
    pub(super) fn wide(&self) -> Div {
        let main = div()
            .flex_1()
            .min_h_0()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(self.prompt_panel())
            .child(self.encoder_panel())
            .child(self.core())
            .child(self.vae())
            .child(self.output_panel());
        div()
            .size_full()
            .relative()
            .overflow_hidden()
            .rounded(px(12.))
            .border_1()
            .border_color(self.neon.opacity(0.18))
            .bg(linear_gradient(
                135.,
                linear_color_stop(self.bg_top, 0.),
                linear_color_stop(self.bg_bottom, 1.),
            ))
            .p(px(16.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(self.header())
            .child(main)
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap(px(5.))
                    .pt(px(5.))
                    .border_t_1()
                    .border_color(self.neon.opacity(0.18))
                    .child(self.trace())
                    .child(self.params(false))
                    .child(self.process_row()),
            )
    }

    fn kick(&self, number: &'static str, label: &'static str) -> Div {
        div()
            .flex()
            .items_center()
            .gap(px(5.))
            .child(
                div()
                    .font_family(self.mono.clone())
                    .text_size(px(8.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(self.neon)
                    .child(number),
            )
            .child(div().w(px(16.)).h(px(1.)).bg(self.neon.opacity(0.3)))
            .child(
                div()
                    .font_family(self.mono.clone())
                    .text_size(px(8.5))
                    .text_color(self.muted)
                    .child(label),
            )
    }

    fn header(&self) -> Div {
        div()
            .flex()
            .items_start()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(1.))
                    .child(
                        div()
                            .font_family(self.mono.clone())
                            .text_size(px(8.5))
                            .text_color(self.muted)
                            .child("METIS H3  //  NEURAL SYNTHESIS CORE"),
                    )
                    .child(
                        div()
                            .flex()
                            .items_baseline()
                            .gap(px(6.))
                            .child(
                                div()
                                    .text_size(px(24.))
                                    .font_weight(FontWeight::LIGHT)
                                    .text_color(self.ice)
                                    .child("LATENT"),
                            )
                            .child(
                                div()
                                    .text_size(px(24.))
                                    .font_weight(FontWeight::LIGHT)
                                    .text_color(self.neon)
                                    .child("REACTOR"),
                            ),
                    )
                    .child(
                        div()
                            .font_family(self.mono.clone())
                            .text_size(px(9.))
                            .text_color(self.muted)
                            .child(format!(
                                "{}  /  {} × {}  /  {}  /  {} STEPS  /  SEED {}",
                                self.request.family.mode_label(self.request.mode),
                                self.request.width,
                                self.request.height,
                                self.duration,
                                self.request.steps,
                                self.request.seed
                            )),
                    ),
            )
            .child(div().flex_1())
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_end()
                    .gap(px(5.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(5.))
                            .px(px(7.))
                            .py(px(3.))
                            .border_1()
                            .border_color(self.neon.opacity(0.35))
                            .rounded(px(2.))
                            .bg(self.neon.opacity(0.05))
                            .child(div().size(px(5.)).rounded_full().bg(self.neon))
                            .child(
                                div()
                                    .font_family(self.mono.clone())
                                    .text_size(px(8.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(self.neon.opacity(0.9))
                                    .child("SYNTHESIS ACTIVE"),
                            ),
                    )
                    .child(
                        div()
                            .font_family(self.mono.clone())
                            .text_size(px(9.5))
                            .text_color(self.muted)
                            .child(format!(
                                "{}  ·  {}",
                                self.progress.stage.label(),
                                self.progress.step_text()
                            )),
                    ),
            )
    }

    fn prompt_panel(&self) -> Div {
        let token_count = self
            .progress
            .tokens
            .map(|count| count.to_string())
            .unwrap_or_else(|| "—".to_owned());
        let mut token_cloud = div()
            .flex()
            .flex_wrap()
            .justify_center()
            .gap(px(3.))
            .w_full()
            .h(px(270.))
            .overflow_hidden();
        for token in reactor_tokens(&self.request.prompt) {
            let hot = reactor_token_hot(&token);
            token_cloud = token_cloud.child(
                div()
                    .px(px(4.))
                    .py(px(1.5))
                    .rounded(px(2.))
                    .border_1()
                    .border_color(if hot {
                        self.neon.opacity(0.45)
                    } else {
                        self.neon.opacity(0.12)
                    })
                    .bg(if hot {
                        self.neon.opacity(0.14)
                    } else {
                        self.neon.opacity(0.035)
                    })
                    .text_size(px(9.))
                    .line_height(relative(1.25))
                    .text_color(if hot {
                        self.ice
                    } else {
                        self.ice.opacity(0.66)
                    })
                    .child(token),
            );
        }
        div()
            .w(px(210.))
            .flex_shrink_0()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(5.))
            .child(self.kick("01", "PROMPT INGRESS"))
            .child(token_cloud)
            .child(div().w_full().h(px(1.)).bg(self.neon.opacity(0.16)))
            .child(
                div()
                    .font_family(self.mono.clone())
                    .text_size(px(8.))
                    .text_color(self.muted)
                    .text_center()
                    .child(format!(
                        "{token_count} TOKENS   {} × {}   {}   SEED {}",
                        self.request.width, self.request.height, self.duration, self.request.seed
                    )),
            )
    }

    fn encoder_panel(&self) -> Div {
        let mut embed_grid = div().grid().grid_cols(7).gap(px(4.)).w(px(104.));
        for row in 0..19 {
            let rowf = row as f32;
            for col in 0..7 {
                let ridge = (-((rowf - (col as f32 * 2.5 + 3.0)).powi(2)) / 28.0).exp();
                let brightness = (0.08
                    + 0.82 * ridge * (0.55 + ((row * 17 + col * 29) % 11) as f32 / 24.))
                    .clamp(0.04, 0.95);
                embed_grid = embed_grid.child(
                    div()
                        .size(px(8.))
                        .rounded_full()
                        .bg(self.neon.opacity(brightness)),
                );
            }
        }
        div()
            .w(px(114.))
            .flex_shrink_0()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(4.))
            .child(self.kick("02", "ENCODE"))
            .child(embed_grid)
            .child(
                div()
                    .text_size(px(10.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(self.ice)
                    .child("TEXT ENCODER"),
            )
            .child(
                div()
                    .font_family(self.mono.clone())
                    .text_size(px(8.))
                    .text_color(self.muted)
                    .child("INT8 · CONDITION"),
            )
    }

    fn core(&self) -> Div {
        let core_box = div()
            .relative()
            .w(px(500.))
            .h(px(500.))
            .child(
                div()
                    .absolute()
                    .inset(px(70.))
                    .rounded_full()
                    .bg(self.neon.opacity(0.045)),
            )
            .child(
                svg()
                    .data(include_bytes!("../../../../../../assets/reactor-core.svg"))
                    .size_full(),
            )
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .font_family(self.mono.clone())
                            .text_size(px(8.5))
                            .text_color(self.muted)
                            .child("DIFFUSION CORE"),
                    )
                    .child(
                        div()
                            .text_size(px(64.))
                            .font_weight(FontWeight::LIGHT)
                            .text_color(self.ice)
                            .child("DiT"),
                    )
                    .child(
                        div()
                            .text_size(px(14.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(self.ice)
                            .child(tr!("reactor.core")),
                    )
                    .child(
                        div()
                            .font_family(self.mono.clone())
                            .text_size(px(8.5))
                            .text_color(self.muted)
                            .child("INT8 · ConvRot"),
                    ),
            )
            .child(
                div()
                    .absolute()
                    .bottom(px(48.))
                    .left(px(0.))
                    .right(px(0.))
                    .flex()
                    .justify_center()
                    .when(self.lora_active, |p| p.child(self.lora_badge())),
            );
        div()
            .flex_1()
            .min_w(px(400.))
            .h_full()
            .flex()
            .items_center()
            .justify_center()
            .child(core_box)
    }

    fn lora_badge(&self) -> Div {
        div()
            .flex()
            .items_center()
            .gap(px(6.))
            .px(px(8.))
            .py(px(4.))
            .border_1()
            .border_color(self.gold.opacity(0.42))
            .rounded(px(2.))
            .bg(self.gold.opacity(0.08))
            .child(
                div()
                    .font_family(self.mono.clone())
                    .text_size(px(8.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(self.gold)
                    .child("◆"),
            )
            .child(
                div()
                    .text_size(px(9.))
                    .text_color(self.gold)
                    .child(tr!("ui.lora_inventory")),
            )
            .child(
                div()
                    .font_family(self.mono.clone())
                    .text_size(px(8.))
                    .text_color(self.gold.opacity(0.55))
                    .child("ENABLED"),
            )
    }

    fn vae(&self) -> Div {
        div()
            .w(px(88.))
            .flex_shrink_0()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(4.))
            .child(
                div()
                    .font_family(self.mono.clone())
                    .text_size(px(8.))
                    .text_color(self.muted)
                    .child("05  DECODE"),
            )
            .child(
                div()
                    .size(px(62.))
                    .rounded_full()
                    .border_1()
                    .border_color(self.neon.opacity(0.45))
                    .bg(self.neon.opacity(0.05))
                    .flex()
                    .items_center()
                    .justify_center()
                    .font_family(self.mono.clone())
                    .text_size(px(17.))
                    .text_color(self.ice)
                    .child("VAE"),
            )
            .child(
                div()
                    .text_size(px(9.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(self.ice)
                    .child(if self.is_image { "IMAGE" } else { "VIDEO" }),
            )
            .child(
                div()
                    .font_family(self.mono.clone())
                    .text_size(px(8.))
                    .text_color(self.muted)
                    .child("→ RGB"),
            )
    }

    fn output_frame(&self) -> Div {
        let out_kind = if self.is_image {
            "IMAGE"
        } else {
            "VIDEO STREAM"
        };
        let out_frame = div()
            .relative()
            .w_full()
            .h(px(126.))
            .overflow_hidden()
            .rounded(px(3.))
            .border_1()
            .border_color(self.neon.opacity(0.5))
            .bg(linear_gradient(
                135.,
                linear_color_stop(rgb(0x07221a), 0.),
                linear_color_stop(self.neon.opacity(0.18), 1.),
            ))
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(2.))
                    .child(glyph(
                        if self.is_image {
                            IconName::Image
                        } else {
                            IconName::Play
                        },
                        26.,
                        self.neon.opacity(0.8),
                    ))
                    .child(
                        div()
                            .text_size(px(9.5))
                            .text_color(self.ice.opacity(0.85))
                            .child(tr!("common.running")),
                    ),
            )
            .child(
                div()
                    .absolute()
                    .top(px(4.))
                    .left(px(6.))
                    .font_family(self.mono.clone())
                    .text_size(px(7.))
                    .text_color(self.ice.opacity(0.55))
                    .child(out_kind),
            )
            .child(
                div()
                    .absolute()
                    .bottom(px(4.))
                    .right(px(6.))
                    .font_family(self.mono.clone())
                    .text_size(px(8.))
                    .text_color(self.ice.opacity(0.7))
                    .child(self.request.advanced.duration_seconds.map_or_else(
                        || "00:00.00".to_string(),
                        |seconds| format!("00:{seconds:02}.00"),
                    )),
            );
        out_frame.children(self.output_corners())
    }

    fn output_corners(&self) -> [Div; 4] {
        [
            div()
                .absolute()
                .top(px(3.))
                .left(px(3.))
                .size(px(10.))
                .border_t_1()
                .border_l_1()
                .border_color(self.neon.opacity(0.8)),
            div()
                .absolute()
                .top(px(3.))
                .right(px(3.))
                .size(px(10.))
                .border_t_1()
                .border_r_1()
                .border_color(self.neon.opacity(0.8)),
            div()
                .absolute()
                .bottom(px(3.))
                .left(px(3.))
                .size(px(10.))
                .border_b_1()
                .border_l_1()
                .border_color(self.neon.opacity(0.8)),
            div()
                .absolute()
                .bottom(px(3.))
                .right(px(3.))
                .size(px(10.))
                .border_b_1()
                .border_r_1()
                .border_color(self.neon.opacity(0.8)),
        ]
    }

    fn output_panel(&self) -> Div {
        let out_codec = if self.is_image {
            "PNG"
        } else {
            "MP4 · H.264 + AAC"
        };
        let out_spec = if self.is_image {
            format!("{} × {}", self.request.width, self.request.height)
        } else {
            format!(
                "{} × {} · 24 FPS · {}",
                self.request.width, self.request.height, self.duration
            )
        };
        let mut output_panel = div()
            .w(px(224.))
            .flex_shrink_0()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(4.))
            .child(self.kick("06", "OUTPUT EMIT"))
            .child(self.output_frame())
            .child(
                div()
                    .font_family(self.mono.clone())
                    .text_size(px(8.5))
                    .text_color(self.muted)
                    .text_center()
                    .child(out_codec),
            )
            .child(
                div()
                    .font_family(self.mono.clone())
                    .text_size(px(8.5))
                    .text_color(self.ice.opacity(0.8))
                    .text_center()
                    .child(out_spec),
            );
        if !self.is_image {
            output_panel = output_panel.child(
                div()
                    .w_full()
                    .flex()
                    .justify_center()
                    .pt(px(5.))
                    .border_t_1()
                    .border_color(self.neon.opacity(0.13))
                    .child(
                        div()
                            .font_family(self.mono.clone())
                            .text_size(px(8.))
                            .text_color(self.muted)
                            .child(tr!("guide.modelroles.av")),
                    ),
            );
        }
        output_panel
    }

    fn trace_tiles(&self) -> Div {
        let mut trace_tiles = div().flex().items_center().gap(px(4.));
        let ticks = ["20", "15", "10", "05", "00"];
        let clarity_now = self.progress.ratio();
        for (i, tick) in ticks.iter().enumerate() {
            let clarity = i as f32 / 4.;
            let active = clarity_now >= clarity * 0.9;
            let mut pixels = div()
                .absolute()
                .inset(px(3.))
                .flex()
                .flex_wrap()
                .gap(px(2.));
            for k in 0..20 {
                let alpha = (0.05 + clarity * 0.55)
                    * (((k * 37 + i * 29) % 10) as f32 / 10.)
                    * if active { 1. } else { 0.55 };
                pixels = pixels.child(
                    div()
                        .w(px(3.))
                        .h(px(3.))
                        .rounded(px(1.))
                        .bg(self.neon.opacity(alpha.clamp(0., 0.8))),
                );
            }
            trace_tiles = trace_tiles.child(
                div()
                    .relative()
                    .w(px(46.))
                    .h(px(26.))
                    .rounded(px(2.))
                    .overflow_hidden()
                    .border_1()
                    .border_color(if i == 4 || active {
                        self.neon.opacity(0.55)
                    } else {
                        self.neon.opacity(0.16)
                    })
                    .bg(rgb(0x061a15))
                    .child(pixels)
                    .child(
                        div()
                            .absolute()
                            .bottom(px(1.))
                            .right(px(2.))
                            .font_family(self.mono.clone())
                            .text_size(px(6.5))
                            .text_color(self.ice.opacity(0.62))
                            .child(*tick),
                    ),
            );
        }
        trace_tiles
    }

    fn trace(&self) -> Div {
        let (step_done, step_total) = self.progress.steps();
        div()
            .flex()
            .items_center()
            .justify_center()
            .gap(px(8.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_end()
                    .child(
                        div()
                            .font_family(self.mono.clone())
                            .text_size(px(8.))
                            .text_color(self.muted)
                            .child("04  LATENT TRACE"),
                    )
                    .child(
                        div()
                            .flex()
                            .items_baseline()
                            .gap(px(3.))
                            .child(
                                div()
                                    .font_family(self.mono.clone())
                                    .text_size(px(24.))
                                    .font_weight(FontWeight::LIGHT)
                                    .text_color(self.neon)
                                    .child(format!("{step_done:02}")),
                            )
                            .child(
                                div()
                                    .font_family(self.mono.clone())
                                    .text_size(px(9.))
                                    .text_color(self.muted)
                                    .child(format!("/ {step_total:02}  DENOISE")),
                            ),
                    ),
            )
            .child(self.trace_tiles())
    }

    fn process_row(&self) -> Div {
        div()
            .w_full()
            .flex()
            .items_center()
            .gap(px(5.))
            .child(
                div()
                    .font_family(self.mono.clone())
                    .text_size(px(8.5))
                    .text_color(self.muted)
                    .child(tr!("reactor.process_title")),
            )
            .child(self.process(false))
            .child(div().flex_1())
            .child(
                div()
                    .max_w(px(430.))
                    .truncate()
                    .font_family(self.mono.clone())
                    .text_size(px(8.5))
                    .text_color(self.muted.opacity(0.78))
                    .child(self.progress.detail(140)),
            )
    }
}

fn reactor_tokens(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for word in text.split_whitespace() {
        let width = if word.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)) {
            4
        } else {
            18
        };
        let mut rest = word;
        while !rest.is_empty() {
            let end = rest
                .char_indices()
                .nth(width)
                .map_or(rest.len(), |(i, _)| i);
            let (part, next) = rest.split_at(end);
            out.push(part.to_owned());
            rest = next;
            if out.len() >= 52 {
                return out;
            }
        }
    }
    out
}

fn reactor_token_hot(token: &str) -> bool {
    [
        "水墨", "重彩", "齐天", "凤翅", "红绸", "泼墨", "飞白", "泥金", "金光", "云海",
    ]
    .iter()
    .any(|word| token.contains(word))
}

#[cfg(test)]
mod tests {
    use super::reactor_tokens;

    #[test]
    fn prompt_preview_chunks_unicode_without_materializing_the_entire_word() {
        assert_eq!(
            reactor_tokens("风吹水面起波   abc🌊"),
            ["风吹水面", "起波", "abc🌊"]
        );
        assert_eq!(reactor_tokens(&"a".repeat(65536)), vec!["a".repeat(18); 52]);
    }
}
