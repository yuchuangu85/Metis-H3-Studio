//! Crop the union of active pixels across the shot, with context margins, without
//! keeping a video's worth of masks in RAM. Coordinates are on the normalized canvas.
use crate::{advanced::*, backend::Request};
use std::{
    fs::File,
    io::{BufReader, Read},
    path::Path,
};

#[derive(Debug, PartialEq)]
pub struct Region {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
    pub render_w: u32,
    pub render_h: u32,
}
pub fn region(raw: &Path, w: u32, h: u32) -> Result<Region, String> {
    let file = File::open(raw).map_err(|e| e.to_string())?;
    let n = file.metadata().map_err(|e| e.to_string())?.len();
    let plane = u64::from(w) * u64::from(h);
    if plane == 0 || n == 0 || !n.is_multiple_of(plane) {
        return Err(tr!("facefix.01").into());
    }
    let mut reader = BufReader::new(file);
    let mut row = vec![0; w as usize];
    let (mut left, mut top, mut right, mut bottom) = (w, h, 0, 0);
    for _ in 0..n / plane {
        for y in 0..h {
            reader.read_exact(&mut row).map_err(|e| e.to_string())?;
            if let Some(l) = row.iter().position(|&p| p >= 6) {
                left = left.min(l as u32);
                right = right.max(row.iter().rposition(|&p| p >= 6).unwrap() as u32 + 1);
                top = top.min(y);
                bottom = bottom.max(y + 1);
            }
        }
    }
    if right <= left {
        return Err(tr!("facefix.02").into());
    }
    let bw = right - left;
    let bh = bottom - top;
    let mut cw = (bw + 2 * bw.div_ceil(2)).min(w);
    let mut ch = (bh + 2 * bh.div_ceil(2)).min(h);
    cw = cw.max(ch.div_ceil(4)).min(w);
    ch = ch.max(cw.div_ceil(4)).min(h);
    let min_side = 64.min(w.min(h));
    cw = (cw.div_ceil(32) * 32).clamp(min_side, w);
    ch = (ch.div_ceil(32) * 32).clamp(min_side, h);
    let x = ((left + right) / 2).saturating_sub(cw / 2).min(w - cw) & !1;
    let y = ((top + bottom) / 2).saturating_sub(ch / 2).min(h - ch) & !1;
    let zoom = (0.26 * 1024. * 1024. / (f64::from(cw) * f64::from(ch)))
        .sqrt()
        .max(1.);
    let side = |n: u32| ((f64::from(n) * zoom / 32.).round_ties_even() as u32).max(1) * 32;
    Ok(Region {
        x,
        y,
        w: cw,
        h: ch,
        render_w: side(cw),
        render_h: side(ch),
    })
}
impl Region {
    pub fn prepare(
        &self,
        r: &Request,
        src: &Path,
        raw: &Path,
        clip: &Path,
        weight: &Path,
    ) -> Result<(), String> {
        let filter = format!(
            "crop={}:{}:{}:{},scale={}:{}:flags=bicubic,setsar=1",
            self.w, self.h, self.x, self.y, self.render_w, self.render_h
        );
        let mut c = ffmpeg()?;
        video_input(&mut c, src);
        c.args([
            "-an",
            "-vf",
            &filter,
            "-c:v",
            "h264_videotoolbox",
            "-b:v",
            "12M",
        ])
        .arg(clip);
        execute(&mut c, tr!("facefix.03"))?;
        let mut c = ffmpeg()?;
        c.args([
            "-f",
            "rawvideo",
            "-pixel_format",
            "gray",
            "-video_size",
            &format!("{}x{}", r.width, r.height),
            "-framerate",
            "24",
            "-i",
        ])
        .arg(raw)
        .args(["-vf", &filter, "-f", "rawvideo", "-pix_fmt", "gray"])
        .arg(weight);
        execute(&mut c, tr!("facefix.04"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn crop_uses_motion_union_and_rejects_empty_mask() {
        let file = std::env::temp_dir().join(format!("metis-crop-{}.gray", std::process::id()));
        let mut bytes = vec![0; 320 * 192 * 2];
        std::fs::write(&file, &bytes).unwrap();
        assert!(region(&file, 320, 192).is_err());
        bytes[21 * 320 + 13] = 255;
        bytes[(192 + 47) * 320 + 65] = 255;
        std::fs::write(&file, bytes).unwrap();
        let r = region(&file, 320, 192).unwrap();
        assert!(r.x <= 13 && r.x + r.w > 65 && r.y <= 21 && r.y + r.h > 47);
        assert!(r.w < 320 && r.h < 192 && r.render_w > r.w && r.render_h > r.h);
        assert_eq!((r.render_w % 32, r.render_h % 32), (0, 0));
        std::fs::remove_file(file).unwrap();
    }
}
