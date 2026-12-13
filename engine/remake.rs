//! Local, single-guide, full-strength Viggle swap recipe with optional positional keyframes (not tracking).
use mmh3_core::{dit::sampler::Schedule, dit::timestep::time_shift_sigma, tokenizer::Tokenizer};
pub fn schedule(v: f32, a: f32, edit: bool) -> Schedule {
    let video = if edit {
        vec![1., 0.983607, 0.96, 0.923077, 0.857143, 0.705882, 0.]
    } else {
        vec![1., 0.990476, 0.965243, 0.923077, 0.8, 0.631579, 0.]
    };
    let audio = video.iter().map(|&x| time_shift_sigma(x, v, a)).collect();
    Schedule { video, audio }
}
pub fn prompt_ids(tok: &Tokenizer, frames: usize, images: usize, text: &str) -> Vec<u32> {
    let mut ids = tok.encode("<Video 1>: ");
    let samples = frames.div_ceil(12);
    for i in (0..samples).step_by(2) {
        ids.extend(tok.encode(&format!(
            "<{}.{} seconds>",
            i / 2,
            if i + 1 < samples { 2 } else { 0 }
        )));
    }
    for i in 1..=images {
        ids.extend(tok.encode(&format!("<Picture {i}>: ")))
    }
    ids.extend(tok.encode(text));
    ids
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn swap_contract() {
        let tok = Tokenizer::h3();
        let expected = [
            "<Video 1>: ",
            "<0.2 seconds>",
            "<1.0 seconds>",
            "<Picture 1>: ",
            "swap",
        ]
        .into_iter()
        .flat_map(|s| tok.encode(s))
        .collect::<Vec<_>>();
        assert_eq!(prompt_ids(&tok, 25, 1, "swap"), expected);
        assert_eq!(schedule(12., 3., false).steps(), 6);
    }
}

pub fn pins(csv: &str, count: usize, frames: usize) -> Result<Vec<Option<usize>>, String> {
    let mut used = std::collections::HashSet::new();
    let v = csv
        .split(',')
        .map(|s| match s.trim() {
            "none" => Ok(None),
            s => s
                .parse::<usize>()
                .ok()
                .filter(|&i| i < frames && used.insert(i))
                .map(Some)
                .ok_or_else(|| "invalid or duplicate pin".to_owned()),
        })
        .collect::<Result<Vec<_>, _>>()?;
    if used.is_empty() || v.len() != count {
        return Err("expected one pin per character sheet and at least one numeric pin".into());
    }
    Ok(v)
}

/// Align the source soundtrack to the target latent grid. Absent audio is silence.
pub fn guide_audio(
    path: &std::path::Path,
    audio_frames: usize,
) -> Result<mmh3_core::tensor::Tensor, Box<dyn std::error::Error>> {
    let samples = audio_frames * mmh3_core::audio::SAMPLES_PER_LATENT;
    let mut data = vec![0.; 2 * samples];
    if let Some(wave) = crate::audio::load_audio_if_any(path)? {
        let source = wave.shape[1];
        if source > 0 {
            let n = source.min(samples);
            for (dst, src) in data
                .chunks_exact_mut(samples)
                .zip(wave.data.chunks_exact(source))
            {
                dst[..n].copy_from_slice(&src[..n]);
            }
        }
    }
    Ok(mmh3_core::tensor::Tensor::new(vec![2, samples], data))
}
