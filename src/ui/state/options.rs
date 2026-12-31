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
    let values: Vec<u32> = if fast {
        vec![Mode::FAST_STEPS]
    } else if workflow.fasth3_v2 {
        vec![8]
    } else if workflow.pih3_dwd {
        ModelFamily::PIH3_DWD_STEPS.to_vec()
    } else {
        let mut presets: Vec<u32> = Mode::STEP_PRESETS
            .into_iter()
            .filter(|&v| Mode::step_enabled(v, false))
            .collect();
        if !presets.contains(&selected) {
            presets.push(selected);
        }
        presets
    };
    values
        .into_iter()
        .map(|value| StepChoice {
            value: value.to_string(),
            title: value.to_string().into(),
            disabled: false,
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

fn duration_choices(
    family: ModelFamily,
    mode: Mode,
    workflow: &crate::model::Options,
) -> Vec<DurationChoice> {
    let max_preset = family.max_preset_duration_seconds(mode, workflow);
    let mut choices: Vec<DurationChoice> = crate::timed::DURATIONS
        .into_iter()
        .filter(|&seconds| max_preset.is_none_or(|max| seconds <= max))
        .map(|seconds| DurationChoice {
            value: seconds.to_string(),
            title: if seconds >= 120 {
                tr!("ui.minutes", seconds / 60).into()
            } else {
                tr!("ui.seconds", @sec = seconds).into()
            },
            disabled: false,
        })
        .collect();
    if family.allows_custom_duration(mode, workflow) {
        choices.push(DurationChoice {
            value: "custom".to_owned(),
            title: tr!("ui.custom_duration").into(),
            disabled: false,
        });
    }
    choices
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

fn recipe_choices(
    mode: Mode,
    patch_present: bool,
    pih3_dwd_present: bool,
    fasth3_v2_present: bool,
) -> Vec<RecipeChoice> {
    let with_weight_hint = |label: &'static str, present: bool| -> SharedString {
        if present {
            label.into()
        } else {
            format!("{label} ({})", tr!("ui.option_needs_weights")).into()
        }
    };
    let mut items = vec![RecipeChoice {
        value: "base",
        title: tr!("ui.base_recipe").into(),
        disabled: false,
    }];
    if ModelFamily::H3.supports_fast(mode) {
        items.push(RecipeChoice {
            value: "fasth3",
            title: with_weight_hint(tr!("ui.fast_recipe"), patch_present),
            disabled: !patch_present,
        });
    }
    if ModelFamily::H3.supports_fasth3_v2(mode) {
        items.push(RecipeChoice {
            value: "fasth3_v2",
            title: with_weight_hint(tr!("ui.fasth3_v2_recipe"), fasth3_v2_present),
            disabled: !fasth3_v2_present,
        });
    }
    if ModelFamily::H3.supports_pih3_dwd(mode) {
        items.push(RecipeChoice {
            value: "pih3_dwd",
            title: with_weight_hint(tr!("ui.pih3_dwd_recipe"), pih3_dwd_present),
            disabled: !pih3_dwd_present,
        });
    }
    items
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

    pub(super) fn duration_options(
        family: ModelFamily,
        mode: Mode,
        workflow: &crate::model::Options,
    ) -> SearchableVec<DurationChoice> {
        SearchableVec::new(duration_choices(family, mode, workflow))
    }

    pub(super) fn resolution_presets(
        family: ModelFamily,
        mode: Mode,
        first_frame_size: Option<(u32, u32)>,
    ) -> Vec<CanvasPreset> {
        let locked_portrait = (mode == Mode::FirstLast)
            .then_some(first_frame_size)
            .flatten()
            .map(|(w, h)| h > w);
        let mut presets = if mode == Mode::ViggleSwap {
            viggle_presets()
        } else {
            crate::timed::RESOLUTIONS
                .into_iter()
                .filter(|res| locked_portrait.is_none_or(|portrait| res.portrait == portrait))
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
        first_frame_size: Option<(u32, u32)>,
    ) -> SearchableVec<ResolutionChoice> {
        SearchableVec::new(
            Self::resolution_presets(family, mode, first_frame_size)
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
        mode: Mode,
        patch_present: bool,
        pih3_dwd_present: bool,
        fasth3_v2_present: bool,
    ) -> SearchableVec<RecipeChoice> {
        SearchableVec::new(recipe_choices(
            mode,
            patch_present,
            pih3_dwd_present,
            fasth3_v2_present,
        ))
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
    use super::{duration_choices, recipe_choices, sampling_steps, step_choices};
    use crate::model::{Mode, ModelFamily, Options};

    #[test]
    fn step_choices_hide_unsupported_steps_and_preserve_saved_values() {
        let base = Options::default();
        for n in [1, 2, 4, 6, 8, 12, 16, 20, 37, 200] {
            let choices = step_choices(false, &base, n);
            assert!(
                choices
                    .iter()
                    .any(|c| !c.disabled && c.value == n.to_string())
            );
            assert_eq!(sampling_steps(false, &base, n), n);
        }
        assert!(
            !step_choices(false, &base, 20)
                .iter()
                .any(|c| c.value == "4")
        );
        for (fast, dwd, v2, selected, expected) in [
            (true, false, false, 37, vec!["4"]),
            (false, true, false, 2, vec!["2", "4"]),
            (false, true, false, 37, vec!["2", "4"]),
            (false, false, true, 20, vec!["8"]),
        ] {
            let options = Options {
                pih3_dwd: dwd,
                fasth3_v2: v2,
                ..Default::default()
            };
            let values: Vec<_> = step_choices(fast, &options, selected)
                .into_iter()
                .map(|c| c.value)
                .collect();
            assert_eq!(values, expected);
        }
    }

    #[test]
    fn duration_and_recipe_choices_hide_unsupported_options() {
        let dwd = Options {
            pih3_dwd: true,
            ..Default::default()
        };
        let dwd_values: Vec<_> = duration_choices(ModelFamily::H3, Mode::TextVideo, &dwd)
            .into_iter()
            .map(|c| c.value)
            .collect();
        assert_eq!(dwd_values, ["5", "8", "10", "15", "20", "30", "custom"]);

        let ltx_fl: Vec<_> =
            duration_choices(ModelFamily::LtxVideo, Mode::FirstLast, &Options::default())
                .into_iter()
                .map(|c| c.value)
                .collect();
        assert!(ltx_fl.contains(&"30".to_owned()));
        assert!(!ltx_fl.contains(&"45".to_owned()));
        assert!(ltx_fl.contains(&"custom".to_owned()));

        let first_last: Vec<_> = recipe_choices(Mode::FirstLast, true, true, true)
            .into_iter()
            .map(|c| c.value)
            .collect();
        assert_eq!(first_last, ["base", "fasth3", "pih3_dwd"]);

        let longclip: Vec<_> = recipe_choices(Mode::LongClip, true, true, true)
            .into_iter()
            .map(|c| c.value)
            .collect();
        assert_eq!(longclip, ["base", "fasth3"]);

        let missing = recipe_choices(Mode::TextVideo, false, false, false);
        assert!(missing[1].disabled);
        assert!(missing[1].title.contains(tr!("ui.option_needs_weights")));
    }
}
