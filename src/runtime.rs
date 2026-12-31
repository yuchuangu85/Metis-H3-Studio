//! Top-level orchestration: preflight, dispatch, and local workflow execution.
pub(crate) mod timing;
use crate::{
    backend::{self, FAST, components, file, image_output},
    model::{Mode, ModelFamily, Request, Settings},
    tools::local_tool,
};
use std::{
    fs,
    io::BufRead,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

/// A saved request, not the currently selected family in Settings, owns all four operations.
struct Runner {
    validate: fn(&Request) -> Result<(), String>,
    preflight: fn(&Settings, &Request) -> Result<(), String>,
    command: fn(&Settings, &Request, &Path) -> Result<Command, String>,
    run_stage: fn(&Settings, &Request, &Path, &Path) -> Result<(), String>,
}

fn runner(family: ModelFamily) -> Runner {
    match family {
        ModelFamily::H3 => Runner {
            validate: crate::validation::validate_h3,
            preflight: preflight_h3,
            command: backend::engine_command,
            run_stage: run_h3,
        },
        ModelFamily::LtxVideo => Runner {
            validate: crate::ltx::validate,
            preflight: crate::ltx::preflight,
            command: crate::ltx::command,
            run_stage: |s, r, scratch, out| {
                if r.advanced.duration_seconds.is_some() {
                    crate::ltx::run_timed(s, r, scratch, out)
                } else {
                    crate::ltx::run(s, r, out)
                }
            },
        },
        ModelFamily::Wan22 => Runner {
            validate: crate::wan::validate,
            preflight: crate::wan::preflight,
            command: crate::wan::command,
            run_stage: |s, r, _, out| crate::wan::run(s, r, out),
        },
        ModelFamily::HunyuanVideo15 => Runner {
            validate: crate::hunyuan::validate,
            preflight: crate::hunyuan::preflight,
            command: crate::hunyuan::command,
            run_stage: |s, r, _, out| crate::hunyuan::run(s, r, out),
        },
    }
}

pub(crate) fn validate(r: &Request) -> Result<(), String> {
    (runner(r.family).validate)(r)
}

pub fn preflight(s: &Settings, r: &Request) -> Result<(), String> {
    validate(r)?;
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
    (runner(r.family).preflight)(s, r)
}

fn preflight_h3(s: &Settings, r: &Request) -> Result<(), String> {
    if !backend::installation::engine_ready(s, ModelFamily::H3) {
        return Err(tr!("backend.38").into());
    }
    if !backend::installation::model_dir(&s.models) {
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

/// These routes reach EngineSession::execute with a `generate` command.
/// Never hold a loaded DiT alongside a separate image, edit or upscale process.
pub(crate) fn supports_session(r: &Request) -> bool {
    r.family == ModelFamily::H3
        && r.advanced.post_upscale.is_none()
        && matches!(
            r.mode,
            Mode::TextVideo
                | Mode::FirstLast
                | Mode::Reference
                | Mode::LongClip
                | Mode::RefModVideo
        )
}

pub fn command(s: &Settings, r: &Request, out: &Path) -> Result<Command, String> {
    validate(r)?;
    if r.mode.workflow()
        || r.advanced.duration_seconds.is_some()
        || r.advanced.post_upscale.is_some()
    {
        return dispatch(s, r, out);
    }
    (runner(r.family).command)(s, r, out)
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
        let mut profile = timing::Profile::new("batch", Some(index), "prepare");
        let requested = entry.out.unwrap_or_else(|| {
            entry.settings.outputs.join(format!(
                "batch-{stamp}-{index:03}.{}",
                backend::extension(&entry.request)
            ))
        });
        let out = if requested.is_absolute() {
            requested
        } else {
            match std::env::current_dir() {
                Ok(cwd) => cwd.join(requested),
                Err(e) => {
                    profile.finish("failed");
                    return Err(e.to_string());
                }
            }
        };
        let work_dir = out.with_file_name(format!(
            ".metis-batch-{}-{stamp}-{index:03}",
            std::process::id()
        ));
        let mut owns_work_dir = false;
        let result = (|| -> Result<(), String> {
            profile.stage("preflight");
            preflight(&entry.settings, &entry.request)?;
            profile.stage("prepare_output");
            if out.exists() {
                return Err(format!("output already exists: {}", out.display()));
            }
            if let Some(parent) = out.parent() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            fs::create_dir(&work_dir).map_err(|e| e.to_string())?;
            owns_work_dir = true;
            let work_out = work_dir.join(
                out.file_name()
                    .ok_or_else(|| "batch output needs a file name".to_owned())?,
            );
            profile.stage("command");
            let mut cmd = command(&entry.settings, &entry.request, &work_out)?;
            profile.stage("execute");
            let status = run_to_stderr(&mut cmd)?;
            if !status.success() {
                return Err(format!("render exited with status {status}"));
            }
            profile.stage("output_check");
            if !backend::file(&work_out) {
                return Err("render produced no output".into());
            }
            profile.stage("publish");
            // The destination may have appeared while the engine was running.
            fs::hard_link(&work_out, &out).map_err(|e| e.to_string())?;
            Ok(())
        })();
        profile.end_stage();
        if owns_work_dir {
            let _ = fs::remove_dir_all(&work_dir);
        }
        profile.finish(if result.is_ok() { "ok" } else { "failed" });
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
        && !(supports_session(&r)
            && std::env::var_os(crate::engine_session::SESSION_SOCK_ENV)
                .is_some_and(|p| !p.is_empty()))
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
    (runner(r.family).run_stage)(s, r, scratch, out)
}

fn run_h3(s: &Settings, r: &Request, scratch: &Path, out: &Path) -> Result<(), String> {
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
mod tests;
