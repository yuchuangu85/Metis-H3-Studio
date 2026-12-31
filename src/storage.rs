//! Localized persistence wrappers and shared-mutex helpers.
pub(crate) use crate::json::write_json;
use serde::de::DeserializeOwned;
use std::{
    path::Path,
    sync::{Mutex, MutexGuard},
};

/// Mutex access for shared state: a panic elsewhere must not wedge the app.
pub(crate) fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

pub(crate) fn read_json<T: DeserializeOwned>(p: &Path) -> Result<Option<T>, String> {
    crate::json::read_json(p).map_err(|e| tr!("main.01", @e = e, p.display()))
}

pub(crate) fn save_settings(p: &Path, s: &crate::model::Settings) -> Result<(), String> {
    write_json(p, "settings", s)
}

/// One pending snapshot per Studio. Only background writers (or final shutdown)
/// take the commit lock; the UI can replace the next snapshot even during fsync.
#[derive(Default)]
pub(crate) struct SettingsWrites {
    pending: Mutex<Option<crate::model::Settings>>,
    commit: Mutex<()>,
}

impl SettingsWrites {
    /// The first pending update schedules a flush. Later ones share its wakeup.
    pub(crate) fn stage(&self, settings: crate::model::Settings) -> bool {
        lock(&self.pending).replace(settings).is_none()
    }

    pub(crate) fn flush(&self, dir: &Path) -> Option<Result<(), String>> {
        // Take the snapshot *after* serialization with any previous writer.
        // This also makes a late executor task harmless after a shutdown flush.
        let _commit = lock(&self.commit);
        let settings = lock(&self.pending).take()?;
        Some(save_settings(dir, &settings))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Settings;

    #[test]
    fn settings_writes_coalesce_and_late_flushes_cannot_revert_newer_values() {
        let dir = std::env::temp_dir().join(format!("metis-settings-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let writer = SettingsWrites::default();
        let snapshot = |i| Settings {
            outputs: dir.join(format!("out-{i}")),
            ..Default::default()
        };
        let saved = || {
            read_json::<Settings>(&dir.join("settings.json"))
                .unwrap()
                .unwrap()
                .outputs
        };
        assert!(writer.stage(snapshot(1)));
        assert!(!writer.stage(snapshot(2)));
        writer.flush(&dir).unwrap().unwrap();
        assert_eq!(saved(), snapshot(2).outputs);
        assert!(writer.stage(snapshot(3)));
        // A failed write must not jam the next update or corrupt the last commit.
        assert!(writer.flush(&dir.join("settings.json")).unwrap().is_err());
        assert_eq!(saved(), snapshot(2).outputs);
        assert!(writer.stage(snapshot(4)));
        writer.flush(&dir).unwrap().unwrap();
        assert!(writer.flush(&dir).is_none());
        assert_eq!(saved(), snapshot(4).outputs);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
