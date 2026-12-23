//! Oracle: ISO 32000-1, 12.7.4.5 (the value of a signature field is a
//! signature dictionary), 12.8.1 (its `/ByteRange`), table 219 (`/SigFlags`:
//! bit 1 says that a signature field exists, bit 2 that the file may only be
//! changed by an append), and 12.8.4 (`/Perms` of the catalog).
use super::*;
use lopdf::{dictionary, Dictionary, Document, Object, StringFormat};
use std::path::PathBuf;

struct Pdf {
    folder: tempfile::TempDir,
}

impl Pdf {
    fn new() -> Self {
        Self {
            folder: tempfile::tempdir().unwrap(),
        }
    }

    /// A one-page PDF. `fill` adds objects and gives the entries of the
    /// catalog.
    fn write(&self, fill: impl FnOnce(&mut Document) -> Dictionary) -> PathBuf {
        let mut doc = Document::with_version("1.7");
        let pages_id = doc.new_object_id();
        let page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "MediaBox" => vec![0.into(), 0.into(), 200.into(), 200.into()],
        });
        doc.objects.insert(
            pages_id,
            Object::Dictionary(dictionary! {
                "Type" => "Pages",
                "Kids" => vec![page_id.into()],
                "Count" => 1,
            }),
        );
        let mut catalog = fill(&mut doc);
        catalog.set("Type", "Catalog");
        catalog.set("Pages", pages_id);
        let catalog_id = doc.add_object(catalog);
        doc.trailer.set("Root", catalog_id);
        let path = self.folder.path().join("document.pdf");
        doc.save(&path).unwrap();
        path
    }
}

fn signature_value() -> Dictionary {
    dictionary! {
        "Type" => "Sig",
        "Filter" => "Adobe.PPKLite",
        "ByteRange" => vec![0.into(), 10.into(), 20.into(), 10.into()],
        "Contents" => Object::String(vec![1, 2, 3], StringFormat::Hexadecimal),
    }
}

fn form_with(doc: &mut Document, field: Dictionary, flags: i64) -> Dictionary {
    let field_id = doc.add_object(field);
    dictionary! {
        "AcroForm" => dictionary! {
            "Fields" => vec![field_id.into()],
            "SigFlags" => flags,
        },
    }
}

#[test]
fn a_file_with_no_form_is_not_signed() {
    let pdf = Pdf::new();

    assert!(!is_signed(&pdf.write(|_| Dictionary::new())).unwrap());
}

/// The false alarm: an empty signature field waits for a signature.
#[test]
fn an_empty_signature_field_is_not_signed() {
    let pdf = Pdf::new();
    let path = pdf.write(|doc| {
        let field = dictionary! { "FT" => "Sig", "T" => Object::string_literal("Sign here") };
        form_with(doc, field, 1)
    });

    assert!(!is_signed(&path).unwrap());
}

#[test]
fn a_signature_value_in_its_own_object_is_signed() {
    let pdf = Pdf::new();
    let path = pdf.write(|doc| {
        let value = doc.add_object(signature_value());
        form_with(doc, dictionary! { "FT" => "Sig", "V" => value }, 3)
    });

    assert!(is_signed(&path).unwrap());
}

/// The value sits in the field itself, and no flag says so.
#[test]
fn a_direct_signature_value_with_no_flag_is_signed() {
    let pdf = Pdf::new();
    let path = pdf.write(|doc| {
        let field = dictionary! { "FT" => "Sig", "V" => signature_value() };
        form_with(doc, field, 0)
    });

    assert!(is_signed(&path).unwrap());
}

/// A signature that lost its `/ByteRange` is still the value of the field.
#[test]
fn a_signature_field_with_any_value_is_signed() {
    let pdf = Pdf::new();
    let path = pdf.write(|doc| {
        let field = dictionary! { "FT" => "Sig", "V" => dictionary! { "Type" => "Sig" } };
        form_with(doc, field, 0)
    });

    assert!(is_signed(&path).unwrap());
}

#[test]
fn a_file_that_may_only_be_appended_to_is_signed() {
    let pdf = Pdf::new();
    let path = pdf.write(|_| dictionary! { "AcroForm" => dictionary! { "SigFlags" => 2 } });

    assert!(is_signed(&path).unwrap());
}

/// A certified file: the signature hangs on `/Perms`, not on a form.
#[test]
fn a_certified_file_with_no_form_is_signed() {
    let pdf = Pdf::new();
    let path = pdf.write(|doc| {
        let value = doc.add_object(signature_value());
        dictionary! { "Perms" => dictionary! { "DocMDP" => value } }
    });

    assert!(is_signed(&path).unwrap());
}

#[test]
fn a_file_that_does_not_load_is_an_error_and_not_unsigned() {
    let folder = tempfile::tempdir().unwrap();
    let damaged = folder.path().join("damaged.pdf");
    std::fs::write(&damaged, b"%PDF-1.7\nnot a pdf at all").unwrap();
    let locked =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/pdfs/password-open.pdf");

    assert!(is_signed(&damaged).is_err(), "damaged");
    assert!(is_signed(&folder.path().join("gone.pdf")).is_err(), "gone");
    assert!(is_signed(&locked).is_err(), "needs a password");
}
