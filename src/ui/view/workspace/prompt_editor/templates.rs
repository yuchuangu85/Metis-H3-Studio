use super::*;

impl Studio {
    fn prompt_template_card(
        &self,
        index: usize,
        template: &ResolvedTemplate,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let theme = cx.theme();
        let selected = self.prompt_editor.selected_id.as_deref() == Some(template.id.as_str());
        let tpl = template.clone();
        let delete_id = template.id.clone();
        let is_custom = template.custom;
        let tag_color = if template.generated || template.custom {
            theme.link
        } else {
            theme.muted_foreground
        };
        div()
            .id(format!("prompt-editor-tpl-{index}"))
            .flex()
            .flex_col()
            .gap(px(4.))
            .p(px(9.))
            .rounded(px(6.))
            .cursor_pointer()
            .border_1()
            .border_color(if selected { theme.link } else { theme.border })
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
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .on_click(cx.listener(move |u, _, _, cx| {
                                    u.delete_custom_prompt_template(&delete_id, cx);
                                }))
                                .child(glyph(IconName::Trash, 12., theme.muted_foreground)),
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
            )
    }

    pub(super) fn prompt_editor_templates_pane(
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
                list = list.child(self.prompt_template_card(index, template, cx));
            }
        }

        let mut scopes = row().gap(px(4.));
        for (id, label, value) in [
            (
                "tpl-scope-current",
                tr!("ui.prompt_editor_scope_current"),
                TemplateScope::CurrentMode,
            ),
            (
                "tpl-scope-all",
                tr!("ui.prompt_editor_scope_all"),
                TemplateScope::All,
            ),
            (
                "tpl-scope-custom",
                tr!("ui.prompt_editor_scope_custom"),
                TemplateScope::Custom,
            ),
        ] {
            scopes = scopes.child(btn(id, label, scope == value, cx, move |u, _, cx| {
                u.prompt_editor.scope = value;
                cx.notify();
            }));
        }
        let mut insert_modes = row().gap(px(4.));
        for (id, label, value) in [
            (
                "tpl-insert-replace",
                tr!("ui.prompt_editor_replace"),
                InsertMode::Replace,
            ),
            (
                "tpl-insert-append",
                tr!("ui.prompt_editor_append"),
                InsertMode::Append,
            ),
        ] {
            insert_modes =
                insert_modes.child(btn(id, label, insert_mode == value, cx, move |u, _, cx| {
                    u.prompt_editor.insert_mode = value;
                    cx.notify();
                }));
        }
        div()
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
                    .child(scopes),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(6.))
                    .child(inspector_label(cx, tr!("ui.prompt_editor_insert_mode")))
                    .child(insert_modes),
            )
            .child(list)
    }

    pub(super) fn prompt_editor_save_template_bar(
        &self,
        ctx: PromptContext,
        cx: &Context<Self>,
    ) -> Div {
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
                        div().flex_1().min_w_0().child(
                            Input::new(&self.prompt_editor.new_title)
                                .small()
                                .text_size(px(10.5)),
                        ),
                    )
                    .child(btn(
                        "tpl-bind-mode",
                        tr!("ui.prompt_editor_bind_mode", @mode = ctx.family.mode_label(ctx.mode)),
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
}
