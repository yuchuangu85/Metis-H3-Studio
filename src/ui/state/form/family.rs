use super::*;

impl Studio {
    /// Switch from the current controls, even if an unrelated input (e.g. seed) is invalid.
    pub(in crate::ui) fn set_family(
        &mut self,
        family: ModelFamily,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if family == self.form.family {
            return;
        }
        self.suspend_brush(cx);
        let value = |f: &Entity<InputState>| -> Option<u32> {
            f.read(cx).value().trim().parse::<u32>().ok()
        };
        let preset = self
            .form
            .resolution_select
            .read(cx)
            .selected_value()
            .copied()
            .unwrap_or_else(|| CanvasPreset::standard(Resolution::default()));
        let current = Request {
            family: self.form.family,
            mode: self.form.mode,
            first: self.form.first.clone(),
            last: self.form.last.clone(),
            width: value(&self.form.width).unwrap_or(864),
            height: value(&self.form.height).unwrap_or(480),
            frames: value(&self.form.frames).unwrap_or(73),
            prompt: self.form.prompt.read(cx).value().to_string(),
            advanced: crate::model::Options {
                duration_seconds: self
                    .form
                    .workflow
                    .duration_seconds
                    .map(|_| value(&self.form.seconds).unwrap_or(5)),
                ..Default::default()
            },
            ..Default::default()
        };
        let mut next = rules::switch_family(current, family, preset, self.form.first_frame_size);
        if family.supports_lora(next.mode, false) {
            next.lora = downloaded_lora(&self.settings.models);
        }
        if next.mode != Mode::FirstLast {
            self.form.first_frame_size = None;
        }
        self.apply_form_request(next, w, cx);
        cx.notify();
    }

    pub(in crate::ui) fn load(&mut self, r: &Request, w: &mut Window, cx: &mut Context<Self>) {
        if self.mask_editor.unsaved && (self.mask_editor.active || r.mode == Mode::Repaint) {
            let request = r.clone();
            self.after_mask_close_in(w, cx, move |u, w, cx| u.load(&request, w, cx));
            return;
        }
        self.suspend_brush(cx);
        let r = rules::replay(r);
        self.form.prompt = prompt(r.prompt.clone(), w, cx);
        self.form.first_frame_size = if r.mode == Mode::FirstLast {
            r.first
                .as_deref()
                .and_then(|path| crate::media::image_dimensions(path).ok())
        } else {
            None
        };
        self.form.seed = field(r.seed, w, cx);
        self.form.ltx_negative = field(&r.advanced.negative_prompt, w, cx);
        if r.advanced.duration_seconds.is_none() {
            self.set_seconds_value(5, w, cx);
            let items = Self::duration_options(r.family, r.mode, &r.advanced);
            self.form.duration_select.update(cx, |state, cx| {
                state.set_items(items, w, cx);
                state.set_selected_value(&"5".to_owned(), w, cx);
            });
        }
        self.apply_form_request(r, w, cx);
        self.workspace.activate(Page::Create);
        self.notify_notice(tr!("state.reused"));
        cx.notify()
    }

    pub(in crate::ui::state) fn sync_duration(
        &mut self,
        seconds: u32,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let max_preset = self
            .form
            .family
            .max_preset_duration_seconds(self.form.mode, &self.form.workflow);
        let in_presets = crate::timed::DURATIONS.contains(&seconds)
            && max_preset.is_none_or(|max| seconds <= max);
        self.form.custom_duration = !in_presets;
        self.set_seconds_value(seconds, w, cx);
        let family = self.form.family;
        let mode = self.form.mode;
        let items = Self::duration_options(family, mode, &self.form.workflow);
        self.form.duration_select.update(cx, |state, cx| {
            state.set_items(items, w, cx);
            let value = if self.form.custom_duration {
                "custom".to_owned()
            } else {
                seconds.to_string()
            };
            state.set_selected_value(&value, w, cx);
        });
    }

    // Family switches keep live prompt/seed controls; replay restores them from history.
    pub(super) fn apply_form_request(
        &mut self,
        r: Request,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let family = r.family;
        if family != self.form.family {
            self.form.family = family;
            self.settings.family = family;
            self.persist_settings(cx);
            self.form.family_select.update(cx, |state, cx| {
                state.set_selected_value(&family, w, cx);
            });
            self.check_family_setup(family);
        }
        self.models.download_review = None;
        self.form.mode = r.mode;
        self.form.mode_select.update(cx, |state, cx| {
            state.set_items(Self::mode_options(family), w, cx);
            state.set_selected_value(&r.mode, w, cx);
        });
        self.form.post_select.update(cx, |state, cx| {
            state.set_selected_value(&r.advanced.post_upscale, w, cx);
        });
        self.form.custom_duration = false;
        self.form.pins = field(&r.advanced.pins, w, cx);
        self.form.window_frames = field(r.advanced.window, w, cx);
        self.form.overlap = field(r.advanced.overlap, w, cx);
        self.form.fast = r.fast;
        self.form.lora = r.lora;
        self.form.lora_enabled = r.lora_enabled;
        self.form.first = r.first;
        self.form.last = r.last;
        self.form.refs = r.references;
        self.set_canvas_size(r.width, r.height, w, cx);
        let timed = r.family.supports_duration(r.mode) && r.advanced.duration_seconds.is_some();
        let selected = self.matching_resolution_preset(r.width, r.height, timed);
        let res_items = Self::resolution_options(r.family, r.mode, self.form.first_frame_size);
        self.form.resolution_select.update(cx, |state, cx| {
            state.set_items(res_items, w, cx);
            state.set_selected_value(&selected, w, cx);
        });
        self.form.steps = field(r.steps, w, cx);
        self.form.workflow = r.advanced;
        if let Some(seconds) = self.form.workflow.duration_seconds {
            self.sync_duration(seconds, w, cx);
        }
        self.form.detected_seed_fp16 = None;
        self.sync_recipe(w, cx);
        self.form.sync_steps(r.steps, w, cx);
        self.set_frames_value(r.frames, w, cx);
        self.probe_seedvr2_weights(cx);
    }

    fn check_family_setup(&mut self, family: ModelFamily) {
        self.workspace.setup_section = match family {
            ModelFamily::LtxVideo => SetupSection::LtxVideo,
            ModelFamily::Wan22 => SetupSection::Wan22,
            ModelFamily::HunyuanVideo15 => SetupSection::HunyuanVideo,
            ModelFamily::H3 => SetupSection::MiniMaxH3,
        };
        if let Some(message) = setup_warning(&self.settings, family) {
            self.notify_warning(message);
        }
    }
}

fn setup_warning(settings: &Settings, family: ModelFamily) -> Option<String> {
    let mut missing = Vec::new();
    let key = match family {
        ModelFamily::LtxVideo => {
            let ltx = crate::ltx::installation(settings);
            if !ltx.engine {
                missing.push(tr!("ltx.engine_label"));
            }
            if !ltx.pack.ready() {
                missing.push(tr!("ltx.checklist_pack_title"));
            }
            if ltx.encoder == Some(false) {
                missing.push(tr!("ltx.text_encoder_label"));
            }
            "ltx.switch_missing"
        }
        ModelFamily::Wan22 => {
            let (engine, pack) = crate::wan::installation(settings);
            if !engine {
                missing.push(tr!("wan.engine_label"));
            }
            if !pack.ready() {
                missing.push(tr!("wan.model_label"));
            }
            "wan.switch_missing"
        }
        ModelFamily::HunyuanVideo15 => {
            missing = crate::hunyuan::missing_requirements(settings);
            "hunyuan.switch_missing"
        }
        // H3 checks request-dependent components rather than a fixed pack.
        ModelFamily::H3 => return None,
    };
    (!missing.is_empty()).then(|| {
        let items = missing.join(tr!("common.list_separator"));
        tr!(key, @items = items)
    })
}

#[cfg(test)]
mod tests {
    use super::{ModelFamily, Request, Settings, setup_warning};
    use crate::{hunyuan, ltx, model::HunyuanBackend, ui::model_snapshot::ModelSnapshot, wan};
    use std::fs;

    #[test]
    fn checklist_switch_and_live_preflight_agree_on_each_active_pack() {
        use ModelFamily::{HunyuanVideo15, LtxVideo, Wan22};
        let root = std::env::temp_dir().join(format!("metis-readiness-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let mut s = Settings {
            models: root.clone(),
            outputs: root.clone(),
            ..Default::default()
        };
        s.ltx.engine = "/bin/echo".into();
        s.wan.engine = s.ltx.engine.clone();
        s.hunyuan.engine = s.ltx.engine.clone();
        s.ltx.model = root.join("ltx");
        s.wan.model = root.join("wan");
        s.hunyuan.model = root.join("official");
        s.hunyuan.runner = root.join("generate.py");
        for (dir, required) in [
            (&s.ltx.model, &ltx::REQUIRED_WEIGHTS[..]),
            (&s.wan.model, &wan::REQUIRED_WEIGHTS[..]),
            (&s.hunyuan.model, &hunyuan::REQUIRED_WEIGHTS[..]),
        ] {
            for name in required {
                let path = dir.join(name);
                fs::create_dir_all(path.parent().unwrap()).unwrap();
                fs::write(path, b"weight").unwrap();
            }
        }
        // Settings stays H3, like a queued job after a family switch.
        let check = |s: &Settings, family, expected| {
            let request = Request {
                family,
                prompt: "rain".into(),
                steps: 37,
                ..Default::default()
            };
            let snapshot = ModelSnapshot::scan(s, &request);
            let ready = match family {
                LtxVideo => snapshot.ltx_runnable,
                Wan22 => snapshot.wan_engine && snapshot.wan_ready,
                HunyuanVideo15 => snapshot.hunyuan_ready,
                ModelFamily::H3 => unreachable!(),
            };
            assert_eq!(ready, expected, "snapshot: {family:?}");
            assert_eq!(
                setup_warning(s, family).is_none(),
                expected,
                "warning: {family:?}"
            );
            let result = crate::runtime::preflight(s, &request);
            assert_eq!(result.is_ok(), expected, "preflight: {family:?} {result:?}");
            result.err().unwrap_or_default()
        };
        check(&s, LtxVideo, true);
        s.ltx.text_encoder = root.join("gemma");
        assert!(check(&s, LtxVideo, false).contains("gemma"));
        assert!(ModelSnapshot::scan(&s, &Request::default()).ltx_ready);
        fs::create_dir(&s.ltx.text_encoder).unwrap();
        check(&s, LtxVideo, true);
        check(&s, Wan22, true);
        fs::write(s.wan.model.join("tokenizer/tokenizer.json"), b"").unwrap();
        assert!(check(&s, Wan22, false).contains("tokenizer/tokenizer.json"));
        assert_eq!(
            check(&s, HunyuanVideo15, false),
            tr!("hunyuan.runner_missing")
        );
        assert!(hunyuan::installation(&s).model_ready());
        fs::write(&s.hunyuan.runner, b"runner").unwrap();
        check(&s, HunyuanVideo15, true);
        s.hunyuan.backend = HunyuanBackend::PocketAiQ8;
        s.hunyuan.pocketai_model = root.join("pocketai");
        assert_eq!(
            check(&s, HunyuanVideo15, false),
            tr!("hunyuan.pocketai_dir_missing")
        );
        fs::create_dir_all(s.hunyuan.pocketai_model.join(".venv/bin")).unwrap();
        assert_eq!(
            check(&s, HunyuanVideo15, false),
            tr!("hunyuan.pocketai_runtime_missing")
        );
        std::os::unix::fs::symlink("/bin/echo", hunyuan::active_engine(&s)).unwrap();
        for dir in hunyuan::POCKETAI_REQUIRED_DIRS {
            let path = s.hunyuan.pocketai_model.join(dir);
            fs::create_dir(&path).unwrap();
            assert!(check(&s, HunyuanVideo15, false).contains(dir));
            fs::write(path.join("weight"), b"data").unwrap();
        }
        s.hunyuan.runner.clear();
        check(&s, HunyuanVideo15, true);
        fs::remove_dir_all(root).unwrap();
    }
}
