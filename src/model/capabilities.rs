//! Shared mode policy for the form, request validator and engine adapters.
use super::{Mode, ModelFamily};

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

    pub fn default_steps(self) -> u32 {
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

/// Family-level capability gates. Every UI control and validator asks these
/// rather than assuming the MiniMax-H3 rule set when the selected model is
/// LTX-Video. H3 keeps all of its existing modes and workflows.
impl ModelFamily {
    pub fn supports_mode(self, mode: Mode) -> bool {
        match self {
            Self::H3 => true,
            Self::LtxVideo => matches!(mode, Mode::TextVideo | Mode::FirstLast),
        }
    }

    /// H3's FastH3 recipe only patches its own mmh3 DiT.
    pub fn supports_fast(self, mode: Mode) -> bool {
        self == Self::H3 && mode.supports_fast()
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
        mode.supports_timeline()
    }

    /// Duration presets align to each family's native latent grid (17n+5 or 8n+1).
    pub fn supports_duration(self, mode: Mode) -> bool {
        mode.supports_duration()
    }

    pub fn supports_endpoints(self, mode: Mode) -> bool {
        match self {
            Self::H3 => mode.supports_endpoints(),
            Self::LtxVideo => mode == Mode::FirstLast,
        }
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
}
