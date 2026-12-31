use super::*;

/// Return the LTX model bundle represented by a download batch, if any.
pub fn ltx_model_for_entries(entries: &[Entry]) -> Option<LtxModel> {
    ltx_models()
        .into_iter()
        .find(|model| entries_match_bundle(entries, &model.files))
}

fn entries_match_bundle(entries: &[Entry], files: &[Entry]) -> bool {
    !entries.is_empty()
        && entries.iter().all(|entry| {
            files.iter().any(|file| {
                file.path == entry.path && file.sha256 == entry.sha256 && file.bytes == entry.bytes
            })
        })
}

fn pack_entry<'a>(model: &'a LtxModel, name: &str) -> Option<&'a Entry> {
    model
        .files
        .iter()
        .find(|file| file.path.rsplit('/').next() == Some(name))
}

fn sha256_file(path: &Path) -> Option<String> {
    let output = Command::new("/usr/bin/shasum")
        .args(["-a", "256"])
        .arg(path)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    String::from_utf8_lossy(&output.stdout)
        .split_whitespace()
        .next()
        .map(str::to_owned)
}

/// Identify which LTX pack (Q4/Q8) a local directory holds. The transformer's
/// size is a cheap unique signal; tiny config checksums settle the rest only
/// when `verify_small` is set, so UI render passes never spawn `shasum`.
fn ltx_pack_for_dir(dir: &Path, verify_small: bool) -> Option<LtxModel> {
    let mut candidates: Vec<LtxModel> = ltx_models()
        .into_iter()
        .filter(|model| model.kind == LtxModelKind::Pack)
        .collect();
    if !dir.is_dir() {
        return None;
    }
    let transformer = "transformer-dev.safetensors";
    if let Ok(meta) = fs::metadata(dir.join(transformer))
        && meta.is_file()
    {
        candidates.retain(|pack| {
            pack_entry(pack, transformer).is_some_and(|entry| entry.bytes == meta.len())
        });
        if candidates.is_empty() {
            return None;
        }
        if candidates.len() == 1 {
            return candidates.into_iter().next();
        }
    }
    if verify_small {
        for name in ["quantize_config.json", "split_model.json"] {
            let path = dir.join(name);
            let Ok(meta) = fs::metadata(&path) else {
                continue;
            };
            if !meta.is_file() || meta.len() > (1 << 20) {
                continue;
            }
            let Some(hash) = sha256_file(&path) else {
                continue;
            };
            candidates
                .retain(|pack| pack_entry(pack, name).is_some_and(|entry| entry.sha256 == hash));
            if candidates.is_empty() {
                return None;
            }
            if candidates.len() == 1 {
                return candidates.into_iter().next();
            }
        }
    }
    if candidates.len() == 1 {
        return candidates.into_iter().next();
    }
    let name = dir.file_name()?.to_string_lossy().to_ascii_lowercase();
    for tag in ["q4", "q8"] {
        if !name.contains(tag) {
            continue;
        }
        let hinted: Vec<_> = candidates
            .iter()
            .filter(|pack| pack.id.to_ascii_lowercase().ends_with(&format!("-{tag}")))
            .cloned()
            .collect();
        if hinted.len() == 1 {
            return hinted.into_iter().next();
        }
    }
    None
}

/// Resolve the LTX pack for the configured model directory. Standard catalog
/// paths are known directly; a custom directory is identified by its contents
/// (never guessed as Q4 when ambiguous). An empty or brand-new directory
/// defaults to the recommended Q4 pack so the checklist can bootstrap it.
pub fn resolve_ltx_pack(models: &Path, selected: &Path, verify_small: bool) -> Option<LtxModel> {
    let packs: Vec<LtxModel> = ltx_models()
        .into_iter()
        .filter(|model| model.kind == LtxModelKind::Pack)
        .collect();
    if selected.as_os_str().is_empty() {
        return packs
            .iter()
            .find(|model| model.id == "ltx-2.3-mlx-q4")
            .cloned();
    }
    if let Some(pack) = packs
        .iter()
        .find(|model| selected == models.join("ltx").join(&model.id))
    {
        return Some(pack.clone());
    }
    if let Some(pack) = ltx_pack_for_dir(selected, verify_small) {
        return Some(pack);
    }
    let untouched = packs.iter().all(|pack| {
        pack.files.iter().all(|file| {
            file.path
                .rsplit('/')
                .next()
                .is_none_or(|name| !crate::backend::file(&selected.join(name)))
        })
    });
    if untouched {
        packs
            .iter()
            .find(|model| model.id == "ltx-2.3-mlx-q4")
            .cloned()
    } else {
        None
    }
}

/// Return the MLX model represented by a download batch, when the batch is an
/// exact model bundle. Notification downloads pass only entries, so the UI
/// uses this to recover the model directory after the transfer completes.
pub fn mlx_model_for_entries(entries: &[Entry]) -> Option<MlxModel> {
    mlx_models()
        .into_iter()
        .find(|model| entries_match_bundle(entries, &model.files))
}
