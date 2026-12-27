//! Oracles: the controller calls 36 to 40 of plan 177 A5 and the states of the
//! brief of part C. The certificates are in memory, and Windows signs with
//! them as with the ones of a user.
use super::*;
use crate::services::pades::tests::shelf::{KeyMood, Shelf};
use crate::services::signature_check::{signature_state, SignatureState};
use lopdf::xref::XrefType;
use lopdf::{dictionary, Document, Object};
use std::fs;
use std::os::windows::fs::OpenOptionsExt;
use std::path::PathBuf;
use tempfile::TempDir;
use windows::Win32::Foundation::{E_FAIL, NTE_USER_CANCELLED, SCARD_W_REMOVED_CARD};

#[path = "certificates_tests/forms_tests.rs"]
mod forms;

/// A folder of the user with one document, a work folder and a store.
struct Desk {
    files: TempDir,
    work: TempDir,
    shelf: Shelf,
}

impl Desk {
    fn with(document: &[u8]) -> Self {
        let desk = Self {
            files: tempfile::tempdir().unwrap(),
            work: tempfile::tempdir().unwrap(),
            shelf: Shelf::full(),
        };
        fs::write(desk.file("document.pdf"), document).unwrap();
        desk
    }

    fn file(&self, name: &str) -> PathBuf {
        self.files.path().join(name)
    }

    /// The document with the RSA certificate, as the window asks for it when
    /// nothing is pending.
    fn args(&self) -> SignCopyArgs {
        let document = text(self.file("document.pdf"));
        SignCopyArgs {
            input: document.clone(),
            source: document,
            target: text(self.file("signed.pdf")),
            keep: Vec::new(),
            certificate: self.shelf.hash("Test RSA"),
            out_of_date_is_fine: false,
            older_may_break: false,
            job_id: "test-job".into(),
        }
    }

    fn sign(&self, args: &SignCopyArgs) -> AppResult<()> {
        let certificates = &self.shelf.certificates;
        sign_copy(self.work.path(), args, certificates, None, &|| false)
    }

    /// The error of a signature that must change nothing on the disk.
    fn refused(&self, args: &SignCopyArgs) -> AppError {
        let before = [contents(&self.files), contents(&self.work)];
        let error = self.sign(args).expect_err("no signature");
        let after = [contents(&self.files), contents(&self.work)];
        assert!(before == after, "a file changed, or a new one is there");
        error
    }

    fn state(&self) -> Option<SignatureState> {
        signature_state(&self.file("signed.pdf")).unwrap()
    }
}

fn text(path: PathBuf) -> String {
    path.display().to_string()
}

/// Each file of the folder with its bytes.
fn contents(folder: &TempDir) -> Vec<(PathBuf, Vec<u8>)> {
    let paths = fs::read_dir(folder.path()).unwrap();
    let paths = paths.map(|entry| entry.unwrap().path());
    let mut files: Vec<_> = paths
        .map(|path| (path.clone(), fs::read(path).unwrap()))
        .collect();
    files.sort();
    files
}

fn page() -> Vec<u8> {
    let mut doc = Document::with_version("1.7");
    doc.reference_table.cross_reference_type = XrefType::CrossReferenceTable;
    let pages = doc.new_object_id();
    let page = doc.add_object(dictionary! {
        "Type" => "Page",
        "Parent" => pages,
        "MediaBox" => vec![0.into(), 0.into(), 200.into(), 200.into()],
    });
    let tree = dictionary! { "Type" => "Pages", "Kids" => vec![page.into()], "Count" => 1 };
    doc.set_object(pages, Object::Dictionary(tree));
    let catalog = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages });
    doc.trailer.set("Root", catalog);
    let mut bytes = Vec::new();
    doc.save_to(&mut bytes).unwrap();
    bytes
}

fn fixture(name: &str) -> Vec<u8> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    fs::read(folder.join(name)).unwrap()
}

#[test]
fn the_signed_copy_is_a_new_file_and_the_document_stays() {
    let desk = Desk::with(&page());

    desk.sign(&desk.args()).unwrap();

    assert!(fs::read(desk.file("document.pdf")).unwrap() == page());
    assert!(fs::read(desk.file("signed.pdf"))
        .unwrap()
        .starts_with(&page()));
    assert_eq!(desk.state(), Some(SignatureState::Unchanged));
    assert_eq!(contents(&desk.files).len(), 2);
    assert_eq!(contents(&desk.work).len(), 0);
}

/// Controller call 40. "No error" is the key `cancelled`, for which the
/// window shows no message.
#[test]
fn a_cancelled_key_leaves_no_file_and_no_error() {
    let desk = Desk::with(&page());
    for mood in [
        KeyMood::DoesNotOpen(NTE_USER_CANCELLED),
        KeyMood::Refuses(NTE_USER_CANCELLED),
    ] {
        desk.shelf.keys.mood.set(mood);

        let error = desk.refused(&desk.args());

        assert_eq!((error.key(), error.detail()), ("cancelled", None));
    }
}

/// The tab closed while Windows waited for the PIN, and the user gave it.
#[test]
fn a_tab_that_closes_during_the_signature_leaves_no_file() {
    let desk = Desk::with(&page());

    let result = sign_copy(
        desk.work.path(),
        &desk.args(),
        &desk.shelf.certificates,
        None,
        &|| true,
    );

    assert_eq!(result.unwrap_err().key(), "cancelled");
    assert_eq!(desk.shelf.keys.signed.get(), 1);
    assert_eq!(contents(&desk.files).len(), 1);
}

#[test]
fn a_key_that_fails_leaves_no_file_and_says_why() {
    let desk = Desk::with(&page());
    for (mood, key) in [
        (KeyMood::Refuses(E_FAIL), "sign_key_refused"),
        (KeyMood::DoesNotOpen(SCARD_W_REMOVED_CARD), "sign_key_away"),
        (KeyMood::SignsWrong, "sign_failed"),
    ] {
        desk.shelf.keys.mood.set(mood);

        assert_eq!(desk.refused(&desk.args()).key(), key, "{mood:?}");
    }
}

/// The user chose from the list, and the certificate was taken out of Windows
/// after that.
#[test]
fn a_certificate_that_is_gone_stops_the_signature() {
    let desk = Desk::with(&page());
    let mut args = desk.args();
    args.certificate = "00".repeat(32);

    assert_eq!(desk.refused(&args).key(), "sign_certificate_gone");
}

#[test]
fn a_certificate_that_cannot_sign_stops_the_signature() {
    let desk = Desk::with(&page());
    let mut args = desk.args();
    args.certificate = desk.shelf.hash("Test PSS");

    assert_eq!(desk.refused(&args).key(), "sign_certificate_unusable");
}

/// Controller call 36: it can sign after a clear notice, and not before.
#[test]
fn a_certificate_out_of_date_needs_the_yes_of_the_user() {
    let desk = Desk::with(&page());
    let mut args = desk.args();
    args.certificate = desk.shelf.hash("Test Old");

    assert_eq!(desk.refused(&args).key(), "sign_out_of_date");
    assert_eq!(desk.shelf.keys.opened.get(), 0);

    args.out_of_date_is_fine = true;
    desk.sign(&args).unwrap();
    assert_eq!(desk.state(), Some(SignatureState::Unchanged));
}

// --- the target ---

/// The open file, its saved file, its original and another open document,
/// each through another spelling of its path.
#[test]
fn the_target_is_never_a_file_that_is_open() {
    let desk = Desk::with(&page());
    let name = desk.files.path().file_name().unwrap();
    let round_about = desk.files.path().join("..").join(name);
    for file in ["saved.pdf", "original.pdf", "other.pdf"] {
        fs::write(desk.file(file), page()).unwrap();
    }
    let mut args = desk.args();
    args.source = text(desk.file("saved.pdf"));
    args.keep = vec![
        text(desk.file("original.pdf")),
        text(desk.file("other.pdf")),
    ];

    for target in ["DOCUMENT.pdf", "Saved.pdf", "ORIGINAL.PDF", "other.pdf"] {
        args.target = text(round_about.join(target));

        assert_eq!(desk.refused(&args).key(), "flat_target_open", "{target}");
    }
    assert_eq!(desk.shelf.keys.opened.get(), 0);
}

/// Part R has no exception for this part.
#[test]
fn the_target_is_never_a_signed_file() {
    let desk = Desk::with(&page());
    fs::write(desk.file("signed.pdf"), fixture("signed/pyhanko-rsa.pdf")).unwrap();

    let error = desk.refused(&desk.args());

    assert_eq!(error.detail().as_deref(), Some("signed_file_kept"));
    assert_eq!(desk.shelf.keys.opened.get(), 0);
}

#[test]
fn a_target_that_another_program_holds_stays_as_it_is() {
    let desk = Desk::with(&page());
    let target = desk.file("signed.pdf");
    fs::write(&target, b"the file of before").unwrap();
    let mut held = fs::OpenOptions::new();
    // Others may read it, and nobody may replace it.
    let held = held.read(true).share_mode(1).open(&target).unwrap();

    let error = desk.refused(&desk.args());

    drop(held);
    assert_eq!(error.detail().as_deref(), Some("file_locked"));
}

// --- the document ---

/// The work file has no password any more, so the source says it.
#[test]
fn a_copy_of_a_protected_document_is_not_signed() {
    let desk = Desk::with(&fixture("pdfs/password-permission.pdf"));
    fs::write(desk.work.path().join("copy.pdf"), page()).unwrap();
    let mut args = desk.args();
    args.input = text(desk.work.path().join("copy.pdf"));

    assert_eq!(desk.refused(&args).key(), "flat_protected");
    assert_eq!(desk.refused(&desk.args()).key(), "flat_protected");
}

/// A document with pending items: the bytes come from the work file, and the
/// caller deletes it.
#[test]
fn the_bytes_come_from_the_work_file() {
    let desk = Desk::with(&fixture("pdfs/scanned.pdf"));
    fs::write(desk.work.path().join("copy.pdf"), page()).unwrap();
    let mut args = desk.args();
    args.input = text(desk.work.path().join("copy.pdf"));

    desk.sign(&args).unwrap();

    assert!(fs::read(desk.file("signed.pdf"))
        .unwrap()
        .starts_with(&page()));
}

#[test]
fn a_document_that_cannot_take_a_signature_says_why() {
    let broken = {
        let mut signed = fixture("signed/pyhanko-rsa.pdf");
        signed[7] = b'6';
        signed
    };
    for (document, key) in [
        ([b"\n\n", &page()[..]].concat(), "sign_structure"),
        (b"%PDF-1.7 no document".to_vec(), "pdf_corrupted"),
        (broken, "sign_older_signature"),
    ] {
        let desk = Desk::with(&document);

        assert_eq!(desk.refused(&desk.args()).key(), key);
        assert_eq!(desk.shelf.keys.opened.get(), 0, "{key}");
    }
}

/// 12.8.2.2: the author of the file allows no change at all.
#[test]
fn a_certified_document_with_no_changes_allowed_is_refused() {
    let mut certified = fixture("signed/pyhanko-certified.pdf");
    let level = certified.windows(4).position(|part| part == b"/P 2");
    certified[level.expect("the level of the author") + 3] = b'1';
    let desk = Desk::with(&certified);

    assert_eq!(desk.refused(&desk.args()).key(), "sign_changes_forbidden");
    assert_eq!(desk.shelf.keys.opened.get(), 0);
}

/// Controller call 38: the pending edits broke the older signature.
#[test]
fn a_broken_older_signature_is_signed_after_the_yes() {
    let mut document = fixture("signed/pyhanko-rsa.pdf");
    document[7] = b'6';
    let desk = Desk::with(&document);
    let mut args = desk.args();
    args.older_may_break = true;

    desk.sign(&args).unwrap();

    // The older signature decides the answer for the file (call 25).
    assert_eq!(desk.state(), Some(SignatureState::Changed));
}

/// What Windows says about the key reaches the user.
#[test]
fn the_error_of_a_key_has_the_text_of_windows() {
    let desk = Desk::with(&page());
    desk.shelf.keys.mood.set(KeyMood::Refuses(E_FAIL));

    let detail = desk.refused(&desk.args()).detail().unwrap();

    assert!(detail.contains("0x80004005"), "{detail}");
}

/// The UI names a full disk like after each other save. What `write_replace`
/// leaves on a full disk is tested in `util::atomic_write`.
#[test]
fn a_full_disk_is_named_like_after_another_save() {
    let error = AppError::from(PadesError::Save(SaveError::DiskFull));

    assert_eq!(error.key(), "io_error");
    assert_eq!(error.detail().as_deref(), Some("disk_full"));
}
