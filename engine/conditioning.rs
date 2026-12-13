//! Local sampler constraints. A locked region has two distinct uses: a near-clean DiT
//! input and a clean denoised prediction. Never accumulate the mask into the noise stream.
use mmh3_core::{
    generation::GenerationShape,
    safetensors::{SafeTensors, write_f32},
    tensor::Tensor,
};
use std::{
    collections::HashMap,
    error::Error,
    fs::File,
    io::{BufReader, Read},
    path::Path,
};
type Result<T> = std::result::Result<T, Box<dyn Error>>;
type Options<'a> = HashMap<&'a str, &'a str>;

pub fn canvas(path: &Path, shape: &GenerationShape) -> Result<Tensor> {
    let mut file = mmh3_input::mp4::Mp4File::open(path)?;
    if file.track().samples.len() != shape.frames {
        return Err("canvas frame count mismatch".into());
    }
    let x = mmh3_input_videotoolbox::decode_frames(&mut file, shape.frames)?;
    if x.shape != [shape.frames, shape.height, shape.width, 3] {
        return Err("canvas shape mismatch".into());
    }
    Ok(x)
}
fn mask_grid(path: &Path, s: &GenerationShape) -> Result<Vec<f32>> {
    let f = File::open(path)?;
    let pixels = s.width * s.height;
    let still = f.metadata()?.len() == pixels as u64;
    if !still && f.metadata()?.len() != (pixels * s.frames) as u64 {
        return Err("mask must cover every output pixel and frame".into());
    }
    let mut file = BufReader::new(f);
    let mut row = vec![0u8; s.width];
    let hw = pixels / 256;
    let mut grid = vec![0u8; s.latent_frames * hw];
    for t in 0..if still { 1 } else { s.frames } {
        let block = t % 17;
        let tau = t / 17 * 5 + block.div_ceil(4);
        for y in 0..s.height {
            file.read_exact(&mut row)?;
            let start = tau * hw + y / 16 * (s.width / 16);
            for (i, patch) in row.chunks_exact(16).enumerate() {
                grid[start + i] = grid[start + i].max(*patch.iter().max().unwrap())
            }
        }
    }
    if still {
        for t in 1..s.latent_frames {
            grid.copy_within(0..hw, t * hw);
        }
    }
    Ok(grid.into_iter().map(|p| p as f32 / 255.).collect())
}

// Each lane holds a temporal prefix (or the full plane for a spatial mask).
pub struct Lock {
    clean: Tensor,
    edit: Vec<f32>,
    lanes: usize,
    soft: bool,
}
impl Lock {
    fn new(clean: Tensor, edit: Vec<f32>, lanes: usize) -> Result<Self> {
        if clean.data.len() != edit.len() * lanes
            || edit.is_empty()
            || !clean.data.iter().all(|x| x.is_finite())
        {
            return Err("invalid conditioning latent".into());
        }
        let soft = edit.iter().any(|m| *m > 0.001 && *m < 0.999);
        Ok(Self {
            clean,
            edit,
            lanes,
            soft,
        })
    }
    fn visit(&self, target: &mut [f32], mut op: impl FnMut(usize, &mut f32, f32, f32)) {
        let stride = target.len() / self.lanes;
        for (lane, (out, clean)) in target
            .chunks_exact_mut(stride)
            .zip(self.clean.data.chunks_exact(self.edit.len()))
            .enumerate()
        {
            for (i, ((&m, &z), v)) in self.edit.iter().zip(clean).zip(out).enumerate() {
                op(lane * stride + i, v, z, m)
            }
        }
    }
    fn weight(&self, m: f32, threshold: Option<f32>) -> f32 {
        if self.soft
            && let Some(t) = threshold
        {
            if m > 1e-6 && m > t { 1. } else { 0. }
        } else {
            m
        }
    }
    pub fn input(&self, out: &mut Tensor, noise: &[f32], aug: f32, threshold: Option<f32>) {
        self.visit(&mut out.data, |i, x, z, m| {
            let m = self.weight(m, threshold);
            *x = m * *x + (1. - m) * (aug * z + (1. - aug) * noise[i])
        })
    }
    pub fn velocity(&self, v: &mut [f32], x: &[f32], sigma: f32, threshold: Option<f32>) {
        self.visit(v, |i, slope, z, m| {
            let m = self.weight(m, threshold);
            *slope = m * *slope + (1. - m) * (x[i] - z) / sigma
        })
    }
}
#[derive(Default)]
pub struct Locks {
    pub video: Option<Lock>,
    pub audio: Option<Lock>,
}
impl Locks {
    pub fn rows(&self, s: &GenerationShape, threshold: f32) -> (Vec<bool>, Vec<bool>) {
        let (h, w) = (s.height / 16, s.width / 16);
        let mut v = vec![false; s.latent_frames * h * w / 4];
        if let Some(l) = &self.video {
            for (t, plane) in l.edit.chunks_exact(h * w).enumerate() {
                for y in (0..h).step_by(2) {
                    for x in (0..w).step_by(2) {
                        let i = y * w + x;
                        let peak = plane[i]
                            .max(plane[i + 1])
                            .max(plane[i + w])
                            .max(plane[i + w + 1]);
                        v[(t * h / 2 + y / 2) * (w / 2) + x / 2] =
                            l.weight(peak, Some(threshold)) <= 1e-6;
                    }
                }
            }
        }
        let mut a = vec![false; s.audio_frames * 2];
        if let Some(l) = &self.audio {
            for side in a.chunks_mut(s.audio_frames) {
                for (dst, &m) in side.iter_mut().zip(&l.edit) {
                    *dst = m <= 1e-6;
                }
            }
        }
        (v, a)
    }
}
fn carry_shape(s: &GenerationShape, count: &str) -> Result<GenerationShape> {
    let n = count.parse::<usize>()?;
    if n < 5 || n >= s.frames || !(n - 5).is_multiple_of(17) {
        return Err("invalid carry frame count".into());
    }
    Ok(GenerationShape::new(s.width, s.height, n)?)
}
fn tail(z: &Tensor, shape: Vec<usize>, lanes: usize) -> Tensor {
    let n = shape.iter().product::<usize>() / lanes;
    let data = z
        .data
        .chunks_exact(z.data.len() / lanes)
        .flat_map(|lane| lane[lane.len() - n..].iter().copied())
        .collect();
    Tensor::new(shape, data)
}
pub fn save_tail(opts: &Options, s: &GenerationShape, v: &Tensor, a: &Tensor) -> Result<()> {
    if let Some(path) = opts.get("metis-tail-out") {
        let c = carry_shape(s, opts.get("metis-overlap").ok_or("missing overlap")?)?;
        let v = tail(v, c.video_latent_shape(), 24);
        let a = tail(a, c.audio_latent_shape(), 64);
        write_f32(
            Path::new(path),
            &[("video", &v.shape, &v.data), ("audio", &a.shape, &a.data)],
            &[],
        )?;
    }
    Ok(())
}
pub fn prepare(opts: &Options, s: &GenerationShape) -> Result<Locks> {
    use mmh3_metal::video_encoder::{
        DEFAULT_TILE_OVERLAP_MIN, DEFAULT_TILE_SIZE, MetalVideoEncoder, Temporal,
    };
    let mut locks = Locks::default();
    if let Some(path) = opts.get("metis-tail-in") {
        let c = carry_shape(s, opts.get("metis-overlap").ok_or("missing overlap")?)?;
        let f = SafeTensors::open(Path::new(path))?;
        for (name, shape, lanes, dst) in [
            ("video", c.video_latent_shape(), 24, &mut locks.video),
            ("audio", c.audio_latent_shape(), 64, &mut locks.audio),
        ] {
            let t = f.get(name).ok_or("incomplete carry")?;
            if t.shape != shape {
                return Err("incompatible overlap latent grid".into());
            }
            let t = Tensor::load(&f, t)?;
            let n = t.data.len() / lanes;
            *dst = Some(Lock::new(t, vec![0.; n], lanes)?);
        }
    }
    if let Some(path) = opts.get("metis-canvas") {
        if locks.video.is_some() {
            return Err("cannot combine canvas and temporal carry".into());
        }
        let edit = mask_grid(
            Path::new(opts.get("metis-mask").ok_or("missing canvas mask")?),
            s,
        )?;
        let vae = crate::models::video_vae_path(opts)?;
        let enc = MetalVideoEncoder::load(
            &SafeTensors::open(Path::new(&vae))?,
            Temporal::Clip,
            DEFAULT_TILE_SIZE,
            DEFAULT_TILE_OVERLAP_MIN,
        )?;
        let z = enc.encode_clip(&canvas(Path::new(path), s)?)?.mean_latent();
        if z.shape != s.video_latent_shape() {
            return Err("encoded canvas shape mismatch".into());
        }
        locks.video = Some(Lock::new(z, edit, 24)?)
    }
    Ok(locks)
}
pub fn force_audio(z: &Tensor, frames: usize) -> Result<Lock> {
    let [32, 2, t] = z.shape[..] else {
        return Err("bad guide soundtrack latent".into());
    };
    if t < frames {
        return Err("short guide soundtrack latent".into());
    }
    let data = z
        .data
        .chunks_exact(t)
        .flat_map(|x| x[..frames].iter().copied())
        .collect();
    Lock::new(Tensor::new(vec![32, 2, frames], data), vec![0.; frames], 64)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pin_is_per_lane_and_reaches_clean_at_sigma_zero() {
        let t = Tensor::new(vec![2, 3], vec![1., 2., 3., 4., 5., 6.]);
        let z = tail(&t, vec![2, 1], 2);
        assert_eq!(z.data, [3., 6.]);
        let lock = Lock::new(z, vec![0.], 2).unwrap();
        let mut input = t.clone();
        lock.input(&mut input, &[0.; 6], 1., None);
        assert_eq!(input.data, [3., 2., 3., 6., 5., 6.]);
        let mut v = vec![0.; 6];
        lock.velocity(&mut v, &t.data, 0.5, None);
        assert_eq!(v, [-4., 0., 0., -4., 0., 0.]);
    }
    #[test]
    fn mask_tracks_17_frame_chunk_boundary() {
        let s = GenerationShape::new(32, 32, 22).unwrap();
        let tmp = tempfile::NamedTempFile::new().unwrap();
        let mut b = vec![0; 22 * 1024];
        b[17 * 1024 + 16] = 255;
        std::fs::write(tmp.path(), b).unwrap();
        let m = mask_grid(tmp.path(), &s).unwrap();
        assert_eq!(m.len(), 28);
        assert_eq!(m[5 * 4 + 1], 1.);
        assert_eq!(m.iter().sum::<f32>(), 1.);
    }
}

pub fn schedule(
    base: mmh3_core::dit::sampler::Schedule,
    d: f32,
    v: f32,
    a: f32,
) -> mmh3_core::dit::sampler::Schedule {
    use mmh3_core::dit::{sampler::Schedule, timestep::time_shift_sigma as shift};
    if d >= 1. {
        return base;
    }
    let steps = base
        .steps()
        .min(4)
        .max((base.steps() as f64 * f64::from(d) - 1e-6).ceil() as usize);
    let t = shift(d, v, 1.);
    let mut video: Vec<_> = (0..=steps)
        .map(|i| shift(t * (steps - i) as f32 / steps as f32, 1., v))
        .collect();
    video[0] = d;
    let audio = video.iter().map(|&s| shift(s, v, a)).collect();
    Schedule { video, audio }
}
impl Lock {
    pub fn initialize(&self, z: &mut Tensor, sigma: f32) -> Result<()> {
        if z.shape != self.clean.shape {
            return Err("canvas shape differs from denoise state".into());
        }
        for (n, &c) in z.data.iter_mut().zip(&self.clean.data) {
            *n = sigma * *n + (1. - sigma) * c;
        }
        Ok(())
    }
}
