use gpui_kit::{ScrollHandle, point, px};
use std::{
    cell::Cell,
    path::{Path, PathBuf},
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
    pub(in crate::ui) playing: bool,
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
    pub(in crate::ui) compare_source_frame: Option<PathBuf>,
    pub(in crate::ui) compare_key: Option<PathBuf>,
}

impl Default for PreviewState {
    fn default() -> Self {
        Self {
            player: None,
            path: None,
            frame: None,
            playing: false,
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
            compare_source_frame: None,
            compare_key: None,
        }
    }
}

impl PreviewState {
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
