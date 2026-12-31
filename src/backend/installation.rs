//! Filesystem facts shared by the setup scan and live runner checks.
//! Do not consult the selected UI family when checking a queued request.
use crate::model::{HunyuanBackend, ModelFamily, Settings};
use std::path::{Path, PathBuf};

pub fn pocketai_executable(model: &Path) -> PathBuf {
    model.join(".venv/bin/pocketai-video")
}

pub fn active_engine(s: &Settings, family: ModelFamily) -> PathBuf {
    match family {
        ModelFamily::H3 => s.engine.clone(),
        ModelFamily::LtxVideo => s.ltx.engine.clone(),
        ModelFamily::Wan22 => s.wan.engine.clone(),
        ModelFamily::HunyuanVideo15 => match s.hunyuan.backend {
            HunyuanBackend::OfficialMlx => s.hunyuan.engine.clone(),
            HunyuanBackend::PocketAiQ8 => pocketai_executable(&s.hunyuan.pocketai_model),
        },
    }
}

pub fn engine_ready(s: &Settings, family: ModelFamily) -> bool {
    super::executable(&active_engine(s, family))
}

pub fn model_dir(path: &Path) -> bool {
    path.is_absolute() && path.is_dir()
}

pub fn file_size(path: &Path) -> Option<u64> {
    path.metadata()
        .ok()
        .filter(|m| m.is_file() && m.len() > 0)
        .map(|m| m.len())
}

/// File-based packs retain sizes so the checklist needs no second stat.
pub struct Pack {
    pub directory: bool,
    pub files: Vec<(&'static str, Option<u64>)>,
}

impl Pack {
    pub fn scan(root: &Path, required: &[&'static str]) -> Self {
        let directory = model_dir(root);
        let files = required
            .iter()
            .map(|&name| {
                let size = if directory {
                    file_size(&root.join(name))
                } else {
                    None
                };
                (name, size)
            })
            .collect();
        Self { directory, files }
    }

    pub fn ready(&self) -> bool {
        self.directory && self.files.iter().all(|(_, size)| size.is_some())
    }

    pub fn missing(&self) -> Vec<&'static str> {
        self.files
            .iter()
            .filter_map(|&(name, size)| size.is_none().then_some(name))
            .collect()
    }
}
