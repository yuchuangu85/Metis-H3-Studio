use super::validate::validate_output;
use super::*;

pub(super) fn recover_published(jobs: &mut [Job]) {
    for job in jobs.iter_mut() {
        if job.status != Status::Running || job.output.is_some() {
            continue;
        }
        if !job.settings.outputs.is_absolute()
            || job.id.is_empty()
            || !job
                .id
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'-')
        {
            continue;
        }
        let output = job.published_path();
        // The result is published first; a poster is optional (including for RefMod).
        if fs::symlink_metadata(&output).is_ok_and(|m| m.is_file() && m.len() > 0)
            && validate_output(&job.request, &output, None, false).is_ok()
        {
            job.status = Status::Done;
            job.output = Some(output);
            job.message = tr!("queue.recovered").into();
        }
    }
}

pub(super) fn save(sh: &Shared, jobs: &[Job]) -> Result<(), String> {
    crate::storage::write_json(&sh.dir, "queue", jobs)
}
