//! The file that mutool draws when the app needs a picture of a page (plan 177
//! A6, controller call 3).
//!
//! mutool draws a form field with no look in the file by itself, and then it
//! cuts letters outside Latin-1 (`services/field_look.rs`). So a picture of a
//! page starts from a `DrawnFile`: the file of the user, or a work copy in
//! which each field has the look that "Save to send" writes. The wrapper of
//! mutool takes nothing else, so a new caller cannot forget it.
use crate::error::{on_blocking_thread, AppResult};
use crate::services::flatten::{has_form, write_missing_looks};
use crate::services::fonts::system_fonts;
use crate::services::pdf_guard::{load_guarded_bytes, load_guarded_objects, refuse_cut_version};
use crate::util::atomic_write::save_pdf;
use crate::util::work_dir::work_file_path_in;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrawnFile {
    path: PathBuf,
}

impl DrawnFile {
    /// `input`, or a copy of it in `folder` when a field has no look or when
    /// the form says that its looks are old. A run calls this once for a file
    /// and removes `folder` at its end.
    pub async fn of(input: &Path, folder: &Path) -> AppResult<Self> {
        let (source, folder) = (input.to_path_buf(), folder.to_path_buf());
        let copy = on_blocking_thread(move || copy_with_looks(&source, &folder)).await?;
        Ok(Self::as_it_is(copy.unwrap_or_else(|| input.to_path_buf())))
    }

    /// For a file that the app wrote with the looks in it, or with no field.
    pub fn as_it_is(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

/// `None` when the file needs no copy. A file or a form that the app cannot
/// read is drawn as mutool draws it, and mutool says what is wrong with it. An
/// error for a file whose last save was cut: mutool says nothing about that.
fn copy_with_looks(input: &Path, folder: &Path) -> AppResult<Option<PathBuf>> {
    let Ok(bytes) = std::fs::read(input) else {
        return Ok(None);
    };
    refuse_cut_version(&bytes)?;
    let no_form = load_guarded_objects(&bytes, input).map(|doc| !has_form(&doc));
    if no_form.unwrap_or(true) {
        return Ok(None);
    }
    let Ok(mut doc) = load_guarded_bytes(&bytes, input) else {
        return Ok(None);
    };
    match write_missing_looks(&mut doc, &|name| system_fonts().find(name)) {
        Ok(true) => {
            let copy = work_file_path_in(folder, "looks")?;
            save_pdf(&mut doc, &copy)?;
            Ok(Some(copy))
        }
        Ok(false) => Ok(None),
        Err(error) => {
            tracing::warn!(%error, "the looks of the fields are not drawn");
            Ok(None)
        }
    }
}
