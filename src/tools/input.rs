use crate::model::Request;
use std::path::Path;

pub fn file(p: &Path) -> bool {
    p.metadata().is_ok_and(|m| m.is_file() && m.len() > 0)
}

pub(crate) fn input<'a>(
    p: Option<&'a Path>,
    extensions: &[&str],
    name: &str,
) -> Result<&'a Path, String> {
    p.filter(|p| {
        p.is_absolute()
            && file(p)
            && p.extension()
                .and_then(|v| v.to_str())
                .is_some_and(|e| extensions.iter().any(|ext| e.eq_ignore_ascii_case(ext)))
    })
    .ok_or_else(|| tr!("advanced.02", @name = name, extensions.join(" / ")))
}

pub fn source(r: &Request) -> Result<&Path, String> {
    input(
        r.advanced.source.as_deref(),
        if r.mode.upscale() || r.mode == crate::model::Mode::Repaint {
            &["mp4", "mov", "m4v", "png", "jpg", "jpeg"]
        } else {
            &["mp4", "mov", "m4v"]
        },
        tr!("advanced.03"),
    )
}

pub fn mask(r: &Request) -> Result<&Path, String> {
    input(
        r.advanced.mask.as_deref(),
        &["png", "jpg", "jpeg", "mp4", "mov", "m4v"],
        tr!("advanced.04"),
    )
}

pub(crate) fn is_image_path(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ["png", "jpg", "jpeg"].contains(&ext.to_ascii_lowercase().as_str()))
}

#[cfg(test)]
mod tests {
    use super::{file, input};
    use std::path::Path;

    #[test]
    fn input_requires_absolute_nonempty_file_and_matching_extension() {
        let path = std::env::temp_dir().join(format!("metis-input-{}.MP4", std::process::id()));
        std::fs::File::create_new(&path).unwrap();
        assert!(!file(&path));
        assert!(input(Some(&path), &["mp4"], "video").is_err());
        std::fs::write(&path, b"x").unwrap();
        assert_eq!(input(Some(&path), &["mp4"], "video").unwrap(), path);
        assert!(input(Some(&path), &["mov"], "video").is_err());
        assert!(!file(path.parent().unwrap()));
        assert!(
            input(
                Some(Path::new("tests/fixtures/av64.mp4")),
                &["mp4"],
                "video"
            )
            .is_err()
        );
        std::fs::remove_file(path).unwrap();
    }
}
