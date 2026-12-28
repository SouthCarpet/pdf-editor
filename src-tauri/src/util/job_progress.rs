//! What a running tool says to the job list: it works, and how much of it is
//! done when that share is known (plan 177 A6, controller call 9).
//!
//! A share is a count of real things: pages of pages, files of files, steps of
//! steps. Ghostscript, LibreOffice, qpdf and mutool say no share, so a tool
//! that waits for one of them sends `Started` only, and the list shows no
//! percent. The end of a job is the answer of its command, not an event.
use serde::Serialize;
use std::sync::{Arc, Mutex, PoisonError};

/// The name of the Tauri event that carries a `JobProgressEvent`.
pub const JOB_PROGRESS_EVENT: &str = "job:progress";

#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum JobProgressEvent {
    /// The job works, and its share is not known.
    Started { job_id: String },
    /// `ratio` is above 0 and below 1, and it only grows.
    Progress { job_id: String, ratio: f32 },
}

pub type JobEvents = Arc<dyn Fn(JobProgressEvent) + Send + Sync>;

/// The voice of one job. At most one event goes out for each whole percent.
#[derive(Clone)]
pub struct JobProgress {
    job_id: String,
    events: Option<JobEvents>,
    percent: Arc<Mutex<u32>>,
}

impl JobProgress {
    /// Says that the job works.
    pub(crate) fn start(job_id: &str, events: Option<JobEvents>) -> Self {
        let job = Self {
            job_id: job_id.to_string(),
            events,
            percent: Arc::default(),
        };
        let job_id = job.job_id.clone();
        job.send(JobProgressEvent::Started { job_id });
        job
    }

    /// `done` of `total` pages, files or steps are done. The last one says
    /// nothing: the result is not at its place yet, and the end of the
    /// command says that it is.
    pub fn share(&self, done: usize, total: usize) {
        if done < total {
            self.percent((done * 100 / total) as u32);
        }
    }

    /// The share of a job that counts for itself (a Pipeline run).
    pub fn ratio(&self, ratio: f32) {
        self.percent((ratio * 100.0) as u32);
    }

    /// Two threads can count at one time. The event goes out under the lock,
    /// so the numbers never go back.
    fn percent(&self, percent: u32) {
        let mut last = self.percent.lock().unwrap_or_else(PoisonError::into_inner);
        if percent <= *last || percent >= 100 {
            return;
        }
        *last = percent;
        self.send(JobProgressEvent::Progress {
            job_id: self.job_id.clone(),
            ratio: percent as f32 / 100.0,
        });
    }

    fn send(&self, event: JobProgressEvent) {
        if let Some(events) = &self.events {
            events(event);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The shares that `job` sends while `work` runs.
    fn sent(work: impl Fn(&JobProgress)) -> Vec<f32> {
        let events: Arc<Mutex<Vec<JobProgressEvent>>> = Arc::default();
        let sink = events.clone();
        let sink: JobEvents = Arc::new(move |event| sink.lock().unwrap().push(event));
        work(&JobProgress::start("job", Some(sink)));
        let events = events.lock().unwrap();
        let shares = events.iter().filter_map(|event| match event {
            JobProgressEvent::Started { .. } => None,
            JobProgressEvent::Progress { ratio, .. } => Some(*ratio),
        });
        shares.collect()
    }

    // Oracle: the brief of plan 177 A6 D1: never down, never above 1, 1 only
    // at the end, at most one message for one percent.
    #[test]
    fn a_share_only_grows_and_the_end_is_no_share() {
        let shares = sent(|job| {
            for done in [1, 3, 2, 3, 4, 5] {
                job.share(done, 4);
            }
        });
        assert_eq!(shares, [0.25, 0.75]);
    }

    #[test]
    fn a_count_of_nothing_is_no_share() {
        assert!(sent(|job| job.share(0, 0)).is_empty());
        assert!(sent(|job| job.share(0, 4)).is_empty());
    }

    #[test]
    fn a_ratio_that_is_no_share_is_silent() {
        let shares = sent(|job| {
            for ratio in [-1.0, f32::NAN, 0.004, 0.5, 0.499, 1.0, 7.0] {
                job.ratio(ratio);
            }
        });
        assert_eq!(shares, [0.5]);
    }
}
