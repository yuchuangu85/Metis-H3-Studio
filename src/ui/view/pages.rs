use super::components::*;
use super::*;
#[cfg(test)]
use crate::ui::model_snapshot::WEIGHT_INVENTORY;
use download_status::{cancel_button, pause_button, resume_button};
use downloads::ModelDeleteTarget;
use gpui_kit::{assets::IconName, component::ActiveTheme, prelude::FluentBuilder};
use inventory::{
    InventoryStatus, delete_button, file_size_label, inventory_grid, inventory_panel,
    inventory_title,
};

mod download_status;
mod downloads;
mod external;
mod guide;
mod h3;
mod hunyuan;
mod inventory;
mod lora;
mod ltx;
mod ltx_inventory;
mod paths;
mod preferences;
mod settings;
mod setup;
mod upscale;
mod wan;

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

fn settings_section(
    cx: &Context<Studio>,
    icon: IconName,
    title: impl Into<SharedString>,
    description: impl Into<SharedString>,
) -> Div {
    settings_panel(cx).child(
        div()
            .px(px(14.))
            .py(px(13.))
            .border_b_1()
            .border_color(cx.theme().border)
            .child(settings_header(cx, icon, title, description)),
    )
}

fn path_summary_card(
    cx: &Context<Studio>,
    icon: IconName,
    label: &'static str,
    ready: bool,
    missing: &'static str,
    path: &Path,
) -> Div {
    let theme = cx.theme();
    settings_summary_card(
        cx,
        icon,
        label,
        if ready {
            tr!("settings.engine_ready")
        } else {
            missing
        },
        if ready { theme.success } else { theme.warning },
        shown(Some(path)),
    )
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
