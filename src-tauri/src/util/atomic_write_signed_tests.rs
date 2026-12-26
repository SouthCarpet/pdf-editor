//! Plan 177 A5, controller calls 10, 22, 23 and 26: no write replaces a file
//! whose signature must stay. The target is compared as a whole: its bytes,
//! its times and its attributes. The signed files come from
//! `tests/fixtures/signed`.
use super::*;
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};

const NEW: &[u8] = b"%PDF-1.7\nnew content\n";

fn signed() -> Vec<u8> {
    fixture("signed/pyhanko-rsa.pdf")
}

/// The signed file with one byte that is not the signed one any more.
fn broken() -> Vec<u8> {
    let mut bytes = signed();
    bytes[7] = b'6';
    bytes
}

fn fixture(name: &str) -> Vec<u8> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    std::fs::read(folder.join(name)).unwrap()
}

/// A folder with one file, `contract.pdf`.
struct Case {
    folder: tempfile::TempDir,
    target: PathBuf,
}

#[derive(Debug, PartialEq)]
struct Look {
    bytes: Vec<u8>,
    written: u64,
    created: u64,
    attributes: u32,
}

impl Case {
    fn with(bytes: &[u8]) -> Self {
        let folder = tempfile::tempdir().unwrap();
        let target = folder.path().join("contract.pdf");
        std::fs::write(&target, bytes).unwrap();
        Self { folder, target }
    }

    fn look(&self) -> Look {
        let data = std::fs::metadata(&self.target).unwrap();
        Look {
            bytes: std::fs::read(&self.target).unwrap(),
            written: data.last_write_time(),
            created: data.creation_time(),
            attributes: data.file_attributes(),
        }
    }

    /// `write` must give `error` and leave the folder as it was.
    fn refuses<T>(&self, error: SaveError, write: impl FnOnce(&Path) -> Result<T, SaveError>) {
        let before = self.look();
        assert_eq!(write(&self.target).err(), Some(error));
        assert_eq!(self.look(), before);
        let files = std::fs::read_dir(self.folder.path()).unwrap().count();
        assert_eq!(files, 1, "a temp file is there");
    }

    fn takes(&self, known: Option<FileStamp>) {
        replace_known(&self.target, known, |file| file.write_all(NEW)).unwrap();
        assert_eq!(std::fs::read(&self.target).unwrap(), NEW);
    }

    fn stamp(&self) -> Option<FileStamp> {
        Some(FileStamp::of(&self.target).unwrap())
    }
}

/// Every write of the app ends in one of these functions
/// (`atomic_write_class_tests.rs` keeps that list closed).
#[test]
fn no_writer_replaces_a_signed_file() {
    let case = Case::with(&signed());
    let source = tempfile::NamedTempFile::new().unwrap();
    let mut pdf = lopdf::Document::with_version("1.7");

    case.refuses(SaveError::Signed, |target| write_replace(target, NEW));
    case.refuses(SaveError::Signed, |target| {
        copy_replace(source.path(), target)
    });
    case.refuses(SaveError::Signed, |target| save_pdf(&mut pdf, target));
    case.refuses(SaveError::Signed, |target| {
        replace_with(target, |file| file.write_all(NEW))
    });
    // The tab that wrote the file gives its stamp.
    let known = case.stamp();
    case.refuses(SaveError::Signed, |target| {
        replace_known(target, known, |file| file.write_all(NEW))
    });
}

/// Each state of a signature that is not right: only the tab that saved the
/// file may write it again.
#[test]
fn a_broken_signature_yields_only_to_its_own_tab() {
    let unknown = fixture("signed/openssl-ed25519.pdf");
    let locked = fixture("signed/pyhanko-encrypted-password.pdf");
    for bytes in [broken(), unknown, locked] {
        let case = Case::with(&bytes);

        case.refuses(SaveError::Signed, |target| write_replace(target, NEW));
        case.takes(case.stamp());
    }
}

/// The target gets its signature while the tool writes, after the front end
/// asked and after the temp file was made.
#[test]
fn a_target_that_is_signed_during_the_write_stays() {
    let case = Case::with(b"no signature yet");

    let outcome = replace_with(&case.target, |file| {
        std::fs::write(&case.target, signed())?;
        file.write_all(NEW)
    });

    assert_eq!(outcome, Err(SaveError::Signed));
    assert_eq!(case.look().bytes, signed());
}

/// The same file under another name of its path.
#[test]
fn another_spelling_of_the_path_is_the_same_file() {
    let case = Case::with(&signed());
    let folder = case.folder.path();
    let long = PathBuf::from(format!(r"\\?\{}", case.target.display()));
    case.refuses(SaveError::Signed, |_| {
        write_replace(&folder.join("CONTRACT.PDF"), NEW)
    });
    case.refuses(SaveError::Signed, |_| write_replace(&long, NEW));

    let other = tempfile::tempdir().unwrap();
    let hard_link = other.path().join("linked.pdf");
    std::fs::hard_link(&case.target, &hard_link).unwrap();
    case.refuses(SaveError::Signed, |_| write_replace(&hard_link, NEW));
    let junction = other.path().join("junction");
    make_junction(&junction, folder);
    case.refuses(SaveError::Signed, |_| {
        write_replace(&junction.join("contract.pdf"), NEW)
    });
}

fn make_junction(link: &Path, target: &Path) {
    let made = std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .args([link, target])
        .output()
        .unwrap();
    assert!(made.status.success(), "{made:?}");
}

/// Another program holds the file. It lets others delete it, so the rename
/// alone would replace it.
#[test]
fn a_target_that_nobody_can_read_stays() {
    const SHARE_DELETE: u32 = 0x4;
    let case = Case::with(&signed());
    let before = case.look();
    let holder = OpenOptions::new()
        .read(true)
        .share_mode(SHARE_DELETE)
        .open(&case.target)
        .unwrap();

    let outcome = write_replace(&case.target, NEW);

    assert_eq!(outcome, Err(SaveError::Locked));
    drop(holder);
    assert_eq!(case.look(), before);
}

/// The false alarms: what the app saves today, it saves tomorrow.
#[test]
fn a_target_with_no_signature_is_replaced() {
    let field = fixture("pdfs/sample.pdf");
    let markdown = b"# /ByteRange\n`/ByteRange [0 1 2 3] /Contents <00>`\n".to_vec();
    let settings = br#"{ "start_language": "sk" }"#.to_vec();
    for bytes in [field, markdown, settings, Vec::new()] {
        Case::with(&bytes).takes(None);
    }
    let gone = Case::with(b"");
    std::fs::remove_file(&gone.target).unwrap();
    gone.takes(None);
}
