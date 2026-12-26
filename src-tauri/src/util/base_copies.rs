//! The base copies of the timed save (plan 177 A3 P4).
//!
//! A timed save writes the pending items into the user's file and keeps them
//! pending. The app then shows and edits a copy of that file from before the
//! first timed save, the base copy. It is a full copy of a private document:
//! the next manual save and the close of the tab delete it.
//!
//! A watermark uses the folder too (plan 177 A5): each step of its Undo holds
//! one copy, which goes with the step (`src/lib/toolUndo.ts`).
//!
//! The copies have their own folder, `paths::base_copies_dir()`, and not the
//! work folder, because the work folder is cleared by age. A recovery record
//! can name a base copy for as long as the user does not open the document.
//! The app start and the app exit delete each copy that no record names
//! (`commands::timed_save::clear_base_copies`, `clear_base_copies_at_exit`),
//! so a copy that a delete could not remove goes at a later start.
//!
//! Each listing and each delete goes through a pin of the folder
//! (`util::pinned_dir`), as in `util::work_dir`: a folder that is a link is
//! refused, and a link in it is never followed.

use crate::error::{AppError, AppResult};
use crate::util::atomic_write::SaveError;
use crate::util::file_stamp::FileStamp;
use crate::util::pinned_dir::{delete_on_close, PinnedDir};
use crate::util::work_dir::{
    pin_work_folder as pin_app_folder, random_uuid, refused_root, work_file_name,
};
use serde::Serialize;
use std::ffi::OsStr;
use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

const PREFIX: &str = "base-";
const SUFFIX: &str = ".pdf";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct BaseCopy {
    pub path: String,
    /// The stamp of the copy. A later difference says that it is damaged.
    pub stamp: FileStamp,
    /// The stamp of the source file, whose bytes the copy holds.
    pub source_stamp: FileStamp,
}

/// `base-<uuid>.pdf`, the only names that this module makes and deletes.
pub fn is_base_copy(name: &str) -> bool {
    name.strip_prefix(PREFIX)
        .and_then(|rest| rest.strip_suffix(SUFFIX))
        .is_some_and(is_uuid)
}

/// The form of `random_uuid`: 36 characters, lower-case hex, four dashes.
fn is_uuid(text: &str) -> bool {
    text.len() == 36
        && text.bytes().enumerate().all(|(index, byte)| match index {
            8 | 13 | 18 | 23 => byte == b'-',
            _ => byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte),
        })
}

/// Copies `source` into a new file of `dir`. A source that changes during
/// the copy, and any failed step, leave no file.
pub fn make_base_copy_in(dir: &Path, source: &Path) -> AppResult<BaseCopy> {
    let mut input = File::open(source)?;
    let before = FileStamp::of_open(&input)?;
    copy_unchanged(dir, &mut input, before)
}

/// Copies `input`, whose stamp was `before` when the copy began. The bytes
/// are of one version of the file only when the stamp is the same at the end.
fn copy_unchanged(dir: &Path, input: &mut File, before: FileStamp) -> AppResult<BaseCopy> {
    let pin = pin_app_folder(dir).map_err(|refused| refused_root(dir, refused))?;
    let name = format!("{PREFIX}{}{SUFFIX}", random_uuid());
    let stamp = write_new_copy(&pin, &name, input)?;
    if FileStamp::of_open(input)? != before {
        delete_logged(&pin, &name);
        return Err(SaveError::Changed.into());
    }
    Ok(BaseCopy {
        path: dir.join(name).to_string_lossy().into_owned(),
        stamp,
        source_stamp: before,
    })
}

/// Writes `input` into the new file `name` and gives the stamp of that file.
/// A failed step deletes the file.
fn write_new_copy(
    pin: &PinnedDir,
    name: &str,
    input: &mut dyn Read,
) -> Result<FileStamp, SaveError> {
    let mut file = pin.create_file(OsStr::new(name))?;
    let written = io::copy(input, &mut file)
        .and_then(|_| file.sync_all())
        .and_then(|()| FileStamp::of_open(&file));
    if written.is_err() {
        let _ = delete_on_close(&file);
    }
    Ok(written?)
}

/// Deletes one base copy. A file that is not there is no error.
pub fn delete_base_copy_in(dir: &Path, path: &str) -> AppResult<()> {
    let name = work_file_name(dir, path)?;
    if !name.to_str().is_some_and(is_base_copy) {
        return Err(AppError::InvalidArgument {
            detail: format!("not a base copy: {path}"),
        });
    }
    let pin = pin_app_folder(dir).map_err(|refused| refused_root(dir, refused))?;
    match pin.delete_file(&name) {
        Err(refused) if !refused.is_missing() => {
            tracing::warn!(
                target: "workspace",
                "the base copy {name:?} stays until the next start: {refused}"
            );
            Err(io::Error::from(refused).into())
        }
        _ => Ok(()),
    }
}

/// The names of the base copies in `dir`.
pub fn list_base_copies_in(dir: &Path) -> io::Result<Vec<String>> {
    let entries = pin_app_folder(dir)?.entries()?;
    let mut names: Vec<String> = entries
        .into_iter()
        .filter(|entry| !entry.is_dir && !entry.is_link)
        .filter_map(|entry| entry.name.into_string().ok())
        .filter(|name| is_base_copy(name))
        .collect();
    names.sort();
    Ok(names)
}

/// Deletes each copy in `names` that no text in `records` names, and gives
/// the number of copies that stay because Windows did not delete them.
pub fn delete_unnamed_in(dir: &Path, names: &[String], records: &[String]) -> io::Result<usize> {
    let pin = pin_app_folder(dir)?;
    let is_named = |name: &String| records.iter().any(|record| record.contains(name.as_str()));
    let unnamed = names.iter().filter(|name| !is_named(name));
    Ok(unnamed.filter(|name| !delete_logged(&pin, name)).count())
}

/// False, with a log line, when the copy stays.
fn delete_logged(pin: &PinnedDir, name: &str) -> bool {
    match pin.delete_file(OsStr::new(name)) {
        Err(refused) if !refused.is_missing() => {
            tracing::warn!(
                target: "workspace",
                "the base copy {name} stays until the next start: {refused}"
            );
            false
        }
        _ => true,
    }
}

#[cfg(test)]
#[path = "base_copies_tests.rs"]
mod tests;
