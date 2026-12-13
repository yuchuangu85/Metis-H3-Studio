//! Weaken references by mixing with a pooled and bilinearly restored latent.
//! Reducing the raw latent amplitude instead changes its normalization and is not RefMod strength.
use mmh3_core::{json, tensor::Tensor};
use std::error::Error;
type Result<T> = std::result::Result<T, Box<dyn Error>>;
pub fn retention(m: &json::Value) -> Result<f32> {
    let Some(value) = m.get("refmod_config") else {
        return Ok(1.);
    };
    let parsed;
    let cfg = if let Some(text) = value.as_str() {
        parsed = json::parse(text)?;
        &parsed
    } else {
        value
    };
    if cfg
        .as_object()
        .is_none_or(|v| v.iter().any(|(k, _)| k != "retention"))
    {
        return Err(
            "unsupported RefMod config (frame and step curves require a curve-capable renderer)"
                .into(),
        );
    }
    let Some(v) = cfg.get("retention") else {
        return Ok(1.);
    };
    let n = match v.as_str() {
        Some("fully_preserved") => 1.,
        Some("partially_preserved") => 0.7,
        Some("attribute_transfer") => 0.4,
        Some("weak_reference") => 0.15,
        _ => v.as_f64().ok_or("unknown retention preset")? as f32,
    };
    if !(0.0..=1.).contains(&n) {
        return Err("invalid retention".into());
    }
    Ok(n)
}
fn point(index: usize, src: usize, dst: usize) -> (usize, usize, f32) {
    let u = ((index as f32 + 0.5) * src as f32 / dst as f32 - 0.5).clamp(0., (src - 1) as f32);
    let a = u.floor() as usize;
    (a, (a + 1).min(src - 1), u - a as f32)
}
pub fn weaken(z: &mut Tensor, strength: f32, audio: bool) {
    if strength >= 1. {
        return;
    }
    let w = *z.shape.last().unwrap();
    let h = if audio { 1 } else { z.shape[z.shape.len() - 2] };
    let (sw, sh) = ((w / 8).max(1), (h / 8).max(1));
    let mut pool = vec![0.; sw * sh];
    for frame in z.data.chunks_exact_mut(w * h) {
        for y in 0..sh {
            for x in 0..sw {
                let (l, r, t, b) = (
                    x * w / sw,
                    ((x + 1) * w).div_ceil(sw),
                    y * h / sh,
                    ((y + 1) * h).div_ceil(sh),
                );
                let mut sum = 0f64;
                for j in t..b {
                    sum += frame[j * w + l..j * w + r]
                        .iter()
                        .map(|&n| f64::from(n))
                        .sum::<f64>();
                }
                pool[y * sw + x] = (sum / ((r - l) * (b - t)) as f64) as f32;
            }
        }
        for y in 0..h {
            let (t, b, fy) = point(y, sh, h);
            for x in 0..w {
                let (l, r, fx) = point(x, sw, w);
                let smooth = (1. - fy) * ((1. - fx) * pool[t * sw + l] + fx * pool[t * sw + r])
                    + fy * ((1. - fx) * pool[b * sw + l] + fx * pool[b * sw + r]);
                frame[y * w + x] = strength * frame[y * w + x] + (1. - strength) * smooth;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn weaken_keeps_dc_and_separates_lanes() {
        let mut z = Tensor::new(vec![2, 2, 2], vec![0., 2., 2., 4., 10., 10., 10., 10.]);
        weaken(&mut z, 0.5, false);
        assert_eq!(z.data, [1., 2., 2., 3., 10., 10., 10., 10.]);
        let mut a = Tensor::new(vec![1, 2, 4], vec![0., 0., 0., 4., -1., -1., -1., -1.]);
        weaken(&mut a, 0.5, true);
        assert_eq!(a.data, [0.5, 0.5, 0.5, 2.5, -1., -1., -1., -1.])
    }
}
