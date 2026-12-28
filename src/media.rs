use std::{
    ffi::{CString, c_char, c_int},
    os::unix::ffi::OsStrExt,
    path::Path,
};
unsafe extern "C" {
    fn metis_check_media(
        path: *const c_char,
        image: c_int,
        require_audio: c_int,
        width: u32,
        height: u32,
        preview: *const c_char,
    ) -> c_int;
    fn metis_image_size(path: *const c_char, w: *mut u32, h: *mut u32) -> c_int;
    fn metis_play(path: *const c_char);
    fn metis_write_gray_png(path: *const c_char, w: u32, h: u32, bytes: *const u8) -> c_int;
    fn metis_detect_subject_mask(
        src_path: *const c_char,
        width: u32,
        height: u32,
        face_only: c_int,
        out_path: *const c_char,
    ) -> c_int;
}
fn path_arg(p: &Path) -> Result<CString, String> {
    CString::new(p.as_os_str().as_bytes()).map_err(|_| tr!("media.01").into())
}
pub fn validate(
    p: &Path,
    image: bool,
    require_audio: bool,
    width: u32,
    height: u32,
    preview: Option<&Path>,
) -> Result<(), String> {
    let path = path_arg(p)?;
    let preview = preview.map(path_arg).transpose()?;
    let rc = unsafe {
        metis_check_media(
            path.as_ptr(),
            i32::from(image),
            i32::from(require_audio),
            width,
            height,
            preview.as_ref().map_or(std::ptr::null(), |p| p.as_ptr()),
        )
    };
    match rc {
        0 => Ok(()),
        3 => Err(tr!("media.02").into()),
        5 => Err(tr!("media.03").into()),
        _ => Err(tr!("media.04", @rc = rc)),
    }
}
pub fn image_dimensions(p: &Path) -> Result<(u32, u32), String> {
    let p = path_arg(p)?;
    let (mut w, mut h) = (0, 0);
    if unsafe { metis_image_size(p.as_ptr(), &mut w, &mut h) } == 0 {
        Ok((w, h))
    } else {
        Err(tr!("media.05").into())
    }
}
// UI thread only.
pub fn play(p: &Path) -> Result<(), String> {
    if !p.is_file() {
        return Err(tr!("media.06").into());
    }
    let path = path_arg(p)?;
    unsafe { metis_play(path.as_ptr()) };
    Ok(())
}

/// Write an 8-bit grayscale mask image as PNG via macOS CoreGraphics/ImageIO.
pub fn write_gray_png(path: &Path, width: u32, height: u32, bytes: &[u8]) -> Result<(), String> {
    if width == 0 || height == 0 || bytes.len() != width as usize * height as usize {
        return Err(tr!("mask.invalid_canvas").into());
    }
    let path = path_arg(path)?;
    let rc = unsafe { metis_write_gray_png(path.as_ptr(), width, height, bytes.as_ptr()) };
    if rc == 0 {
        Ok(())
    } else {
        Err(tr!("mask.write_error", @rc = rc))
    }
}

/// Run Apple Vision face/human detection on a still image or video and write
/// a padded grayscale mask PNG. Returns `Ok(true)` if a subject was detected,
/// `Ok(false)` if no face/human was found.
pub fn detect_subject_mask(
    source: &Path,
    width: u32,
    height: u32,
    face_only: bool,
    out_png: &Path,
) -> Result<bool, String> {
    if !source.is_file() {
        return Err(tr!("media.06").into());
    }
    let src = path_arg(source)?;
    let out = path_arg(out_png)?;
    let rc = unsafe {
        metis_detect_subject_mask(
            src.as_ptr(),
            width,
            height,
            i32::from(face_only),
            out.as_ptr(),
        )
    };
    match rc {
        0 => Ok(true),
        2 => Ok(false),
        _ => Err(tr!("mask.detect_error", @rc = rc)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_decodable_gray_png_and_vision_handles_empty_scene() {
        let dir = std::env::temp_dir().join(format!("metis-media-mask-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let outpaint = dir.join("outpaint.png");
        let bytes = vec![128u8; 128 * 96];
        write_gray_png(&outpaint, 128, 96, &bytes).unwrap();
        assert_eq!(image_dimensions(&outpaint).unwrap(), (128, 96));
        validate(&outpaint, true, false, 128, 96, None).unwrap();

        let detected = dir.join("detected.png");
        assert!(!detect_subject_mask(&outpaint, 128, 96, true, &detected).unwrap());
        assert!(!detect_subject_mask(&outpaint, 128, 96, false, &detected).unwrap());
        assert!(!detected.exists());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
