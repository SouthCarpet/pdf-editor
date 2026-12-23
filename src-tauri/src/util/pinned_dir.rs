//! Pinned folders: open, check on the handle, act through the same handle
//! (plan 119, fix round p3d). Used by the uninstall cleanup
//! (`util/uninstall_data.rs`), the update download
//! (`services/update_install.rs`) and the cleanup of old installers
//! (`services/update_cleanup.rs`); every Windows call of those lives here.
//!
//! A `PinnedDir` is an open folder handle (`CreateFileW` through
//! `std::fs::OpenOptions`, `FILE_FLAG_BACKUP_SEMANTICS |
//! FILE_FLAG_OPEN_REPARSE_POINT`, share mode read only, never
//! `FILE_SHARE_WRITE` or `FILE_SHARE_DELETE`, except the folder that
//! `create_dir` makes). While it is open, Windows refuses to rename that
//! folder, and NTFS also refuses to rename a folder above it (both
//! tested). Each check reads the handle, never the path again:
//! `GetFileInformationByHandleEx(FileAttributeTagInfo)` says folder or file
//! and reparse point or not, `GetFinalPathNameByHandleW` gives the real
//! path, which must equal the expected one. A reparse point (junction,
//! symbolic link, mount point, cloud placeholder) is never followed.
use std::ffi::{c_void, OsStr, OsString};
use std::fs::File;
use std::io;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};
use windows::Win32::Foundation::{ERROR_NO_MORE_FILES, HANDLE};
use windows::Win32::Storage::FileSystem::{
    FileAttributeTagInfo, FileDispositionInfo, FileDispositionInfoEx, FileFullDirectoryInfo,
    FileFullDirectoryRestartInfo, FileRenameInfo, FileStandardInfo, GetFileInformationByHandleEx,
    GetFinalPathNameByHandleW, SetFileInformationByHandle, DELETE, FILE_ATTRIBUTE_DIRECTORY,
    FILE_ATTRIBUTE_REPARSE_POINT, FILE_ATTRIBUTE_TAG_INFO, FILE_DISPOSITION_FLAG_DELETE,
    FILE_DISPOSITION_FLAG_IGNORE_READONLY_ATTRIBUTE, FILE_DISPOSITION_FLAG_POSIX_SEMANTICS,
    FILE_DISPOSITION_INFO, FILE_DISPOSITION_INFO_EX, FILE_DISPOSITION_INFO_EX_FLAGS,
    FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_FULL_DIR_INFO,
    FILE_GENERIC_READ, FILE_GENERIC_WRITE, FILE_INFO_BY_HANDLE_CLASS, FILE_LIST_DIRECTORY,
    FILE_NAME_NORMALIZED, FILE_READ_ATTRIBUTES, FILE_RENAME_INFO, FILE_SHARE_DELETE,
    FILE_SHARE_READ, FILE_SHARE_WRITE, FILE_STANDARD_INFO, SYNCHRONIZE,
};

/// Why a handle was not used.
#[derive(Debug)]
pub enum Refused {
    /// The entry is a reparse point.
    Link,
    /// A file where a folder was expected, or the reverse.
    WrongKind,
    /// The real path of the handle is not the expected path.
    Moved(PathBuf),
    Io(io::Error),
}

impl Refused {
    pub fn is_missing(&self) -> bool {
        matches!(self, Refused::Io(e) if e.kind() == io::ErrorKind::NotFound)
    }
}

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Refused::Link => f.write_str("is a link (reparse point)"),
            Refused::WrongKind => f.write_str("is not the expected kind (file or folder)"),
            Refused::Moved(real) => write!(f, "leads to {}", real.display()),
            Refused::Io(e) => e.fmt(f),
        }
    }
}

impl From<io::Error> for Refused {
    fn from(e: io::Error) -> Self {
        Refused::Io(e)
    }
}

impl From<Refused> for io::Error {
    fn from(refused: Refused) -> Self {
        match refused {
            Refused::Io(e) => e,
            other => io::Error::other(other.to_string()),
        }
    }
}

/// A Win32 error from the `windows` crate as an `io::Error` with its kind.
fn os_error(e: windows::core::Error) -> io::Error {
    let code = e.code().0 as u32;
    if code & 0xFFFF_0000 == 0x8007_0000 {
        io::Error::from_raw_os_error((code & 0xFFFF) as i32)
    } else {
        io::Error::other(e)
    }
}

fn handle(file: &File) -> HANDLE {
    HANDLE(file.as_raw_handle())
}

/// Folder access of a pin (`child` adds `DELETE`, so the owner can remove
/// the empty folder through the pin). The share mode of every pin leaves
/// out `FILE_SHARE_DELETE`, so no other opener can rename the folder.
const DIR_ACCESS: u32 = FILE_LIST_DIRECTORY.0 | FILE_READ_ATTRIBUTES.0 | SYNCHRONIZE.0;
const PIN_SHARE: u32 = FILE_SHARE_READ.0;
/// Share mode of the pin of a folder the app renames a file into (`create_dir`):
/// Windows opens that folder for writing itself during the rename, so the
/// pin must allow write sharing. See `create_dir`.
const RENAME_TARGET_SHARE: u32 = FILE_SHARE_READ.0 | FILE_SHARE_WRITE.0;

fn open_dir(path: &Path, access: u32, share: u32, flags: u32) -> io::Result<File> {
    std::fs::OpenOptions::new()
        .access_mode(access)
        .share_mode(share)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0 | flags)
        .open(path)
}

fn attributes(file: &File) -> io::Result<u32> {
    let mut info = FILE_ATTRIBUTE_TAG_INFO::default();
    // SAFETY: `info` is a writable FILE_ATTRIBUTE_TAG_INFO of the given size.
    unsafe {
        GetFileInformationByHandleEx(
            handle(file),
            FileAttributeTagInfo,
            (&mut info as *mut FILE_ATTRIBUTE_TAG_INFO).cast(),
            std::mem::size_of::<FILE_ATTRIBUTE_TAG_INFO>() as u32,
        )
    }
    .map_err(os_error)?;
    Ok(info.FileAttributes)
}

/// The real path of the handle, `\\?\C:\...`, long names.
fn final_path(file: &File) -> io::Result<PathBuf> {
    let mut buf = vec![0u16; 512];
    loop {
        // SAFETY: `buf` is a writable buffer; the call writes at most its length.
        let len = unsafe { GetFinalPathNameByHandleW(handle(file), &mut buf, FILE_NAME_NORMALIZED) }
            as usize;
        if len == 0 {
            return Err(io::Error::last_os_error());
        }
        if len < buf.len() {
            buf.truncate(len);
            return Ok(PathBuf::from(OsString::from_wide(&buf)));
        }
        buf.resize(len, 0);
    }
}

/// The number of names (hard links) of the handle's file.
fn hard_links(file: &File) -> io::Result<u32> {
    let mut info = FILE_STANDARD_INFO::default();
    // SAFETY: `info` is a writable FILE_STANDARD_INFO of the given size.
    unsafe {
        GetFileInformationByHandleEx(
            handle(file),
            FileStandardInfo,
            (&mut info as *mut FILE_STANDARD_INFO).cast(),
            std::mem::size_of::<FILE_STANDARD_INFO>() as u32,
        )
    }
    .map_err(os_error)?;
    Ok(info.NumberOfLinks)
}

/// 32 bits from the standard library's per-process random keys, for a temp
/// file name; `create_file` refuses a clash.
fn random_u32() -> u32 {
    use std::hash::BuildHasher;
    std::collections::hash_map::RandomState::new().hash_one(std::process::id()) as u32
}

/// NTFS compares names without case.
fn same_path(a: &Path, b: &Path) -> bool {
    a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase()
}

/// Checks the open handle: not a reparse point, a folder when `want_dir`
/// (a file otherwise), real path `expected`. Returns the real path.
fn check(file: &File, expected: &Path, want_dir: bool) -> Result<PathBuf, Refused> {
    let attrs = attributes(file)?;
    if attrs & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 {
        return Err(Refused::Link);
    }
    if (attrs & FILE_ATTRIBUTE_DIRECTORY.0 != 0) != want_dir {
        return Err(Refused::WrongKind);
    }
    let real = final_path(file)?;
    if !same_path(&real, expected) {
        return Err(Refused::Moved(real));
    }
    Ok(real)
}

/// Marks the handle's file or empty folder for deletion when the handle
/// closes. POSIX semantics take the name away at once; a read-only file
/// goes too. Older Windows and other file systems use the plain form, which
/// refuses a read-only file. A folder that is not empty is refused.
pub fn delete_on_close(file: &File) -> io::Result<()> {
    let flags = FILE_DISPOSITION_FLAG_DELETE.0
        | FILE_DISPOSITION_FLAG_POSIX_SEMANTICS.0
        | FILE_DISPOSITION_FLAG_IGNORE_READONLY_ATTRIBUTE.0;
    let ex = FILE_DISPOSITION_INFO_EX {
        Flags: FILE_DISPOSITION_INFO_EX_FLAGS(flags),
    };
    match set_info(file, FileDispositionInfoEx, &ex) {
        Err(e) if matches!(e.raw_os_error(), Some(1 | 50 | 87)) => set_info(
            file,
            FileDispositionInfo,
            &FILE_DISPOSITION_INFO { DeleteFile: true },
        ),
        other => other,
    }
}

fn set_info<T>(file: &File, class: FILE_INFO_BY_HANDLE_CLASS, info: &T) -> io::Result<()> {
    // SAFETY: `info` is a readable `T` of the given size, the type `class` names.
    unsafe {
        SetFileInformationByHandle(
            handle(file),
            class,
            (info as *const T).cast(),
            std::mem::size_of::<T>() as u32,
        )
    }
    .map_err(os_error)
}

/// One entry of a pinned folder as the folder handle lists it.
#[derive(Debug, Clone)]
pub struct Entry {
    pub name: OsString,
    pub is_dir: bool,
    pub is_link: bool,
    /// The last write time from the listing (plan 177 A1, the age of a
    /// work file), never read again through the path.
    pub modified: SystemTime,
}

/// A `FILETIME` (100 ns steps since 1601) as a `SystemTime`; a time before
/// 1970 gives the Unix epoch.
fn file_time(value: i64) -> SystemTime {
    const UNIX_EPOCH_AS_FILE_TIME: i64 = 116_444_736_000_000_000;
    let steps = value.saturating_sub(UNIX_EPOCH_AS_FILE_TIME).max(0) as u64;
    SystemTime::UNIX_EPOCH + Duration::from_nanos(steps.saturating_mul(100))
}

/// Appends the entries of one `FILE_FULL_DIR_INFO` chain, without `.`
/// and `..`.
fn parse_entries(buf: &[u64], out: &mut Vec<Entry>) {
    let start = buf.as_ptr().cast::<u8>();
    let mut offset = 0usize;
    loop {
        // SAFETY: the system wrote a chain of FILE_FULL_DIR_INFO records into
        // `buf`; `offset` follows its `NextEntryOffset` links.
        let (next, attrs, written, name) = unsafe {
            let info = start.add(offset).cast::<FILE_FULL_DIR_INFO>();
            let len = (*info).FileNameLength as usize / 2;
            let name_ptr = std::ptr::addr_of!((*info).FileName).cast::<u16>();
            let name = std::slice::from_raw_parts(name_ptr, len);
            (
                (*info).NextEntryOffset,
                (*info).FileAttributes,
                (*info).LastWriteTime,
                OsString::from_wide(name),
            )
        };
        if name != "." && name != ".." {
            out.push(Entry {
                name,
                is_dir: attrs & FILE_ATTRIBUTE_DIRECTORY.0 != 0,
                is_link: attrs & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0,
                modified: file_time(written),
            });
        }
        if next == 0 {
            return;
        }
        offset += next as usize;
    }
}

/// An open, checked folder handle. Dropping it closes the handle.
#[derive(Debug)]
pub struct PinnedDir {
    file: File,
    /// Real path from the handle (`\\?\C:\...`).
    path: PathBuf,
}

impl PinnedDir {
    /// Pins a base folder as Windows gives it (`%APPDATA%`, `%TEMP%`). A
    /// link at the base itself is followed: the pin holds its target.
    pub fn base(path: &Path) -> io::Result<Self> {
        Self::open_base(path, PIN_SHARE)
    }

    /// `base`, and other programs can still rename files into the folder
    /// while the pin is open (see `RENAME_TARGET_SHARE`). For a folder that
    /// the app does not own, such as `%TEMP%`.
    pub fn shared_base(path: &Path) -> io::Result<Self> {
        Self::open_base(path, RENAME_TARGET_SHARE)
    }

    fn open_base(path: &Path, share: u32) -> io::Result<Self> {
        let file = open_dir(path, DIR_ACCESS, share, 0)?;
        if attributes(&file)? & FILE_ATTRIBUTE_DIRECTORY.0 == 0 {
            return Err(io::Error::other(format!(
                "{} is not a folder",
                path.display()
            )));
        }
        let path = final_path(&file)?;
        Ok(Self { file, path })
    }

    /// The last write time of the folder, from the handle.
    pub fn modified(&self) -> io::Result<SystemTime> {
        self.file.metadata()?.modified()
    }

    /// The real path from the handle.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Pins the subfolder `name` with `DELETE` access, so `remove_if_empty`
    /// works. Refuses a reparse point, a file and a real path that is not
    /// `<this folder>\name`.
    pub fn child(&self, name: &OsStr) -> Result<PinnedDir, Refused> {
        self.open_child(name, DIR_ACCESS | DELETE.0, PIN_SHARE)
    }

    /// Pins the subfolder `name` for listing and deleting its entries, and
    /// allows read and write sharing (plan 177 A1, the app work folder): the
    /// tools create files in it and `atomic_write` renames temp files into
    /// it while the pin is open, and two pins of it can be open at once. Like
    /// `child`, it refuses a reparse point, a file and a real path that is
    /// not `<this folder>\name`; without delete sharing, nobody can rename
    /// or replace the folder while the pin is open.
    pub fn shared_child(&self, name: &OsStr) -> Result<PinnedDir, Refused> {
        self.open_child(name, DIR_ACCESS, RENAME_TARGET_SHARE)
    }

    fn open_child(&self, name: &OsStr, access: u32, share: u32) -> Result<PinnedDir, Refused> {
        let expected = self.path.join(name);
        let file = open_dir(&expected, access, share, FILE_FLAG_OPEN_REPARSE_POINT.0)?;
        let path = check(&file, &expected, true)?;
        Ok(PinnedDir { file, path })
    }

    /// Creates the new subfolder `name` and pins it without `DELETE`
    /// access: Windows refuses a rename into a folder that another handle
    /// holds with `DELETE` access, so `rename_into` needs this form. Fails
    /// with `AlreadyExists` when anything has the name.
    ///
    /// Known limit: this pin allows write sharing, because Windows refuses a
    /// rename into a folder that is not shared for writing. The folder is
    /// empty only until the first file is created in it, and NTFS sets no
    /// reparse point on a folder that holds a file.
    pub fn create_dir(&self, name: &OsStr) -> io::Result<PinnedDir> {
        std::fs::create_dir(self.path.join(name))?;
        Ok(self.open_child(name, DIR_ACCESS, RENAME_TARGET_SHARE)?)
    }

    /// Renames `file`, an open file, through its handle to `new_name` in
    /// this folder, without replacement: when anything has that name (file,
    /// link, folder), Windows refuses with `AlreadyExists`. `file` needs
    /// `DELETE` access. The new name is this folder's real path from its
    /// handle plus `new_name`; the pin keeps that path on this folder.
    /// (`SetFileInformationByHandle` reads a plain name relative to the
    /// current directory and refuses a root folder handle, both tested.)
    pub fn rename_into(&self, file: &File, new_name: &OsStr) -> io::Result<()> {
        self.rename(file, new_name, false)
    }

    /// `rename_into` in place of the file that has the name (an OCR language
    /// file). Windows refuses it while another program holds that file open.
    pub fn replace_into(&self, file: &File, new_name: &OsStr) -> io::Result<()> {
        self.rename(file, new_name, true)
    }

    /// `rename_into`, and with `replace` the rename takes the place of a
    /// file or a file link that has the name (the link itself, never its
    /// target). Windows refuses a folder there.
    fn rename(&self, file: &File, new_name: &OsStr, replace: bool) -> io::Result<()> {
        let name: Vec<u16> = self.path.join(new_name).as_os_str().encode_wide().collect();
        let bytes = std::mem::size_of::<FILE_RENAME_INFO>() + name.len() * 2;
        // Zeroed: there is no root folder.
        let mut buf = vec![0u64; bytes.div_ceil(8)];
        let info = buf.as_mut_ptr().cast::<FILE_RENAME_INFO>();
        // SAFETY: `buf` holds `bytes` bytes, 8-aligned, enough for the
        // header and the name; the name is copied behind `FileName`.
        unsafe {
            (*info).Anonymous.ReplaceIfExists = replace;
            (*info).FileNameLength = (name.len() * 2) as u32;
            let dst = std::ptr::addr_of_mut!((*info).FileName).cast::<u16>();
            std::ptr::copy_nonoverlapping(name.as_ptr(), dst, name.len());
            SetFileInformationByHandle(
                handle(file),
                FileRenameInfo,
                info.cast::<c_void>(),
                bytes as u32,
            )
        }
        .map_err(os_error)
    }

    /// The entries as the handle lists them
    /// (`GetFileInformationByHandleEx(FileFullDirectoryInfo)`).
    pub fn entries(&self) -> io::Result<Vec<Entry>> {
        let mut buf = vec![0u64; 8192];
        let mut class = FileFullDirectoryRestartInfo;
        let mut out = Vec::new();
        loop {
            // SAFETY: `buf` is writable and its size is given in bytes.
            let listed = unsafe {
                GetFileInformationByHandleEx(
                    handle(&self.file),
                    class,
                    buf.as_mut_ptr().cast(),
                    (buf.len() * 8) as u32,
                )
            };
            match listed.map_err(os_error) {
                Ok(()) => parse_entries(&buf, &mut out),
                Err(e) if e.raw_os_error() == Some(ERROR_NO_MORE_FILES.0 as i32) => return Ok(out),
                Err(e) => return Err(e),
            }
            class = FileFullDirectoryInfo;
        }
    }

    /// Deletes the file `name` through its own handle (`DELETE`,
    /// `FILE_FLAG_OPEN_REPARSE_POINT`). Refuses, and keeps, a reparse point
    /// and a folder; a link is never followed and never deleted.
    pub fn delete_file(&self, name: &OsStr) -> Result<(), Refused> {
        let share = FILE_SHARE_READ.0 | FILE_SHARE_WRITE.0 | FILE_SHARE_DELETE.0;
        let file = self.open_to_delete(name, share)?;
        Ok(delete_on_close(&file)?)
    }

    /// `delete_file`, only when the last write of the file is before
    /// `limit`; `Ok(false)` keeps a younger file. The time comes from the
    /// handle that deletes, and that handle shares no writing: a file that
    /// another program has open for writing is refused, and nobody can
    /// change the file between the check and the deletion.
    pub fn delete_file_older(&self, name: &OsStr, limit: SystemTime) -> Result<bool, Refused> {
        let file = self.open_to_delete(name, FILE_SHARE_READ.0)?;
        if file.metadata()?.modified()? >= limit {
            return Ok(false);
        }
        delete_on_close(&file)?;
        Ok(true)
    }

    fn open_to_delete(&self, name: &OsStr, share: u32) -> Result<File, Refused> {
        let expected = self.path.join(name);
        let file = std::fs::OpenOptions::new()
            .access_mode(DELETE.0 | FILE_READ_ATTRIBUTES.0 | SYNCHRONIZE.0)
            .share_mode(share)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0 | FILE_FLAG_OPEN_REPARSE_POINT.0)
            .open(&expected)?;
        check(&file, &expected, false)?;
        Ok(file)
    }

    /// Opens the file `relative` (a name, or a path below this folder) for
    /// reading through its own handle (`FILE_FLAG_OPEN_REPARSE_POINT`), so a
    /// link is never followed (plan 177 A1, fix round 2, finding 5).
    /// Refuses a reparse point, a folder, a real path that is not
    /// `<this folder>\relative` (a link on the way), and a file with a
    /// second hard link: its bytes can be those of a file outside this
    /// folder.
    pub fn open_file(&self, relative: &Path) -> Result<File, Refused> {
        let expected = self.path.join(relative);
        let file = std::fs::OpenOptions::new()
            .access_mode(FILE_GENERIC_READ.0)
            .share_mode(FILE_SHARE_READ.0 | FILE_SHARE_WRITE.0 | FILE_SHARE_DELETE.0)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0 | FILE_FLAG_OPEN_REPARSE_POINT.0)
            .open(&expected)?;
        check(&file, &expected, false)?;
        if hard_links(&file)? != 1 {
            return Err(Refused::Link);
        }
        Ok(file)
    }

    /// Replaces (or creates) the file `name` with `bytes`: a new temp file
    /// in this folder (`create_file`), to disk, then a rename over `name`
    /// through the temp file's handle. A link at `name` is replaced as a
    /// name and never followed.
    pub fn write_file(&self, name: &OsStr, bytes: &[u8]) -> io::Result<()> {
        use std::io::Write;
        let temp = format!(".{}.{:08x}.tmp", name.to_string_lossy(), random_u32());
        let mut file = self.create_file(temp.as_ref())?;
        let written = file
            .write_all(bytes)
            .and_then(|()| file.sync_all())
            .and_then(|()| self.rename(&file, name, true));
        if written.is_err() {
            let _ = delete_on_close(&file);
        }
        written
    }

    /// Creates the new file `name` (create-new, never follows a link) and
    /// returns it open for writing, renaming and deleting.
    pub fn create_file(&self, name: &OsStr) -> io::Result<File> {
        let expected = self.path.join(name);
        let file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .access_mode(FILE_GENERIC_WRITE.0 | DELETE.0 | FILE_READ_ATTRIBUTES.0)
            .share_mode(FILE_SHARE_READ.0)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0)
            .open(&expected)?;
        if let Err(refused) = check(&file, &expected, false) {
            let _ = delete_on_close(&file);
            return Err(refused.into());
        }
        Ok(file)
    }

    /// Removes the folder through the pin when it is empty. `Err` (and the
    /// pin stays) when it still holds anything.
    pub fn remove_if_empty(&self) -> io::Result<()> {
        delete_on_close(&self.file)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::TempDir;

    const GENERIC_WRITE: u32 = 0x4000_0000;
    const SHARING_VIOLATION: i32 = 32;

    /// What the round-3 verifier probe did: a second opener asks for write
    /// access to the folder (so it could set a reparse point in place).
    fn open_for_write(path: &Path) -> io::Result<File> {
        std::fs::OpenOptions::new()
            .access_mode(GENERIC_WRITE)
            .share_mode((FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE).0)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0 | FILE_FLAG_OPEN_REPARSE_POINT.0)
            .open(path)
    }

    fn assert_sharing_violation(path: &Path) {
        let error = open_for_write(path).unwrap_err();
        assert_eq!(error.raw_os_error(), Some(SHARING_VIOLATION), "{error}");
    }

    #[test]
    fn pinned_dir_refuses_a_write_open_of_a_base_and_a_child_pin() {
        let tmp = TempDir::new().unwrap();
        let base = PinnedDir::base(tmp.path()).unwrap();
        assert_sharing_violation(tmp.path());

        let created = base.create_dir("made".as_ref()).unwrap();
        assert!(
            open_for_write(created.path()).is_ok(),
            "known limit: the rename target allows write sharing"
        );

        std::fs::create_dir(tmp.path().join("old")).unwrap();
        let child = base.child("old".as_ref()).unwrap();
        assert_sharing_violation(child.path());

        drop((created, child, base));
        assert!(
            open_for_write(tmp.path()).is_ok(),
            "the pin ends with its handle"
        );
    }

    #[test]
    fn pinned_dir_still_creates_renames_and_deletes_children() {
        let tmp = TempDir::new().unwrap();
        let base = PinnedDir::base(tmp.path()).unwrap();
        let folder = base.create_dir("work".as_ref()).unwrap();

        let mut part = folder.create_file("a.part".as_ref()).unwrap();
        part.write_all(b"data").unwrap();
        folder.rename_into(&part, "a.bin".as_ref()).unwrap();
        drop(part);
        assert_eq!(std::fs::read(folder.path().join("a.bin")).unwrap(), b"data");

        folder.delete_file("a.bin".as_ref()).unwrap();
        assert!(folder.entries().unwrap().is_empty());
        drop(folder);
        base.child("work".as_ref())
            .unwrap()
            .remove_if_empty()
            .unwrap();
        assert!(!tmp.path().join("work").exists());
    }
}
