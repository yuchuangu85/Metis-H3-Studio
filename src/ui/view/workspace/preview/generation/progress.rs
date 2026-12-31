#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum GenerationStage {
    Loading,
    Encoding,
    Denoising,
    Decoding,
    Packaging,
}

impl GenerationStage {
    pub(super) const ALL: [Self; 5] = [
        Self::Loading,
        Self::Encoding,
        Self::Denoising,
        Self::Decoding,
        Self::Packaging,
    ];

    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Loading => tr!("reactor.stage_load"),
            Self::Encoding => tr!("reactor.stage_encode"),
            Self::Denoising => tr!("reactor.stage_denoise"),
            Self::Decoding => tr!("reactor.stage_decode"),
            Self::Packaging => tr!("reactor.stage_package"),
        }
    }
}

pub(super) struct GenerationProgress<'a> {
    pub(super) stage: GenerationStage,
    step: Option<(u32, u32)>,
    pub(super) tokens: Option<u32>,
    detail: &'a str,
    requested_steps: u32,
}

impl<'a> GenerationProgress<'a> {
    pub(super) fn parse(message: &'a str, requested_steps: u32) -> Self {
        let mut progress = Self {
            stage: GenerationStage::Loading,
            step: None,
            tokens: None,
            detail: "",
            requested_steps: requested_steps.max(1),
        };
        // Keep the latest valid counters, but the furthest stage reached in the log.
        for line in message.lines().rev() {
            let trimmed = line.trim();
            if progress.detail.is_empty() {
                progress.detail = trimmed;
            }
            if progress.tokens.is_none() {
                progress.tokens = prompt_token_count(line);
            }
            if progress.step.is_none() {
                progress.step = generation_step(trimmed);
            }
            let stage = if line.contains("wrote ") {
                GenerationStage::Packaging
            } else if line.contains("decoded") || line.contains("frames from a worker") {
                GenerationStage::Decoding
            } else if progress.step.is_some() {
                GenerationStage::Denoising
            } else if line.contains("encoded") {
                GenerationStage::Encoding
            } else {
                GenerationStage::Loading
            };
            progress.stage = progress.stage.max(stage);
        }
        progress
    }

    pub(super) fn steps(&self) -> (u32, u32) {
        self.step.unwrap_or((0, self.requested_steps))
    }

    pub(super) fn step_text(&self) -> String {
        self.step
            .map(|(done, total)| format!("{done:02} / {total:02}"))
            .unwrap_or_else(|| format!("— / {:02}", self.requested_steps))
    }

    pub(super) fn ratio(&self) -> f32 {
        let (done, total) = self.steps();
        (done as f32 / total.max(1) as f32).clamp(0., 1.)
    }

    pub(super) fn detail(&self, limit: usize) -> String {
        self.detail.chars().take(limit).collect()
    }
}

fn generation_step(line: &str) -> Option<(u32, u32)> {
    let rest = line.strip_prefix("step ")?;
    let (done, total) = rest.split_whitespace().next()?.split_once('/')?;
    Some((done.parse().ok()?, total.parse().ok()?))
}

fn prompt_token_count(line: &str) -> Option<u32> {
    let (before, _) = line.split_once("prompt tokens")?;
    before.rsplit_once("encoded ")?.1.trim().parse().ok()
}

#[cfg(test)]
mod reactor_tests {
    use super::*;

    fn generation_stage(message: &str) -> GenerationStage {
        GenerationProgress::parse(message, 20).stage
    }

    #[test]
    fn parses_the_live_denoise_step_and_stage() {
        assert_eq!(generation_step(""), None);
        assert_eq!(
            generation_step("step 7/20 at sigma 0.5000 in 1.2 s"),
            Some((7, 20))
        );
        assert_eq!(
            generation_stage(
                "encoded 449 prompt tokens with 0 pictures, 0 clips and 0 sounds in 8.2 s"
            ),
            GenerationStage::Encoding
        );
        assert_eq!(
            generation_stage("step 7/20 at sigma 0.5000 in 1.2 s"),
            GenerationStage::Denoising
        );
        assert_eq!(
            generation_stage("decoded and submitted the video with video_vae.safetensors in 8.1 s"),
            GenerationStage::Decoding
        );
        assert_eq!(
            generation_stage("wrote /tmp/out.mp4 in 0.2 s"),
            GenerationStage::Packaging
        );
        assert_eq!(generation_stage(""), GenerationStage::Loading);
    }

    #[test]
    fn reads_the_encoded_prompt_token_count() {
        assert_eq!(
            prompt_token_count(
                "encoded 449 prompt tokens with 0 pictures, 0 clips and 0 sounds in 8.2 s"
            ),
            Some(449)
        );
        assert_eq!(
            prompt_token_count("encoded 2 pictures with image-vae.safetensors in 0.6 s"),
            None
        );
    }

    #[test]
    fn progress_uses_latest_valid_counters_and_highest_stage() {
        let progress = GenerationProgress::parse(
            concat!(
                "wrote out\nencoded 1 prompt tokens\nstep 3/18\ndecoded\n",
                "encoded 41 prompt tokens\n  step 5/18 sigma 1\nstep x/18\n",
                "encoded ? prompt tokens\n  结束 ✅  \n \n"
            ),
            20,
        );
        assert_eq!(progress.stage, GenerationStage::Packaging);
        assert_eq!(progress.tokens, Some(41));
        assert_eq!(progress.steps(), (5, 18));
        assert_eq!(progress.step_text(), "05 / 18");
        assert_eq!(progress.detail(3), "结束 ");
        assert_eq!(progress.detail(140), "结束 ✅");
    }

    #[test]
    fn progress_handles_malformed_steps_and_zero_totals() {
        let missing = GenerationProgress::parse("encoded 8 prompt tokens\nstep 1/x", 0);
        assert_eq!(missing.stage, GenerationStage::Encoding);
        assert_eq!(missing.step_text(), "— / 01");
        assert_eq!(missing.ratio(), 0.);
        let decoded = GenerationProgress::parse("step 2/0\nframes from a worker", 20);
        assert_eq!(decoded.stage, GenerationStage::Decoding);
        assert_eq!(decoded.ratio(), 1.);
        assert_eq!(GenerationProgress::parse("step 3/12", 20).ratio(), 0.25);
    }
}
