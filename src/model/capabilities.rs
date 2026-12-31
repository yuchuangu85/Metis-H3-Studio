//! Shared mode policy for the form, request validator and engine adapters.
use super::{HunyuanBackend, LtxPipeline, Mode, ModelFamily, Options};
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResolutionLimit {
    pub max_dimension: u32,
    pub max_area: u64,
    pub max_short_side: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DraftSupport {
    Available,
    Hidden,
    HasInputs,
    LongDuration,
    StepsTooLow,
    CanvasNotAligned64,
}

#[derive(Clone, Copy, Debug)]
pub struct DraftCheck {
    pub mode: Mode,
    pub fast: bool,
    pub pih3_dwd: bool,
    pub fasth3_v2: bool,
    pub duration_seconds: Option<u32>,
    pub width: u32,
    pub height: u32,
    pub steps: u32,
    pub has_inputs: bool,
}

/// Pure extension check (no filesystem I/O) for whether a local path is a still PNG/JPEG.
pub fn is_still_image_path(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| matches!(ext.to_ascii_lowercase().as_str(), "png" | "jpg" | "jpeg"))
}

impl Mode {
    pub const FAST_STEPS: u32 = 4;
    pub const STEP_PRESETS: [u32; 5] = [Self::FAST_STEPS, 8, 12, 16, 20];

    /// The base selector lists presets. Historical and CLI requests can use 1–200.
    pub fn step_enabled(steps: u32, fast: bool) -> bool {
        Self::STEP_PRESETS.contains(&steps) && (steps == Self::FAST_STEPS) == fast
    }

    pub fn recipe_steps(self, fast: bool) -> u32 {
        if fast && self.supports_fast() {
            Self::FAST_STEPS
        } else {
            self.default_steps()
        }
    }

    pub const fn default_steps(self) -> u32 {
        match self {
            Self::Image | Self::ViggleSwap => 6,
            _ => 20,
        }
    }

    pub fn upscale(self) -> bool {
        matches!(self, Self::SeedVR2 | Self::RelayVSR)
    }

    pub fn workflow(self) -> bool {
        matches!(
            self,
            Self::ViggleSwap | Self::Replace | Self::Repaint | Self::LongClip
        ) || self.upscale()
    }

    pub fn supports_fast(self) -> bool {
        matches!(self, Self::TextVideo | Self::FirstLast | Self::LongClip)
    }

    pub fn supports_endpoints(self) -> bool {
        matches!(self, Self::FirstLast | Self::LongClip)
    }

    pub fn supports_timeline(self) -> bool {
        self == Self::TextVideo
    }

    pub fn supports_duration(self) -> bool {
        matches!(self, Self::TextVideo | Self::FirstLast | Self::Reference)
    }

    pub fn supports_lora(self, fast: bool) -> bool {
        !fast && !self.upscale() && !matches!(self, Self::ViggleSwap | Self::RefModBake)
    }

    pub fn supports_post_upscale(self) -> bool {
        !self.upscale() && self != Self::RefModBake
    }

    pub fn supports_attention_tuning(self) -> bool {
        !self.upscale() && self != Self::RefModBake
    }

    /// Viggle's fixed six-step Euler recipe is the one H3 mode that accepts
    /// neither Veda-Sparse attention nor the Renoise sampler.
    pub fn supports_veda(self) -> bool {
        self.supports_attention_tuning() && self != Self::ViggleSwap
    }

    pub fn supports_renoise(self) -> bool {
        self.supports_attention_tuning() && self != Self::ViggleSwap
    }

    pub fn supports_draft_steps(self) -> bool {
        matches!(self, Self::TextVideo | Self::Image)
    }

    pub fn supports_still_source(self) -> bool {
        self == Self::Repaint || self.upscale()
    }

    pub fn is_still_output(self, source: Option<&Path>) -> bool {
        self == Self::Image
            || (self.supports_still_source() && source.is_some_and(is_still_image_path))
    }

    pub fn supports_outpaint(self, source: Option<&Path>) -> bool {
        self == Self::Repaint && source.is_some_and(is_still_image_path)
    }

    /// Total raw inputs, including the legacy source field for RefMod baking.
    pub fn max_references(self) -> usize {
        match self {
            Self::Replace => 1,
            Self::Repaint => 8,
            Self::Image | Self::ViggleSwap | Self::RefModBake => 9,
            Self::Reference => 16,
            Self::TextVideo
            | Self::FirstLast
            | Self::LongClip
            | Self::SeedVR2
            | Self::RelayVSR
            | Self::RefModVideo => 0,
        }
    }

    /// Limits on raw image, video and audio tracks for generation. RefMod baking
    /// has its own source list and only applies the aggregate limit.
    pub fn reference_limits(self) -> (usize, usize, usize) {
        match self {
            Self::Reference => (9, 3, 3),
            Self::Repaint => (6, 1, 1),
            _ => (self.max_references(), 0, 0),
        }
    }
}

impl LtxPipeline {
    pub fn supports_negative_prompt(self) -> bool {
        self != Self::Distilled
    }
}

/// Family-level capability gates. Every UI control and validator asks these
/// rather than assuming the MiniMax-H3 rule set when the selected model is
/// LTX-Video. H3 keeps all of its existing modes and workflows.
impl ModelFamily {
    /// Defaults for a new form, never limits on a saved request.
    pub const fn default_steps(self, mode: Mode) -> u32 {
        match self {
            Self::H3 => mode.default_steps(),
            Self::LtxVideo => 30,
            Self::Wan22 => 40,
            Self::HunyuanVideo15 => 50,
        }
    }

    pub fn supports_negative_prompt(self, pipeline: LtxPipeline, backend: HunyuanBackend) -> bool {
        match self {
            Self::H3 => false,
            Self::LtxVideo => pipeline.supports_negative_prompt(),
            Self::Wan22 => true,
            Self::HunyuanVideo15 => backend == HunyuanBackend::OfficialMlx,
        }
    }

    pub fn supports_mode(self, mode: Mode) -> bool {
        match self {
            Self::H3 => true,
            Self::LtxVideo | Self::Wan22 => matches!(mode, Mode::TextVideo | Mode::FirstLast),
            Self::HunyuanVideo15 => mode == Mode::TextVideo,
        }
    }

    /// H3 and LTX generate audio; Wan 2.2 and HunyuanVideo 1.5 return silent video.
    pub fn has_audio(self) -> bool {
        matches!(self, Self::H3 | Self::LtxVideo)
    }

    /// Per-family spatial grid alignment enforced by the model's VAE/DiT.
    pub fn resolution_multiple(self) -> u32 {
        match self {
            Self::HunyuanVideo15 => 16,
            Self::H3 | Self::LtxVideo | Self::Wan22 => 32,
        }
    }

    /// Per-family canvas safety ceiling (8192 px). Models without an upstream
    /// resolution hard cap share the same ceiling and enforce only their own
    /// spatial alignment multiple.
    pub fn resolution_limit(self) -> ResolutionLimit {
        ResolutionLimit {
            max_dimension: 8192,
            max_area: 8192 * 8192,
            max_short_side: 8192,
        }
    }

    pub fn allows_resolution(self, width: u32, height: u32) -> bool {
        let limit = self.resolution_limit();
        let multiple = self.resolution_multiple();
        // H3/LTX timed deliveries use exact output sizes such as 854x480;
        // those are validated by the timed-delivery grid, not the canvas grid.
        let grid_ok = matches!(self, Self::H3 | Self::LtxVideo)
            || (width.is_multiple_of(multiple) && height.is_multiple_of(multiple));
        (32..=limit.max_dimension).contains(&width)
            && (32..=limit.max_dimension).contains(&height)
            && grid_ok
            && u64::from(width) * u64::from(height) <= limit.max_area
            && width.min(height) <= limit.max_short_side
    }

    /// Scale a requested canvas down (preserving aspect) until it fits this
    /// family's limit and spatial multiple. Already-valid sizes are returned unchanged.
    pub fn clamp_resolution(self, width: u32, height: u32) -> (u32, u32) {
        if self.allows_resolution(width, height) {
            return (width, height);
        }
        let limit = self.resolution_limit();
        let multiple = self.resolution_multiple();
        let w = width.clamp(32, limit.max_dimension) as f64;
        let h = height.clamp(32, limit.max_dimension) as f64;
        let mut scale = (f64::from(limit.max_short_side) / w.min(h)).min(1.0);
        let area = (w * scale) * (h * scale);
        if area > limit.max_area as f64 {
            scale *= (limit.max_area as f64 / area).sqrt();
        }
        let snap = |value: f64| {
            let units = (value / f64::from(multiple)).floor() as u32;
            (units * multiple).clamp(32, limit.max_dimension)
        };
        (snap(w * scale), snap(h * scale))
    }

    /// H3's FastH3 recipe only patches its own mmh3 DiT.
    pub fn supports_fast(self, mode: Mode) -> bool {
        self == Self::H3 && mode.supports_fast()
    }

    pub fn supports_pih3_dwd(self, mode: Mode) -> bool {
        self == Self::H3 && matches!(mode, Mode::TextVideo | Mode::FirstLast)
    }

    pub fn supports_fasth3_v2(self, mode: Mode) -> bool {
        self == Self::H3 && mode == Mode::TextVideo
    }

    pub const PIH3_DWD_STEPS: [u32; 2] = [2, 4];
    /// Largest whole-second single-pass clip that fits within the 1025-frame
    /// ceiling at 24 fps (LTX 8n+1: 1009 f; H3/DWD 17n+5: 1008 f).
    pub const SINGLE_PASS_MAX_TIMED_SECONDS: u32 = 42;
    pub const SINGLE_PASS_MAX_SECONDS: u32 = 15;

    /// Recipes/families that cannot run multi-window joint denoising cap each
    /// single shot to 42 s; TextVideo still allows up to 300 s via a timeline script.
    pub fn max_single_shot_seconds(self, options: &Options) -> Option<u32> {
        (self == Self::LtxVideo || (self == Self::H3 && options.pih3_dwd))
            .then_some(Self::SINGLE_PASS_MAX_TIMED_SECONDS)
    }

    pub fn max_duration_seconds(self, mode: Mode, options: &Options) -> Option<u32> {
        if mode == Mode::FirstLast {
            self.max_single_shot_seconds(options)
        } else {
            None
        }
    }

    pub fn max_preset_duration_seconds(self, mode: Mode, options: &Options) -> Option<u32> {
        self.max_duration_seconds(mode, options)
            .or_else(|| self.max_single_shot_seconds(options))
    }

    pub fn allows_custom_duration(self, mode: Mode, _options: &Options) -> bool {
        self.supports_duration(mode)
    }

    pub fn max_frames(self, _options: &Options) -> Option<u32> {
        None
    }

    pub fn valid_frames(self, frames: u32, options: &Options) -> bool {
        match self {
            Self::H3 => {
                (5..=1025).contains(&frames)
                    && (frames - 5).is_multiple_of(17)
                    && self.max_frames(options).is_none_or(|max| frames <= max)
            }
            Self::LtxVideo => (9..=1025).contains(&frames) && (frames - 1).is_multiple_of(8),
            Self::Wan22 | Self::HunyuanVideo15 => {
                (5..=1025).contains(&frames) && (frames - 1).is_multiple_of(4)
            }
        }
    }

    pub fn snap_frames(self, frames: u32, options: &Options) -> u32 {
        match self {
            Self::H3 => {
                let max = self.max_frames(options).unwrap_or(1025);
                let n = (frames.clamp(5, max) - 5 + 8) / 17;
                (5 + n * 17).min(max)
            }
            Self::LtxVideo => {
                let n = ((frames.max(9) - 1) as f64 / 8.0).round() as u32;
                (n * 8 + 1).clamp(9, 1025)
            }
            Self::Wan22 | Self::HunyuanVideo15 => {
                let n = ((frames.max(5) - 1) as f64 / 4.0).round() as u32;
                (n * 4 + 1).clamp(5, 1025)
            }
        }
    }

    pub fn supports_quality_presets(self, mode: Mode) -> bool {
        self == Self::H3 && mode == Mode::TextVideo
    }

    pub fn supports_int8_attention(self, mode: Mode, _options: &Options) -> bool {
        self.supports_attention_tuning(mode)
    }

    pub fn draft_support(self, input: DraftCheck) -> DraftSupport {
        if !self.supports_draft_steps(input.mode) || input.fast || input.pih3_dwd || input.fasth3_v2
        {
            return DraftSupport::Hidden;
        }
        if input.has_inputs {
            return DraftSupport::HasInputs;
        }
        if input
            .duration_seconds
            .is_some_and(|s| s > Self::SINGLE_PASS_MAX_SECONDS)
        {
            return DraftSupport::LongDuration;
        }
        if input.steps <= 1 {
            return DraftSupport::StepsTooLow;
        }
        if input.duration_seconds.is_none()
            && (input.width == 0
                || input.height == 0
                || !input.width.is_multiple_of(64)
                || !input.height.is_multiple_of(64))
        {
            return DraftSupport::CanvasNotAligned64;
        }
        DraftSupport::Available
    }

    /// LoRA files are only applied by mmh3 (dataset-specific adapter files).
    pub fn supports_lora(self, mode: Mode, fast: bool) -> bool {
        self == Self::H3 && mode.supports_lora(fast)
    }

    /// The two MLX video upscalers are independent post-processors and work
    /// on both H3 and LTX-Video outputs.
    pub fn supports_post_upscale(self, mode: Mode) -> bool {
        mode.supports_post_upscale()
    }

    /// Timed scripts parse and assemble delivery clips independently of H3.
    pub fn supports_timeline(self, mode: Mode) -> bool {
        match self {
            Self::H3 | Self::LtxVideo => mode.supports_timeline(),
            Self::Wan22 | Self::HunyuanVideo15 => false,
        }
    }

    /// Duration presets align to each family's native latent grid (17n+5 or 8n+1).
    pub fn supports_duration(self, mode: Mode) -> bool {
        match self {
            Self::H3 | Self::LtxVideo => mode.supports_duration(),
            Self::Wan22 | Self::HunyuanVideo15 => false,
        }
    }

    pub fn supports_endpoints(self, mode: Mode) -> bool {
        self.supports_mode(mode) && mode.supports_endpoints()
    }

    /// Wan 2.2 takes a first-frame image only; its FirstLast mode must not
    /// offer a last-frame control.
    pub fn supports_last_frame(self, mode: Mode) -> bool {
        self != Self::Wan22 && self.supports_endpoints(mode)
    }

    pub fn supports_attention_tuning(self, mode: Mode) -> bool {
        self == Self::H3 && mode.supports_attention_tuning()
    }

    pub fn supports_veda(self, mode: Mode) -> bool {
        self == Self::H3 && mode.supports_veda()
    }

    pub fn supports_renoise(self, mode: Mode) -> bool {
        self == Self::H3 && mode.supports_renoise()
    }

    pub fn supports_draft_steps(self, mode: Mode) -> bool {
        self == Self::H3 && mode.supports_draft_steps()
    }
}

#[cfg(test)]
mod tests;
