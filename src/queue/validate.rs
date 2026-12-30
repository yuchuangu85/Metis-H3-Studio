use super::*;

pub(super) fn generated_video(r: &Request) -> bool {
    !r.mode.upscale() && r.mode != Mode::RefModBake && !backend::image_output(r)
}

pub(super) fn validate_output(
    r: &Request,
    path: &Path,
    poster: Option<&Path>,
    fresh: bool,
) -> Result<(), String> {
    if r.mode == Mode::RefModBake {
        return crate::refmod::check(path);
    }
    let sr = r.mode.upscale();
    // Already-published upscales may outlive their inputs. Their original
    // dimensions were checked by the workflow before publication.
    let (w, h) = if sr {
        if fresh {
            crate::upscale::dimensions(r)?
        } else {
            (0, 0)
        }
    } else if r.advanced.post_upscale.is_some() {
        crate::upscale::scaled_size(r.width, r.height, r.advanced.scale)?
    } else {
        (r.width, r.height)
    };
    let image = backend::image_output(r);
    let audio = !sr && !image && r.family.has_audio();
    crate::media::validate(path, image, audio, w, h, poster)?;
    // Older installations can recover previously published files without ffprobe.
    if generated_video(r) && (fresh || crate::tools::local_tool("ffprobe").is_ok()) {
        let mut expected = r.clone();
        expected.width = w;
        expected.height = h;
        crate::tools::inspect(path, &expected, r.family.has_audio())?;
    }
    Ok(())
}
