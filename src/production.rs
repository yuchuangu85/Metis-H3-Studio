//! Pinned local production profiles. Auditing is read-only and deliberately off the UI thread.
use crate::{
    backend::{AV, FAST, FL, TE, VIGGLE, VIGGLE_EDIT, VV},
    download::{self, Entry},
};
use serde::Serialize;
use std::{fs::File, path::Path, process::Command, sync::atomic::AtomicBool};

fn entries(profile: &str) -> Result<Vec<Entry>, String> {
    let extras: &[&str] = match profile {
        "h3" => &[FL],
        "fasth3" => &[FL, FAST],
        "swap" => &[VIGGLE],
        "edit" => &[VIGGLE_EDIT],
        "all" => &[FL, VIGGLE, VIGGLE_EDIT],
        _ => return Err(tr!("production.01").into()),
    };
    let catalog = download::catalog();
    [TE, AV, VV]
        .iter()
        .chain(extras)
        .map(|name| {
            catalog
                .iter()
                .find(|e| e.path == *name)
                .cloned()
                .ok_or_else(|| tr!("production.02", @name = name))
        })
        .collect()
}
#[derive(Serialize)]
struct Check<'a> {
    path: &'a str,
    expected_bytes: u64,
    expected_sha256: &'a str,
    actual_bytes: Option<u64>,
    actual_sha256: Option<String>,
    status: &'static str,
    detail: Option<String>,
}
fn check<'a>(root: &Path, e: &'a Entry) -> Check<'a> {
    let path = root.join(&e.path);
    let mut c = Check {
        path: &e.path,
        expected_bytes: e.bytes,
        expected_sha256: &e.sha256,
        actual_bytes: None,
        actual_sha256: None,
        status: "error",
        detail: None,
    };
    let result = (|| -> std::io::Result<()> {
        let meta = path.metadata()?;
        if !meta.is_file() {
            c.status = "not_file";
            return Ok(());
        }
        c.actual_bytes = Some(meta.len());
        if meta.len() != e.bytes {
            c.status = "wrong_size";
            return Ok(());
        }
        // stdin is a file descriptor: no materialization of 20+ GB tensors, no filename parsing.
        let digest = Command::new("/usr/bin/openssl")
            .args(["dgst", "-sha256", "-binary"])
            .stdin(File::open(path)?)
            .output()?;
        if !digest.status.success() || digest.stdout.len() != 32 {
            return Err(std::io::Error::other("openssl SHA-256 failed"));
        }
        let hex: String = digest.stdout.iter().map(|b| format!("{b:02x}")).collect();
        c.status = if hex == e.sha256 {
            "verified"
        } else {
            "wrong_sha256"
        };
        c.actual_sha256 = Some(hex);
        Ok(())
    })();
    if let Err(err) = result {
        if err.kind() == std::io::ErrorKind::NotFound && !root.join(&e.path).exists() {
            c.status = "missing"
        }
        c.detail = Some(err.to_string());
    }
    c
}
pub fn summary(profile: &str, root: &Path) -> Result<String, String> {
    let mut problems = Vec::new();
    let weights = entries(profile)?;
    for e in &weights {
        let c = check(root, e);
        if c.status != "verified" {
            problems.push(format!("{}: {}", e.path, c.status));
        }
    }
    if problems.is_empty() {
        Ok(tr!(
            "production.03", @profile = profile,
            root.display(),
            weights.len()
        ))
    } else {
        Err(
            tr!("production.summary_errors", @profile = profile, root.display(), problems.join(tr!("common.detail_separator"))),
        )
    }
}
pub fn run(profile: &str, root: &Path, install_from: Option<&str>) -> Result<(), String> {
    if !root.is_absolute() {
        return Err(tr!("production.04").into());
    }
    let weights = entries(profile)?;
    if let Some(source) = install_from {
        if !matches!(source, "official" | "hf-mirror") {
            return Err(tr!("production.05").into());
        }
        let mut pending = Vec::new();
        for e in &weights {
            let c = check(root, e);
            match c.status {
                "verified" => (),
                "missing" => {
                    let mut e = e.clone();
                    if source == "hf-mirror" {
                        let path = e
                            .url
                            .strip_prefix("https://huggingface.co/")
                            .ok_or(tr!("production.06"))?;
                        e.url = format!("https://hf-mirror.com/{path}");
                    }
                    pending.push(e)
                }
                _ => return Err(tr!("production.07", e.path, c.status)),
            }
        }
        if !pending.is_empty() {
            let last = std::cell::RefCell::new(String::new());
            let msg = download::transfer(root, &pending, &AtomicBool::new(false), &|s| {
                if *last.borrow() != s.text {
                    eprintln!("{}", s.text);
                    last.replace(s.text);
                }
            })?;
            eprintln!("{msg}");
        }
        return Ok(());
    }
    let files: Vec<_> = weights.iter().map(|e| check(root, e)).collect();
    let verified = files.iter().all(|f| f.status == "verified");
    println!(
        "{}",
        serde_json::json!({"profile":profile,"root":root,"verified":verified,"files":files})
    );
    if verified {
        Ok(())
    } else {
        Err(tr!("production.08").into())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn profiles_do_not_substitute_or_duplicate() {
        assert!(entries("fast").is_err());
        assert_eq!(
            entries("fasth3")
                .unwrap()
                .iter()
                .map(|e| e.path.as_str())
                .collect::<Vec<_>>(),
            [TE, AV, VV, FL, FAST]
        );
        let all = entries("all").unwrap();
        assert_eq!(all.len(), 6);
        assert_eq!(all.iter().map(|e| e.bytes).sum::<u64>(), 93_455_421_136);
        for (profile, dit) in [("h3", FL), ("swap", VIGGLE), ("edit", VIGGLE_EDIT)] {
            let paths: Vec<_> = entries(profile)
                .unwrap()
                .into_iter()
                .map(|e| e.path)
                .collect();
            assert_eq!(paths, [TE, AV, VV, dit]);
        }
    }
    #[test]
    fn validate_bytes_not_names() {
        let dir = std::env::temp_dir().join(format!("metis digest {}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let e = Entry {
            path: "x".into(),
            bytes: 3,
            sha256: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad".into(),
            url: String::new(),
        };
        assert_eq!(check(&dir, &e).status, "missing");
        for (data, status) in [
            ("a", "wrong_size"),
            ("bad", "wrong_sha256"),
            ("abc", "verified"),
        ] {
            std::fs::write(dir.join("x"), data).unwrap();
            assert_eq!(check(&dir, &e).status, status);
        }
        std::fs::remove_dir_all(dir).unwrap();
    }
}
