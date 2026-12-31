use super::*;

mod actions;
mod bindings;
mod form;
mod initial;
mod notifications;
mod options;
mod preview;
mod prompt_editor;
mod refresh;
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
    pub(super) background: Option<std::sync::Arc<gpui_kit::RenderImage>>,
    pub(super) preview: Option<std::sync::Arc<gpui_kit::RenderImage>>,
    pub(super) source_key: Option<PathBuf>,
    pub(super) output_size: Option<(u32, u32)>,
    pub(super) drag: Option<(f32, f32)>,
    pub(super) radius: f32,
    pub(super) feather: f32,
    pub(super) erase: bool,
    pub(super) preview_pending: bool,
    pub(super) preview_dirty: bool,
    pub(super) preview_epoch: u64,
    pub(super) unsaved: bool,
    saves: actions::brush::Saves,
    pub(super) revision: u64,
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
            output_size: None,
            drag: None,
            radius: 0.05,
            feather: 0.45,
            erase: false,
            preview_pending: false,
            preview_dirty: false,
            preview_epoch: 0,
            unsaved: false,
            saves: Default::default(),
            revision: 0,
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
    pub(super) gallery_scroll: UniformListScrollHandle,
    pub(super) queue_scroll: UniformListScrollHandle,
}

pub(super) struct ModelManagerState {
    pub(super) snapshot: model_snapshot::ModelCache,
    pub(super) engine_ready: bool,
    pub(super) fast_patch: bool,
    pub(super) fasth3_v2_model: bool,
    pub(super) pih3_dwd_patch: bool,
    pub(super) veda_patch: bool,
    pub(super) ltx_pipelines: crate::ltx::PipelineSupport,
    pub(super) refresh_patch: bool,
    pub(super) recipe_scan: u64,
    pub(super) verifying_weights: bool,
    pub(super) verify_result: Option<String>,
    pub(super) downloads: crate::download::Downloads,
    pub(super) download_review: Option<(PathBuf, Vec<crate::download::Entry>)>,
    pub(super) pending_mlx_import: Option<(crate::download::MlxModel, PathBuf)>,
    pub(super) pending_ltx_import: Option<(crate::download::LtxModel, PathBuf)>,
    pub(super) deleting_model: bool,
}

impl ModelManagerState {
    pub(super) fn check_engine(settings: &Settings) -> bool {
        backend::installation::engine_ready(settings, settings.family)
    }

    fn new(queue: &Queue, settings: &Settings) -> Self {
        let mut downloads = crate::download::Downloads::new(queue.changes());
        downloads.set_mirror(settings.hf_mirror);
        let fast_patch = backend::file(&settings.models.join(backend::FAST));
        let fasth3_v2_model = backend::file(&settings.models.join(backend::FAST_V2));
        let pih3_dwd_patch = backend::file(&settings.models.join(backend::PIH3_DWD));
        let ltx_pipelines = crate::ltx::supported_pipelines(&settings.ltx.model);
        Self {
            snapshot: Default::default(),
            engine_ready: Self::check_engine(settings),
            fast_patch,
            fasth3_v2_model,
            pih3_dwd_patch,
            veda_patch: backend::file(&settings.models.join(backend::VEDA)),
            ltx_pipelines,
            refresh_patch: false,
            recipe_scan: 0,
            downloads,
            download_review: None,
            pending_mlx_import: None,
            pending_ltx_import: None,
            deleting_model: false,
            verifying_weights: false,
            verify_result: None,
        }
    }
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
        let family = settings.family;
        let models = ModelManagerState::new(&queue, &settings);
        // Recheck externally moved files on activation. Serialize refreshes so an
        // older background result can never overwrite a newer queue transition.
        cx.observe_window_activation(w, |studio, w, _| {
            if w.is_window_active() {
                studio.models.refresh_patch = true;
                studio.queue.changes().mark(crate::changes::GALLERY);
            }
        })
        .detach();
        let refresh_task = Self::start_refresh(&queue, cx);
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
        let form = Self::initial_form(&settings, &models, w, cx);
        let prompt_editor = PromptEditorState::new(&state_dir, w, cx);
        let mut workspace = WorkspaceState::new(appearance);
        workspace.setup_section = match family {
            ModelFamily::H3 => SetupSection::MiniMaxH3,
            ModelFamily::LtxVideo => SetupSection::LtxVideo,
            ModelFamily::Wan22 => SetupSection::Wan22,
            ModelFamily::HunyuanVideo15 => SetupSection::HunyuanVideo,
        };
        Self {
            #[cfg(test)]
            renders: Default::default(),
            _refresh_task: refresh_task,
            frame_stats: frame_stats::FrameStats::from_env(),
            panels: view::Panels::new(cx),
            queue,
            settings,
            settings_writes: Default::default(),
            state_dir,
            notifications: NotificationsState::with_error(warning),
            workspace,
            board: StoryboardState { shots, busy: false },
            mask_editor: MaskEditorState::default(),
            prompt_editor,
            jobs: JobViewState::default(),
            models,
            form,
            preview: PreviewState::default(),
        }
    }
}
