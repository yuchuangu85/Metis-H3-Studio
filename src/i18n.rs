//! Runtime catalogs are shipped as separate UTF-8 JSON files, not compiled into the binary.
use std::{
    collections::BTreeMap,
    env, fs,
    path::{Path, PathBuf},
    sync::{
        OnceLock,
        atomic::{AtomicUsize, Ordering},
    },
};
type Catalog = BTreeMap<String, String>;
static CATALOGS: OnceLock<Vec<(String, Catalog)>> = OnceLock::new();
static ACTIVE: AtomicUsize = AtomicUsize::new(0);
const DEFAULT: &str = "zh-Hans";
const FALLBACK: &str = "en";

fn resource_dir() -> PathBuf {
    if let Ok(exe) = env::current_exe()
        && let Some(contents) = exe.parent().and_then(Path::parent)
        && contents.file_name().is_some_and(|s| s == "Contents")
    {
        return contents.join("Resources/locales");
    }
    Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/locales")
}
fn catalogs() -> &'static [(String, Catalog)] {
    CATALOGS.get_or_init(|| {
        let mut result: Vec<_> = fs::read_dir(resource_dir())
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| {
                let path = entry.path();
                if path.extension()?.to_str()? != "json" {
                    return None;
                }
                let id = path.file_stem()?.to_str()?.to_owned();
                let data = fs::read_to_string(&path).ok()?;
                match serde_json::from_str::<Catalog>(&data) {
                    Ok(catalog) if catalog.contains_key("locale.name") => Some((id, catalog)),
                    _ => {
                        eprintln!("Invalid locale catalog: {}", path.display());
                        None
                    }
                }
            })
            .collect();
        result.sort_unstable_by(|a, b| a.0.cmp(&b.0));
        result
    })
}
fn index(id: &str) -> Option<usize> {
    catalogs()
        .iter()
        .position(|(key, _)| key.eq_ignore_ascii_case(id))
}
pub fn init(state: Option<&Path>) {
    let saved = state.and_then(|dir| {
        crate::json::read_json::<String>(&dir.join("locale.json"))
            .ok()
            .flatten()
    });
    let active = env::var("METIS_LOCALE")
        .ok()
        .as_deref()
        .and_then(index)
        .or_else(|| saved.as_deref().and_then(index))
        .or_else(|| index(DEFAULT))
        .or_else(|| index(FALLBACK))
        .unwrap_or(0);
    ACTIVE.store(active, Ordering::Relaxed);
}
pub fn current() -> &'static str {
    catalogs()
        .get(ACTIVE.load(Ordering::Relaxed))
        .map_or(DEFAULT, |(id, _)| id)
}
pub fn available() -> impl Iterator<Item = (&'static str, &'static str)> {
    catalogs()
        .iter()
        .map(|(id, messages)| (id.as_str(), messages["locale.name"].as_str()))
}
pub fn set(id: &str, state: &Path) -> Result<(), String> {
    let i = index(id).ok_or_else(|| lookup("locale.unsupported").to_string())?;
    crate::json::write_json(state, "locale", catalogs()[i].0.as_str())?;
    ACTIVE.store(i, Ordering::Relaxed);
    Ok(())
}
fn lookup_at(id: &str, key: &str) -> Option<&'static str> {
    catalogs().get(index(id)?)?.1.get(key).map(String::as_str)
}
pub fn lookup(key: &'static str) -> &'static str {
    lookup_at(current(), key)
        .or_else(|| lookup_at(FALLBACK, key))
        .or_else(|| lookup_at(DEFAULT, key))
        .unwrap_or(key)
}
pub fn format(key: &'static str, named: &[(&str, String)], positional: &[String]) -> String {
    interpolate(lookup(key), named, positional)
}
fn interpolate(template: &str, named: &[(&str, String)], positional: &[String]) -> String {
    let mut output = String::with_capacity(template.len());
    let mut rest = template;
    while let Some((prefix, next)) = rest.split_once('{') {
        output.push_str(prefix);
        let Some((arg, tail)) = next.split_once('}') else {
            output.push('{');
            output.push_str(next);
            return output;
        };
        let value = if let Ok(i) = arg.parse::<usize>() {
            positional.get(i)
        } else {
            named
                .iter()
                .find(|(name, _)| *name == arg)
                .map(|(_, value)| value)
        };
        if let Some(value) = value {
            output.push_str(value);
        } else {
            output.push('{');
            output.push_str(arg);
            output.push('}');
        }
        rest = tail;
    }
    output.push_str(rest);
    output
}

macro_rules! tr {
    ($key:expr $(,)?) => { $crate::i18n::lookup($key) };
    ($key:expr, $(@$name:ident = $value:expr,)* $($pos:expr),* $(,)?) => {
        $crate::i18n::format($key, &[$((stringify!($name), ($value).to_string())),*], &[$(($pos).to_string()),*])
    };
    ($key:expr, $(@$name:ident = $value:expr),+ $(,)?) => {
        $crate::i18n::format($key, &[$((stringify!($name), ($value).to_string())),+], &[])
    };
}
macro_rules! lprintln { ($($arg:tt)*) => { println!("{}",tr!($($arg)*)) }; }
macro_rules! leprintln { ($($arg:tt)*) => { eprintln!("{}",tr!($($arg)*)) }; }

impl crate::model::Mode {
    pub fn name(self) -> &'static str {
        match self {
            Self::TextVideo => tr!("mode.text_video"),
            Self::FirstLast => tr!("mode.first_last"),
            Self::Reference => tr!("mode.reference"),
            Self::Image => tr!("mode.image"),
            Self::ViggleSwap => tr!("mode.viggle"),
            Self::Replace => tr!("mode.replace"),
            Self::Repaint => tr!("mode.repaint"),
            Self::LongClip => tr!("mode.longclip"),
            Self::SeedVR2 => tr!("mode.seedvr2"),
            Self::RefModBake => tr!("mode.refmod_bake"),
            Self::RefModVideo => tr!("mode.refmod_video"),
            Self::RelayVSR => tr!("mode.relayvsr"),
        }
    }
}

impl crate::model::ModelFamily {
    pub fn name(self) -> &'static str {
        match self {
            Self::H3 => tr!("family.h3"),
            Self::LtxVideo => tr!("family.ltx_video"),
            Self::Wan22 => tr!("family.wan22"),
            Self::HunyuanVideo15 => tr!("family.hunyuan_video"),
        }
    }

    /// Short numeric resolution limit shown beside the output size controls.
    pub fn resolution_hint(self) -> &'static str {
        match self {
            Self::H3 | Self::LtxVideo => "4K · 8192 px",
            Self::Wan22 => "1280×704",
            Self::HunyuanVideo15 => "480p · 864×480",
        }
    }

    /// UI label for a mode; Wan 2.2's FirstLast mode is first-frame I2V only.
    pub fn mode_label(self, mode: crate::model::Mode) -> &'static str {
        if self == Self::Wan22 && mode == crate::model::Mode::FirstLast {
            tr!("mode.first_frame")
        } else {
            mode.name()
        }
    }
}

impl crate::model::HunyuanBackend {
    pub fn name(self) -> &'static str {
        match self {
            Self::OfficialMlx => tr!("hunyuan.backend_official"),
            Self::PocketAiQ8 => tr!("hunyuan.backend_pocketai"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{catalogs, index, interpolate};
    use std::collections::BTreeSet;
    fn args(s: &str) -> BTreeSet<&str> {
        s.split('{')
            .skip(1)
            .map(|chunk| chunk.split_once('}').unwrap().0)
            .collect()
    }
    #[test]
    fn catalogs_have_matching_keys_and_placeholders() {
        for id in [
            "zh-Hans", "zh-Hant", "en", "de", "fr", "ru", "ko", "ja", "es",
        ] {
            assert!(index(id).is_some(), "{id}");
        }
        let reference = &catalogs()[index("zh-Hans").unwrap()].1;
        for (id, dict) in catalogs() {
            assert!(dict.keys().eq(reference.keys()), "{id}");
            for (key, s) in dict {
                assert!(!s.trim().is_empty(), "{id}: {key}");
                assert_eq!(args(s), args(&reference[key]), "{id}: {key}");
            }
        }
    }
    #[test]
    fn values_are_not_reparsed_as_format_strings() {
        assert_eq!(
            interpolate(
                "{name}: {1}, {0}",
                &[("name", "{1}".into())],
                &["A".into(), "B".into()]
            ),
            "{1}: B, A"
        );
    }
}
