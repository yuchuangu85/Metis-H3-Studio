//! Shared, read-only projection for the workspace panels. Build on a background
//! thread, after releasing the queue lock. Progress messages update one row.
use super::{Job, Queue, STATUS_ORDER, Status, lock, status_index};
use std::{collections::HashMap, path::PathBuf, sync::Arc};

const PAGE_SIZE: usize = 120;

pub(crate) struct JobPage<'a> {
    pub total: usize,
    pub index: usize,
    pub pages: usize,
    pub jobs: Vec<&'a Job>,
}

#[derive(Default)]
struct JobIndex {
    row: usize,
    has_poster: bool,
    has_output: bool,
    has_source: bool,
    failed: bool,
}

#[derive(Default)]
pub(crate) struct QueueSnapshot {
    jobs: Vec<Arc<Job>>,
    by_id: HashMap<Box<str>, JobIndex>,
    completed: Vec<Arc<Job>>,
    keyframes: HashMap<u64, Vec<usize>>,
    browser: Vec<usize>,
    failed: Vec<usize>,
    counts: [usize; 6],
    running: Option<usize>,
}

impl Queue {
    pub fn snapshot(&self) -> QueueSnapshot {
        let jobs = lock(&self.0.shared.state).jobs.clone();
        QueueSnapshot::build(jobs)
    }

    pub fn progress(&self) -> Option<(String, String)> {
        let state = lock(&self.0.shared.state);
        state
            .jobs
            .get(state.cursor)
            .filter(|j| j.status == Status::Running)
            .map(|j| (j.id.clone(), j.message.clone()))
    }
}

impl QueueSnapshot {
    pub(crate) fn build(mut jobs: Vec<Arc<Job>>) -> Self {
        jobs.reverse();
        let mut view = Self {
            by_id: HashMap::with_capacity(jobs.len()),
            jobs,
            ..Self::default()
        };
        for (i, job) in view.jobs.iter().enumerate() {
            let index = view.by_id.entry(job.id.as_str().into()).or_default();
            index.row = i;
            view.counts[status_index(job.status)] += 1;
            match job.status {
                Status::Done => {
                    view.completed.push(Arc::clone(job));
                    if job.request.mode == crate::model::Mode::Image {
                        view.keyframes.entry(job.request.seed).or_default().push(i);
                    }
                    index.has_output = job.output.as_ref().is_some_and(|path| path.is_file());
                    if index.has_output {
                        view.browser.push(i);
                    }
                    // Remember availability, not a second owned path per completed job.
                    index.has_poster = job.poster_path().is_file();
                    // Only probe sources that can actually be compared. Never stat
                    // a source or poster on every AVPlayer frame in the UI.
                    index.has_source = job.request.advanced.source.as_ref().is_some_and(|source| {
                        (index.has_poster
                            || (index.has_output && crate::backend::image_output(&job.request)))
                            && source.is_file()
                    });
                }
                Status::Running => {
                    view.running = Some(i);
                    view.browser.push(i);
                }
                Status::Queued => view.browser.push(i),
                Status::Failed => {
                    index.failed = true;
                    view.failed.push(i);
                }
                _ => {}
            }
        }
        view
    }

    /// Seed narrows the search; the board still checks the full request.
    pub(crate) fn keyframe_candidates(
        &self,
        seed: u64,
    ) -> impl Iterator<Item = (&crate::model::Request, &std::path::Path)> {
        self.keyframes
            .get(&seed)
            .into_iter()
            .flatten()
            .filter_map(|&i| {
                let job = &self.jobs[i];
                Some((job.request.as_ref(), job.output.as_deref()?))
            })
    }

    pub(crate) fn new_failures(&self, previous: &Self) -> Vec<String> {
        self.failed
            .iter()
            .map(|&i| &self.jobs[i])
            .filter(|job| {
                !previous
                    .by_id
                    .get(job.id.as_str())
                    .is_some_and(|index| index.failed)
            })
            .map(|job| job.message.clone())
            .collect()
    }

    pub fn update_progress(&mut self, id: &str, message: String) -> bool {
        if let Some(i) = self.running
            && self.jobs[i].id == id
            && self.jobs[i].message != message
        {
            Arc::make_mut(&mut self.jobs[i]).message = message;
            return true;
        }
        false
    }

    pub fn preview(&self, selected: Option<&str>) -> Option<&Job> {
        selected
            .and_then(|id| self.by_id.get(id).map(|index| &self.jobs[index.row]))
            .or_else(|| self.completed.first())
            .map(Arc::as_ref)
    }

    /// The job the queue is actively generating right now, if any.
    pub fn running_job(&self) -> Option<&Job> {
        self.running.map(|i| self.jobs[i].as_ref())
    }

    pub fn has_output(&self, job: &Job) -> bool {
        self.by_id
            .get(job.id.as_str())
            .is_some_and(|index| index.has_output)
    }

    pub fn comparison_source(&self, job: &Job) -> Option<&std::path::Path> {
        let index = self
            .by_id
            .get(job.id.as_str())
            .filter(|index| index.has_source)?;
        self.jobs[index.row].request.advanced.source.as_deref()
    }

    pub fn poster(&self, job: &Job) -> Option<PathBuf> {
        let index = self.by_id.get(job.id.as_str())?;
        index.has_poster.then(|| self.jobs[index.row].poster_path())
    }

    pub fn recent_jobs(&self, limit: usize, completed_only: bool) -> (usize, &[Arc<Job>]) {
        let jobs = if completed_only {
            &self.completed
        } else {
            &self.jobs
        };
        (jobs.len(), &jobs[..limit.min(jobs.len())])
    }

    pub fn recent_browser_jobs(
        &self,
        limit: usize,
    ) -> (usize, impl ExactSizeIterator<Item = &Job>) {
        (
            self.browser.len(),
            self.browser
                .iter()
                .take(limit)
                .map(|&i| self.jobs[i].as_ref()),
        )
    }

    pub fn status_overview(
        &self,
        selected: Option<&str>,
        latest_any: bool,
    ) -> ([(Status, usize); 6], Option<Status>) {
        let current = selected
            .and_then(|id| self.by_id.get(id).map(|index| &self.jobs[index.row]))
            .or_else(|| {
                if latest_any {
                    None
                } else {
                    self.completed.first()
                }
            })
            .or_else(|| self.jobs.first());
        (
            STATUS_ORDER.map(|status| (status, self.counts[status_index(status)])),
            current.map(|j| j.status),
        )
    }

    pub fn job_page(&self, requested: usize) -> JobPage<'_> {
        let total = self.jobs.len();
        let history = total - usize::from(self.running.is_some());
        let pages = history.div_ceil(PAGE_SIZE).max(1);
        let index = requested.min(pages - 1);
        let start = index * PAGE_SIZE;
        // The running job is pinned once, outside the numbered history rows.
        let running = self.running.unwrap_or(total);
        let rows = (start..(start + PAGE_SIZE).min(history))
            .map(|i| self.jobs[i + usize::from(i >= running)].as_ref());
        let jobs = self.running_job().into_iter().chain(rows).collect();
        JobPage {
            total,
            index,
            pages,
            jobs,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_files_remain_consistent_until_the_next_snapshot() {
        let dir = std::env::temp_dir().join(format!("metis-view-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let source = dir.join("original.png");
        let output = dir.join("result.png");
        let mut request = crate::model::Request {
            mode: crate::model::Mode::Repaint,
            ..Default::default()
        };
        request.advanced.source = Some(source.clone());
        let job = Arc::new(Job {
            id: "image".into(),
            request: Arc::new(request),
            settings: Default::default(),
            status: Status::Done,
            message: String::new(),
            output: Some(output.clone()),
            elapsed_ms: None,
        });
        std::fs::write(&source, b"input").unwrap();
        std::fs::write(&output, b"result").unwrap();
        let before = QueueSnapshot::build(vec![job.clone()]);
        std::fs::remove_file(&source).unwrap();
        let removed_source = QueueSnapshot::build(vec![job.clone()]);
        std::fs::remove_dir_all(&dir).unwrap();
        let after = QueueSnapshot::build(vec![job.clone()]);
        assert!(before.has_output(&job));
        assert_eq!(before.comparison_source(&job), Some(source.as_path()));
        assert!(removed_source.has_output(&job));
        assert!(removed_source.comparison_source(&job).is_none());
        assert!(!after.has_output(&job));
        assert!(after.comparison_source(&job).is_none());
    }

    #[test]
    fn pages_skip_the_pinned_job_even_at_a_page_boundary() {
        let count = PAGE_SIZE * 2 + 2;
        for running in [0, PAGE_SIZE - 1, PAGE_SIZE, PAGE_SIZE + 1, count - 1] {
            let jobs = (0..count)
                .rev()
                .map(|i| {
                    Arc::new(Job {
                        id: i.to_string(),
                        request: Default::default(),
                        settings: Default::default(),
                        status: if i == running {
                            Status::Running
                        } else {
                            Status::Queued
                        },
                        message: String::new(),
                        output: None,
                        elapsed_ms: None,
                    })
                })
                .collect();
            let view = QueueSnapshot::build(jobs);
            let mut expected = (0..count).filter(|&i| i != running);
            for (index, length) in [PAGE_SIZE, PAGE_SIZE, 1].into_iter().enumerate() {
                let page = view.job_page(index);
                assert_eq!((page.index, page.pages, page.total), (index, 3, count));
                assert_eq!(page.jobs.len(), length + 1);
                assert_eq!(page.jobs[0].id, running.to_string());
                for row in &page.jobs[1..] {
                    assert_eq!(row.id, expected.next().unwrap().to_string());
                }
            }
            assert_eq!(expected.next(), None);
        }
    }
}
