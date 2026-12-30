//! The one path for every write that puts a PDF at a user path (plan 177
//! A1, spec 6.8 "Safe save"). The bytes go to a temp file in the target
//! folder, the temp file goes to disk (`sync_all`), and a rename puts it in
//! place. On Windows the rename replaces the old file in one step, so the
//! target is always the old file or the new one, never half of one.
//!
//! The temp file is `.<target file name>.<8 hex>.tmp`. Every error path
//! deletes it, so a failed save leaves the target folder as it was.
//!
//! A target that holds a digital signature stays as it is, for every writer
//! (plan 177 A5, controller calls 22 and 23). The rule is
//! `signature_check::is_kept`.
//!
//! `util/atomic_write_class_tests.rs` checks that no other code writes a
//! PDF with lopdf's `save` or copies a file to a user path.

use crate::error::AppError;
use crate::services::signature_check;
use crate::util::file_stamp::FileStamp;
use std::fs::{File, OpenOptions};
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};

/// Why a save failed. `Display` gives the detail key that the front end
/// shows as `io_error` (see `From<SaveError> for AppError`).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SaveError {
    /// Another program holds the target open (sharing or lock violation).
    #[error("file_locked")]
    Locked,
    #[error("disk_full")]
    DiskFull,
    #[error("access_denied")]
    Denied,
    /// The target is not the file that the caller knows (`replace_known`).
    #[error("target_changed")]
    Changed,
    /// The target holds a digital signature that a save must not break.
    #[error("signed_file_kept")]
    Signed,
    #[error("{0}")]
    Other(String),
}

impl SaveError {
    /// The cause that the UI names (`file_locked`, `disk_full`,
    /// `access_denied`) when `error` has one. A read gets the same causes as
    /// a write, because Windows gives the same codes for both.
    pub fn named_cause(error: &io::Error) -> Option<Self> {
        if let Some(known) = error.raw_os_error().and_then(windows_code_error) {
            return Some(known);
        }
        match error.kind() {
            io::ErrorKind::StorageFull => Some(SaveError::DiskFull),
            io::ErrorKind::PermissionDenied => Some(SaveError::Denied),
            _ => None,
        }
    }
}

impl From<io::Error> for SaveError {
    fn from(error: io::Error) -> Self {
        Self::named_cause(&error).unwrap_or_else(|| SaveError::Other(error.to_string()))
    }
}

/// The Win32 codes of the plan. Other systems use other numbers for these
/// codes, so there the `ErrorKind` match decides.
#[cfg(windows)]
fn windows_code_error(code: i32) -> Option<SaveError> {
    const ERROR_ACCESS_DENIED: i32 = 5;
    const ERROR_SHARING_VIOLATION: i32 = 32;
    const ERROR_LOCK_VIOLATION: i32 = 33;
    const ERROR_HANDLE_DISK_FULL: i32 = 39;
    const ERROR_DISK_FULL: i32 = 112;
    match code {
        ERROR_SHARING_VIOLATION | ERROR_LOCK_VIOLATION => Some(SaveError::Locked),
        ERROR_DISK_FULL | ERROR_HANDLE_DISK_FULL => Some(SaveError::DiskFull),
        ERROR_ACCESS_DENIED => Some(SaveError::Denied),
        _ => None,
    }
}

#[cfg(not(windows))]
fn windows_code_error(_code: i32) -> Option<SaveError> {
    None
}

impl From<SaveError> for AppError {
    fn from(error: SaveError) -> Self {
        AppError::IoError {
            detail: error.to_string(),
        }
    }
}

/// Replaces (or creates) `target` with `bytes`.
pub fn write_replace(target: &Path, bytes: &[u8]) -> Result<(), SaveError> {
    replace_with(target, |file| file.write_all(bytes))
}

/// Replaces (or creates) `target` with a copy of `source`. `source` may be
/// `target` itself: the copy is complete before the rename.
pub fn copy_replace(source: &Path, target: &Path) -> Result<(), SaveError> {
    replace_with(target, |file| {
        let mut input = File::open(source)?;
        io::copy(&mut input, file).map(|_| ())
    })
}

/// Writes `doc` to `target` through the temp file and the rename. The file
/// says how many numbers it has (`/Size`), and lopdf takes that from `max_id`,
/// which stays high when a clean-up takes the last objects out.
pub fn save_pdf(doc: &mut lopdf::Document, target: &Path) -> Result<(), SaveError> {
    doc.max_id = doc
        .objects
        .keys()
        .map(|(number, _)| *number)
        .max()
        .unwrap_or(0);
    replace_with(target, |file| {
        let mut writer = BufWriter::new(file);
        doc.save_to(&mut writer)?;
        writer.flush()
    })
}

/// The core of the functions above: `write` fills the temp file, then the
/// temp file goes to disk and takes the place of `target`.
pub(crate) fn replace_with(
    target: &Path,
    write: impl FnOnce(&mut File) -> io::Result<()>,
) -> Result<(), SaveError> {
    replace_known(target, None, write).map(|_| ())
}

/// `replace_with` for a target that the app saved before (plan 177 A3 P4).
/// `known` is the stamp of that save: when the target has another stamp or
/// is gone, another program changed it, and the save stops with `Changed`.
/// The check runs after the temp file is complete, right before the rename.
/// `None` says that the caller does not know the target.
///
/// Gives the stamp of the new file, read from the temp file before the
/// rename, so it is never the stamp of a later change. `None` when Windows
/// does not give it: the save is done all the same.
pub(crate) fn replace_known(
    target: &Path,
    known: Option<FileStamp>,
    write: impl FnOnce(&mut File) -> io::Result<()>,
) -> Result<Option<FileStamp>, SaveError> {
    let mut staged = StagedFile::create(target)?;
    write(staged.file())?;
    staged.commit(target, known)
}

/// A result of a job that is complete beside its target. Dropping it before
/// `place` deletes it, so a job that ends early leaves nothing.
pub(crate) struct NewFile(StagedFile);

impl NewFile {
    /// Writes a temp file into the folder of `target`.
    pub(crate) fn beside(
        target: &Path,
        write: impl FnOnce(&mut File) -> io::Result<()>,
    ) -> Result<Self, SaveError> {
        let mut staged = StagedFile::create(target)?;
        write(staged.file())?;
        staged.file().sync_all()?;
        Ok(Self(staged))
    }

    /// Takes the place of `target`, a path in the same folder.
    pub(crate) fn place(self, target: &Path) -> Result<(), SaveError> {
        self.0.commit(target, None).map(|_| ())
    }
}

/// The temp file of one save. Dropping it before `commit` deletes it.
struct StagedFile {
    path: PathBuf,
    file: Option<File>,
}

impl StagedFile {
    const ATTEMPTS: usize = 8;

    fn create(target: &Path) -> Result<Self, SaveError> {
        let name = target
            .file_name()
            .ok_or_else(|| SaveError::Other(format!("{} has no file name", target.display())))?;
        let folder = target
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        let mut last_error = None;
        for _ in 0..Self::ATTEMPTS {
            let path = folder.join(format!(".{}.{}.tmp", name.to_string_lossy(), random_hex8()));
            match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(file) => {
                    return Ok(Self {
                        path,
                        file: Some(file),
                    })
                }
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                    last_error = Some(error)
                }
                Err(error) => return Err(error.into()),
            }
        }
        Err(last_error.map_or_else(
            || SaveError::Other("no temp file name".into()),
            SaveError::from,
        ))
    }

    fn file(&mut self) -> &mut File {
        self.file
            .as_mut()
            .expect("the temp file is open until commit")
    }

    fn commit(
        mut self,
        target: &Path,
        known: Option<FileStamp>,
    ) -> Result<Option<FileStamp>, SaveError> {
        let file = self
            .file
            .take()
            .expect("the temp file is open until commit");
        file.sync_all()?;
        drop(file);
        let stamp = FileStamp::of(&self.path).ok();
        if known.is_some() && FileStamp::of(target).ok() != known {
            return Err(SaveError::Changed);
        }
        // The last look at the target: it can change while the temp file is
        // written. `known` says that it is still the last save of this tab.
        if signature_check::is_kept(target, known.is_some())? {
            return Err(SaveError::Signed);
        }
        std::fs::rename(&self.path, target).map_err(|error| rename_error(error, target))?;
        self.path = PathBuf::new();
        Ok(stamp)
    }
}

/// Windows refuses to replace a file that another program holds open with
/// `ERROR_ACCESS_DENIED`, not with a sharing violation (seen in
/// `safe_save_keeps_original_when_rename_fails`). A real access problem and
/// an open file give the same code, so a probe tells them apart.
pub(crate) fn rename_error(error: io::Error, target: &Path) -> SaveError {
    let classified = SaveError::from(error);
    if classified == SaveError::Denied && target_in_use(target) {
        return SaveError::Locked;
    }
    classified
}

/// True when another program holds `target` open without delete sharing:
/// opening it for delete then fails with a sharing violation.
#[cfg(windows)]
fn target_in_use(target: &Path) -> bool {
    use std::os::windows::fs::OpenOptionsExt;
    const DELETE: u32 = 0x0001_0000;
    const SHARE_READ_WRITE_DELETE: u32 = 0x1 | 0x2 | 0x4;
    let probe = OpenOptions::new()
        .access_mode(DELETE)
        .share_mode(SHARE_READ_WRITE_DELETE)
        .open(target);
    matches!(probe.map_err(SaveError::from), Err(SaveError::Locked))
}

#[cfg(not(windows))]
fn target_in_use(_target: &Path) -> bool {
    false
}

impl Drop for StagedFile {
    fn drop(&mut self) {
        drop(self.file.take());
        if !self.path.as_os_str().is_empty() {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

/// 32 bits from the standard library's per-process random keys. The name
/// only has to differ from other temp files; `create_new` refuses a clash.
fn random_hex8() -> String {
    use std::hash::BuildHasher;
    let value = std::collections::hash_map::RandomState::new().hash_one(std::process::id());
    format!("{:08x}", value as u32)
}

#[cfg(test)]
#[path = "atomic_write_signed_tests.rs"]
mod signed_tests;

#[cfg(test)]
mod tests {
    use super::*;

    fn folder_entries(folder: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(folder)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn write_replace_writes_bytes() {
        let folder = tempfile::tempdir().unwrap();
        let target = folder.path().join("report.pdf");
        std::fs::write(&target, b"old bytes").unwrap();

        write_replace(&target, b"new bytes").unwrap();

        assert_eq!(std::fs::read(&target).unwrap(), b"new bytes");
        assert_eq!(folder_entries(folder.path()), vec!["report.pdf"]);
    }

    #[test]
    fn write_replace_creates_a_missing_target() {
        let folder = tempfile::tempdir().unwrap();
        let target = folder.path().join("new.pdf");

        write_replace(&target, b"first bytes").unwrap();

        assert_eq!(std::fs::read(&target).unwrap(), b"first bytes");
        assert_eq!(folder_entries(folder.path()), vec!["new.pdf"]);
    }

    /// Review focus 1: another program holds the target open with no
    /// sharing (as Acrobat does). The rename cannot replace it.
    #[cfg(windows)]
    #[test]
    fn safe_save_keeps_original_when_rename_fails() {
        use std::os::windows::fs::OpenOptionsExt;
        let folder = tempfile::tempdir().unwrap();
        let target = folder.path().join("open.pdf");
        std::fs::write(&target, b"original bytes").unwrap();
        let holder = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&target)
            .unwrap();

        let outcome = write_replace(&target, b"new bytes");
        drop(holder);

        assert_eq!(outcome, Err(SaveError::Locked));
        assert_eq!(std::fs::read(&target).unwrap(), b"original bytes");
        assert_eq!(folder_entries(folder.path()), vec!["open.pdf"]);
    }

    /// The rename of a read-only target is refused with the same code as an
    /// open one; nobody holds this file, so it stays `Denied`.
    #[cfg(windows)]
    #[test]
    fn read_only_target_reports_denied() {
        let folder = tempfile::tempdir().unwrap();
        let target = folder.path().join("read-only.pdf");
        std::fs::write(&target, b"original bytes").unwrap();
        let writable = std::fs::metadata(&target).unwrap().permissions();
        let mut read_only = writable.clone();
        read_only.set_readonly(true);
        std::fs::set_permissions(&target, read_only).unwrap();

        let outcome = write_replace(&target, b"new bytes");
        std::fs::set_permissions(&target, writable).unwrap();

        assert_eq!(outcome, Err(SaveError::Denied));
        assert_eq!(std::fs::read(&target).unwrap(), b"original bytes");
        assert_eq!(folder_entries(folder.path()), vec!["read-only.pdf"]);
    }

    /// Plan 177 A3 P4, M12, the false alarm: the file is as the app saved it.
    #[test]
    fn replace_known_writes_over_the_file_that_the_app_saved() {
        let folder = tempfile::tempdir().unwrap();
        let target = folder.path().join("report.pdf");
        let saved = replace_known(&target, None, |file| file.write_all(b"first")).unwrap();
        assert_eq!(saved, Some(FileStamp::of(&target).unwrap()));

        let again = replace_known(&target, saved, |file| file.write_all(b"second")).unwrap();

        assert_eq!(std::fs::read(&target).unwrap(), b"second");
        assert_eq!(again, Some(FileStamp::of(&target).unwrap()));
        assert_eq!(folder_entries(folder.path()), vec!["report.pdf"]);
    }

    /// M12, the missed case: another program writes the file while the temp
    /// file is made, so a check before the save would not see it.
    #[test]
    fn replace_known_keeps_a_file_that_another_program_changed() {
        let folder = tempfile::tempdir().unwrap();
        let target = folder.path().join("report.pdf");
        let saved = replace_known(&target, None, |file| file.write_all(b"first")).unwrap();

        let outcome = replace_known(&target, saved, |file| {
            std::fs::write(&target, b"their version")?;
            file.write_all(b"second")
        });

        assert_eq!(outcome, Err(SaveError::Changed));
        assert_eq!(std::fs::read(&target).unwrap(), b"their version");
        assert_eq!(folder_entries(folder.path()), vec!["report.pdf"]);
    }

    /// The app never makes a file again at a path that is gone.
    #[test]
    fn replace_known_does_not_make_a_file_that_is_gone() {
        let folder = tempfile::tempdir().unwrap();
        let target = folder.path().join("report.pdf");
        let saved = replace_known(&target, None, |file| file.write_all(b"first")).unwrap();
        std::fs::remove_file(&target).unwrap();

        let outcome = replace_known(&target, saved, |file| file.write_all(b"second"));

        assert_eq!(outcome, Err(SaveError::Changed));
        assert_eq!(folder_entries(folder.path()), Vec::<String>::new());
    }

    /// Review focus 2: the disk fills up while the temp file is written.
    /// The writer fails with the Windows code ERROR_DISK_FULL (112).
    #[test]
    fn failed_temp_write_leaves_no_temp_file() {
        let folder = tempfile::tempdir().unwrap();
        let target = folder.path().join("report.pdf");
        std::fs::write(&target, b"original bytes").unwrap();

        let outcome = replace_with(&target, |file| {
            std::io::Write::write_all(file, b"half a PD")?;
            Err(std::io::Error::from_raw_os_error(112))
        });

        assert_eq!(outcome, Err(SaveError::DiskFull));
        assert_eq!(std::fs::read(&target).unwrap(), b"original bytes");
        assert_eq!(folder_entries(folder.path()), vec!["report.pdf"]);
    }

    #[test]
    fn temp_file_is_hidden_next_to_the_target() {
        let folder = tempfile::tempdir().unwrap();
        let target = folder.path().join("report.pdf");
        let mut seen = Vec::new();

        replace_with(&target, |file| {
            seen = folder_entries(folder.path());
            std::io::Write::write_all(file, b"bytes")
        })
        .unwrap();

        assert_eq!(seen.len(), 1, "one temp file while writing: {seen:?}");
        let name = &seen[0];
        let hex = name
            .strip_prefix(".report.pdf.")
            .and_then(|rest| rest.strip_suffix(".tmp"))
            .unwrap_or_else(|| panic!("temp name {name} is not .report.pdf.<hex>.tmp"));
        assert_eq!(hex.len(), 8, "eight hex digits in {name}");
        assert!(
            hex.chars().all(|c| c.is_ascii_hexdigit()),
            "hex digits in {name}"
        );
    }

    #[test]
    fn copy_replace_writes_source_bytes() {
        let folder = tempfile::tempdir().unwrap();
        let source = folder.path().join("work.pdf");
        let target = folder.path().join("report.pdf");
        std::fs::write(&source, b"tool output").unwrap();
        std::fs::write(&target, b"old bytes").unwrap();

        copy_replace(&source, &target).unwrap();

        assert_eq!(std::fs::read(&target).unwrap(), b"tool output");
        assert_eq!(
            folder_entries(folder.path()),
            vec!["report.pdf", "work.pdf"]
        );
    }

    /// A copy that fails after the temp file exists (the source is gone)
    /// keeps the target as it was and leaves no temp file.
    #[test]
    fn copy_replace_is_atomic() {
        let folder = tempfile::tempdir().unwrap();
        let source = folder.path().join("missing.pdf");
        let target = folder.path().join("report.pdf");
        std::fs::write(&target, b"original bytes").unwrap();

        let outcome = copy_replace(&source, &target);

        assert!(
            matches!(outcome, Err(SaveError::Other(_))),
            "missing source gives Other: {outcome:?}"
        );
        assert_eq!(std::fs::read(&target).unwrap(), b"original bytes");
        assert_eq!(folder_entries(folder.path()), vec!["report.pdf"]);
    }

    #[test]
    fn save_pdf_writes_a_document_that_loads_again() {
        let folder = tempfile::tempdir().unwrap();
        let target = folder.path().join("one-page.pdf");
        let mut doc = one_page_document();

        save_pdf(&mut doc, &target).unwrap();

        let loaded = crate::services::pdf_guard::load_guarded(&target).unwrap();
        assert_eq!(loaded.get_pages().len(), 1);
        assert_eq!(folder_entries(folder.path()), vec!["one-page.pdf"]);
    }

    /// Input: a document that lost its last object. Oracle: ISO 32000-1, table
    /// 15: `/Size` is one more than the highest number in the file.
    #[test]
    fn save_pdf_counts_only_the_objects_that_are_there() {
        let folder = tempfile::tempdir().unwrap();
        let size_of = |name: &str, mut doc: lopdf::Document| {
            let target = folder.path().join(name);
            save_pdf(&mut doc, &target).unwrap();
            let saved = crate::services::pdf_guard::load_guarded(&target).unwrap();
            saved.trailer.get(b"Size").unwrap().as_i64().unwrap()
        };
        let mut doc = one_page_document();
        let last = doc.add_object(1);
        doc.objects.remove(&last);

        let never_had_it = size_of("a.pdf", one_page_document());
        assert_eq!(size_of("b.pdf", doc), never_had_it);
    }

    /// The Windows error codes of the plan map to the three detail keys.
    #[cfg(windows)]
    #[test]
    fn windows_codes_map_to_save_errors() {
        let cases = [
            (32, SaveError::Locked),    // ERROR_SHARING_VIOLATION
            (33, SaveError::Locked),    // ERROR_LOCK_VIOLATION
            (112, SaveError::DiskFull), // ERROR_DISK_FULL
            (39, SaveError::DiskFull),  // ERROR_HANDLE_DISK_FULL
            (5, SaveError::Denied),     // ERROR_ACCESS_DENIED
        ];
        for (code, expected) in cases {
            let error = std::io::Error::from_raw_os_error(code);
            assert_eq!(SaveError::from(error), expected, "os error {code}");
        }
    }

    #[test]
    fn other_io_error_keeps_its_text() {
        let error = std::io::Error::other("cable pulled");

        assert_eq!(
            SaveError::from(error),
            SaveError::Other("cable pulled".into())
        );
    }

    #[test]
    fn save_errors_become_io_error_with_detail_keys() {
        let cases = [
            (SaveError::Locked, "file_locked"),
            (SaveError::DiskFull, "disk_full"),
            (SaveError::Denied, "access_denied"),
            (SaveError::Other("cable pulled".into()), "cable pulled"),
        ];
        for (error, detail) in cases {
            match AppError::from(error) {
                AppError::IoError { detail: got } => assert_eq!(got, detail),
                other => panic!("expected IoError, got {other:?}"),
            }
        }
    }

    fn one_page_document() -> lopdf::Document {
        use lopdf::{dictionary, Object};
        let mut doc = lopdf::Document::with_version("1.7");
        let pages_id = doc.new_object_id();
        let page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
        });
        doc.objects.insert(
            pages_id,
            Object::Dictionary(dictionary! {
                "Type" => "Pages",
                "Kids" => vec![page_id.into()],
                "Count" => 1,
            }),
        );
        let catalog_id = doc.add_object(dictionary! {
            "Type" => "Catalog",
            "Pages" => pages_id,
        });
        doc.trailer.set("Root", catalog_id);
        doc
    }
}
