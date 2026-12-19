//! Shared, read-only projection for the workspace panels. Build on a background
//! thread, after releasing the queue lock. Progress messages update one row.
use super::{Job, Queue, STATUS_ORDER, Status, lock, status_index};
use std::{collections::HashMap, path::PathBuf};

const PAGE_SIZE: usize = 120;

pub(crate) struct JobPage<'a> {
    pub total: usize,
    pub index: usize,
    pub pages: usize,
    pub jobs: Vec<&'a Job>,
}

#[derive(Default)]
pub(crate) struct QueueSnapshot {
    jobs: Vec<Job>,
    by_id: HashMap<String, usize>,
    completed: Vec<usize>,
    browser: Vec<usize>,
    posters: HashMap<String, PathBuf>,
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
            .iter()
            .find(|j| j.status == Status::Running)
            .map(|j| (j.id.clone(), j.message.clone()))
    }
}

impl QueueSnapshot {
    fn build(mut jobs: Vec<Job>) -> Self {
        jobs.reverse();
        let mut view = Self {
            jobs,
            ..Self::default()
        };
        for (i, job) in view.jobs.iter().enumerate() {
            view.by_id.insert(job.id.clone(), i);
            view.counts[status_index(job.status)] += 1;
            match job.status {
                Status::Done => {
                    view.completed.push(i);
                    if job.output.as_ref().is_some_and(|path| path.is_file()) {
                        view.browser.push(i);
                    }
                    let poster = job.poster_path();
                    if poster.is_file() {
                        view.posters.insert(job.id.clone(), poster);
                    }
                }
                Status::Running => {
                    view.running = Some(i);
                    view.browser.push(i);
                }
                Status::Queued => view.browser.push(i),
                _ => {}
            }
        }
        view
    }

    pub fn update_progress(&mut self, id: &str, message: String) {
        if let Some(i) = self.running
            && self.jobs[i].id == id
        {
            self.jobs[i].message = message;
        }
    }

    pub fn preview(&self, selected: Option<&str>) -> Option<&Job> {
        selected
            .and_then(|id| self.by_id.get(id))
            .or_else(|| self.completed.first())
            .map(|&i| &self.jobs[i])
    }

    /// The job the queue is actively generating right now, if any.
    pub fn running_job(&self) -> Option<&Job> {
        self.running.map(|i| &self.jobs[i])
    }

    pub fn poster(&self, job: &Job) -> Option<PathBuf> {
        self.posters.get(&job.id).cloned()
    }

    pub fn recent_jobs(&self, limit: usize, completed_only: bool) -> (usize, Vec<&Job>) {
        if completed_only {
            (
                self.completed.len(),
                self.completed
                    .iter()
                    .take(limit)
                    .map(|&i| &self.jobs[i])
                    .collect(),
            )
        } else {
            (self.jobs.len(), self.jobs.iter().take(limit).collect())
        }
    }

    pub fn recent_browser_jobs(&self, limit: usize) -> (usize, Vec<&Job>) {
        (
            self.browser.len(),
            self.browser
                .iter()
                .take(limit)
                .map(|&i| &self.jobs[i])
                .collect(),
        )
    }

    pub fn status_overview(
        &self,
        selected: Option<&str>,
        latest_any: bool,
    ) -> ([(Status, usize); 6], Option<Status>) {
        let current = selected
            .and_then(|id| self.by_id.get(id))
            .or_else(|| {
                if latest_any {
                    None
                } else {
                    self.completed.first()
                }
            })
            .map(|&i| &self.jobs[i])
            .or_else(|| self.jobs.first());
        (
            STATUS_ORDER.map(|status| (status, self.counts[status_index(status)])),
            current.map(|j| j.status),
        )
    }

    pub fn job_page(&self, requested: usize) -> JobPage<'_> {
        let total = self.jobs.len();
        let pages = (total - usize::from(self.running.is_some()))
            .div_ceil(PAGE_SIZE)
            .max(1);
        let index = requested.min(pages - 1);
        let start = index * PAGE_SIZE;
        let offset = start + usize::from(self.running.is_some_and(|i| i < start));
        let rows = self.jobs[offset..]
            .iter()
            .filter(|job| job.status != Status::Running)
            .take(PAGE_SIZE);
        let jobs = self
            .running
            .iter()
            .map(|&i| &self.jobs[i])
            .chain(rows)
            .collect();
        JobPage {
            total,
            index,
            pages,
            jobs,
        }
    }
}
