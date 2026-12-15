use super::*;

mod actions;
mod form;
mod options;

impl Studio {
    pub(super) fn new(
        queue: Queue,
        settings: Settings,
        state_dir: PathBuf,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let r = Request::default();
        let changes = queue.changes();
        let downloads = crate::download::Downloads::new(changes.clone());
        let refresh_task = cx.spawn(async move |this, cx| {
            loop {
                let changed = changes.next().await;
                if this
                    .update(cx, |_, cx| {
                        // The queue dock is visible in every workspace, so job
                        // transitions must refresh the current view regardless
                        // of which workspace is open.
                        if changed != 0 {
                            cx.notify()
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        });
        let (shots, warning) = match crate::board::load(&state_dir) {
            Ok(v) => (v, String::new()),
            Err(e) => (Vec::new(), e),
        };
        let (appearance, warning) = match Appearance::load(&state_dir) {
            Ok(mode) => (mode, warning),
            Err(e) => (
                Appearance::default(),
                [warning, e]
                    .into_iter()
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join(tr!("common.detail_separator")),
            ),
        };
        appearance.apply(w, cx);
        cx.observe_window_appearance(w, |studio, w, cx| {
            if studio.appearance == Appearance::System {
                studio.appearance.apply_theme(w.appearance(), w, cx);
                cx.notify();
            }
        })
        .detach();
        let mode_select = cx.new(|cx| {
            SelectState::new(
                Self::mode_options(),
                Some(gpui_kit::component::IndexPath::new(0)),
                w,
                cx,
            )
        });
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
                Some(gpui_kit::component::IndexPath::new(4)),
                w,
                cx,
            )
        });
        let recipe_select = cx.new(|cx| {
            SelectState::new(
                Self::recipe_options(backend::file(&settings.models.join(backend::FAST))),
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
                Self::duration_options(),
                Some(gpui_kit::component::IndexPath::new(0)),
                w,
                cx,
            )
        });
        let resolution_select = cx.new(|cx| {
            SelectState::new(
                Self::resolution_options(),
                Some(gpui_kit::component::IndexPath::new(0)),
                w,
                cx,
            )
        });
        let duration_subscription = cx.subscribe_in(
            &duration_select,
            w,
            |this, _, event: &SelectEvent<SearchableVec<DurationChoice>>, window, cx| {
                if let SelectEvent::Confirm(Some(value)) = event {
                    if value == "custom" {
                        this.custom_duration = true;
                    } else if let Ok(seconds) = value.parse::<u32>() {
                        this.custom_duration = false;
                        this.seconds = field(seconds, window, cx);
                    }
                    cx.notify();
                }
            },
        );
        let resolution_subscription = cx.subscribe_in(
            &resolution_select,
            w,
            |this, _, event: &SelectEvent<SearchableVec<ResolutionChoice>>, window, cx| {
                if let SelectEvent::Confirm(Some(value)) = event
                    && let Ok((_, (width, height))) = value.sizes()
                {
                    this.width = field(width, window, cx);
                    this.height = field(height, window, cx);
                    cx.notify();
                }
            },
        );
        let recipe_subscription = cx.subscribe_in(
            &recipe_select,
            w,
            |this, _, event: &SelectEvent<SearchableVec<RecipeChoice>>, window, cx| {
                if let SelectEvent::Confirm(Some(value)) = event {
                    this.fast = *value == "fasth3";
                    this.step_select.update(cx, |state, cx| {
                        state.set_items(Self::step_options(this.fast), window, cx);
                        state.set_selected_value(
                            &(if this.fast { "4" } else { "20" }).to_owned(),
                            window,
                            cx,
                        );
                    });
                    this.steps = field(if this.fast { 4 } else { 20 }, window, cx);
                    if this.fast {
                        this.lora = None;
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
                    if this.workflow.post_upscale != value {
                        this.workflow.post_upscale = value;
                        this.workflow.weights = None;
                        this.workflow.helper = value.and_then(crate::upscale::built_helper);
                        cx.notify();
                    }
                }
            },
        );
        let selected_job = queue
            .recent_jobs(1, true)
            .1
            .into_iter()
            .next()
            .map(|job| job.id);
        Self {
            _refresh_task: refresh_task,
            deleting_work: false,
            appearance,
            guide_index: 0,
            verifying_weights: false,
            submitting: false,
            board_busy: false,
            shots,
            downloads,
            download_review: None,
            queue,
            settings,
            state_dir,
            page: Page::Create,
            last_workspace: Page::Create,
            selected_job,
            preview_video: None,
            preview_video_path: None,
            preview_video_frame: None,
            preview_video_playing: false,
            preview_video_muted: false,
            preview_video_time: 0.0,
            preview_video_duration: 0.0,
            preview_video_fps: 24.0,
            preview_video_refresh: 0,
            preview_maximized: false,
            browser_open: true,
            inspector_open: true,
            queue_open: true,
            advanced: false,
            custom_duration: false,
            mode: r.mode,
            workflow: crate::advanced::Options {
                duration_seconds: Some(5),
                ..Default::default()
            },
            window_frames: field(r.advanced.window, w, cx),
            overlap: field(r.advanced.overlap, w, cx),
            pins: field("", w, cx),
            prompt: prompt(String::new(), w, cx),
            width: field(854, w, cx),
            height: field(480, w, cx),
            frames: field(120, w, cx),
            seconds: field(5, w, cx),
            steps: field(r.steps, w, cx),
            mode_select,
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
            lora: None,
            notice: warning,
            _subscriptions: vec![
                mode_subscription,
                duration_subscription,
                resolution_subscription,
                recipe_subscription,
                post_subscription,
            ],
        }
    }
}
