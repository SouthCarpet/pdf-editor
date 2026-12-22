//! Cleanup of the setups that earlier updates left (plan 177 A2, task 4).
//!
//! It runs once at app start, in the background, on
//! `%LOCALAPPDATA%\PDF Editor\updates` and on `%TEMP%`, where version 1.1.0
//! put its downloads. The rule, and nothing outside it goes:
//!
//! - A direct subfolder `pdf-editor-update-*` that holds only files the app
//!   writes there (`is_download_file`), or nothing, when the folder and
//!   every file in it are older than `MAX_AGE`.
//! - In the updates folder also a loose setup or `SHA256SUMS.txt`
//!   (`is_loose_download`) older than `MAX_AGE`. In `%TEMP%` a loose file
//!   can belong to another program, so it stays.
//!
//! A link, a subfolder, any other file name and anything Windows does not
//! open keep the item. A folder is judged and emptied through one pin
//! (`util/pinned_dir.rs`): nobody can rename or replace it meanwhile. A file
//! is deleted through a handle that shares no writing, after its kind, its
//! path and its age were read from that handle. So no check is made on a
//! path that can change before the deletion.
//!
//! A running download is safe twice: its folder is young, and its pin does
//! not share deletion, so the cleanup cannot open the folder.
use crate::services::update_install::{DOWNLOAD_DIR_PREFIX, SUMS_ASSET};
use crate::util::pinned_dir::{Entry, PinnedDir, Refused};
use crate::util::test_hook;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// An item must be older than this to go.
pub const MAX_AGE: Duration = Duration::from_secs(7 * 24 * 60 * 60);

/// Why an item with the name of a download stays.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeepReason {
    Young,
    Link,
    ForeignFile,
    Subfolder,
    /// Windows did not open, list or delete it.
    Error(String),
}

impl From<Refused> for KeepReason {
    fn from(refused: Refused) -> Self {
        match refused {
            Refused::Link => KeepReason::Link,
            other => KeepReason::Error(other.to_string()),
        }
    }
}

impl From<io::Error> for KeepReason {
    fn from(error: io::Error) -> Self {
        KeepReason::Error(error.to_string())
    }
}

/// The items with the name of a download. Other items are not listed.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct CleanupReport {
    pub removed: Vec<PathBuf>,
    pub kept: Vec<(PathBuf, KeepReason)>,
}

pub fn is_download_folder(name: &str) -> bool {
    name.starts_with(DOWNLOAD_DIR_PREFIX)
}

/// `pdf-editor-setup-*.exe` or `SHA256SUMS.txt`.
pub fn is_loose_download(name: &str) -> bool {
    let setup = name.starts_with("pdf-editor-setup-") && name.ends_with(".exe");
    setup || name == SUMS_ASSET
}

/// A file of a download folder: also the setup that is not complete.
pub fn is_download_file(name: &str) -> bool {
    is_loose_download(name)
        || name
            .strip_suffix(".part")
            .is_some_and(|setup| setup != SUMS_ASSET && is_loose_download(setup))
}

/// Cleans the updates folder `dir`: download folders and loose files. A
/// link at `dir` itself is refused; a missing `dir` is nothing to clean.
pub fn cleanup_old_installers(dir: &Path, now: SystemTime) -> CleanupReport {
    clean(dir, pin_updates(dir), now, true)
}

/// Cleans `%TEMP%`: only the download folders of version 1.1.0. A link at
/// `%TEMP%` itself is the choice of the user and is followed.
pub fn cleanup_old_download_folders(temp: &Path, now: SystemTime) -> CleanupReport {
    let pinned = PinnedDir::shared_base(temp).map_err(Refused::Io);
    clean(temp, pinned, now, false)
}

fn pin_updates(dir: &Path) -> Result<PinnedDir, Refused> {
    let (Some(parent), Some(name)) = (dir.parent(), dir.file_name()) else {
        return Err(Refused::WrongKind);
    };
    PinnedDir::shared_base(parent)?.shared_child(name)
}

fn clean(
    path: &Path,
    pinned: Result<PinnedDir, Refused>,
    now: SystemTime,
    loose_files: bool,
) -> CleanupReport {
    let mut report = CleanupReport::default();
    let listed = pinned.and_then(|base| Ok((base.entries()?, base)));
    let (entries, base) = match listed {
        Ok(listed) => listed,
        Err(refused) if refused.is_missing() => return report,
        Err(refused) => {
            report.kept.push((path.to_path_buf(), refused.into()));
            return report;
        }
    };
    let limit = now - MAX_AGE;
    for entry in entries {
        let name = entry.name.to_string_lossy();
        let removed = if is_download_folder(&name) {
            remove_folder(&base, &entry, limit)
        } else if loose_files && is_loose_download(&name) {
            remove_loose_file(path, &base, &entry, limit)
        } else {
            continue;
        };
        let item = path.join(&entry.name);
        match removed {
            Ok(()) => report.removed.push(item),
            Err(reason) => report.kept.push((item, reason)),
        }
    }
    report
}

fn check_age(modified: SystemTime, limit: SystemTime) -> Result<(), KeepReason> {
    if modified < limit {
        Ok(())
    } else {
        Err(KeepReason::Young)
    }
}

/// An entry that must be a plain file the app writes.
fn check_file(entry: &Entry, owned: fn(&str) -> bool) -> Result<(), KeepReason> {
    if entry.is_link {
        Err(KeepReason::Link)
    } else if entry.is_dir {
        Err(KeepReason::Subfolder)
    } else if !entry.name.to_str().is_some_and(owned) {
        Err(KeepReason::ForeignFile)
    } else {
        Ok(())
    }
}

fn remove_file(dir: &PinnedDir, entry: &Entry, limit: SystemTime) -> Result<(), KeepReason> {
    if dir.delete_file_older(&entry.name, limit)? {
        Ok(())
    } else {
        Err(KeepReason::Young)
    }
}

fn remove_loose_file(
    path: &Path,
    base: &PinnedDir,
    entry: &Entry,
    limit: SystemTime,
) -> Result<(), KeepReason> {
    check_file(entry, is_loose_download)?;
    check_age(entry.modified, limit)?;
    test_hook::at(test_hook::CLEANUP_LISTED, path);
    remove_file(base, entry, limit)
}

/// The listing says "young" before the folder is opened, so the cleanup
/// never opens the folder of a download that has just begun.
fn remove_folder(base: &PinnedDir, entry: &Entry, limit: SystemTime) -> Result<(), KeepReason> {
    if entry.is_link {
        return Err(KeepReason::Link);
    }
    if !entry.is_dir {
        return Err(KeepReason::ForeignFile);
    }
    check_age(entry.modified, limit)?;
    let dir = base.child(&entry.name)?;
    let files = dir.entries()?;
    for file in &files {
        check_file(file, is_download_file)?;
    }
    check_age(dir.modified()?, limit)?;
    for file in &files {
        check_age(file.modified, limit)?;
    }
    test_hook::at(test_hook::CLEANUP_LISTED, dir.path());
    for file in &files {
        remove_file(&dir, file, limit)?;
    }
    Ok(dir.remove_if_empty()?)
}

#[cfg(test)]
#[path = "update_cleanup_tests.rs"]
mod tests;
