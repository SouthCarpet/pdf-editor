use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Semaphore;
use tokio_util::sync::CancellationToken;

use crate::error::{AppError, AppResult, Reason};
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
            .map_err(|e| AppError::Internal {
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
        let out = self.mgr.run(spec).await;
        let said = match &out {
            Ok(out) => String::from_utf8_lossy(&out.stderr),
            Err(AppError::SidecarFailed { stderr_tail, .. }) => stderr_tail.into(),
            _ => "".into(),
        };
        if let Some(damaged) = languages_not_loaded(&folder.languages, &said) {
            return Err(damaged.into());
        }
        Ok(String::from_utf8_lossy(&out?.stdout).to_string())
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

/// The languages of `asked` that Tesseract did not load. It goes on with the
/// others and says so only in `said`, the text of its standard error. It can
/// name a language that nobody asked for: a language file may ask for another
/// one, and Tesseract reads well without that.
fn languages_not_loaded(asked: &str, said: &str) -> Option<Reason> {
    let named: Vec<&str> = said
        .lines()
        .filter_map(|line| line.trim().strip_prefix("Failed loading language '"))
        .filter_map(|line| line.strip_suffix('\''))
        .collect();
    let none_loaded = said.contains("couldn't load any languages");
    let lost: Vec<&str> = asked
        .split('+')
        .filter(|code| none_loaded || named.contains(code))
        .collect();
    let languages = lost.join(", ");
    (!lost.is_empty()).then_some(Reason::OcrLanguageDamaged { languages })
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

    fn files_code(&self, lang: &str) -> AppResult<String> {
        self.languages.files_code(lang)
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

#[cfg(test)]
mod tests {
    use super::*;

    fn lost(asked: &str, said: &str) -> Option<Reason> {
        languages_not_loaded(asked, said)
    }

    fn damaged(languages: &str) -> Option<Reason> {
        let languages = languages.into();
        Some(Reason::OcrLanguageDamaged { languages })
    }

    /// The texts are the output of Tesseract 5 with a cut language file.
    #[test]
    fn a_language_that_tesseract_left_out_is_named_and_the_loaded_one_is_not() {
        let said = "Error opening data file A:\\td/slk.traineddata\r\n\
                    Failed loading language 'slk'\r\n";
        assert_eq!(lost("eng+slk", said), damaged("slk"));
    }

    #[test]
    fn a_run_with_no_language_names_all_of_them_also_when_the_text_is_cut() {
        let said = "Failed loading language 'slk'\n\
                    Tesseract couldn't load any languages!\n";
        assert_eq!(lost("ces+slk", said), damaged("ces, slk"));
    }

    #[test]
    fn a_language_that_nobody_chose_is_no_error() {
        let said = "Failed loading language 'chi_sim_vert'\n";
        assert_eq!(lost("eng+chi_sim", said), None);
    }

    #[test]
    fn other_words_of_tesseract_are_no_error() {
        let said = "Estimating resolution as 301\nEmpty page!!\n";
        assert_eq!(lost("eng", said), None);
    }
}
