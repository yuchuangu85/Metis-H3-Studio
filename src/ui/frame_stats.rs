//! Opt-in view construction and preview cadence. This is not display presentation timing.
use super::Page;
use std::{
    io::Write,
    time::{Duration, Instant},
};

pub(super) struct FrameStats {
    page: Page,
    playing: bool,
    start: Instant,
    previous: Instant,
    builds: Vec<u64>,
    frames: usize,
}

impl FrameStats {
    pub(super) fn from_env() -> Option<Self> {
        (std::env::var_os("METIS_PROFILE").as_deref() == Some(std::ffi::OsStr::new("1")))
            .then(|| Self::new(Page::Create, false, Instant::now()))
    }

    fn new(page: Page, playing: bool, now: Instant) -> Self {
        Self {
            page,
            playing,
            start: now,
            previous: now,
            builds: Vec::with_capacity(120),
            frames: 0,
        }
    }

    pub(super) fn received_frame(&mut self) {
        self.frames += 1;
    }

    pub(super) fn record(&mut self, page: Page, playing: bool, start: Instant) {
        let build = start.elapsed().as_micros() as u64;
        if self.page != page
            || self.playing != playing
            || start.duration_since(self.previous) > Duration::from_secs(1)
        {
            *self = Self::new(page, playing, start);
        }
        self.previous = start;
        self.builds.push(build);

        if self.builds.len() < 120 {
            return;
        }
        let elapsed = self.start.elapsed().as_secs_f64();
        self.builds.sort_unstable();
        let report = serde_json::json!({
            "event":"metis_ui", "build_scope":"studio_shell", "page":format!("{page:?}"), "playing":playing,
            "builds":self.builds.len(), "build_p50_us":self.builds[59], "build_p95_us":self.builds[113],
            "seconds":elapsed, "preview_frames":self.frames,
            "preview_fps":playing.then(|| self.frames as f64 / elapsed),
        });
        let _ = writeln!(std::io::stderr().lock(), "{report}");
        self.start = Instant::now();
        self.builds.clear();
        self.frames = 0;
    }
}
