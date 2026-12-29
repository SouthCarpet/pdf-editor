//! Two paths, one file? `C:\Docs\a.pdf`, `c:\docs\A.PDF`, a short name, a
//! drive letter of a share and a hard link can all name the same file, so the
//! text of a path does not answer it. Windows gives each file of a volume a
//! number.
use std::fs::{File, OpenOptions};
use std::io;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::Path;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::Storage::FileSystem::{
    GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION, FILE_SHARE_DELETE, FILE_SHARE_READ,
    FILE_SHARE_WRITE,
};

/// True when both paths name the same file. A path whose file is not there
/// is compared by its text, without case.
pub fn is_same_file(a: &Path, b: &Path) -> io::Result<bool> {
    match (identity(a)?, identity(b)?) {
        (Some(a), Some(b)) => Ok(a == b),
        (None, None) => Ok(lower(a) == lower(b)),
        _ => Ok(false),
    }
}

/// One text for each spelling of a path: slashes and capitals do not count.
pub(crate) fn lower(path: &Path) -> String {
    path.to_string_lossy().replace('/', "\\").to_lowercase()
}

/// The volume and the number of the file. `None` when there is no file.
fn identity(path: &Path) -> io::Result<Option<(u32, u64)>> {
    match open(path) {
        Ok(file) => identity_of(&file).map(Some),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

/// Opens only the facts of the file, so a file that another program holds
/// open gives an answer too.
fn open(path: &Path) -> io::Result<File> {
    OpenOptions::new()
        .access_mode(0)
        .share_mode((FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE).0)
        .open(path)
}

fn identity_of(file: &File) -> io::Result<(u32, u64)> {
    let mut facts = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: the handle is open for the call and `facts` is writable.
    unsafe { GetFileInformationByHandle(HANDLE(file.as_raw_handle()), &mut facts) }
        .map_err(io::Error::other)?;
    let number = (u64::from(facts.nFileIndexHigh) << 32) | u64::from(facts.nFileIndexLow);
    Ok((facts.dwVolumeSerialNumber, number))
}

#[cfg(test)]
mod tests {
    use super::*;

    // Oracle: plan 177 A5 part F, "the target is never the open file, also
    // through another spelling of the path".
    #[test]
    fn another_spelling_and_a_hard_link_are_the_same_file() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("Contract.pdf");
        std::fs::write(&file, b"x").unwrap();
        let link = folder.path().join("link.pdf");
        std::fs::hard_link(&file, &link).unwrap();
        let name = folder.path().file_name().unwrap();
        let round_about = folder.path().join("..").join(name).join("CONTRACT.PDF");
        assert!(is_same_file(&file, &round_about).unwrap());
        assert!(is_same_file(&file, &link).unwrap());
    }

    #[test]
    fn a_copy_is_another_file() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("a.pdf");
        let copy = folder.path().join("b.pdf");
        std::fs::write(&file, b"x").unwrap();
        std::fs::copy(&file, &copy).unwrap();
        assert!(!is_same_file(&file, &copy).unwrap());
        assert!(!is_same_file(&file, &folder.path().join("new.pdf")).unwrap());
    }

    #[test]
    fn a_missing_file_is_compared_by_its_path() {
        let folder = tempfile::tempdir().unwrap();
        let gone = folder.path().join("Gone.pdf");
        assert!(is_same_file(&gone, &folder.path().join("gone.PDF")).unwrap());
        assert!(!is_same_file(&gone, &folder.path().join("other.pdf")).unwrap());
    }
}
