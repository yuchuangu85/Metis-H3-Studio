//! Default engine/model/output discovery for the desktop application.
use crate::{backend, model::Settings};
use std::{
    env, fs,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
};

pub(crate) const MMH3_SHA: &str = "63594b5070ac7a83403418362c759aab006e207f";

pub(crate) fn models_dir(home: &Path) -> PathBuf {
    home.join(".metis-h3-studio").join("models")
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Migration {
    Moved,
    AlreadyMoved,
    Missing,
    Conflict,
}

/// Only rename real directories. POSIX rename replaces an empty directory atomically,
/// but will fail if another writer has populated it since the check.
pub(crate) fn migrate_legacy_models(home: &Path, state: &Path) -> std::io::Result<Migration> {
    let legacy = state.join("models");
    let target = models_dir(home);
    if legacy == target {
        return Ok(Migration::Missing);
    }
    let source = match fs::symlink_metadata(&legacy) {
        Ok(meta) if meta.is_dir() => meta,
        Ok(_) => return Ok(Migration::Conflict),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            // Only resume if the target is the directory we previously moved.
            let intent = crate::json::read_json::<(u64, u64)>(&state.join("models-migration.json"))
                .map_err(std::io::Error::other)?;
            return Ok(
                if fs::symlink_metadata(&target)
                    .is_ok_and(|m| m.is_dir() && intent == Some((m.dev(), m.ino())))
                {
                    Migration::AlreadyMoved
                } else {
                    Migration::Missing
                },
            );
        }
        Err(e) => return Err(e),
    };
    match fs::symlink_metadata(&target) {
        Ok(meta) if !meta.is_dir() || fs::read_dir(&target)?.next().transpose()?.is_some() => {
            return Ok(Migration::Conflict);
        }
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            fs::create_dir_all(target.parent().unwrap())?;
        }
        Err(e) => return Err(e),
    }
    let id = (source.dev(), source.ino());
    if let crate::json::Durability::Unconfirmed(e) =
        crate::json::commit_json(state, "models-migration", &id).map_err(std::io::Error::other)?
    {
        return Err(e);
    }
    fs::rename(legacy, target)?;
    Ok(Migration::Moved)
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
        hf_mirror: false,
        family: crate::model::ModelFamily::H3,
        ltx: Default::default(),
        wan: Default::default(),
        hunyuan: Default::default(),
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
        assert_eq!(
            settings.models,
            env::var_os("MMH3_MODELS")
                .map(PathBuf::from)
                .unwrap_or_else(|| models_dir(home))
        );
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
