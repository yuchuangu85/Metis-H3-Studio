//! Shared serializable configuration and request model.
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Settings {
    pub engine: PathBuf,
    pub models: PathBuf,
    pub outputs: PathBuf,
    /// Reuse the loaded DiT across shots/windows of one job (opt-in).
    #[serde(default)]
    pub reuse_model: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mode {
    #[default]
    TextVideo,
    FirstLast,
    Reference,
    Image,
    Replace,
    ViggleSwap,
    Repaint,
    LongClip,
    SeedVR2,
    RelayVSR,
    RefModBake,
    RefModVideo,
}

impl Mode {
    pub fn upscale(self) -> bool {
        matches!(self, Self::SeedVR2 | Self::RelayVSR)
    }
    pub fn workflow(self) -> bool {
        matches!(
            self,
            Self::ViggleSwap | Self::Replace | Self::Repaint | Self::LongClip
        ) || self.upscale()
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::TextVideo => tr!("mode.text_video"),
            Self::FirstLast => tr!("mode.first_last"),
            Self::Reference => tr!("mode.reference"),
            Self::Image => tr!("mode.image"),
            Self::ViggleSwap => tr!("mode.viggle"),
            Self::Replace => tr!("mode.replace"),
            Self::Repaint => tr!("mode.repaint"),
            Self::LongClip => tr!("mode.longclip"),
            Self::SeedVR2 => tr!("mode.seedvr2"),
            Self::RefModBake => tr!("mode.refmod_bake"),
            Self::RefModVideo => tr!("mode.refmod_video"),
            Self::RelayVSR => tr!("mode.relayvsr"),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Request {
    pub mode: Mode,
    #[serde(default)]
    pub advanced: Options,
    pub prompt: String,
    pub width: u32,
    pub height: u32,
    pub frames: u32,
    pub steps: u32,
    pub seed: u64,
    pub first: Option<PathBuf>,
    pub last: Option<PathBuf>,
    pub references: Vec<PathBuf>,
    pub fast: bool,
    pub lora: Option<PathBuf>,
}

impl Default for Request {
    fn default() -> Self {
        Self {
            mode: Mode::TextVideo,
            advanced: Default::default(),
            prompt: String::new(),
            width: 672,
            height: 384,
            frames: 73,
            steps: 20,
            seed: 42,
            first: None,
            last: None,
            references: vec![],
            fast: false,
            lora: None,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Options {
    pub duration_seconds: Option<u32>,
    pub ref_strength: u32,
    pub extra_modules: Vec<(PathBuf, u32)>,
    pub denoise: u32,
    pub facefix: bool,
    pub viggle_edit: bool,
    pub post_upscale: Option<Mode>,
    pub source: Option<PathBuf>,
    pub mask: Option<PathBuf>,
    pub pins: String,
    pub keyframe_until: u32,
    pub joint_window: bool,
    pub window: u32,
    pub overlap: u32,
    pub scale: u32,
    pub relay_interval: u32,
    pub relay_detail: u32,
    pub sr_window: u32,
    pub tile_size: u32,
    pub tile_overlap: u32,
    pub seed_fp16: bool,
    pub no_color_correct: bool,
    pub helper: Option<PathBuf>,
    pub weights: Option<PathBuf>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            duration_seconds: None,
            source: None,
            mask: None,
            ref_strength: 100,
            extra_modules: vec![],
            denoise: 100,
            facefix: false,
            viggle_edit: false,
            post_upscale: None,
            pins: String::new(),
            keyframe_until: 90,
            joint_window: false,
            window: 73,
            overlap: 5,
            scale: 2,
            relay_interval: 15,
            relay_detail: 100,
            sr_window: 9,
            tile_size: 256,
            tile_overlap: 32,
            seed_fp16: false,
            no_color_correct: false,
            helper: None,
            weights: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_without_reuse_flag_default_off() {
        let settings: Settings =
            serde_json::from_str(r#"{"engine":"/e","models":"/m","outputs":"/o"}"#).unwrap();
        assert!(!settings.reuse_model);
    }
}
