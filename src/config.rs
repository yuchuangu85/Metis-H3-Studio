//! Default engine/model/output discovery for the desktop application.
use crate::{backend, model::Settings};
use std::{
    env, fs,
    path::{Path, PathBuf},
};

pub(crate) const MMH3_SHA: &str = "63594b5070ac7a83403418362c759aab006e207f";

pub(crate) fn models_dir(home: &Path) -> PathBuf {
    home.join(".metis-h3-studio").join("models")
}

/// Move models from the old Application Support location into the hidden home directory.
/// Never replace a non-empty destination and never move a directory twice.
pub(crate) fn migrate_legacy_models(home: &Path, state: &Path) -> Result<(), String> {
    let legacy = state.join("models");
    let target = models_dir(home);
    if legacy == target || !legacy.is_dir() {
        return Ok(());
    }
    if target.exists() && !target.is_dir() {
        return Err(format!("{} is not a directory", target.display()));
    }
    let target_empty = if target.is_dir() {
        let mut entries = fs::read_dir(&target).map_err(|e| e.to_string())?;
        entries.next().is_none()
    } else {
        true
    };
    if !target_empty {
        return Ok(());
    }
    if target.is_dir() {
        fs::remove_dir(&target).map_err(|e| e.to_string())?;
    }
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::rename(&legacy, &target).map_err(|e| e.to_string())
}

pub(crate) fn defaults(home: &Path, state: &Path) -> Settings {
    let mut paths = vec![];
    if let Some(p) = env::var_os("METIS_MMH3") {
        paths.push(p.into());
    }
    if let Ok(bin) = env::current_exe()
        && let Some(parent) = bin.parent()
    {
        paths.push(parent.join("../Helpers/mmh3"));
    }
    paths.extend([
        state.join("bin/mmh3"),
        home.join(".cargo/bin/mmh3"),
        PathBuf::from("/opt/homebrew/bin/mmh3"),
    ]);
    if let Some(path) = env::var_os("PATH") {
        paths.extend(env::split_paths(&path).map(|p| p.join("mmh3")));
    }
    Settings {
        engine: paths
            .into_iter()
            .find(|p| backend::executable(p))
            .and_then(|p| p.canonicalize().ok())
            .unwrap_or_default(),
        models: env::var_os("MMH3_MODELS")
            .map(PathBuf::from)
            .unwrap_or_else(|| models_dir(home)),
        outputs: home.join("Movies/Metis H3 Studio"),
        reuse_model: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_models_use_hidden_home_directory() {
        let home = Path::new("/Users/example");
        let state = Path::new("/Users/example/Library/Application Support/Metis H3 Studio");
        let settings = defaults(home, state);
        assert_eq!(models_dir(home), home.join(".metis-h3-studio/models"));
        assert_eq!(settings.models, models_dir(home));
    }

    #[test]
    fn legacy_models_move_to_hidden_home_directory() {
        let root = std::env::temp_dir().join(format!(
            "metis-config-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let home = root.join("home");
        let state = root.join("state");
        let legacy = state.join("models");
        fs::create_dir_all(&legacy).unwrap();
        fs::write(legacy.join("weight.bin"), b"test").unwrap();
        fs::create_dir_all(models_dir(&home)).unwrap();

        migrate_legacy_models(&home, &state).unwrap();

        assert!(!legacy.exists());
        assert_eq!(
            fs::read(models_dir(&home).join("weight.bin")).unwrap(),
            b"test"
        );
        fs::remove_dir_all(root).unwrap();
    }
}
