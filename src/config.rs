//! Default engine/model/output discovery for the desktop application.
use crate::{backend, model::Settings};
use std::{
    env,
    path::{Path, PathBuf},
};

pub(crate) const MMH3_SHA: &str = "63594b5070ac7a83403418362c759aab006e207f";

pub(crate) fn models_dir(home: &Path) -> PathBuf {
    home.join(".metis-h3-studio").join("models")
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
}
