//! For a baseline, copy this file into the old tree and add `mod bench;` in queue/tests.rs.
//! METIS_HISTORY_JOBS=5000/10000/50000 measures full-history I/O. On macOS, run
//! the release test binary under `/usr/bin/time -l` to measure peak RSS without Cargo.
use super::*;
use std::{hint::black_box, time::Instant};

#[test]
#[ignore = "local queue persistence and history benchmark; no rendering or UI"]
fn queue_history_cost() {
    let size = std::env::var("METIS_HISTORY_JOBS").ok().map(|v| {
        let n: usize = v.parse().expect("METIS_HISTORY_JOBS must be a job count");
        assert!((1..=50_000).contains(&n));
        n
    });
    let count = size.unwrap_or(5000);
    let s = Sandbox::new();
    let q = Queue::open_with(s.0.clone(), fixture).unwrap();
    let settings = Settings {
        engine: s.0.join("engine"),
        models: s.0.join("models"),
        outputs: s.0.join("out"),
        ..Default::default()
    };
    fs::create_dir_all(settings.outputs.join(".metis-previews")).unwrap();
    let jobs: Vec<Job> = (0..count)
        .map(|i| {
            let mut job = Job {
                id: format!("history-{i}"),
                status: Status::Failed,
                settings: settings.clone(),
                request: Arc::new(Request::default()),
                output: None,
                elapsed_ms: Some(1000),
                message: "fixture".into(),
            };
            if i % 2 == 0 {
                job.status = Status::Done;
                job.output = Some(job.published_path());
                fs::write(job.output.as_ref().unwrap(), b"output").unwrap();
                fs::write(job.poster_path(), b"poster").unwrap();
            }
            job
        })
        .collect();
    let disk = &jobs[..size.unwrap_or(512)];
    let path = s.0.join("history.json");
    for _ in 0..3 {
        let start = Instant::now();
        crate::storage::write_json(&s.0, "history", disk).unwrap();
        let write = start.elapsed();
        let start = Instant::now();
        let read = crate::storage::read_json::<Vec<Job>>(&path)
            .unwrap()
            .unwrap();
        let elapsed = start.elapsed();
        assert_eq!(read.len(), disk.len());
        eprintln!(
            "{} jobs ({} bytes): write {write:?}, read {elapsed:?}",
            disk.len(),
            fs::metadata(&path).unwrap().len()
        );
    }
    {
        let mut state = lock(&q.0.shared.state);
        for job in jobs {
            state.jobs.push(job.into());
        }
    }
    for _ in 0..3 {
        // Measure the locked parts separately from filesystem probes, UI work
        // and lock acquisition. No worker is mutating this terminal history.
        let state = lock(&q.0.shared.state);
        let start = Instant::now();
        let rows = black_box(state.jobs.clone());
        let copy = start.elapsed();
        let start = Instant::now();
        save(&q.0.shared, &state.jobs).unwrap();
        let commit = start.elapsed();
        drop(state);
        drop(rows);
        eprintln!("{count} jobs: locked snapshot copy {copy:?}, locked save {commit:?}");
        let start = Instant::now();
        for _ in 0..10 {
            let view = black_box(q.snapshot());
            assert_eq!(view.recent_browser_jobs(0).0, count.div_ceil(2));
        }
        let snapshots = start.elapsed();
        let start = Instant::now();
        for _ in 0..5000 {
            assert!(black_box(q.progress()).is_none());
        }
        eprintln!(
            "{count} jobs: 10 snapshots {snapshots:?}, 5000 idle progress checks {:?}",
            start.elapsed()
        );
        let view = q.snapshot();
        let pages = view.job_page(0).pages;
        let start = Instant::now();
        let mut seen = 0;
        for i in 0..pages {
            let page = black_box(view.job_page(i));
            assert_eq!((page.index, page.total), (i, count));
            seen += page.jobs.len();
        }
        let elapsed = start.elapsed();
        assert_eq!(seen, count);
        assert_eq!(view.job_page(usize::MAX).index, pages - 1);
        eprintln!("{count} jobs: {pages} pages {elapsed:?}");
    }
    drop(q);
    for _ in 0..3 {
        let start = Instant::now();
        let queue = Queue::open_with(s.0.clone(), fixture).unwrap();
        let opened = start.elapsed();
        assert_eq!(lock(&queue.0.shared.state).jobs.len(), count);
        eprintln!("{count} jobs: idle restart {opened:?}");
    }
}
