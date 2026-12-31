use super::{Mode, ResolvedTemplate};

pub(super) struct BuiltinTemplate {
    id: &'static str,
    pub(super) mode: Mode,
    title_key: &'static str,
    tag_key: &'static str,
    pub(super) text_key: &'static str,
}

impl BuiltinTemplate {
    pub(super) fn resolve(&self) -> ResolvedTemplate {
        ResolvedTemplate {
            id: self.id.to_owned(),
            title: tr!(self.title_key).to_owned(),
            tag: tr!(self.tag_key).to_owned(),
            text: tr!(self.text_key).to_owned(),
            mode: Some(self.mode),
            custom: false,
            generated: false,
        }
    }
}

pub(super) const BUILTINS: &[BuiltinTemplate] = &[
    BuiltinTemplate {
        id: "builtin-cinematic",
        mode: Mode::TextVideo,
        title_key: "prompt_template.cinematic_title",
        tag_key: "prompt_template.cinematic_tag",
        text_key: "prompt_template.cinematic_text",
    },
    BuiltinTemplate {
        id: "builtin-product",
        mode: Mode::TextVideo,
        title_key: "prompt_template.product_title",
        tag_key: "prompt_template.product_tag",
        text_key: "prompt_template.product_text",
    },
    BuiltinTemplate {
        id: "builtin-dialogue",
        mode: Mode::TextVideo,
        title_key: "prompt_template.dialogue_title",
        tag_key: "prompt_template.dialogue_tag",
        text_key: "prompt_template.dialogue_text",
    },
    BuiltinTemplate {
        id: "builtin-timeline-10s",
        mode: Mode::TextVideo,
        title_key: "prompt_template.timeline_title",
        tag_key: "prompt_template.timeline_tag",
        text_key: "prompt_template.timeline_text",
    },
    BuiltinTemplate {
        id: "builtin-first-last",
        mode: Mode::FirstLast,
        title_key: "prompt_template.first_last_title",
        tag_key: "prompt_template.first_last_tag",
        text_key: "prompt_template.first_last_text",
    },
    BuiltinTemplate {
        id: "builtin-photo-fl",
        mode: Mode::FirstLast,
        title_key: "prompt_template.photo_title",
        tag_key: "prompt_template.photo_tag",
        text_key: "prompt_template.photo_text",
    },
    BuiltinTemplate {
        id: "builtin-reference",
        mode: Mode::Reference,
        title_key: "prompt_template.reference_title",
        tag_key: "prompt_template.reference_tag",
        text_key: "prompt_template.reference_text",
    },
    BuiltinTemplate {
        id: "builtin-audio-drive",
        mode: Mode::Reference,
        title_key: "prompt_template.audio_drive_title",
        tag_key: "prompt_template.reference_tag",
        text_key: "prompt_template.audio_drive_text",
    },
    BuiltinTemplate {
        id: "builtin-photo-ref",
        mode: Mode::Reference,
        title_key: "prompt_template.photo_title",
        tag_key: "prompt_template.photo_tag",
        text_key: "prompt_template.photo_text",
    },
    BuiltinTemplate {
        id: "builtin-image-portrait",
        mode: Mode::Image,
        title_key: "prompt_template.image_portrait_title",
        tag_key: "mode.image",
        text_key: "prompt_template.image_portrait_text",
    },
    BuiltinTemplate {
        id: "builtin-image-product",
        mode: Mode::Image,
        title_key: "prompt_template.image_product_title",
        tag_key: "mode.image",
        text_key: "prompt_template.image_product_text",
    },
    BuiltinTemplate {
        id: "builtin-longclip-joint",
        mode: Mode::LongClip,
        title_key: "prompt_template.longclip_joint_title",
        tag_key: "mode.longclip",
        text_key: "prompt_template.longclip_joint_text",
    },
    BuiltinTemplate {
        id: "builtin-viggle-swap",
        mode: Mode::ViggleSwap,
        title_key: "prompt_template.swap_title",
        tag_key: "prompt_template.swap_tag",
        text_key: "prompt_template.swap_text",
    },
    BuiltinTemplate {
        id: "builtin-replace",
        mode: Mode::Replace,
        title_key: "prompt_template.swap_title",
        tag_key: "prompt_template.swap_tag",
        text_key: "prompt_template.swap_text",
    },
    BuiltinTemplate {
        id: "builtin-repaint",
        mode: Mode::Repaint,
        title_key: "prompt_template.repaint_title",
        tag_key: "mode.repaint",
        text_key: "prompt_template.repaint_text",
    },
    BuiltinTemplate {
        id: "builtin-outpaint",
        mode: Mode::Repaint,
        title_key: "prompt_template.outpaint_title",
        tag_key: "mode.repaint",
        text_key: "prompt_template.outpaint_text",
    },
    BuiltinTemplate {
        id: "builtin-refmod",
        mode: Mode::RefModVideo,
        title_key: "prompt_template.refmod_title",
        tag_key: "mode.refmod_video",
        text_key: "prompt_template.refmod_text",
    },
];
