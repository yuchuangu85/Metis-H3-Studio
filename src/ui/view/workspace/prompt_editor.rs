use super::*;
use crate::prompt_templates::{
    self, InsertMode, PromptContext, ResolvedTemplate, TemplateScope, TimingCheck,
};

fn snippet(text: &str, max_chars: usize) -> String {
    let compact = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join(" / ");
    let mut out: String = compact.chars().take(max_chars).collect();
    if compact.chars().count() > max_chars {
        out.push('…');
    }
    out
}

fn shot_chips(shots: &[(u32, u32)], cx: &Context<Studio>) -> Div {
    let theme = cx.theme();
    let mut row = div().flex().flex_wrap().gap(px(4.));
    for &(start, end) in shots.iter().take(16) {
        row = row.child(
            div()
                .px(px(6.))
                .py(px(1.5))
                .rounded(px(3.))
                .bg(theme.button_secondary)
                .border_1()
                .border_color(theme.border)
                .text_size(px(9.5))
                .text_color(theme.foreground)
                .child(format!("{start}–{end}s")),
        );
    }
    if shots.len() > 16 {
        row = row.child(badge(cx, format!("+{}", shots.len() - 16)));
    }
    row
}

impl Studio {
    pub(super) fn prompt_editor_overlay(
        &self,
        window_width: f32,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let ctx = self.prompt_context(cx);
        let templates = prompt_templates::templates_for_context(
            ctx,
            &self.prompt_editor.custom_templates,
            self.prompt_editor.scope,
        );

        let panel_w = (window_width - 48.).clamp(720., 960.);
        let family_label = match ctx.family {
            ModelFamily::H3 => tr!("family.h3"),
            ModelFamily::LtxVideo => tr!("family.ltx_video"),
        };
        let duration_badge = if let Some(seconds) = ctx.duration_seconds {
            tr!("ui.seconds", @sec = seconds)
        } else if ctx.mode == Mode::Image {
            tr!("ui.still").to_owned()
        } else {
            tr!("ui.frames_unit", @n = ctx.frames)
        };

        div()
            .id("prompt-editor-backdrop")
            .absolute()
            .inset_0()
            .occlude()
            .flex()
            .items_center()
            .justify_center()
            .bg(theme.background.opacity(0.72))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|u, _, _, cx| {
                    if u.prompt_editor.confirm_clear {
                        u.prompt_editor.confirm_clear = false;
                        cx.notify();
                    } else {
                        u.close_prompt_editor(cx);
                    }
                }),
            )
            .child(
                div()
                    .id("prompt-editor-panel")
                    .relative()
                    .w(px(panel_w))
                    .h(px(620.))
                    .max_h(px(680.))
                    .flex()
                    .flex_col()
                    .rounded(px(8.))
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.group_box)
                    .overflow_hidden()
                    .occlude()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.))
                            .px(px(14.))
                            .py(px(10.))
                            .border_b_1()
                            .border_color(theme.border)
                            .bg(header_bg(cx))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.))
                                    .flex_1()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(8.))
                                            .child(
                                                div()
                                                    .text_size(px(13.))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .child(tr!("ui.prompt_editor_title")),
                                            )
                                            .child(badge(
                                                cx,
                                                format!("{family_label} · {}", ctx.mode.name()),
                                            ))
                                            .child(badge(cx, duration_badge)),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(10.))
                                            .text_color(theme.muted_foreground)
                                            .child(tr!("ui.prompt_editor_help")),
                                    ),
                            )
                            .child(icon_button(
                                "prompt-editor-close",
                                IconName::X,
                                false,
                                tr!("ui.close"),
                                cx,
                                |u, _, _, cx| u.close_prompt_editor(cx),
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_1()
                            .min_h_0()
                            .child(self.prompt_editor_templates_pane(&templates, cx))
                            .child(self.prompt_editor_main_pane(ctx, cx)),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(10.))
                            .px(px(14.))
                            .py(px(9.))
                            .border_t_1()
                            .border_color(theme.border)
                            .bg(header_bg(cx))
                            .child(
                                div()
                                    .text_size(px(10.))
                                    .text_color(theme.muted_foreground)
                                    .child(tr!("ui.prompt_editor_footer_hint")),
                            )
                            .child(
                                row()
                                    .gap(px(8.))
                                    .child(btn(
                                        "prompt-editor-cancel",
                                        tr!("common.cancel"),
                                        false,
                                        cx,
                                        |u, _, cx| u.close_prompt_editor(cx),
                                    ))
                                    .child(primary_btn(
                                        "prompt-editor-apply",
                                        tr!("ui.prompt_editor_apply"),
                                        cx,
                                        |u, w, cx| u.apply_prompt_editor(w, cx),
                                    )),
                            ),
                    )
                    .when(self.prompt_editor.confirm_clear, |panel| {
                        panel.child(self.prompt_editor_clear_dialog(cx))
                    }),
            )
    }

    fn prompt_editor_clear_dialog(&self, cx: &Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .id("prompt-editor-clear-backdrop")
            .absolute()
            .inset_0()
            .occlude()
            .flex()
            .items_center()
            .justify_center()
            .bg(theme.background.opacity(0.62))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|u, _, _, cx| {
                    cx.stop_propagation();
                    u.prompt_editor.confirm_clear = false;
                    cx.notify();
                }),
            )
            .child(
                div()
                    .id("prompt-editor-clear-dialog")
                    .w(px(360.))
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .p(px(16.))
                    .rounded(px(8.))
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.group_box)
                    .occlude()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        row()
                            .gap(px(8.))
                            .child(glyph(IconName::TriangleAlert, 16., theme.danger))
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.foreground)
                                    .child(tr!("ui.prompt_editor_clear_title")),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(theme.muted_foreground)
                            .child(tr!("ui.prompt_editor_clear_desc")),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_end()
                            .gap(px(8.))
                            .pt(px(4.))
                            .child(btn(
                                "prompt-editor-clear-cancel",
                                tr!("common.cancel"),
                                false,
                                cx,
                                |u, _, cx| {
                                    u.prompt_editor.confirm_clear = false;
                                    cx.notify();
                                },
                            ))
                            .child(
                                div()
                                    .id("prompt-editor-clear-confirm")
                                    .h(px(BUTTON_HEIGHT))
                                    .px(px(10.))
                                    .rounded(px(4.))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .border_1()
                                    .border_color(theme.danger)
                                    .bg(theme.danger.opacity(0.16))
                                    .text_color(theme.danger)
                                    .text_size(px(11.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .hover(|s| s.bg(theme.danger.opacity(0.24)))
                                    .on_click(cx.listener(|u, _, w, cx| {
                                        u.prompt_editor.confirm_clear = false;
                                        u.prompt_editor.text.update(cx, |state, cx| {
                                            state.replace_all("", w, cx);
                                        });
                                        let focus = u.prompt_editor.text.read(cx).focus_handle(cx);
                                        w.focus(&focus, cx);
                                        cx.notify();
                                    }))
                                    .child(tr!("ui.prompt_editor_confirm_clear")),
                            ),
                    ),
            )
    }

    fn prompt_editor_templates_pane(
        &self,
        templates: &[ResolvedTemplate],
        cx: &Context<Self>,
    ) -> Div {
        let theme = cx.theme();
        let scope = self.prompt_editor.scope;
        let insert_mode = self.prompt_editor.insert_mode;

        let mut list = div()
            .id("prompt-editor-template-list")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(6.));

        if templates.is_empty() {
            list = list.child(
                div()
                    .p(px(14.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.background)
                    .text_size(px(10.5))
                    .text_color(theme.muted_foreground)
                    .child(tr!("ui.prompt_editor_empty_templates")),
            );
        } else {
            for (index, template) in templates.iter().enumerate() {
                let selected = self.prompt_editor.selected_id.as_deref()
                    == Some(template.id.as_str());
                let tpl = template.clone();
                let delete_id = template.id.clone();
                let is_custom = template.custom;
                let tag_color = if template.generated || template.custom {
                    theme.link
                } else {
                    theme.muted_foreground
                };
                list = list.child(
                    div()
                        .id(format!("prompt-editor-tpl-{index}"))
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .p(px(9.))
                        .rounded(px(6.))
                        .cursor_pointer()
                        .border_1()
                        .border_color(if selected {
                            theme.link
                        } else {
                            theme.border
                        })
                        .bg(if selected {
                            theme.link.opacity(0.10)
                        } else {
                            theme.background
                        })
                        .hover(|s| s.border_color(theme.link.opacity(0.75)))
                        .on_click(cx.listener(move |u, _, w, cx| {
                            u.select_prompt_template(&tpl, w, cx);
                        }))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(6.))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .text_size(px(11.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme.foreground)
                                        .child(template.title.clone()),
                                )
                                .when(is_custom, |row_div| {
                                    row_div.child(
                                        div()
                                            .id(format!("delete-custom-tpl-{index}"))
                                            .p(px(3.))
                                            .rounded(px(4.))
                                            .cursor_pointer()
                                            .hover(|s| s.bg(theme.danger.opacity(0.14)))
                                            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                                cx.stop_propagation()
                                            })
                                            .on_click(cx.listener(move |u, _, _, cx| {
                                                u.delete_custom_prompt_template(&delete_id, cx);
                                            }))
                                            .child(glyph(
                                                IconName::Trash,
                                                12.,
                                                theme.muted_foreground,
                                            )),
                                    )
                                }),
                        )
                        .child(
                            div()
                                .text_size(px(9.5))
                                .text_color(tag_color)
                                .child(template.tag.clone()),
                        )
                        .child(
                            div()
                                .text_size(px(10.))
                                .text_color(theme.muted_foreground)
                                .child(snippet(&template.text, 88)),
                        ),
                );
            }
        }

        let pane = div()
            .w(px(344.))
            .flex_shrink_0()
            .h_full()
            .min_h_0()
            .flex()
            .flex_col()
            .gap(px(8.))
            .p(px(12.))
            .border_r_1()
            .border_color(theme.border)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(6.))
                    .child(
                        row()
                            .gap(px(4.))
                            .child(btn(
                                "tpl-scope-current",
                                tr!("ui.prompt_editor_scope_current"),
                                scope == TemplateScope::CurrentMode,
                                cx,
                                |u, _, cx| {
                                    u.prompt_editor.scope = TemplateScope::CurrentMode;
                                    cx.notify();
                                },
                            ))
                            .child(btn(
                                "tpl-scope-all",
                                tr!("ui.prompt_editor_scope_all"),
                                scope == TemplateScope::All,
                                cx,
                                |u, _, cx| {
                                    u.prompt_editor.scope = TemplateScope::All;
                                    cx.notify();
                                },
                            ))
                            .child(btn(
                                "tpl-scope-custom",
                                tr!("ui.prompt_editor_scope_custom"),
                                scope == TemplateScope::Custom,
                                cx,
                                |u, _, cx| {
                                    u.prompt_editor.scope = TemplateScope::Custom;
                                    cx.notify();
                                },
                            )),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(6.))
                    .child(inspector_label(cx, tr!("ui.prompt_editor_insert_mode")))
                    .child(
                        row()
                            .gap(px(4.))
                            .child(btn(
                                "tpl-insert-replace",
                                tr!("ui.prompt_editor_replace"),
                                insert_mode == InsertMode::Replace,
                                cx,
                                |u, _, cx| {
                                    u.prompt_editor.insert_mode = InsertMode::Replace;
                                    cx.notify();
                                },
                            ))
                            .child(btn(
                                "tpl-insert-append",
                                tr!("ui.prompt_editor_append"),
                                insert_mode == InsertMode::Append,
                                cx,
                                |u, _, cx| {
                                    u.prompt_editor.insert_mode = InsertMode::Append;
                                    cx.notify();
                                },
                            )),
                    ),
            );

        pane.child(list)
    }

    fn prompt_editor_save_template_bar(&self, ctx: PromptContext, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let bind_current = self.prompt_editor.new_for_current_mode;
        let mut bar = div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .p(px(8.))
            .rounded(px(6.))
            .border_1()
            .border_color(theme.link.opacity(0.45))
            .bg(theme.background)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(
                                Input::new(&self.prompt_editor.new_title)
                                    .small()
                                    .text_size(px(10.5)),
                            ),
                    )
                    .child(btn(
                        "tpl-bind-mode",
                        tr!("ui.prompt_editor_bind_mode", @mode = ctx.mode.name()),
                        bind_current,
                        cx,
                        |u, _, cx| {
                            u.prompt_editor.new_for_current_mode = true;
                            cx.notify();
                        },
                    ))
                    .child(btn(
                        "tpl-bind-all",
                        tr!("ui.prompt_editor_bind_all"),
                        !bind_current,
                        cx,
                        |u, _, cx| {
                            u.prompt_editor.new_for_current_mode = false;
                            cx.notify();
                        },
                    ))
                    .child(primary_btn(
                        "tpl-save-confirm",
                        tr!("ui.prompt_editor_save_template"),
                        cx,
                        |u, w, cx| u.save_custom_prompt_template(w, cx),
                    ))
                    .child(btn(
                        "tpl-save-cancel",
                        tr!("common.cancel"),
                        false,
                        cx,
                        |u, _, cx| {
                            u.prompt_editor.adding = false;
                            u.prompt_editor.form_error = None;
                            cx.notify();
                        },
                    )),
            );

        if let Some(error) = &self.prompt_editor.form_error {
            bar = bar.child(
                div()
                    .text_size(px(10.))
                    .text_color(theme.danger)
                    .child(error.clone()),
            );
        }

        bar
    }

    fn prompt_editor_main_pane(&self, ctx: PromptContext, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let text = self.prompt_editor.text.read(cx).value();
        let adding = self.prompt_editor.adding;
        let chars = text.chars().count();
        let lines = if text.is_empty() {
            0
        } else {
            text.lines().count()
        };
        let check = prompt_templates::validate_prompt_timing(text.as_ref(), ctx);

        let mut toolbar_actions = row().gap(px(6.));
        if ctx.family.supports_timeline(ctx.mode) {
            toolbar_actions = toolbar_actions.child(btn(
                "prompt-editor-insert-range",
                tr!("ui.prompt_editor_insert_range"),
                false,
                cx,
                |u, w, cx| u.insert_next_time_range(w, cx),
            ));
        }
        let has_text = !text.is_empty();
        toolbar_actions = toolbar_actions
            .child(btn(
                "prompt-editor-validate",
                tr!("ui.prompt_editor_validate"),
                false,
                cx,
                |_, _, cx| cx.notify(),
            ))
            .child(btn(
                "tpl-add-toggle",
                tr!("ui.prompt_editor_add_template"),
                adding,
                cx,
                |u, w, cx| {
                    if u.prompt_editor.adding {
                        u.prompt_editor.adding = false;
                        u.prompt_editor.form_error = None;
                        cx.notify();
                    } else {
                        u.start_add_prompt_template(w, cx);
                    }
                },
            ))
            .child(btn(
                "prompt-editor-clear",
                tr!("ui.prompt_editor_clear"),
                false,
                cx,
                move |u, _, cx| {
                    if has_text {
                        u.prompt_editor.confirm_clear = true;
                        cx.notify();
                    }
                },
            ));

        let mut pane = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .min_h_0()
            .flex()
            .flex_col()
            .gap(px(8.))
            .p(px(12.))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        row()
                            .gap(px(8.))
                            .child(inspector_head(cx, tr!("ui.prompt_label")))
                            .child(
                                div()
                                    .text_size(px(10.))
                                    .text_color(theme.muted_foreground)
                                    .child(tr!(
                                        "ui.prompt_editor_chars",
                                        @chars = chars,
                                        @lines = lines
                                    )),
                            ),
                    )
                    .child(toolbar_actions),
            );

        if adding {
            pane = pane.child(self.prompt_editor_save_template_bar(ctx, cx));
        }

        pane.child(
            div()
                .flex_1()
                .min_h_0()
                .overflow_hidden()
                .child(
                    Textarea::new(&self.prompt_editor.text)
                        .h(gpui_kit::relative(1.))
                        .text_size(px(11.5)),
                ),
        )
        .child(self.prompt_editor_validation_box(check, cx))
    }

    fn prompt_editor_validation_box(
        &self,
        check: TimingCheck,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let (icon, accent, bg, border, content): (IconName, Hsla, Hsla, Hsla, Div) = match check {
            TimingCheck::Empty => (
                IconName::Info,
                theme.muted_foreground,
                theme.background,
                theme.border,
                div()
                    .text_size(px(10.5))
                    .text_color(theme.muted_foreground)
                    .child(tr!("ui.prompt_editor_check_empty")),
            ),
            TimingCheck::Untimed => (
                IconName::CircleCheck,
                theme.muted_foreground,
                theme.background,
                theme.border,
                div()
                    .text_size(px(10.5))
                    .text_color(theme.muted_foreground)
                    .child(tr!("ui.prompt_editor_check_untimed")),
            ),
            TimingCheck::ValidTimeline {
                shots,
                total_seconds,
            } => (
                IconName::CircleCheck,
                theme.success,
                theme.success.opacity(0.08),
                theme.success.opacity(0.4),
                div()
                    .flex()
                    .flex_col()
                    .gap(px(5.))
                    .child(
                        div()
                            .text_size(px(10.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.success)
                            .child(tr!(
                                "ui.prompt_editor_check_timeline_ok",
                                @count = shots.len(),
                                @sec = total_seconds
                            )),
                    )
                    .child(shot_chips(&shots, cx)),
            ),
            TimingCheck::ValidRelay { beats, windows } => (
                IconName::CircleCheck,
                theme.success,
                theme.success.opacity(0.08),
                theme.success.opacity(0.4),
                div()
                    .text_size(px(10.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.success)
                    .child(tr!(
                        "ui.prompt_editor_check_relay_ok",
                        @beats = beats,
                        @windows = windows
                    )),
            ),
            TimingCheck::DurationMismatch {
                shots,
                script_seconds,
                message,
                ..
            } => {
                let can_sync = (5..=300).contains(&script_seconds)
                    && self.form.supports_duration();
                let mut body = div()
                    .flex()
                    .flex_col()
                    .gap(px(5.))
                    .child(
                        div()
                            .text_size(px(10.5))
                            .text_color(theme.warning)
                            .child(message),
                    )
                    .child(shot_chips(&shots, cx));
                if can_sync {
                    body = body.child(div().pt(px(2.)).child(btn(
                        "prompt-editor-sync-duration",
                        tr!("ui.prompt_editor_sync_duration", @sec = script_seconds),
                        true,
                        cx,
                        move |u, w, cx| u.sync_duration_from_script(script_seconds, w, cx),
                    )));
                }
                (
                    IconName::TriangleAlert,
                    theme.warning,
                    theme.warning.opacity(0.08),
                    theme.warning.opacity(0.45),
                    body,
                )
            }
            TimingCheck::Error(message) => (
                IconName::CircleX,
                theme.danger,
                theme.danger.opacity(0.08),
                theme.danger.opacity(0.45),
                div()
                    .text_size(px(10.5))
                    .text_color(theme.danger)
                    .child(message),
            ),
        };

        div()
            .id("prompt-editor-validation")
            .flex_shrink_0()
            .max_h(px(150.))
            .overflow_y_scroll()
            .rounded(px(6.))
            .border_1()
            .border_color(border)
            .bg(bg)
            .p(px(9.))
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap(px(7.))
                    .child(div().pt(px(1.)).child(glyph(icon, 14., accent)))
                    .child(div().flex_1().min_w_0().child(content)),
            )
    }
}
