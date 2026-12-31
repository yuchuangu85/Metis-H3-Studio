use super::*;

#[test]
fn missing_history_cannot_confirm_a_staged_delete() {
    let s = Sandbox::new();
    let queue = Queue::open_with(s.0.clone(), fixture).unwrap();
    let job = until(&queue, &insert(&queue, &s.0, "ok"), Status::Done);
    drop(queue);
    let files = WorkFiles::from_job(&job).unwrap();
    crate::storage::write_json(&s.0, DELETION, &job).unwrap();
    fs::create_dir(&files.stage).unwrap();
    files.stage().unwrap();
    let path = s.0.join("queue.json");
    let backup = s.0.join("queue.backup");
    fs::rename(&path, &backup).unwrap();

    let opened = Queue::open_with(s.0.clone(), fixture);
    assert!(files.stage.join("output").is_file());
    assert!(files.stage.join("poster").is_file());
    assert!(s.0.join("pending-delete.json").is_file());
    assert!(!path.exists());
    assert!(opened.err().unwrap().contains("queue.json"));

    // Once the original decision is available, ordinary recovery can finish.
    fs::rename(backup, &path).unwrap();
    let queue = Queue::open_with(s.0.clone(), fixture).unwrap();
    assert_eq!(queue.jobs()[0].id, job.id);
    assert!(files.output.is_file() && files.poster.is_file());
    assert!(!files.stage.exists());
}

#[test]
fn idle_restart_preserves_history_file_until_the_next_mutation() {
    let s = Sandbox::new();
    let path = s.0.join("queue.json");
    let queue = Queue::open_with(s.0.clone(), fixture).unwrap();
    assert!(path.is_file());
    let id = insert(&queue, &s.0, "ok");
    until(&queue, &id, Status::Done);
    drop(queue);
    // Keep the previous inode alive across the restart, even on filesystems
    // which immediately recycle inode numbers after an atomic replacement.
    let previous = File::open(&path).unwrap();
    let inode = previous.metadata().unwrap().ino();
    let queue = Queue::open_with(s.0.clone(), fixture).unwrap();
    assert_eq!(queue.jobs()[0].id, id);
    assert_eq!(fs::metadata(&path).unwrap().ino(), inode);
    queue.delete_job(&id).unwrap();
    assert_ne!(fs::metadata(&path).unwrap().ino(), inode);
    drop(queue);
    assert!(
        Queue::open_with(s.0.clone(), fixture)
            .unwrap()
            .jobs()
            .is_empty()
    );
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
fn startup_lock_is_released_even_if_another_descriptor_is_still_open() {
    let s = Sandbox::new();
    let guard = QueueLock::acquire(&s.0).unwrap();
    // A concurrent spawn can inherit the same open file description until exec.
    let inherited = guard.0.try_clone().unwrap();
    assert!(QueueLock::acquire(&s.0).is_err());
    drop(guard); // e.g. restore returned an error, before Owner existed
    let retry = QueueLock::acquire(&s.0).unwrap();
    drop(inherited);
    assert!(QueueLock::acquire(&s.0).is_err());
    drop(retry);
}
