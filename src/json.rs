//! Raw crash-safe JSON persistence without UI or localization dependencies.
use serde::{Serialize, de::DeserializeOwned};
use std::{
    fs::{self, File},
    io::Write,
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
};

pub(crate) fn write_json<T: Serialize + ?Sized>(
    dir: &Path,
    name: &str,
    value: &T,
) -> Result<(), String> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    // Unique per writer so a leftover from a crashed write can never be reused.
    let tmp = dir.join(format!(
        ".{name}.{}.{}.new",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let result = (|| {
        let mut f = File::create(&tmp).map_err(|e| e.to_string())?;
        serde_json::to_writer_pretty(&mut f, value).map_err(|e| e.to_string())?;
        f.write_all(b"\n").map_err(|e| e.to_string())?;
        f.sync_all().map_err(|e| e.to_string())?;
        drop(f);
        fs::rename(&tmp, dir.join(format!("{name}.json"))).map_err(|e| e.to_string())
    })();
    if let Err(e) = result {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    // Make the rename itself durable across a power loss.
    File::open(dir)
        .and_then(|d| d.sync_all())
        .map_err(|e| e.to_string())
}

pub(crate) fn read_json<T: DeserializeOwned>(p: &Path) -> Result<Option<T>, String> {
    match File::open(p) {
        Ok(f) => serde_json::from_reader(f)
            .map(Some)
            .map_err(|e| e.to_string()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
