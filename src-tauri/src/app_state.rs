use sqlx::SqlitePool;
use std::sync::Arc;

use crate::error::{run_blocking, AppError, AppResult};
use crate::services::ocr_languages::OcrLanguageStore;
#[cfg(windows)]
use crate::services::rapidocr::RapidOcrState;
use crate::sidecars::{
    ghostscript::GhostscriptWrapper, manager::SidecarManager, mupdf::MupdfWrapper,
    pdfcrack::PdfcrackWrapper, qpdf::QpdfWrapper, soffice::SofficeWrapper,
    tesseract::TesseractWrapper,
};
use crate::util::cancellation::CancellationRegistry;
use crate::util::job_progress::{JobEvents, JobProgress};
use crate::util::running_job::RunningJob;
use crate::util::work_dir::{LeftoverNotice, WorkFolder};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use tokio_util::sync::CancellationToken;

#[derive(Clone)]
pub struct AppState {
    pub pool: SqlitePool,
    pub sidecar_mgr: SidecarManager,
    pub qpdf: Arc<QpdfWrapper>,
    pub gs: Arc<GhostscriptWrapper>,
    pub mupdf: Arc<MupdfWrapper>,
    pub soffice: Arc<SofficeWrapper>,
    pub tesseract: Arc<TesseractWrapper>,
    /// The language files that `tesseract` reads.
    pub ocr_languages: OcrLanguageStore,
    #[cfg(windows)]
    pub rapidocr: RapidOcrState,
    pub pdfcrack: Arc<PdfcrackWrapper>,
    pub cancellation: CancellationRegistry,
    /// Plan 177 A1 fix round 1: the folder `work_folder` uses. `None` is
    /// `paths::work_dir()`; a test sets its own temp folder.
    work_root: Option<PathBuf>,
    /// Plan 177 A1 fix round 2, finding 4: runs when a work folder of a tool
    /// run stays after the run. `main.rs` sends the `work-files-left` event
    /// with it; a test sets a recorder.
    leftover_notice: Option<LeftoverNotice>,
    /// The folder of the saved signatures and stamps. `main.rs` sets it when
    /// the app handle is there; a test sets its own folder.
    library: Arc<OnceLock<PathBuf>>,
    /// Gets what the running jobs say (`util::job_progress`). `main.rs` sends
    /// it to the front end; a test sets a recorder.
    job_events: Option<JobEvents>,
    /// Runs in `WorkFolder::make_ready`, right before its last look at the
    /// cancel.
    #[cfg(test)]
    pub(crate) before_last_look: Option<LeftoverNotice>,
}

impl AppState {
    pub fn new(pool: SqlitePool) -> Self {
        let mgr = SidecarManager::new(num_cpus::get().min(4));
        let ocr_languages = OcrLanguageStore::of_app();
        Self {
            pool,
            qpdf: Arc::new(QpdfWrapper::new(mgr.clone())),
            gs: Arc::new(GhostscriptWrapper::new(mgr.clone())),
            mupdf: Arc::new(MupdfWrapper::new(mgr.clone())),
            soffice: Arc::new(SofficeWrapper::new(mgr.clone())),
            tesseract: Arc::new(TesseractWrapper::new(mgr.clone(), ocr_languages.clone())),
            ocr_languages,
            #[cfg(windows)]
            rapidocr: RapidOcrState::initialize(),
            pdfcrack: Arc::new(PdfcrackWrapper::new(mgr.clone())),
            sidecar_mgr: mgr,
            cancellation: CancellationRegistry::new(),
            work_root: None,
            library: Arc::default(),
            leftover_notice: None,
            job_events: None,
            #[cfg(test)]
            before_last_look: None,
        }
    }

    /// The same state with `dir` as the work folder (tests).
    pub fn with_work_root(mut self, dir: PathBuf) -> Self {
        self.work_root = Some(dir);
        self
    }

    /// The same state with its own OCR language folders (tests).
    pub fn with_ocr_languages(mut self, languages: OcrLanguageStore) -> Self {
        self.tesseract = Arc::new(TesseractWrapper::new(
            self.sidecar_mgr.clone(),
            languages.clone(),
        ));
        self.ocr_languages = languages;
        self
    }

    /// The same state; `notice` runs when a work folder stays after its run.
    pub fn with_leftover_notice(mut self, notice: LeftoverNotice) -> Self {
        self.leftover_notice = Some(notice);
        self
    }

    /// The same state; `events` gets what the running jobs say.
    pub fn with_job_events(mut self, events: JobEvents) -> Self {
        self.job_events = Some(events);
        self
    }

    /// `dir` holds the saved signatures and stamps. A second call does nothing.
    pub fn set_library(&self, dir: PathBuf) {
        let _ = self.library.set(dir);
    }

    pub(crate) fn library(&self) -> AppResult<PathBuf> {
        let dir = self.library.get().cloned();
        dir.ok_or_else(|| AppError::Internal {
            detail: "the folder of the saved stamps is not known".into(),
        })
    }

    /// Says that the job works. The answer takes its share, when one is known.
    pub fn job_started(&self, job_id: &str) -> JobProgress {
        JobProgress::start(job_id, self.job_events.clone())
    }

    /// Starts the job `job_id`. It ends when the answer drops.
    pub fn begin_job(&self, job_id: &str) -> RunningJob {
        RunningJob::begin(job_id, &self.cancellation, || self.job_started(job_id))
    }

    /// Runs `make` for a tool with one result: it writes into a work folder,
    /// and the result goes to `output` when it is complete and the user did
    /// not cancel.
    pub(crate) async fn save_one_result<T: Send + 'static>(
        &self,
        label: &str,
        output: &Path,
        cancel: &CancellationToken,
        make: impl FnOnce(&Path) -> anyhow::Result<T> + Send + 'static,
    ) -> AppResult<T> {
        let folder = self.work_folder(label)?;
        let file = folder.file("result.pdf");
        let path = file.clone();
        let made = run_blocking(move || make(&path)).await;
        let saved = made.and_then(|made| {
            folder.commit_results(&[(file, output.to_path_buf())], cancel)?;
            Ok(made)
        });
        folder.finish_with(saved)
    }

    /// The app work folder of this state.
    pub fn work_root(&self) -> AppResult<PathBuf> {
        match &self.work_root {
            Some(dir) => Ok(dir.clone()),
            None => Ok(crate::util::paths::work_dir()?),
        }
    }

    /// A new `WorkFolder` for one tool run (`util::work_dir`). The run ends
    /// with `finish`, `finish_with` or `keep`; a folder that stays gives the
    /// user the work-files note.
    pub fn work_folder(&self, label: &str) -> AppResult<WorkFolder> {
        let folder = WorkFolder::new_in(&self.work_root()?, label)?;
        #[cfg(test)]
        let folder = folder.with_last_look(self.before_last_look.clone());
        Ok(match &self.leftover_notice {
            Some(notice) => folder.with_notice(notice.clone()),
            None => folder,
        })
    }
}
