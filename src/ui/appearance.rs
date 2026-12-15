//! User appearance is independent of engine settings and saved job snapshots.
use gpui_kit::{
    App, Window, WindowAppearance,
    component::{Theme, ThemeMode},
    px, rgb,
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

pub(super) const DARK_SURFACE: u32 = 0x101113;
pub(super) const DARK_PANEL: u32 = 0x191b1e;
pub(super) const DARK_SIDEBAR: u32 = 0x141618;

impl Appearance {
    pub fn load(state: &Path) -> Result<Self, String> {
        Ok(crate::storage::read_json(&state.join("appearance.json"))?.unwrap_or_default())
    }
    pub fn save(self, state: &Path) -> Result<(), String> {
        crate::storage::write_json(state, "appearance", &self)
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
                theme.radius = px(4.);
                theme.radius_lg = px(6.);
                let c = &mut theme.colors;
                c.background = rgb(DARK_SURFACE).into();
                c.foreground = rgb(0xe8e9ea).into();
                c.title_bar = rgb(DARK_SIDEBAR).into();
                c.title_bar_border = rgb(0x292c31).into();
                c.sidebar = rgb(DARK_SIDEBAR).into();
                c.sidebar_foreground = c.foreground;
                c.sidebar_border = rgb(0x292c31).into();
                c.group_box = rgb(DARK_PANEL).into();
                c.group_box_foreground = c.foreground;
                c.muted = rgb(0x24272b).into();
                c.muted_foreground = rgb(0x8e939a).into();
                c.border = rgb(0x292c31).into();
                c.input = rgb(0x24272b).into();
                c.link = rgb(0x5cb8a7).into();
                c.link_hover = rgb(0x79cdbd).into();
                c.link_active = rgb(0x9ce8d5).into();
                c.button = rgb(0x1e2124).into();
                c.button_hover = rgb(0x2c3035).into();
                c.button_active = rgb(0x2c3035).into();
                c.button_foreground = rgb(0xc2c5ca).into();
                c.primary = rgb(0x2b8071).into();
                c.primary_hover = rgb(0x339183).into();
                c.primary_active = rgb(0x236a5e).into();
                c.primary_foreground = rgb(0xf2fbf8).into();
                c.button_primary = c.primary;
                c.button_primary_hover = c.primary_hover;
                c.button_primary_active = c.primary_active;
                c.button_primary_foreground = c.primary_foreground;
                c.button_secondary = rgb(0x1e2124).into();
                c.button_secondary_hover = rgb(0x2c3035).into();
                c.button_secondary_active = rgb(0x2c3035).into();
                c.button_secondary_foreground = rgb(0xc2c5ca).into();
                c.button_danger_foreground = rgb(0xe08a83).into();
                c.button_danger_hover = rgb(0xd76f68).opacity(0.14).into();
                c.ring = c.link;
                c.selection = rgb(0x5cb8a7).opacity(0.22).into();
                c.accent = rgb(0x5cb8a7).opacity(0.15).into();
                c.accent_foreground = rgb(0xc8f1e9).into();
                c.scrollbar = c.background;
                c.scrollbar_thumb = rgb(0x34383e).into();
                c.scrollbar_thumb_hover = rgb(0x454b52).into();
            });
        } else {
            Theme::update(cx, |theme| {
                theme.radius = px(4.);
                theme.radius_lg = px(6.);
                let c = &mut theme.colors;
                c.background = rgb(0xf2f3f1).into();
                c.title_bar = rgb(0xededeb).into();
                c.title_bar_border = rgb(0xd7d9d4).into();
                c.sidebar = rgb(0xe8e9e6).into();
                c.sidebar_foreground = rgb(0x1c1e20).into();
                c.sidebar_border = rgb(0xd7d9d4).into();
                c.foreground = rgb(0x1c1e20).into();
                c.group_box = rgb(0xffffff).into();
                c.group_box_foreground = c.foreground;
                c.muted = rgb(0xe9ebe7).into();
                c.muted_foreground = rgb(0x5d6268).into();
                c.border = rgb(0xd7d9d4).into();
                c.input = rgb(0xffffff).into();
                c.link = rgb(0x1e7a6a).into();
                c.link_hover = rgb(0x175f52).into();
                c.link_active = rgb(0x125246).into();
                c.button = rgb(0xe6e8e3).into();
                c.button_hover = rgb(0xdce0da).into();
                c.button_active = rgb(0xd2d7d1).into();
                c.button_foreground = rgb(0x2a2e32).into();
                c.primary = rgb(0x1f7a6a).into();
                c.primary_hover = rgb(0x19695b).into();
                c.primary_active = rgb(0x145a4e).into();
                c.primary_foreground = rgb(0xffffff).into();
                c.button_primary = c.primary;
                c.button_primary_hover = c.primary_hover;
                c.button_primary_active = c.primary_active;
                c.button_primary_foreground = c.primary_foreground;
                c.button_secondary = rgb(0xe6e8e3).into();
                c.button_secondary_hover = rgb(0xdce0da).into();
                c.button_secondary_active = rgb(0xd2d7d1).into();
                c.button_secondary_foreground = rgb(0x2a2e32).into();
                c.button_danger_foreground = rgb(0xb15047).into();
                c.button_danger_hover = rgb(0xd76f68).opacity(0.12).into();
                c.ring = c.link;
                c.selection = rgb(0x1e7a6a).opacity(0.18).into();
                c.accent = rgb(0x1e7a6a).opacity(0.10).into();
                c.accent_foreground = rgb(0x174f46).into();
                c.scrollbar = c.background;
                c.scrollbar_thumb = rgb(0xc6c9c3).into();
                c.scrollbar_thumb_hover = rgb(0xadb2ac).into();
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
