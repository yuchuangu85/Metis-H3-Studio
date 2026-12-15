use crate::{
    backend,
    model::{Mode, Request, Settings},
    queue::{Queue, Status},
    timed::Resolution,
};
use gpui_kit::component::TitleBar;
use gpui_kit::component::input::{Input, InputState, Textarea, TextareaState};
use gpui_kit::component::searchable_list::SearchableListItem;
use gpui_kit::component::select::{SearchableVec, Select, SelectEvent, SelectState};
use gpui_kit::*;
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
#[derive(Debug, Clone, Copy)]
enum Slot {
    Engine,
    Models,
    Outputs,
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
struct Studio {
    _refresh_task: Task<()>,
    deleting_work: bool,
    verifying_weights: bool,
    submitting: bool,
    board_busy: bool,
    downloads: crate::download::Downloads,
    download_review: Option<(PathBuf, Vec<crate::download::Entry>)>,
    shots: Vec<Request>,
    queue: Queue,
    settings: Settings,
    state_dir: PathBuf,
    page: Page,
    last_workspace: Page,
    selected_job: Option<String>,
    preview_video: Option<crate::video::Player>,
    preview_video_path: Option<PathBuf>,
    preview_video_frame: Option<crate::video::Frame>,
    preview_video_playing: bool,
    preview_video_muted: bool,
    preview_video_time: f64,
    preview_video_duration: f64,
    preview_video_fps: f64,
    preview_video_refresh: u8,
    preview_maximized: bool,
    browser_open: bool,
    inspector_open: bool,
    queue_open: bool,
    appearance: Appearance,
    guide_index: usize,
    advanced: bool,
    custom_duration: bool,
    mode: Mode,
    workflow: crate::model::Options,
    window_frames: Entity<InputState>,
    overlap: Entity<InputState>,
    pins: Entity<InputState>,
    prompt: Entity<TextareaState>,
    width: Entity<InputState>,
    height: Entity<InputState>,
    frames: Entity<InputState>,
    seconds: Entity<InputState>,
    steps: Entity<InputState>,
    step_select: Entity<SelectState<SearchableVec<StepChoice>>>,
    mode_select: Entity<SelectState<SearchableVec<ModeChoice>>>,
    recipe_select: Entity<SelectState<SearchableVec<RecipeChoice>>>,
    post_select: Entity<SelectState<SearchableVec<PostChoice>>>,
    duration_select: Entity<SelectState<SearchableVec<DurationChoice>>>,
    resolution_select: Entity<SelectState<SearchableVec<ResolutionChoice>>>,
    seed: Entity<InputState>,
    first: Option<PathBuf>,
    last: Option<PathBuf>,
    refs: Vec<PathBuf>,
    fast: bool,
    lora: Option<PathBuf>,
    notice: String,
    _subscriptions: Vec<Subscription>,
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
type RecipeChoice = SelectChoice<&'static str>;
type PostChoice = SelectChoice<Option<Mode>>;
type DurationChoice = SelectChoice<String>;
type ResolutionChoice = SelectChoice<Resolution>;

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
        TextareaState::new(w, cx)
            // The inspector renders the prompt in a fixed 84 px box. Cap the
            // auto-grow height at the three rows that fit there so longer
            // prompts scroll inside the field instead of painting over the
            // sections below it.
            .auto_grow(3, 3)
            .placeholder(tr!("common.prompt_placeholder"))
            .default_value(v)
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
mod guide;
mod state;
mod view;
gpui_kit::assets::icon_assets!(
    StudioIcons,
    [
        ArrowDown,
        ArrowLeft,
        ArrowUp,
        BookmarkPlus,
        Check,
        ChevronDown,
        ChevronUp,
        CircleCheck,
        CircleQuestionMark,
        CircleX,
        Clapperboard,
        Clock,
        Cpu,
        ExternalLink,
        Film,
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
        PanelLeft,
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
        VolumeX
    ]
);

pub fn run(queue: Queue, settings: Settings, state_dir: PathBuf) {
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
                cx.new(|cx| Studio::new(queue, settings, state_dir, w, cx))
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
