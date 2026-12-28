//! Weaken references by mixing with a pooled and bilinearly restored latent.
//! Reducing the raw latent amplitude instead changes its normalization and is not RefMod strength.
use mmh3_core::{json, tensor::Tensor};
use std::error::Error;
type Result<T> = std::result::Result<T, Box<dyn Error>>;
/// Piecewise-linear strength curve mapping normalized progress `t in [0, 1]`
/// (either step progress or frame progress) to a reference retention factor in `[0, 1]`.
#[derive(Clone, Debug, PartialEq)]
pub struct StrengthCurve {
    points: Vec<(f32, f32)>,
}

impl StrengthCurve {
    pub fn constant(value: f32) -> Self {
        Self {
            points: vec![(0.0, value.clamp(0.0, 1.0))],
        }
    }

    pub fn from_json(value: &json::Value) -> Result<Self> {
        let arr = value.as_array().ok_or("curve must be an array")?;
        if arr.is_empty() {
            return Err("curve must not be empty".into());
        }
        let mut points = Vec::with_capacity(arr.len());
        for item in arr {
            let pair = item.as_array().ok_or("curve point must be [t, strength]")?;
            if pair.len() != 2 {
                return Err("curve point must have length 2".into());
            }
            let t = pair[0].as_f64().ok_or("curve t must be a number")? as f32;
            let s = pair[1].as_f64().ok_or("curve strength must be a number")? as f32;
            if !(0.0..=1.0).contains(&t) || !(0.0..=1.0).contains(&s) {
                return Err("curve values must be in [0, 1]".into());
            }
            points.push((t, s));
        }
        points.sort_by(|a, b| a.0.total_cmp(&b.0));
        Ok(Self { points })
    }

    pub fn eval(&self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        if self.points.len() == 1 || t <= self.points[0].0 {
            return self.points[0].1;
        }
        for pair in self.points.windows(2) {
            let (t0, s0) = pair[0];
            let (t1, s1) = pair[1];
            if t <= t1 {
                let span = (t1 - t0).max(1e-6);
                let u = ((t - t0) / span).clamp(0.0, 1.0);
                return s0 + (s1 - s0) * u;
            }
        }
        self.points.last().unwrap().1
    }
}

/// Full RefMod retention configuration supporting both static retention and
/// optional step/frame curves so references do not over-lock motion.
#[derive(Clone, Debug, PartialEq)]
pub struct RefModConfig {
    pub retention: f32,
    pub step_curve: Option<StrengthCurve>,
    pub frame_curve: Option<StrengthCurve>,
}

impl RefModConfig {
    pub fn strength_at(&self, step_progress: f32, frame_progress: f32) -> f32 {
        let step = self
            .step_curve
            .as_ref()
            .map_or(1.0, |c| c.eval(step_progress));
        let frame = self
            .frame_curve
            .as_ref()
            .map_or(1.0, |c| c.eval(frame_progress));
        (self.retention * step * frame).clamp(0.0, 1.0)
    }
}

pub fn config(m: &json::Value) -> Result<RefModConfig> {
    let Some(value) = m.get("refmod_config") else {
        return Ok(RefModConfig {
            retention: 1.,
            step_curve: None,
            frame_curve: None,
        });
    };
    let parsed;
    let cfg = if let Some(text) = value.as_str() {
        parsed = json::parse(text)?;
        &parsed
    } else {
        value
    };
    let obj = cfg.as_object().ok_or("refmod_config must be an object")?;
    for (k, _) in obj {
        if !matches!(k.as_str(), "retention" | "step_curve" | "frame_curve") {
            return Err(format!("unsupported RefMod config key: {k}").into());
        }
    }
    let retention = match cfg.get("retention") {
        None => 1.,
        Some(v) => match v.as_str() {
            Some("fully_preserved") => 1.,
            Some("partially_preserved") => 0.7,
            Some("attribute_transfer") => 0.4,
            Some("weak_reference") => 0.15,
            _ => v.as_f64().ok_or("unknown retention preset")? as f32,
        },
    };
    if !(0.0..=1.).contains(&retention) {
        return Err("invalid retention".into());
    }
    let step_curve = cfg
        .get("step_curve")
        .map(StrengthCurve::from_json)
        .transpose()?;
    let frame_curve = cfg
        .get("frame_curve")
        .map(StrengthCurve::from_json)
        .transpose()?;
    Ok(RefModConfig {
        retention,
        step_curve,
        frame_curve,
    })
}

pub fn retention(m: &json::Value) -> Result<f32> {
    Ok(config(m)?.retention)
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
