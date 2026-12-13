//! Weighted v4 members and ordered v5 bundles. No LoRA training or retention curves.
use mmh3_core::{
    dit::inputs::Reference,
    json,
    safetensors::{SafeTensors, write_f32},
    tensor::Tensor,
};
use std::{error::Error, path::Path};
type Result<T> = std::result::Result<T, Box<dyn Error>>;
const MAX_MEMBERS: usize = 9;
fn read_item(
    f: &SafeTensors,
    name: &str,
    m: &json::Value,
    strength: f32,
) -> Result<Option<Reference>> {
    let weight = strength * crate::metis_refstrength::retention(m)?;
    let t = f.get(name).ok_or("missing RefMod tensor")?;
    let kind = m.get("kind").and_then(json::Value::as_str);
    match (kind, t.shape.as_slice()) {
        (Some("image" | "video"), [1, 24, time, h, w])
            if *time > 0
                && *time <= 302
                && *h > 0
                && *w > 0
                && *h <= 512
                && *w <= 512
                && h % 2 == 0
                && w % 2 == 0
                && (kind != Some("image") || *time == 1) =>
        {
            ()
        }
        (Some("audio"), [1, 32, 2, time]) if *time > 0 && *time <= 12000 => (),
        _ => return Err("invalid RefMod kind or grid".into()),
    }
    let mut z = Tensor::load(f, t)?;
    if !z.data.iter().all(|v| v.is_finite()) {
        return Err("non-finite RefMod".into());
    }
    z.shape.remove(0);
    if weight == 0. {
        return Ok(None);
    }
    crate::metis_refstrength::weaken(&mut z, weight, kind == Some("audio"));
    Ok(Some(match kind {
        Some("image") => Reference::Picture(z),
        Some("video") => Reference::Video {
            video: z,
            audio: None,
        },
        _ => Reference::Audio(z),
    }))
}
pub fn read(path: &Path, strength: f32) -> Result<Vec<Reference>> {
    if std::fs::metadata(path)?.len() > 256 * 1024 * 1024 {
        return Err("RefMod exceeds 256 MiB".into());
    }
    let f = SafeTensors::open(path)?;
    let m = json::parse(
        &f.metadata()
            .iter()
            .find(|(k, _)| k == "refmod_meta" || k == "audio_refmod_meta")
            .ok_or("missing refmod_meta")?
            .1,
    )?;
    match m.get("_format_version").and_then(json::Value::as_u64) {
        Some(4) if f.tensors().len() == 1 => {
            Ok(read_item(&f, "latent", &m, strength)?.into_iter().collect())
        }
        Some(5)
            if m.get("kind").and_then(json::Value::as_str) == Some("bundle")
                && m.get("refmod_config").is_none() =>
        {
            let items = m
                .get("members")
                .and_then(json::Value::as_array)
                .ok_or("missing members")?;
            if !(1..=MAX_MEMBERS).contains(&items.len()) || f.tensors().len() != items.len() {
                return Err("invalid bundle count".into());
            }
            items
                .iter()
                .enumerate()
                .map(|(i, m)| read_item(&f, &format!("ref_{i}"), m, strength))
                .filter_map(Result::transpose)
                .collect()
        }
        _ => Err("unsupported RefMod".into()),
    }
}
pub fn cli(args: &[String]) -> Result<()> {
    use mmh3_metal::video_encoder::{
        DEFAULT_TILE_OVERLAP_MIN, DEFAULT_TILE_SIZE, MetalVideoEncoder, Temporal,
    };
    if let [cmd, p] = args
        && cmd == "inspect"
    {
        let refs = read(Path::new(p), 1.)?;
        println!("RefMod · {} member(s)", refs.len());
        for r in refs {
            println!("{:?}", r.video().or(r.audio()).unwrap().shape)
        }
        return Ok(());
    }
    let opts = crate::cli::parse_options(
        args,
        &["models", "reference", "out", "retention"],
        &[],
        "metis-refmod --models DIR --reference FILE [--reference FILE] --out FILE",
    )?;
    let retention = crate::cli::option_float(&opts, "retention", 1.)?;
    if !(0.0..=1.0).contains(&retention) {
        return Err("invalid retention".into());
    }
    let paths = crate::cli::option_values(args, "reference");
    let out = Path::new(opts.get("out").ok_or("missing --out")?);
    if !(1..=MAX_MEMBERS).contains(&paths.len()) || out.exists() {
        return Err("expected 1..9 inputs and a new output".into());
    }
    let vae = crate::models::video_vae_path(&opts)?;
    let mut img_encoder = None;
    let mut items = vec![];
    let mut metas = vec![];
    let mut bytes = 0;
    for p in paths {
        let path = Path::new(p);
        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let (kind, z) = match ext.as_str() {
            "png" | "jpg" | "jpeg" => {
                if img_encoder.is_none() {
                    img_encoder = Some(MetalVideoEncoder::load(
                        &SafeTensors::open(Path::new(&vae))?,
                        Temporal::Frame,
                        DEFAULT_TILE_SIZE,
                        DEFAULT_TILE_OVERLAP_MIN,
                    )?)
                }
                let picture = crate::pictures::load_picture(path)?;
                let (w, h) =
                    mmh3_core::picture::reference_size(picture.width, picture.height, 1024, 1024);
                if w > 8192 || h > 8192 {
                    return Err("unsupported image aspect ratio".into());
                }
                (
                    "image",
                    img_encoder
                        .as_ref()
                        .unwrap()
                        .encode_picture(&picture.resize(w, h).to_tensor())?
                        .mean_latent(),
                )
            }
            "mp4" => {
                let f = mmh3_input::mp4::Mp4File::open(path)?;
                let n = f.track().samples.len();
                if !(5..=124).contains(&n) || (n - 5) % 17 != 0 {
                    return Err("video RefMod expects 5..124 frames on H3 grid; trim first".into());
                }
                let clip = crate::video::load_clip(path, n)?;
                if clip.frames.shape[0] != n {
                    return Err("short decode".into());
                }
                let enc = MetalVideoEncoder::load(
                    &SafeTensors::open(Path::new(&vae))?,
                    Temporal::Clip,
                    DEFAULT_TILE_SIZE,
                    DEFAULT_TILE_OVERLAP_MIN,
                )?;
                ("video", enc.encode_clip(&clip.frames)?.mean_latent())
            }
            "wav" | "mp3" | "flac" | "aac" | "m4a" | "ogg" => {
                let wave = crate::audio::load_audio(path)?;
                if wave.shape[1] > 32000 * 300 {
                    return Err("audio RefMod exceeds five minutes".into());
                }
                let av =
                    crate::models::option_path(&opts, "audio-vae", crate::models::AUDIO_VAE_FILE)?;
                let enc = mmh3_metal::audio_encoder::MetalAudioEncoder::load(
                    &SafeTensors::open(Path::new(&av))?,
                    "",
                )?;
                ("audio", enc.encode(&wave)?)
            }
            _ => return Err("unsupported RefMod source".into()),
        };
        bytes += z.data.len() * 4;
        if bytes + 65536 > 256 * 1024 * 1024 {
            return Err("RefMod exceeds size limit".into());
        }
        let name = json::quote(
            path.file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("reference"),
        );
        let cfg = if retention == 1. {
            String::new()
        } else {
            format!(r#","refmod_config":{{"retention":{retention}}}"#)
        };
        metas.push(format!(
            r#"{{"_format_version":4,"kind":"{kind}","mode":"encode","name":{name}{cfg}}}"#
        ));
        let mut shape = vec![1];
        shape.extend(z.shape);
        items.push((shape, z.data));
    }
    let bundle = items.len() > 1;
    let meta = if bundle {
        format!(
            r#"{{"_format_version":5,"kind":"bundle","name":"Metis","members":[{}]}}"#,
            metas.join(",")
        )
    } else {
        metas.remove(0)
    };
    let names: Vec<_> = (0..items.len())
        .map(|i| {
            if bundle {
                format!("ref_{i}")
            } else {
                "latent".into()
            }
        })
        .collect();
    let tensors: Vec<_> = names
        .iter()
        .zip(&items)
        .map(|(n, (s, d))| (n.as_str(), s.as_slice(), d.as_slice()))
        .collect();
    write_f32(out, &tensors, &[("refmod_meta", &meta)])?;
    drop(items);
    read(out, 1.)?;
    Ok(())
}
