//! Grayscale mask buffer with feathered capsule brush strokes and outpainting borders.
//! Black (0) preserves the original canvas; white (255) repaints; gray blends smoothly.
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MaskCanvas {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

impl MaskCanvas {
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            data: vec![0; width as usize * height as usize],
        }
    }

    #[cfg(test)]
    pub fn invert(&mut self) {
        for px in &mut self.data {
            *px = 255 - *px;
        }
    }

    /// Paint a smooth feathered circle brush in normalized `[0, 1]` coordinates.
    /// `radius` is relative to `min(width, height)`. `feather` in `0.0..=1.0`
    /// controls the soft falloff width from the edge inward.
    pub fn paint_dot(&mut self, nx: f32, ny: f32, radius: f32, value: u8, feather: f32) {
        self.paint_stroke(nx, ny, nx, ny, radius, value, feather);
    }

    /// Paint a continuous feathered capsule stroke between two normalized points.
    #[allow(clippy::too_many_arguments)]
    pub fn paint_stroke(
        &mut self,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        radius: f32,
        value: u8,
        feather: f32,
    ) {
        if self.width == 0 || self.height == 0 || radius <= 0.0 {
            return;
        }
        let wf = self.width as f32;
        let hf = self.height as f32;
        let r = (radius * wf.min(hf)).max(1.0);
        let feather = feather.clamp(0.0, 1.0);
        let inner = r * (1.0 - feather);
        let ax = x0.clamp(0.0, 1.0) * wf;
        let ay = y0.clamp(0.0, 1.0) * hf;
        let bx = x1.clamp(0.0, 1.0) * wf;
        let by = y1.clamp(0.0, 1.0) * hf;
        let abx = bx - ax;
        let aby = by - ay;
        let ab_len_sq = abx * abx + aby * aby;

        let min_x = (ax.min(bx) - r).floor().max(0.0) as u32;
        let max_x = (ax.max(bx) + r).ceil().min(wf - 1.0) as u32;
        let min_y = (ay.min(by) - r).floor().max(0.0) as u32;
        let max_y = (ay.max(by) + r).ceil().min(hf - 1.0) as u32;

        let w = self.width as usize;
        for y in min_y..=max_y {
            let py = y as f32 + 0.5;
            for x in min_x..=max_x {
                let px = x as f32 + 0.5;
                let t = if ab_len_sq > 1e-6 {
                    (((px - ax) * abx + (py - ay) * aby) / ab_len_sq).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let cx = ax + abx * t;
                let cy = ay + aby * t;
                let dist = ((px - cx) * (px - cx) + (py - cy) * (py - cy)).sqrt();
                if dist >= r {
                    continue;
                }
                let alpha = if feather <= 0.0 || dist <= inner {
                    1.0
                } else {
                    ((r - dist) / (r - inner)).clamp(0.0, 1.0)
                };
                let idx = y as usize * w + x as usize;
                let cur = self.data[idx] as f32;
                let target = value as f32;
                let blended = cur + (target - cur) * alpha;
                self.data[idx] = blended.round().clamp(0.0, 255.0) as u8;
            }
        }
    }

    /// Build a border repaint mask: black center preserves the original pixels,
    /// white outer border marks regions to regenerate, with a soft feathered seam.
    pub fn border_mask(width: u32, height: u32, border_fraction: f32, feather_px: f32) -> Self {
        let mut canvas = Self::new(width, height);
        let frac = border_fraction.clamp(0.02, 0.45);
        let left = width as f32 * frac;
        let right = width as f32 * (1.0 - frac);
        let top = height as f32 * frac;
        let bottom = height as f32 * (1.0 - frac);
        let feather = feather_px.max(1.0);
        let w = width as usize;
        for y in 0..height {
            let py = y as f32 + 0.5;
            for x in 0..width {
                let px = x as f32 + 0.5;
                let dist_in = (px - left).min(right - px).min(py - top).min(bottom - py);
                let val = if dist_in <= 0.0 {
                    255
                } else if dist_in >= feather {
                    0
                } else {
                    ((1.0 - dist_in / feather) * 255.0).round() as u8
                };
                canvas.data[y as usize * w + x as usize] = val;
            }
        }
        canvas
    }

    pub fn save_png(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        crate::media::write_gray_png(path, self.width, self.height, &self.data)
    }
}

fn image_or_video_input(c: &mut std::process::Command, path: &Path) {
    if crate::tools::is_image_path(path) {
        c.args([
            "-protocol_whitelist",
            "file",
            "-f",
            "image2",
            "-pattern_type",
            "none",
            "-i",
        ])
        .arg(path);
    } else {
        crate::tools::video_input(c, path);
    }
}

/// Render the first frame on the exact target canvas used by Repaint, so the
/// interactive mask editor and the painted mask share one normalized space.
pub fn prepare_background(source: &Path, width: u32, height: u32) -> Result<Vec<u8>, String> {
    // Match the editor bound, never the resolution of the source or final render.
    if !(1..=4096).contains(&width) || !(1..=4096).contains(&height) {
        return Err(tr!("mask.invalid_canvas").into());
    }
    let mut c = crate::tools::ffmpeg()?;
    image_or_video_input(&mut c, source);
    c.arg("-vf")
        .arg(super::geometry_filter(width, height, false));
    // P7 PAM carries straight RGBA through the same in-memory PNM decoder as PGM.
    c.args([
        "-frames:v",
        "1",
        "-f",
        "image2pipe",
        "-c:v",
        "pam",
        "-pix_fmt",
        "rgba",
    ]);
    let limit = width as usize * height as usize * 4 + 128; // pixels + PAM header
    crate::tools::read_frame(&mut c, "mask background", limit)
}

fn grayscale_command(
    path: &Path,
    width: u32,
    height: u32,
    outpaint: bool,
    frames: u32,
) -> Result<std::process::Command, String> {
    let mut c = crate::tools::ffmpeg()?;
    image_or_video_input(&mut c, path);
    let geometry = super::geometry_filter(width, height, outpaint);
    c.arg("-vf")
        .arg(format!("fps=24,{geometry},format=gray"))
        .args([
            "-frames:v",
            &frames.to_string(),
            "-f",
            "rawvideo",
            "-pix_fmt",
            "gray",
        ]);
    Ok(c)
}

/// Prepare the full-resolution model weights: one plane for stills or one per frame.
pub(super) fn prepare(r: &crate::model::Request, raw: &Path, outpaint: bool) -> Result<(), String> {
    if r.advanced.mask.is_none() {
        let bytes = if outpaint {
            MaskCanvas::border_mask(r.width, r.height, 0.15, 16.0).data
        } else {
            vec![255u8; r.width as usize * r.height as usize]
        };
        return std::fs::write(raw, bytes).map_err(|e| e.to_string());
    }
    let path = crate::tools::mask(r)?;
    let frames = if crate::tools::is_image_path(path) {
        1
    } else {
        r.frames
    };
    let mut c = grayscale_command(path, r.width, r.height, outpaint, frames)?;
    c.arg(raw);
    crate::tools::execute(&mut c, tr!("repaint.04"))?;
    let expected = u64::from(r.width) * u64::from(r.height) * u64::from(frames);
    if raw.metadata().map_err(|e| e.to_string())?.len() != expected {
        return Err(tr!("repaint.05").into());
    }
    Ok(())
}

/// Read an existing image/video mask onto the target canvas geometry.
pub fn load_grayscale(path: &Path, width: u32, height: u32) -> Result<MaskCanvas, String> {
    let mut c = grayscale_command(path, width, height, false, 1)?;
    let data = crate::tools::read_frame(&mut c, "mask load", width as usize * height as usize)?;
    if data.len() != width as usize * height as usize {
        return Err(tr!("mask.invalid_canvas").into());
    }
    Ok(MaskCanvas {
        width,
        height,
        data,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn background_rejects_invalid_editor_dimensions_before_decoding() {
        for (width, height) in [
            (0, 32),
            (32, 0),
            (4097, 32),
            (32, 4097),
            (u32::MAX, u32::MAX),
        ] {
            let err = prepare_background(Path::new("unused.png"), width, height).unwrap_err();
            assert_eq!(err, tr!("mask.invalid_canvas"));
        }
    }

    #[test]
    fn render_masks_keep_still_geometry_and_require_all_video_frames() {
        use crate::model::Request;
        let dir = std::env::temp_dir().join(format!(
            "metis-render-mask-{}-{}",
            std::process::id(),
            chrono::Utc::now().format("%s-%9f")
        ));
        std::fs::create_dir(&dir).unwrap();
        let mut request = Request {
            width: 64,
            height: 32,
            frames: 10,
            ..Default::default()
        };
        let raw = dir.join("mask.gray");
        prepare(&request, &raw, false).unwrap();
        assert_eq!(std::fs::read(&raw).unwrap(), vec![255; 64 * 32]);
        prepare(&request, &raw, true).unwrap();
        let border = std::fs::read(raw).unwrap();
        assert_eq!(border[0], 255);
        // The 16 px feather reaches the center of this short canvas.
        assert!((1..255).contains(&border[16 * 64 + 32]));

        let still = dir.join("square.png");
        let mut square = MaskCanvas::new(32, 32);
        square.data.fill(255);
        square.save_png(&still).unwrap();
        request.advanced.mask = Some(still);
        let padded = dir.join("padded.gray");
        prepare(&request, &padded, true).unwrap();
        let data = std::fs::read(padded).unwrap();
        assert_eq!(data.len(), 64 * 32);
        assert_eq!([data[15], data[16], data[47], data[48]], [0, 255, 255, 0]);

        request.advanced.mask =
            Some(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/av64.mp4"));
        let video = dir.join("video.gray");
        prepare(&request, &video, false).unwrap();
        assert_eq!(video.metadata().unwrap().len(), 64 * 32 * 10);
        request.frames += 1;
        let err = prepare(&request, &dir.join("short.gray"), false).unwrap_err();
        std::fs::remove_dir_all(dir).unwrap();
        assert_eq!(err, tr!("repaint.05"));
    }

    #[test]
    fn saved_brush_mask_reopens_with_the_original_grayscale_plane() {
        if crate::tools::local_tool("ffmpeg").is_err() {
            return;
        }
        let path = std::env::temp_dir().join(format!(
            "metis-brush-roundtrip-{}-{}.png",
            std::process::id(),
            chrono::Utc::now().format("%s-%9f")
        ));
        let mut original = MaskCanvas::new(64, 32);
        original.paint_stroke(0.25, 0.5, 0.75, 0.5, 0.2, 255, 0.5);
        original.save_png(&path).unwrap();
        let restored = load_grayscale(&path, 64, 32);
        std::fs::remove_file(path).unwrap();
        assert_eq!(restored.unwrap().data, original.data);
    }

    #[test]
    fn feathered_stroke_paints_and_erases_smoothly() {
        let mut mask = MaskCanvas::new(64, 64);
        assert_eq!(mask.data.iter().map(|&p| u32::from(p)).sum::<u32>(), 0);
        mask.paint_stroke(0.25, 0.5, 0.75, 0.5, 0.2, 255, 0.5);
        assert_eq!(mask.data[32 * 64 + 32], 255);
        assert_eq!(mask.data[0], 0);
        // Edge should have intermediate gray from feathering.
        let has_gray = mask.data.iter().any(|&p| p > 0 && p < 255);
        assert!(has_gray);

        mask.paint_dot(0.5, 0.5, 0.15, 0, 0.0);
        assert_eq!(mask.data[32 * 64 + 32], 0);

        mask.invert();
        assert_eq!(mask.data[0], 255);
        assert_eq!(mask.data[32 * 64 + 32], 255);
    }

    #[test]
    fn border_mask_keeps_center_and_paints_edges() {
        let mask = MaskCanvas::border_mask(100, 100, 0.2, 8.0);
        assert_eq!(mask.data[0], 255);
        assert_eq!(mask.data[99 * 100 + 99], 255);
        assert_eq!(mask.data[50 * 100 + 50], 0);
        let seam = mask.data[50 * 100 + 23];
        assert!(
            seam > 0 && seam < 255,
            "expected feathered seam, got {seam}"
        );
    }
}
