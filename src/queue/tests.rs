use super::delete::{DELETION, WorkFiles};
use super::*;
use crate::model::{Mode, Request};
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
        assert_eq!(until(&q, &id, w).output.is_some(), w == Status::Done)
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
fn browser_recent_jobs_only_offers_available_outputs() {
    let s = Sandbox::new();
    let q = Queue::open_with(s.0.clone(), fixture).unwrap();
    let ok = until(&q, &insert(&q, &s.0, "ok"), Status::Done);
    let failed = until(&q, &insert(&q, &s.0, "fail"), Status::Failed);
    assert_eq!(q.recent_browser_jobs(10).0, 1);
    assert!(
        !q.recent_browser_jobs(10)
            .1
            .iter()
            .any(|job| job.id == failed.id)
    );
    fs::remove_file(ok.published_path()).unwrap();
    let (total, rows) = q.recent_browser_jobs(10);
    assert_eq!(total, 0);
    assert!(rows.is_empty());
}

#[test]
fn status_overview_counts_and_selects_the_visible_job() {
    let s = Sandbox::new();
    let q = Queue::open_with(s.0.clone(), fixture).unwrap();
    let done = until(&q, &insert(&q, &s.0, "ok"), Status::Done);
    let failed = until(&q, &insert(&q, &s.0, "fail"), Status::Failed);
    let (counts, current) = q.status_overview(Some(&failed.id), false);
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
        q.status_overview(None, false).1,
        Some(Status::Done),
        "empty selection falls back to the displayed finished work"
    );
    assert_eq!(
        q.status_overview(Some(&done.id), false).1,
        Some(Status::Done)
    );
    assert_eq!(
        q.status_overview(None, true).1,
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
