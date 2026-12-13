//! User appearance is independent of engine settings and saved job snapshots.
use gpui_kit::{
    App, Window, WindowAppearance,
    component::{Theme, ThemeMode},
    rgb,
};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(super) enum Appearance {
    #[default]
    Dark,
    Light,
    System,
}

pub(super) const DARK_SURFACE: u32 = 0x101a27;
pub(super) const DARK_PANEL: u32 = 0x1c293a;
pub(super) const DARK_SIDEBAR: u32 = 0x152130;

impl Appearance {
    pub fn load(state: &Path) -> Result<Self, String> {
        Ok(crate::read_json(&state.join("appearance.json"))?.unwrap_or_default())
    }
    pub fn save(self, state: &Path) -> Result<(), String> {
        crate::write_json(state, "appearance", &self)
    }
    /// The title bar and client area read the same background token. Changing mode first
    /// resets the component palette, so dark overrides cannot leak into the light theme.
    pub fn apply(self, window: &mut Window, cx: &mut App) {
        cx.set_window_appearance(match self {
            Self::Dark => Some(WindowAppearance::Dark),
            Self::Light => Some(WindowAppearance::Light),
            Self::System => None,
        });
        self.apply_theme(cx.window_appearance(), window, cx);
    }

    // Observers only update the palette; applying a native override again would
    // cause another appearance change notification.
    pub fn apply_theme(self, system: WindowAppearance, window: &mut Window, cx: &mut App) {
        let mode = self.mode(system);
        Theme::change(mode, Some(window), cx);
        if mode.is_dark() {
            Theme::update(cx, |theme| {
                let c = &mut theme.colors;
                c.background = rgb(DARK_SURFACE).into();
                c.foreground = rgb(0xf1f5f8).into();
                c.title_bar = c.background;
                c.sidebar = rgb(DARK_SIDEBAR).into();
                c.group_box = rgb(DARK_PANEL).into();
                c.group_box_foreground = c.foreground;
                c.muted = rgb(0x2e4149).into();
                c.muted_foreground = rgb(0xb2c4d3).into();
                c.border = rgb(0x34465a).into();
                c.input = c.border;
                c.link = rgb(0x9ce8d5).into();
                c.button_primary = rgb(0x22675d).into();
                c.button_secondary = rgb(0x25364a).into();
                c.button_primary_hover = rgb(0x39675f).into();
                c.button_secondary_hover = rgb(0x334b63).into();
                c.button_primary_foreground = rgb(0xf2faf8).into();
                c.button_secondary_foreground = c.button_primary_foreground;
            });
        } else {
            Theme::update(cx, |theme| {
                let c = &mut theme.colors;
                c.background = rgb(0xf3f6fa).into();
                c.title_bar = c.background;
                c.sidebar = rgb(0xeaf0f6).into();
                c.foreground = rgb(0x16253a).into();
                c.group_box = rgb(0xffffff).into();
                c.group_box_foreground = c.foreground;
                c.muted = rgb(0xeaedf4).into();
                c.muted_foreground = rgb(0x50617a).into();
                c.border = rgb(0xd5deea).into();
                c.link = rgb(0x17685b).into();
                c.button_primary = rgb(0x19675a).into();
                c.button_primary_hover = rgb(0x12574e).into();
                c.button_primary_foreground = rgb(0xffffff).into();
                c.button_secondary = rgb(0xe8eef5).into();
                c.button_secondary_hover = rgb(0xdce6f0).into();
                c.button_secondary_foreground = c.foreground;
            });
        }
    }
    fn mode(self, system: WindowAppearance) -> ThemeMode {
        match self {
            Self::Dark => ThemeMode::Dark,
            Self::Light => ThemeMode::Light,
            Self::System => match system {
                WindowAppearance::Dark | WindowAppearance::VibrantDark => ThemeMode::Dark,
                WindowAppearance::Light | WindowAppearance::VibrantLight => ThemeMode::Light,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Appearance;
    use gpui_kit::WindowAppearance;
    #[test]
    fn system_tracks_both_appearances_without_overriding_explicit_modes() {
        for (native, dark) in [
            (WindowAppearance::Dark, true),
            (WindowAppearance::VibrantDark, true),
            (WindowAppearance::Light, false),
            (WindowAppearance::VibrantLight, false),
        ] {
            assert_eq!(Appearance::System.mode(native).is_dark(), dark);
            assert!(Appearance::Dark.mode(native).is_dark());
            assert!(!Appearance::Light.mode(native).is_dark());
        }
    }

    #[test]
    fn appearance_roundtrip_is_independent_of_engine_settings() {
        let dir = std::env::temp_dir().join(format!("metis-appearance-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        std::fs::write(dir.join("settings.json"), "keep").unwrap();
        assert_eq!(Appearance::load(&dir).unwrap(), Appearance::Dark);
        for value in [Appearance::Light, Appearance::Dark, Appearance::System] {
            value.save(&dir).unwrap();
            assert_eq!(Appearance::load(&dir).unwrap(), value);
        }
        std::fs::write(dir.join("appearance.json"), "broken").unwrap();
        assert!(Appearance::load(&dir).is_err());
        assert_eq!(
            std::fs::read_to_string(dir.join("settings.json")).unwrap(),
            "keep"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
