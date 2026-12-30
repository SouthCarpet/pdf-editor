//! The sentences of the app about a failure (plan 177 A6, controller call 6).
//!
//! A `Reason` is a key with values. The text is in `errors.json` of each
//! language, so no sentence of the app reaches the user in English only. It
//! also is an `Error`: a service with `anyhow` can give it to `bail!` or
//! `context`, and `AppError::from` finds it again.
use crate::error::AppError;
use serde_json::{json, Value};
use std::fmt;
use std::path::Path;

/// Makes the enum, its keys and its values from one list, so no place can
/// forget a reason.
macro_rules! reasons {
    ($($(#[$doc:meta])* $name:ident $({ $($value:ident: $kind:ty),+ })? => $key:literal,)+) => {
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub enum Reason {
            $($(#[$doc])* $name $({ $($value: $kind),+ })?,)+
        }

        impl Reason {
            /// The key of the text in `errors.json`.
            pub fn key(&self) -> &'static str {
                match self { $(Self::$name $({ $($value: _),+ })? => $key,)+ }
            }

            /// The values of the text.
            pub fn data(&self) -> Value {
                match self {
                    $(Self::$name $({ $($value),+ })? => json!({ $($(stringify!($value): $value),+)? }),)+
                }
            }

            /// Each key with the names of its values.
            #[cfg(test)]
            pub const ALL: &'static [(&'static str, &'static [&'static str])] =
                &[$(($key, &[$($(stringify!($value)),+)?])),+];
        }
    };
}

reasons! {
    NoFile => "no_file",
    MergeOneFile => "merge_one_file",
    ImportOneDocument => "import_one_document",
    ImportPageSize => "import_page_size",
    ImportMargins => "import_margins",
    NoCropArea => "no_crop_area",
    OptimizeNothing => "optimize_nothing",
    NoPages => "no_pages",
    NoRanges => "no_ranges",
    /// `page` is from 1.
    PageMissing { page: u32 } => "page_missing",
    /// The content of a page that stays has a form that no content may have.
    KeptPageUnreadable { page: u32 } => "kept_page_unreadable",
    /// `file` is a name with no folder; `detail` is the text of a library.
    FileUnreadable { file: String, detail: String } => "file_unreadable",
    /// A page of a TIFF with more pages, from 1.
    PicturePageUnreadable { file: String, page: usize, detail: String }
        => "picture_page_unreadable",
    /// The shop of the book locked its chapters.
    EpubLocked { file: String } => "epub_locked",
    NotAPdf { file: String } => "not_a_pdf",
    FolderMissing { path: String } => "folder_missing",
    /// The file changed while a tool read it.
    FileChanged => "file_changed",
    /// A part of the PDF is missing or has the wrong type. `part` is for the
    /// log only: the text does not show it.
    PdfStructure { part: &'static str } => "pdf_structure",
    PdfNested => "pdf_nested",
    /// An external program ran longer than its limit.
    ProgramTimeout { tool: String } => "program_timeout",
    /// Windows did not start an external program.
    ProgramStart { tool: String, detail: String } => "program_start",
    /// LibreOffice ended well and wrote no file.
    OfficeNoResult => "office_no_result",
    /// The work folder of the app is a link, or did not open. The text does
    /// not show `detail`.
    WorkFolder { path: String, detail: String } => "work_folder",
    SettingsDamaged => "settings_damaged",
    ProjectMissing => "project_missing",
    ProjectFile => "project_file",
    RecoveryMask => "recovery_mask",
    RecoveryNoCharacters => "recovery_no_characters",
    RecoveryLength => "recovery_length",
    PipelineLoop => "pipeline_loop",
    PipelineOpenFirst => "pipeline_open_first",
    /// Holds the key of one step of each part.
    PipelineParts { steps: Vec<String> } => "pipeline_parts",
    PipelineWatermark => "pipeline_watermark",
    PipelineOptimizeNone => "pipeline_optimize_none",
    PipelineSplitNone => "pipeline_split_none",
    PipelineExtractNone => "pipeline_extract_none",
    PipelineRotateNone => "pipeline_rotate_none",
    PipelineDeleteNone => "pipeline_delete_none",
    PipelineReorderNone => "pipeline_reorder_none",
    PipelineStampNone => "pipeline_stamp_none",
    PipelineStampGone => "pipeline_stamp_gone",
    PipelineStampDamaged { name: String } => "pipeline_stamp_damaged",
    OcrLanguageNone => "ocr_language_none",
    /// The file is there and Tesseract did not load it.
    OcrLanguageDamaged { languages: String } => "ocr_language_damaged",
    RapidOcrLanguage { languages: String } => "rapidocr_language",
    RapidOcrAway => "rapidocr_away",
    RapidOcrFailed { detail: String } => "rapidocr_failed",
    OcrNoWord => "ocr_no_word",
    OcrWordsGone => "ocr_words_gone",
    OcrNoLayer => "ocr_no_layer",
    /// The text layer has a mark of the app and not its form.
    OcrLayerChanged => "ocr_layer_changed",
    TextGone => "text_gone",
    TextFont => "text_font",
    TextLetters { letters: String } => "text_letters",
    LibraryNoName => "library_no_name",
    LibraryGone => "library_gone",
    FormFieldGone => "form_field_gone",
    FormFieldLocked { field: String } => "form_field_locked",
    FormFieldValue { field: String, value: String } => "form_field_value",
    FormFieldSize => "form_field_size",
}

impl fmt::Display for Reason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.key(), self.data())
    }
}

impl std::error::Error for Reason {}

/// The name of a file, with no folder: the user knows the folder, and a
/// message has little room.
pub fn name_of(path: &Path) -> String {
    let name = path.file_name().unwrap_or(path.as_os_str());
    name.to_string_lossy().into_owned()
}

/// One of several files did not open, so the text names it. A lock, a refused
/// access or a password keeps its own text.
pub fn unreadable_file(path: &Path, error: impl std::error::Error + 'static) -> AppError {
    AppError::io_cause(&error).unwrap_or_else(|| {
        let detail = error.to_string();
        let file = name_of(path);
        Reason::FileUnreadable { file, detail }.into()
    })
}

/// The name of an external program as its maker writes it.
pub fn program_name(tool: &str) -> String {
    let name = match tool {
        "gswin64c" => "Ghostscript",
        "mutool" => "MuPDF",
        "soffice" => "LibreOffice",
        "tesseract" => "Tesseract",
        other => other,
    };
    name.to_owned()
}

/// A structure of the PDF that is not there, for `context`.
pub fn pdf_part(part: &'static str) -> Reason {
    Reason::PdfStructure { part }
}
