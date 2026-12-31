use super::*;

fn gcd(mut a: u32, mut b: u32) -> u32 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a.max(1)
}

pub(super) fn aspect_ratio_label(width: u32, height: u32) -> String {
    if width == 0 || height == 0 {
        return "—".into();
    }
    let ratio = width as f64 / height as f64;
    const COMMON: &[(u32, u32)] = &[
        (16, 9),
        (9, 16),
        (21, 9),
        (9, 21),
        (4, 3),
        (3, 4),
        (3, 2),
        (2, 3),
        (5, 4),
        (4, 5),
        (1, 1),
    ];
    if let Some((w, h)) = COMMON.iter().find(|(w, h)| {
        let candidate = *w as f64 / *h as f64;
        (ratio - candidate).abs() / candidate < 0.025
    }) {
        return format!("{w}:{h}");
    }
    let divisor = gcd(width, height);
    format!("{}:{}", width / divisor, height / divisor)
}

pub(super) fn video_timecode(seconds: f64, fps: f64) -> String {
    let seconds = if seconds.is_finite() && seconds > 0.0 {
        seconds
    } else {
        0.0
    };
    let fps = if fps.is_finite() && fps > 0.5 {
        fps.round() as u64
    } else {
        24
    };
    let total = (seconds * fps as f64).round() as u64;
    let frames = total % fps;
    let whole = total / fps;
    let secs = whole % 60;
    let mins = (whole / 60) % 60;
    let hours = whole / 3600;
    format!("{hours:02}:{mins:02}:{secs:02}:{frames:02}")
}

pub(super) fn video_output(job: &Job) -> Option<&PathBuf> {
    if backend::image_output(&job.request) || job.request.mode == Mode::RefModBake {
        None
    } else {
        job.output.as_ref()
    }
}

pub(super) fn still_image_output(job: &Job) -> Option<PathBuf> {
    backend::image_output(&job.request)
        .then(|| job.output.clone())
        .flatten()
}

pub(super) fn video_duration_hint(job: &Job) -> f64 {
    if job.request.mode.upscale() {
        return 0.0;
    }
    if let Some(seconds) = job.request.advanced.duration_seconds {
        seconds as f64
    } else if job.request.frames > 0 {
        job.request.frames as f64 / 24.0
    } else {
        0.0
    }
}

pub(super) fn mode_icon(mode: Mode) -> IconName {
    match mode {
        Mode::Image => IconName::Image,
        Mode::RefModBake | Mode::RefModVideo => IconName::Layers,
        Mode::SeedVR2 | Mode::RelayVSR => IconName::Sparkles,
        _ => IconName::Clapperboard,
    }
}

pub(super) fn status_color(status: Status, cx: &Context<Studio>) -> Hsla {
    match status {
        Status::Done => cx.theme().success,
        Status::Running => cx.theme().link,
        Status::Queued => cx.theme().muted_foreground,
        Status::Failed => cx.theme().danger,
        Status::Cancelled => cx.theme().muted_foreground,
        Status::Interrupted => cx.theme().warning,
    }
}

pub(super) fn poster_fit(job: &Job) -> ObjectFit {
    request_poster_fit(&job.request)
}

pub(super) fn request_poster_fit(request: &Request) -> ObjectFit {
    if request.width < request.height {
        ObjectFit::Contain
    } else {
        ObjectFit::Cover
    }
}

/// Split the combined spec line into independently aligned table columns.
pub(super) fn job_spec_columns(r: &Request) -> (String, String) {
    if r.mode.upscale() {
        (
            format!("{}×", r.advanced.scale),
            if backend::image_output(r) {
                "PNG".to_owned()
            } else {
                tr!("ui.keep_fps").to_owned()
            },
        )
    } else if r.mode == Mode::RefModBake {
        (tr!("ui.reusable_refmod").to_owned(), String::new())
    } else {
        (
            format!("{} × {}", r.width, r.height),
            tr!("ui.job_steps", r.steps),
        )
    }
}

pub(super) fn title_from_prompt(prompt: &str, mode: Mode) -> String {
    let trimmed = prompt.trim_start();
    if trimmed.starts_with('{') || trimmed.starts_with('[') {
        if let Ok(value) = serde_json::from_str::<serde_json::Value>(trimmed) {
            let description = value
                .get("scenes")
                .and_then(|scenes| scenes.as_array())
                .and_then(|scenes| scenes.first())
                .and_then(|scene| scene.get("description"))
                .and_then(|description| description.as_str())
                .or_else(|| {
                    value
                        .get("description")
                        .and_then(|description| description.as_str())
                });
            if let Some(description) = description
                && let Some(line) = description
                    .lines()
                    .map(str::trim)
                    .find(|line| !line.is_empty())
            {
                return line.chars().take(48).collect();
            }
        }
        return mode.name().to_owned();
    }
    let line = prompt.lines().map(str::trim).find(|line| {
        !line.is_empty()
            && !line.starts_with('{')
            && !line.starts_with('[')
            && !line.starts_with('"')
            && !line.starts_with("```")
    });
    match line {
        Some(line) => {
            let cleaned = line.trim_start_matches('#').trim_start_matches('*').trim();
            if cleaned.is_empty() {
                mode.name().to_owned()
            } else {
                cleaned.chars().take(48).collect()
            }
        }
        None => mode.name().to_owned(),
    }
}

pub(super) fn job_title(job: &Job) -> String {
    title_from_prompt(&job.request.prompt, job.request.mode)
}

pub(super) fn duration_label(job: &Job) -> Option<String> {
    let r = &job.request;
    if r.mode == Mode::Image || r.mode.upscale() || r.mode == Mode::RefModBake {
        return None;
    }
    if let Some(seconds) = r.advanced.duration_seconds {
        Some(tr!("ui.seconds", @sec = seconds))
    } else if r.frames > 0 {
        Some(tr!("ui.frames_unit", @n = r.frames))
    } else {
        None
    }
}

pub(super) fn elapsed_label(job: &Job) -> Option<String> {
    let milliseconds = match job.elapsed_ms {
        Some(milliseconds) => milliseconds,
        None if job.status == Status::Done => elapsed_ms_from_message(&job.message)?,
        None => return None,
    };
    let seconds = milliseconds / 1000;
    Some(format!("{:02}:{:02}", seconds / 60, seconds % 60))
}

fn elapsed_ms_from_message(message: &str) -> Option<u64> {
    let seconds: f64 = message.split_whitespace().find_map(|word| {
        word.trim_matches(|c: char| !c.is_ascii_digit() && c != '.')
            .parse()
            .ok()
    })?;
    (seconds.is_finite() && seconds >= 0.).then(|| (seconds * 1000.).round() as u64)
}
