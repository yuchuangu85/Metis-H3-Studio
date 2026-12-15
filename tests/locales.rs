use std::{fs, path::PathBuf, process::Command};

struct StateDir(PathBuf);
impl Drop for StateDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn cli_respects_saved_language_and_process_override() {
    let state =
        StateDir(std::env::temp_dir().join(format!("metis-locales-{}", std::process::id())));
    fs::create_dir(&state.0).unwrap();
    let preference = state.0.join("locale.json");
    let help = |locale: Option<&str>| {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_metis-h3-studio"));
        cmd.env("METIS_STUDIO_HOME", &state.0)
            .env_remove("METIS_LOCALE");
        if let Some(locale) = locale {
            cmd.env("METIS_LOCALE", locale);
        }
        let output = cmd.arg("--help").output().unwrap();
        assert!(output.status.success());
        String::from_utf8(output.stdout).unwrap()
    };
    let english = help(Some("en"));
    let traditional = help(Some("zh-Hant"));
    let simplified = help(None);
    assert_ne!(english, traditional);
    assert_ne!(traditional, simplified);
    assert_ne!(english, simplified);
    for locale in ["de", "fr", "ru", "ko", "ja", "es"] {
        let output = help(Some(locale));
        assert!(!output.is_empty(), "{locale}");
        assert_ne!(output, english, "{locale}");
    }

    fs::write(&preference, "\"zh-Hant\"\n").unwrap();
    assert_eq!(help(None), traditional);
    assert_eq!(help(Some("EN")), english);
    assert_eq!(help(Some("invalid")), traditional);
    assert_eq!(fs::read_to_string(&preference).unwrap(), "\"zh-Hant\"\n");

    fs::write(&preference, "invalid JSON").unwrap();
    assert_eq!(help(None), simplified);
    assert_eq!(fs::read_to_string(&preference).unwrap(), "invalid JSON");
}

#[test]
fn cli_never_moves_models_or_rewrites_settings() {
    let home = StateDir(std::env::temp_dir().join(format!("metis-cli-{}", std::process::id())));
    let state = home.0.join("state");
    let legacy = state.join("models");
    fs::create_dir_all(&legacy).unwrap();
    fs::write(legacy.join("weight"), b"fixture").unwrap();
    let path = state.join("settings.json");
    let settings =
        serde_json::json!({"models":legacy,"engine":"/bin/echo","outputs":"/tmp"}).to_string();
    fs::write(&path, &settings).unwrap();
    for arg in ["--help", "--doctor", "--unknown"] {
        let out = Command::new(env!("CARGO_BIN_EXE_metis-h3-studio"))
            .env("METIS_STUDIO_HOME", &state)
            .env("HOME", &home.0)
            .arg(arg)
            .output()
            .unwrap();
        assert_eq!(out.status.success(), arg != "--unknown");
        assert_eq!(fs::read_to_string(&path).unwrap(), settings, "{arg}");
        assert_eq!(fs::read(legacy.join("weight")).unwrap(), b"fixture");
        assert!(!home.0.join(".metis-h3-studio").exists());
        assert!(!state.join("queue.lock").exists());
    }
    fs::write(&path, b"invalid JSON").unwrap();
    assert!(
        Command::new(env!("CARGO_BIN_EXE_metis-h3-studio"))
            .env("METIS_STUDIO_HOME", &state)
            .env("HOME", &home.0)
            .arg("--help")
            .output()
            .unwrap()
            .status
            .success()
    );
}
