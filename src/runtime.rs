//! Top-level orchestration: preflight, dispatch, and local workflow execution.
use crate::{
    backend::{self, FAST, components, engine_command, executable, file, image_output},
    model::{Mode, Request, Settings},
    tools::local_tool,
};
use std::{
    fs,
    io::BufRead,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
pub fn preflight(s: &Settings, r: &Request) -> Result<(), String> {
    crate::validation::validate(r)?;
    if let Some(mode) = r.advanced.post_upscale {
        let post = post_request(r, mode, PathBuf::new())?;
        crate::upscale::check(&post)?;
        crate::upscale::scaled_size(r.width, r.height, r.advanced.scale)?;
        if !image_output(r) {
            local_tool("ffmpeg")?;
            local_tool("ffprobe")?;
        }
    }
    if !s.outputs.is_absolute() || s.outputs.exists() && !s.outputs.is_dir() {
        return Err(tr!("backend.37").into());
    }
    if r.mode.upscale() {
        // Media probing belongs to the background workflow, not to GPUI submission.
        return Ok(());
    }
    if r.family == crate::model::ModelFamily::LtxVideo {
        return crate::ltx::preflight(s, r);
    }
    match r.family {
        crate::model::ModelFamily::Wan22 => return crate::wan::preflight(s, r),
        crate::model::ModelFamily::HunyuanVideo15 => return crate::hunyuan::preflight(s, r),
        _ => {}
    }
    if !executable(&s.engine) {
        return Err(tr!("backend.38").into());
    }
    if !s.models.is_absolute() || !s.models.is_dir() {
        return Err(tr!("backend.39").into());
    }
    let loras = backend::active_loras(r);
    if !loras.is_empty() && !backend::engine_supports(&s.engine, "--lora-strength") {
        return Err(tr!("backend.42", @flag = "--lora-strength"));
    }
    if loras.len() > 1 && !backend::engine_supports(&s.engine, "--metis-loras") {
        return Err(tr!("backend.42", @flag = "--metis-loras"));
    }
    let context_windows = r.advanced.joint_window
        || r.advanced.duration_seconds.is_some_and(|seconds| {
            crate::timed::grid_frames(seconds)
                .is_ok_and(|frames| frames > crate::timed::SINGLE_PASS_MAX_FRAMES)
        });
    if context_windows
        && r.prompt.contains("||")
        && !backend::engine_supports(&s.engine, "--metis-window-prompts")
    {
        return Err(tr!("backend.42", @flag = "--metis-window-prompts"));
    }
    let missing: Vec<_> = components(s, r)
        .into_iter()
        .filter(|p| !file(&s.models.join(p)))
        .collect();
    if !missing.is_empty() {
        let hint = if missing.contains(&FAST) {
            tr!("backend.40")
        } else {
            ""
        };
        let names: Vec<_> = missing
            .iter()
            .map(|path| backend::weight_name(path))
            .collect();
        return Err(tr!("backend.41", @hint = hint, names.join(tr!("common.list_separator"))));
    }
    Ok(())
}
pub fn command(s: &Settings, r: &Request, out: &Path) -> Result<Command, String> {
    crate::validation::validate(r)?;
    if r.mode.workflow()
        || r.advanced.duration_seconds.is_some()
        || r.advanced.post_upscale.is_some()
    {
        return dispatch(s, r, out);
    }
    if r.family == crate::model::ModelFamily::LtxVideo {
        return crate::ltx::command(s, r, out);
    }
    match r.family {
        crate::model::ModelFamily::Wan22 => return crate::wan::command(s, r, out),
        crate::model::ModelFamily::HunyuanVideo15 => return crate::hunyuan::command(s, r, out),
        _ => {}
    }
    engine_command(s, r, out)
}
pub fn dispatch(s: &Settings, r: &Request, out: &Path) -> Result<Command, String> {
    let spec = out.with_file_name("workflow.json");
    fs::write(
        &spec,
        serde_json::to_vec(&(s, r)).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    let mut c = Command::new(std::env::current_exe().map_err(|e| e.to_string())?);
    c.arg("--local-workflow")
        .arg(spec)
        .arg(out)
        .env("METIS_LOCALE", crate::i18n::current());
    Ok(c)
}
pub(crate) struct BatchEntry {
    pub settings: Settings,
    pub request: Request,
    pub out: Option<PathBuf>,
}

pub(crate) fn parse_batch(bytes: &[u8]) -> Result<Vec<BatchEntry>, String> {
    let value: serde_json::Value = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
    let parse_one = |item: serde_json::Value| -> Result<BatchEntry, String> {
        if item.is_array() {
            let (settings, request): (Settings, Request) =
                serde_json::from_value(item).map_err(|e| e.to_string())?;
            return Ok(BatchEntry {
                settings,
                request,
                out: None,
            });
        }
        let mut obj = item.as_object().cloned().ok_or("invalid batch entry")?;
        let settings: Settings =
            serde_json::from_value(obj.remove("settings").ok_or("missing settings")?)
                .map_err(|e| e.to_string())?;
        let request: Request =
            serde_json::from_value(obj.remove("request").ok_or("missing request")?)
                .map_err(|e| e.to_string())?;
        let out = obj
            .remove("out")
            .filter(|v| !v.is_null())
            .map(serde_json::from_value::<PathBuf>)
            .transpose()
            .map_err(|e| e.to_string())?;
        Ok(BatchEntry {
            settings,
            request,
            out,
        })
    };
    if let Some(arr) = value.as_array() {
        // Distinguish a single `[settings, request]` tuple from an array of entries.
        if arr.len() == 2
            && arr[0].is_object()
            && arr[0].get("engine").is_some()
            && arr[1].is_object()
            && arr[1].get("prompt").is_some()
        {
            return Ok(vec![parse_one(value)?]);
        }
        return arr.iter().cloned().map(parse_one).collect();
    }
    Ok(vec![parse_one(value)?])
}

/// Headless batch renderer for external scripts and automation pipelines.
/// Accepts either a single `[settings, request]` pair or an array of entries.
pub fn run_batch(batch_path: &Path) -> Result<(), String> {
    let bytes = fs::read(batch_path).map_err(|e| e.to_string())?;
    let entries = parse_batch(&bytes)?;
    if entries.is_empty() {
        return Err("empty batch file".into());
    }
    let mut failures = 0usize;
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
    for (index, entry) in entries.into_iter().enumerate() {
        let requested = entry.out.unwrap_or_else(|| {
            entry.settings.outputs.join(format!(
                "batch-{stamp}-{index:03}.{}",
                backend::extension(&entry.request)
            ))
        });
        let out = if requested.is_absolute() {
            requested
        } else {
            std::env::current_dir()
                .map_err(|e| e.to_string())?
                .join(requested)
        };
        let work_dir = out.with_file_name(format!(
            ".metis-batch-{}-{stamp}-{index:03}",
            std::process::id()
        ));
        let result = (|| -> Result<(), String> {
            preflight(&entry.settings, &entry.request)?;
            if out.exists() {
                return Err(format!("output already exists: {}", out.display()));
            }
            if let Some(parent) = out.parent() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            fs::create_dir(&work_dir).map_err(|e| e.to_string())?;
            let work_out = work_dir.join(
                out.file_name()
                    .ok_or_else(|| "batch output needs a file name".to_owned())?,
            );
            let status = run_to_stderr(&mut command(&entry.settings, &entry.request, &work_out)?)?;
            if !status.success() {
                return Err(format!("render exited with status {status}"));
            }
            if !backend::file(&work_out) {
                return Err("render produced no output".into());
            }
            fs::rename(&work_out, &out).map_err(|e| e.to_string())?;
            Ok(())
        })();
        let _ = fs::remove_dir_all(&work_dir);
        match result {
            Ok(()) => println!(
                "{}",
                serde_json::json!({"index": index, "status": "ok", "out": out})
            ),
            Err(error) => {
                failures += 1;
                println!(
                    "{}",
                    serde_json::json!({"index": index, "status": "error", "out": out, "error": error})
                );
            }
        }
    }
    if failures > 0 {
        return Err(format!("{failures} batch item(s) failed"));
    }
    Ok(())
}

/// Keep stdout for the NDJSON batch result; forward the child's console output
/// to stderr so engines and FFmpeg cannot corrupt the machine-readable stream.
fn run_to_stderr(command: &mut Command) -> Result<std::process::ExitStatus, String> {
    let mut child = command
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .map_err(|e| e.to_string())?;
    let stdout = child.stdout.take();
    let forward = stdout.map(|stdout| {
        std::thread::spawn(move || {
            for line in std::io::BufReader::new(stdout)
                .lines()
                .map_while(Result::ok)
            {
                eprintln!("{line}");
            }
        })
    });
    let status = child.wait().map_err(|e| e.to_string())?;
    if let Some(forward) = forward {
        let _ = forward.join();
    }
    Ok(status)
}

pub fn run(spec: &Path, out: &Path) -> Result<(), String> {
    let (s, r): (Settings, Request) =
        serde_json::from_slice(&fs::read(spec).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
    if (!r.mode.workflow()
        && !matches!(r.mode, Mode::RefModVideo | Mode::TextVideo)
        && r.advanced.duration_seconds.is_none()
        && r.advanced.post_upscale.is_none())
        || out.exists()
    {
        return Err(tr!("advanced.12").into());
    }
    preflight(&s, &r)?;
    let scratch = out.with_file_name("parts");
    fs::create_dir(&scratch).map_err(|e| e.to_string())?;
    if let Some(mode) = r.advanced.post_upscale {
        let mut base = r.clone();
        base.advanced.post_upscale = None;
        let input = scratch.join(format!("generated.{}", backend::extension(&base)));
        run_stage(&s, &base, &scratch, &input)?;
        crate::media::validate(
            &input,
            backend::image_output(&base),
            !backend::image_output(&base) && base.family.has_audio(),
            base.width,
            base.height,
            Some(&scratch.join("source-preview.jpg")),
        )?;
        let post = post_request(&base, mode, input)?;
        return crate::upscale::run(&post, &scratch, out);
    }
    run_stage(&s, &r, &scratch, out)
}
fn post_request(r: &Request, mode: Mode, source: PathBuf) -> Result<Request, String> {
    if !mode.upscale() || !r.mode.supports_post_upscale() {
        return Err(tr!("advanced.13").into());
    }
    let mut post = r.clone();
    post.mode = mode;
    post.advanced.duration_seconds = None;
    post.advanced.post_upscale = None;
    post.advanced.source = Some(source);
    Ok(post)
}
fn run_stage(s: &Settings, r: &Request, scratch: &Path, out: &Path) -> Result<(), String> {
    if r.family == crate::model::ModelFamily::LtxVideo {
        return if r.advanced.duration_seconds.is_some() {
            crate::ltx::run_timed(s, r, scratch, out)
        } else {
            crate::ltx::run(s, r, out)
        };
    }
    if r.family == crate::model::ModelFamily::Wan22 {
        return crate::wan::run(s, r, out);
    }
    if r.family == crate::model::ModelFamily::HunyuanVideo15 {
        return crate::hunyuan::run(s, r, out);
    }
    match r.mode {
        Mode::TextVideo if r.advanced.duration_seconds.is_some() => {
            let shots = crate::timeline::shots(r)?;
            if shots.is_empty() {
                crate::timed::run(s, r, scratch, out)
            } else {
                crate::timeline::run(s, r, scratch, out, &shots)
            }
        }
        Mode::FirstLast | Mode::Reference if r.advanced.duration_seconds.is_some() => {
            crate::timed::run(s, r, scratch, out)
        }
        Mode::Repaint | Mode::Replace | Mode::ViggleSwap => crate::repaint::run(s, r, scratch, out),
        Mode::LongClip => crate::longclip::run(s, r, scratch, out),
        Mode::SeedVR2 | Mode::RelayVSR => crate::upscale::run(r, scratch, out),
        _ => crate::engine_session::EngineSession::new(true, s).execute(
            s,
            backend::engine_command(s, r, out)?,
            tr!("advanced.14"),
        ),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::FL;

    fn req() -> Request {
        Request {
            prompt: "rainy night; $(literal)".into(),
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
        assert!(crate::validation::validate(&r).is_err());
        r.mode = Mode::TextVideo;
        r.steps = 4;
        assert!(args(&r).contains(&"--patch".into()));
    }

    #[test]
    fn lora_enabled_flag_controls_the_lora_argument_and_validation() {
        let lora = std::env::temp_dir().join(format!(
            "metis-lora-command-{}.safetensors",
            std::process::id()
        ));
        std::fs::write(&lora, b"fixture").unwrap();
        let mut r = req();
        r.lora = Some(lora.clone());
        r.lora_enabled = true;
        assert!(
            args(&r)
                .windows(2)
                .any(|p| p[0] == "--lora" && p[1] == lora.to_string_lossy())
        );
        r.lora_enabled = false;
        assert!(!args(&r).iter().any(|p| p == "--lora"));
        r.fast = true;
        r.steps = 4;
        assert!(crate::validation::validate(&r).is_ok());
        r.lora_enabled = true;
        assert!(crate::validation::validate(&r).is_err());
        std::fs::remove_file(lora).unwrap();
    }
    #[test]
    fn post_upscale_requires_a_generated_source_and_an_upscaler() {
        let mut r = req();
        assert!(post_request(&r, Mode::Reference, PathBuf::new()).is_err());
        for target in [Mode::SeedVR2, Mode::RelayVSR] {
            for source in [Mode::RefModBake, Mode::SeedVR2, Mode::RelayVSR] {
                r.mode = source;
                assert!(post_request(&r, target, PathBuf::new()).is_err());
            }
            for source in [Mode::TextVideo, Mode::Image, Mode::RefModVideo] {
                r.mode = source;
                let post = post_request(&r, target, "generated".into()).unwrap();
                assert_eq!(post.mode, target);
                assert_eq!(
                    post.advanced.source.as_deref(),
                    Some(Path::new("generated"))
                );
                assert!(post.advanced.post_upscale.is_none());
            }
        }
    }

    #[test]
    fn refuses_missing_conditions_and_off_grid() {
        let mut r = req();
        for m in [Mode::Reference, Mode::FirstLast] {
            r.mode = m;
            assert!(crate::validation::validate(&r).is_err());
        }
        r.mode = Mode::TextVideo;
        r.frames = 74;
        assert!(crate::validation::validate(&r).is_err());
    }

    #[test]
    fn missing_weights_are_named_in_preflight_error() {
        use std::os::unix::fs::PermissionsExt;
        let root = std::env::temp_dir().join(format!("metis-preflight-{}", std::process::id()));
        let models = root.join("models");
        std::fs::create_dir_all(&models).unwrap();
        let engine = root.join("engine");
        std::fs::write(&engine, b"#!/bin/sh\n").unwrap();
        std::fs::set_permissions(&engine, std::fs::Permissions::from_mode(0o755)).unwrap();
        let settings = Settings {
            engine,
            models,
            outputs: root.join("out"),
            ..Default::default()
        };
        let error = preflight(&settings, &req()).unwrap_err();
        for name in [
            "minimax_h3_fl2va_pruned_int8_convrot.safetensors",
            "qwen3vl_32b_minimax_h3_int8_convrot.safetensors",
            "minimax_h3_audio_vae_fp32.safetensors",
            "minimax_h3_video_vae_int8_convrot.safetensors",
        ] {
            assert!(error.contains(name), "{error}");
        }
        assert!(!error.contains("diffusion_models/"), "{error}");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn turbo_flag_cannot_override_auto_fasth3_or_other_workflows() {
        let mut r = req();
        let auto = args(&r);
        r.advanced.sol_turbo = true;
        assert_eq!(args(&r), auto);
        r.advanced.attention = crate::model::AttentionMode::Sol;
        r.fast = true;
        r.steps = Mode::FAST_STEPS;
        let fast = args(&r);
        assert!(fast.windows(2).any(|v| v == ["--attention", "vsa"]));
        assert!(!fast.iter().any(|s| s == "--sparse-tau"));

        r.fast = false;
        r.steps = 16;
        r.mode = Mode::Image;
        assert!(crate::validation::validate(&r).is_err());
        r.advanced.sol_turbo = false;
        assert!(!args(&r).iter().any(|s| s == "--sparse-tau"));
        r.advanced.sol_turbo = true;
        // Repaint is converted to TextVideo with a source before command construction.
        r.mode = Mode::TextVideo;
        r.advanced.source = Some("canvas.mp4".into());
        assert!(!args(&r).iter().any(|s| s == "--sparse-tau"));
    }

    #[test]
    fn attention_and_draft_step_flags_are_emitted_and_validated() {
        let mut r = req();
        r.width = 640;
        r.height = 384;
        r.steps = 16;
        r.advanced.attention = crate::model::AttentionMode::Sol;
        r.advanced.attention_int8 = true;
        r.advanced.draft_steps = 10;
        let a = args(&r);
        assert!(a.windows(2).any(|p| p == ["--attention", "sol"]));
        assert!(
            a.windows(2)
                .any(|p| p == ["--attention-precision", "int8-fp16"])
        );
        assert!(a.windows(2).any(|p| p == ["--draft-steps", "10"]));

        // Draft steps must be strictly less than total steps and need 64px canvas multiples.
        r.advanced.draft_steps = 16;
        assert!(crate::validation::validate(&r).is_err());
        r.advanced.draft_steps = 10;
        r.width = 672;
        assert!(crate::validation::validate(&r).is_err());
    }

    #[test]
    fn stacked_loras_emit_strengths_and_first_last_draft_stays_closed() {
        let dir = std::env::temp_dir().join(format!("metis-lora-stack-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let first = dir.join("first.png");
        let lora_a = dir.join("a.safetensors");
        let lora_b = dir.join("b.safetensors");
        let lora_c = dir.join("c.safetensors");
        for p in [&first, &lora_a, &lora_b, &lora_c] {
            std::fs::write(p, b"fixture").unwrap();
        }

        let mut r = req();
        r.mode = Mode::FirstLast;
        r.first = Some(first);
        r.width = 640;
        r.height = 384;
        r.steps = 16;
        r.lora = Some(lora_a.clone());
        r.lora_enabled = true;
        r.advanced.lora_scale = Some(0.0);
        r.advanced.extra_loras = vec![(lora_b.clone(), 0.75), (lora_c.clone(), 0.0)];

        assert!(crate::validation::validate(&r).is_ok());
        let a = args(&r);
        // Zero-scale primary and extra LoRAs are skipped.
        assert!(
            a.windows(2)
                .any(|p| p[0] == "--lora" && p[1] == lora_b.to_string_lossy())
        );
        assert!(a.windows(2).any(|p| p == ["--lora-strength", "0.75"]));
        assert!(!a.iter().any(|value| value == "--metis-loras"));

        // Two active adapters use the ordered JSON option with per-adapter strengths.
        r.advanced.lora_scale = Some(1.2);
        let a = args(&r);
        let encoded = a
            .windows(2)
            .find(|p| p[0] == "--metis-loras")
            .map(|p| p[1].clone())
            .expect("--metis-loras");
        let parsed: serde_json::Value = serde_json::from_str(&encoded).unwrap();
        let entries = parsed.as_array().unwrap();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0][0].as_str().unwrap(), lora_a.to_string_lossy());
        assert!((entries[0][1].as_f64().unwrap() - 1.2).abs() < 1e-6);
        assert_eq!(entries[1][0].as_str().unwrap(), lora_b.to_string_lossy());
        assert!((entries[1][1].as_f64().unwrap() - 0.75).abs() < 1e-6);
        assert!(!a.iter().any(|value| value == "--lora"));

        // Out-of-range or non-finite scales are rejected.
        for bad in [-0.1, 2.5, f32::NAN] {
            r.advanced.lora_scale = Some(bad);
            assert!(crate::validation::validate(&r).is_err(), "{bad}");
        }
        r.advanced.lora_scale = None;
        r.advanced.extra_loras = vec![(lora_b, 2.1)];
        assert!(crate::validation::validate(&r).is_err());

        // FirstLast remains closed for draft sampling and Sol turbo until the
        // pinned engine has an execution-level test for keyframe conditioning.
        r.advanced.extra_loras.clear();
        r.advanced.lora_scale = Some(0.0);
        r.advanced.draft_steps = 8;
        assert!(crate::validation::validate(&r).is_err());
        r.advanced.draft_steps = 0;
        r.advanced.sol_turbo = true;
        assert!(crate::validation::validate(&r).is_err());

        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn parse_batch_accepts_tuple_and_object_entries() {
        let s = serde_json::json!({
            "engine": "/bin/echo",
            "models": "/models",
            "outputs": "/out"
        });
        let r = serde_json::to_value(req()).unwrap();
        let single = serde_json::to_vec(&serde_json::json!([s, r])).unwrap();
        assert_eq!(parse_batch(&single).unwrap().len(), 1);

        let mixed = serde_json::to_vec(&serde_json::json!([
            [s, r],
            {"settings": s, "request": r, "out": "/out/custom.mp4"}
        ]))
        .unwrap();
        let parsed = parse_batch(&mixed).unwrap();
        assert_eq!(parsed.len(), 2);
        assert!(parsed[0].out.is_none());
        assert_eq!(parsed[1].out.as_deref(), Some(Path::new("/out/custom.mp4")));
    }

    #[test]
    fn batch_isolates_runs_cleans_scratch_and_refuses_overwrites() {
        use std::os::unix::fs::PermissionsExt;
        let root = std::env::temp_dir().join(format!("metis-batch-run-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let models = root.join("models");
        for path in [
            crate::backend::FL,
            crate::backend::TE,
            crate::backend::AV,
            crate::backend::VV,
        ] {
            let file = models.join(path);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, b"fixture").unwrap();
        }
        let outputs = root.join("outputs");
        let engine = root.join("fake-mmh3");
        fs::write(
            &engine,
            "#!/bin/sh\nwhile [ $# -gt 0 ]; do\n  if [ \"$1\" = \"--out\" ]; then out=\"$2\"; shift 2; else shift; fi\ndone\nmkdir -p \"$(dirname \"$out\")\"\nprintf x > \"$out\"\n",
        )
        .unwrap();
        fs::set_permissions(&engine, fs::Permissions::from_mode(0o755)).unwrap();
        let settings = Settings {
            engine,
            models,
            outputs: outputs.clone(),
            ..Default::default()
        };
        let request = req();
        let first = outputs.join("first.mp4");
        let second = outputs.join("second.mp4");
        let batch = root.join("batch.json");
        fs::write(
            &batch,
            serde_json::to_vec(&serde_json::json!([
                {"settings": settings, "request": request, "out": first},
                {"settings": settings, "request": request, "out": second}
            ]))
            .unwrap(),
        )
        .unwrap();
        run_batch(&batch).unwrap();
        assert!(first.is_file());
        assert!(second.is_file());
        let leftovers: Vec<_> = fs::read_dir(&outputs)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .filter(|name| name.to_string_lossy().starts_with(".metis-batch"))
            .collect();
        assert!(
            leftovers.is_empty(),
            "batch scratch left behind: {leftovers:?}"
        );
        assert!(run_batch(&batch).is_err());
        fs::remove_dir_all(root).unwrap();
    }
}
