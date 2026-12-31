use super::*;

fn lora_info(path: &Path) -> (String, Option<String>) {
    if let Some(model) = crate::download::lora_models()
        .into_iter()
        .find(|model| model.files.iter().any(|file| path.ends_with(&file.path)))
    {
        return (model.name, Some(model.trigger));
    }
    let name = path
        .file_stem()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string());
    (name, None)
}

impl Studio {
    pub(super) fn inspector_lora(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let Some(lora) = self.form.lora.as_deref() else {
            return self.empty_lora(cx);
        };
        let enabled = self.form.lora_enabled;
        let controls = div()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .items_end()
            .gap(px(5.))
            .child(
                badge(cx, tr!("ui.lora_change"))
                    .id(format!("pick-{:?}", Slot::Lora))
                    .cursor_pointer()
                    .hover(move |s| s.bg(theme.button_secondary_hover))
                    .on_click(cx.listener(|u, _, w, cx| u.choose(Slot::Lora, w, cx))),
            )
            .child(
                Checkbox::new("lora-enabled")
                    .checked(enabled)
                    .accessibility_label(tr!("ui.lora_enabled"))
                    .on_click(cx.listener(|u, checked: &bool, _, cx| {
                        u.form.lora_enabled = *checked;
                        cx.notify();
                    })),
            );
        div()
            .flex()
            .flex_col()
            .gap(px(5.))
            .w_full()
            .py(px(8.))
            .border_t_1()
            .border_b_1()
            .border_color(theme.border)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .child(glyph(IconName::Sparkles, 12., theme.link))
                    .child(
                        div()
                            .text_size(px(9.5))
                            .text_color(theme.muted_foreground)
                            .child(tr!("ui.lora_inventory")),
                    )
                    .child(div().flex_1())
                    .child(badge(cx, tr!("ui.lora_optional"))),
            )
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap(px(10.))
                    .child(self.lora_description(lora, enabled, cx))
                    .child(controls),
            )
    }

    fn lora_description(&self, lora: &Path, enabled: bool, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let (name, trigger) = lora_info(lora);
        let relative = lora
            .strip_prefix(&self.settings.models)
            .unwrap_or(lora)
            .display()
            .to_string();
        let name_color = if enabled {
            theme.foreground
        } else {
            theme.muted_foreground
        };
        let mut info = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(3.))
            .child(
                div()
                    .text_size(px(11.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(name_color)
                    .truncate()
                    .child(name),
            )
            .child(
                div()
                    .min_w_0()
                    .text_size(px(9.5))
                    .text_color(theme.muted_foreground)
                    .truncate()
                    .child(relative),
            );
        if let Some(trigger) = trigger {
            info = info.child(
                div()
                    .text_size(px(9.5))
                    .text_color(theme.muted_foreground)
                    .child(tr!("ui.lora_trigger", trigger.as_str())),
            );
        }
        info
    }

    fn empty_lora(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .w_full()
            .py(px(8.))
            .border_t_1()
            .border_b_1()
            .border_color(theme.border)
            .child(glyph(IconName::Sparkles, 12., theme.muted_foreground))
            .child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        div()
                            .text_size(px(10.))
                            .text_color(theme.muted_foreground)
                            .child(tr!("ui.lora_none")),
                    )
                    .child(
                        div()
                            .text_size(px(9.))
                            .text_color(theme.muted_foreground)
                            .child(tr!("ui.lora_help")),
                    ),
            )
            .child(btn(
                format!("pick-{:?}", Slot::Lora),
                tr!("ui.choose_lora"),
                false,
                cx,
                |u, w, cx| u.choose(Slot::Lora, w, cx),
            ))
    }
}

#[cfg(test)]
mod tests {
    use super::{Path, lora_info};

    #[test]
    fn catalog_lora_uses_its_display_name() {
        let model = &crate::download::lora_models()[0];
        let file = Path::new("/models").join(&model.files[0].path);
        assert_eq!(
            lora_info(&file),
            (model.name.clone(), Some(model.trigger.clone()))
        );
        assert_eq!(
            lora_info(Path::new("/tmp/custom.safetensors")),
            ("custom".to_owned(), None)
        );
    }
}
