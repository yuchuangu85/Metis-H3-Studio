use serde::{Deserialize, Serialize};
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::Command,
};
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Settings {
    pub engine: PathBuf,
    pub models: PathBuf,
    pub outputs: PathBuf,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mode {
    #[default]
    TextVideo,
    FirstLast,
    Reference,
    Image,
    Replace,
    ViggleSwap,
    Repaint,
    LongClip,
    SeedVR2,
    RelayVSR,
    RefModBake,
    RefModVideo,
}
impl Mode {
    pub fn upscale(self) -> bool {
        matches!(self, Self::SeedVR2 | Self::RelayVSR)
    }
    pub fn workflow(self) -> bool {
        matches!(
            self,
            Self::ViggleSwap | Self::Replace | Self::Repaint | Self::LongClip
        ) || self.upscale()
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::TextVideo => "文生视频",
            Self::FirstLast => "首尾帧",
            Self::Reference => "多模态参考",
            Self::Image => "H3 生图",
            Self::ViggleSwap => "Viggle 六步换人 · 实验",
            Self::Replace => "Ref2VA 参考换人",
            Self::Repaint => "蒙版重绘",
            Self::LongClip => "分窗长视频",
            Self::SeedVR2 => "SeedVR2 超分",
            Self::RefModBake => "编译 RefMod",
            Self::RefModVideo => "RefMod 生视频",
            Self::RelayVSR => "RelayVSR 超分",
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Request {
    pub mode: Mode,
    #[serde(default)]
    pub advanced: crate::advanced::Options,
    pub prompt: String,
    pub width: u32,
    pub height: u32,
    pub frames: u32,
    pub steps: u32,
    pub seed: u64,
    pub first: Option<PathBuf>,
    pub last: Option<PathBuf>,
    pub references: Vec<PathBuf>,
    pub fast: bool,
    pub lora: Option<PathBuf>,
}
impl Default for Request {
    fn default() -> Self {
        Self {
            mode: Mode::TextVideo,
            advanced: Default::default(),
            prompt: String::new(),
            width: 672,
            height: 384,
            frames: 73,
            steps: 20,
            seed: 42,
            first: None,
            last: None,
            references: vec![],
            fast: false,
            lora: None,
        }
    }
}
pub const FL: &str = "diffusion_models/minimax_h3_fl2va_pruned_int8_convrot.safetensors";
pub const VIGGLE_EDIT: &str = "diffusion_models/viggle_remake_edit_pruned_int8_convrot.safetensors";
pub const VIGGLE: &str = "diffusion_models/viggle_remake_swap_pruned_int8_convrot.safetensors";
pub const RF: &str = "diffusion_models/minimax_h3_ref2va_pruned_int8_convrot.safetensors";
pub const IM: &str = "diffusion_models/minimax_h3_image_pruned_int8_convrot.safetensors";
pub const TE: &str = "text_encoders/qwen3vl_32b_minimax_h3_int8_convrot.safetensors";
pub const AV: &str = "vae/minimax_h3_audio_vae_fp32.safetensors";
pub const IV: &str = "vae/minimax_h3_image_vae_fp16.safetensors";
pub const VV: &str = "vae/minimax_h3_video_vae_int8_convrot.safetensors";
pub const FV: &str = "vae/minimax_h3_video_vae_fp16.safetensors";
pub const FAST: &str = "patches/minimax_h3_fasth3_vsa_datafree_patch_rank64.safetensors";
pub fn image_output(r: &Request) -> bool {
    r.mode == Mode::Image
        || r.mode.upscale()
            && r.advanced
                .source
                .as_deref()
                .is_some_and(|p| flag(p) == Ok("--reference"))
}
pub fn extension(r: &Request) -> &'static str {
    if image_output(r) {
        return "png";
    }
    match r.mode {
        Mode::RefModBake => "safetensors",
        Mode::Image => "png",
        _ => "mp4",
    }
}
pub fn dit(m: Mode) -> &'static str {
    match m {
        Mode::Image => IM,
        Mode::ViggleSwap => VIGGLE,
        Mode::Reference | Mode::Replace | Mode::RefModVideo => RF,
        _ => FL,
    }
}
pub fn file(p: &Path) -> bool {
    p.metadata().is_ok_and(|m| m.is_file() && m.len() > 0)
}
pub fn executable(p: &Path) -> bool {
    p.is_absolute()
        && fs::metadata(p).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}
pub fn components(s: &Settings, r: &Request) -> Vec<&'static str> {
    if r.mode.upscale() {
        return vec![];
    }
    if r.mode == Mode::RefModBake {
        let sources = bake_sources(r);
        let mut files = vec![];
        if sources.is_empty()
            || sources
                .iter()
                .any(|p| flag(p).ok() != Some("--reference-audio"))
        {
            files.push(if !file(&s.models.join(VV)) && file(&s.models.join(FV)) {
                FV
            } else {
                VV
            })
        }
        if sources
            .iter()
            .any(|p| flag(p).ok() == Some("--reference-audio"))
        {
            files.push(AV)
        }
        return files;
    }
    let mut v = vec![
        if r.mode == Mode::Repaint && !r.references.is_empty() {
            RF
        } else if r.mode == Mode::ViggleSwap && r.advanced.viggle_edit {
            VIGGLE_EDIT
        } else {
            dit(r.mode)
        },
        TE,
    ];
    if r.mode == Mode::Image {
        v.push(IV)
    } else {
        v.extend([
            AV,
            if !file(&s.models.join(VV)) && file(&s.models.join(FV)) {
                FV
            } else {
                VV
            },
        ]);
    }
    if r.fast {
        v.push(FAST)
    }
    v
}
fn flag(p: &Path) -> Result<&'static str, String> {
    match p
        .extension()
        .and_then(|x| x.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "png" | "jpg" | "jpeg" => Ok("--reference"),
        "mp4" => Ok("--reference-video"),
        "wav" | "flac" | "mp3" | "aac" | "ogg" | "m4a" => Ok("--reference-audio"),
        _ => Err(format!("不支持的素材类型：{}", p.display())),
    }
}
pub fn bake_sources(r: &Request) -> Vec<&Path> {
    r.advanced
        .source
        .iter()
        .chain(&r.references)
        .map(|p| p.as_path())
        .collect()
}
fn validate(r: &Request) -> Result<(), String> {
    let timed = r.advanced.duration_seconds.is_some();
    if timed {
        crate::timed::check(r)?;
    }
    if r.mode == Mode::RefModBake {
        if r.advanced.ref_strength > 100 {
            return Err("RefMod 保留率超过 100%".into());
        }
        let p = bake_sources(r);
        if !(1..=9).contains(&p.len()) {
            return Err("编译 RefMod 需要 1–9 个本地素材".into());
        }
        for path in p {
            flag(path)?;
            if !path.is_absolute() || !file(path) {
                return Err("无效的 RefMod 源素材".into());
            }
        }
        return Ok(());
    }
    if r.mode == Mode::RefModVideo {
        let path = r
            .advanced
            .source
            .as_deref()
            .filter(|p| {
                p.is_absolute() && file(p) && p.extension().is_some_and(|e| e == "safetensors")
            })
            .ok_or("请选择本地 RefMod .safetensors")?;
        if r.advanced.extra_modules.len() > 8 {
            return Err("每次最多叠加 9 个模块".into());
        }
        let mut bytes = 0;
        let mut enabled = false;
        for (f, n) in std::iter::once((path, r.advanced.ref_strength)).chain(
            r.advanced
                .extra_modules
                .iter()
                .map(|(p, n)| (p.as_path(), *n)),
        ) {
            if !f.is_absolute() || n > 100 {
                return Err("无效模块路径或权重".into());
            }
            bytes += f.metadata().map_err(|e| e.to_string())?.len();
            if bytes > 256 << 20 {
                return Err("模块总大小超过 256 MiB".into());
            }
            crate::refmod::check(f)?;
            enabled |= n > 0;
        }
        if !enabled {
            return Err("至少一个模块权重需大于 0".into());
        }
    }
    if r.mode == Mode::ViggleSwap && (r.steps != 6 || r.fast || r.lora.is_some()) {
        return Err(
            "Viggle Swap 使用专用 INT8 底座、固定 Euler 六步，不接受 LoRA 或 FastH3".into(),
        );
    }
    if r.mode.workflow() {
        crate::advanced::check(r)?;
    }
    if r.mode.upscale() {
        return Ok(());
    }
    if r.prompt.trim().is_empty() || r.prompt.contains('\0') || r.prompt.len() > 65536 {
        return Err("提示词不能为空、含 NUL 或超过 64 KiB".into());
    }
    if !timed
        && (!(32..=8192).contains(&r.width)
            || !(32..=8192).contains(&r.height)
            || !r.width.is_multiple_of(32)
            || !r.height.is_multiple_of(32))
    {
        return Err("宽、高需为 32 的倍数，范围 32–8192".into());
    }
    if !(1..=200).contains(&r.steps) {
        return Err("采样步数需在 1–200 之间".into());
    }
    if !timed
        && !matches!(r.mode, Mode::Image | Mode::LongClip)
        && (!(5..=1025).contains(&r.frames) || !(r.frames - 5).is_multiple_of(17))
    {
        return Err("视频帧数需为 17n+5（例如 39、73、124），最多 1025".into());
    }
    if r.fast
        && (!matches!(r.mode, Mode::TextVideo | Mode::FirstLast | Mode::LongClip)
            || r.steps != 4
            || r.lora.is_some())
    {
        return Err("FastH3 配方仅用于文生/首尾帧，固定 4 步，不叠加额外 LoRA".into());
    }
    if r.mode == Mode::FirstLast && r.first.is_none() && r.last.is_none() {
        return Err("请至少选择首帧或尾帧".into());
    }
    if !matches!(r.mode, Mode::FirstLast | Mode::LongClip)
        && (r.first.is_some() || r.last.is_some())
    {
        return Err("当前模式不接受首尾帧".into());
    }
    for p in [&r.first, &r.last].into_iter().flatten() {
        if flag(p)? != "--reference" || !file(p) {
            return Err(format!("请选择可读取的 PNG/JPEG 首尾帧：{}", p.display()));
        }
    }
    if r.mode == Mode::Reference && r.references.is_empty() {
        return Err("请至少选择一个参考素材".into());
    }
    if !matches!(
        r.mode,
        Mode::Reference | Mode::Image | Mode::Repaint | Mode::Replace | Mode::ViggleSwap
    ) && !r.references.is_empty()
    {
        return Err("当前模式不接受参考素材".into());
    }
    let (mut images, mut clips, mut sounds) = (0, 0, 0);
    for p in &r.references {
        let f = flag(p)?;
        if !file(p) || r.mode == Mode::Image && f != "--reference" {
            return Err(format!("无效参考素材：{}", p.display()));
        }
        match f {
            "--reference" => images += 1,
            "--reference-video" => clips += 1,
            _ => sounds += 1,
        }
    }
    if clips > 3
        || sounds > 3
        || (r.mode == Mode::Repaint && (clips > 1 || sounds > 1 || images > 6))
    {
        return Err(
            "参考素材超限：重绘至多 6 图 / 1 视频 / 1 音频，多参至多 3 视频 / 3 音频".into(),
        );
    }
    if images > 9 || r.references.len() > 16 {
        return Err("工作台单任务最多 16 个参考素材，其中最多 9 张图片".into());
    }
    if let Some(p) = &r.lora
        && (!file(p) || p.extension().is_none_or(|e| e != "safetensors"))
    {
        return Err("LoRA 文件不可用，请选择 .safetensors".into());
    }
    Ok(())
}
pub fn preflight(s: &Settings, r: &Request) -> Result<(), String> {
    validate(r)?;
    if let Some(mode) = r.advanced.post_upscale {
        let post = crate::advanced::post_request(r, mode, PathBuf::new())?;
        crate::upscale::check(&post)?;
        crate::upscale::scaled_size(r.width, r.height, r.advanced.scale)?;
        if !image_output(r) {
            crate::advanced::local_tool("ffmpeg")?;
            crate::advanced::local_tool("ffprobe")?;
        }
    }
    if !s.outputs.is_absolute() || s.outputs.exists() && !s.outputs.is_dir() {
        return Err("请选择有效的绝对输出目录".into());
    }
    if r.mode.upscale() {
        // Media probing belongs to the background workflow, not to GPUI submission.
        return Ok(());
    }
    if !executable(&s.engine) {
        return Err("未找到可执行的 mmh3；请在「引擎与模型」选择 Metal 构建的 mmh3".into());
    }
    if !s.models.is_absolute() || !s.models.is_dir() {
        return Err("请在「引擎与模型」选择本地模型根目录".into());
    }
    let missing: Vec<_> = components(s, r)
        .into_iter()
        .filter(|p| !file(&s.models.join(p)))
        .collect();
    if !missing.is_empty() {
        let hint = if missing.contains(&FAST) {
            "。选择「查看所需下载」补齐 FastH3 补丁，或恢复基础 20 步配方。"
        } else {
            ""
        };
        return Err(format!("缺少所选配方的权重：{}{hint}", missing.join("、")));
    }
    Ok(())
}
pub fn command(s: &Settings, r: &Request, out: &Path) -> Result<Command, String> {
    validate(r)?;
    if r.mode.workflow()
        || r.advanced.duration_seconds.is_some()
        || r.advanced.post_upscale.is_some()
    {
        return crate::advanced::dispatch(s, r, out);
    }
    engine_command(s, r, out)
}
/// Build a single engine invocation after the outer workflow has validated its inputs.
pub(crate) fn engine_command(s: &Settings, r: &Request, out: &Path) -> Result<Command, String> {
    let mut c = Command::new(&s.engine);
    if r.mode == Mode::RefModBake {
        c.arg("metis-refmod")
            .arg("--models")
            .arg(&s.models)
            .arg("--retention")
            .arg((f64::from(r.advanced.ref_strength) / 100.).to_string());
        for p in bake_sources(r) {
            c.arg("--reference").arg(p);
        }
        c.arg("--out").arg(out);
        return Ok(c);
    }
    c.arg(if r.mode == Mode::Image {
        "image"
    } else {
        "generate"
    })
    .arg("--models")
    .arg(&s.models)
    .arg("--dit")
    .arg(
        s.models
            .join(if r.mode == Mode::ViggleSwap && r.advanced.viggle_edit {
                VIGGLE_EDIT
            } else {
                dit(r.mode)
            }),
    )
    .arg("--prompt")
    .arg(&r.prompt)
    .arg("--out")
    .arg(out)
    .arg("--width")
    .arg(r.width.to_string())
    .arg("--height")
    .arg(r.height.to_string())
    .arg("--seed")
    .arg(r.seed.to_string());
    if r.mode != Mode::Image || r.steps != 6 {
        c.arg("--steps").arg(r.steps.to_string());
    }
    if r.mode == Mode::Image {
        c.arg("--vae").arg(s.models.join(IV));
    } else {
        c.arg("--frames").arg(r.frames.to_string());
    }
    for (k, p) in [
        ("--first-frame", &r.first),
        ("--last-frame", &r.last),
        ("--lora", &r.lora),
    ] {
        if let Some(p) = p {
            c.arg(k).arg(p);
        }
    }
    if r.mode == Mode::RefModVideo {
        for (p, n) in std::iter::once((
            r.advanced.source.as_ref().unwrap(),
            &r.advanced.ref_strength,
        ))
        .chain(r.advanced.extra_modules.iter().map(|(p, n)| (p, n)))
        {
            c.arg("--metis-refmod")
                .arg(p)
                .arg("--metis-refmod-percent")
                .arg(n.to_string());
        }
    }
    for p in &r.references {
        c.arg(flag(p)?).arg(p);
    }
    if r.mode == Mode::ViggleSwap {
        c.args([
            "--schedule",
            if r.advanced.viggle_edit {
                "metis-viggle-edit"
            } else {
                "metis-viggle-swap"
            },
            "--sampler",
            "euler",
        ]);
        if !r.advanced.pins.trim().is_empty() {
            c.arg("--metis-pins")
                .arg(&r.advanced.pins)
                .arg("--metis-keyframe-until")
                .arg((f64::from(r.advanced.keyframe_until) / 100.).to_string());
        }
    }
    if r.fast {
        c.arg("--patch")
            .arg(s.models.join(FAST))
            .args(["--attention", "vsa"]);
    }
    Ok(c)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn req() -> Request {
        Request {
            prompt: "雨夜; $(literal)".into(),
            ..Default::default()
        }
    }
    fn args(r: &Request) -> Vec<String> {
        command(&Settings::default(), r, Path::new("two words.mp4"))
            .unwrap()
            .get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect()
    }
    #[test]
    fn explicit_models_and_literal_prompt() {
        let r = req();
        let a = args(&r);
        assert!(a.windows(2).any(|p| p == ["--dit", FL]));
        assert!(a.windows(2).any(|p| p == ["--prompt", &r.prompt]));
    }
    #[test]
    fn image_default_sigma_and_fast() {
        let mut r = req();
        r.mode = Mode::Image;
        r.steps = 6;
        let a = args(&r);
        assert_eq!(a[0], "image");
        assert!(!a.iter().any(|x| x == "--steps" || x == "--frames"));
        r.fast = true;
        assert!(validate(&r).is_err());
        r.mode = Mode::TextVideo;
        r.steps = 4;
        assert!(args(&r).contains(&"--patch".into()));
    }
    #[test]
    fn refuses_missing_conditions_and_off_grid() {
        let mut r = req();
        for m in [Mode::Reference, Mode::FirstLast] {
            r.mode = m;
            assert!(validate(&r).is_err());
        }
        r.mode = Mode::TextVideo;
        r.frames = 74;
        assert!(validate(&r).is_err());
    }
}
