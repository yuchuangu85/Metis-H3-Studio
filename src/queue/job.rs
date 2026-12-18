use crate::{
    backend,
    model::{Request, Settings},
};
use serde::{Deserialize, Serialize};
use std::{path::PathBuf, sync::Arc};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Status {
    Queued,
    Running,
    Done,
    Failed,
    Cancelled,
    Interrupted,
}
pub(super) const STATUS_ORDER: [Status; 6] = [
    Status::Queued,
    Status::Running,
    Status::Done,
    Status::Failed,
    Status::Cancelled,
    Status::Interrupted,
];
pub(super) fn status_index(status: Status) -> usize {
    match status {
        Status::Queued => 0,
        Status::Running => 1,
        Status::Done => 2,
        Status::Failed => 3,
        Status::Cancelled => 4,
        Status::Interrupted => 5,
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Job {
    pub id: String,
    pub request: Arc<Request>,
    pub settings: Settings,
    pub status: Status,
    pub message: String,
    pub output: Option<PathBuf>,
    /// Wall-clock time spent rendering and validating this job.
    #[serde(default)]
    pub elapsed_ms: Option<u64>,
}
impl Job {
    pub(super) fn published_path(&self) -> PathBuf {
        self.settings.outputs.join(format!(
            "metis-{}.{}",
            self.id,
            backend::extension(&self.request)
        ))
    }

    pub fn poster_path(&self) -> PathBuf {
        self.settings
            .outputs
            .join(".metis-previews")
            .join(format!("{}.jpg", self.id))
    }
}
