//! The app work folder, `paths::work_dir()` (plan 177 A1, spec 6.8 "Safe
//! save"; fix round 1, finding 2).
//!
//! The tools write their intermediate files here, never next to the user's
//! file. The front end asks for a path with `work_file_path_in` and deletes
//! the files with `delete_work_files_in` when the run ends;
//! `clear_work_dir_in` at app start deletes what a crash left behind.
//!
//! A tool that writes into a path the user chose (a save, a save-as, an
//! export, a tool output) writes into a `WorkFolder` first. `commit` then
//! puts the result at the user's path with `atomic_write::copy_replace`, so
//! a failed tool or a failed replace leaves the user's file as it was (fix
//! round 1, finding 1).
//!
//! Every delete and every listing goes through a pin of the work folder
//! (`util::pinned_dir`). The pin opens the work folder once, through its
//! parent, and refuses it when it is a link or a junction. Each file is
//! opened, checked and deleted through its own handle, and a link is never
//! followed. A path that a request names is checked on its text first: it
//! must be absolute, hold no `.` or `..` component and name a file directly
//! in the work folder, also when the file does not exist.

use crate::error::{AppError, AppResult};
use crate::util::pinned_dir::{Entry, PinnedDir, Refused};
use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// A work file older than this is left over from an earlier run.
pub const MAX_AGE: Duration = Duration::from_secs(24 * 60 * 60);
const LABEL_MAX_LEN: usize = 32;

/// A new, unique `<label>-<uuid>.pdf` path in `work`. `label` is
/// `[a-z0-9_-]{1,32}`.
pub fn work_file_path_in(work: &Path, label: &str) -> AppResult<PathBuf> {
    check_label(label)?;
    Ok(work.join(format!("{label}-{}.pdf", random_uuid())))
}

fn check_label(label: &str) -> AppResult<()> {
    let allowed = |byte: u8| {
        byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_' || byte == b'-'
    };
    if (1..=LABEL_MAX_LEN).contains(&label.len()) && label.bytes().all(allowed) {
        return Ok(());
    }
    Err(AppError::InvalidArgument {
        detail: format!("work file label {label:?} is not [a-z0-9_-]{{1,32}}"),
    })
}

/// A version 4 UUID from the standard library's per-process random keys.
fn random_uuid() -> String {
    use std::hash::BuildHasher;
    let high = std::collections::hash_map::RandomState::new().hash_one(1u8);
    let low = std::collections::hash_map::RandomState::new().hash_one(2u8);
    let bits = (u128::from(high) << 64) | u128::from(low);
    let bits = (bits & !(0xF << 76)) | (0x4 << 76);
    let bits = (bits & !(0x3 << 62)) | (0x2 << 62);
    let hex = format!("{bits:032x}");
    format!(
        "{}-{}-{}-{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    )
}

/// Deletes work files. Refuses the whole list, and deletes nothing, when one
/// path is not a plain file name directly in `work` or names a link or a
/// folder. A path whose file does not exist is skipped.
pub fn delete_work_files_in(work: &Path, paths: &[String]) -> AppResult<()> {
    let names = paths
        .iter()
        .map(|path| work_file_name(work, path))
        .collect::<AppResult<Vec<_>>>()?;
    let pin = pin_work_folder(work).map_err(|refused| refused_root(work, refused))?;
    for (name, path) in names.iter().zip(paths) {
        check_plain_file(&pin, name, path)?;
    }
    for (name, path) in names.iter().zip(paths) {
        match pin.delete_file(name) {
            Ok(()) => {}
            Err(refused) if refused.is_missing() => {}
            Err(Refused::Io(error)) => return Err(error.into()),
            Err(_) => return Err(not_a_work_file(path)),
        }
    }
    Ok(())
}

fn not_a_work_file(path: &str) -> AppError {
    AppError::InvalidArgument {
        detail: format!("not a work file: {path}"),
    }
}

fn refused_root(work: &Path, refused: Refused) -> AppError {
    AppError::IoError {
        detail: format!("work folder {}: {refused}", work.display()),
    }
}

/// The file name of `path` when its text names an entry directly in
/// `work`: absolute, no `.` or `..` component, and the folder part spelled
/// as `work` (without case). Nothing is read from the disk.
fn work_file_name(work: &Path, path: &str) -> AppResult<OsString> {
    let has_dot_component = path
        .split(['\\', '/'])
        .any(|part| part == "." || part == "..");
    let as_path = Path::new(path);
    if has_dot_component || !as_path.is_absolute() {
        return Err(not_a_work_file(path));
    }
    let in_work = as_path
        .parent()
        .is_some_and(|parent| same_text(parent, work));
    as_path
        .file_name()
        .filter(|_| in_work)
        .map(|name| name.to_os_string())
        .ok_or_else(|| not_a_work_file(path))
}

/// NTFS compares names without case.
fn same_text(a: &Path, b: &Path) -> bool {
    a.as_os_str().to_string_lossy().to_lowercase() == b.as_os_str().to_string_lossy().to_lowercase()
}

/// Refuses `name` when it exists and is not a regular file (a link, a
/// junction, a folder). `delete_file` checks the same on its handle; this
/// pass lets a refused list delete nothing.
fn check_plain_file(pin: &PinnedDir, name: &OsString, path: &str) -> AppResult<()> {
    match std::fs::symlink_metadata(pin.path().join(name)) {
        Ok(meta) if !meta.file_type().is_file() => Err(not_a_work_file(path)),
        _ => Ok(()),
    }
}

/// Opens `work` through its parent folder and refuses it when it is a link,
/// a junction or a file, or when its real path is not `<parent>\<name>`.
fn pin_work_folder(work: &Path) -> Result<PinnedDir, Refused> {
    let (Some(parent), Some(name)) = (work.parent(), work.file_name()) else {
        return Err(Refused::WrongKind);
    };
    PinnedDir::base(parent)?.shared_child(name)
}

/// At app start: deletes the entries of `work` older than `MAX_AGE`. A file
/// goes through its own handle; a stale tool subfolder goes with
/// `std::fs::remove_dir_all`, which removes a link inside it and never
/// follows one. A link directly in `work` is kept and not followed. Fails,
/// and deletes nothing, when `work` itself is a link or a junction.
pub fn clear_work_dir_in(work: &Path, now: SystemTime) -> io::Result<()> {
    let pin = pin_work_folder(work)?;
    let mut first_error = None;
    for entry in pin.entries()? {
        if entry.is_link || !is_stale(entry.modified, now) {
            continue;
        }
        if let Err(error) = remove_entry(&pin, &entry) {
            tracing::warn!(
                target: "workspace",
                "could not delete the work entry {:?}: {error}",
                entry.name
            );
            first_error.get_or_insert(error);
        }
    }
    first_error.map_or(Ok(()), Err)
}

fn remove_entry(pin: &PinnedDir, entry: &Entry) -> io::Result<()> {
    if entry.is_dir {
        return std::fs::remove_dir_all(pin.path().join(&entry.name));
    }
    match pin.delete_file(&entry.name) {
        Err(refused) if refused.is_missing() => Ok(()),
        other => other.map_err(io::Error::from),
    }
}

fn is_stale(modified: SystemTime, now: SystemTime) -> bool {
    now.duration_since(modified).is_ok_and(|age| age > MAX_AGE)
}

/// A new subfolder `<label>-<uuid>` of the work folder for the outputs of
/// one tool run. The tool writes into it; `commit` and `commit_into` put
/// the results at the user's paths with `atomic_write::copy_replace`.
/// Dropping it removes the subfolder and everything in it, through a pin of
/// the work folder.
#[derive(Debug)]
pub struct WorkFolder {
    work: PathBuf,
    name: OsString,
    path: PathBuf,
}

impl WorkFolder {
    /// Creates the subfolder in `work`. `label` is `[a-z0-9_-]{1,32}`.
    pub fn new_in(work: &Path, label: &str) -> AppResult<Self> {
        check_label(label)?;
        let name = OsString::from(format!("{label}-{}", random_uuid()));
        let path = work.join(&name);
        std::fs::create_dir(&path)?;
        Ok(Self {
            work: work.to_path_buf(),
            name,
            path,
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The path of the file `name` in this folder (not created).
    pub fn file(&self, name: &str) -> PathBuf {
        self.path.join(name)
    }

    /// Puts `staged`, a file the tool wrote into this folder, at `target`.
    /// A failure leaves `target` as it was.
    pub fn commit(&self, staged: &Path, target: &Path) -> AppResult<()> {
        crate::util::atomic_write::copy_replace(staged, target).map_err(AppError::from)
    }

    /// Commits each of `staged` to `out_dir` under its own file name, in
    /// order, and returns the targets. It stops at the first failure: the
    /// files before it are replaced, the others stay as they were; no file
    /// is half written.
    pub fn commit_into(&self, staged: &[PathBuf], out_dir: &Path) -> AppResult<Vec<PathBuf>> {
        staged
            .iter()
            .map(|file| {
                let name = file.file_name().ok_or_else(|| AppError::Internal {
                    detail: format!("{} has no file name", file.display()),
                })?;
                let target = out_dir.join(name);
                self.commit(file, &target)?;
                Ok(target)
            })
            .collect()
    }

    /// Removes the subfolder through a pin of the work folder, so a work
    /// folder that became a link is never followed.
    fn remove(&self) -> io::Result<()> {
        let pin = pin_work_folder(&self.work)?;
        match std::fs::remove_dir_all(pin.path().join(&self.name)) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            other => other,
        }
    }
}

impl Drop for WorkFolder {
    fn drop(&mut self) {
        if let Err(error) = self.remove() {
            tracing::warn!(
                target: "workspace",
                "could not remove the work folder {}: {error}",
                self.path.display()
            );
        }
    }
}

#[cfg(test)]
#[path = "work_dir_tests.rs"]
mod work_dir_tests;
