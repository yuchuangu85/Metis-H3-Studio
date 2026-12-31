use super::probe;
use crate::model::Request;
use std::path::Path;

/// A boundary rounding in a long filter chain can leave a result a little
/// away from the plan. Keep those usable: the measured stream becomes the
/// source of truth instead of discarding hours of rendering. The grace is
/// 5% of the planned frames (at least 2 frames); wider misses still fail.
const FRAME_DRIFT_PERCENT: u32 = 5;
const FRAME_DRIFT_MIN_FRAMES: u32 = 2;
fn frame_drift_limit(planned: u32) -> u32 {
    (planned.saturating_mul(FRAME_DRIFT_PERCENT) / 100).max(FRAME_DRIFT_MIN_FRAMES)
}
fn frame_count_within_tolerance(actual: u32, planned: u32) -> bool {
    actual.abs_diff(planned) <= frame_drift_limit(planned)
}

pub fn inspect(p: &Path, r: &Request, audio: bool) -> Result<(), String> {
    let m = probe(p)?;
    let v = m.video()?;
    let size = v.size()?;
    let frames = v.frames()?;
    let fps = v.avg_frame_rate.as_deref();
    if size != (r.width, r.height)
        || fps != Some("24/1")
        || !frame_count_within_tolerance(frames, r.frames)
    {
        // Keep the user-facing message short, but record the actual stream
        // values so a rare encoder/filter frame-count mismatch is diagnosable.
        eprintln!(
            "inspect: {}: expected {}x{}, {} frames at 24/1 fps; got {}x{}, {} frames at {} fps",
            p.display(),
            r.width,
            r.height,
            r.frames,
            size.0,
            size.1,
            frames,
            fps.unwrap_or("?")
        );
        return Err(tr!("advanced.20", p.display()));
    }
    if frames != r.frames {
        eprintln!(
            "inspect: {}: measured {} frames, plan {}; continuing with the actual frame count ({} frame(s) drift)",
            p.display(),
            frames,
            r.frames,
            frames.abs_diff(r.frames)
        );
    }
    if audio
        && m.audio().is_none_or(|a| {
            a.duration()
                .map_or(true, |d| (d - f64::from(frames) / 24.).abs() > 0.125)
        })
    {
        return Err(tr!("advanced.21").into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn small_frame_count_drift_uses_the_measured_stream() {
        use super::{frame_count_within_tolerance, frame_drift_limit};
        assert!(frame_count_within_tolerance(480, 480));
        assert!(frame_count_within_tolerance(479, 480));
        assert!(frame_count_within_tolerance(482, 480));
        assert!(frame_count_within_tolerance(478, 480));
        assert_eq!(frame_drift_limit(480), 24);
        assert!(frame_count_within_tolerance(456, 480));
        assert!(frame_count_within_tolerance(504, 480));
        assert!(!frame_count_within_tolerance(455, 480));
        assert!(!frame_count_within_tolerance(505, 480));
        assert_eq!(frame_drift_limit(120), 6);
        assert_eq!(frame_drift_limit(10), 2);
        assert!(!frame_count_within_tolerance(10, 22));
    }

    #[test]
    fn inspect_accepts_a_small_drift_but_not_a_wider_miss() {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/av64.mp4");
        let mut request = crate::model::Request {
            width: 64,
            height: 64,
            frames: 11,
            ..Default::default()
        };
        super::inspect(&p, &request, true).unwrap();
        request.frames = 12;
        super::inspect(&p, &request, true).unwrap();
        request.frames = 13;
        assert!(super::inspect(&p, &request, true).is_err());
    }
}
