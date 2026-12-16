//! Shared mode policy for the form, request validator and engine adapters.
use super::Mode;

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

#[cfg(test)]
mod tests {
    use super::Mode;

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
}
