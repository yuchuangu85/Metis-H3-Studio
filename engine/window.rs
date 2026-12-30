//! Joint temporal sampling: one noisy timeline, one velocity per token per diffusion step.
//! Only the currently evaluated window enters Metal attention. No intermediate movies.
use mmh3_core::{
    dit::{inputs::DitInputs, sparse::SparseAttention, timestep::Modality},
    generation::GenerationShape,
    tensor::Tensor,
};
use mmh3_metal::dit::{DitOutput, PreparedText};
use std::error::Error;
type Result<T> = std::result::Result<T, Box<dyn Error>>;

pub struct Plan {
    windows: Vec<Span>,
}
struct Span {
    pixel: usize,
    frames: usize,
    video: Slice,
    audio: Slice,
}
struct Slice {
    start: usize,
    weights: Vec<f32>,
}

fn blend(start: usize, n: usize, total: usize) -> Slice {
    let mid = (n + 1) as f32 / 2.;
    let weights = (0..n)
        .map(|j| {
            let left = if start == 0 { mid } else { (j + 1) as f32 };
            let right = if start + n == total {
                mid
            } else {
                (n - j) as f32
            };
            left.min(right).min(mid) / mid
        })
        .collect();
    Slice { start, weights }
}
impl Plan {
    pub fn new(s: &GenerationShape, w: usize, k: usize) -> Result<Self> {
        let grid = |x: usize| x >= 5 && (x - 5).is_multiple_of(17);
        if !grid(w)
            || !grid(k)
            || w > 1025
            || k >= w
            || w >= s.frames
            || (s.frames - w).div_ceil(w - k) >= 16
        {
            return Err("unsupported context window geometry".into());
        }
        let size = GenerationShape::new(s.width, s.height, w)?;
        let mut windows = vec![];
        let mut p = 0;
        loop {
            let end = p + w == s.frames;
            let v = p / 17 * 5;
            let a = if end {
                s.audio_frames - size.audio_frames
            } else {
                (p as f64 * 40. / 24.).round_ties_even() as usize
            };
            windows.push(Span {
                pixel: p,
                frames: w,
                video: blend(v, size.latent_frames, s.latent_frames),
                audio: blend(a, size.audio_frames, s.audio_frames),
            });
            if end {
                break;
            }
            p = (p + w - k).min(s.frames - w);
        }
        Ok(Self { windows })
    }

    pub fn forward(
        &self,
        model: &PreparedText<'_>,
        i: &DitInputs,
        sparse: Option<&SparseAttention>,
    ) -> Result<DitOutput> {
        self.forward_with_contexts(std::slice::from_ref(model), i, sparse, &[])
    }

    pub fn len(&self) -> usize {
        self.windows.len()
    }

    /// Evaluate all windows on one shared noisy timeline. When `window_contexts`
    /// is empty, every window reuses `i.context`; otherwise its length must match
    /// the number of windows so each window can condition on its own prompt beat.
    pub fn forward_with_contexts(
        &self,
        models: &[PreparedText<'_>],
        i: &DitInputs,
        sparse: Option<&SparseAttention>,
        window_contexts: &[(&Tensor, &[Modality])],
    ) -> Result<DitOutput> {
        if models.is_empty() {
            return Err("no prepared text for window plan".into());
        }
        if !window_contexts.is_empty()
            && (window_contexts.len() != self.windows.len()
                || models.len() != window_contexts.len())
        {
            return Err("window context count does not match plan".into());
        }
        let mut v = Accum::new(&i.video, 1);
        let mut a = Accum::new(&i.audio, 2);
        for (idx, w) in self.windows.iter().enumerate() {
            let (model, context, context_modalities) = if let Some((ctx, mods)) = window_contexts.get(idx) {
                (&models[idx], (*ctx).clone(), (*mods).to_vec())
            } else {
                (&models[0], i.context.clone(), i.context_modalities.clone())
            };
            let local = DitInputs {
                video: v.extract(&i.video, &w.video),
                audio: a.extract(&i.audio, &w.audio),
                context,
                context_modalities,
                references: i.references.clone(),
                keyframes: i
                    .keyframes
                    .iter()
                    .filter(|kf| (w.pixel..w.pixel + w.frames).contains(&kf.frame_index))
                    .cloned()
                    .map(|mut kf| {
                        kf.frame_index -= w.pixel;
                        kf
                    })
                    .collect(),
                sigma: i.sigma,
                shift_video: i.shift_video,
                shift_audio: i.shift_audio,
            };
            let out = model.forward(&local, &[], sparse)?;
            v.add(&w.video, &out.video)?;
            a.add(&w.audio, &out.audio)?;
        }
        Ok(DitOutput {
            video: v.finish()?,
            audio: a.finish()?,
            text_states: vec![],
            blocks: vec![],
            routed_fraction: None,
        })
    }
}
struct Accum {
    axis: usize,
    t: usize,
    plane: usize,
    weights: Vec<f32>,
    data: Vec<f32>,
}
impl Accum {
    fn new(z: &Tensor, axis: usize) -> Self {
        let t = z.shape[axis];
        Self {
            axis,
            t,
            plane: z.shape[axis + 1..].iter().product(),
            weights: vec![0.; t],
            data: vec![0.; z.data.len()],
        }
    }
    fn extract(&self, z: &Tensor, s: &Slice) -> Tensor {
        let mut shape = z.shape.clone();
        shape[self.axis] = s.weights.len();
        let data = z
            .data
            .chunks_exact(self.t * self.plane)
            .flat_map(|lane| {
                lane[s.start * self.plane..(s.start + s.weights.len()) * self.plane]
                    .iter()
                    .copied()
            })
            .collect();
        Tensor::new(shape, data)
    }
    fn add(&mut self, s: &Slice, src: &[f32]) -> Result<()> {
        let n = s.weights.len();
        if src.len() != self.data.len() / self.t * n {
            return Err("window velocity shape mismatch".into());
        }
        for (j, &f) in s.weights.iter().enumerate() {
            self.weights[s.start + j] += f;
        }
        for (dst, local) in self
            .data
            .chunks_exact_mut(self.t * self.plane)
            .zip(src.chunks_exact(n * self.plane))
        {
            for (j, &f) in s.weights.iter().enumerate() {
                let k = (s.start + j) * self.plane;
                for (d, &x) in dst[k..k + self.plane]
                    .iter_mut()
                    .zip(&local[j * self.plane..])
                {
                    *d += x * f;
                }
            }
        }
        Ok(())
    }
    fn finish(mut self) -> Result<Vec<f32>> {
        if self.weights.iter().any(|&f| f <= 0.) {
            return Err("uncovered temporal token".into());
        }
        for lane in self.data.chunks_exact_mut(self.t * self.plane) {
            for (frame, &w) in lane.chunks_exact_mut(self.plane).zip(&self.weights) {
                for x in frame {
                    *x /= w;
                }
            }
        }
        Ok(self.data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unity_gain_on_all_audio_and_video_lanes_including_last_shifted_window() {
        let s = GenerationShape::new(64, 64, 90).unwrap();
        let p = Plan::new(&s, 39, 5).unwrap();
        for (shape, axis, video) in [
            (s.video_latent_shape(), 1, true),
            (s.audio_latent_shape(), 2, false),
        ] {
            let n = shape.iter().product::<usize>();
            let z = Tensor::new(shape, (0..n).map(|i| (i % 31) as f32).collect());
            let mut a = Accum::new(&z, axis);
            for w in &p.windows {
                let cut = if video { &w.video } else { &w.audio };
                let x = a.extract(&z, cut);
                a.add(cut, &x.data).unwrap();
            }
            let result = a.finish().unwrap();
            assert!(z.data.iter().zip(result).all(|(x, y)| (x - y).abs() < 1e-5));
        }
    }
}
