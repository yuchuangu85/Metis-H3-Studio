use super::delete::{DELETION, WorkFiles};
use super::*;
use crate::model::{Mode, Request};
use std::time::{SystemTime, UNIX_EPOCH};
static NEXT_SANDBOX: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
struct Sandbox(PathBuf);
impl Sandbox {
    fn new() -> Self {
        let p = std::env::temp_dir().join(format!(
            "metis-test-{}-{}-{}",
            std::process::id(),
            NEXT_SANDBOX.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&p).unwrap();
        Self(p)
    }
}
impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn fixture(_: &Settings, r: &Request, out: &Path) -> Result<Command, String> {
    let mut c = Command::new("/bin/sh");
    c.arg("-c").arg(r#"case "$1" in fail) echo invalid > "$2";exit 7;; invalid) printf bad > "$2";; tree) (sleep 1; echo orphan > "$2.orphan") & echo "$!" > "$2"; wait;; wait) echo started > "$2";exec sleep 60;; *) cp "$3" "$2";; esac"#).arg("fixture").arg(&r.prompt).arg(out).arg(concat!(env!("CARGO_MANIFEST_DIR"),"/tests/fixtures/av64.mp4"));
    Ok(c)
}
fn insert(q: &Queue, d: &Path, p: &str) -> String {
    q.insert(
        Settings {
            outputs: d.join("out"),
            ..Default::default()
        },
        Request {
            prompt: p.into(),
            mode: Mode::TextVideo,
            width: 64,
            height: 64,
            frames: 10,
            ..Default::default()
        },
    )
    .unwrap()
}
fn until(q: &Queue, id: &str, want: Status) -> Job {
    let t = std::time::Instant::now();
    loop {
        let j = q.jobs().into_iter().find(|j| j.id == id).unwrap();
        if j.status == want {
            return j;
        }
        assert!(t.elapsed() < Duration::from_secs(10), "{j:?}");
        thread::sleep(Duration::from_millis(20));
    }
}
#[test]
fn publication_and_deletion_notify_gallery() {
    use std::{
        future::Future,
        task::{Context, Poll, Waker},
    };

    let s = Sandbox::new();
    let q = Queue::open_with(s.0.clone(), fixture).unwrap();
    let changes = q.changes();
    let mut cx = Context::from_waker(Waker::noop());
    let job = until(&q, &insert(&q, &s.0, "ok"), Status::Done);
    assert_eq!(
        std::pin::pin!(changes.next()).poll(&mut cx),
        Poll::Ready(JOBS | GALLERY)
    );
    q.delete_work(&job.id).unwrap();
    assert_eq!(
        std::pin::pin!(changes.next()).poll(&mut cx),
        Poll::Ready(JOBS | GALLERY)
    );
}

#[test]
fn successful_decodable_artifact_only() {
    let s = Sandbox::new();
    let q = Queue::open_with(s.0.clone(), fixture).unwrap();
    for (p, w) in [
        ("fail", Status::Failed),
        ("invalid", Status::Failed),
        ("ok", Status::Done),
    ] {
        let id = insert(&q, &s.0, p);
        let job = until(&q, &id, w);
        assert_eq!(job.output.is_some(), w == Status::Done);
        assert!(job.elapsed_ms.is_some(), "{w:?}");
    }
    assert_eq!(
        fs::read_dir(s.0.join("out"))
            .unwrap()
            .flatten()
            .filter(|e| e.path().is_file())
            .count(),
        1
    );
    drop(q);
    let q = Queue::open_with(s.0.clone(), fixture).unwrap();
    assert_eq!(q.jobs().len(), 3);
}

#[test]
fn saved_video_names_use_date_time_and_stay_unique() {
    let s = Sandbox::new();
    let q = Queue::open_with(s.0.clone(), fixture).unwrap();
    let first = insert(&q, &s.0, "ok");
    let second = insert(&q, &s.0, "ok");
    assert_ne!(first, second);
    for id in [&first, &second] {
        chrono::NaiveDateTime::parse_from_str(id.get(..17).unwrap(), "%Y-%m-%d-%H%M%S").unwrap();
        assert!(id.len() == 17 || id.as_bytes()[17] == b'-', "{id}");
    }
    let done = until(&q, &first, Status::Done);
    assert_eq!(
        done.output.unwrap().file_name().unwrap().to_string_lossy(),
        format!("metis-{first}.mp4")
    );
}

#[test]
fn browser_recent_jobs_only_offers_available_outputs() {
    let s = Sandbox::new();
    let q = Queue::open_with(s.0.clone(), fixture).unwrap();
    let ok = until(&q, &insert(&q, &s.0, "ok"), Status::Done);
    let failed = until(&q, &insert(&q, &s.0, "fail"), Status::Failed);
    assert_eq!(q.snapshot().recent_browser_jobs(10).0, 1);
    assert!(
        !q.snapshot()
            .recent_browser_jobs(10)
            .1
            .iter()
            .any(|job| job.id == failed.id)
    );
    fs::remove_file(ok.published_path()).unwrap();
    let view = q.snapshot();
    let (total, rows) = view.recent_browser_jobs(10);
    assert_eq!(total, 0);
    assert!(rows.is_empty());
}

#[test]
fn running_and_old_queued_tasks_remain_cancellable_after_two_full_batches() {
    let s = Sandbox::new();
    let q = Queue::open_with(s.0.clone(), fixture).unwrap();
    let empty_view = q.snapshot();
    let empty = empty_view.job_page(1);
    assert_eq!((empty.total, empty.index, empty.pages), (0, 0, 1));
    assert!(empty.jobs.is_empty());

    let running = insert(&q, &s.0, "wait");
    until(&q, &running, Status::Running);
    assert_eq!(q.snapshot().job_page(1).jobs[0].id, running);
    assert_eq!(q.snapshot().running_job().unwrap().id, running);
    let settings = Settings {
        outputs: s.0.join("out"),
        ..Default::default()
    };
    let request = Request {
        prompt: "wait".into(),
        ..Default::default()
    };
    let mut waiting = Vec::new();
    for _ in 0..2 {
        waiting.extend(
            q.insert_batch(settings.clone(), vec![request.clone(); 64])
                .unwrap(),
        );
    }
    let view = q.snapshot();
    assert_eq!(view.preview(Some(&waiting[0])).unwrap().id, waiting[0]);
    let first = view.job_page(0);
    let last = view.job_page(usize::MAX);
    assert_eq!((first.total, first.pages, last.index), (129, 2, 1));
    assert_eq!(first.jobs[0].id, running);
    assert_eq!(last.jobs[0].id, running);
    assert_eq!(first.jobs.len(), 121);
    let visible = first.jobs[1..]
        .iter()
        .chain(&last.jobs[1..])
        .map(|job| &job.id);
    assert!(visible.eq(waiting.iter().rev()));
    q.cancel(&last.jobs.last().unwrap().id).unwrap();
    until(&q, &waiting[0], Status::Cancelled);
    q.cancel(&first.jobs[0].id).unwrap();
    until(&q, &running, Status::Cancelled);
}

#[test]
fn status_overview_counts_and_selects_the_visible_job() {
    let s = Sandbox::new();
    let q = Queue::open_with(s.0.clone(), fixture).unwrap();
    let done = until(&q, &insert(&q, &s.0, "ok"), Status::Done);
    let failed = until(&q, &insert(&q, &s.0, "fail"), Status::Failed);
    assert!(q.snapshot().running_job().is_none());
    let (counts, current) = q.snapshot().status_overview(Some(&failed.id), false);
    assert_eq!(current, Some(Status::Failed));
    let count = |status| {
        counts
            .iter()
            .find(|(candidate, _)| *candidate == status)
            .map(|(_, count)| *count)
            .unwrap()
    };
    assert_eq!(count(Status::Queued), 0);
    assert_eq!(count(Status::Running), 0);
    assert_eq!(count(Status::Done), 1);
    assert_eq!(count(Status::Failed), 1);
    assert_eq!(count(Status::Cancelled), 0);
    assert_eq!(count(Status::Interrupted), 0);
    assert_eq!(
        q.snapshot().status_overview(None, false).1,
        Some(Status::Done),
        "empty selection falls back to the displayed finished work"
    );
    assert_eq!(
        q.snapshot().status_overview(Some(&done.id), false).1,
        Some(Status::Done)
    );
    assert_eq!(
        q.snapshot().status_overview(None, true).1,
        Some(Status::Failed),
        "full task list falls back to its newest row"
    );
}

#[test]
fn refuses_playable_output_with_wrong_frame_count() {
    let s = Sandbox::new();
    let q = Queue::open_with(s.0.clone(), fixture).unwrap();
    let id = q
        .insert(
            Settings {
                outputs: s.0.join("out"),
                ..Default::default()
            },
            Request {
                width: 64,
                height: 64,
                frames: 22,
                prompt: "ok".into(),
                ..Default::default()
            },
        )
        .unwrap();
    let job = until(&q, &id, Status::Failed);
    assert_eq!(
        job.message,
        tr!(
            "advanced.20",
            s.0.join("out")
                .join(format!(".metis-{id}.partial/result.mp4"))
                .display()
        )
    );
    assert!(!job.published_path().exists());
}
#[test]
fn cancels_serial_jobs_recovers_and_excludes_second_instance() {
    let s = Sandbox::new();
    let q = Queue::open_with(s.0.clone(), fixture).unwrap();
    assert!(Queue::open_with(s.0.clone(), fixture).is_err());
    let x = insert(&q, &s.0, "wait");
    until(&q, &x, Status::Running);
    let y = insert(&q, &s.0, "ok");
    q.cancel(&y).unwrap();
    q.cancel(&x).unwrap();
    until(&q, &x, Status::Cancelled);
    until(&q, &y, Status::Cancelled);
    let id = insert(&q, &s.0, "ok");
    until(&q, &id, Status::Done);
    assert_eq!(
        fs::read_dir(s.0.join("out"))
            .unwrap()
            .flatten()
            .filter(|e| e.path().is_file())
            .count(),
        1
    );
}
#[test]
fn cancel_stops_workflow_descendants_and_cleans_parts() {
    let s = Sandbox::new();
    let q = Queue::open_with(s.0.clone(), fixture).unwrap();
    let id = insert(&q, &s.0, "tree");
    let partial = s.0.join("out").join(format!(".metis-{id}.partial"));
    let start = std::time::Instant::now();
    let pid = loop {
        if let Ok(v) = fs::read_to_string(partial.join("result.mp4"))
            && let Ok(pid) = v.trim().parse::<u32>()
        {
            break pid;
        }
        assert!(start.elapsed() < Duration::from_secs(3));
        thread::sleep(Duration::from_millis(10));
    };
    fs::create_dir(partial.join("parts")).unwrap();
    fs::write(partial.join("parts/intermediate"), b"test").unwrap();
    q.cancel(&id).unwrap();
    until(&q, &id, Status::Cancelled);
    assert!(!partial.exists());
    let mut gone = false;
    for _ in 0..30 {
        if !Command::new("/bin/kill")
            .args(["-0", &pid.to_string()])
            .output()
            .unwrap()
            .status
            .success()
        {
            gone = true;
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    assert!(gone, "workflow descendant survived cancellation");
}
#[test]
fn deleting_finished_video_removes_only_its_files_and_record() {
    let s = Sandbox::new();
    let q = Queue::open_with(s.0.clone(), fixture).unwrap();
    let first = until(&q, &insert(&q, &s.0, "first"), Status::Done);
    let other = until(&q, &insert(&q, &s.0, "other"), Status::Done);
    let files = WorkFiles::from_job(&first).unwrap();
    assert!(files.output.is_file() && files.poster.is_file());
    q.delete_work(&first.id).unwrap();
    assert!(!files.output.exists() && !files.poster.exists() && !files.stage.exists());
    assert!(!s.0.join("pending-delete.json").exists());
    assert!(other.published_path().is_file() && other.poster_path().is_file());
    drop(q);
    let q = Queue::open_with(s.0.clone(), fixture).unwrap();
    assert_eq!(
        q.jobs().iter().map(|j| &j.id).collect::<Vec<_>>(),
        [&other.id]
    );
}

#[test]
fn delete_job_removes_entries_of_any_status() {
    let s = Sandbox::new();
    let q = Queue::open_with(s.0.clone(), fixture).unwrap();
    let running = insert(&q, &s.0, "wait");
    until(&q, &running, Status::Running);
    let queued = insert(&q, &s.0, "ok");
    q.delete_job(&queued).unwrap();
    assert!(q.jobs().iter().all(|j| j.id != queued));
    q.delete_job(&running).unwrap();
    assert!(q.jobs().iter().all(|j| j.id != running));
    let failed = until(&q, &insert(&q, &s.0, "fail"), Status::Failed);
    q.delete_job(&failed.id).unwrap();
    assert!(q.jobs().iter().all(|j| j.id != failed.id));
    let done = until(&q, &insert(&q, &s.0, "ok"), Status::Done);
    let output = done.output.clone().unwrap();
    q.delete_job(&done.id).unwrap();
    assert!(!output.exists());
    assert!(q.jobs().is_empty());
}

#[test]
fn deletion_refuses_live_inputs_and_unsafe_paths() {
    let s = Sandbox::new();
    let q = Queue::open_with(s.0.clone(), fixture).unwrap();
    let job = until(&q, &insert(&q, &s.0, "ok"), Status::Done);
    let files = WorkFiles::from_job(&job).unwrap();
    let active = q
        .insert(
            job.settings.clone(),
            Request {
                prompt: "wait".into(),
                advanced: crate::model::Options {
                    source: Some(files.output.clone()),
                    ..Default::default()
                },
                ..Default::default()
            },
        )
        .unwrap();
    until(&q, &active, Status::Running);
    assert_eq!(
        q.delete_work(&active).unwrap_err(),
        tr!("queue.delete_invalid")
    );
    assert_eq!(
        q.delete_work(&job.id).unwrap_err(),
        tr!("queue.delete_in_use")
    );
    q.cancel(&active).unwrap();
    until(&q, &active, Status::Cancelled);

    fs::remove_file(&files.poster).unwrap();
    let external = s.0.join("unrelated.jpg");
    fs::write(&external, "keep").unwrap();
    std::os::unix::fs::symlink(&external, &files.poster).unwrap();
    assert!(q.delete_work(&job.id).is_err());
    assert!(files.output.is_file());
    assert_eq!(fs::read(&external).unwrap(), b"keep");
    assert!(q.jobs().iter().any(|j| j.id == job.id));
    let mut invalid = job;
    invalid.output = Some(external);
    assert!(WorkFiles::from_job(&invalid).is_err());
}

#[test]
fn failed_queue_save_puts_both_files_back() {
    let s = Sandbox::new();
    let q = Queue::open_with(s.0.clone(), fixture).unwrap();
    let job = until(&q, &insert(&q, &s.0, "ok"), Status::Done);
    let files = WorkFiles::from_job(&job).unwrap();
    fs::remove_file(s.0.join("queue.json")).unwrap();
    fs::create_dir(s.0.join("queue.json")).unwrap();
    assert!(q.delete_work(&job.id).is_err());
    assert!(files.output.is_file() && files.poster.is_file());
    assert!(!files.stage.exists() && !s.0.join("pending-delete.json").exists());
    assert_eq!(q.jobs()[0].id, job.id);
}

#[test]
fn recovers_interrupted_delete_before_and_after_queue_commit() {
    for committed in [false, true] {
        let s = Sandbox::new();
        let q = Queue::open_with(s.0.clone(), fixture).unwrap();
        let job = until(&q, &insert(&q, &s.0, "ok"), Status::Done);
        let files = WorkFiles::from_job(&job).unwrap();
        drop(q);
        crate::storage::write_json(&s.0, DELETION, &job).unwrap();
        fs::create_dir(&files.stage).unwrap();
        files.stage().unwrap();
        if committed {
            crate::storage::write_json(&s.0, "queue", &Vec::<Job>::new()).unwrap();
        }
        let q = Queue::open_with(s.0.clone(), fixture).unwrap();
        assert_eq!(q.jobs().is_empty(), committed);
        assert_eq!(files.output.is_file(), !committed);
        assert_eq!(files.poster.is_file(), !committed);
        assert!(!files.stage.exists() && !s.0.join("pending-delete.json").exists());
    }
}
#[test]
fn corrupt_history_not_overwritten() {
    let s = Sandbox::new();
    let p = s.0.join("queue.json");
    fs::write(&p, "broken").unwrap();
    assert!(Queue::open_with(s.0.clone(), fixture).is_err());
    assert_eq!(fs::read(p).unwrap(), b"broken");
}
#[test]
fn resumes_pending_without_restarting_interrupted_jobs() {
    let s = Sandbox::new();
    let make = |id: &str, status| Job {
        id: id.into(),
        status,
        settings: Settings {
            outputs: s.0.join("out"),
            ..Default::default()
        },
        request: Arc::new(Request {
            width: 64,
            height: 64,
            frames: 10,
            prompt: "ok".into(),
            ..Default::default()
        }),
        message: String::new(),
        output: None,
        elapsed_ms: None,
    };
    crate::storage::write_json(
        &s.0,
        "queue",
        &[make("prev", Status::Running), make("next", Status::Queued)],
    )
    .unwrap();
    let q = Queue::open_with(s.0.clone(), fixture).unwrap();
    until(&q, "prev", Status::Interrupted);
    let j = until(&q, "next", Status::Done);
    let out = j.output.unwrap();
    assert!(out.is_file());
    assert!(
        out.parent()
            .unwrap()
            .join(".metis-previews/next.jpg")
            .is_file()
    );
}

#[test]
fn recovers_published_output_when_history_was_not_saved() {
    let s = Sandbox::new();
    let out = s.0.join("out");
    fs::create_dir_all(&out).unwrap();
    let job = Job {
        id: "published".into(),
        request: Arc::new(Request {
            width: 64,
            height: 64,
            frames: 10,
            prompt: "ok".into(),
            ..Default::default()
        }),
        settings: Settings {
            outputs: out.clone(),
            ..Default::default()
        },
        status: Status::Running,
        message: String::new(),
        output: None,
        elapsed_ms: None,
    };
    fs::write(
        job.published_path(),
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/av64.mp4"
        )),
    )
    .unwrap();
    let invalid = Job {
        id: "invalid-output".into(),
        ..job.clone()
    };
    fs::write(invalid.published_path(), b"not a video").unwrap();
    crate::storage::write_json(&s.0, "queue", &[job, invalid]).unwrap();
    let q = Queue::open_with(s.0.clone(), fixture).unwrap();
    let recovered = q.jobs().into_iter().find(|j| j.id == "published").unwrap();
    assert_eq!(recovered.status, Status::Done);
    assert_eq!(recovered.output, Some(recovered.published_path()));
    drop(q);
    let saved: Vec<Job> = crate::storage::read_json(&s.0.join("queue.json"))
        .unwrap()
        .unwrap();
    assert_eq!(saved[0].status, Status::Done);
    assert_eq!(saved[1].status, Status::Interrupted);
}

#[test]
fn model_migration_waits_for_lock_and_preserves_conflicting_directories() {
    let s = Sandbox::new();
    let home = s.0.join("home");
    let legacy = s.0.join("models");
    let target = crate::config::models_dir(&home);
    fs::create_dir(&legacy).unwrap();
    fs::write(legacy.join("a"), "A").unwrap();
    let settings = Settings {
        models: legacy.clone(),
        ..Default::default()
    };
    crate::storage::save_settings(&s.0, &settings).unwrap();
    let guard = File::create(s.0.join("queue.lock")).unwrap();
    guard.try_lock().unwrap();
    assert!(Queue::open(s.0.clone(), &home).is_err());
    assert!(legacy.join("a").is_file());
    assert!(!target.exists());
    guard.unlock().unwrap();
    fs::create_dir_all(&target).unwrap();
    fs::write(target.join("b"), "B").unwrap();
    let (q, loaded, warning) = Queue::open(s.0.clone(), &home).unwrap();
    assert!(!warning.is_empty());
    assert_eq!(loaded.models, legacy);
    let saved: Settings = crate::storage::read_json(&s.0.join("settings.json"))
        .unwrap()
        .unwrap();
    assert_eq!(saved.models, legacy);
    assert_eq!(fs::read(legacy.join("a")).unwrap(), b"A");
    assert_eq!(fs::read(target.join("b")).unwrap(), b"B");
    drop(q);
}

#[test]
fn model_migration_recovers_before_worker_only_for_default_queued_jobs() {
    for interrupted in [false, true] {
        let s = Sandbox::new();
        let home = s.0.join("home");
        let target = crate::config::models_dir(&home);
        let legacy = s.0.join("models");
        let custom = s.0.join("custom");
        fs::create_dir_all(&legacy).unwrap();
        fs::write(legacy.join("weight"), "model").unwrap();
        let settings = Settings {
            models: legacy.clone(),
            outputs: s.0.join("out"),
            ..Default::default()
        };
        crate::storage::save_settings(&s.0, &settings).unwrap();
        let make = |id: &str, status, models| Job {
            id: id.to_owned(),
            status,
            settings: Settings {
                models,
                ..settings.clone()
            },
            request: Arc::new(Request {
                width: 64,
                height: 64,
                frames: 10,
                prompt: "ok".into(),
                ..Default::default()
            }),
            message: String::new(),
            output: None,
            elapsed_ms: None,
        };
        crate::storage::write_json(
            &s.0,
            "queue",
            &[
                make("old", Status::Interrupted, legacy.clone()),
                make("pending", Status::Queued, legacy.clone()),
                make("custom", Status::Queued, custom.clone()),
            ],
        )
        .unwrap();
        if interrupted {
            // Process stopped after rename, before either JSON snapshot was saved.
            crate::config::migrate_legacy_models(&home, &s.0).unwrap();
        }
        let (q, loaded, warning) = Queue::start(s.0.clone(), &home, |settings, r, p| {
            if !settings.models.join("weight").is_file() {
                return Err("unavailable".into());
            }
            fixture(settings, r, p)
        })
        .unwrap();
        assert!(warning.is_empty());
        assert_eq!(loaded.models, target);
        assert_eq!(until(&q, "pending", Status::Done).settings.models, target);
        assert_eq!(until(&q, "custom", Status::Failed).settings.models, custom);
        drop(q);
        let (q, settings, warning) = Queue::open(s.0.clone(), &home).unwrap();
        assert!(warning.is_empty());
        assert_eq!(settings.models, target);
        let saved: Vec<Job> = crate::storage::read_json(&s.0.join("queue.json"))
            .unwrap()
            .unwrap();
        assert_eq!(saved[0].settings.models, legacy);
        assert_eq!(saved[1].settings.models, target);
        assert_eq!(saved[2].settings.models, custom);
        drop(q);
    }
}

#[test]
fn model_migration_leaves_custom_configuration_alone() {
    let s = Sandbox::new();
    let home = s.0.join("home");
    let legacy = s.0.join("models");
    fs::create_dir(&legacy).unwrap();
    let custom = s.0.join("mine");
    crate::storage::save_settings(
        &s.0,
        &Settings {
            models: custom.clone(),
            ..Default::default()
        },
    )
    .unwrap();
    let (_q, settings, warning) = Queue::open(s.0.clone(), &home).unwrap();
    assert!(warning.is_empty());
    assert_eq!(settings.models, custom);
    assert!(legacy.is_dir());
    assert!(!crate::config::models_dir(&home).exists());
}

#[test]
fn directory_sync_failure_after_rename_does_not_roll_back_the_queue() {
    let s = Sandbox::new();
    let q = Queue::open_with(s.0.clone(), fixture).unwrap();
    let running = insert(&q, &s.0, "wait");
    until(&q, &running, Status::Running);
    crate::json::fail_next_sync("queue");
    let id = insert(&q, &s.0, "ok");
    let saved = || {
        crate::storage::read_json::<Vec<Job>>(&s.0.join("queue.json"))
            .unwrap()
            .unwrap()
    };
    assert_eq!(saved()[1].id, id);
    assert_eq!(q.jobs()[0].id, id);
    crate::json::fail_next_sync("queue");
    q.cancel(&id).unwrap();
    assert_eq!(saved()[1].status, Status::Cancelled);
    assert_eq!(q.jobs()[0].status, Status::Cancelled);
    q.cancel(&running).unwrap();
}

#[test]
fn deletion_waits_for_durable_intent_and_durable_queue_before_cleanup() {
    let s = Sandbox::new();
    let q = Queue::open_with(s.0.clone(), fixture).unwrap();
    let job = until(&q, &insert(&q, &s.0, "ok"), Status::Done);
    let files = WorkFiles::from_job(&job).unwrap();
    crate::json::fail_next_sync(DELETION);
    assert!(q.delete_work(&job.id).is_err());
    assert_eq!(q.jobs().len(), 1);
    assert!(files.output.exists());
    crate::json::fail_next_sync("queue");
    assert!(q.delete_work(&job.id).is_err());
    assert!(q.jobs().is_empty());
    assert!(!files.output.exists());
    assert!(files.stage.join("output").exists());
    assert!(s.0.join("pending-delete.json").exists());
    drop(q);
    let q = Queue::open_with(s.0.clone(), fixture).unwrap();
    assert!(q.jobs().is_empty());
    assert!(!files.stage.exists());
    assert!(!s.0.join("pending-delete.json").exists());
}

#[test]
fn model_migration_does_not_assume_an_unrelated_target_was_moved() {
    let s = Sandbox::new();
    let home = s.0.join("home");
    let legacy = s.0.join("models");
    let target = crate::config::models_dir(&home);
    fs::create_dir_all(&target).unwrap();
    fs::write(target.join("other"), "unrelated").unwrap();
    crate::storage::save_settings(
        &s.0,
        &Settings {
            models: legacy.clone(),
            ..Default::default()
        },
    )
    .unwrap();
    let (_q, settings, _) = Queue::open(s.0.clone(), &home).unwrap();
    assert_eq!(settings.models, legacy);
}

#[test]
fn recent_history_limits_do_not_change_totals_or_completion_order() {
    let s = Sandbox::new();
    let q = Queue::open_with(s.0.clone(), fixture).unwrap();
    let first = until(&q, &insert(&q, &s.0, "ok"), Status::Done);
    let second = until(&q, &insert(&q, &s.0, "ok"), Status::Done);
    let failed = until(&q, &insert(&q, &s.0, "fail"), Status::Failed);
    let view = q.snapshot();
    let (count, rows) = view.recent_jobs(1, true);
    assert_eq!(count, 2);
    assert_eq!(rows[0].id, second.id);
    assert_eq!(view.preview(Some(&first.id)).unwrap().id, first.id);
    assert_eq!(view.preview(Some("missing")).unwrap().id, second.id);
    assert_eq!(q.snapshot().recent_jobs(1, false).1[0].id, failed.id);
    q.delete_work(&second.id).unwrap();
    assert_eq!(q.snapshot().recent_jobs(1, true).1[0].id, first.id);
}

#[test]
#[ignore = "local queue read benchmark, excludes GPUI and rendering"]
fn queue_read_cost() {
    let s = Sandbox::new();
    let q = Queue::open_with(s.0.clone(), fixture).unwrap();
    let request = Arc::new(Request::default());
    let output = s.0.join("fixture.mp4");
    fs::write(&output, "fixture").unwrap();
    {
        let mut state = lock(&q.0.shared.state);
        state.jobs.extend((0..5000).map(|i| Job {
            id: i.to_string(),
            status: Status::Done,
            settings: Settings::default(),
            request: request.clone(),
            output: Some(output.clone()),
            elapsed_ms: None,
            message: "completed".into(),
        }));
    }
    let build = std::time::Instant::now();
    let snapshot = q.snapshot();
    eprintln!(
        "snapshot with output and poster checks: {:?}",
        build.elapsed()
    );
    let now = std::time::Instant::now();
    for _ in 0..100 {
        std::hint::black_box(snapshot.recent_browser_jobs(8));
        std::hint::black_box(snapshot.recent_jobs(120, true));
        std::hint::black_box(snapshot.recent_jobs(120, false));
        std::hint::black_box(snapshot.status_overview(Some("2500"), false));
    }
    eprintln!("5000 tasks, 100 read groups: {:?}", now.elapsed());
}

#[test]
fn queue_snapshot_is_stable_until_refresh_and_progress_targets_one_job() {
    let s = Sandbox::new();
    let q = Queue::open_with(s.0.clone(), fixture).unwrap();
    let done = until(&q, &insert(&q, &s.0, "ok"), Status::Done);
    let running = insert(&q, &s.0, "wait");
    until(&q, &running, Status::Running);
    let mut view = q.snapshot();
    assert_eq!(view.poster(&done), Some(done.poster_path()));
    fs::remove_file(done.published_path()).unwrap();
    fs::remove_file(done.poster_path()).unwrap();
    view.update_progress(&running, "warmup".into());
    view.update_progress(&done.id, "late".into());
    assert_eq!(view.job_page(0).jobs[0].message, "warmup");
    assert_eq!(view.recent_browser_jobs(8).0, 2);
    assert!(view.poster(&done).is_some());
    let refreshed = q.snapshot();
    assert_eq!(refreshed.recent_browser_jobs(8).0, 1);
    assert!(refreshed.poster(&done).is_none());
    q.cancel(&running).unwrap();
}
