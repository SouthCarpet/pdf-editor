// Workspace document inspection. Synchronous because lopdf does blocking I/O;
// commands wrap us in `spawn_blocking`. Returns an `OpenedDocument` snapshot
// the frontend uses to populate the workspace shell (page count drives the
// thumbnail strip, metadata feeds the inspector). A file that opens only with a
// password is an error (`password_required`), as in every tool: the viewer has
// no question for it.
use crate::error::{AppError, AppResult};
use crate::services::pdf_reader::{LopdfReader, PdfMetadata, PdfReader};
use crate::util::file_stamp::FileStamp;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
pub struct OpenedDocument {
    pub path: String,
    pub page_count: usize,
    pub metadata: PdfMetadata,
    pub is_encrypted: bool,
    pub size_bytes: u64,
    /// The stamp of the file before it was read. Another stamp later says that
    /// a tool or another program replaced the file of the tab.
    pub stamp: Option<FileStamp>,
}

pub fn inspect_document(path: &Path) -> AppResult<OpenedDocument> {
    if !path.exists() {
        return Err(AppError::FileNotFound {
            path: path.display().to_string(),
        });
    }
    // RUSTSEC-2026-0187 is handled inside LopdfReader::open, which goes
    // through pdf_guard::load_guarded. An explicit guard_path call stood here
    // first, before the sweep covered every load site, and once the sweep
    // landed it made this path read and scan the whole file TWICE for no
    // added protection. Removed rather than kept "for safety": a redundant
    // check that costs a second full read of every opened document is a cost,
    // not a belt.
    // Plan 177 A1, fix round 2, finding 3: a file that another program holds
    // is not a damaged PDF. The lock keeps its cause.
    let stamp = FileStamp::of(path).ok();
    let reader = LopdfReader::open(path).map_err(AppError::from)?;
    Ok(OpenedDocument {
        path: path.display().to_string(),
        page_count: reader.page_count(),
        metadata: reader.metadata(),
        is_encrypted: reader.is_encrypted(),
        size_bytes: std::fs::metadata(path).map(|m| m.len()).unwrap_or(0),
        stamp,
    })
}
