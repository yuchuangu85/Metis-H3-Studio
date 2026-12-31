use super::{Mode, PromptContext, ResolvedTemplate};

pub(crate) fn empty_hint(supports_timeline: bool) -> &'static str {
    if supports_timeline {
        tr!("ui.prompt_editor_check_empty")
    } else {
        tr!("ui.prompt_editor_check_empty_simple")
    }
}

pub(super) struct BuiltinTemplate {
    id: &'static str,
    pub(super) mode: Mode,
    title_key: &'static str,
    tag_key: &'static str,
    pub(super) text_key: &'static str,
    requires_timeline: bool,
    requires_audio: bool,
}

impl BuiltinTemplate {
    pub(super) fn supported_for(&self, ctx: PromptContext) -> bool {
        (!self.requires_timeline || ctx.family.supports_timeline(ctx.mode))
            && (!self.requires_audio || ctx.family.has_audio())
    }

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
        requires_timeline: false,
        requires_audio: false,
    },
    BuiltinTemplate {
        id: "builtin-product",
        mode: Mode::TextVideo,
        title_key: "prompt_template.product_title",
        tag_key: "prompt_template.product_tag",
        text_key: "prompt_template.product_text",
        requires_timeline: false,
        requires_audio: false,
    },
    BuiltinTemplate {
        id: "builtin-dialogue",
        mode: Mode::TextVideo,
        title_key: "prompt_template.dialogue_title",
        tag_key: "prompt_template.dialogue_tag",
        text_key: "prompt_template.dialogue_text",
        requires_timeline: false,
        requires_audio: true,
    },
    BuiltinTemplate {
        id: "builtin-timeline-10s",
        mode: Mode::TextVideo,
        title_key: "prompt_template.timeline_title",
        tag_key: "prompt_template.timeline_tag",
        text_key: "prompt_template.timeline_text",
        requires_timeline: true,
        requires_audio: false,
    },
    BuiltinTemplate {
        id: "builtin-first-last",
        mode: Mode::FirstLast,
        title_key: "prompt_template.first_last_title",
        tag_key: "prompt_template.first_last_tag",
        text_key: "prompt_template.first_last_text",
        requires_timeline: false,
        requires_audio: false,
    },
    BuiltinTemplate {
        id: "builtin-photo-fl",
        mode: Mode::FirstLast,
        title_key: "prompt_template.photo_title",
        tag_key: "prompt_template.photo_tag",
        text_key: "prompt_template.photo_text",
        requires_timeline: false,
        requires_audio: false,
    },
    BuiltinTemplate {
        id: "builtin-reference",
        mode: Mode::Reference,
        title_key: "prompt_template.reference_title",
        tag_key: "prompt_template.reference_tag",
        text_key: "prompt_template.reference_text",
        requires_timeline: false,
        requires_audio: false,
    },
    BuiltinTemplate {
        id: "builtin-audio-drive",
        mode: Mode::Reference,
        title_key: "prompt_template.audio_drive_title",
        tag_key: "prompt_template.reference_tag",
        text_key: "prompt_template.audio_drive_text",
        requires_timeline: false,
        requires_audio: true,
    },
    BuiltinTemplate {
        id: "builtin-photo-ref",
        mode: Mode::Reference,
        title_key: "prompt_template.photo_title",
        tag_key: "prompt_template.photo_tag",
        text_key: "prompt_template.photo_text",
        requires_timeline: false,
        requires_audio: false,
    },
    BuiltinTemplate {
        id: "builtin-image-portrait",
        mode: Mode::Image,
        title_key: "prompt_template.image_portrait_title",
        tag_key: "mode.image",
        text_key: "prompt_template.image_portrait_text",
        requires_timeline: false,
        requires_audio: false,
    },
    BuiltinTemplate {
        id: "builtin-image-product",
        mode: Mode::Image,
        title_key: "prompt_template.image_product_title",
        tag_key: "mode.image",
        text_key: "prompt_template.image_product_text",
        requires_timeline: false,
        requires_audio: false,
    },
    BuiltinTemplate {
        id: "builtin-longclip-joint",
        mode: Mode::LongClip,
        title_key: "prompt_template.longclip_joint_title",
        tag_key: "mode.longclip",
        text_key: "prompt_template.longclip_joint_text",
        requires_timeline: false,
        requires_audio: false,
    },
    BuiltinTemplate {
        id: "builtin-viggle-swap",
        mode: Mode::ViggleSwap,
        title_key: "prompt_template.swap_title",
        tag_key: "prompt_template.swap_tag",
        text_key: "prompt_template.swap_text",
        requires_timeline: false,
        requires_audio: false,
    },
    BuiltinTemplate {
        id: "builtin-replace",
        mode: Mode::Replace,
        title_key: "prompt_template.swap_title",
        tag_key: "prompt_template.swap_tag",
        text_key: "prompt_template.swap_text",
        requires_timeline: false,
        requires_audio: false,
    },
    BuiltinTemplate {
        id: "builtin-repaint",
        mode: Mode::Repaint,
        title_key: "prompt_template.repaint_title",
        tag_key: "mode.repaint",
        text_key: "prompt_template.repaint_text",
        requires_timeline: false,
        requires_audio: false,
    },
    BuiltinTemplate {
        id: "builtin-outpaint",
        mode: Mode::Repaint,
        title_key: "prompt_template.outpaint_title",
        tag_key: "mode.repaint",
        text_key: "prompt_template.outpaint_text",
        requires_timeline: false,
        requires_audio: false,
    },
    BuiltinTemplate {
        id: "builtin-refmod",
        mode: Mode::RefModVideo,
        title_key: "prompt_template.refmod_title",
        tag_key: "mode.refmod_video",
        text_key: "prompt_template.refmod_text",
        requires_timeline: false,
        requires_audio: false,
    },
];
