//! Offline reference for the controls exposed by the desktop (not arbitrary mmh3 CLI flags).
pub(super) struct Section {
    pub title: &'static str,
    pub entries: &'static [(&'static str, &'static str)],
}
pub(super) const SECTIONS: &[Section] = &[
    Section {
        title: "guide.tuning",
        entries: &[
            ("guide.tuning.speed", "guide.tuning.speed_desc"),
            ("guide.tuning.balanced", "guide.tuning.balanced_desc"),
            ("guide.tuning.quality", "guide.tuning.quality_desc"),
            ("guide.tuning.pih3_dwd", "guide.tuning.pih3_dwd_desc"),
            ("guide.tuning.fasth3_v2", "guide.tuning.fasth3_v2_desc"),
            (
                "guide.tuning.latent_upscaler",
                "guide.tuning.latent_upscaler_desc",
            ),
            ("guide.tuning.veda", "guide.tuning.veda_desc"),
            ("guide.tuning.renoise", "guide.tuning.renoise_desc"),
            ("guide.tuning.upscale", "guide.tuning.upscale_desc"),
            ("guide.tuning.reuse", "guide.tuning.reuse_desc"),
            ("guide.tuning.long", "guide.tuning.long_desc"),
        ],
    },
    Section {
        title: "guide.01",
        entries: &[
            ("guide.02", "guide.03"),
            ("guide.04", "guide.05"),
            ("guide.06", "guide.07"),
            ("guide.08", "guide.09"),
            ("guide.10", "guide.11"),
            ("guide.12", "guide.13"),
            ("guide.14", "guide.15"),
            ("guide.16", "guide.17"),
            ("guide.seed_batch", "guide.seed_batch_desc"),
            ("guide.lora", "guide.18"),
        ],
    },
    Section {
        title: "guide.19",
        entries: &[
            ("guide.20", "guide.21"),
            ("guide.22", "guide.23"),
            ("guide.24", "guide.25"),
            ("guide.viggle_recipe", "guide.26"),
            ("guide.27", "guide.28"),
            ("guide.29", "guide.30"),
            ("guide.31", "guide.32"),
        ],
    },
    Section {
        title: "guide.33",
        entries: &[
            ("guide.34", "guide.35"),
            ("guide.36", "guide.37"),
            ("guide.38", "guide.39"),
            ("guide.40", "guide.41"),
        ],
    },
    Section {
        title: "guide.42",
        entries: &[
            ("guide.43", "guide.44"),
            ("guide.45", "guide.46"),
            ("guide.47", "guide.48"),
            ("guide.49", "guide.50"),
        ],
    },
    Section {
        title: "guide.51",
        entries: &[
            ("guide.52", "guide.53"),
            ("guide.54", "guide.55"),
            ("guide.56", "guide.57"),
            ("guide.58", "guide.59"),
        ],
    },
    Section {
        title: "guide.60",
        entries: &[
            ("guide.61", "guide.62"),
            ("guide.63", "guide.64"),
            ("guide.65", "guide.66"),
            ("guide.67", "guide.68"),
            ("guide.69", "guide.70"),
            ("guide.71", "guide.72"),
            ("guide.73", "guide.74"),
            ("guide.75", "guide.76"),
            ("guide.77", "guide.78"),
            ("guide.79", "guide.80"),
        ],
    },
    Section {
        title: "guide.81",
        entries: &[
            ("guide.82", "guide.83"),
            ("guide.84", "guide.85"),
            ("guide.86", "guide.87"),
            ("guide.88", "guide.89"),
            ("guide.90", "guide.91"),
            ("guide.92", "guide.93"),
        ],
    },
    Section {
        title: "guide.modelroles",
        entries: &[
            ("guide.modelroles.fl", "guide.modelroles.fl_desc"),
            ("guide.modelroles.rf", "guide.modelroles.rf_desc"),
            ("guide.modelroles.viggle", "guide.modelroles.viggle_desc"),
            (
                "guide.modelroles.viggle_edit",
                "guide.modelroles.viggle_edit_desc",
            ),
            ("guide.modelroles.image", "guide.modelroles.image_desc"),
            ("guide.modelroles.te", "guide.modelroles.te_desc"),
            ("guide.modelroles.av", "guide.modelroles.av_desc"),
            ("guide.modelroles.vv", "guide.modelroles.vv_desc"),
            ("guide.modelroles.fv", "guide.modelroles.fv_desc"),
            ("guide.modelroles.iv", "guide.modelroles.iv_desc"),
            ("guide.modelroles.fast", "guide.modelroles.fast_desc"),
            ("guide.modelroles.fast_v2", "guide.modelroles.fast_v2_desc"),
            (
                "guide.modelroles.latent_upscaler",
                "guide.modelroles.latent_upscaler_desc",
            ),
            ("guide.modelroles.veda", "guide.modelroles.veda_desc"),
            (
                "guide.modelroles.pih3_dwd",
                "guide.modelroles.pih3_dwd_desc",
            ),
            ("guide.modelroles.ltx_q4", "guide.modelroles.ltx_q4_desc"),
            ("guide.modelroles.ltx_q8", "guide.modelroles.ltx_q8_desc"),
            (
                "guide.modelroles.ltx_gemma",
                "guide.modelroles.ltx_gemma_desc",
            ),
            (
                "guide.modelroles.relayvsr",
                "guide.modelroles.relayvsr_desc",
            ),
            (
                "guide.modelroles.seedvr2_3b",
                "guide.modelroles.seedvr2_3b_desc",
            ),
            (
                "guide.modelroles.seedvr2_7b",
                "guide.modelroles.seedvr2_7b_desc",
            ),
            (
                "guide.modelroles.seedvr2_7b_sharp",
                "guide.modelroles.seedvr2_7b_sharp_desc",
            ),
            (
                "guide.modelroles.download",
                "guide.modelroles.download_desc",
            ),
            ("guide.modelroles.lora", "guide.modelroles.lora_desc"),
        ],
    },
];
