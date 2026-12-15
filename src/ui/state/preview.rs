use std::path::PathBuf;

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
        }
    }
}

impl PreviewState {
    pub(in crate::ui) fn stop(&mut self) {
        // Muting is a user preference and survives changing the displayed clip.
        *self = Self {
            muted: self.muted,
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
}
