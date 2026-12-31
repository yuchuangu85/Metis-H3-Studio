use gpui_kit::{Entity, RenderImage, ScrollHandle, point, px};
use std::{
    cell::Cell,
    path::{Path, PathBuf},
    sync::Arc,
};
pub(in crate::ui) const IMAGE_ZOOM_MAX: f32 = 8.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::ui) enum CompareMode {
    #[default]
    Off,
    SideBySide,
    Split,
}

pub(in crate::ui) struct PreviewState {
    pub(in crate::ui) player: Option<crate::video::Player>,
    pub(in crate::ui) path: Option<PathBuf>,
    pub(in crate::ui) frame: Option<crate::video::Frame>,
    // User intent is independent of temporary coverage by the viewer.
    pub(in crate::ui) playing: bool,
    covered: Cell<bool>,
    duration_known: bool,
    fps_known: bool,
    pub(in crate::ui) muted: bool,
    pub(in crate::ui) time: f64,
    pub(in crate::ui) duration: f64,
    pub(in crate::ui) fps: f64,
    pub(in crate::ui) refresh: u8,
    pub(in crate::ui) maximized: bool,
    pub(in crate::ui) compare: CompareMode,
    pub(in crate::ui) split_ratio: f32,
    pub(in crate::ui) image_zoom: f32,
    pub(in crate::ui) image_scroll: ScrollHandle,
    pub(in crate::ui) image_view: Option<PathBuf>,
    pub(in crate::ui) image_drag: Option<(f32, f32)>,
    pub(in crate::ui) image_width: Cell<f32>,
    pub(in crate::ui) image_height: Cell<f32>,
    pub(in crate::ui) compare_width: std::rc::Rc<Cell<f32>>,
    pub(in crate::ui) compare_frame: Option<(PathBuf, Entity<Option<Arc<RenderImage>>>)>,
}

impl Default for PreviewState {
    fn default() -> Self {
        Self {
            player: None,
            path: None,
            frame: None,
            playing: false,
            covered: Cell::new(false),
            duration_known: false,
            fps_known: false,
            muted: false,
            time: 0.,
            duration: 0.,
            fps: 24.,
            refresh: 0,
            maximized: false,
            compare: CompareMode::Off,
            split_ratio: 0.5,
            image_zoom: 1.,
            image_scroll: ScrollHandle::default(),
            image_view: None,
            image_drag: None,
            image_width: Cell::new(0.),
            image_height: Cell::new(0.),
            compare_width: std::rc::Rc::new(Cell::new(0.)),
            compare_frame: None,
        }
    }
}

fn resolve_metadata(value: &mut f64, known: &mut bool, read: impl FnOnce() -> f64) {
    if !*known {
        let observed = read();
        if observed.is_finite() && observed > 0.0 {
            *value = observed;
            *known = true;
        }
    }
}

impl PreviewState {
    pub(in crate::ui) fn refresh_metadata(&mut self) {
        if let Some(player) = &self.player {
            resolve_metadata(&mut self.duration, &mut self.duration_known, || {
                player.duration()
            });
            resolve_metadata(&mut self.fps, &mut self.fps_known, || player.fps());
        }
    }

    pub(in crate::ui) fn video_visible(&self) -> bool {
        self.path.is_some() && !self.covered.get()
    }

    pub(in crate::ui) fn needs_frame(&self) -> bool {
        self.video_visible() && (self.playing || self.refresh > 0)
    }

    /// The viewer alone can tell whether an asynchronous comparison actually
    /// rendered. Pause in place without changing the transport intent.
    pub(in crate::ui) fn set_covered(&self, covered: bool) {
        if self.covered.replace(covered) == covered {
            return;
        }
        if self.playing
            && let Some(player) = &self.player
        {
            if covered {
                player.pause();
            } else if !player.ended() {
                player.play();
            }
        }
    }

    pub(in crate::ui) fn stop(&mut self) {
        // Muting and compare mode are user preferences that survive clip changes.
        *self = Self {
            muted: self.muted,
            compare: self.compare,
            split_ratio: self.split_ratio,
            ..Self::default()
        };
    }

    pub(in crate::ui) fn set_target(&mut self, target: Option<(PathBuf, f64)>) {
        if target.as_ref().map(|(path, _)| path) == self.path.as_ref() {
            return;
        }
        self.stop();
        if let Some((path, duration)) = target {
            self.path = Some(path);
            self.duration = duration;
        }
    }

    pub(in crate::ui) fn image_zoom(&self, path: &Path) -> f32 {
        if self.image_view.as_deref() == Some(path) {
            self.image_zoom
        } else {
            1.
        }
    }
    pub(in crate::ui) fn prepare_image(&mut self, path: &Path) {
        if self.image_view.as_deref() != Some(path) {
            self.image_view = Some(path.to_path_buf());
            self.image_zoom = 1.;
            self.image_drag = None;
            self.image_scroll.set_offset(point(px(0.), px(0.)));
        }
    }
    pub(in crate::ui) fn set_image_zoom(&mut self, path: &Path, zoom: f32) {
        self.prepare_image(path);
        let old_zoom = self.image_zoom;
        self.image_zoom = zoom.clamp(1., IMAGE_ZOOM_MAX);
        if self.image_zoom <= 1. {
            self.image_drag = None;
            self.image_scroll.set_offset(point(px(0.), px(0.)));
            return;
        }
        let width = self.image_width.get();
        let height = self.image_height.get();
        if width <= 0. || height <= 0. || old_zoom <= 0. {
            return;
        }
        let offset = self.image_scroll.offset();
        let center_x = (-f32::from(offset.x) + width * 0.5) / (width * old_zoom);
        let center_y = (-f32::from(offset.y) + height * 0.5) / (height * old_zoom);
        let max_x = width * (self.image_zoom - 1.);
        let max_y = height * (self.image_zoom - 1.);
        let x = (center_x * width * self.image_zoom - width * 0.5).clamp(0., max_x);
        let y = (center_y * height * self.image_zoom - height * 0.5).clamp(0., max_y);
        self.image_scroll.set_offset(point(px(-x), px(-y)));
    }
    pub(in crate::ui) fn pan_image(&mut self, path: &Path, dx: f32, dy: f32) {
        self.prepare_image(path);
        if self.image_zoom <= 1. {
            return;
        }
        let width = self.image_width.get();
        let height = self.image_height.get();
        let max = self.image_scroll.max_offset();
        let offset = self.image_scroll.offset();
        let x = (f32::from(offset.x) + dx * width).clamp(-f32::from(max.x), 0.);
        let y = (f32::from(offset.y) + dy * height).clamp(-f32::from(max.y), 0.);
        self.image_scroll.set_offset(point(px(x), px(y)));
    }
}

#[cfg(test)]
mod tests {
    use super::PreviewState;

    #[test]
    fn coverage_preserves_transport_and_wakes_only_on_reveal() {
        let mut preview = PreviewState {
            path: Some("a.mp4".into()),
            playing: true,
            time: 2.5,
            refresh: 7,
            compare: super::CompareMode::Split,
            ..Default::default()
        };
        // A selected but not yet rendered comparison doesn't cover the video.
        preview.set_covered(false);
        assert!(preview.needs_frame());
        preview.set_covered(true);
        preview.set_covered(true);
        assert!(!preview.needs_frame() && preview.playing);
        assert_eq!((preview.time, preview.refresh), (2.5, 7));
        preview.set_covered(false);
        assert!(preview.needs_frame() && preview.playing);
        preview.set_covered(true);
        preview.playing = false;
        assert!(!preview.needs_frame());
        preview.set_covered(false);
        assert!(preview.needs_frame() && !preview.playing);
        preview.refresh = 0;
        assert!(!preview.needs_frame());
        preview.set_covered(true);
        preview.set_target(Some(("b.mp4".into(), 4.)));
        assert!(preview.video_visible() && !preview.playing);
    }

    #[test]
    fn metadata_retries_only_missing_values_and_resets_per_clip() {
        let mut preview = PreviewState::default();
        preview.set_target(Some(("a.mp4".into(), 5.)));
        let update = |p: &mut PreviewState, duration: fn() -> f64, fps: fn() -> f64| {
            super::resolve_metadata(&mut p.duration, &mut p.duration_known, duration);
            super::resolve_metadata(&mut p.fps, &mut p.fps_known, fps);
        };
        update(&mut preview, || f64::NAN, || 30.);
        assert_eq!((preview.duration, preview.fps), (5., 30.));
        update(&mut preview, || 6., || panic!("fps already known"));
        update(
            &mut preview,
            || panic!("duration already known"),
            || panic!("fps already known"),
        );
        assert_eq!((preview.duration, preview.fps), (6., 30.));
        preview.set_target(Some(("b.mp4".into(), 4.)));
        update(&mut preview, || 3., || 0.);
        update(&mut preview, || panic!("duration already known"), || 60.);
        assert_eq!((preview.duration, preview.fps), (3., 60.));
    }

    #[test]
    fn changing_clips_clears_transport_but_preserves_mute() {
        let mut preview = PreviewState {
            path: Some("a.mp4".into()),
            playing: true,
            muted: true,
            time: 1.,
            duration: 7.,
            fps: 30.,
            refresh: 8,
            maximized: true,
            ..Default::default()
        };
        preview.set_target(Some(("a.mp4".into(), 5.)));
        assert_eq!((preview.time, preview.duration, preview.fps), (1., 7., 30.));
        assert!(preview.playing && preview.maximized);
        preview.set_target(Some(("b.mp4".into(), 4.)));
        assert_eq!((preview.time, preview.duration, preview.fps), (0., 4., 24.));
        assert_eq!(preview.refresh, 0);
        assert!(!preview.playing && !preview.maximized && preview.muted);
        preview.set_target(None);
        assert!(preview.path.is_none() && preview.muted);
        assert_eq!(preview.duration, 0.);
    }

    #[test]
    fn image_zoom_is_clamped_reset_and_per_image() {
        use std::path::Path;
        let mut preview = PreviewState::default();
        let a = Path::new("a.png");
        let b = Path::new("b.png");
        assert_eq!(preview.image_zoom(a), 1.);
        preview.image_width.set(100.);
        preview.image_height.set(100.);
        preview.set_image_zoom(a, 2.);
        assert_eq!(preview.image_zoom(a), 2.);
        assert_eq!(preview.image_scroll.offset().x, gpui_kit::px(-50.));
        preview.set_image_zoom(a, 1.);
        assert_eq!(preview.image_scroll.offset().x, gpui_kit::px(0.));
        preview.set_image_zoom(a, 100.);
        assert_eq!(preview.image_zoom(a), super::IMAGE_ZOOM_MAX);
        assert_eq!(preview.image_zoom(b), 1.);
        preview.set_image_zoom(b, 2.);
        assert_eq!(preview.image_zoom(a), 1.);
        assert_eq!(preview.image_scroll.offset().x, gpui_kit::px(-50.));
    }
}
