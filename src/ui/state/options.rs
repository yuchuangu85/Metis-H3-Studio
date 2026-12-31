use super::*;
use crate::timed::Resolution;

pub(super) fn family_default_steps(family: ModelFamily, mode: Mode) -> u32 {
    family.default_steps(mode)
}

/// A base request restored from disk can use any valid historical step count.
/// Only add that value to this selection; never widen a fixed recipe.
pub(super) fn sampling_steps(fast: bool, workflow: &crate::model::Options, selected: u32) -> u32 {
    if fast {
        Mode::FAST_STEPS
    } else if workflow.fasth3_v2 {
        8
    } else if workflow.pih3_dwd && selected != 2 {
        4
    } else if (1..=200).contains(&selected) {
        selected
    } else {
        Mode::TextVideo.default_steps()
    }
}

fn step_choices(fast: bool, workflow: &crate::model::Options, selected: u32) -> Vec<StepChoice> {
    let selected = sampling_steps(fast, workflow, selected);
    let fixed = fast || workflow.pih3_dwd || workflow.fasth3_v2;
    Mode::STEP_PRESETS
        .into_iter()
        .chain((!Mode::STEP_PRESETS.contains(&selected)).then_some(selected))
        .map(|value| StepChoice {
            value: value.to_string(),
            title: value.to_string().into(),
            disabled: value != selected && (fixed || !Mode::step_enabled(value, false)),
        })
        .collect()
}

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

type ViggleGroup = (&'static str, [((u32, u32), &'static str); 5]);

fn viggle_presets() -> Vec<CanvasPreset> {
    let groups: [ViggleGroup; 2] = [
        (
            "0.38 MP",
            [
                ((832, 480), "16:9"),
                ((480, 832), "9:16"),
                ((704, 544), "4:3"),
                ((544, 704), "3:4"),
                ((608, 608), "1:1"),
            ],
        ),
        (
            "0.57 MP",
            [
                ((1024, 576), "16:9"),
                ((576, 1024), "9:16"),
                ((864, 640), "4:3"),
                ((640, 864), "3:4"),
                ((768, 768), "1:1"),
            ],
        ),
    ];
    groups
        .into_iter()
        .flat_map(|(group, sizes)| {
            sizes.into_iter().map(move |((width, height), ratio)| {
                CanvasPreset::custom_canvas(group, ratio, width, height)
            })
        })
        .collect()
}

impl Studio {
    pub(super) fn family_options() -> SearchableVec<FamilyChoice> {
        SearchableVec::new(
            ModelFamily::ALL
                .into_iter()
                .map(|family| FamilyChoice {
                    value: family,
                    title: family.name().into(),
                    disabled: false,
                })
                .collect::<Vec<_>>(),
        )
    }

    pub(super) fn step_options(
        fast: bool,
        workflow: &crate::model::Options,
        selected: u32,
    ) -> SearchableVec<StepChoice> {
        SearchableVec::new(step_choices(fast, workflow, selected))
    }

    pub(super) fn duration_options(family: ModelFamily) -> SearchableVec<DurationChoice> {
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
                    disabled: family == ModelFamily::LtxVideo && seconds > crate::ltx::MAX_SECONDS,
                })
                .chain(std::iter::once(DurationChoice {
                    value: "custom".to_owned(),
                    title: tr!("ui.custom_duration").into(),
                    disabled: false,
                }))
                .collect::<Vec<_>>(),
        )
    }

    pub(super) fn resolution_presets(family: ModelFamily, mode: Mode) -> Vec<CanvasPreset> {
        let mut presets = if mode == Mode::ViggleSwap {
            viggle_presets()
        } else {
            crate::timed::RESOLUTIONS
                .into_iter()
                .map(CanvasPreset::standard)
                .filter(|preset| family.allows_resolution(preset.canvas.0, preset.canvas.1))
                .collect()
        };
        presets.push(CanvasPreset::custom());
        presets
    }

    pub(super) fn resolution_options(
        family: ModelFamily,
        mode: Mode,
    ) -> SearchableVec<ResolutionChoice> {
        SearchableVec::new(
            Self::resolution_presets(family, mode)
                .into_iter()
                .map(|preset| ResolutionChoice {
                    title: match preset.resolution {
                        Some(resolution) => resolution_title(resolution),
                        None if preset.is_custom() => tr!("ui.custom_duration").to_owned(),
                        None => format!(
                            "{} · {} ({}×{})",
                            preset.group.unwrap_or_default(),
                            preset.ratio.unwrap_or_default(),
                            preset.canvas.0,
                            preset.canvas.1
                        ),
                    }
                    .into(),
                    value: preset,
                    disabled: false,
                })
                .collect::<Vec<_>>(),
        )
    }

    pub(super) fn recipe_options(
        patch_present: bool,
        pih3_dwd_present: bool,
        fasth3_v2_enabled: bool,
    ) -> SearchableVec<RecipeChoice> {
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
            RecipeChoice {
                value: "fasth3_v2",
                title: tr!("ui.fasth3_v2_recipe").into(),
                disabled: !fasth3_v2_enabled,
            },
            RecipeChoice {
                value: "pih3_dwd",
                title: tr!("ui.pih3_dwd_recipe").into(),
                disabled: !pih3_dwd_present,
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
    pub(super) fn mode_options(family: ModelFamily) -> SearchableVec<ModeChoice> {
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
                modes
                    .iter()
                    .copied()
                    .filter(move |mode| family.supports_mode(*mode))
                    .map(move |mode| ModeChoice {
                        value: mode,
                        title: format!("{group} · {}", family.mode_label(mode)).into(),
                        disabled: false,
                    })
            })
            .collect::<Vec<_>>(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{sampling_steps, step_choices};
    use crate::model::Options;

    #[test]
    fn saved_steps_remain_selectable_without_unlocking_fixed_recipes() {
        let base = Options::default();
        for n in [1, 2, 4, 6, 8, 12, 16, 20, 37, 200] {
            let choices = step_choices(false, &base, n);
            assert_eq!(
                choices
                    .iter()
                    .filter(|c| !c.disabled && c.value == n.to_string())
                    .count(),
                1
            );
            assert_eq!(sampling_steps(false, &base, n), n);
        }
        assert!(
            step_choices(false, &base, 20)
                .iter()
                .find(|c| c.value == "4")
                .unwrap()
                .disabled
        );
        for (fast, dwd, v2, selected, expected) in [
            (true, false, false, 37, 4),
            (false, true, false, 2, 2),
            (false, true, false, 37, 4),
            (false, false, true, 20, 8),
        ] {
            let options = Options {
                pih3_dwd: dwd,
                fasth3_v2: v2,
                ..Default::default()
            };
            let enabled: Vec<_> = step_choices(fast, &options, selected)
                .into_iter()
                .filter(|c| !c.disabled)
                .map(|c| c.value)
                .collect();
            assert_eq!(enabled, [expected.to_string()]);
        }
    }
}
