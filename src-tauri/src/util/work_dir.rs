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
//! Every delete, every listing and every read that the app itself makes
//! goes through a pin of the work folder (`util::pinned_dir`). The pin
//! opens the work folder once, through its parent, and refuses it when it
//! is a link or a junction. Each file is opened, checked and read or deleted
//! through its own handle, and a link is never followed: the retry list, the
//! work file that a save copies to the user's path (`open_work_file_in`) and
//! the staged file of a `WorkFolder::commit` (fix round 2, finding 5). A
//! path that a request names is checked on its text first: it must be
//! absolute, hold no `.` or `..` component and name a file directly in the
//! work folder, also when the file does not exist.
//!
//! The tools themselves (lopdf, the sidecars) read and write their stage
//! files by path. Those paths are new names that the app made, inside a
//! `WorkFolder` that is pinned for the whole run.
//!
//! A work file or a tool subfolder that a delete cannot remove (another
//! program holds it open) is logged and noted in the retry list
//! (`RETRY_LIST`). Each later start tries again, whatever the age of the
//! entry, and removes it when nothing holds it (fix round 1, finding 5).
//! The user gets one short note for it (fix round 2, finding 4).

use crate::error::Reason;
use crate::error::{AppError, AppResult};
use crate::util::atomic_write::NewFile;
use crate::util::cancellation::stop_if_cancelled;
use crate::util::pinned_dir::{Entry, PinnedDir, Refused};
use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};
use tokio_util::sync::CancellationToken;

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
pub(super) fn random_uuid() -> String {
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
/// folder. A path whose file does not exist is skipped. A file that cannot
/// be deleted (another program holds it open) is logged and noted in the
/// retry list, the other files are still deleted, and the error of the
/// first one comes back; the next start deletes it.
pub fn delete_work_files_in(work: &Path, paths: &[String]) -> AppResult<()> {
    let names = paths
        .iter()
        .map(|path| work_file_name(work, path))
        .collect::<AppResult<Vec<_>>>()?;
    let pin = pin_work_folder(work).map_err(|refused| refused_root(work, refused))?;
    for (name, path) in names.iter().zip(paths) {
        check_plain_file(&pin, name, path)?;
    }
    let mut kept = Vec::new();
    let mut first_error = None;
    for (name, path) in names.iter().zip(paths) {
        match pin.delete_file(name) {
            Ok(()) => {}
            Err(refused) if refused.is_missing() => {}
            Err(Refused::Io(error)) => {
                kept.push(name.clone());
                first_error.get_or_insert(error);
            }
            Err(_) => return Err(not_a_work_file(path)),
        }
    }
    first_error.map_or(Ok(()), |error| Err(keep_for_next_start(work, &kept, error)))
}

/// Opens the work file `path` for reading through a pin of `work`. The text
/// of `path` must name a file directly in `work`, and the file must be a
/// plain file: no link, no junction, no second hard link. A save copies its
/// work file from this handle, so it never copies the bytes of a file
/// outside the work folder (fix round 2, finding 5).
pub fn open_work_file_in(work: &Path, path: &str) -> AppResult<File> {
    let name = work_file_name(work, path)?;
    let pin = pin_work_folder(work).map_err(|refused| refused_root(work, refused))?;
    pin.open_file(Path::new(&name))
        .map_err(|refused| match refused {
            Refused::Io(error) => error.into(),
            _ => not_a_work_file(path),
        })
}

/// Opens the source file of a save (`save_document`). A path in `work` is a
/// work file and opens through `open_work_file_in`. Any other path is a file
/// that the user chose (Organize copies the open document when it has no
/// stage) and opens as the user gave it.
pub fn open_save_source_in(work: &Path, path: &str) -> AppResult<File> {
    if work_file_name(work, path).is_ok() {
        return open_work_file_in(work, path);
    }
    Ok(File::open(path)?)
}

/// Logs the work files that stay, notes them in the retry list for the next
/// start, and gives the error of the first one.
fn keep_for_next_start(work: &Path, kept: &[OsString], error: io::Error) -> AppError {
    tracing::warn!(
        target: "workspace",
        "work files stay until the next start: {kept:?}: {error}"
    );
    note_for_next_start(work, kept);
    error.into()
}

fn note_for_next_start(work: &Path, kept: &[OsString]) {
    if let Err(list_error) = add_to_retry_list(work, kept) {
        tracing::warn!(
            target: "workspace",
            "could not note the work files for the next start: {list_error}"
        );
    }
}

fn not_a_work_file(path: &str) -> AppError {
    AppError::InvalidArgument {
        detail: format!("not a work file: {path}"),
    }
}

pub(super) fn refused_root(work: &Path, refused: Refused) -> AppError {
    Reason::WorkFolder {
        path: work.display().to_string(),
        detail: refused.to_string(),
    }
    .into()
}

/// The file name of `path` when its text names an entry directly in
/// `work`: absolute, no `.` or `..` component, and the folder part spelled
/// as `work` (without case). Nothing is read from the disk.
pub(super) fn work_file_name(work: &Path, path: &str) -> AppResult<OsString> {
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

/// True when `path` names a file directly in `work`.
pub fn is_work_file(work: &Path, path: &str) -> bool {
    work_file_name(work, path).is_ok()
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
pub(super) fn pin_work_folder(work: &Path) -> Result<PinnedDir, Refused> {
    let (Some(parent), Some(name)) = (work.parent(), work.file_name()) else {
        return Err(Refused::WrongKind);
    };
    PinnedDir::base(parent)?.shared_child(name)
}

/// At app start: deletes the entries of `work` older than `MAX_AGE`, and
/// the entries of the retry list whatever their age. A file goes through
/// its own handle; a tool subfolder goes with `std::fs::remove_dir_all`,
/// which removes a link inside it and never follows one. A link directly in
/// `work` is kept and not followed. Fails, and deletes nothing, when `work`
/// itself is a link or a junction.
///
/// A retry list that is not a plain file of the work folder is logged and
/// skipped: it is not read, not written and not deleted, and the entries go
/// by their age only (fix round 2, finding 5).
pub fn clear_work_dir_in(work: &Path, now: SystemTime) -> io::Result<()> {
    let pin = pin_work_folder(work)?;
    let _list = lock_retry_list();
    let list = plain_retry_list(&pin);
    let retry = list.as_deref().unwrap_or_default();
    let mut still_kept = Vec::new();
    let mut first_error = None;
    for entry in pin.entries()? {
        let in_list = retry.contains(&entry.name);
        if !is_to_clear(&entry, in_list, now) {
            continue;
        }
        let Err(error) = remove_logged(&pin, &entry) else {
            continue;
        };
        if in_list {
            still_kept.push(entry.name.clone());
        }
        first_error.get_or_insert(error);
    }
    if list.is_some() {
        write_retry_list(&pin, &still_kept)?;
    }
    first_error.map_or(Ok(()), Err)
}

/// A link is never cleared, and the retry list is not a work entry.
fn is_to_clear(entry: &Entry, in_list: bool, now: SystemTime) -> bool {
    let plain = !entry.is_link && entry.name != RETRY_LIST;
    plain && (in_list || is_stale(entry.modified, now))
}

/// The file in the work folder that names the entries a delete could not
/// remove (one name a line). `clear_work_dir_in` removes them at the next
/// start, whatever their age. A work name never starts with a dot, so no
/// work entry has this name. A name in the list is only compared with the
/// names that the folder listing gives; it is never made into a path.
const RETRY_LIST: &str = ".retry-delete";

/// One writer of the retry list at a time.
static RETRY_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn lock_retry_list() -> std::sync::MutexGuard<'static, ()> {
    RETRY_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The names in the retry list; none when there is no list. The list is
/// opened through the pin as a plain file (`PinnedDir::open_file`): a link,
/// a junction, a second hard link or a folder in its place is refused, and
/// nothing is read through it.
fn read_retry_list(pin: &PinnedDir) -> Result<Vec<OsString>, Refused> {
    let mut file = match pin.open_file(Path::new(RETRY_LIST)) {
        Ok(file) => file,
        Err(refused) if refused.is_missing() => return Ok(Vec::new()),
        Err(refused) => return Err(refused),
    };
    let mut text = String::new();
    file.read_to_string(&mut text)?;
    Ok(text.lines().map(OsString::from).collect())
}

/// The retry list for the start cleanup, or `None`, with a log line, when
/// the list is refused.
fn plain_retry_list(pin: &PinnedDir) -> Option<Vec<OsString>> {
    read_retry_list(pin)
        .inspect_err(|refused| {
            tracing::warn!(
                target: "workspace",
                "the retry list {RETRY_LIST} is skipped: {refused}"
            );
        })
        .ok()
}

/// Writes `names` as the retry list, or deletes the list when it is empty.
fn write_retry_list(pin: &PinnedDir, names: &[OsString]) -> io::Result<()> {
    if names.is_empty() {
        return match pin.delete_file(OsStr::new(RETRY_LIST)) {
            Err(refused) if refused.is_missing() => Ok(()),
            other => other.map_err(io::Error::from),
        };
    }
    let text: String = names
        .iter()
        .map(|name| format!("{}\n", name.to_string_lossy()))
        .collect();
    pin.write_file(OsStr::new(RETRY_LIST), text.as_bytes())
}

/// Adds `names` to the retry list of `work`. Fails, and writes nothing, when
/// the list is not a plain file of the work folder.
fn add_to_retry_list(work: &Path, names: &[OsString]) -> io::Result<()> {
    let pin = pin_work_folder(work)?;
    let _list = lock_retry_list();
    let mut list = read_retry_list(&pin)?;
    for name in names {
        if !list.contains(name) {
            list.push(name.clone());
        }
    }
    write_retry_list(&pin, &list)
}

/// `remove_entry`, with a log line when the entry stays.
fn remove_logged(pin: &PinnedDir, entry: &Entry) -> io::Result<()> {
    remove_entry(pin, entry).inspect_err(|error| {
        tracing::warn!(
            target: "workspace",
            "could not delete the work entry {:?}: {error}",
            entry.name
        );
    })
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

/// Tells the user that a work folder with a copy of the document stays (the
/// front end shows the same short note as for a work file that stays).
pub type LeftoverNotice = Arc<dyn Fn() + Send + Sync>;

/// A new subfolder `<label>-<uuid>` of the work folder for the files of one
/// tool run. The tool writes into it; `commit` and `commit_results` put the
/// results at the user's paths with an atomic replace.
///
/// The subfolder is made and held open through a pin for the whole run, so
/// nobody can rename it or put a link in its place while a tool writes
/// (fix round 2, finding 5).
///
/// A run ends with `finish` or `finish_with` (fix round 2, finding 4): the
/// subfolder and everything in it is removed, and the cleanup result comes
/// back apart from the outcome of the run. A subfolder that stays (another
/// program holds a file in it) is logged, noted in the retry list for the
/// next starts, and the user gets the note. Dropping the folder with no
/// `finish` does the same, so an early return never skips the cleanup.
/// `keep` ends the run and leaves the files for the caller (a result that
/// the user still reads); the start cleanup removes them by their age.
pub struct WorkFolder {
    work: PathBuf,
    name: OsString,
    path: PathBuf,
    /// The pin of the subfolder. `None` when the run has ended.
    pin: Option<PinnedDir>,
    notice: Option<LeftoverNotice>,
    /// A test cancels here: each result is complete, and none is at its place.
    #[cfg(test)]
    before_last_look: Option<LeftoverNotice>,
}

impl std::fmt::Debug for WorkFolder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WorkFolder")
            .field("path", &self.path)
            .finish_non_exhaustive()
    }
}

impl WorkFolder {
    /// Creates the subfolder in `work`. `label` is `[a-z0-9_-]{1,32}`.
    /// Refuses a `work` that is a link or a junction.
    pub fn new_in(work: &Path, label: &str) -> AppResult<Self> {
        check_label(label)?;
        let name = OsString::from(format!("{label}-{}", random_uuid()));
        let root = pin_work_folder(work).map_err(|refused| refused_root(work, refused))?;
        let pin = root.create_dir(&name)?;
        Ok(Self {
            work: work.to_path_buf(),
            path: work.join(&name),
            name,
            pin: Some(pin),
            notice: None,
            #[cfg(test)]
            before_last_look: None,
        })
    }

    /// The same folder; `notice` runs when the folder stays after its run.
    pub fn with_notice(mut self, notice: LeftoverNotice) -> Self {
        self.notice = Some(notice);
        self
    }

    /// The same folder; `notice` runs before the last look at the cancel.
    #[cfg(test)]
    pub(crate) fn with_last_look(mut self, notice: Option<LeftoverNotice>) -> Self {
        self.before_last_look = notice;
        self
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The path of the file `name` in this folder (not created).
    pub fn file(&self, name: &str) -> PathBuf {
        self.path.join(name)
    }

    /// Puts `staged`, a file the tool wrote into this folder, at `target`.
    /// A failure leaves `target` as it was. `staged` is opened through the
    /// pin of this folder as a plain file, so a link in its place is
    /// refused and never followed.
    pub fn commit(&self, staged: &Path, target: &Path) -> AppResult<()> {
        let mut source = self.open_staged(staged)?;
        crate::util::atomic_write::replace_with(target, |file| {
            io::copy(&mut source, file).map(|_| ())
        })
        .map_err(AppError::from)
    }

    fn open_staged(&self, staged: &Path) -> AppResult<File> {
        let not_staged = || AppError::InvalidArgument {
            detail: format!("not a plain file of the work folder: {}", staged.display()),
        };
        let relative = staged.strip_prefix(&self.path).map_err(|_| not_staged())?;
        let pin = self.pin.as_ref().ok_or_else(not_staged)?;
        pin.open_file(relative).map_err(|refused| match refused {
            Refused::Io(error) => error.into(),
            _ => not_staged(),
        })
    }

    /// Puts the results of a job at their targets: `(file, target)`, where the
    /// file is in this folder or is a file of the user. After a cancel no
    /// target has changed (controller call 32 of plan 177 A6). It stops at the
    /// first target that Windows refuses, and no file is half written.
    pub fn commit_results(
        &self,
        results: &[(PathBuf, PathBuf)],
        cancel: &CancellationToken,
    ) -> AppResult<()> {
        let ready = self.make_ready(results, cancel)?;
        for (file, (_, target)) in ready.into_iter().zip(results) {
            file.place(target)?;
        }
        Ok(())
    }

    /// The first half of `commit_results`: each result is complete beside its
    /// target. Then comes the last look at the cancel.
    pub(crate) fn make_ready(
        &self,
        results: &[(PathBuf, PathBuf)],
        cancel: &CancellationToken,
    ) -> AppResult<Vec<NewFile>> {
        let mut ready = Vec::with_capacity(results.len());
        for (file, target) in results {
            stop_if_cancelled(cancel)?;
            let mut source = match file.starts_with(&self.path) {
                true => self.open_staged(file)?,
                false => File::open(file)?,
            };
            let copy = |new: &mut File| io::copy(&mut source, new).map(drop);
            ready.push(NewFile::beside(target, copy)?);
        }
        #[cfg(test)]
        if let Some(notice) = &self.before_last_look {
            notice();
        }
        stop_if_cancelled(cancel)?;
        Ok(ready)
    }

    /// Ends the run: removes the subfolder and gives the cleanup result.
    /// `Err` means that the subfolder stays for now; it is then logged,
    /// noted for the next starts and shown to the user as the note.
    pub fn finish(mut self) -> AppResult<()> {
        self.end_run()
    }

    /// Ends the run and gives `outcome` back as it is: what the cleanup
    /// does never changes the outcome of the run.
    pub fn finish_with<T>(self, outcome: AppResult<T>) -> AppResult<T> {
        let _cleanup = self.finish();
        outcome
    }

    /// Ends the run and leaves the subfolder and its files. Returns its
    /// path. The start cleanup removes it when it is older than `MAX_AGE`.
    pub fn keep(mut self) -> PathBuf {
        self.pin = None;
        self.path.clone()
    }

    /// Removes the subfolder once. A later call does nothing.
    fn end_run(&mut self) -> AppResult<()> {
        if self.pin.take().is_none() {
            return Ok(());
        }
        let removed = self.remove();
        removed.map_err(|error| {
            let kept = std::slice::from_ref(&self.name);
            let left = keep_for_next_start(&self.work, kept, error);
            if let Some(notice) = &self.notice {
                notice();
            }
            left
        })
    }

    /// Removes the subfolder through a pin of the work folder, so a work
    /// folder that became a link is never followed. The pin of the
    /// subfolder is closed before: Windows refuses to remove a folder that
    /// a handle holds without delete sharing.
    fn remove(&self) -> io::Result<()> {
        let pin = pin_work_folder(&self.work)?;
        match std::fs::remove_dir_all(pin.path().join(&self.name)) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            other => other,
        }
    }
}

impl Drop for WorkFolder {
    /// The fallback of `finish`: a run that ends on another path (an early
    /// return, a panic) still removes its subfolder, or notes it.
    fn drop(&mut self) {
        let _cleanup = self.end_run();
    }
}

#[cfg(test)]
#[path = "work_dir_tests.rs"]
mod work_dir_tests;
