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
    pub(super) fn set_language(&mut self, id: &str, w: &mut Window, cx: &mut Context<Self>) {
        if crate::i18n::current() == id {
            return;
        }
        match crate::i18n::set(id, &self.state_dir) {
            Ok(()) => {
                self.prompt.update(cx, |state, cx| {
                    state.set_placeholder(tr!("common.prompt_placeholder"), w, cx);
                });
                self.refresh_select_labels(w, cx);
                self.notice.clear();
                w.refresh();
            }
            Err(e) => self.notice = tr!("locale.save_error", @e = e),
        }
        cx.notify();
    }
    fn refresh_select_labels(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let mode = self.mode_select.read(cx).selected_value().copied();
        self.mode_select.update(cx, |state, cx| {
            state.set_items(Self::mode_options(), w, cx);
            if let Some(mode) = mode {
                state.set_selected_value(&mode, w, cx);
            }
        });
        let fast = self.fast;
        let steps = self.step_select.read(cx).selected_value().cloned();
        self.step_select.update(cx, |state, cx| {
            state.set_items(Self::step_options(fast), w, cx);
            if let Some(steps) = steps {
                state.set_selected_value(&steps, w, cx);
            }
        });
        let patch = backend::file(&self.settings.models.join(backend::FAST));
        let recipe = self.recipe_select.read(cx).selected_value().copied();
        self.recipe_select.update(cx, |state, cx| {
            state.set_items(Self::recipe_options(patch), w, cx);
            if let Some(recipe) = recipe {
                state.set_selected_value(&recipe, w, cx);
            }
        });
        let post = self.post_select.read(cx).selected_value().copied();
        self.post_select.update(cx, |state, cx| {
            state.set_items(Self::post_options(), w, cx);
            if let Some(post) = post {
                state.set_selected_value(&post, w, cx);
            }
        });
        let duration = self.duration_select.read(cx).selected_value().cloned();
        self.duration_select.update(cx, |state, cx| {
            state.set_items(Self::duration_options(), w, cx);
            if let Some(duration) = duration {
                state.set_selected_value(&duration, w, cx);
            }
        });
        let resolution = self.resolution_select.read(cx).selected_value().cloned();
        self.resolution_select.update(cx, |state, cx| {
            state.set_items(Self::resolution_options(), w, cx);
            if let Some(resolution) = resolution {
                state.set_selected_value(&resolution, w, cx);
            }
        });
    }
    pub(super) fn set_appearance(
        &mut self,
        mode: Appearance,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match mode.save(&self.state_dir) {
            Ok(()) => {
                self.appearance = mode;
                mode.apply(w, cx);
                self.notice.clear();
            }
            Err(e) => self.notice = tr!("state.appearance_error", @e = e),
        }
        cx.notify();
    }
    /// Switch the top-level work area and restore its default panel layout.
    /// Panel toggles remain available afterwards, so the defaults are only a
    /// starting point rather than a restriction.
    pub(super) fn go_workspace(&mut self, page: Page, cx: &mut Context<Self>) {
        if !page.workspace() {
            return;
        }
        self.page = page;
        self.last_workspace = page;
        self.preview_maximized = false;
        self.browser_open = page == Page::Create;
        self.inspector_open = true;
        self.queue_open = page == Page::Create;
        self.notice.clear();
        cx.notify();
    }

    /// Settings, guide and the expanded task list are utility surfaces. They
    /// keep the previous workspace so Back returns to where the user was.
    pub(super) fn open_aux(&mut self, page: Page, cx: &mut Context<Self>) {
        if self.page.workspace() {
            self.last_workspace = self.page;
        }
        self.page = page;
        self.preview_maximized = false;
        self.notice.clear();
        cx.notify();
    }

    pub(super) fn back_to_workspace(&mut self, cx: &mut Context<Self>) {
        self.go_workspace(self.last_workspace, cx);
    }

    pub(super) fn save_current_shot(&mut self, cx: &mut Context<Self>) {
        let request = match self.request(cx) {
            Ok(request) => request,
            Err(e) => {
                self.notice = e;
                cx.notify();
                return;
            }
        };
        if !(request.mode.upscale() || request.mode == Mode::RefModBake)
            && request.prompt.trim().is_empty()
        {
            self.notice = tr!("ui.prompt_needed").into();
            cx.notify();
            return;
        }
        self.edit_board(cx, move |v| v.push(request), Some(tr!("ui.shot_saved")));
    }
    pub(super) fn verify_weights(&mut self, profile: &'static str, cx: &mut Context<Self>) {
        if self.verifying_weights {
            return;
        }
        self.verifying_weights = true;
        let root = self.settings.models.clone();
        self.notice = tr!("state.verifying", @profile = profile, root.display());
        let job = cx
            .background_executor()
            .spawn(async move { crate::production::summary(profile, &root) });
        cx.spawn(async move |this, cx| {
            let message = job.await.unwrap_or_else(|e| e);
            let _ = this.update(cx, |u, cx| {
                u.verifying_weights = false;
                u.notice = message;
                cx.notify();
            });
        })
        .detach();
        cx.notify()
    }
    pub(super) fn choose(&mut self, slot: Slot, cx: &mut Context<Self>) {
        let dir = matches!(slot, Slot::Models | Slot::Outputs | Slot::Weights);
        let pick = cx.prompt_for_paths(PathPromptOptions {
            files: !dir,
            directories: dir,
            multiple: matches!(slot, Slot::References | Slot::Modules),
            prompt: Some(tr!("state.choose").into()),
        });
        cx.spawn(async move |this, cx| {
            let result = pick.await;
            let _ = this.update(cx, |u, cx| {
                match result {
                    Ok(Ok(Some(paths))) if !paths.is_empty() => {
                        let p = paths[0].clone();
                        let mut s = u.settings.clone();
                        match slot {
                            Slot::Engine => s.engine = p,
                            Slot::Models => s.models = p,
                            Slot::Outputs => s.outputs = p,
                            Slot::Source => u.workflow.source = Some(p),
                            Slot::Mask => u.workflow.mask = Some(p),
                            Slot::Character => u.refs = vec![p],
                            Slot::Helper => u.workflow.helper = Some(p),
                            Slot::Modules => u
                                .workflow
                                .extra_modules
                                .extend(paths.into_iter().map(|p| (p, 100))),
                            Slot::Weights => u.workflow.weights = Some(p),
                            Slot::First => u.first = Some(p),
                            Slot::Last => u.last = Some(p),
                            Slot::References => u.refs.extend(paths),
                            Slot::Lora => u.lora = Some(p),
                        }
                        if matches!(slot, Slot::Models | Slot::Engine | Slot::Outputs) {
                            u.download_review = None;
                            u.settings = s;
                            u.notice.clear();
                            u.persist_settings(cx);
                        }
                    }
                    Ok(Ok(_)) => {}
                    _ => u.notice = tr!("state.picker_error").into(),
                }
                cx.notify()
            });
        })
        .detach();
    }
    /// Persist settings without blocking the UI thread on fsync.
    pub(super) fn persist_settings(&mut self, cx: &mut Context<Self>) {
        let dir = self.state_dir.clone();
        let settings = self.settings.clone();
        let job = cx
            .background_executor()
            .spawn(async move { crate::save_settings(&dir, &settings) });
        cx.spawn(async move |this, cx| {
            let result = job.await;
            let _ = this.update(cx, |u, cx| {
                u.notice = match result {
                    Ok(()) => tr!("state.config_saved").into(),
                    Err(e) => e,
                };
                cx.notify();
            });
        })
        .detach();
    }
    pub(super) fn drop_media(&mut self, paths: &[PathBuf], cx: &mut Context<Self>) {
        match self.mode {
            Mode::FirstLast | Mode::LongClip => {
                if let Some(p) = paths.first() {
                    self.first = Some(p.clone())
                }
                if let Some(p) = paths.get(1) {
                    self.last = Some(p.clone())
                }
                self.notice = tr!("ui.dropped_keyframes").into();
            }
            Mode::Image | Mode::Reference => {
                self.refs.extend_from_slice(paths);
                self.notice = tr!("ui.dropped_refs", paths.len());
            }
            Mode::Repaint | Mode::ViggleSwap | Mode::Replace | Mode::SeedVR2 | Mode::RelayVSR => {
                for p in paths {
                    let ext = p
                        .extension()
                        .and_then(|s| s.to_str())
                        .unwrap_or("")
                        .to_ascii_lowercase();
                    match ext.as_str() {
                        "mp4" | "m4v" | "mov"
                            if self.mode == Mode::Repaint && self.workflow.source.is_some() =>
                        {
                            if self.workflow.mask.is_none() {
                                self.workflow.mask = Some(p.clone())
                            } else {
                                self.notice = tr!("ui.drop_full").into()
                            }
                        }
                        "mp4" | "m4v" | "mov" => self.workflow.source = Some(p.clone()),
                        "png" | "jpg" | "jpeg" if self.mode.upscale() => {
                            self.workflow.source = Some(p.clone())
                        }
                        "png" | "jpg" | "jpeg" if self.mode == Mode::Repaint => {
                            self.workflow.mask = Some(p.clone())
                        }
                        "png" | "jpg" | "jpeg"
                            if matches!(self.mode, Mode::ViggleSwap | Mode::Replace) =>
                        {
                            if self.mode == Mode::ViggleSwap {
                                self.refs.push(p.clone())
                            } else {
                                self.refs = vec![p.clone()]
                            }
                        }
                        _ => {
                            self.notice = tr!("ui.drop_media_bad").into();
                        }
                    }
                }
            }
            Mode::RefModBake => self.refs.extend_from_slice(paths),
            Mode::RefModVideo => {
                self.workflow.source = paths.first().cloned();
            }
            Mode::TextVideo => {
                self.notice = tr!("ui.drop_switch_mode").into();
            }
        }
        cx.notify()
    }
    pub(super) fn clear_pins(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.mode == Mode::ViggleSwap && !self.pins.read(cx).value().is_empty() {
            self.pins = field("", w, cx);
            self.notice = tr!("state.reordered").into();
        }
    }
    pub(super) fn request(&self, cx: &Context<Self>) -> Result<Request, String> {
        let number = |f: &Entity<InputState>, name: &str| -> Result<u32, String> {
            f.read(cx)
                .value()
                .trim()
                .parse()
                .map_err(|_| tr!("state.nonnegative", @name = name))
        };
        let fl = matches!(self.mode, Mode::FirstLast | Mode::LongClip);
        if self.mode.upscale() || self.mode == Mode::RefModBake {
            return Ok(Request {
                mode: self.mode,
                advanced: self.workflow.clone(),
                seed: if self.mode.upscale() {
                    self.seed
                        .read(cx)
                        .value()
                        .trim()
                        .parse()
                        .map_err(|_| tr!("state.upscale_seed"))?
                } else {
                    42
                },
                references: if self.mode == Mode::RefModBake {
                    self.refs.clone()
                } else {
                    vec![]
                },
                ..Default::default()
            });
        }
        let mut options = self.workflow.clone();
        if options.duration_seconds.is_some() {
            let seconds = if self.custom_duration
                || self
                    .duration_select
                    .read(cx)
                    .selected_value()
                    .is_some_and(|v| v == "custom")
            {
                number(&self.seconds, tr!("state.duration"))?
            } else {
                self.duration_select
                    .read(cx)
                    .selected_value()
                    .and_then(|value| value.parse().ok())
                    .unwrap_or_else(|| self.seconds.read(cx).value().parse().unwrap_or(5))
            };
            crate::timed::grid_frames(seconds)?;
            options.duration_seconds = Some(seconds);
        }
        let duration = options.duration_seconds;
        let (width, height) = if duration.is_some() {
            let resolution = self
                .resolution_select
                .read(cx)
                .selected_value()
                .copied()
                .unwrap_or_default();
            let (_, output) = resolution.sizes()?;
            output
        } else {
            (
                number(&self.width, tr!("state.width"))?,
                number(&self.height, tr!("state.height"))?,
            )
        };
        if self.mode == Mode::ViggleSwap {
            options.pins = self.pins.read(cx).value().trim().to_owned();
        }
        if self.mode == Mode::LongClip {
            options.window = number(&self.window_frames, tr!("state.window"))?;
            options.overlap = number(&self.overlap, tr!("state.overlap"))?;
        }
        let steps = if matches!(
            self.mode,
            Mode::TextVideo | Mode::FirstLast | Mode::LongClip
        ) {
            self.step_select
                .read(cx)
                .selected_value()
                .and_then(|value| value.parse().ok())
                .filter(|value| *value != 4 || self.fast)
                .unwrap_or(20)
        } else {
            number(&self.steps, tr!("state.steps"))?
        };
        Ok(Request {
            mode: self.mode,
            advanced: options,
            prompt: self.prompt.read(cx).value().trim().to_string(),
            width,
            height,
            frames: if let Some(seconds) = duration {
                seconds * 24
            } else if self.mode == Mode::Image {
                73
            } else {
                number(&self.frames, tr!("state.frames"))?
            },
            steps,
            seed: self
                .seed
                .read(cx)
                .value()
                .trim()
                .parse()
                .map_err(|_| tr!("state.seed"))?,
            first: if fl { self.first.clone() } else { None },
            last: if fl { self.last.clone() } else { None },
            references: if matches!(
                self.mode,
                Mode::Image | Mode::Reference | Mode::Replace | Mode::ViggleSwap | Mode::Repaint
            ) {
                self.refs.clone()
            } else {
                vec![]
            },
            fast: self.fast,
            lora: self.lora.clone(),
        })
    }
    pub(super) fn confirm_delete_work(
        &mut self,
        id: String,
        file: String,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.deleting_work {
            return;
        }
        self.deleting_work = true;
        let detail = tr!("ui.delete_work_detail", file.as_str());
        let choice = w.prompt(
            PromptLevel::Warning,
            tr!("ui.delete_work_title"),
            Some(&detail),
            &[
                PromptButton::cancel(tr!("common.cancel")),
                PromptButton::new(tr!("ui.delete_work")),
            ],
            cx,
        );
        let queue = self.queue.clone();
        let deleted_id = id.clone();
        cx.spawn(async move |this, cx| {
            let result = if choice.await == Ok(1) {
                Some(
                    cx.background_executor()
                        .spawn(async move { queue.delete_work(&id) })
                        .await,
                )
            } else {
                None
            };
            let _ = this.update(cx, move |u, cx| {
                u.deleting_work = false;
                if let Some(result) = result {
                    if result.is_ok() && u.selected_job.as_deref() == Some(deleted_id.as_str()) {
                        u.selected_job = None;
                    }
                    u.notice = match result {
                        Ok(()) => tr!("ui.work_deleted").into(),
                        Err(e) => tr!("ui.delete_work_error", @e = e),
                    };
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn submit(&mut self, cx: &mut Context<Self>) {
        if self.submitting {
            return;
        }
        let request = match self.request(cx) {
            Ok(request) => request,
            Err(e) => {
                self.notice = e;
                cx.notify();
                return;
            }
        };
        self.submitting = true;
        self.notice = tr!("state.queueing").into();
        let queue = self.queue.clone();
        let settings = self.settings.clone();
        let job = cx
            .background_executor()
            .spawn(async move { queue.submit(settings, request) });
        cx.spawn(async move |this, cx| {
            let result = job.await;
            let _ = this.update(cx, |u, cx| {
                u.submitting = false;
                match result {
                    Ok(_) => {
                        u.notice = tr!("state.queued").into();
                    }
                    Err(e) => u.notice = e,
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
    pub(super) fn submit_board(&mut self, cx: &mut Context<Self>) {
        if self.submitting || self.shots.is_empty() {
            return;
        }
        self.submitting = true;
        self.notice = tr!("state.queueing").into();
        let queue = self.queue.clone();
        let settings = self.settings.clone();
        let shots = self.shots.clone();
        let job = cx
            .background_executor()
            .spawn(async move { queue.submit_batch(settings, shots) });
        cx.spawn(async move |this, cx| {
            let result = job.await;
            let _ = this.update(cx, |u, cx| {
                u.submitting = false;
                match result {
                    Ok(ids) => {
                        u.notice = tr!("ui.queued_shots", ids.len());
                    }
                    Err(e) => u.notice = e,
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
    pub(super) fn edit_board(
        &mut self,
        cx: &mut Context<Self>,
        edit: impl FnOnce(&mut Vec<Request>) + Send + 'static,
        saved: Option<&'static str>,
    ) {
        if self.board_busy {
            return;
        }
        self.board_busy = true;
        let dir = self.state_dir.clone();
        let shots = self.shots.clone();
        let job = cx
            .background_executor()
            .spawn(async move { crate::board::apply(&dir, &shots, edit) });
        cx.spawn(async move |this, cx| {
            let result = job.await;
            let _ = this.update(cx, |u, cx| {
                u.board_busy = false;
                match result {
                    Ok(next) => {
                        u.shots = next;
                        if let Some(message) = saved {
                            u.notice = message.into();
                        } else {
                            u.notice.clear();
                        }
                    }
                    Err(e) => u.notice = e,
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
    pub(super) fn cancel_job(&mut self, id: String, cx: &mut Context<Self>) {
        self.notice = tr!("ui.cancel_requested").into();
        let queue = self.queue.clone();
        let job = cx
            .background_executor()
            .spawn(async move { queue.cancel(&id) });
        cx.spawn(async move |this, cx| {
            let result = job.await;
            let _ = this.update(cx, |u, cx| {
                if let Err(e) = result {
                    u.notice = e;
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
    pub(super) fn mode(&mut self, m: Mode, w: &mut Window, cx: &mut Context<Self>) {
        if m == self.mode {
            return;
        }
        if self.workflow.duration_seconds.is_some() {
            self.width = field(672, w, cx);
            self.height = field(384, w, cx);
            self.frames = field(73, w, cx);
        }
        if m == Mode::Image || self.mode == Mode::Image {
            let (x, y) = if m == Mode::Image {
                (2048, 2048)
            } else {
                (672, 384)
            };
            self.width = field(x, w, cx);
            self.height = field(y, w, cx);
        }
        self.steps = field(
            if matches!(m, Mode::Image | Mode::ViggleSwap) {
                6
            } else {
                20
            },
            w,
            cx,
        );
        self.step_select.update(cx, |state, cx| {
            state.set_items(Self::step_options(false), w, cx);
            state.set_selected_value(&"20".to_owned(), w, cx);
        });
        self.recipe_select.update(cx, |state, cx| {
            state.set_selected_value(&"base", w, cx);
        });
        self.post_select.update(cx, |state, cx| {
            state.set_selected_value(&None, w, cx);
        });
        self.duration_select.update(cx, |state, cx| {
            state.set_selected_value(&"5".to_owned(), w, cx);
        });
        self.resolution_select.update(cx, |state, cx| {
            state.set_selected_value(&Resolution::default(), w, cx);
        });
        if m == Mode::ViggleSwap {
            self.width = field(1024, w, cx);
            self.height = field(576, w, cx);
        }
        self.fast = false;
        self.lora = None;
        self.refs.clear();
        self.workflow = Default::default();
        self.pins = field("", w, cx);
        self.workflow.joint_window = m == Mode::LongClip;
        self.workflow.helper = crate::upscale::built_helper(m);
        self.window_frames = field(self.workflow.window, w, cx);
        self.overlap = field(self.workflow.overlap, w, cx);
        if m == Mode::LongClip || self.mode == Mode::LongClip {
            self.frames = field(if m == Mode::LongClip { 141 } else { 73 }, w, cx);
        }
        if matches!(m, Mode::ViggleSwap | Mode::Replace)
            && self.prompt.read(cx).value().trim().is_empty()
        {
            self.prompt = prompt(tr!("state.default_swap_prompt").into(), w, cx);
        }
        if m == Mode::TextVideo {
            self.timed_preset(5, Resolution::default(), w, cx);
        }
        self.download_review = None;
        self.mode = m;
        self.mode_select.update(cx, |state, cx| {
            state.set_selected_value(&m, w, cx);
        });
        self.notice.clear();
        cx.notify()
    }
    pub(super) fn timed_preset(
        &mut self,
        seconds: u32,
        resolution: Resolution,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Ok((_, (width, height))) = resolution.sizes() else {
            return;
        };
        self.workflow.duration_seconds = Some(seconds);
        self.custom_duration = false;
        self.seconds = field(seconds, w, cx);
        self.duration_select.update(cx, |state, cx| {
            state.set_selected_value(&seconds.to_string(), w, cx);
        });
        self.width = field(width, w, cx);
        self.height = field(height, w, cx);
        self.resolution_select.update(cx, |state, cx| {
            state.set_selected_value(&resolution, w, cx);
        });
        self.frames = field(seconds * 24, w, cx);
    }
    pub(super) fn manual_canvas(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        // Manual text-to-video uses one native H3 window, not a timed multi-window job.
        let resolution = self
            .resolution_select
            .read(cx)
            .selected_value()
            .copied()
            .unwrap_or_default();
        let Ok((canvas, _)) = resolution.sizes() else {
            return;
        };
        let frames = self
            .seconds
            .read(cx)
            .value()
            .parse()
            .ok()
            .and_then(|s| crate::timed::grid_frames(s).ok())
            .unwrap_or(124)
            .min(1025);
        self.workflow.duration_seconds = None;
        self.width = field(canvas.0, w, cx);
        self.height = field(canvas.1, w, cx);
        self.frames = field(frames, w, cx);
    }
    pub(super) fn load(&mut self, r: &Request, w: &mut Window, cx: &mut Context<Self>) {
        self.mode = r.mode;
        self.mode_select.update(cx, |state, cx| {
            state.set_selected_value(&r.mode, w, cx);
        });
        self.workflow = r.advanced.clone();
        self.post_select.update(cx, |state, cx| {
            state.set_selected_value(&r.advanced.post_upscale, w, cx);
        });
        self.seconds = field(r.advanced.duration_seconds.unwrap_or(5), w, cx);
        self.custom_duration = r
            .advanced
            .duration_seconds
            .is_some_and(|s| !crate::timed::DURATIONS.contains(&s));
        self.duration_select.update(cx, |state, cx| {
            let value = r
                .advanced
                .duration_seconds
                .filter(|seconds| crate::timed::DURATIONS.contains(seconds))
                .map_or_else(|| "custom".to_owned(), |seconds| seconds.to_string());
            state.set_selected_value(&value, w, cx);
        });
        self.pins = field(&r.advanced.pins, w, cx);
        if r.mode == Mode::RefModBake {
            self.workflow.source = None;
        }
        self.window_frames = field(r.advanced.window, w, cx);
        self.overlap = field(r.advanced.overlap, w, cx);
        self.download_review = None;
        self.fast = r.fast;
        self.recipe_select.update(cx, |state, cx| {
            state.set_selected_value(if r.fast { &"fasth3" } else { &"base" }, w, cx);
        });
        self.lora = r.lora.clone();
        self.prompt = prompt(r.prompt.clone(), w, cx);
        self.width = field(r.width, w, cx);
        self.height = field(r.height, w, cx);
        self.resolution_select.update(cx, |state, cx| {
            let value = crate::timed::resolution(r.width, r.height).unwrap_or_default();
            state.set_selected_value(&value, w, cx);
        });
        self.steps = field(r.steps, w, cx);
        self.step_select.update(cx, |state, cx| {
            let value = if r.fast && r.steps == 4 {
                4
            } else if [8, 12, 16, 20].contains(&r.steps) {
                r.steps
            } else {
                20
            };
            state.set_items(Self::step_options(r.fast), w, cx);
            state.set_selected_value(&value.to_string(), w, cx);
        });
        self.seed = field(r.seed, w, cx);
        self.frames = field(r.frames, w, cx);
        self.first = r.first.clone();
        self.last = r.last.clone();
        self.refs = if r.mode == Mode::RefModBake {
            backend::bake_sources(r)
                .into_iter()
                .map(Path::to_owned)
                .collect()
        } else {
            r.references.clone()
        };
        self.page = Page::Create;
        self.last_workspace = Page::Create;
        self.browser_open = true;
        self.inspector_open = true;
        self.queue_open = true;
        self.advanced = true;
        self.notice = tr!("state.reused").into();
        cx.notify()
    }
    pub(super) fn open(&mut self, p: &Path, image: bool, cx: &mut Context<Self>) {
        self.stop_preview_video();
        let result = if image {
            p.canonicalize()
                .and_then(|p| Command::new("/usr/bin/open").arg(p).spawn())
                .map(|mut c| {
                    std::thread::spawn(move || c.wait());
                })
                .map_err(|e| e.to_string())
        } else {
            crate::media::play(p)
        };
        if let Err(e) = result {
            self.notice = e;
        }
        cx.notify();
    }
}
