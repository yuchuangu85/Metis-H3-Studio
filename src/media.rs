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
