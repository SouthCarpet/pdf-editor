//! Plan 177 A3 P4, mechanism M13 and the rows "disk full while the base copy
//! is made" and "a failed delete". Every folder is a temp folder of the test.
//! Oracle: the P4 section of the plan and the brief of the part.
use super::*;
use std::io::Write;
use std::path::PathBuf;

struct Folders {
    root: tempfile::TempDir,
}

impl Folders {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        std::fs::create_dir(root.path().join("base-copies")).unwrap();
        Self { root }
    }

    fn dir(&self) -> PathBuf {
        self.root.path().join("base-copies")
    }

    fn document(&self, bytes: &[u8]) -> PathBuf {
        let path = self.root.path().join("contract.pdf");
        std::fs::write(&path, bytes).unwrap();
        path
    }

    fn entries(&self) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(self.dir())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }
}

const COPY_A: &str = "base-0f2c1f1e-1111-4a4a-8b8b-0123456789ab.pdf";
const COPY_B: &str = "base-0f2c1f1e-2222-4a4a-8b8b-0123456789ab.pdf";

#[test]
fn a_base_copy_holds_the_bytes_and_both_stamps() {
    let folders = Folders::new();
    let source = folders.document(b"saved bytes");

    let copy = make_base_copy_in(&folders.dir(), &source).unwrap();

    assert_eq!(std::fs::read(&copy.path).unwrap(), b"saved bytes");
    assert_eq!(copy.source_stamp, FileStamp::of(&source).unwrap());
    assert_eq!(copy.stamp, FileStamp::of(Path::new(&copy.path)).unwrap());
    assert_eq!(copy.stamp.size_bytes, 11);
    assert!(
        is_base_copy(&folders.entries()[0]),
        "{:?}",
        folders.entries()
    );
}

#[test]
fn only_the_names_of_this_module_are_base_copies() {
    assert!(is_base_copy(COPY_A));
    for other in [
        "base-.pdf",
        "base-contract.pdf",
        "contract.pdf",
        "BASE-0f2c1f1e-1111-4a4a-8b8b-0123456789ab.pdf",
        "base-0f2c1f1e-1111-4a4a-8b8b-0123456789ab.pdf.bak",
        "base-0f2c1f1e_1111-4a4a-8b8b-0123456789ab.pdf",
    ] {
        assert!(!is_base_copy(other), "{other}");
    }
}

#[test]
fn a_source_that_is_gone_makes_no_copy() {
    let folders = Folders::new();

    assert!(make_base_copy_in(&folders.dir(), &folders.root.path().join("gone.pdf")).is_err());
    assert_eq!(folders.entries(), Vec::<String>::new());
}

/// A source that fails after the first bytes with a Windows code.
struct FailsWith(i32, bool);

impl Read for FailsWith {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if std::mem::replace(&mut self.1, true) {
            return Err(io::Error::from_raw_os_error(self.0));
        }
        buf[..4].copy_from_slice(b"half");
        Ok(4)
    }
}

/// ERROR_DISK_FULL (112): the cause reaches the UI and no half copy stays.
#[test]
fn base_copy_with_a_full_disk_leaves_no_file() {
    let folders = Folders::new();
    let pin = pin_app_folder(&folders.dir()).unwrap();

    let outcome = write_new_copy(&pin, COPY_A, &mut FailsWith(112, false));

    assert_eq!(outcome, Err(SaveError::DiskFull));
    assert_eq!(folders.entries(), Vec::<String>::new());
}

#[test]
fn a_base_copy_is_deleted_by_its_path() {
    let folders = Folders::new();
    let copy = make_base_copy_in(&folders.dir(), &folders.document(b"x")).unwrap();

    delete_base_copy_in(&folders.dir(), &copy.path).unwrap();
    assert_eq!(folders.entries(), Vec::<String>::new());

    delete_base_copy_in(&folders.dir(), &copy.path).expect("a second delete is no error");
}

/// The webview gives the path, so a path outside the folder is refused.
#[test]
fn delete_refuses_every_path_that_is_no_base_copy() {
    let folders = Folders::new();
    let document = folders.document(b"user file");
    let inside = folders.dir().join("notes.pdf");
    std::fs::write(&inside, b"unknown").unwrap();
    let outside = folders.root.path().join(COPY_A);
    std::fs::write(&outside, b"same name, other folder").unwrap();
    let dotted = format!(r"{}\..\{COPY_A}", folders.dir().display());

    for path in [
        document.to_string_lossy().into_owned(),
        inside.to_string_lossy().into_owned(),
        outside.to_string_lossy().into_owned(),
        dotted,
        COPY_A.to_string(),
    ] {
        let outcome = delete_base_copy_in(&folders.dir(), &path);
        assert!(
            matches!(outcome, Err(AppError::InvalidArgument { .. })),
            "{path}: {outcome:?}"
        );
    }
    assert!(document.exists() && inside.exists() && outside.exists());
}

/// M13, both sides: a copy that no record names goes, and a copy that a
/// record names stays, whatever its age (no age is read at all).
#[test]
fn the_start_deletes_only_the_copies_that_no_record_names() {
    let folders = Folders::new();
    for name in [COPY_A, COPY_B, "notes.pdf"] {
        std::fs::write(folders.dir().join(name), b"copy").unwrap();
    }
    let record = serde_json::json!({
        "v": 1,
        "basePath": folders.dir().join(COPY_A).to_string_lossy(),
    });
    let names = list_base_copies_in(&folders.dir()).unwrap();
    assert_eq!(names, [COPY_A, COPY_B]);

    let kept = delete_unnamed_in(&folders.dir(), &names, &[record.to_string()]).unwrap();

    assert_eq!(kept, 0);
    assert_eq!(folders.entries(), [COPY_A, "notes.pdf"]);
}

/// A program holds the copy open: the start says so, and the next start
/// deletes it.
#[test]
fn a_copy_that_windows_keeps_goes_at_the_next_start() {
    use std::os::windows::fs::OpenOptionsExt;
    let folders = Folders::new();
    std::fs::write(folders.dir().join(COPY_B), b"copy").unwrap();
    let holder = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(folders.dir().join(COPY_B))
        .unwrap();
    let names = list_base_copies_in(&folders.dir()).unwrap();

    assert_eq!(delete_unnamed_in(&folders.dir(), &names, &[]).unwrap(), 1);
    drop(holder);
    assert_eq!(delete_unnamed_in(&folders.dir(), &names, &[]).unwrap(), 0);

    assert_eq!(folders.entries(), Vec::<String>::new());
}

/// The source is written again while the copy runs: the copy could hold the
/// first half of one version and the second half of another.
#[test]
fn a_source_that_changes_during_the_copy_makes_no_copy() {
    let folders = Folders::new();
    let source = folders.document(b"version one");
    let mut input = File::open(&source).unwrap();
    let before = FileStamp::of_open(&input).unwrap();
    std::fs::OpenOptions::new()
        .append(true)
        .open(&source)
        .unwrap()
        .write_all(b", longer")
        .unwrap();

    let outcome = copy_unchanged(&folders.dir(), &mut input, before);

    assert!(
        matches!(&outcome, Err(AppError::IoError { detail }) if detail == "target_changed"),
        "{outcome:?}"
    );
    assert_eq!(folders.entries(), Vec::<String>::new());
}

/// A junction in place of the folder is refused; nothing goes through it.
#[test]
fn a_linked_folder_is_refused() {
    let root = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    std::fs::write(outside.path().join(COPY_A), b"not ours").unwrap();
    let link = root.path().join("base-copies");
    let made = std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(&link)
        .arg(outside.path())
        .output()
        .unwrap();
    assert!(made.status.success());
    let source = root.path().join("contract.pdf");
    std::fs::write(&source, b"private").unwrap();

    assert!(make_base_copy_in(&link, &source).is_err());
    assert!(list_base_copies_in(&link).is_err());
    assert!(delete_unnamed_in(&link, &[COPY_A.to_string()], &[]).is_err());

    assert_eq!(std::fs::read_dir(outside.path()).unwrap().count(), 1);
}
