//! Oracles: ISO 32000-1, 12.8.1 (what `/ByteRange` covers), 12.7.4.5 (the
//! value of a signature field), table 219 (`/SigFlags`) and 12.8.4 (`/Perms`),
//! and the controller calls 22 to 26 of plan 177 A5. The signed files come
//! from pyHanko, OpenSSL (`tests/fixtures/signed/README.md`) and the signer of
//! the app.
use super::SignatureState::{AddedAfter, CannotCheck, Changed, Unchanged};
use super::*;
use crate::services::pades::tests::rsa;
use crate::services::pades::{sign_pades_bb, OlderSignatures, Signing};
use crate::services::pdf_guard::load_guarded_bytes;
use crate::services::pdf_guard::tail_tests::each_tail;
use lopdf::{dictionary, IncrementalDocument, StringFormat};
use sha2::{Digest, Sha256};
use std::path::PathBuf;

#[path = "signature_check_tests/fields_tests.rs"]
mod fields_tests;

const SIGNED: &str = "signed/pyhanko-rsa.pdf";

fn fixture(name: &str) -> Vec<u8> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    std::fs::read(folder.join(name)).unwrap()
}

struct Disk {
    folder: tempfile::TempDir,
}

impl Disk {
    fn new() -> Self {
        Self {
            folder: tempfile::tempdir().unwrap(),
        }
    }

    fn write(&self, bytes: &[u8]) -> PathBuf {
        let path = self.folder.path().join("document.pdf");
        std::fs::write(&path, bytes).unwrap();
        path
    }
}

fn state(bytes: &[u8]) -> Option<SignatureState> {
    signature_state(&Disk::new().write(bytes)).unwrap()
}

fn is_kept_bytes(bytes: &[u8], is_own_copy: bool) -> bool {
    is_kept(&Disk::new().write(bytes), is_own_copy).unwrap()
}

/// `bytes` with one more signature, made by the app.
fn sign(bytes: &[u8]) -> Vec<u8> {
    let disk = Disk::new();
    let output = disk.folder.path().join("signed.pdf");
    let signing = Signing {
        certificate: &rsa(),
        older: OlderSignatures::MayBeBroken,
        is_cancelled: &|| false,
    };
    sign_pades_bb(bytes.to_vec(), &output, &signing).unwrap();
    std::fs::read(output).unwrap()
}

/// `bytes` with a second revision behind them, as an editor appends it.
fn append(bytes: &[u8], change: impl FnOnce(&mut IncrementalDocument)) -> Vec<u8> {
    let before = load_guarded_bytes(bytes, Path::new("test.pdf")).unwrap();
    let mut both = IncrementalDocument::create_from(bytes.to_vec(), before);
    change(&mut both);
    let mut after = Vec::new();
    both.save_to(&mut after).unwrap();
    assert!(after.starts_with(bytes), "the edit is an append");
    after
}

fn append_note(bytes: &[u8]) -> Vec<u8> {
    append(bytes, |both| {
        let note = dictionary! { "Type" => "Annot", "Subtype" => "Text" };
        both.new_document.add_object(note);
    })
}

fn place_of(bytes: &[u8], text: &[u8]) -> usize {
    bytes
        .windows(text.len())
        .position(|window| window == text)
        .expect("the text is in the file")
}

/// `bytes` with `new` in the place of the first `old` of the same length.
fn replace(bytes: &[u8], old: &[u8], new: &[u8]) -> Vec<u8> {
    assert_eq!(old.len(), new.len());
    let at = place_of(bytes, old);
    let mut changed = bytes.to_vec();
    changed[at..at + old.len()].copy_from_slice(new);
    changed
}

/// The place of the first digit of the first `/Contents`, and of its `>`.
fn contents_at(bytes: &[u8]) -> (usize, usize) {
    let start = place_of(bytes, b"/Contents <") + b"/Contents <".len();
    (start, start + place_of(&bytes[start..], b">"))
}

/// `SIGNED` with other numbers in its `/ByteRange`. The file keeps its length.
fn with_range(numbers: &str) -> Vec<u8> {
    let signed = fixture(SIGNED);
    let start = place_of(&signed, b"/ByteRange") + b"/ByteRange".len();
    let end = start + place_of(&signed[start..], b"]") + 1;
    let width = end - start - 3;
    let range = format!(" [{numbers:<width$}]");
    assert_eq!(range.len(), end - start, "the numbers fit");
    let mut changed = signed;
    changed[start..end].copy_from_slice(range.as_bytes());
    changed
}

/// The start and the end of the gap in the only signature of `SIGNED`.
fn gap() -> (usize, usize) {
    let (start, end) = contents_at(&fixture(SIGNED));
    (start - 1, end + 1)
}

// Right signatures.

#[test]
fn a_signature_of_another_program_is_unchanged() {
    assert_eq!(state(&fixture(SIGNED)), Some(Unchanged), "RSA");
    let ecdsa = fixture("signed/pyhanko-ecdsa-cades.pdf");
    assert_eq!(state(&ecdsa), Some(Unchanged), "ECDSA");
    let sha512 = fixture("signed/openssl-sha512.pdf");
    assert_eq!(state(&sha512), Some(Unchanged), "OpenSSL, SHA-512");
    let ber = fixture("signed/openssl-indefinite-length.pdf");
    assert_eq!(state(&ber), Some(Unchanged), "a CMS with no length");
    let bare = fixture("signed/openssl-no-attributes.pdf");
    assert_eq!(state(&bare), Some(Unchanged), "no signed attributes");
    let pss = fixture("signed/pyhanko-pss.pdf");
    assert_eq!(state(&pss), Some(Unchanged), "RSA-PSS");
}

#[test]
fn a_certified_file_is_unchanged() {
    let certified = fixture("signed/pyhanko-certified.pdf");

    assert_eq!(state(&certified), Some(Unchanged));
}

#[test]
fn two_right_signatures_are_unchanged() {
    assert_eq!(state(&sign(&fixture(SIGNED))), Some(Unchanged));
}

#[test]
fn white_space_after_the_last_signature_is_unchanged() {
    let mut longer = fixture(SIGNED);
    longer.extend_from_slice(b"\r\n \t\x0C\0");

    assert_eq!(state(&longer), Some(Unchanged));
}

// Something was added.

/// Controller call 23: bytes behind a right signature do not break it.
/// A reader opens a file with a long part after its end. That part is not
/// signed, also when it is only white space.
#[test]
fn a_long_tail_after_the_last_signature_is_added() {
    for (name, tail) in each_tail(600) {
        let received = [&fixture(SIGNED)[..], &tail].concat();
        assert_eq!(state(&received), Some(AddedAfter), "{name}");
        assert!(is_kept_bytes(&received, true), "{name}");
        assert!(is_kept_bytes(&received, false), "{name}");
    }
}

/// Somebody signed, and a later save was cut.
#[test]
fn a_signed_file_with_a_cut_later_version_cannot_be_checked() {
    let signed = fixture(SIGNED);
    let both = append_note(&signed);
    for part in [30, 60, 90] {
        let cut = signed.len() + (both.len() - signed.len()) * part / 100;
        assert_eq!(state(&both[..cut]), Some(CannotCheck), "{part} %");
        assert!(is_kept_bytes(&both[..cut], false), "{part} %");
    }
}

#[test]
fn added_after_signing_is_not_changed() {
    let signed = fixture(SIGNED);

    assert_eq!(state(&append_note(&signed)), Some(AddedAfter), "an edit");
    let mut longer = signed;
    longer.extend_from_slice(b"% more\n");
    assert_eq!(state(&longer), Some(AddedAfter), "bytes after %%EOF");
}

#[test]
fn a_time_stamp_after_a_signature_is_added() {
    let stamped = fixture("signed/pyhanko-then-time-stamp.pdf");

    assert_eq!(state(&stamped), Some(AddedAfter));
}

/// A later revision can take the form away. The signature is still in the
/// file, and no reader shows it any more.
#[test]
fn a_signature_that_no_form_lists_cannot_be_checked() {
    let hidden = append(&fixture(SIGNED), |both| {
        let root = both.get_prev_documents().trailer.get(b"Root").unwrap();
        let root = root.as_reference().unwrap();
        let mut catalog = both.get_prev_documents().catalog().unwrap().clone();
        catalog.remove(b"AcroForm");
        both.new_document.set_object(root, catalog);
    });

    assert_eq!(state(&hidden), Some(CannotCheck));
    assert!(is_kept_bytes(&hidden, true), "a save would break it");
}

// Changed files.

#[test]
fn one_signed_byte_that_changed_is_changed() {
    let signed = fixture(SIGNED);
    let before = replace(&signed, b"%PDF-1.7", b"%PDF-1.6");
    let after = replace(&signed, b"/Size 10", b"/Size 11");

    assert_eq!(state(&before), Some(Changed), "before the gap");
    assert_eq!(state(&after), Some(Changed), "after the gap");
    let bare = fixture("signed/openssl-no-attributes.pdf");
    let bare = replace(&bare, b"%PDF-1.7", b"%PDF-1.6");
    assert_eq!(state(&bare), Some(Changed), "no signed attributes");
}

/// The digest in the CMS is the digest of the new bytes. The signature over
/// the signed attributes tells that somebody wrote it later.
#[test]
fn a_digest_that_was_replaced_too_is_changed() {
    for name in ["pyhanko-rsa", "pyhanko-ecdsa-cades", "pyhanko-pss"] {
        let signed = fixture(&format!("signed/{name}.pdf"));
        let (start, end) = contents_at(&signed);
        let digest = |file: &[u8]| {
            let digest = Sha256::new().chain_update(&file[..start - 1]);
            format!("{:X}", digest.chain_update(&file[end + 1..]).finalize())
        };
        let forged = replace(&signed, b"%PDF-1.7", b"%PDF-1.6");
        let forged = replace(
            &forged,
            digest(&signed).as_bytes(),
            digest(&forged).as_bytes(),
        );

        assert_eq!(state(&forged), Some(Changed), "{name}");
    }
}

#[test]
fn a_changed_file_with_a_new_signature_is_changed() {
    let broken = replace(&fixture(SIGNED), b"%PDF-1.7", b"%PDF-1.6");

    assert_eq!(state(&sign(&broken)), Some(Changed));
}

#[test]
fn a_file_that_lost_its_last_byte_is_changed() {
    let signed = fixture(SIGNED);

    assert_eq!(state(&signed[..signed.len() - 1]), Some(Changed));
}

/// The CMS is right for the parts that `/ByteRange` names. The parts are not
/// the whole file, so bytes can change with no trace.
#[test]
fn a_range_that_leaves_out_more_than_the_signature_is_changed() {
    let wide = fixture("signed/openssl-gap-too-wide.pdf");
    assert_eq!(state(&wide), Some(Changed), "the gap is too wide");
    let late = fixture("signed/openssl-starts-late.pdf");
    assert_eq!(state(&late), Some(Changed), "the first bytes");
    let three = fixture("signed/openssl-three-parts.pdf");
    assert_eq!(state(&three), Some(Changed), "a second gap");
}

#[test]
fn a_range_past_the_end_is_changed() {
    let (start, end) = gap();

    assert_eq!(
        state(&with_range(&format!("0 {start} {end} 999"))),
        Some(Changed)
    );
}

// What the app cannot check.

#[test]
fn a_damaged_range_cannot_be_checked() {
    let (start, end) = gap();
    let ranges = [
        ("two numbers", format!("0 {start}")),
        ("three numbers", format!("0 {start} {end}")),
        ("a negative number", format!("0 {start} {end} -9")),
        ("a number with a point", format!("0 {start} {end} 9.5")),
        ("an overlap", format!("0 {start} 10 90")),
        ("backwards", format!("{end} 90 0 {start}")),
    ];
    for (name, range) in ranges {
        assert_eq!(state(&with_range(&range)), Some(CannotCheck), "{name}");
    }
}

#[test]
fn a_damaged_cms_cannot_be_checked() {
    let signed = fixture(SIGNED);
    let (start, end) = contents_at(&signed);
    let mut first = signed.clone();
    first[start] = b'0';
    let mut filling = signed;
    filling[end - 1] = b'1';

    assert_eq!(state(&first), Some(CannotCheck), "the first byte");
    assert_eq!(state(&filling), Some(CannotCheck), "behind the CMS");
}

#[test]
fn contents_that_are_no_hexadecimal_string_cannot_be_checked() {
    let signed = fixture(SIGNED);
    let (start, end) = contents_at(&signed);
    let gone = replace(&signed, b"/Contents <", b"/Kontents <");
    let mut empty = signed.clone();
    empty[start..end].fill(b' ');
    let mut text = signed;
    text[start - 1] = b'(';
    text[end] = b')';

    assert_eq!(state(&gone), Some(CannotCheck), "missing");
    assert_eq!(state(&empty), Some(CannotCheck), "empty");
    assert_eq!(state(&text), Some(CannotCheck), "not hexadecimal");
}

#[test]
fn a_signature_with_no_range_cannot_be_checked() {
    let signed = replace(&fixture(SIGNED), b"/ByteRange", b"/ByteRenge");

    assert_eq!(state(&signed), Some(CannotCheck));
}

#[test]
fn a_format_that_the_app_does_not_know_cannot_be_checked() {
    let other = replace(&fixture(SIGNED), b"pkcs7.detached", b"pkcs7.sha1    ");
    assert_eq!(state(&other), Some(CannotCheck), "adbe.pkcs7.sha1");
    let ed25519 = fixture("signed/openssl-ed25519.pdf");
    assert_eq!(state(&ed25519), Some(CannotCheck), "Ed25519");
    let content = fixture("signed/openssl-with-content.pdf");
    assert_eq!(state(&content), Some(CannotCheck), "its own content");
    let stamp = fixture("signed/pyhanko-time-stamp-only.pdf");
    assert_eq!(state(&stamp), Some(CannotCheck), "a time stamp alone");
}

#[test]
fn an_encrypted_file_cannot_be_checked() {
    let open = fixture("signed/pyhanko-encrypted-open.pdf");
    assert_eq!(state(&open), Some(CannotCheck), "opens with no password");
    let locked = fixture("signed/pyhanko-encrypted-password.pdf");
    assert_eq!(state(&locked), Some(CannotCheck), "needs a password");
}

#[test]
fn a_signed_file_that_does_not_load_cannot_be_checked() {
    let signed = fixture(SIGNED);
    let damaged = replace(&signed, b"/Type /Catalog", b"/Type /Katalog");
    let damaged = &damaged[..damaged.len() - 200];

    assert_eq!(state(damaged), Some(CannotCheck));
}

#[test]
fn a_file_that_is_gone_is_an_error() {
    let gone = Disk::new().folder.path().join("gone.pdf");

    let error = signature_state(&gone).unwrap_err();

    assert_eq!(error.kind(), io::ErrorKind::NotFound);
}

// Files that lopdf writes: what counts as a signature.

/// A one-page PDF. `fill` adds objects and gives the entries of the catalog.
fn pdf_with(fill: impl FnOnce(&mut Document) -> Dictionary) -> Vec<u8> {
    let mut doc = Document::with_version("1.7");
    let pages_id = doc.new_object_id();
    let page_id = doc.add_object(dictionary! {
        "Type" => "Page",
        "Parent" => pages_id,
        "MediaBox" => vec![0.into(), 0.into(), 200.into(), 200.into()],
    });
    let pages = dictionary! { "Type" => "Pages", "Kids" => vec![page_id.into()], "Count" => 1 };
    doc.set_object(pages_id, pages);
    let mut catalog = fill(&mut doc);
    catalog.set("Type", "Catalog");
    catalog.set("Pages", pages_id);
    let catalog_id = doc.add_object(catalog);
    doc.trailer.set("Root", catalog_id);
    let mut bytes = Vec::new();
    doc.save_to(&mut bytes).unwrap();
    bytes
}

fn with_field(field: Dictionary, flags: i64) -> Vec<u8> {
    pdf_with(|doc| {
        let field_id = doc.add_object(field);
        dictionary! {
            "AcroForm" => dictionary! {
                "Fields" => vec![field_id.into()],
                "SigFlags" => flags,
            },
        }
    })
}

fn broken_signature() -> Dictionary {
    dictionary! {
        "Type" => "Sig",
        "Filter" => "Adobe.PPKLite",
        "ByteRange" => vec![0.into(), 10.into(), 20.into(), 10.into()],
        "Contents" => Object::String(vec![1, 2, 3], StringFormat::Hexadecimal),
    }
}

fn empty_signature_field() -> Vec<u8> {
    let field = dictionary! { "FT" => "Sig", "T" => Object::string_literal("Sign here") };
    with_field(field, 1)
}

#[test]
fn a_file_with_no_signature_has_no_state() {
    assert_eq!(state(&pdf_with(|_| Dictionary::new())), None, "no form");
    assert_eq!(state(&empty_signature_field()), None, "an empty field");
    let locked = fixture("pdfs/password-open.pdf");
    assert_eq!(state(&locked), None, "needs a password");
    assert_eq!(state(b"%PDF-1.7\nnot a pdf at all"), None, "damaged");
    assert_eq!(state(b""), None, "empty");
}

#[test]
fn a_signature_in_its_field_or_on_the_catalog_is_found() {
    let direct = dictionary! { "FT" => "Sig", "V" => broken_signature() };
    assert_eq!(state(&with_field(direct, 0)), Some(Changed), "direct");
    let certified = pdf_with(|doc| {
        let value = doc.add_object(broken_signature());
        dictionary! { "Perms" => dictionary! { "DocMDP" => value } }
    });
    assert_eq!(state(&certified), Some(Changed), "on /Perms");
}

#[test]
fn a_file_that_says_it_is_signed_cannot_be_checked() {
    let value = dictionary! { "FT" => "Sig", "V" => dictionary! { "Type" => "Sig" } };
    assert_eq!(state(&with_field(value, 0)), Some(CannotCheck), "a value");
    let flag = pdf_with(|_| dictionary! { "AcroForm" => dictionary! { "SigFlags" => 2 } });
    assert_eq!(state(&flag), Some(CannotCheck), "append only");
}

// The rule of the guard.

#[test]
fn a_right_signature_is_kept_in_every_case() {
    let signed = fixture(SIGNED);
    let added = append_note(&signed);

    assert!(is_kept_bytes(&signed, false), "another file");
    assert!(is_kept_bytes(&signed, true), "the copy of the tab");
    assert!(is_kept_bytes(&added, true), "with an edit appended");
}

/// The first save already broke the signature of this copy.
#[test]
fn a_broken_signature_is_kept_only_in_another_file() {
    let changed = replace(&fixture(SIGNED), b"%PDF-1.7", b"%PDF-1.6");
    assert!(is_kept_bytes(&changed, false), "changed, another file");
    assert!(!is_kept_bytes(&changed, true), "changed, the copy");

    let unknown = fixture("signed/openssl-ed25519.pdf");
    assert!(is_kept_bytes(&unknown, false), "unknown, another file");
    assert!(!is_kept_bytes(&unknown, true), "unknown, the copy");
}

/// The false alarms that the guard must not give.
#[test]
fn a_file_with_no_signature_is_not_kept() {
    let markdown = b"# Notes\n`/ByteRange [0 1 2 3] /Contents <ab>` is a signature.\n";
    assert!(!is_kept_bytes(markdown, false), "Markdown about signatures");
    assert!(!is_kept_bytes(&empty_signature_field(), false), "a field");
    let flag = pdf_with(|_| dictionary! { "Signature" => "SigFlags" });
    assert!(!is_kept_bytes(&flag, false), "a name that starts with /Sig");
    assert!(!is_kept_bytes(b"", false), "empty");
    let gone = Disk::new().folder.path().join("gone.pdf");
    assert!(!is_kept(&gone, false).unwrap(), "gone");
}

/// The target is read in parts of 64 KB. A word can stand on the edge.
#[test]
fn a_mark_on_the_edge_of_a_part_is_found() {
    for before in 65_520..65_540 {
        let mut bytes = vec![b' '; before];
        bytes.extend_from_slice(b"<</ByteRange[0 1 2 3]/Contents<ab>>>");

        assert!(scan::scan(&bytes[..]).unwrap().signature, "{before}");
    }
}

#[test]
fn a_mark_with_an_escaped_letter_is_found() {
    let bytes = b"<< /Byte#52ange [0 1 2 3] /#43ontents <ab> >>";

    assert!(scan::scan(&bytes[..]).unwrap().signature);
}

/// A signature is one object with both entries.
#[test]
fn the_marks_of_two_objects_are_no_signature() {
    let bytes = b"1 0 obj << /ByteRange [0 1] >> endobj 2 0 obj << /Contents <ab> >> endobj";

    let marks = scan::scan(&bytes[..]).unwrap();

    assert!(marks.mark && !marks.signature);
}
