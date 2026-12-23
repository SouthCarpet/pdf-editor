use sqlx::SqlitePool;
use std::sync::Arc;
use tokio::sync::OnceCell;

use crate::error::AppResult;
use crate::services::fonts::SystemFont;
use crate::services::ocr_languages::OcrLanguageStore;
#[cfg(windows)]
use crate::services::rapidocr::RapidOcrState;
use crate::sidecars::{
    ghostscript::GhostscriptWrapper, manager::SidecarManager, mupdf::MupdfWrapper,
    pdfcrack::PdfcrackWrapper, qpdf::QpdfWrapper, soffice::SofficeWrapper,
    tesseract::TesseractWrapper,
};
use crate::util::cancellation::CancellationRegistry;
use crate::util::work_dir::{LeftoverNotice, WorkFolder};
use std::path::PathBuf;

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
    /// Delta U: lazily-populated cache of system fonts. First call to
    /// `list_fonts_cmd` enumerates via font-kit; subsequent calls return
    /// the cached list.
    pub fonts: Arc<OnceCell<Vec<SystemFont>>>,
    /// Plan 177 A1 fix round 1: the folder `work_folder` uses. `None` is
    /// `paths::work_dir()`; a test sets its own temp folder.
    work_root: Option<PathBuf>,
    /// Plan 177 A1 fix round 2, finding 4: runs when a work folder of a tool
    /// run stays after the run. `main.rs` sends the `work-files-left` event
    /// with it; a test sets a recorder.
    leftover_notice: Option<LeftoverNotice>,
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
            fonts: Arc::new(OnceCell::new()),
            work_root: None,
            leftover_notice: None,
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
        Ok(match &self.leftover_notice {
            Some(notice) => folder.with_notice(notice.clone()),
            None => folder,
        })
    }
}
