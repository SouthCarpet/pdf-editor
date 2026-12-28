use serde::Serialize;
use tokio::sync::mpsc;

/// What a running job says about itself: a code and its values. The screen
/// writes the sentence in the chosen language.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(tag = "code", rename_all = "snake_case")]
pub enum ProgressText {
    PipelineStarting,
    /// `kind` is the node kind as the pipeline file writes it.
    PipelineNode {
        step: u32,
        steps: u32,
        kind: String,
    },
    PipelineComplete,
    OutputsWritten {
        count: u32,
    },
    ProcessingFiles {
        count: u32,
    },
    File {
        step: u32,
        steps: u32,
        name: String,
    },
    NoPdfFiles,
    Finished {
        succeeded: u32,
        failed: u32,
    },
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum ProgressEvent {
    Started {
        job_id: String,
        label: Option<ProgressText>,
    },
    Progress {
        job_id: String,
        ratio: f32,
        label: Option<ProgressText>,
    },
    Done {
        job_id: String,
        message: Option<ProgressText>,
    },
    Error {
        job_id: String,
        key: String,
        detail: Option<String>,
    },
}

/// The share of a run only grows. A run over a folder is one run for the user,
/// so `part` gives each file its own piece of the bar.
pub struct ProgressReporter {
    job_id: String,
    tx: mpsc::Sender<ProgressEvent>,
    /// The piece of the bar: its start and its width.
    piece: (f32, f32),
    is_part: bool,
}

impl ProgressReporter {
    pub fn new(job_id: String, tx: mpsc::Sender<ProgressEvent>) -> Self {
        Self {
            job_id,
            tx,
            piece: (0.0, 1.0),
            is_part: false,
        }
    }

    /// The reporter for file `index` (from 0) of `count`.
    pub fn part(&self, index: usize, count: usize) -> Self {
        let width = 1.0 / count.max(1) as f32;
        Self {
            job_id: self.job_id.clone(),
            tx: self.tx.clone(),
            piece: (index as f32 * width, width),
            is_part: true,
        }
    }

    pub fn job_id(&self) -> &str {
        &self.job_id
    }

    /// A run starts once: a file of a folder run says nothing here.
    pub async fn started(&self, label: Option<ProgressText>) {
        if self.is_part {
            return;
        }
        let _ = self
            .tx
            .send(ProgressEvent::Started {
                job_id: self.job_id.clone(),
                label,
            })
            .await;
    }
    pub async fn progress(&self, ratio: f32, label: Option<ProgressText>) {
        let (start, width) = self.piece;
        let _ = self
            .tx
            .send(ProgressEvent::Progress {
                job_id: self.job_id.clone(),
                ratio: (start + width * ratio).clamp(0.0, 1.0),
                label,
            })
            .await;
    }
    pub async fn done(&self, message: Option<ProgressText>) {
        let _ = self
            .tx
            .send(ProgressEvent::Done {
                job_id: self.job_id.clone(),
                message,
            })
            .await;
    }
    pub async fn error(&self, key: String, detail: Option<String>) {
        let _ = self
            .tx
            .send(ProgressEvent::Error {
                job_id: self.job_id.clone(),
                key,
                detail,
            })
            .await;
    }
}
