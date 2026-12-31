use super::*;

impl Studio {
    pub(super) fn initial_form(
        settings: &Settings,
        models: &ModelManagerState,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> GenerationForm {
        let r = Request::default();
        let family = settings.family;
        let ltx_selected = family == ModelFamily::LtxVideo;
        let mode_select = cx.new(|cx| {
            SelectState::new(
                Self::mode_options(family),
                Some(gpui_kit::component::IndexPath::new(0)),
                w,
                cx,
            )
        });
        let family_select = cx.new(|cx| {
            SelectState::new(
                Self::family_options(),
                Some(gpui_kit::component::IndexPath::new(
                    ModelFamily::ALL
                        .iter()
                        .position(|candidate| *candidate == family)
                        .unwrap_or(0),
                )),
                w,
                cx,
            )
        });
        let step_select = cx.new(|cx| {
            SelectState::new(
                Self::step_options(false, &r.advanced, r.steps),
                Mode::STEP_PRESETS
                    .iter()
                    .position(|&n| n == r.steps)
                    .map(gpui_kit::component::IndexPath::new),
                w,
                cx,
            )
        });
        let recipe_select = cx.new(|cx| {
            SelectState::new(
                Self::recipe_options(
                    models.fast_patch,
                    models.pih3_dwd_patch && family.supports_pih3_dwd(r.mode),
                    models.fasth3_v2_model && family.supports_fasth3_v2(r.mode),
                ),
                Some(gpui_kit::component::IndexPath::new(0)),
                w,
                cx,
            )
        });
        let post_select = cx.new(|cx| {
            SelectState::new(
                Self::post_options(),
                Some(gpui_kit::component::IndexPath::new(0)),
                w,
                cx,
            )
        });
        let duration_select = cx.new(|cx| {
            SelectState::new(
                Self::duration_options(family),
                Some(gpui_kit::component::IndexPath::new(0)),
                w,
                cx,
            )
        });
        // Quality baseline (the A arm of the prompt/sampling comparison):
        // 5 s, 720p landscape with the 20-step base recipe and no LoRA.
        let baseline_resolution = CanvasPreset::standard(Resolution::new(720, false));
        let baseline_index = Self::resolution_presets(family, r.mode)
            .iter()
            .position(|preset| *preset == baseline_resolution)
            .unwrap_or(0);
        let resolution_select = cx.new(|cx| {
            SelectState::new(
                Self::resolution_options(family, r.mode),
                Some(gpui_kit::component::IndexPath::new(if ltx_selected {
                    0
                } else {
                    baseline_index
                })),
                w,
                cx,
            )
        });
        let external_selected = family != ModelFamily::H3;
        let width = field(if external_selected { 864 } else { 1280 }, w, cx);
        let height = field(if external_selected { 480 } else { 720 }, w, cx);
        // Pre-select a downloaded LoRA but leave it disabled until the user
        // ticks the enable checkbox.
        let initial_lora = if family != ModelFamily::H3 {
            None
        } else {
            downloaded_lora(&settings.models)
        };
        let mut form = GenerationForm {
            custom_duration: false,
            first_frame_size: None,
            syncing_size: false,
            mode: r.mode,
            family,
            workflow: crate::model::Options {
                duration_seconds: if family == ModelFamily::H3 {
                    Some(5)
                } else {
                    None
                },
                ..Default::default()
            },
            window_frames: field(r.advanced.window, w, cx),
            overlap: field(r.advanced.overlap, w, cx),
            pins: field("", w, cx),
            ltx_negative: field("", w, cx),
            prompt: prompt(String::new(), w, cx),
            width,
            height,
            frames: field(if family == ModelFamily::H3 { 120 } else { 121 }, w, cx),
            seconds: field(5, w, cx),
            steps: field(options::family_default_steps(family, r.mode), w, cx),
            mode_select,
            family_select,
            step_select,
            recipe_select,
            post_select,
            duration_select,
            resolution_select,
            seed: field(r.seed, w, cx),
            first: None,
            last: None,
            refs: vec![],
            fast: false,
            lora: initial_lora,
            lora_enabled: false,
            mask_job: 0,
            _subscriptions: Vec::new(),
        };
        form._subscriptions = Self::bind_form(&form, w, cx);
        form
    }
}
