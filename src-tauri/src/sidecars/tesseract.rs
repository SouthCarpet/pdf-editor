use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Semaphore;
use tokio_util::sync::CancellationToken;

use crate::error::AppResult;
use crate::services::ocr_engine::{
    parse_hocr_word, OcrBackend, OcrBackendCapabilities, OcrBackendFuture, OcrRecognitionOptions,
};
use crate::services::ocr_languages::{OcrLanguageStore, RunFolder};
use crate::sidecars::manager::{or_cancelled, SidecarManager, SidecarRunSpec};

/// Rayon may schedule up to `num_cpus - 1` page jobs, but Tesseract processes
/// are memory-heavy. Two children keep page OCR concurrent without allowing a
/// large document to multiply process memory by the host core count.
pub const MAX_CONCURRENT_TESSERACT_PROCESSES: usize = 2;

pub struct TesseractWrapper {
    mgr: SidecarManager,
    process_limit: Arc<Semaphore>,
    languages: OcrLanguageStore,
}

impl TesseractWrapper {
    pub fn new(mgr: SidecarManager, languages: OcrLanguageStore) -> Self {
        Self {
            mgr,
            languages,
            process_limit: Arc::new(Semaphore::new(MAX_CONCURRENT_TESSERACT_PROCESSES)),
        }
    }

    /// Starts Tesseract for `lang`. Every call goes through here, so every run
    /// reads the folder that `OcrLanguageStore::open_for_run` gives, and no
    /// file in it changes until Tesseract ends.
    async fn run(
        &self,
        lang: &str,
        cancel: Option<CancellationToken>,
        args: impl FnOnce(&RunFolder) -> Vec<String>,
    ) -> AppResult<String> {
        let _permit = self
            .process_limit
            .clone()
            .acquire_owned()
            .await
            .map_err(|e| crate::error::AppError::Internal {
                detail: e.to_string(),
            })?;
        let opening = self.languages.open_for_run(lang);
        let folder = or_cancelled(cancel.clone(), "tesseract languages", opening).await?;
        let spec = SidecarRunSpec {
            name: "tesseract".into(),
            args: args(&folder),
            stdin: None,
            timeout: Some(Duration::from_secs(120)),
            cancellation: cancel,
        };
        let out = self.mgr.run(spec).await?;
        Ok(String::from_utf8_lossy(&out.stdout).to_string())
    }

    pub async fn ocr_image(
        &self,
        image: &Path,
        lang: &str,
        cancel: Option<CancellationToken>,
    ) -> AppResult<String> {
        self.run(lang, cancel, |folder| text_args(image, folder))
            .await
    }

    pub async fn ocr_image_with_hocr(
        &self,
        image: &Path,
        lang: &str,
        cancel: Option<CancellationToken>,
    ) -> AppResult<String> {
        self.ocr_image_with_hocr_options(image, lang, 3, 3, cancel)
            .await
    }

    pub async fn ocr_image_with_hocr_options(
        &self,
        image: &Path,
        lang: &str,
        psm: u8,
        oem: u8,
        cancel: Option<CancellationToken>,
    ) -> AppResult<String> {
        self.run(lang, cancel, |folder| hocr_args(image, folder, psm, oem))
            .await
    }
}

fn text_args(image: &Path, folder: &RunFolder) -> Vec<String> {
    vec![
        image.display().to_string(),
        "stdout".into(),
        "-l".into(),
        folder.languages.clone(),
        "--tessdata-dir".into(),
        folder.dir.display().to_string(),
        "-c".into(),
        "preserve_interword_spaces=1".into(),
    ]
}

fn hocr_args(image: &Path, folder: &RunFolder, psm: u8, oem: u8) -> Vec<String> {
    vec![
        image.display().to_string(),
        "stdout".into(),
        "-l".into(),
        folder.languages.clone(),
        "--psm".into(),
        psm.to_string(),
        "--oem".into(),
        oem.to_string(),
        "--tessdata-dir".into(),
        folder.dir.display().to_string(),
        "-c".into(),
        "tessedit_create_hocr=1".into(),
    ]
}

impl OcrBackend for TesseractWrapper {
    fn capabilities(&self) -> OcrBackendCapabilities {
        OcrBackendCapabilities {
            id: "tesseract",
            display_name: "Tesseract",
            supported_languages: self
                .languages
                .installed()
                .into_iter()
                .map(|language| language.code)
                .collect(),
            supports_multi_language: true,
            provides_word_confidence: true,
        }
    }

    fn check_languages(&self, lang: &str) -> AppResult<()> {
        self.languages.resolve(lang).map(|_| ())
    }

    fn recognize<'a>(
        &'a self,
        image: &'a Path,
        lang: &'a str,
        opts: &'a OcrRecognitionOptions,
    ) -> OcrBackendFuture<'a> {
        Box::pin(async move {
            let hocr = self
                .ocr_image_with_hocr_options(
                    image,
                    lang,
                    opts.psm,
                    opts.oem,
                    opts.cancellation.clone(),
                )
                .await?;
            Ok(parse_hocr_word(&hocr))
        })
    }
}
