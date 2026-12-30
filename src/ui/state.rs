use super::*;

mod actions;
mod form;
mod notifications;
mod options;
mod preview;
mod prompt_editor;
mod workspace;

pub(super) use form::GenerationForm;
pub(super) use notifications::{NotificationDownload, NotificationKind, NotificationsState};
pub(super) use preview::PreviewState;
pub(in crate::ui) use preview::{CompareMode, IMAGE_ZOOM_MAX};
pub(super) use prompt_editor::PromptEditorState;
pub(super) use workspace::WorkspaceState;

pub(super) struct StoryboardState {
    pub(super) busy: bool,
    pub(super) shots: Vec<Request>,
}

pub(super) struct MaskEditorState {
    pub(super) active: bool,
    pub(super) canvas: Option<crate::repaint::mask::MaskCanvas>,
    pub(super) background: Option<PathBuf>,
    pub(super) preview: Option<PathBuf>,
    pub(super) source_key: Option<PathBuf>,
    pub(super) drag: Option<(f32, f32)>,
    pub(super) radius: f32,
    pub(super) feather: f32,
    pub(super) erase: bool,
    pub(super) preview_flip: bool,
    pub(super) bounds: std::rc::Rc<std::cell::Cell<[f32; 4]>>,
}

impl Default for MaskEditorState {
    fn default() -> Self {
        Self {
            active: false,
            canvas: None,
            background: None,
            preview: None,
            source_key: None,
            drag: None,
            radius: 0.05,
            feather: 0.45,
            erase: false,
            preview_flip: false,
            bounds: std::rc::Rc::new(std::cell::Cell::new([0.0; 4])),
        }
    }
}

#[derive(Default)]
pub(super) struct JobViewState {
    pub(super) snapshot: crate::queue::QueueSnapshot,
    pub(super) deleting_work: bool,
    pub(super) submitting: bool,
    pub(super) selected_job: Option<String>,
    pub(super) page_index: usize,
    pub(super) gallery_scroll: ScrollHandle,
    pub(super) queue_scroll: ScrollHandle,
}

pub(super) struct ModelManagerState {
    pub(super) fast_patch: bool,
    pub(super) fasth3_v2_model: bool,
    pub(super) pih3_dwd_patch: bool,
    pub(super) refresh_patch: bool,
    pub(super) verifying_weights: bool,
    pub(super) verify_result: Option<String>,
    pub(super) downloads: crate::download::Downloads,
    pub(super) download_review: Option<(PathBuf, Vec<crate::download::Entry>)>,
    pub(super) pending_mlx_import: Option<(crate::download::MlxModel, PathBuf)>,
    pub(super) pending_ltx_import: Option<(crate::download::LtxModel, PathBuf)>,
    pub(super) deleting_model: bool,
}

impl Studio {
    pub(super) fn new(
        queue: Queue,
        settings: Settings,
        state_dir: PathBuf,
        startup_warning: String,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let r = Request::default();
        let family = settings.family;
        let ltx_selected = family == ModelFamily::LtxVideo;
        let changes = queue.changes();
        let mut downloads = crate::download::Downloads::new(changes.clone());
        downloads.set_mirror(settings.hf_mirror);
        // Recheck externally moved files on activation. Serialize refreshes so an
        // older background result can never overwrite a newer queue transition.
        cx.observe_window_activation(w, |studio, w, _| {
            if w.is_window_active() {
                studio.models.refresh_patch = true;
                studio.queue.changes().mark(crate::changes::GALLERY);
            }
        })
        .detach();
        let source = queue.clone();
        changes.mark(crate::changes::JOBS);
        let refresh_task =
            cx.spawn(async move |this, cx| {
                use crate::changes::{GALLERY, JOBS, PROGRESS};
                let mut initial = true;
                loop {
                    let changed = changes.next().await;
                    let mut snapshot = None;
                    let mut progress = None;
                    if changed & (JOBS | GALLERY) != 0 {
                        let queue = source.clone();
                        snapshot = Some(
                            cx.background_executor()
                                .spawn(async move { queue.snapshot() })
                                .await,
                        );
                    } else if changed & PROGRESS != 0 {
                        let queue = source.clone();
                        progress = cx
                            .background_executor()
                            .spawn(async move { queue.progress() })
                            .await;
                    }
                    if this
                        .update(cx, |studio, cx| {
                            if changed & crate::changes::MODELS != 0
                                && !studio.models.downloads.snapshot().active
                            {
                                let paused = studio.models.downloads.snapshot().paused;
                                studio.models.refresh_patch = true;
                                if !paused {
                                    if let Some((model, weights)) =
                                        studio.models.pending_mlx_import.take()
                                        && model.files.iter().all(|file| {
                                            crate::backend::file(&weights.join(
                                                file.path.rsplit('/').next().unwrap_or_default(),
                                            ))
                                        })
                                        && (studio.form.mode == model.mode
                                            || studio.form.workflow.post_upscale
                                                == Some(model.mode))
                                    {
                                        studio.form.workflow.weights = Some(weights);
                                    }
                                    if let Some((model, dir)) =
                                        studio.models.pending_ltx_import.take()
                                        && model.files.iter().all(|file| {
                                            crate::backend::file(&dir.join(
                                                file.path.rsplit('/').next().unwrap_or_default(),
                                            ))
                                        })
                                    {
                                        match model.kind {
                                            crate::download::LtxModelKind::Pack => {
                                                studio.settings.ltx.model = dir;
                                            }
                                            crate::download::LtxModelKind::TextEncoder => {
                                                studio.settings.ltx.text_encoder = dir;
                                            }
                                        }
                                        studio.persist_settings(cx);
                                    }
                                }
                            }
                            if let Some(view) = snapshot {
                                if !initial {
                                    let previously_failed: std::collections::HashSet<_> = studio
                                        .jobs
                                        .snapshot
                                        .recent_jobs(usize::MAX, false)
                                        .1
                                        .into_iter()
                                        .filter(|job| job.status == Status::Failed)
                                        .map(|job| job.id.clone())
                                        .collect();
                                    let newly_failed: Vec<String> = view
                                        .recent_jobs(usize::MAX, false)
                                        .1
                                        .into_iter()
                                        .filter(|job| {
                                            job.status == Status::Failed
                                                && !previously_failed.contains(&job.id)
                                        })
                                        .map(|job| job.message.clone())
                                        .collect();
                                    for detail in newly_failed {
                                        let detail = detail.trim();
                                        if detail.is_empty() {
                                            studio.notify_error(tr!("ui.generation_failed"));
                                        } else {
                                            studio.notify_error(tr!(
                                                "ui.generation_failed_detail",
                                                detail
                                            ));
                                        }
                                    }
                                }
                                if initial && studio.jobs.selected_job.is_none() {
                                    studio.jobs.selected_job = view
                                        .recent_jobs(1, true)
                                        .1
                                        .first()
                                        .map(|job| job.id.clone());
                                }
                                initial = false;
                                studio.jobs.snapshot = view;
                            } else if let Some((id, message)) = progress {
                                studio.jobs.snapshot.update_progress(&id, message);
                            }
                            cx.notify();
                        })
                        .is_err()
                    {
                        break;
                    }
                }
            });
        let mut warnings = vec![startup_warning];
        let shots = crate::board::load(&state_dir).unwrap_or_else(|e| {
            warnings.push(e);
            Vec::new()
        });
        let appearance = Appearance::load(&state_dir).unwrap_or_else(|e| {
            warnings.push(e);
            Appearance::default()
        });
        warnings.retain(|w| !w.is_empty());
        let warning = warnings.join(tr!("common.detail_separator"));
        appearance.apply(w, cx);
        cx.observe_window_appearance(w, |studio, w, cx| {
            if studio.workspace.appearance == Appearance::System {
                studio
                    .workspace
                    .appearance
                    .apply_theme(w.appearance(), w, cx);
                cx.notify();
            }
        })
        .detach();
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
        let family_subscription = cx.subscribe_in(
            &family_select,
            w,
            |this, _, event: &SelectEvent<SearchableVec<FamilyChoice>>, window, cx| {
                if let SelectEvent::Confirm(Some(family)) = event {
                    this.set_family(*family, window, cx);
                }
            },
        );
        let mode_subscription = cx.subscribe_in(
            &mode_select,
            w,
            |this, _, event: &SelectEvent<SearchableVec<ModeChoice>>, window, cx| {
                if let SelectEvent::Confirm(Some(mode)) = event {
                    this.mode(*mode, window, cx);
                }
            },
        );
        let step_select = cx.new(|cx| {
            SelectState::new(
                Self::step_options(false),
                Mode::STEP_PRESETS
                    .iter()
                    .position(|&n| n == r.steps)
                    .map(gpui_kit::component::IndexPath::new),
                w,
                cx,
            )
        });
        let fast_patch = backend::file(&settings.models.join(backend::FAST));
        let fasth3_v2_model = backend::file(&settings.models.join(backend::FAST_V2));
        let pih3_dwd_patch = backend::file(&settings.models.join(backend::PIH3_DWD));
        let recipe_select = cx.new(|cx| {
            SelectState::new(
                Self::recipe_options(
                    fast_patch,
                    pih3_dwd_patch,
                    fasth3_v2_model && r.mode == Mode::TextVideo,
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
        let duration_subscription = cx.subscribe_in(
            &duration_select,
            w,
            |this, _, event: &SelectEvent<SearchableVec<DurationChoice>>, window, cx| {
                if let SelectEvent::Confirm(Some(value)) = event {
                    if value != "5" {
                        this.form.workflow.sol_turbo = false;
                    }
                    if value == "custom" {
                        this.form.custom_duration = true;
                        if this
                            .form
                            .seconds
                            .read(cx)
                            .value()
                            .trim()
                            .parse::<u32>()
                            .is_err()
                        {
                            this.form.seconds = field(5, window, cx);
                        }
                        let focus = this.form.seconds.read(cx).focus_handle(cx);
                        window.focus(&focus, cx);
                    } else if let Ok(seconds) = value.parse::<u32>() {
                        this.form.custom_duration = false;
                        this.form.seconds = field(seconds, window, cx);
                    }
                    cx.notify();
                }
            },
        );
        let resolution_subscription = cx.subscribe_in(
            &resolution_select,
            w,
            |this, _, event: &SelectEvent<SearchableVec<ResolutionChoice>>, window, cx| {
                if let SelectEvent::Confirm(Some(value)) = event {
                    this.apply_resolution(*value, window, cx);
                }
            },
        );
        let recipe_subscription = cx.subscribe_in(
            &recipe_select,
            w,
            |this, _, event: &SelectEvent<SearchableVec<RecipeChoice>>, window, cx| {
                if let SelectEvent::Confirm(Some(value)) = event {
                    this.form.workflow.sol_turbo = false;
                    let use_dwd = this.form.supports_fast()
                        && matches!(this.form.mode, Mode::TextVideo | Mode::FirstLast)
                        && *value == "pih3_dwd";
                    let use_v2 = this.form.supports_fast()
                        && this.form.mode == Mode::TextVideo
                        && *value == "fasth3_v2";
                    this.form.workflow.pih3_dwd = use_dwd;
                    this.form.workflow.fasth3_v2 = use_v2;
                    this.form.fast = this.form.supports_fast() && *value == "fasth3";
                    let steps = if use_dwd {
                        4
                    } else if use_v2 {
                        8
                    } else {
                        this.form.mode.recipe_steps(this.form.fast)
                    };
                    this.form.step_select.update(cx, |state, cx| {
                        state.set_items(Self::step_options(this.form.fast || use_dwd), window, cx);
                        state.set_selected_value(&steps.to_string(), window, cx);
                    });
                    this.form.steps = field(steps, window, cx);
                    if use_dwd || use_v2 {
                        this.form.workflow.draft_steps = 0;
                        this.form.workflow.sampler = crate::model::SamplerMode::Euler;
                        if use_dwd {
                            this.form.workflow.joint_window = false;
                            if this.form.workflow.attention == crate::model::AttentionMode::Veda {
                                this.form.workflow.attention = crate::model::AttentionMode::Auto;
                            }
                            if this.form.workflow.duration_seconds.is_some_and(|s| s > 5) {
                                this.form.workflow.duration_seconds = Some(5);
                                this.form.custom_duration = false;
                                this.form.seconds = field(5, window, cx);
                                this.form.duration_select.update(cx, |state, cx| {
                                    state.set_selected_value(&"5".to_owned(), window, cx);
                                });
                            }
                            if this.form.workflow.duration_seconds.is_none()
                                && this
                                    .form
                                    .frames
                                    .read(cx)
                                    .value()
                                    .trim()
                                    .parse::<u32>()
                                    .is_ok_and(|f| f > 124)
                            {
                                this.form.frames = field(124, window, cx);
                            }
                        } else {
                            this.form.workflow.attention = crate::model::AttentionMode::Auto;
                        }
                        this.form.lora = None;
                        this.form.lora_enabled = false;
                    } else if this.form.fast {
                        this.form.lora = None;
                        this.form.lora_enabled = false;
                    } else if this.form.lora.is_none() {
                        this.form.lora = downloaded_lora(&this.settings.models);
                        this.form.lora_enabled = false;
                    }
                    cx.notify();
                }
            },
        );
        let post_subscription = cx.subscribe_in(
            &post_select,
            w,
            |this, _, event: &SelectEvent<SearchableVec<PostChoice>>, _, cx| {
                if let SelectEvent::Confirm(Some(value)) = event {
                    let value = *value;
                    if this.form.workflow.post_upscale != value {
                        this.form.workflow.post_upscale = value;
                        this.form.workflow.weights = None;
                        this.form.workflow.helper = value.and_then(crate::upscale::built_helper);
                        cx.notify();
                    }
                }
            },
        );
        let external_selected = family != ModelFamily::H3;
        let width = field(if external_selected { 864 } else { 1280 }, w, cx);
        let height = field(if external_selected { 480 } else { 720 }, w, cx);
        let width_subscription = cx.subscribe_in(
            &width,
            w,
            |this, _, event: &InputEvent, window, cx| match event {
                InputEvent::Change => this.on_canvas_dimension_edited(true, false, window, cx),
                InputEvent::Blur | InputEvent::PressEnter { .. } => {
                    this.on_canvas_dimension_edited(true, true, window, cx)
                }
                InputEvent::Focus => {}
            },
        );
        let height_subscription = cx.subscribe_in(
            &height,
            w,
            |this, _, event: &InputEvent, window, cx| match event {
                InputEvent::Change => this.on_canvas_dimension_edited(false, false, window, cx),
                InputEvent::Blur | InputEvent::PressEnter { .. } => {
                    this.on_canvas_dimension_edited(false, true, window, cx)
                }
                InputEvent::Focus => {}
            },
        );
        // Pre-select a downloaded LoRA but leave it disabled until the user
        // ticks the enable checkbox.
        let initial_lora = if family != ModelFamily::H3 {
            None
        } else {
            downloaded_lora(&settings.models)
        };
        let prompt_editor = PromptEditorState::new(&state_dir, w, cx);
        let mut workspace = WorkspaceState::new(appearance);
        workspace.setup_section = match family {
            ModelFamily::H3 => SetupSection::MiniMaxH3,
            ModelFamily::LtxVideo => SetupSection::LtxVideo,
            ModelFamily::Wan22 => SetupSection::Wan22,
            ModelFamily::HunyuanVideo15 => SetupSection::HunyuanVideo,
        };
        Self {
            _refresh_task: refresh_task,
            queue,
            settings,
            state_dir,
            notifications: NotificationsState::with_error(warning),
            workspace,
            board: StoryboardState { shots, busy: false },
            mask_editor: MaskEditorState::default(),
            prompt_editor,
            jobs: JobViewState::default(),
            models: ModelManagerState {
                fast_patch,
                fasth3_v2_model,
                pih3_dwd_patch,
                refresh_patch: false,
                downloads,
                download_review: None,
                pending_mlx_import: None,
                pending_ltx_import: None,
                deleting_model: false,
                verifying_weights: false,
                verify_result: None,
            },
            preview: PreviewState::default(),
            form: GenerationForm {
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
                steps: field(
                    match family {
                        ModelFamily::H3 => r.steps,
                        ModelFamily::LtxVideo => crate::ltx::DEFAULT_STEPS,
                        ModelFamily::Wan22 => crate::wan::DEFAULT_STEPS,
                        ModelFamily::HunyuanVideo15 => crate::hunyuan::DEFAULT_STEPS,
                    },
                    w,
                    cx,
                ),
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
                _subscriptions: vec![
                    family_subscription,
                    mode_subscription,
                    duration_subscription,
                    resolution_subscription,
                    recipe_subscription,
                    post_subscription,
                    width_subscription,
                    height_subscription,
                ],
            },
        }
    }
}
