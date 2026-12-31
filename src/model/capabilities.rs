//! Shared mode policy for the form, request validator and engine adapters.
use super::{HunyuanBackend, LtxPipeline, Mode, ModelFamily};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResolutionLimit {
    pub max_dimension: u32,
    pub max_area: u64,
    pub max_short_side: u32,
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

    /// Per-family canvas limits. H3/LTX keep the historical 8192px ceiling;
    /// Wan 2.2 follows its model config max_area (1280x704), and the downloaded
    /// HunyuanVideo 1.5 pack is 480p-class.
    pub fn resolution_limit(self) -> ResolutionLimit {
        match self {
            Self::H3 | Self::LtxVideo => ResolutionLimit {
                max_dimension: 8192,
                max_area: 8192 * 8192,
                max_short_side: 8192,
            },
            Self::Wan22 => ResolutionLimit {
                max_dimension: 1280,
                max_area: 901_120,
                max_short_side: 1280,
            },
            Self::HunyuanVideo15 => ResolutionLimit {
                max_dimension: 864,
                max_area: 414_720,
                max_short_side: 480,
            },
        }
    }

    pub fn allows_resolution(self, width: u32, height: u32) -> bool {
        let limit = self.resolution_limit();
        // H3/LTX timed deliveries use exact output sizes such as 854x480;
        // those are validated by the timed-delivery grid, not the 32px canvas grid.
        let grid_ok = matches!(self, Self::H3 | Self::LtxVideo)
            || (width.is_multiple_of(32) && height.is_multiple_of(32));
        (32..=limit.max_dimension).contains(&width)
            && (32..=limit.max_dimension).contains(&height)
            && grid_ok
            && u64::from(width) * u64::from(height) <= limit.max_area
            && width.min(height) <= limit.max_short_side
    }

    /// Scale a requested canvas down (preserving aspect) until it fits this
    /// family's limit. Already-valid sizes are returned unchanged.
    pub fn clamp_resolution(self, width: u32, height: u32) -> (u32, u32) {
        if self.allows_resolution(width, height) {
            return (width, height);
        }
        let limit = self.resolution_limit();
        let w = width.clamp(32, limit.max_dimension) as f64;
        let h = height.clamp(32, limit.max_dimension) as f64;
        let mut scale = (f64::from(limit.max_short_side) / w.min(h)).min(1.0);
        let area = (w * scale) * (h * scale);
        if area > limit.max_area as f64 {
            scale *= (limit.max_area as f64 / area).sqrt();
        }
        let clamp_32 =
            |value: f64| (((value / 32.0).floor() as u32).max(1) * 32).min(limit.max_dimension);
        (clamp_32(w * scale), clamp_32(h * scale))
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
mod tests {
    use super::{Mode, ModelFamily};

    #[test]
    fn family_defaults_and_negative_prompts_respect_runner_variants() {
        use super::{
            HunyuanBackend::{OfficialMlx, PocketAiQ8},
            LtxPipeline::{Distilled, OneStage},
        };
        assert_eq!(
            ModelFamily::ALL.map(|family| family.default_steps(Mode::TextVideo)),
            [20, 30, 40, 50]
        );
        assert_eq!(ModelFamily::H3.default_steps(Mode::Image), 6);
        for (pipeline, backend, expected) in [
            (OneStage, OfficialMlx, [false, true, true, true]),
            (Distilled, PocketAiQ8, [false, false, true, false]),
        ] {
            assert_eq!(
                ModelFamily::ALL.map(|family| family.supports_negative_prompt(pipeline, backend)),
                expected
            );
        }
    }

    #[test]
    fn only_base_presets_and_the_four_step_patch_are_selectable() {
        let enabled = |fast| {
            Mode::STEP_PRESETS
                .into_iter()
                .filter(|&steps| Mode::step_enabled(steps, fast))
                .collect::<Vec<_>>()
        };
        assert_eq!(enabled(false), [8, 12, 16, 20]);
        assert_eq!(enabled(true), [4]);
        assert!(!Mode::step_enabled(6, false));
        for mode in [Mode::TextVideo, Mode::FirstLast, Mode::LongClip] {
            assert!(mode.supports_fast());
            assert!(Mode::step_enabled(mode.default_steps(), false));
            assert!(mode.supports_lora(false));
            assert!(!mode.supports_lora(true));
        }
        assert_eq!(Mode::ViggleSwap.default_steps(), 6);
        assert_eq!(Mode::Image.default_steps(), 6);
        assert!(!Mode::ViggleSwap.supports_lora(false));
        assert!(!Mode::Image.supports_fast());
        assert!(Mode::Image.supports_lora(false));
        for mode in [Mode::TextVideo, Mode::FirstLast, Mode::Reference] {
            assert!(mode.supports_duration());
        }
        for mode in [Mode::Image, Mode::Replace, Mode::LongClip] {
            assert!(!mode.supports_duration());
        }
    }

    #[test]
    fn ltx_video_restricts_modes_and_h3_only_features() {
        for mode in [Mode::TextVideo, Mode::FirstLast] {
            assert!(ModelFamily::LtxVideo.supports_mode(mode));
            assert!(!ModelFamily::LtxVideo.supports_fast(mode));
            assert!(!ModelFamily::LtxVideo.supports_lora(mode, false));
            assert!(ModelFamily::LtxVideo.supports_post_upscale(mode));
            assert!(ModelFamily::LtxVideo.supports_duration(mode));
            assert_eq!(
                ModelFamily::LtxVideo.supports_timeline(mode),
                mode == Mode::TextVideo
            );
        }
        assert!(ModelFamily::LtxVideo.supports_endpoints(Mode::FirstLast));
        assert!(!ModelFamily::LtxVideo.supports_endpoints(Mode::TextVideo));
        // Endpoints stay a mode property for H3: an image request never takes
        // first/last frames, even though they share the same family.
        assert!(ModelFamily::H3.supports_endpoints(Mode::FirstLast));
        assert!(ModelFamily::H3.supports_endpoints(Mode::LongClip));
        assert!(!ModelFamily::H3.supports_endpoints(Mode::TextVideo));
        assert!(!ModelFamily::H3.supports_endpoints(Mode::Image));
        assert!(!ModelFamily::H3.supports_endpoints(Mode::Reference));
        for mode in [
            Mode::Reference,
            Mode::Image,
            Mode::ViggleSwap,
            Mode::Replace,
            Mode::Repaint,
            Mode::LongClip,
            Mode::SeedVR2,
            Mode::RelayVSR,
            Mode::RefModBake,
            Mode::RefModVideo,
        ] {
            assert!(!ModelFamily::LtxVideo.supports_mode(mode), "{mode:?}");
        }
        // MiniMax-H3 keeps every previously offered mode.
        for mode in [
            Mode::TextVideo,
            Mode::FirstLast,
            Mode::Reference,
            Mode::Image,
            Mode::ViggleSwap,
            Mode::SeedVR2,
        ] {
            assert!(ModelFamily::H3.supports_mode(mode));
        }
        assert!(ModelFamily::H3.supports_fast(Mode::TextVideo));
        assert!(ModelFamily::H3.supports_lora(Mode::TextVideo, false));
    }

    #[test]
    fn h3_family_wrappers_match_the_existing_mode_rules() {
        // A regression test for the wrapper predicates: for H3 every
        // family-level gate must equal the original Mode capability.
        for mode in [
            Mode::TextVideo,
            Mode::FirstLast,
            Mode::Reference,
            Mode::Image,
            Mode::Replace,
            Mode::ViggleSwap,
            Mode::Repaint,
            Mode::LongClip,
            Mode::SeedVR2,
            Mode::RelayVSR,
            Mode::RefModBake,
            Mode::RefModVideo,
        ] {
            assert!(ModelFamily::H3.supports_mode(mode));
            assert_eq!(ModelFamily::H3.supports_fast(mode), mode.supports_fast());
            assert_eq!(
                ModelFamily::H3.supports_lora(mode, false),
                mode.supports_lora(false)
            );
            assert_eq!(
                ModelFamily::H3.supports_lora(mode, true),
                mode.supports_lora(true)
            );
            assert_eq!(
                ModelFamily::H3.supports_post_upscale(mode),
                mode.supports_post_upscale()
            );
            assert_eq!(
                ModelFamily::H3.supports_timeline(mode),
                mode.supports_timeline()
            );
            assert_eq!(
                ModelFamily::H3.supports_duration(mode),
                mode.supports_duration()
            );
            assert_eq!(
                ModelFamily::H3.supports_endpoints(mode),
                mode.supports_endpoints()
            );
        }
    }

    #[test]
    fn resolution_limits_are_per_family_and_clamp_stays_valid() {
        use super::ModelFamily;
        assert!(ModelFamily::Wan22.allows_resolution(1280, 704));
        assert!(ModelFamily::Wan22.allows_resolution(704, 1280));
        assert!(!ModelFamily::Wan22.allows_resolution(1280, 736));
        assert!(!ModelFamily::Wan22.allows_resolution(1408, 480));
        assert!(ModelFamily::HunyuanVideo15.allows_resolution(864, 480));
        assert!(ModelFamily::HunyuanVideo15.allows_resolution(480, 864));
        assert!(!ModelFamily::HunyuanVideo15.allows_resolution(1280, 720));
        assert!(ModelFamily::H3.allows_resolution(3840, 2176));
        assert!(ModelFamily::LtxVideo.allows_resolution(3840, 2176));

        let clamped = ModelFamily::Wan22.clamp_resolution(1280, 736);
        assert!(ModelFamily::Wan22.allows_resolution(clamped.0, clamped.1));
        assert_eq!(clamped, (1248, 704));
        assert!(ModelFamily::Wan22.supports_endpoints(Mode::FirstLast));
        assert!(!ModelFamily::Wan22.supports_last_frame(Mode::FirstLast));
        assert!(ModelFamily::H3.supports_last_frame(Mode::FirstLast));
        assert!(ModelFamily::LtxVideo.supports_last_frame(Mode::FirstLast));
        assert!(!ModelFamily::LtxVideo.supports_last_frame(Mode::TextVideo));

        let clamped = ModelFamily::HunyuanVideo15.clamp_resolution(1280, 720);
        assert!(ModelFamily::HunyuanVideo15.allows_resolution(clamped.0, clamped.1));
        let clamped = ModelFamily::Wan22.clamp_resolution(1280, 720);
        assert!(ModelFamily::Wan22.allows_resolution(clamped.0, clamped.1));
    }
}
