//! User appearance is independent of engine settings and saved job snapshots.
use gpui_kit::{
    App, Window,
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
}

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
        Theme::change(self.mode(), Some(window), cx);
        if self == Self::Dark {
            Theme::update(cx, |theme| {
                let c = &mut theme.colors;
                c.background = rgb(0x101a27).into();
                c.foreground = rgb(0xf1f5f8).into();
                c.title_bar = c.background;
                c.sidebar = rgb(0x152130).into();
                c.group_box = rgb(0x1c293a).into();
                c.group_box_foreground = c.foreground;
                c.muted = rgb(0x2e4149).into();
                c.muted_foreground = rgb(0xb2c4d3).into();
                c.border = rgb(0x344658).into();
                c.input = c.border;
                c.link = rgb(0x9ce8d5).into();
                c.button_primary = rgb(0x22675d).into();
                c.button_secondary = rgb(0x2a3a4d).into();
                c.button_primary_hover = rgb(0x39675f).into();
                c.button_secondary_hover = c.button_primary_hover;
                c.button_primary_foreground = rgb(0xf2faf8).into();
                c.button_secondary_foreground = c.button_primary_foreground;
            });
        }
    }
    pub fn mode(self) -> ThemeMode {
        match self {
            Self::Dark => ThemeMode::Dark,
            Self::Light => ThemeMode::Light,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Appearance;
    #[test]
    fn appearance_roundtrip_is_independent_of_engine_settings() {
        let dir = std::env::temp_dir().join(format!("metis-appearance-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        std::fs::write(dir.join("settings.json"), "keep").unwrap();
        assert_eq!(Appearance::load(&dir).unwrap(), Appearance::Dark);
        for value in [Appearance::Light, Appearance::Dark] {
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
