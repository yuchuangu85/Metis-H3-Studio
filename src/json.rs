//! Raw crash-safe JSON persistence without UI or localization dependencies.
use serde::{Serialize, de::DeserializeOwned};
use std::{
    fs::{self, File},
    io::{BufReader, BufWriter, Read, Write},
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
};

#[cfg(test)]
thread_local! {
    static FAIL_SYNC: std::cell::Cell<Option<&'static str>> = const { std::cell::Cell::new(None) };
}

#[cfg(test)]
pub(crate) fn fail_next_sync(name: &'static str) {
    FAIL_SYNC.set(Some(name));
}

pub(crate) fn write_json<T: Serialize + ?Sized>(
    dir: &Path,
    name: &str,
    value: &T,
) -> Result<(), String> {
    // The rename is the commit point. Returning an ordinary error afterward
    // would let callers roll back memory while the new file is already visible.
    if let Durability::Unconfirmed(e) = commit_json(dir, name, value)? {
        eprintln!("Metis H3 Studio: {name}.json committed, directory sync failed: {e}");
    }
    Ok(())
}

#[must_use]
pub(crate) enum Durability {
    Synced,
    Unconfirmed(std::io::Error),
}

pub(crate) fn commit_json<T: Serialize + ?Sized>(
    dir: &Path,
    name: &str,
    value: &T,
) -> Result<Durability, String> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    // Unique per writer so a leftover from a crashed write can never be reused.
    let tmp = dir.join(format!(
        ".{name}.{}.{}.new",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let result = (|| {
        let f = File::create(&tmp).map_err(|e| e.to_string())?;
        let mut writer = BufWriter::with_capacity(128 * 1024, f);
        serde_json::to_writer_pretty(&mut writer, value).map_err(|e| e.to_string())?;
        writer.write_all(b"\n").map_err(|e| e.to_string())?;
        // Propagate buffered write failures before syncing or publishing.
        let f = writer.into_inner().map_err(|e| e.to_string())?;
        f.sync_all().map_err(|e| e.to_string())?;
        drop(f);
        fs::rename(&tmp, dir.join(format!("{name}.json"))).map_err(|e| e.to_string())
    })();
    if let Err(e) = result {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    #[cfg(test)]
    if FAIL_SYNC.get() == Some(name) {
        FAIL_SYNC.set(None);
        return Ok(Durability::Unconfirmed(std::io::Error::other(
            "injected directory sync failure",
        )));
    }
    // Make the rename itself durable across a power loss.
    Ok(match File::open(dir).and_then(|d| d.sync_all()) {
        Ok(()) => Durability::Synced,
        Err(e) => Durability::Unconfirmed(e),
    })
}

pub(crate) fn read_json<T: DeserializeOwned>(p: &Path) -> Result<Option<T>, String> {
    let f = match File::open(p) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.to_string()),
    };
    // Slice parsing skips the per-byte I/O adapter. Never allocate another
    // full history for large files, even if a file grows after metadata().
    const SLICE_LIMIT: u64 = 2 * 1024 * 1024;
    let len = f.metadata().map_err(|e| e.to_string())?.len();
    let value = if len <= SLICE_LIMIT {
        let mut bytes = Vec::with_capacity(len as usize + 1);
        f.take(len + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        if bytes.len() as u64 > len {
            return Err("JSON file grew while reading".into());
        }
        serde_json::from_slice(&bytes)
    } else {
        serde_json::from_reader(BufReader::with_capacity(64 * 1024, f))
    };
    value.map(Some).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buffered_json_preserves_pretty_format_and_cleans_up_on_serialization_error() {
        let dir = std::env::temp_dir().join(format!("metis-json-buffer-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let value = vec!["行".repeat(750_000), "last".into()];
        write_json(&dir, "data", &value).unwrap();
        let mut expected = serde_json::to_vec_pretty(&value).unwrap();
        expected.push(b'\n');
        let path = dir.join("data.json");
        assert_eq!(fs::read(&path).unwrap(), expected);
        assert_eq!(read_json::<Vec<String>>(&path).unwrap().unwrap(), value);
        // A non-stringifiable key fails after part of the new record has been written.
        let invalid = std::collections::HashMap::from([((0, 1), 2)]);
        assert!(write_json(&dir, "data", &(value, invalid)).is_err());
        assert_eq!(fs::read(&path).unwrap(), expected);
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn concurrent_json_writes_stay_atomic_and_clean() {
        let dir = std::env::temp_dir().join(format!("metis-json-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let workers: Vec<_> = (0..4)
            .map(|worker| {
                let dir = dir.clone();
                std::thread::spawn(move || {
                    for n in 0..25 {
                        write_json(&dir, "shared", &(worker * 1000 + n)).unwrap();
                    }
                })
            })
            .collect();
        for worker in workers {
            worker.join().unwrap();
        }
        let _: i32 = read_json(&dir.join("shared.json")).unwrap().unwrap();
        let leftovers = fs::read_dir(&dir)
            .unwrap()
            .filter_map(Result::ok)
            .filter(|entry| entry.file_name().to_string_lossy().ends_with(".new"))
            .count();
        assert_eq!(leftovers, 0);
        fs::remove_dir_all(dir).unwrap();
    }
}
