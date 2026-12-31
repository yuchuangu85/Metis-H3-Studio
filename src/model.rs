//! Shared serializable configuration and request model.
pub mod capabilities;
pub mod catalog;

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Settings {
    pub engine: PathBuf,
    pub models: PathBuf,
    pub outputs: PathBuf,
    /// Reuse DiT across shots, windows and compatible H3 queue jobs (opt-in).
    #[serde(default)]
    pub reuse_model: bool,
    /// Download Hugging Face files through the hf-mirror.com mirror.
    #[serde(default)]
    pub hf_mirror: bool,
    /// Model family the studio currently composes requests for.
    #[serde(default)]
    pub family: ModelFamily,
    /// Paths for the optional local LTX-Video MLX runner.
    #[serde(default)]
    pub ltx: LtxSettings,
    /// Paths for the optional Wan 2.2 MLX runner.
    #[serde(default)]
    pub wan: WanSettings,
    /// Paths for the optional HunyuanVideo 1.5 MLX runner.
    #[serde(default)]
    pub hunyuan: HunyuanSettings,
}

/// Families that share the studio UI but not the model runtime or the
/// generation constraints. `H3` is the existing MiniMax-H3/mmh3 studio.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ModelFamily {
    #[default]
    H3,
    LtxVideo,
    Wan22,
    HunyuanVideo15,
}

impl ModelFamily {
    pub const ALL: [Self; 4] = [Self::H3, Self::LtxVideo, Self::Wan22, Self::HunyuanVideo15];
}

/// Local files used by the external `ltx-2-mlx` command-line runner.
/// The runner is not bundled; weights may be downloaded from the LTX-Video
/// setup page or selected from a local directory.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LtxSettings {
    /// Path to the executable `ltx-2-mlx` launcher (its Python venv).
    pub engine: PathBuf,
    /// Directory of a converted local model pack (e.g. ltx-2.3-mlx-q4).
    pub model: PathBuf,
    /// Optional local Gemma directory; empty uses the runner's HF default.
    pub text_encoder: PathBuf,
}

/// Local files used by the external Wan 2.2 MLX Python runner.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct WanSettings {
    /// Python interpreter of the venv with the mlx-video-ultra package.
    pub engine: PathBuf,
    /// Directory containing config.json, model.safetensors, t5_encoder.safetensors,
    /// vae.safetensors and tokenizer/.
    pub model: PathBuf,
}

/// Local files used by the external HunyuanVideo 1.5 MLX Python runner.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HunyuanSettings {
    /// Official diffusers runner or the self-contained PocketAI Q8 package.
    pub backend: HunyuanBackend,
    /// Python interpreter with the runner's dependencies installed.
    pub engine: PathBuf,
    /// Path to the hunyuanvideo-1.5-mlx generate.py entry point.
    pub runner: PathBuf,
    /// Directory containing shared/ and 480p_t2v_distilled/.
    pub model: PathBuf,
    /// PocketAI model directory. Its runtime is expected at
    /// `.venv/bin/pocketai-video` inside this directory.
    pub pocketai_model: PathBuf,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum HunyuanBackend {
    #[default]
    OfficialMlx,
    PocketAiQ8,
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

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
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
    /// Whether the selected LoRA is applied for this request.
    #[serde(default = "lora_enabled_default")]
    pub lora_enabled: bool,
    /// Model family this request was composed for. Requests saved before
    /// LTX-Video support existed deserialize as MiniMax-H3.
    #[serde(default)]
    pub family: ModelFamily,
}
fn lora_enabled_default() -> bool {
    true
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
            steps: Mode::TextVideo.default_steps(),
            seed: 42,
            first: None,
            last: None,
            references: vec![],
            fast: false,
            lora: None,
            lora_enabled: true,
            family: ModelFamily::H3,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum AttentionMode {
    #[default]
    Auto,
    Sol,
    Veda,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SamplerMode {
    #[default]
    Euler,
    Renoise,
}

fn is_default_sampler(sampler: &SamplerMode) -> bool {
    *sampler == SamplerMode::Euler
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum LtxPipeline {
    #[default]
    OneStage,
    TwoStage,
    TwoStagesHq,
    Distilled,
}

fn is_default_ltx_pipeline(pipeline: &LtxPipeline) -> bool {
    *pipeline == LtxPipeline::OneStage
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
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
    /// Attention sparsity mode for Metal H3 (Auto = dense for Base, VSA for FastH3).
    pub attention: AttentionMode,
    /// Opt into the higher Sol threshold for this text-video request only.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub sol_turbo: bool,
    /// Sampling rule for Metal H3 (Euler default; Renoise maps to `--sampler renoise`).
    #[serde(default, skip_serializing_if = "is_default_sampler")]
    pub sampler: SamplerMode,
    /// Use INT8 Q/K + FP16 V attention precision (`--attention-precision int8-fp16`) on Metal.
    pub attention_int8: bool,
    /// Two-stage draft sampling steps at half width/height before full-res refinement (0 = off).
    pub draft_steps: u32,
    /// Optional strength multiplier for the primary `Request.lora` slot (0.0..=2.0).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lora_scale: Option<f32>,
    /// Additional stacked LoRA adapters with per-adapter strength multipliers (0.0..=2.0).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub extra_loras: Vec<(PathBuf, f32)>,
    /// Fit a still Repaint source inside the target canvas and fill the border
    /// with generated pixels instead of cover-cropping the source.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub outpaint: bool,
    /// Use the converted pi-H3 1.5 4-step DWD patch (`--schedule pih3 --dwd ...`, no Video VAE).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pih3_dwd: bool,
    /// Use the merged FastH3 8-step v2 INT8 ConvRot checkpoint (T2VA only, VSA 80%, shift-video=10).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub fasth3_v2: bool,
    /// LTX-Video pipeline: one-stage is the historic default; two-stage/HQ/distilled
    /// map to the corresponding ltx-2-mlx generate flags.
    #[serde(default, skip_serializing_if = "is_default_ltx_pipeline")]
    pub ltx_pipeline: LtxPipeline,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ltx_low_ram: bool,
    /// Only valid for the two-stage pipeline (`--refine-audio`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ltx_refine_audio: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub negative_prompt: String,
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
            attention: AttentionMode::Auto,
            sol_turbo: false,
            sampler: SamplerMode::Euler,
            attention_int8: false,
            draft_steps: 0,
            lora_scale: None,
            extra_loras: vec![],
            outpaint: false,
            pih3_dwd: false,
            fasth3_v2: false,
            ltx_pipeline: LtxPipeline::OneStage,
            ltx_low_ram: false,
            ltx_refine_audio: false,
            negative_prompt: String::new(),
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
        assert!(!settings.hf_mirror);
        assert_eq!(settings.family, ModelFamily::H3);
        assert_eq!(settings.ltx, LtxSettings::default());
    }

    #[test]
    fn old_requests_are_minimax_h3_and_ltx_round_trips() {
        let mut value = serde_json::to_value(Request::default()).unwrap();
        value.as_object_mut().unwrap().remove("family");
        let old: Request = serde_json::from_value(value).unwrap();
        assert_eq!(old.family, ModelFamily::H3);
        let request = Request {
            family: ModelFamily::LtxVideo,
            ..Default::default()
        };
        let restored: Request =
            serde_json::from_str(&serde_json::to_string(&request).unwrap()).unwrap();
        assert_eq!(restored.family, ModelFamily::LtxVideo);
    }

    #[test]
    fn sol_turbo_is_opt_in_and_does_not_change_existing_request_json() {
        let mut old = serde_json::to_value(Request::default()).unwrap();
        assert!(old["advanced"].get("sol_turbo").is_none());
        old["advanced"]["attention"] = "Sol".into();
        let mut r: Request = serde_json::from_value(old.clone()).unwrap();
        assert!(!r.advanced.sol_turbo);
        assert_eq!(serde_json::to_value(&r).unwrap(), old);

        r.advanced.sol_turbo = true;
        let saved = serde_json::to_value(&r).unwrap();
        assert_eq!(saved["advanced"]["sol_turbo"], true);
        let loaded: Request = serde_json::from_value(saved).unwrap();
        assert_eq!(loaded.advanced.attention, AttentionMode::Sol);
        assert!(loaded.advanced.sol_turbo);
    }

    #[test]
    fn outpaint_defaults_off_and_is_omitted_from_old_requests() {
        let r = Request::default();
        let saved = serde_json::to_value(&r).unwrap();
        assert!(saved["advanced"].get("outpaint").is_none());
        let loaded: Request = serde_json::from_value(saved).unwrap();
        assert!(!loaded.advanced.outpaint);
        let mut enabled = r;
        enabled.advanced.outpaint = true;
        let saved = serde_json::to_value(&enabled).unwrap();
        assert_eq!(saved["advanced"]["outpaint"], true);
    }

    #[test]
    fn old_requests_default_lora_enabled_and_disabled_round_trips() {
        let mut value = serde_json::to_value(Request::default()).unwrap();
        value.as_object_mut().unwrap().remove("lora_enabled");
        let old: Request = serde_json::from_value(value).unwrap();
        assert!(old.lora_enabled);
        let request = Request {
            lora: Some("adapter.safetensors".into()),
            lora_enabled: false,
            ..Default::default()
        };
        let restored: Request =
            serde_json::from_str(&serde_json::to_string(&request).unwrap()).unwrap();
        assert!(!restored.lora_enabled);
        assert_eq!(restored.lora, request.lora);
    }

    #[test]
    fn settings_family_and_ltx_paths_round_trip() {
        let settings = Settings {
            family: ModelFamily::LtxVideo,
            ltx: LtxSettings {
                engine: "/opt/ltx/ltx-2-mlx".into(),
                model: "/models/ltx-2.3-mlx-q4".into(),
                text_encoder: "/models/gemma".into(),
            },
            ..Default::default()
        };
        let restored: Settings =
            serde_json::from_str(&serde_json::to_string(&settings).unwrap()).unwrap();
        assert_eq!(restored.family, ModelFamily::LtxVideo);
        assert_eq!(restored.ltx, settings.ltx);
    }

    #[test]
    fn veda_and_renoise_default_off_and_round_trip() {
        let r = Request::default();
        let saved = serde_json::to_value(&r).unwrap();
        assert!(saved["advanced"].get("sampler").is_none());
        let loaded: Request = serde_json::from_value(saved).unwrap();
        assert_eq!(loaded.advanced.attention, AttentionMode::Auto);
        assert_eq!(loaded.advanced.sampler, SamplerMode::Euler);

        let mut tuned = r;
        tuned.advanced.attention = AttentionMode::Veda;
        tuned.advanced.sampler = SamplerMode::Renoise;
        let saved = serde_json::to_value(&tuned).unwrap();
        assert_eq!(saved["advanced"]["attention"], "Veda");
        assert_eq!(saved["advanced"]["sampler"], "Renoise");
        let loaded: Request = serde_json::from_value(saved).unwrap();
        assert_eq!(loaded.advanced.attention, AttentionMode::Veda);
        assert_eq!(loaded.advanced.sampler, SamplerMode::Renoise);
    }

    #[test]
    fn pih3_dwd_defaults_off_and_round_trips() {
        let r = Request::default();
        let saved = serde_json::to_value(&r).unwrap();
        assert!(saved["advanced"].get("pih3_dwd").is_none());
        let loaded: Request = serde_json::from_value(saved).unwrap();
        assert!(!loaded.advanced.pih3_dwd);

        let mut dwd = r;
        dwd.steps = 4;
        dwd.advanced.pih3_dwd = true;
        let saved = serde_json::to_value(&dwd).unwrap();
        assert_eq!(saved["advanced"]["pih3_dwd"], true);
        let loaded: Request = serde_json::from_value(saved).unwrap();
        assert!(loaded.advanced.pih3_dwd);
    }

    #[test]
    fn fasth3_v2_defaults_off_and_round_trips() {
        let r = Request::default();
        let saved = serde_json::to_value(&r).unwrap();
        assert!(saved["advanced"].get("fasth3_v2").is_none());
        let loaded: Request = serde_json::from_value(saved).unwrap();
        assert!(!loaded.advanced.fasth3_v2);

        let mut v2 = r;
        v2.steps = 8;
        v2.advanced.fasth3_v2 = true;
        let saved = serde_json::to_value(&v2).unwrap();
        assert_eq!(saved["advanced"]["fasth3_v2"], true);
        let loaded: Request = serde_json::from_value(saved).unwrap();
        assert!(loaded.advanced.fasth3_v2);
    }

    #[test]
    fn ltx_pipeline_options_default_off_and_round_trip() {
        let r = Request::default();
        let saved = serde_json::to_value(&r).unwrap();
        assert!(saved["advanced"].get("ltx_pipeline").is_none());
        assert!(saved["advanced"].get("ltx_low_ram").is_none());
        assert!(saved["advanced"].get("ltx_refine_audio").is_none());
        assert!(saved["advanced"].get("negative_prompt").is_none());
        let loaded: Request = serde_json::from_value(saved).unwrap();
        assert_eq!(loaded.advanced.ltx_pipeline, LtxPipeline::OneStage);
        assert!(!loaded.advanced.ltx_low_ram);
        assert!(!loaded.advanced.ltx_refine_audio);
        assert!(loaded.advanced.negative_prompt.is_empty());

        let mut tuned = r;
        tuned.advanced.ltx_pipeline = LtxPipeline::TwoStage;
        tuned.advanced.ltx_low_ram = true;
        tuned.advanced.ltx_refine_audio = true;
        tuned.advanced.negative_prompt = "blurry".into();
        let saved = serde_json::to_value(&tuned).unwrap();
        let loaded: Request = serde_json::from_value(saved).unwrap();
        assert_eq!(loaded.advanced.ltx_pipeline, LtxPipeline::TwoStage);
        assert!(loaded.advanced.ltx_low_ram);
        assert!(loaded.advanced.ltx_refine_audio);
        assert_eq!(loaded.advanced.negative_prompt, "blurry");
    }
}
