// A shot board persists real parameter snapshots. It does not infer continuity or stitch shots.
use crate::model::Request;
use std::path::Path;
pub fn load(dir: &Path) -> Result<Vec<Request>, String> {
    Ok(crate::storage::read_json(&dir.join("storyboard.json"))?.unwrap_or_default())
}
/// Derive the next storyboard from a snapshot, validate it and persist it.
pub fn apply(
    dir: &Path,
    shots: &[Request],
    f: impl FnOnce(&mut Vec<Request>),
) -> Result<Vec<Request>, String> {
    // Never replace an unreadable existing storyboard with an empty draft.
    if dir.join("storyboard.json").exists() {
        load(dir)?;
    }
    let mut next = shots.to_vec();
    f(&mut next);
    if next.len() > 64 {
        return Err(tr!("board.01").into());
    }
    crate::storage::write_json(dir, "storyboard", &next)?;
    Ok(next)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn persists_order_and_rejects_oversize_without_truncating() {
        let dir = std::env::temp_dir().join(format!("metis-board-test-{}", std::process::id()));
        let mut v: Vec<Request> = vec![];
        v = apply(&dir, &v, |v| {
            for p in ["first", "second"] {
                v.push(Request {
                    prompt: p.into(),
                    ..Default::default()
                })
            }
        })
        .unwrap();
        v = apply(&dir, &v, |v| v.swap(0, 1)).unwrap();
        assert_eq!(load(&dir).unwrap()[0].prompt, "second");
        assert!(apply(&dir, &v, |v| v.resize(65, Request::default())).is_err());
        assert_eq!(load(&dir).unwrap().len(), 2);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
