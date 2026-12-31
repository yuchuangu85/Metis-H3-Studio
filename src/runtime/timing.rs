//! One record per parent-side attempt. Child stderr feeds queue progress, so
//! local workflows must not emit their own records. Never log free-form inputs.
use std::{collections::BTreeMap, io::Write, time::Instant};

pub(crate) struct Profile(Option<Attempt>);

struct Attempt {
    scope: &'static str,
    index: Option<usize>,
    start: Instant,
    since: Option<Instant>,
    stage: &'static str,
    stages_us: BTreeMap<&'static str, u128>,
}

impl Profile {
    pub(crate) fn new(scope: &'static str, index: Option<usize>, stage: &'static str) -> Self {
        if std::env::var_os("METIS_PROFILE").as_deref() != Some(std::ffi::OsStr::new("1")) {
            return Self(None);
        }
        let start = Instant::now();
        Self(Some(Attempt {
            scope,
            index,
            start,
            since: Some(start),
            stage,
            stages_us: BTreeMap::new(),
        }))
    }

    pub(crate) fn stage(&mut self, stage: &'static str) {
        self.end_stage();
        if let Some(p) = &mut self.0 {
            p.stage = stage;
            p.since = Some(Instant::now());
        }
    }

    pub(crate) fn end_stage(&mut self) {
        if let Some(p) = &mut self.0
            && let Some(start) = p.since.take()
        {
            p.stages_us.insert(p.stage, start.elapsed().as_micros());
        }
    }

    // Final persistence runs even on cancellation or failure. Time it without
    // obscuring the last render stage that was actually reached.
    pub(crate) fn save_history<T>(&mut self, save: impl FnOnce() -> T) -> T {
        let Some(p) = &mut self.0 else { return save() };
        let start = Instant::now();
        let result = save();
        p.stages_us
            .insert("finish_history", start.elapsed().as_micros());
        result
    }

    // Explicitly finish outside queue locks. Diagnostics must never fail a job.
    pub(crate) fn finish(mut self, status: &'static str) {
        self.end_stage();
        if let Some(p) = self.0 {
            let record = serde_json::json!({
                "event": "metis_profile", "scope": p.scope, "index": p.index,
                "status": status, "last_stage": p.stage,
                "total_us": p.start.elapsed().as_micros(), "stages_us": p.stages_us,
            });
            let _ = writeln!(std::io::stderr().lock(), "{record}");
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::Value;
    use std::process::Command;

    // Run existing mock engines in a child libtest process: no process-global
    // environment mutation, and stdout and stderr can be checked independently.
    fn records(enabled: bool) -> Vec<Value> {
        let mut cmd = Command::new(std::env::current_exe().unwrap());
        cmd.args([
            "--exact",
            "--nocapture",
            "--test-threads=1",
            "runtime::tests::batch_isolates_runs_cleans_scratch_and_refuses_overwrites",
            "queue::tests::successful_decodable_artifact_only",
            "queue::tests::cancels_serial_jobs_recovers_and_excludes_second_instance",
        ])
        .env_remove("METIS_PROFILE")
        .env_remove("METIS_MODEL_REUSE");
        if enabled {
            cmd.env("METIS_PROFILE", "1");
        }
        let output = cmd.output().unwrap();
        let stdout = String::from_utf8(output.stdout).unwrap();
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert!(output.status.success(), "{stdout} {stderr}");
        assert!(!stdout.contains("metis_profile"));
        assert_eq!(stdout.matches("\"status\":\"ok\"").count(), 2);
        assert_eq!(stdout.matches("\"status\":\"error\"").count(), 2);
        stderr
            .lines()
            .filter(|s| s.contains("metis_profile"))
            .map(|line| {
                assert!(!line.contains('/') && !line.contains("rainy night"));
                let record: Value = serde_json::from_str(line).unwrap();
                assert_eq!(record["event"], "metis_profile");
                let stages = record["stages_us"].as_object().unwrap();
                let sum = stages.values().map(|v| v.as_u64().unwrap()).sum::<u64>();
                assert!(sum <= record["total_us"].as_u64().unwrap());
                record
            })
            .collect()
    }

    #[test]
    fn mock_attempts_are_opt_in_and_stay_off_stdout() {
        assert!(records(false).is_empty());
        let all = records(true);
        let queue: Vec<_> = all.iter().filter(|v| v["scope"] == "queue").collect();
        assert_eq!(queue.len(), 5);
        for (status, stage) in [
            ("failed", "execute"),
            ("failed", "media_validate"),
            ("cancelled", "execute"),
            ("ok", "publish"),
        ] {
            assert!(
                queue
                    .iter()
                    .any(|v| v["status"] == status && v["last_stage"] == stage)
            );
        }
        for record in queue {
            for stage in [
                "start_history",
                "worker_prepare",
                "preflight_command",
                "execute",
                "finish_history",
            ] {
                assert!(record["stages_us"][stage].is_u64());
            }
            assert_eq!(
                record["stages_us"]["publish"].is_u64(),
                record["status"] == "ok"
            );
        }
        let batch: Vec<_> = all.iter().filter(|v| v["scope"] == "batch").collect();
        assert_eq!(batch.len(), 4);
        assert_eq!(batch[0]["last_stage"], "publish");
        assert_eq!(batch[2]["last_stage"], "prepare_output");
        assert!(batch[2]["stages_us"]["execute"].is_null());
    }
}
