use crate::{
    backend,
    model::{Mode, ModelFamily, Request, Settings},
    queue::{Queue, Status},
    timed::Resolution,
};
use gpui_kit::component::TitleBar;
use gpui_kit::component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use gpui_kit::component::scroll::{Scrollbar, ScrollbarMode, ScrollbarStyles, ScrollbarThumbStyle};
use gpui_kit::component::searchable_list::SearchableListItem;
use gpui_kit::component::select::{SearchableVec, Select, SelectEvent, SelectState};
use gpui_kit::*;
use state::NotificationKind;
use std::{
    path::{Path, PathBuf},
    process::Command,
};
#[derive(Debug, Clone, Copy, PartialEq)]
enum Page {
    Create,
    Board,
    Jobs,
    Library,
    Setup,
    Guide,
    Preferences,
}
impl Page {
    fn workspace(self) -> bool {
        matches!(self, Self::Create | Self::Board | Self::Library)
    }
}
#[derive(Debug, Clone, Copy, PartialEq)]
enum SettingsSection {
    General,
    About,
}
#[derive(Debug, Clone, Copy, PartialEq)]
enum SetupSection {
    Paths,
    MiniMaxH3,
    LtxVideo,
    Wan22,
    HunyuanVideo,
    Upscale,
}
#[derive(Debug, Clone, Copy)]
enum Slot {
    Engine,
    Models,
    Outputs,
    LtxEngine,
    LtxModel,
    LtxTextEncoder,
    WanEngine,
    WanModel,
    HunyuanEngine,
    HunyuanRunner,
    HunyuanModel,
    HunyuanPocketAiModel,
    First,
    Last,
    References,
    Lora,
    Source,
    Mask,
    Character,
    Helper,
    Weights,
    Modules,
}
struct CopiedToast;
#[cfg(test)]
#[derive(Default)]
struct RenderCounts {
    root: std::cell::Cell<usize>,
    browser: std::cell::Cell<usize>,
    queue: std::cell::Cell<usize>,
    inspector: std::cell::Cell<usize>,
    generation: std::cell::Cell<usize>,
    playback: std::cell::Cell<usize>,
    list: std::cell::Cell<usize>,
    detail: std::cell::Cell<usize>,
}

struct Studio {
    #[cfg(test)]
    renders: RenderCounts,
    _refresh_task: Task<()>,
    frame_stats: Option<frame_stats::FrameStats>,
    panels: view::Panels,
    queue: Queue,
    settings: Settings,
    settings_writes: std::sync::Arc<crate::storage::SettingsWrites>,
    state_dir: PathBuf,
    notifications: state::NotificationsState,
    workspace: state::WorkspaceState,
    form: state::GenerationForm,
    preview: state::PreviewState,
    board: state::StoryboardState,
    mask_editor: state::MaskEditorState,
    prompt_editor: state::PromptEditorState,
    jobs: state::JobViewState,
    models: state::ModelManagerState,
}

/// One entry for the Studio dropdowns: a stable value plus its localized label.
#[derive(Clone)]
struct SelectChoice<V> {
    value: V,
    title: SharedString,
    disabled: bool,
}

type StepChoice = SelectChoice<String>;
type ModeChoice = SelectChoice<Mode>;
type FamilyChoice = SelectChoice<ModelFamily>;
type RecipeChoice = SelectChoice<&'static str>;
type PostChoice = SelectChoice<Option<Mode>>;
type DurationChoice = SelectChoice<String>;
type ResolutionChoice = SelectChoice<CanvasPreset>;

/// A resolution the user picks for the canvas. Timed timeline requests keep
/// the full preset so the delivery size can be separated from the engine
/// canvas; workflow modes pick their canvas size directly (including Viggle's
/// area presets).
#[derive(Clone, Copy, Debug, PartialEq)]
struct CanvasPreset {
    resolution: Option<Resolution>,
    canvas: (u32, u32),
    output: (u32, u32),
    group: Option<&'static str>,
    ratio: Option<&'static str>,
}

impl CanvasPreset {
    fn standard(resolution: Resolution) -> Self {
        let (canvas, output) = resolution.sizes().unwrap_or(((0, 0), (0, 0)));
        Self {
            resolution: Some(resolution),
            canvas,
            output,
            group: None,
            ratio: None,
        }
    }

    fn custom_canvas(group: &'static str, ratio: &'static str, width: u32, height: u32) -> Self {
        Self {
            resolution: None,
            canvas: (width, height),
            output: (width, height),
            group: Some(group),
            ratio: Some(ratio),
        }
    }

    fn custom() -> Self {
        Self {
            resolution: None,
            canvas: (0, 0),
            output: (0, 0),
            group: None,
            ratio: None,
        }
    }

    fn is_custom(self) -> bool {
        self.resolution.is_none() && self.group.is_none()
    }

    fn size(self, timed: bool) -> (u32, u32) {
        if timed { self.output } else { self.canvas }
    }
}

impl<V: Clone + PartialEq> SearchableListItem for SelectChoice<V> {
    type Value = V;

    fn title(&self) -> SharedString {
        self.title.clone()
    }

    fn value(&self) -> &Self::Value {
        &self.value
    }

    fn disabled(&self) -> bool {
        self.disabled
    }
}
fn field(v: impl ToString, w: &mut Window, cx: &mut Context<Studio>) -> Entity<InputState> {
    cx.new(|cx| InputState::new(w, cx).default_value(v.to_string()))
}
fn prompt(v: String, w: &mut Window, cx: &mut Context<Studio>) -> Entity<TextareaState> {
    cx.new(|cx| {
        let mut state = TextareaState::new(w, cx)
            // The inspector renders the prompt in a fixed 84 px box. Cap the
            // auto-grow height at the three rows that fit there so longer
            // prompts scroll inside the field instead of painting over the
            // sections below it.
            .auto_grow(3, 3)
            .placeholder(tr!("common.prompt_placeholder"))
            .default_value(v);
        state.set_scrollbar_renderer(Some(prompt_scrollbar()));
        state
    })
}
/// Pick a catalog LoRA that is already present in the model directory.
fn downloaded_lora(models: &Path) -> Option<PathBuf> {
    crate::download::lora_models()
        .into_iter()
        .flat_map(|model| model.files)
        .map(|file| models.join(file.path))
        .find(|path| backend::file(path))
}
/// The queue dock and prompt field share the same slim always-visible scrollbar.
fn thin_scrollbar_styles(styles: ScrollbarStyles) -> ScrollbarStyles {
    let thumb = |style: ScrollbarThumbStyle| style.width(px(4.)).inset(px(2.)).radius(px(2.));
    styles
        .track(|style| style.width(px(8.)))
        .thumb(thumb)
        .thumb_hover(thumb)
        .thumb_active(thumb)
}
fn prompt_scrollbar() -> gpui_kit::base::input::EditorScrollbarRenderer {
    std::rc::Rc::new(|context, _, _| {
        Scrollbar::vertical(&context)
            .id("prompt-scrollbar")
            .mode(ScrollbarMode::Always)
            .viewport_from_layout()
            .styles(thin_scrollbar_styles)
            .into_any_element()
    })
}
fn shown(p: Option<&Path>) -> String {
    p.filter(|p| !p.as_os_str().is_empty())
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| tr!("common.not_selected").into())
}
fn status(s: Status) -> &'static str {
    match s {
        Status::Done => tr!("common.done"),
        Status::Cancelled => tr!("common.cancelled"),
        Status::Queued => tr!("common.queued"),
        Status::Running => tr!("common.running"),
        Status::Interrupted => tr!("common.interrupted"),
        Status::Failed => tr!("common.failed"),
    }
}
mod appearance;
use appearance::Appearance;
mod frame_stats;
mod guide;
mod model_snapshot;
mod state;
mod view;
gpui_kit::assets::icon_assets!(
    StudioIcons,
    [
        ArrowDown,
        ArrowLeft,
        ArrowUp,
        Bell,
        BookmarkPlus,
        Box,
        Check,
        ChevronDown,
        ChevronRight,
        ChevronUp,
        CircleCheck,
        CircleQuestionMark,
        CircleX,
        Clapperboard,
        Clock,
        Cpu,
        Copy,
        Download,
        ExternalLink,
        Film,
        FolderOpen,
        HardDrive,
        Image,
        ImageOff,
        Info,
        Languages,
        Layers,
        ListVideo,
        LoaderCircle,
        Maximize,
        Maximize2,
        Minimize,
        Monitor,
        Moon,
        PanelBottom,
        PanelLeft,
        PanelRight,
        Palette,
        Pause,
        Play,
        Plus,
        Settings,
        SkipBack,
        SkipForward,
        SlidersHorizontal,
        Sparkles,
        Sun,
        Trash,
        TriangleAlert,
        Volume,
        VolumeX,
        X,
        ZoomIn,
        ZoomOut
    ]
);

pub fn run(queue: Queue, settings: Settings, state_dir: PathBuf, warning: String) {
    let exit = queue.clone();
    gpui_kit::application()
        .with_assets(StudioIcons)
        .run(move |cx| {
            gpui_kit::init(cx);
            let bounds = Bounds::centered(None, size(px(1240.), px(780.)), cx);
            let opts = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("Metis H3 Studio".into()),
                    ..TitleBar::title_bar_options()
                }),
                window_min_size: Some(size(px(960.), px(640.))),
                ..TitleBar::window_options()
            };
            gpui_kit::open_window(opts, cx, move |w, cx| {
                cx.new(|cx| Studio::new(queue, settings, state_dir, warning, w, cx))
            })
            .expect(tr!("common.open_failed"));
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();
            cx.activate(true);
        });
    exit.shutdown();
}

#[cfg(test)]
mod tests {
    use super::Page;
    use super::downloaded_lora;

    #[test]
    fn utility_pages_do_not_replace_the_active_workspace() {
        for page in [Page::Create, Page::Board, Page::Library] {
            assert!(page.workspace());
        }
        for page in [Page::Setup, Page::Jobs, Page::Preferences, Page::Guide] {
            assert!(!page.workspace());
        }
    }

    #[test]
    fn detects_a_downloaded_catalog_lora() {
        let root = std::env::temp_dir().join(format!("metis-lora-detect-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let file = crate::download::lora_models()
            .into_iter()
            .next()
            .unwrap()
            .files
            .into_iter()
            .next()
            .unwrap();
        assert_eq!(downloaded_lora(&root), None);
        let path = root.join(&file.path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, b"adapter").unwrap();
        assert_eq!(downloaded_lora(&root), Some(path));
        std::fs::remove_dir_all(&root).unwrap();
    }
}
