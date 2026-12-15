//! Validate the container before queueing an imported RefMod or publishing a compiled one.
use serde::Deserialize;
use serde_json::Value;
use std::{fs::File, io::Read, path::Path};
#[derive(Deserialize)]
struct Latent {
    dtype: String,
    shape: Vec<u64>,
    data_offsets: [u64; 2],
}
fn retention(m: &Value) -> Option<f32> {
    let Some(v) = m.get("refmod_config") else {
        return Some(1.);
    };
    let decoded;
    let cfg = if let Some(s) = v.as_str() {
        decoded = serde_json::from_str::<Value>(s).ok()?;
        &decoded
    } else {
        v
    };
    if cfg.as_object()?.keys().any(|key| key != "retention") {
        return None;
    }
    let Some(value) = cfg.get("retention") else {
        return Some(1.);
    };
    // Match the Metal adapter's f32 retention and preset values.
    let weight = match value.as_str() {
        Some("fully_preserved") => 1.,
        Some("partially_preserved") => 0.7,
        Some("attribute_transfer") => 0.4,
        Some("weak_reference") => 0.15,
        _ => value.as_f64()? as f32,
    };
    (0.0..=1.).contains(&weight).then_some(weight)
}
pub fn check(p: &Path) -> Result<(), String> {
    active_members(p, 100).map(|_| ())
}

pub(crate) fn active_members(p: &Path, strength: u32) -> Result<usize, String> {
    let fail = || tr!("refmod.01").to_string();
    let mut f = File::open(p).map_err(|e| e.to_string())?;
    let size = f.metadata().map_err(|e| e.to_string())?.len();
    let mut n = [0; 8];
    f.read_exact(&mut n).map_err(|_| fail())?;
    let n = u64::from_le_bytes(n);
    if n > 65536 || size > 256 * 1024 * 1024 || size < 8 + n {
        return Err(fail());
    }
    let mut bytes = vec![0; n as usize];
    f.read_exact(&mut bytes).map_err(|_| fail())?;
    let h: serde_json::Map<String, Value> = serde_json::from_slice(&bytes).map_err(|_| fail())?;
    let m: Value = serde_json::from_str(
        h.get("__metadata__")
            .and_then(|v| {
                v["refmod_meta"]
                    .as_str()
                    .or_else(|| v["audio_refmod_meta"].as_str())
            })
            .ok_or_else(fail)?,
    )
    .map_err(|_| fail())?;
    if m["kind"] == "bundle" && m.get("refmod_config").is_some() {
        return Err(fail());
    }
    let members: Vec<_> = match (m["_format_version"].as_u64(), m["kind"].as_str()) {
        (Some(4), _) => vec![("latent".to_owned(), &m)],
        (Some(5), Some("bundle")) => m["members"]
            .as_array()
            .filter(|v| (1..=9).contains(&v.len()))
            .ok_or_else(fail)?
            .iter()
            .enumerate()
            .map(|(i, v)| (format!("ref_{i}"), v))
            .collect(),
        _ => return Err(fail()),
    };
    if h.len() != members.len() + 1 {
        return Err(fail());
    }
    let mut ranges = vec![];
    let mut active = 0;
    for (name, m) in members {
        let weight = strength as f32 / 100. * retention(m).ok_or_else(fail)?;
        if weight > 0. {
            active += 1;
        }
        let t: Latent =
            serde_json::from_value(h.get(&name).ok_or_else(fail)?.clone()).map_err(|_| fail())?;
        let kind = m["kind"].as_str();
        match (kind, t.shape.as_slice()) {
            (Some("image" | "video"), [1, 24, time, y, x])
                if (1..=302).contains(time)
                    && (2..=512).contains(x)
                    && (2..=512).contains(y)
                    && x % 2 == 0
                    && y % 2 == 0
                    && (kind != Some("image") || *time == 1) => {}
            (Some("audio"), [1, 32, 2, time]) if (1..=12000).contains(time) => (),
            _ => return Err(fail()),
        }
        let width = match t.dtype.as_str() {
            "F32" => 4,
            "F16" | "BF16" => 2,
            _ => return Err(fail()),
        };
        let [lo, hi] = t.data_offsets;
        if hi.checked_sub(lo) != Some(t.shape.iter().product::<u64>() * width) {
            return Err(fail());
        }
        ranges.push((lo, hi));
    }
    ranges.sort_unstable();
    let mut end = 0;
    for (lo, hi) in ranges {
        if lo != end {
            return Err(fail());
        }
        end = hi
    }
    if end != size - 8 - n {
        return Err(fail());
    }
    Ok(active)
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn check_bundle_offsets_and_kind() {
        let p = std::env::temp_dir().join(format!("metis-mod-{}", std::process::id()));
        let mut h = json!({"__metadata__":{"refmod_meta":json!({"_format_version":5,"kind":"bundle","members":[{"kind":"image"},{"kind":"audio"}]}).to_string()},"ref_0":{"shape":[1,24,1,2,2],"dtype":"BF16","data_offsets":[0,192]},"ref_1":{"shape":[1,32,2,1],"dtype":"F32","data_offsets":[192,448]}});
        let write = |h: &Value| {
            let hdr = serde_json::to_vec(h).unwrap();
            let mut b = (hdr.len() as u64).to_le_bytes().to_vec();
            b.extend(hdr);
            b.extend([0; 448]);
            std::fs::write(&p, b).unwrap();
        };
        write(&h);
        assert!(check(&p).is_ok());
        h["ref_1"]["data_offsets"] = json!([191, 447]);
        write(&h);
        assert!(check(&p).is_err());
        std::fs::remove_file(p).unwrap();
    }
}
