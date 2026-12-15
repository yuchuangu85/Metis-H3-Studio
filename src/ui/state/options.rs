use super::*;
use crate::timed::Resolution;

fn resolution_title(resolution: Resolution) -> String {
    let base = if resolution.short_side == 2160 {
        "4K".to_owned()
    } else {
        format!("{}p", resolution.short_side)
    };
    if resolution.portrait {
        format!("{base} · {}", tr!("ui.portrait"))
    } else {
        base
    }
}

impl Studio {
    pub(super) fn step_options(fast: bool) -> SearchableVec<StepChoice> {
        SearchableVec::new(
            [4, 8, 12, 16, 20]
                .into_iter()
                .map(|value| StepChoice {
                    value: value.to_string(),
                    title: value.to_string().into(),
                    disabled: if fast { value != 4 } else { value == 4 },
                })
                .collect::<Vec<_>>(),
        )
    }

    pub(super) fn duration_options() -> SearchableVec<DurationChoice> {
        SearchableVec::new(
            crate::timed::DURATIONS
                .into_iter()
                .map(|seconds| DurationChoice {
                    value: seconds.to_string(),
                    title: if seconds >= 120 {
                        tr!("ui.minutes", seconds / 60).into()
                    } else {
                        tr!("ui.seconds", @sec = seconds).into()
                    },
                    disabled: false,
                })
                .chain(std::iter::once(DurationChoice {
                    value: "custom".to_owned(),
                    title: tr!("ui.custom_duration").into(),
                    disabled: false,
                }))
                .collect::<Vec<_>>(),
        )
    }

    pub(super) fn resolution_options() -> SearchableVec<ResolutionChoice> {
        SearchableVec::new(
            crate::timed::RESOLUTIONS
                .into_iter()
                .map(|resolution| ResolutionChoice {
                    value: resolution,
                    title: resolution_title(resolution).into(),
                    disabled: false,
                })
                .collect::<Vec<_>>(),
        )
    }

    pub(super) fn recipe_options(patch_present: bool) -> SearchableVec<RecipeChoice> {
        SearchableVec::new(vec![
            RecipeChoice {
                value: "base",
                title: tr!("ui.base_recipe").into(),
                disabled: false,
            },
            RecipeChoice {
                value: "fasth3",
                title: tr!("ui.fast_recipe").into(),
                disabled: !patch_present,
            },
        ])
    }

    pub(super) fn post_options() -> SearchableVec<PostChoice> {
        SearchableVec::new(vec![
            PostChoice {
                value: None,
                title: tr!("ui.off").into(),
                disabled: false,
            },
            PostChoice {
                value: Some(Mode::RelayVSR),
                title: Mode::RelayVSR.name().into(),
                disabled: false,
            },
            PostChoice {
                value: Some(Mode::SeedVR2),
                title: Mode::SeedVR2.name().into(),
                disabled: false,
            },
        ])
    }

    /// Workflows stay grouped when they move from a page-level grid to the
    /// toolbar picker. The group label is part of the item title so the compact
    /// control remains self-describing without a second menu level.
    pub(super) fn mode_options() -> SearchableVec<ModeChoice> {
        SearchableVec::new(
            [
                (
                    tr!("studio.make"),
                    &[
                        Mode::TextVideo,
                        Mode::FirstLast,
                        Mode::Reference,
                        Mode::Image,
                        Mode::LongClip,
                    ][..],
                ),
                (
                    tr!("studio.edit"),
                    &[
                        Mode::ViggleSwap,
                        Mode::Replace,
                        Mode::Repaint,
                        Mode::SeedVR2,
                        Mode::RelayVSR,
                    ][..],
                ),
                (
                    tr!("studio.reference"),
                    &[Mode::RefModBake, Mode::RefModVideo][..],
                ),
            ]
            .into_iter()
            .flat_map(|(group, modes)| {
                modes.iter().copied().map(move |mode| ModeChoice {
                    value: mode,
                    title: format!("{group} · {}", mode.name()).into(),
                    disabled: false,
                })
            })
            .collect::<Vec<_>>(),
        )
    }
}
