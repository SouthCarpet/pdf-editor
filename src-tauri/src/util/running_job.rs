//! One run of a tool (plan 177 A6, controller call 32). It can be cancelled as
//! soon as the job list hears of it, and until its results are at their place.
//!
//! "Cancelled" means that no result is at its target, and "Done" that all of
//! them are there. So a job looks at its cancel between two files or parts
//! (`steps`), and `WorkFolder::commit_results` looks once more when each
//! result is complete. After that look the results take their places, and a
//! cancel that comes then is too late.
use crate::util::cancellation::{stop_if_cancelled, CancellationRegistry};
use crate::util::job_progress::JobProgress;
use tokio_util::sync::CancellationToken;

pub struct RunningJob {
    pub cancel: CancellationToken,
    pub progress: JobProgress,
    id: String,
    registry: CancellationRegistry,
}

impl RunningJob {
    /// `progress` says that the job works, so its cancel is known before.
    pub(crate) fn begin(
        id: &str,
        registry: &CancellationRegistry,
        progress: impl FnOnce() -> JobProgress,
    ) -> Self {
        Self {
            cancel: registry.register(id),
            progress: progress(),
            id: id.to_string(),
            registry: registry.clone(),
        }
    }

    /// Called with the number of the files or parts that are done. It says the
    /// share, and stops the job after a cancel.
    pub fn steps(&self, total: usize) -> impl Fn(usize) -> anyhow::Result<()> + Send + 'static {
        let (progress, cancel) = (self.progress.clone(), self.cancel.clone());
        move |done| {
            progress.share(done, total);
            Ok(stop_if_cancelled(&cancel)?)
        }
    }
}

impl Drop for RunningJob {
    fn drop(&mut self) {
        self.registry.forget(&self.id);
    }
}
