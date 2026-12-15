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
