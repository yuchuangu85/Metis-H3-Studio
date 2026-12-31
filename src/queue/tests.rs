use super::delete::{DELETION, WorkFiles};
use super::*;
use crate::model::{Mode, Request};
use std::time::{SystemTime, UNIX_EPOCH};
mod bench;
mod legacy;
mod removal;
mod resident;
mod startup;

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
            .any(|job| job.id == failed.id)
    );
    fs::remove_file(ok.published_path()).unwrap();
    let view = q.snapshot();
    let (total, rows) = view.recent_browser_jobs(10);
    assert_eq!(total, 0);
    assert_eq!(rows.len(), 0);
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
fn keyframe_index_skips_different_requests_and_falls_back_after_external_removal() {
    let s = Sandbox::new();
    let q = Queue::open_with(s.0.clone(), fixture).unwrap();
    let shot = Request {
        mode: Mode::Image,
        prompt: "match".into(),
        ..Default::default()
    };
    let mut state = lock(&q.0.shared.state);
    for (id, seed, width) in [
        ("old", shot.seed, shot.width),
        ("new", shot.seed, shot.width),
        ("other", shot.seed, shot.width + 32),
        ("different", shot.seed + 1, shot.width),
    ] {
        let output = s.0.join(id);
        fs::write(&output, b"image").unwrap();
        state.jobs.push(Arc::new(Job {
            id: id.into(),
            status: Status::Done,
            settings: Settings::default(),
            request: Arc::new(Request {
                seed,
                width,
                ..shot.clone()
            }),
            output: Some(output),
            elapsed_ms: None,
            message: String::new(),
        }));
    }
    drop(state);
    let snapshot = q.snapshot();
    assert_eq!(snapshot.keyframe_candidates(shot.seed).count(), 3);
    let lookup = || {
        crate::board::matching_keyframe(
            &shot,
            snapshot.keyframe_candidates(shot.seed),
            backend::file,
        )
    };
    assert_eq!(lookup().unwrap(), s.0.join("new"));
    fs::remove_file(s.0.join("new")).unwrap();
    assert_eq!(lookup().unwrap(), s.0.join("old"));
}

#[test]
fn failures_are_reported_once_in_newest_first_order() {
    let s = Sandbox::new();
    let q = Queue::open_with(s.0.clone(), fixture).unwrap();
    let old = until(&q, &insert(&q, &s.0, "fail"), Status::Failed);
    let waiting = insert(&q, &s.0, "wait");
    until(&q, &waiting, Status::Running);
    let first = insert(&q, &s.0, "invalid");
    let before = q.snapshot();
    assert_eq!(
        before.new_failures(&QueueSnapshot::default()),
        [old.message]
    );
    q.cancel(&waiting).unwrap();
    let first = until(&q, &first, Status::Failed);
    let last = until(&q, &insert(&q, &s.0, "fail"), Status::Failed);
    let after = q.snapshot();
    assert_ne!(first.message, last.message);
    assert_eq!(after.new_failures(&before), [last.message, first.message]);
    assert!(q.snapshot().new_failures(&after).is_empty());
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
        state.jobs.extend((0..5000).map(|i| {
            Arc::new(Job {
                id: i.to_string(),
                status: Status::Done,
                settings: Settings::default(),
                request: request.clone(),
                output: Some(output.clone()),
                elapsed_ms: None,
                message: "completed".into(),
            })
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
        let (count, recent) = snapshot.recent_browser_jobs(8);
        std::hint::black_box(count);
        for job in recent {
            std::hint::black_box(job);
        }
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
    assert!(view.update_progress(&running, "warmup".into()));
    assert!(!view.update_progress(&running, "warmup".into()));
    assert!(!view.update_progress(&done.id, "late".into()));
    assert_eq!(view.job_page(0).jobs[0].message, "warmup");
    assert_eq!(view.recent_browser_jobs(8).0, 2);
    assert!(view.poster(&done).is_some());
    let refreshed = q.snapshot();
    assert_ne!(refreshed.running_job().unwrap().message, "warmup");
    assert!(std::ptr::eq(
        view.preview(Some(&done.id)).unwrap(),
        refreshed.preview(Some(&done.id)).unwrap()
    ));
    assert_eq!(refreshed.recent_browser_jobs(8).0, 1);
    assert!(refreshed.poster(&done).is_none());
    q.cancel(&running).unwrap();
}
