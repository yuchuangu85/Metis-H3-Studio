// A shot board persists real parameter snapshots. It does not infer continuity or stitch shots.
use crate::backend::Request;
use std::path::Path;
pub fn load(dir: &Path) -> Result<Vec<Request>, String> {
    Ok(crate::read_json(&dir.join("storyboard.json"))?.unwrap_or_default())
}
pub fn edit(
    dir: &Path,
    shots: &mut Vec<Request>,
    f: impl FnOnce(&mut Vec<Request>),
) -> Result<(), String> {
    // Never replace an unreadable existing storyboard with an empty draft.
    if dir.join("storyboard.json").exists() {
        load(dir)?;
    }
    let mut next = shots.clone();
    f(&mut next);
    if next.len() > 64 {
        return Err(tr!("board.01").into());
    }
    crate::write_json(dir, "storyboard", &next)?;
    *shots = next;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn persists_order_and_rejects_oversize_without_truncating() {
        let dir = std::env::temp_dir().join(format!("metis-board-test-{}", std::process::id()));
        let mut v = vec![];
        edit(&dir, &mut v, |v| {
            for p in ["first", "second"] {
                v.push(Request {
                    prompt: p.into(),
                    ..Default::default()
                })
            }
        })
        .unwrap();
        edit(&dir, &mut v, |v| v.swap(0, 1)).unwrap();
        assert_eq!(load(&dir).unwrap()[0].prompt, "second");
        assert!(edit(&dir, &mut v, |v| v.resize(65, Request::default())).is_err());
        assert_eq!(load(&dir).unwrap().len(), 2);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
