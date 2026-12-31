//! Native inline preview playback.
//!
//! AVPlayer supplies audio and decodes into an `AVPlayerItemVideoOutput`. Rust
//! pulls CVPixelBuffer frames from that output and hands them to GPUI's surface
//! element; the app never embeds a second AppKit view.
use gpui_kit::SurfaceSource;
use objc2_core_foundation::CFRetained;
use objc2_core_video::CVPixelBuffer;
use std::{
    ffi::{CString, c_char, c_int, c_void},
    os::unix::ffi::OsStrExt,
    path::Path,
    ptr::NonNull,
};

unsafe extern "C" {
    fn metis_video_open(path: *const c_char) -> *mut c_void;
    fn metis_video_close(handle: *mut c_void);
    fn metis_video_play(handle: *mut c_void);
    fn metis_video_pause(handle: *mut c_void);
    fn metis_video_seek(handle: *mut c_void, seconds: f64);
    fn metis_video_set_muted(handle: *mut c_void, muted: c_int);
    fn metis_video_time(handle: *mut c_void) -> f64;
    fn metis_video_duration(handle: *mut c_void) -> f64;
    fn metis_video_fps(handle: *mut c_void) -> f64;
    fn metis_video_ended(handle: *mut c_void) -> c_int;
    fn metis_video_failed(handle: *mut c_void) -> c_int;
    fn metis_video_copy_frame(handle: *mut c_void, frame: *mut *mut c_void) -> c_int;
    fn metis_video_copy_frame_at_time(
        handle: *mut c_void,
        seconds: f64,
        frame: *mut *mut c_void,
    ) -> c_int;
}

pub struct Player {
    raw: *mut c_void,
}

impl Player {
    pub fn open(path: &Path) -> Option<Self> {
        if !path.is_file() {
            return None;
        }
        let path = CString::new(path.as_os_str().as_bytes()).ok()?;
        let raw = unsafe { metis_video_open(path.as_ptr()) };
        (!raw.is_null()).then(|| Self { raw })
    }

    pub fn play(&self) {
        unsafe { metis_video_play(self.raw) };
    }

    pub fn pause(&self) {
        unsafe { metis_video_pause(self.raw) };
    }

    pub fn seek(&self, seconds: f64) {
        unsafe { metis_video_seek(self.raw, seconds) };
    }

    pub fn set_muted(&self, muted: bool) {
        unsafe { metis_video_set_muted(self.raw, i32::from(muted)) };
    }

    pub fn time(&self) -> f64 {
        unsafe { metis_video_time(self.raw) }
    }

    pub fn duration(&self) -> f64 {
        unsafe { metis_video_duration(self.raw) }
    }

    pub fn fps(&self) -> f64 {
        unsafe { metis_video_fps(self.raw) }
    }

    pub fn ended(&self) -> bool {
        unsafe { metis_video_ended(self.raw) != 0 }
    }

    pub fn failed(&self) -> bool {
        unsafe { metis_video_failed(self.raw) != 0 }
    }

    /// Grab the newest frame for the current playback clock.
    pub fn next_frame(&self) -> Option<Frame> {
        let mut raw = std::ptr::null_mut();
        let copied = unsafe { metis_video_copy_frame(self.raw, &mut raw) };
        (copied != 0).then(|| Self::wrap(raw)).flatten()
    }

    /// Grab a frame at an explicit time, used while paused after seeking.
    pub fn frame_at(&self, seconds: f64) -> Option<Frame> {
        let mut raw = std::ptr::null_mut();
        let copied = unsafe { metis_video_copy_frame_at_time(self.raw, seconds, &mut raw) };
        (copied != 0).then(|| Self::wrap(raw)).flatten()
    }

    fn wrap(raw: *mut c_void) -> Option<Frame> {
        let ptr = NonNull::new(raw.cast::<CVPixelBuffer>())?;
        // AVPlayerItemVideoOutput returns a +1 CVPixelBuffer; CFRetained takes
        // ownership of that reference.
        Some(Frame(unsafe { CFRetained::from_raw(ptr) }))
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        unsafe { metis_video_close(self.raw) };
    }
}

/// A decoded frame ready to be painted by GPUI.
#[derive(Clone)]
pub struct Frame(CFRetained<CVPixelBuffer>);

impl From<Frame> for SurfaceSource {
    fn from(frame: Frame) -> Self {
        SurfaceSource::Surface(frame.0)
    }
}

#[cfg(all(test, target_os = "macos"))]
#[test]
fn avplayer_transport_and_clip_replacement() {
    use std::{env, fs, process::Command};

    // libtest runs tests on worker threads, even with --test-threads=1.
    let dir = env::temp_dir().join(format!("metis-avplayer-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let probe = dir.join("playback");
    let first = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/av64.mp4");
    let second = dir.join("第二段 clip.mp4");
    let invalid = dir.join("invalid.mp4");
    let result = Command::new("xcrun")
        .args([
            "--sdk",
            "macosx",
            "clang",
            "-fmodules",
            "-fobjc-arc",
            "-Wno-deprecated-declarations",
            "src/video/playback.m",
            "-o",
        ])
        .arg(&probe)
        .status()
        .and_then(|status| {
            if !status.success() {
                return Ok(status);
            }
            fs::copy(&first, &second)?;
            fs::write(&invalid, b"not an mp4")?;
            Command::new(probe)
                .arg(first)
                .arg(second)
                .arg(invalid)
                .status()
        });
    fs::remove_dir_all(dir).unwrap();
    let status = result.unwrap();
    assert!(status.success(), "AVPlayer regression failed: {status}");
}
