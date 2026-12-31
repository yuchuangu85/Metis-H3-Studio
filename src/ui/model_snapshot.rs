//! Display only. Download plans, verification and generation still inspect the real files.
use super::*;
use crate::download::{self, Entry, LoraModel, LtxModel, MlxModel};
use backend::installation::{Pack, engine_ready, file_size};

pub(super) const WEIGHT_INVENTORY: [&str; 14] = [
    backend::FL,
    backend::RF,
    backend::VIGGLE,
    backend::VIGGLE_EDIT,
    backend::IM,
    backend::TE,
    backend::AV,
    backend::VV,
    backend::FV,
    backend::IV,
    backend::FAST,
    backend::FAST_V2,
    backend::LATENT_UPSCALER,
    backend::VEDA,
];

#[derive(Default)]
pub(super) struct ModelCache {
    pub(super) view: ModelSnapshot,
    settings: Option<Settings>,
    visible: Option<(Page, SetupSection)>,
    download_path: Option<String>,
    scanning: bool,
    dirty: bool,
}

impl ModelCache {
    pub(super) fn download_changed(&mut self, status: &download::Snapshot) {
        // Progress updates for the same file cannot install another weight.
        let path = status.progress.as_ref().map(|p| p.path.as_str());
        if !status.active || path != self.download_path.as_deref() {
            self.download_path = path.map(str::to_owned);
            self.dirty = true;
        }
    }

    fn begin(
        &mut self,
        page: Page,
        section: SetupSection,
        settings: &Settings,
        refresh: bool,
    ) -> bool {
        if !matches!(page, Page::Setup | Page::Preferences) {
            self.visible = None;
            return false;
        }
        let previous = self.visible.replace((page, section));
        self.dirty |= refresh || previous != Some((page, section));
        if previous.is_none()
            || self.settings.as_ref().is_none_or(|old| {
                old.models != settings.models
                    || old.engine != settings.engine
                    || old.ltx != settings.ltx
                    || old.wan != settings.wan
                    || old.hunyuan != settings.hunyuan
            })
        {
            // Never offer actions for the previous directory while the new scan runs.
            self.settings = Some(settings.clone());
            self.view = ModelSnapshot::default();
            self.dirty = true;
        }
        if self.scanning || !self.dirty {
            return false;
        }
        self.scanning = true;
        self.dirty = false;
        true
    }

    fn finish(&mut self, snapshot: ModelSnapshot) {
        self.scanning = false;
        // A single in-flight scan coalesces changes. The next render retries
        // once with the latest settings instead of publishing an obsolete result.
        if !self.dirty && self.visible.is_some() {
            self.view = snapshot;
        }
    }
}

impl Studio {
    /// Use the same recipe for the displayed checklist and the live download plan.
    pub(super) fn model_requirements(&self) -> Request {
        let form = &self.form;
        let mut advanced = form.workflow.clone();
        advanced.pih3_dwd &= !form.fast && form.family.supports_pih3_dwd(form.mode);
        advanced.fasth3_v2 &=
            !form.fast && !advanced.pih3_dwd && form.family.supports_fasth3_v2(form.mode);
        if !form.family.supports_veda(form.mode) {
            advanced.attention = crate::model::AttentionMode::Auto;
        }
        Request {
            mode: form.mode,
            family: form.family,
            fast: form.fast,
            advanced,
            references: form.refs.clone(),
            ..Default::default()
        }
    }

    pub(super) fn sync_model_snapshot(&mut self, cx: &mut Context<Self>) {
        if !self.models.snapshot.begin(
            self.workspace.page,
            self.workspace.setup_section,
            &self.settings,
            self.models.refresh_patch,
        ) {
            return;
        }
        let settings = self.settings.clone();
        let request = self.model_requirements();
        let scan = cx
            .background_executor()
            .spawn(async move { ModelSnapshot::scan(&settings, &request) });
        cx.spawn(async move |this, cx| {
            let snapshot = scan.await;
            let _ = this.update(cx, |studio, cx| {
                studio.models.snapshot.finish(snapshot);
                cx.notify();
            });
        })
        .detach();
    }
}

#[derive(Default)]
pub(super) struct ModelSnapshot {
    pub(super) loaded: bool,
    pub(super) h3_engine: bool,
    pub(super) ltx_engine: bool,
    pub(super) wan_engine: bool,
    pub(super) hunyuan_engine: bool,
    pub(super) hunyuan_runner: bool,
    pub(super) hunyuan_model: bool,
    pub(super) hunyuan_ready: bool,
    pub(super) wan_ready: bool,
    pub(super) ltx_ready: bool,
    pub(super) ltx_runnable: bool,
    pub(super) encoder_ready: bool,
    pub(super) required: Vec<&'static str>,
    pub(super) required_found: usize,
    pub(super) weights: Vec<(&'static str, Option<u64>)>,
    pub(super) pih3_dwd: Option<u64>,
    pub(super) ltx_files: Vec<(&'static str, Option<u64>)>,
    pub(super) ltx_found: usize,
    pub(super) active_pack: Option<LtxModel>,
    pub(super) ltx: Vec<(LtxModel, usize)>,
    pub(super) wan: Option<(LtxModel, usize)>,
    pub(super) hunyuan: Option<(LtxModel, usize)>,
    pub(super) mlx: Vec<(MlxModel, usize)>,
    pub(super) mlx_found: usize,
    pub(super) lora: Vec<(LoraModel, usize)>,
}

impl ModelSnapshot {
    pub(super) fn scan(settings: &Settings, request: &Request) -> Self {
        let mut required = backend::components(settings, request);
        if required.is_empty() {
            required = backend::components(settings, &Request::default());
        }
        let h3 = Pack::scan(&settings.models, &WEIGHT_INVENTORY);
        let weights = h3.files;
        // DWD is converted locally and has its own panel, not a catalog row.
        let pih3_dwd = if h3.directory {
            file_size(&settings.models.join(backend::PIH3_DWD))
        } else {
            None
        };
        let required_found = weights
            .iter()
            .filter(|(path, size)| required.contains(path) && size.is_some())
            .count()
            + usize::from(required.contains(&backend::PIH3_DWD) && pih3_dwd.is_some());
        let ltx = crate::ltx::installation(settings);
        let ltx_found = ltx
            .pack
            .files
            .iter()
            .filter(|(_, size)| size.is_some())
            .count();
        let (wan_engine, wan) = crate::wan::installation(settings);
        let hunyuan = crate::hunyuan::installation(settings);
        let installed = |files: &[Entry]| {
            files
                .iter()
                .filter(|file| backend::file(&settings.models.join(&file.path)))
                .count()
        };
        let pack = |model: LtxModel| {
            let count = installed(&model.files);
            (model, count)
        };
        let mlx: Vec<_> = download::mlx_models()
            .into_iter()
            .map(|model| {
                let count = installed(&model.files);
                (model, count)
            })
            .collect();
        Self {
            loaded: true,
            h3_engine: engine_ready(settings, ModelFamily::H3),
            ltx_engine: ltx.engine,
            wan_engine,
            hunyuan_engine: hunyuan.engine,
            hunyuan_runner: hunyuan.runner,
            hunyuan_model: hunyuan.model_ready(),
            hunyuan_ready: hunyuan.ready(),
            wan_ready: wan.ready(),
            ltx_ready: ltx.pack.ready(),
            ltx_runnable: ltx.engine && ltx.pack.ready() && ltx.encoder != Some(false),
            encoder_ready: ltx.encoder == Some(true),
            required,
            required_found,
            weights,
            pih3_dwd,
            ltx_files: ltx.pack.files,
            ltx_found,
            active_pack: download::resolve_ltx_pack(&settings.models, &settings.ltx.model, false),
            ltx: download::ltx_models().into_iter().map(pack).collect(),
            wan: download::wan_models().into_iter().next().map(pack),
            hunyuan: download::hunyuan_models().into_iter().next().map(pack),
            mlx_found: mlx
                .iter()
                .filter(|(model, count)| *count == model.files.len())
                .count(),
            mlx,
            lora: download::lora_models()
                .into_iter()
                .map(|model| {
                    let count = installed(&model.files);
                    (model, count)
                })
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ModelCache, ModelSnapshot, Page, Request, Settings, SetupSection, backend, download,
    };
    use std::fs;

    #[test]
    fn scans_once_per_change_and_discards_stale_results() {
        let mut cache = ModelCache::default();
        let mut settings = Settings::default();
        let paths = SetupSection::Paths;
        assert!(!cache.begin(Page::Create, paths, &settings, true));
        assert!(cache.begin(Page::Setup, paths, &settings, false));
        assert!(!cache.begin(Page::Setup, paths, &settings, false));
        settings.models = "other-root".into();
        assert!(!cache.begin(Page::Setup, paths, &settings, false));
        cache.finish(ModelSnapshot {
            loaded: true,
            ..Default::default()
        });
        assert!(!cache.view.loaded);
        assert!(cache.begin(Page::Setup, paths, &settings, false));
        cache.finish(ModelSnapshot {
            loaded: true,
            ..Default::default()
        });
        assert!(cache.view.loaded);
        assert!(!cache.begin(Page::Setup, paths, &settings, false));
        settings.hunyuan.backend = crate::model::HunyuanBackend::PocketAiQ8;
        assert!(cache.begin(Page::Setup, paths, &settings, false));
        assert!(!cache.view.loaded);
        cache.finish(ModelSnapshot::default());
        assert!(cache.begin(Page::Setup, SetupSection::Wan22, &settings, false));
        cache.finish(ModelSnapshot::default());
        assert!(cache.begin(Page::Setup, SetupSection::Wan22, &settings, true));
    }

    #[test]
    fn download_bytes_do_not_trigger_scans_but_new_files_and_stops_do() {
        let mut cache = ModelCache::default();
        let mut status = download::Snapshot {
            active: true,
            progress: Some(download::Progress {
                path: "a".into(),
                ..Default::default()
            }),
            ..Default::default()
        };
        let settings = Settings::default();
        let mut refresh = |status: &download::Snapshot| {
            cache.download_changed(status);
            let began = cache.begin(Page::Setup, SetupSection::LtxVideo, &settings, false);
            if began {
                cache.finish(ModelSnapshot::default());
            }
            began
        };
        assert!(refresh(&status));
        status.progress.as_mut().unwrap().downloaded = 100;
        assert!(!refresh(&status));
        status.progress.as_mut().unwrap().path = "b".into();
        assert!(refresh(&status));
        status.active = false;
        status.paused = true;
        assert!(refresh(&status));
        assert!(refresh(&download::Snapshot::default()));
    }

    #[test]
    fn checklist_includes_local_dwd_and_v2_and_rechecks_files_on_refresh() {
        let root = std::env::temp_dir().join(format!("metis-snapshot-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let mut settings = Settings {
            models: root.clone(),
            ..Default::default()
        };
        settings.ltx.model = root.join("ltx/ltx-2.3-mlx-q4");
        fs::create_dir_all(&settings.ltx.model).unwrap();
        for path in [backend::FL, backend::AV, backend::TE, backend::PIH3_DWD] {
            let file = root.join(path);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, b"weight").unwrap();
        }
        let mut request = Request::default();
        request.advanced.pih3_dwd = true;
        let dwd = ModelSnapshot::scan(&settings, &request);
        assert_eq!(dwd.required_found, 4);
        assert_eq!(dwd.required.len(), 4);
        assert!(dwd.required.contains(&backend::PIH3_DWD));
        assert!(!dwd.required.contains(&backend::VV));
        assert_eq!(dwd.pih3_dwd, Some(6));
        assert!(!dwd.ltx_ready);
        for name in crate::ltx::REQUIRED_WEIGHTS {
            fs::write(settings.ltx.model.join(name), b"pack").unwrap();
        }
        fs::write(root.join(backend::FAST_V2), b"v2").unwrap();
        fs::write(root.join(backend::VV), b"").unwrap();
        fs::write(root.join(backend::FV), b"fallback").unwrap();
        fs::remove_file(root.join(backend::PIH3_DWD)).unwrap();
        request.advanced.pih3_dwd = false;
        request.advanced.fasth3_v2 = true;
        let v2 = ModelSnapshot::scan(&settings, &request);
        assert_eq!(v2.pih3_dwd, None);
        assert!(v2.required.contains(&backend::FAST_V2));
        assert!(v2.required.contains(&backend::FV));
        assert_eq!(v2.required_found, v2.required.len());
        assert!(v2.ltx_ready);
        assert_eq!(v2.ltx_found, crate::ltx::REQUIRED_WEIGHTS.len());
        fs::remove_dir_all(root).unwrap();
    }
}
