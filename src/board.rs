// A shot board persists real parameter snapshots. It does not infer continuity or stitch shots.
use crate::model::{Mode, ModelFamily, Request};
use std::path::{Path, PathBuf};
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

/// Find the completed `Mode::Image` output generated for exactly this shot.
/// Matching the whole request avoids reusing the same prompt at a different
/// seed, size, reference set or family.
pub fn matching_keyframe<'a>(
    shot: &Request,
    candidates: impl IntoIterator<Item = (&'a Request, &'a Path)>,
    available: impl Fn(&Path) -> bool,
) -> Option<&'a Path> {
    if shot.mode != Mode::Image || shot.prompt.trim().is_empty() {
        return None;
    }
    candidates
        .into_iter()
        .find(|(candidate, output)| *candidate == shot && available(output))
        .map(|(_, output)| output)
}

/// Convert a keyframe `Mode::Image` shot into a `Mode::FirstLast` video shot.
/// Returns `None` if the shot is not `Mode::Image` or has no keyframe path.
pub fn image_shot_to_video(shot: &Request, keyframe: Option<PathBuf>) -> Option<Request> {
    if shot.mode != Mode::Image {
        return None;
    }
    let first = keyframe?;
    let mut next = shot.clone();
    next.mode = Mode::FirstLast;
    next.first = Some(first);
    next.last = None;
    next.references.clear();
    next.steps = next.mode.recipe_steps(next.fast);
    next.advanced.draft_steps = 0;
    Some(next)
}

/// Mount a compiled RefMod onto compatible H3 video shots for cross-shot consistency.
pub fn apply_refmod_to_shots(shots: &mut [Request], refmod: &Path) -> usize {
    let mut updated = 0;
    for shot in shots.iter_mut() {
        if shot.family != ModelFamily::H3
            || !matches!(
                shot.mode,
                Mode::TextVideo
                    | Mode::FirstLast
                    | Mode::Reference
                    | Mode::LongClip
                    | Mode::RefModVideo
            )
        {
            continue;
        }
        // RefMod renders directly on the sampling grid, without the timed delivery crop.
        let (canvas, frames) = if let Some(seconds) = shot.advanced.duration_seconds {
            let Some((canvas, _)) = crate::timed::sizes_for_output(shot.width, shot.height) else {
                continue;
            };
            (canvas, seconds.saturating_mul(24))
        } else {
            ((shot.width, shot.height), shot.frames)
        };
        let timeline_prompt =
            crate::timeline::parse(&shot.prompt).is_ok_and(|shots| !shots.is_empty());
        if frames > 1025
            || shot.prompt.trim().is_empty()
            || shot.prompt.contains("||")
            || timeline_prompt
        {
            continue;
        }
        shot.mode = Mode::RefModVideo;
        shot.first = None;
        shot.last = None;
        shot.references.clear();
        shot.fast = false;
        shot.advanced.pih3_dwd = false;
        shot.advanced.fasth3_v2 = false;
        shot.advanced.source = Some(refmod.to_path_buf());
        shot.advanced.duration_seconds = None;
        shot.advanced.draft_steps = 0;
        shot.advanced.sol_turbo = false;
        shot.advanced.mask = None;
        shot.advanced.facefix = false;
        shot.advanced.viggle_edit = false;
        shot.advanced.pins.clear();
        shot.advanced.joint_window = false;
        (shot.width, shot.height) = canvas;
        shot.frames = h3_frames(frames);
        updated += 1;
    }
    updated
}

fn h3_frames(frames: u32) -> u32 {
    let frames = frames.max(5);
    let steps = frames.saturating_sub(5).div_ceil(17);
    5 + steps * 17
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

    #[test]
    fn converts_image_shots_to_first_last_video_with_matching_keyframe() {
        let mut img_shot = Request {
            mode: Mode::Image,
            prompt: "hero stands on roof".into(),
            steps: Mode::Image.default_steps(),
            seed: 7,
            ..Default::default()
        };
        img_shot.advanced.draft_steps = 2;
        assert!(image_shot_to_video(&img_shot, None).is_none());

        let fallback = Request {
            seed: 1,
            ..img_shot.clone()
        };
        let exact = img_shot.clone();
        let fallback_path = PathBuf::from("/tmp/fallback.png");
        let exact_path = PathBuf::from("/tmp/exact.png");
        let found = matching_keyframe(
            &img_shot,
            [
                (&fallback, fallback_path.as_path()),
                (&exact, exact_path.as_path()),
            ],
            |_| true,
        );
        assert_eq!(found, Some(exact_path.as_path()));
        let different_size = Request {
            width: img_shot.width + 32,
            ..img_shot.clone()
        };
        assert!(
            matching_keyframe(
                &img_shot,
                [(&different_size, fallback_path.as_path())],
                |_| panic!("do not probe unrelated files")
            )
            .is_none()
        );

        let video = image_shot_to_video(&img_shot, found.map(Path::to_path_buf)).unwrap();
        assert_eq!(video.mode, Mode::FirstLast);
        assert_eq!(video.first.as_deref(), Some(exact_path.as_path()));
        assert!(video.last.is_none());
        assert!(video.references.is_empty());
        assert_eq!(video.steps, Mode::FirstLast.default_steps());
        assert_eq!(video.advanced.draft_steps, 0);
        assert!(image_shot_to_video(&video, Some(exact_path)).is_none());
    }

    #[test]
    fn mounts_refmod_only_on_compatible_h3_video_shots() {
        let img = Request {
            mode: Mode::Image,
            prompt: "keep image".into(),
            ..Default::default()
        };
        let ltx = Request {
            mode: Mode::TextVideo,
            family: ModelFamily::LtxVideo,
            prompt: "keep ltx".into(),
            ..Default::default()
        };
        let mut h3 = Request {
            mode: Mode::FirstLast,
            prompt: "animate hero".into(),
            first: Some(PathBuf::from("/tmp/first.png")),
            fast: true,
            ..Default::default()
        };
        h3.advanced.duration_seconds = Some(5);
        h3.advanced.draft_steps = 2;
        h3.frames = 120;

        let mut shots = vec![img, ltx, h3];
        let mod_path = Path::new("/tmp/hero.safetensors");
        assert_eq!(apply_refmod_to_shots(&mut shots, mod_path), 1);
        assert_eq!(shots[0].mode, Mode::Image);
        assert_eq!(shots[1].family, ModelFamily::LtxVideo);
        assert_eq!(shots[1].mode, Mode::TextVideo);
        assert_eq!(shots[2].mode, Mode::RefModVideo);
        assert_eq!(shots[2].advanced.source.as_deref(), Some(mod_path));
        assert!(shots[2].first.is_none());
        assert!(!shots[2].fast);
        assert_eq!(shots[2].advanced.duration_seconds, None);
        assert_eq!(shots[2].advanced.draft_steps, 0);
        assert_eq!(shots[2].frames, 124);
    }
}
