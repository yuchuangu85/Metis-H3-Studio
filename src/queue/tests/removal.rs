use super::*;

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
fn deleting_before_or_at_the_running_slot_preserves_fifo_and_progress() {
    let s = Sandbox::new();
    let q = Queue::open_with(s.0.clone(), fixture).unwrap();
    let completed = until(&q, &insert(&q, &s.0, "ok"), Status::Done);
    let failed = until(&q, &insert(&q, &s.0, "fail"), Status::Failed);
    let running = insert(&q, &s.0, "wait");
    until(&q, &running, Status::Running);
    let next = insert(&q, &s.0, "wait");
    let last = insert(&q, &s.0, "wait");
    let before = q.snapshot();
    q.delete_job(&failed.id).unwrap();
    assert_eq!(q.progress().unwrap().0, running);
    crate::json::fail_next_sync("queue");
    assert!(q.delete_work(&completed.id).is_err());
    assert!(q.snapshot().recent_jobs(1, true).1.is_empty());
    assert_eq!(q.progress().unwrap().0, running);
    q.delete_job(&running).unwrap();
    until(&q, &next, Status::Running);
    assert_eq!(q.progress().unwrap().0, next);
    assert_eq!(
        q.snapshot().preview(Some(&last)).unwrap().status,
        Status::Queued
    );
    assert_eq!(before.preview(Some(&next)).unwrap().status, Status::Queued);
    assert_eq!(before.running_job().unwrap().id, running);
    q.cancel(&last).unwrap();
    q.cancel(&next).unwrap();
    until(&q, &next, Status::Cancelled);
    assert!(q.progress().is_none());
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
    let running = insert(&q, &s.0, "wait");
    until(&q, &running, Status::Running);
    fs::remove_file(s.0.join("queue.json")).unwrap();
    fs::create_dir(s.0.join("queue.json")).unwrap();
    assert!(q.delete_work(&job.id).is_err());
    assert!(files.output.is_file() && files.poster.is_file());
    assert!(!files.stage.exists() && !s.0.join("pending-delete.json").exists());
    assert_eq!(q.jobs()[1].id, job.id);
    assert_eq!(q.progress().unwrap().0, running);
    assert!(q.delete_job(&running).is_err());
    assert_eq!(q.progress().unwrap().0, running);
    fs::remove_dir(s.0.join("queue.json")).unwrap();
    q.cancel(&running).unwrap();
    until(&q, &running, Status::Cancelled);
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
