use crate::services::flatten::FlattenProblem;
use crate::services::fonts::FontNotAvailable;
use crate::services::pades::PadesError;
use crate::services::picture_object::StampPictureLost;
use crate::util::atomic_write::SaveError;
use serde::{Serialize, Serializer};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("file_not_found: {path}")]
    FileNotFound { path: String },

    #[error("file_corrupted: {detail}")]
    PdfCorrupted { detail: String },

    /// A tool cannot read all pages of a PDF, so its result would have fewer
    /// pages or an empty one (plan 177 A6). No file was written.
    #[error("pages_unreadable")]
    PagesUnreadable,

    /// The output folder of a pipeline step has no name, has no drive or
    /// cannot be made (plan 177 A6).
    #[error("output_folder: {path}")]
    OutputFolder { path: String },

    /// A file of a pipeline run over a list was not done, because another
    /// file of the list stopped the run.
    #[error("run_stopped")]
    RunStopped,

    #[error("password_required")]
    PasswordRequired,

    #[error("password_invalid")]
    PasswordInvalid,

    #[error("sidecar_failed: {tool} exit {exit_code}")]
    SidecarFailed {
        tool: String,
        exit_code: i32,
        stderr_tail: String,
    },

    #[error("cancelled")]
    Cancelled,

    #[error("invalid_argument: {detail}")]
    InvalidArgument { detail: String },

    #[error("io_error: {detail}")]
    IoError { detail: String },

    #[error("internal: {detail}")]
    Internal { detail: String },

    /// Surfaced when a sub-feature is deliberately not yet implemented (user
    /// directive 2026-05-10: never silently degrade). The frontend renders a
    /// "feature not yet available" message with the `feature` payload.
    #[error("unimplemented: {feature}")]
    Unimplemented { feature: String },

    /// Encoding inversion failure for Tier 3 text edit: the requested target
    /// font/encoding does not have a glyph for one or more characters of the
    /// new string. Payload includes the missing character(s) for diagnostics.
    #[error("encoding_mismatch: {detail}")]
    EncodingMismatch { detail: String },

    /// Office conversion needs LibreOffice, which is not bundled (plan 119)
    /// and was not found. `detail` is the official download page.
    #[error("libreoffice_missing: {detail}")]
    LibreofficeMissing { detail: String },

    /// An OCR run names languages that are not installed (plan 177 A3).
    /// `detail` holds their codes.
    #[error("ocr_language_missing: {detail}")]
    OcrLanguageMissing { detail: String },

    /// No OCR language is installed at all.
    #[error("ocr_no_language")]
    OcrNoLanguage,

    /// The file `detail` is no language file of Tesseract.
    #[error("ocr_language_file: {detail}")]
    OcrLanguageFile { detail: String },

    /// OCR of page `page` (from 1) failed, so the run stopped.
    #[error("ocr_page_failed: page {page}: {cause}")]
    OcrPageFailed { page: u32, cause: Box<AppError> },

    /// Page `page` (from 1) already has an OCR layer of this app.
    #[error("ocr_layer_exists: page {page}")]
    OcrLayerExists { page: u32 },

    /// No page of the document is an image, so OCR has nothing to read.
    #[error("ocr_no_image_page")]
    OcrNoImagePage,

    /// A text item has a font that is not on this PC or that a PDF cannot
    /// hold (plan 177 A4). `font` is its PostScript name.
    #[error("font_not_available: {font}")]
    FontNotAvailable { font: String },

    /// The index of the saved signatures and stamps cannot be read (plan 177
    /// A5). Nothing writes over it.
    #[error("library_damaged")]
    LibraryDamaged,

    /// A picture file cannot become a signature or a stamp (plan 177 A5).
    #[error(transparent)]
    Picture(PictureProblem),

    /// A stamp that waits for the save has no picture any more. `page` is
    /// from 1, `file` is the name of the picture file.
    #[error("stamp_picture: page {page}: {file}")]
    StampPicture { page: u32, file: String },

    /// "Save to send" made no copy (plan 177 A5).
    #[error(transparent)]
    Flatten(FlattenProblem),

    /// The certificate signature was not made (plan 177 A5). `From` gives a
    /// cancel, a protected file and a file error the variant that they have
    /// already.
    #[error("signature: {0}")]
    Signing(PadesError),
}

/// Why a picture file cannot be used. Each one has its own key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum PictureProblem {
    /// Nothing of the picture can be seen.
    #[error("picture_empty")]
    Empty,
    /// The content is no PNG, JPEG, BMP or WebP.
    #[error("picture_format")]
    Format,
    #[error("picture_too_large")]
    TooLarge,
    #[error("picture_damaged")]
    Damaged,
    #[error("picture_missing")]
    Missing,
}

impl From<PictureProblem> for AppError {
    fn from(problem: PictureProblem) -> Self {
        Self::Picture(problem)
    }
}

impl From<FlattenProblem> for AppError {
    fn from(problem: FlattenProblem) -> Self {
        Self::Flatten(problem)
    }
}

impl From<PadesError> for AppError {
    fn from(error: PadesError) -> Self {
        match error {
            PadesError::Cancelled => Self::Cancelled,
            PadesError::Encrypted => FlattenProblem::Protected.into(),
            PadesError::Pdf(error) => Self::pdf_load(error),
            PadesError::Save(error) => error.into(),
            PadesError::FormLook(error) => *error,
            other => Self::Signing(other),
        }
    }
}

impl AppError {
    pub fn key(&self) -> &'static str {
        match self {
            Self::FileNotFound { .. } => "file_not_found",
            Self::PdfCorrupted { .. } => "pdf_corrupted",
            Self::PagesUnreadable => "pages_unreadable",
            Self::OutputFolder { .. } => "output_folder",
            Self::RunStopped => "run_stopped",
            Self::PasswordRequired => "password_required",
            Self::PasswordInvalid => "password_invalid",
            Self::SidecarFailed { .. } => "sidecar_failed",
            Self::Cancelled => "cancelled",
            Self::InvalidArgument { .. } => "invalid_argument",
            Self::IoError { .. } => "io_error",
            Self::Internal { .. } => "internal",
            Self::Unimplemented { .. } => "unimplemented",
            Self::EncodingMismatch { .. } => "encoding_mismatch",
            Self::LibreofficeMissing { .. } => "libreoffice_missing",
            Self::OcrLanguageMissing { .. } => "ocr_language_missing",
            Self::OcrNoLanguage => "ocr_no_language",
            Self::OcrLanguageFile { .. } => "ocr_language_file",
            Self::OcrPageFailed { .. } => "ocr_page_failed",
            Self::OcrLayerExists { .. } => "ocr_layer_exists",
            Self::OcrNoImagePage => "ocr_no_image_page",
            Self::FontNotAvailable { .. } => "font_not_available",
            Self::LibraryDamaged => "library_damaged",
            Self::Picture(PictureProblem::Empty) => "picture_empty",
            Self::Picture(PictureProblem::Format) => "picture_format",
            Self::Picture(PictureProblem::TooLarge) => "picture_too_large",
            Self::Picture(PictureProblem::Damaged) => "picture_damaged",
            Self::Picture(PictureProblem::Missing) => "picture_missing",
            Self::StampPicture { .. } => "stamp_picture",
            Self::Flatten(FlattenProblem::TextLost { .. }) => "flat_text_lost",
            Self::Flatten(FlattenProblem::CopyWrong { .. }) => "flat_copy_wrong",
            Self::Flatten(FlattenProblem::Signed) => "flat_signed",
            Self::Flatten(FlattenProblem::Protected) => "flat_protected",
            Self::Flatten(FlattenProblem::TargetOpen) => "flat_target_open",
            Self::Signing(PadesError::Store(_)) => "sign_store",
            Self::Signing(PadesError::CertificateGone) => "sign_certificate_gone",
            Self::Signing(PadesError::CertificateUnusable(_)) => "sign_certificate_unusable",
            Self::Signing(PadesError::OutOfDate) => "sign_out_of_date",
            Self::Signing(PadesError::KeyAway) => "sign_key_away",
            Self::Signing(PadesError::KeyRefused(_)) => "sign_key_refused",
            Self::Signing(PadesError::OlderSignature) => "sign_older_signature",
            Self::Signing(PadesError::FormAsksForLooks) => "sign_form_looks",
            Self::Signing(PadesError::ChangesForbidden) => "sign_changes_forbidden",
            Self::Signing(PadesError::NoPage | PadesError::Structure(_)) => "sign_structure",
            Self::Signing(_) => "sign_failed",
        }
    }
}

/// Plan 177 A1, fix round 2, finding 3: the typed cause of a failed read or
/// write. Every conversion to `AppError` goes through these functions, so a
/// lock, a full disk or a refused access reaches the UI as `io_error` with
/// the detail `file_locked`, `disk_full` or `access_denied`, and the UI
/// translates it. No command formats such an error into its own text.
impl AppError {
    /// The cause that the UI names, when the chain of `error` holds an I/O
    /// error or a save error with one. For an `anyhow::Error` give
    /// `error.as_ref()`.
    pub fn io_cause(error: &(dyn std::error::Error + 'static)) -> Option<AppError> {
        std::iter::successors(Some(error), |cause| cause.source()).find_map(named_cause)
    }

    /// A PDF that did not load. A lock, a full disk or a refused access keeps
    /// its cause; any other error says that the file is damaged.
    pub fn pdf_load(error: lopdf::Error) -> AppError {
        Self::io_cause(&error).unwrap_or_else(|| AppError::PdfCorrupted {
            detail: error.to_string(),
        })
    }

    /// A blocking task that did not end (it panicked or was cancelled). The
    /// parameter type shows that this error is never a file error.
    pub fn join(error: tokio::task::JoinError) -> AppError {
        AppError::Internal {
            detail: format!("join: {error}"),
        }
    }

    /// The text that goes to the UI with `key()`, as its own field: the
    /// `detail` of the variant (for `io_error` the cause, when the UI names
    /// it), the path or the feature. A Pipeline event and a Pipeline report
    /// row send `key()` and this text; they never send one formatted text.
    pub fn detail(&self) -> Option<String> {
        match self {
            Self::FileNotFound { path } | Self::OutputFolder { path } => Some(path.clone()),
            Self::PdfCorrupted { detail }
            | Self::InvalidArgument { detail }
            | Self::IoError { detail }
            | Self::Internal { detail }
            | Self::EncodingMismatch { detail }
            | Self::LibreofficeMissing { detail }
            | Self::OcrLanguageMissing { detail }
            | Self::OcrLanguageFile { detail } => Some(detail.clone()),
            Self::SidecarFailed {
                tool, exit_code, ..
            } => Some(format!("{tool} exit {exit_code}")),
            Self::Unimplemented { feature } => Some(feature.clone()),
            Self::FontNotAvailable { font } => Some(font.clone()),
            Self::StampPicture { file, .. } => Some(file.clone()),
            Self::Flatten(FlattenProblem::TextLost { field, .. }) => Some(field.clone()),
            Self::Flatten(FlattenProblem::CopyWrong { detail }) => Some(detail.clone()),
            Self::Signing(PadesError::KeyRefused(error) | PadesError::Store(error)) => {
                Some(error.to_string())
            }
            Self::Signing(error) => Some(error.to_string()),
            Self::OcrPageFailed { page, .. } | Self::OcrLayerExists { page } => {
                Some(page.to_string())
            }
            Self::PagesUnreadable
            | Self::RunStopped
            | Self::PasswordRequired
            | Self::PasswordInvalid
            | Self::Cancelled
            | Self::OcrNoLanguage
            | Self::OcrNoImagePage
            | Self::LibraryDamaged
            | Self::Picture(_)
            | Self::Flatten(_) => None,
        }
    }
}

/// The named cause of one error of a chain: a save error, a font or a picture
/// that is not there, or an I/O error with a cause that the UI names.
fn named_cause(error: &(dyn std::error::Error + 'static)) -> Option<AppError> {
    if let Some(lopdf::Error::InvalidPassword) = error.downcast_ref() {
        return Some(AppError::PasswordRequired);
    }
    if let Some(save) = error.downcast_ref::<SaveError>() {
        return Some(save.clone().into());
    }
    if let Some(FontNotAvailable { font }) = error.downcast_ref() {
        return Some(AppError::FontNotAvailable { font: font.clone() });
    }
    if let Some(StampPictureLost { page, file }) = error.downcast_ref() {
        return Some(AppError::StampPicture {
            page: *page,
            file: file.clone(),
        });
    }
    if let Some(problem) = error.downcast_ref::<PictureProblem>() {
        return Some(AppError::Picture(*problem));
    }
    error
        .downcast_ref::<std::io::Error>()
        .and_then(SaveError::named_cause)
        .map(AppError::from)
}

impl Serialize for AppError {
    fn serialize<S: Serializer>(&self, ser: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let mut m = ser.serialize_map(Some(2))?;
        m.serialize_entry("key", self.key())?;
        let data = match self {
            Self::FileNotFound { path } => serde_json::json!({ "path": path }),
            Self::SidecarFailed {
                tool,
                exit_code,
                stderr_tail,
            } => serde_json::json!({
                "tool": tool,
                "exit_code": exit_code,
                "stderr_tail": stderr_tail,
            }),
            Self::Unimplemented { feature } => serde_json::json!({ "feature": feature }),
            Self::FontNotAvailable { font } => serde_json::json!({ "font": font }),
            Self::OcrPageFailed { page, cause } => {
                serde_json::json!({ "page": page, "cause": cause })
            }
            Self::OcrLayerExists { page } => serde_json::json!({ "page": page }),
            Self::StampPicture { page, file } => {
                serde_json::json!({ "page": page, "file": file })
            }
            Self::Flatten(FlattenProblem::TextLost {
                field,
                page,
                letters,
            }) => {
                serde_json::json!({ "field": field, "page": page, "letters": letters })
            }
            other => match other.detail() {
                Some(detail) => serde_json::json!({ "detail": detail }),
                None => serde_json::json!({}),
            },
        };
        m.serialize_entry("data", &data)?;
        m.end()
    }
}

// Manual specta::Type impl: serialized shape is `{ key: string, data: object }`.
// We can't auto-derive because of the custom Serialize that flattens variants
// into this shape. `data` is intentionally typed as a TypeScript `Record<string,
// unknown>` via `specta_typescript::opaque::define`: each variant has its own
// payload shape (FileNotFound carries `path`, SidecarFailed carries `tool +
// exit_code + stderr_tail`, etc.) and the front-end discriminates on `key`.
// Trying to fully derive the union would require duplicating the variant list
// here; an opaque object is honest about the structural-typing tradeoff.
//
// Calling `serde_json::Value::definition` directly here would stack-overflow
// because specta's built-in impl uses `Vec<Value>` and `Map<String, Value>`
// recursively without an NDT boundary to break the cycle.
impl specta::Type for AppError {
    fn definition(types: &mut specta::Types) -> specta::datatype::DataType {
        use specta::datatype::{Field, Struct};
        Struct::named()
            .field(
                "key",
                Field::new(<String as specta::Type>::definition(types)),
            )
            .field(
                "data",
                Field::new(<specta_typescript::Unknown as specta::Type>::definition(
                    types,
                )),
            )
            .build()
    }
}

/// An I/O error is `io_error`. Its detail is the cause when the UI names it
/// (`file_locked`, `disk_full`, `access_denied`), else the text of the
/// error.
impl From<std::io::Error> for AppError {
    fn from(e: std::io::Error) -> Self {
        SaveError::from(e).into()
    }
}

/// Plan 177 A1 fix round 1 (finding 6) and fix round 2 (finding 3): a save
/// error or an I/O error keeps its cause (`io_error` with `file_locked`,
/// `disk_full` or `access_denied`) when it comes back through an `anyhow`
/// service, also under a `context` and inside a `lopdf` error. Any other
/// error is `internal` with the whole chain as text.
impl From<anyhow::Error> for AppError {
    fn from(e: anyhow::Error) -> Self {
        AppError::io_cause(e.as_ref()).unwrap_or_else(|| AppError::Internal {
            detail: format!("{e:#}"),
        })
    }
}

impl From<sqlx::Error> for AppError {
    fn from(e: sqlx::Error) -> Self {
        AppError::Internal {
            detail: e.to_string(),
        }
    }
}

pub type AppResult<T> = std::result::Result<T, AppError>;

/// Runs `job` (lopdf work) on a blocking thread. Its error keeps a save
/// cause through `From<anyhow::Error>`.
pub async fn run_blocking<T: Send + 'static>(
    job: impl FnOnce() -> anyhow::Result<T> + Send + 'static,
) -> AppResult<T> {
    on_blocking_thread(move || job().map_err(AppError::from)).await
}

/// `run_blocking` for a job with typed errors.
pub async fn on_blocking_thread<T: Send + 'static>(
    job: impl FnOnce() -> AppResult<T> + Send + 'static,
) -> AppResult<T> {
    tokio::task::spawn_blocking(job)
        .await
        .map_err(AppError::join)?
}
