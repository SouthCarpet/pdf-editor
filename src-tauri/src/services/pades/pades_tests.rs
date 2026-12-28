//! Oracles: Windows (`CryptVerifyDetachedMessageSignature`) checks each
//! signature, and shares no code with `cms`. The form of the file comes from
//! ISO 32000-1 (7.5.6, 12.7.4.5, 12.8.1) and EN 319 142-1 (table 1). The form
//! of the CMS comes from RFC 5652, RFC 5035 and X.690.
#[path = "identity_tests.rs"]
pub(super) mod identity;
#[path = "shelf_tests.rs"]
pub(crate) mod shelf;
#[path = "signing_tests.rs"]
mod signing_tests;

use super::append::prepare;
use super::cms::KeyKind;
use super::store::PFX_FLAGS;
use super::*;
use crate::services::signature_check::{signature_state, SignatureState};
use ::cms::content_info::ContentInfo;
use ::cms::signed_data::{SignedData, SignerInfo};
use chrono::TimeZone;
use der::{Decode, Encode};
use identity::{Identity, Plan, ECDSA, PASSWORD, RSA};
use lopdf::xref::XrefType;
use lopdf::{dictionary, Dictionary, Document, Object, StringFormat};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use windows::Win32::Security::Cryptography::{
    CryptVerifyDetachedMessageSignature, CRYPT_VERIFY_MESSAGE_PARA, PKCS_7_ASN_ENCODING,
    X509_ASN_ENCODING,
};

/// The two test certificates as files. The keys exist in memory only.
static RSA_PFX: LazyLock<Vec<u8>> = LazyLock::new(|| Identity::self_signed(&RSA).pfx(&[]));
static ECDSA_PFX: LazyLock<Vec<u8>> = LazyLock::new(|| Identity::self_signed(&ECDSA).pfx(&[]));

pub(crate) fn rsa() -> SigningCertificate {
    SigningCertificate::from_pfx(&RSA_PFX, PASSWORD).unwrap()
}

fn ecdsa() -> SigningCertificate {
    SigningCertificate::from_pfx(&ECDSA_PFX, PASSWORD).unwrap()
}

/// A signature with room for its bytes, as `prepare` writes it.
pub(crate) fn placeholder() -> Dictionary {
    super::append::signature(Utc::now(), 8192)
}

/// Signs the last `placeholder` of `file` for the whole file, wherever the
/// signature stands. The signer of the app puts it into a field of the form.
pub(crate) fn sign_in_place(mut file: Vec<u8>) -> Vec<u8> {
    let after = |file: &[u8], key: &[u8]| {
        let at = file.windows(key.len()).rposition(|part| part == key);
        at.unwrap() + key.len()
    };
    let start = after(&file, b"/Contents<");
    let end = start + 2 * 8192;
    let numbers = b"9999999999 9999999999 9999999999";
    if let Some(at) = file
        .windows(numbers.len())
        .rposition(|part| part == numbers)
    {
        let range = format!("{} {} {}", start - 1, end + 1, file.len() - end - 1);
        let range = format!("{range:<width$}", width = numbers.len());
        file[at..at + numbers.len()].copy_from_slice(range.as_bytes());
    }
    let digest = Sha256::new().chain_update(&file[..start - 1]);
    let digest = digest.chain_update(&file[end + 1..]).finalize();
    let cms = super::cms::detached_signature(&rsa(), &digest.into()).unwrap();
    let cms: String = cms.iter().map(|byte| format!("{byte:02X}")).collect();
    file[start..start + cms.len()].copy_from_slice(cms.as_bytes());
    file
}

/// Signs the file at `input` and lets no older signature break.
pub(crate) fn sign_file(
    input: &Path,
    output: &Path,
    certificate: &SigningCertificate,
) -> Result<(), PadesError> {
    let document = std::fs::read(input).unwrap();
    sign_pades_bb(document, output, &signing(certificate))
}

fn signing(certificate: &SigningCertificate) -> Signing<'_> {
    Signing {
        certificate,
        older: OlderSignatures::StayRight,
        is_cancelled: &|| false,
    }
}

/// A folder with one document.
struct Case {
    folder: tempfile::TempDir,
    input: PathBuf,
}

impl Case {
    fn of(bytes: &[u8]) -> Self {
        let folder = tempfile::tempdir().unwrap();
        let input = folder.path().join("document.pdf");
        std::fs::write(&input, bytes).unwrap();
        Self { folder, input }
    }

    fn output(&self) -> PathBuf {
        self.folder.path().join("signed.pdf")
    }

    /// Signs and gives the signed file. The input must keep its bytes.
    fn sign(&self, certificate: &SigningCertificate) -> Vec<u8> {
        let before = std::fs::read(&self.input).unwrap();
        sign_file(&self.input, &self.output(), certificate).unwrap();
        let after = std::fs::read(&self.input).unwrap();
        assert!(before == after, "the input changed");
        std::fs::read(self.output()).unwrap()
    }

    /// The error of a signature that must not leave an output file.
    fn refused(&self, certificate: &SigningCertificate) -> PadesError {
        let error = sign_file(&self.input, &self.output(), certificate).unwrap_err();
        assert!(!self.output().exists(), "an output file is there");
        assert_eq!(
            std::fs::read_dir(self.folder.path()).unwrap().count(),
            1,
            "a temp file is there"
        );
        error
    }
}

/// A PDF with a classic cross-reference table. `fill` adds objects; it gets
/// the page and the catalog.
fn pdf_with(fill: impl FnOnce(&mut Document, &mut Dictionary, &mut Dictionary)) -> Vec<u8> {
    let mut doc = Document::with_version("1.7");
    doc.reference_table.cross_reference_type = XrefType::CrossReferenceTable;
    let pages_id = doc.new_object_id();
    let page_id = doc.new_object_id();
    let mut page = dictionary! {
        "Type" => "Page",
        "Parent" => pages_id,
        "MediaBox" => vec![0.into(), 0.into(), 200.into(), 200.into()],
    };
    let mut catalog = dictionary! { "Type" => "Catalog", "Pages" => pages_id };
    fill(&mut doc, &mut page, &mut catalog);
    doc.set_object(page_id, page);
    let pages = dictionary! { "Type" => "Pages", "Kids" => vec![page_id.into()], "Count" => 1 };
    doc.set_object(pages_id, pages);
    let catalog_id = doc.add_object(catalog);
    doc.trailer.set("Root", catalog_id);
    let mut bytes = Vec::new();
    doc.save_to(&mut bytes).unwrap();
    bytes
}

fn load(file: &[u8]) -> lopdf::Result<Document> {
    load_even_locked_bytes(file, Path::new("test.pdf"))
}

fn plain_pdf() -> Vec<u8> {
    pdf_with(|_, _, _| {})
}

fn text_field(name: &str) -> Dictionary {
    dictionary! {
        "FT" => "Tx",
        "T" => Object::string_literal(name),
        "V" => Object::string_literal("written before"),
    }
}

/// A file of qpdf 12.3.2 with object streams and a cross-reference stream
/// that has a predictor.
fn object_stream_pdf() -> Vec<u8> {
    fixture("pades/object-streams.pdf")
}

fn fixture(name: &str) -> Vec<u8> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    std::fs::read(folder.join(name)).unwrap()
}

/// One signature, read from the bytes of the file and not with `append`.
struct Found {
    range: [usize; 4],
    cms: Vec<u8>,
}

fn signatures_in(file: &[u8]) -> Vec<Found> {
    signatures_after(file, 0)
}

/// The signatures of `file` that start at the byte `start` or later.
fn signatures_after(file: &[u8], start: usize) -> Vec<Found> {
    let key = b"/ByteRange[";
    let starts = (start..file.len()).filter(|&at| file[at..].starts_with(key));
    starts.map(|at| found_at(file, at + key.len())).collect()
}

fn found_at(file: &[u8], at: usize) -> Found {
    let end = at + file[at..].iter().position(|&b| b == b']').unwrap();
    let numbers = std::str::from_utf8(&file[at..end]).unwrap();
    let numbers: Vec<usize> = numbers.split(' ').map(|n| n.parse().unwrap()).collect();
    let range: [usize; 4] = numbers.try_into().unwrap();
    let hex = std::str::from_utf8(&file[range[1] + 1..range[2] - 1]).unwrap();
    let padded: Vec<u8> = (0..hex.len() / 2)
        .map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).unwrap())
        .collect();
    // A CMS of this size has a length of two bytes: 30 82 hh ll.
    assert_eq!(padded[..2], [0x30, 0x82]);
    let length = 4 + usize::from(padded[2]) * 256 + usize::from(padded[3]);
    assert!(padded[length..].iter().all(|&byte| byte == 0), "padding");
    Found {
        range,
        cms: padded[..length].to_vec(),
    }
}

impl Found {
    /// Windows checks the signature over the bytes that `/ByteRange` names.
    fn check(&self, file: &[u8]) -> windows::core::Result<()> {
        let [a, b, c, d] = self.range;
        let parts = [&file[a..a + b], &file[c..c + d]];
        let how = CRYPT_VERIFY_MESSAGE_PARA {
            cbSize: size_of::<CRYPT_VERIFY_MESSAGE_PARA>() as u32,
            dwMsgAndCertEncodingType: X509_ASN_ENCODING.0 | PKCS_7_ASN_ENCODING.0,
            ..Default::default()
        };
        // SAFETY: all values outlive the call, and both lists have two items.
        unsafe {
            CryptVerifyDetachedMessageSignature(
                &how,
                0,
                &self.cms,
                2,
                parts.map(<[u8]>::as_ptr).as_ptr(),
                parts.map(|part| part.len() as u32).as_ptr(),
                None,
            )
        }
    }

    fn signed_data(&self) -> SignedData {
        let content = ContentInfo::from_der(&self.cms).unwrap();
        assert_eq!(content.content_type.to_string(), "1.2.840.113549.1.7.2");
        content.content.decode_as().unwrap()
    }

    fn signer(&self) -> SignerInfo {
        self.signed_data().signer_infos.0.get(0).unwrap().clone()
    }

    /// The value of the signed attribute `oid`, in DER.
    fn attribute(&self, oid: &str) -> Vec<u8> {
        let attributes = self.signer().signed_attrs.unwrap();
        let attribute = attributes.iter().find(|a| a.oid.to_string() == oid);
        let values = &attribute.unwrap().values;
        assert_eq!(values.len(), 1);
        values.get(0).unwrap().to_der().unwrap()
    }
}

/// The last signature of `file`, after Windows accepted it.
fn valid_signature(file: &[u8]) -> Found {
    let found = signatures_in(file).pop().expect("a signature");
    found.check(file).expect("Windows accepts the signature");
    found
}

fn form_of(doc: &Document) -> &Dictionary {
    let form = doc.catalog().unwrap().get(b"AcroForm").unwrap();
    doc.dereference(form).unwrap().1.as_dict().unwrap()
}

/// The names of the fields at the root of the form, in their order.
fn field_names(file: &[u8]) -> Vec<String> {
    let doc = load(file).unwrap();
    let fields = form_of(&doc).get_deref(b"Fields", &doc).unwrap();
    let fields = fields.as_array().unwrap().iter().map(|field| {
        let field = doc.dereference(field).unwrap().1.as_dict().unwrap();
        lopdf::decode_text_string(field.get(b"T").unwrap()).unwrap()
    });
    fields.collect()
}

/// The field with the signature, as a reader finds it from page 1.
fn widget_on_page_1(file: &[u8]) -> Dictionary {
    let doc = load(file).unwrap();
    let page = doc.get_dictionary(doc.get_pages()[&1]).unwrap();
    let widgets = page.get_deref(b"Annots", &doc).unwrap();
    let last = widgets.as_array().unwrap().last().unwrap();
    doc.dereference(last).unwrap().1.as_dict().unwrap().clone()
}

// --- the file ---

#[test]
fn pades_only_appends_to_the_file() {
    let with_form = pdf_with(|doc, _, catalog| {
        let field = doc.add_object(text_field("Name"));
        catalog.set("AcroForm", dictionary! { "Fields" => vec![field.into()] });
    });
    for (kind, input) in [
        ("classic table", plain_pdf()),
        ("cross-reference stream", object_stream_pdf()),
        ("form", with_form),
    ] {
        let signed = Case::of(&input).sign(&rsa());

        assert!(signed.starts_with(&input), "{kind}: an old byte changed");
        assert!(signed.len() > input.len(), "{kind}: nothing was added");
        valid_signature(&signed);
        assert_eq!(
            widget_on_page_1(&signed).get(b"FT").unwrap(),
            &Object::Name(b"Sig".to_vec()),
            "{kind}: a reader finds no signature on page 1"
        );
    }
}

/// Files that end in each way that a program can leave them.
fn files_with_each_end() -> [(&'static str, Vec<u8>); 4] {
    let plain = plain_pdf();
    assert!(
        plain.ends_with(b"%%EOF"),
        "the writer of the test adds no end"
    );
    let with = |end: &[u8]| [&plain[..], end].concat();
    [
        ("no newline", plain.clone()),
        ("a newline", with(b"\n")),
        ("a carriage return", with(b"\r")),
        ("cross-reference stream", object_stream_pdf()),
    ]
}

/// ISO 32000-1, 7.5.5 and 7.5.6: a later program appends after the last line.
/// With no newline its first object stands behind `%%EOF`, and Adobe Reader
/// then says that the byte range is wrong (second look of 2026-12-26).
#[test]
fn pades_a_signed_file_ends_with_a_newline() {
    for (end, input) in files_with_each_end() {
        let signed = Case::of(&input).sign(&rsa());

        assert!(signed.starts_with(&input), "{end}: an old byte changed");
        assert!(signed.ends_with(b"\n%%EOF\n"), "{end}");
        let [_, _, after, length] = valid_signature(&signed).range;
        assert_eq!(after + length, signed.len(), "{end}: the newline is signed");
    }
}

/// 7.5.2: the header is the first line of the file, and an update has none.
#[test]
fn pades_the_append_has_no_second_header() {
    for (end, input) in files_with_each_end() {
        let first = Case::of(&input).sign(&rsa());
        let second = Case::of(&first).sign(&ecdsa());

        for (name, file) in [("one signature", &first), ("two", &second)] {
            let headers = file.windows(5).filter(|part| part == b"%PDF-").count();
            assert_eq!(headers, 1, "{end}, {name}");
            valid_signature(file);
        }
        assert_eq!(field_names(&second), ["Signature1", "Signature2"], "{end}");
    }
}

/// `/ByteRange` leaves out `/Contents` with its `<` and `>` and nothing else.
#[test]
fn pades_signature_is_last_write() {
    let signed = Case::of(&plain_pdf()).sign(&rsa());

    let [start, before, after, length] = valid_signature(&signed).range;
    assert_eq!(start, 0, "the range starts at the first byte");
    assert_eq!(
        after + length,
        signed.len(),
        "the range ends at the last byte"
    );
    assert_eq!(&signed[before - 9..=before], b"/Contents<");
    assert_eq!(signed[after - 1], b'>');
}

/// The false alarm: nobody changed the file.
#[test]
fn pades_an_unchanged_file_is_never_changed() {
    for input in [
        plain_pdf(),
        object_stream_pdf(),
        fixture("pdfs/scanned.pdf"),
    ] {
        for certificate in [rsa(), ecdsa()] {
            let signed = Case::of(&input).sign(&certificate);

            valid_signature(&signed);
        }
    }
}

/// The missed case: one byte inside the last range.
#[test]
fn pades_a_changed_byte_is_found() {
    for certificate in [rsa(), ecdsa()] {
        let signed = Case::of(&plain_pdf()).sign(&certificate);
        let found = valid_signature(&signed);
        let [_, before, after, _] = found.range;
        for at in [0, before / 2, before - 1, after, signed.len() - 1] {
            let mut changed = signed.clone();
            changed[at] ^= 1;

            assert!(found.check(&changed).is_err(), "byte {at} changed unseen");
        }
    }
}

#[test]
fn pades_a_second_signature_keeps_the_first() {
    let first = Case::of(&plain_pdf()).sign(&rsa());
    let second = Case::of(&first).sign(&ecdsa());

    assert!(second.starts_with(&first), "a byte of the first signature");
    let found = signatures_in(&second);
    assert_eq!(found.len(), 2);
    found[0].check(&second).expect("the first signature");
    found[1].check(&second).expect("the second signature");
    let [_, _, after, length] = found[0].range;
    assert_eq!(after + length, first.len(), "the first one covers its file");
    assert_eq!(field_names(&second), ["Signature1", "Signature2"]);
}

#[test]
fn pades_signature_dictionary_has_the_baseline_entries() {
    let case = Case::of(&plain_pdf());
    let now = Utc.with_ymd_and_hms(2026, 12, 26, 15, 4, 5).unwrap();
    sign_at(plain_pdf(), &case.output(), &signing(&rsa()), now, 9000).unwrap();
    let signed = std::fs::read(case.output()).unwrap();

    let doc = load(&signed).unwrap();
    let field = widget_on_page_1(&signed);
    let value = field.get_deref(b"V", &doc).unwrap().as_dict().unwrap();
    let name = |key: &[u8]| value.get(key).unwrap().as_name().unwrap().to_vec();
    assert_eq!(name(b"SubFilter"), b"ETSI.CAdES.detached");
    assert_eq!(name(b"Filter"), b"Adobe.PPKLite");
    assert_eq!(
        value.get(b"M").unwrap().as_str().unwrap(),
        b"D:20261226150405Z"
    );
    assert!(!value.has(b"Cert"), "table 1: Cert shall not be present");
    assert_eq!(form_of(&doc).get(b"SigFlags").unwrap().as_i64().unwrap(), 3);
    assert_eq!(
        signature_state(&case.output()).unwrap(),
        Some(SignatureState::Unchanged)
    );
}

/// The widget must not draw anything, and a person cannot move it.
#[test]
fn pades_widget_is_invisible() {
    let signed = Case::of(&plain_pdf()).sign(&rsa());

    let widget = widget_on_page_1(&signed);
    let zeros = Object::Array(vec![0.into(); 4]);
    assert_eq!(widget.get(b"Rect").unwrap(), &zeros);
    assert_eq!(widget.get(b"F").unwrap().as_i64().unwrap(), 4 + 128);
}

// --- the form and the page that were there before ---

#[test]
fn pades_keeps_the_fields_of_each_shape_of_form() {
    let direct = pdf_with(|doc, _, catalog| {
        let field = doc.add_object(text_field("Name"));
        let form = dictionary! { "Fields" => vec![field.into()], "SigFlags" => 1 };
        catalog.set("AcroForm", form);
    });
    let own_objects = pdf_with(|doc, _, catalog| {
        let field = doc.add_object(text_field("Name"));
        let fields = doc.add_object(vec![field.into()]);
        let form = doc.add_object(dictionary! { "Fields" => fields });
        catalog.set("AcroForm", form);
    });
    for (shape, input) in [("direct", direct), ("own objects", own_objects)] {
        let signed = Case::of(&input).sign(&rsa());

        valid_signature(&signed);
        assert_eq!(field_names(&signed), ["Name", "Signature1"], "{shape}");
        let doc = load(&signed).unwrap();
        let flags = form_of(&doc).get(b"SigFlags").unwrap().as_i64().unwrap();
        assert_eq!(flags, 3, "{shape}");
    }
}

/// Two fields with one name are one field (12.7.3.2).
#[test]
fn pades_takes_a_field_name_that_is_free() {
    let input = pdf_with(|doc, _, catalog| {
        let field = doc.add_object(text_field("Signature1"));
        catalog.set("AcroForm", dictionary! { "Fields" => vec![field.into()] });
    });

    let signed = Case::of(&input).sign(&rsa());

    assert_eq!(field_names(&signed), ["Signature1", "Signature2"]);
}

#[test]
fn pades_keeps_the_annotations_of_the_page() {
    let note = || dictionary! { "Type" => "Annot", "Subtype" => "Text" };
    let direct = pdf_with(|doc, page, _| {
        let note = doc.add_object(note());
        page.set("Annots", vec![note.into()]);
    });
    let own_object = pdf_with(|doc, page, _| {
        let note = doc.add_object(note());
        let list = doc.add_object(vec![note.into()]);
        page.set("Annots", list);
    });
    for (shape, input) in [("direct", direct), ("own object", own_object)] {
        let signed = Case::of(&input).sign(&rsa());

        let doc = load(&signed).unwrap();
        let page = doc.get_dictionary(doc.get_pages()[&1]).unwrap();
        let annotations = page.get_deref(b"Annots", &doc).unwrap();
        assert_eq!(annotations.as_array().unwrap().len(), 2, "{shape}");
    }
}

/// The trailer of the update must not repeat the predictor of the old
/// cross-reference stream (7.5.8): a reader would decode the new one with it.
#[test]
fn pades_new_cross_reference_stream_has_no_old_predictor() {
    let input = object_stream_pdf();
    assert!(contains(&input, b"/Predictor"), "the fixture has one");

    let signed = Case::of(&input).sign(&rsa());

    assert!(!contains(&signed[input.len()..], b"/DecodeParms"));
}

/// A hybrid file with one trailer: lopdf does not read its `/XRefStm`, so
/// only `/Size` says that object 40 exists. The new trailer does not repeat
/// `/XRefStm`, because the objects there are older than the update (7.5.8.4).
#[test]
fn pades_hidden_objects_of_a_hybrid_file_stay() {
    let mut hybrid = plain_pdf();
    let at = hybrid.windows(7).position(|w| w == b"/Size 4").unwrap();
    hybrid.splice(at..at + 7, *b"/Size 41/XRefStm 10");

    let signed = Case::of(&hybrid).sign(&rsa());

    valid_signature(&signed);
    assert!(!contains(&signed[hybrid.len()..], b"/XRefStm"));
    let doc = load(&signed).unwrap();
    let new: Vec<u32> = doc
        .objects
        .keys()
        .map(|id| id.0)
        .filter(|n| *n > 4)
        .collect();
    assert_eq!(new, [41, 42]);
}

fn contains(bytes: &[u8], part: &[u8]) -> bool {
    bytes.windows(part.len()).any(|window| window == part)
}

/// 14.4: the first part of `/ID` stays, the second one changes.
#[test]
fn pades_changes_only_the_second_part_of_the_file_id() {
    let input = object_stream_pdf();

    let signed = Case::of(&input).sign(&rsa());

    let ids = |file: &[u8]| {
        let doc = load(file).unwrap();
        let ids = doc.trailer.get(b"ID").unwrap().as_array().unwrap().clone();
        [
            ids[0].as_str().unwrap().to_vec(),
            ids[1].as_str().unwrap().to_vec(),
        ]
    };
    let ([first, second], [new_first, new_second]) = (ids(&input), ids(&signed));
    assert_eq!(first, new_first);
    assert_ne!(second, new_second);
}

// --- the CMS ---

#[test]
fn pades_ecdsa_and_rsa() {
    for (certificate, oid) in [
        (rsa(), "1.2.840.113549.1.1.11"),
        (ecdsa(), "1.2.840.10045.4.3.2"),
    ] {
        let signed = Case::of(&plain_pdf()).sign(&certificate);

        let signer = valid_signature(&signed).signer();
        assert_eq!(signer.signature_algorithm.oid.to_string(), oid);
        assert_eq!(signer.digest_alg.oid.to_string(), "2.16.840.1.101.3.4.2.1");
    }
}

/// Table 1: content type (id-data), message digest and the certificate, and
/// no signing time (1.2.840.113549.1.9.5).
#[test]
fn pades_signed_attributes_are_the_three_of_the_baseline() {
    let certificate = rsa();
    let signed = Case::of(&plain_pdf()).sign(&certificate);
    let found = valid_signature(&signed);

    let attributes = found.signer().signed_attrs.unwrap();
    let mut oids: Vec<String> = attributes.iter().map(|a| a.oid.to_string()).collect();
    oids.sort();
    assert_eq!(
        oids,
        [
            "1.2.840.113549.1.9.16.2.47",
            "1.2.840.113549.1.9.3",
            "1.2.840.113549.1.9.4",
        ]
    );
    let [a, b, c, d] = found.range;
    let digest = Sha256::digest([&signed[a..b], &signed[c..c + d]].concat());
    let octets = |value: &[u8]| [&[0x04, 0x20], value].concat();
    assert_eq!(found.attribute("1.2.840.113549.1.9.4"), octets(&digest));
    // RFC 5035: SEQUENCE { SEQUENCE OF { SEQUENCE { hash } } }, and SHA-256
    // as the default has no algorithm.
    let hash = octets(&Sha256::digest(&certificate.chain()[0]));
    let expected = [&[0x30, 0x26, 0x30, 0x24, 0x30, 0x22], &hash[..]].concat();
    assert_eq!(found.attribute("1.2.840.113549.1.9.16.2.47"), expected);
}

/// X.690, 11.6: the encodings of a SET OF are in ascending order.
#[test]
fn pades_signed_attributes_are_in_der_order() {
    let signed = Case::of(&plain_pdf()).sign(&rsa());
    let cms = valid_signature(&signed).cms;

    // The attributes start with the content type or another short one; read
    // them from the bytes, because the decoder of the crate sorts them.
    let encoded = attribute_encodings(&cms);

    assert_eq!(encoded.len(), 3);
    assert!(encoded.is_sorted(), "order: {encoded:02X?}");
}

/// The encodings of the signed attributes in the order of the file. They sit
/// in the `[0]` right after the digest algorithm of the signer.
fn attribute_encodings(cms: &[u8]) -> Vec<Vec<u8>> {
    let sha256 = [
        0x30, 0x0B, 0x06, 0x09, 0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x01, 0xA0,
    ];
    let at = cms
        .windows(sha256.len())
        .rposition(|w| w == sha256)
        .unwrap()
        + sha256.len();
    let (mut rest, _) = value_at(&cms[at..]);
    let mut encodings = Vec::new();
    while !rest.is_empty() {
        let (value, header) = value_at(&rest[1..]);
        let length = 1 + header + value.len();
        encodings.push(rest[..length].to_vec());
        rest = &rest[length..];
    }
    encodings
}

/// The value after a DER length, and the size of that length.
fn value_at(bytes: &[u8]) -> (&[u8], usize) {
    let (length, header) = match bytes[0] {
        0x81 => (usize::from(bytes[1]), 2),
        0x82 => (usize::from(bytes[1]) * 256 + usize::from(bytes[2]), 3),
        short => (usize::from(short), 1),
    };
    (&bytes[header..header + length], header)
}

/// X.690, 8.3: a number with its top bit set gets a zero in front, and other
/// zeros in front go away.
#[test]
fn pades_ecdsa_numbers_are_der_integers() {
    let mut raw = [0; 64];
    raw[0] = 0x80;
    raw[63] = 5;

    let value = super::cms::signature_value(KeyKind::EcdsaP256, &raw).unwrap();

    let r = [&[0x02, 0x21, 0x00, 0x80][..], &[0; 31]].concat();
    let expected = [&[0x30, 0x26][..], &r, &[0x02, 0x01, 0x05]].concat();
    assert_eq!(value, expected);
}

/// The chain of the store goes along, and a certificate that signed nothing
/// here stays out.
#[test]
fn pades_chain_of_the_store_is_embedded() {
    let plan = |name| Plan { name, ..RSA };
    let root = Identity::self_signed(&plan("CN=Test Root"));
    // A renewed root: the same name and another key.
    let renewed = Identity::self_signed(&plan("CN=Test Root"));
    let leaf = Identity::self_signed(&plan("CN=Test Leaf")).issued_by(&root);
    let pfx = leaf.pfx(&[&renewed, &root]);
    let certificate = SigningCertificate::from_pfx(&pfx, PASSWORD).unwrap();

    let signed = Case::of(&plain_pdf()).sign(&certificate);

    let certificates = valid_signature(&signed).signed_data().certificates.unwrap();
    let mut embedded: Vec<Vec<u8>> = certificates.0.iter().map(|c| c.to_der().unwrap()).collect();
    let mut expected = vec![leaf.der(), root.der()];
    embedded.sort();
    expected.sort();
    assert!(embedded == expected, "{} certificates", embedded.len());
}

// --- the certificate and the key ---

/// The flags of the Microsoft page of `PFXImportCertStore`: 0x8000 keeps the
/// key in memory, 0x200 takes a CNG provider.
#[test]
fn pades_pfx_flags_keep_the_key_off_the_disk() {
    assert_eq!(PFX_FLAGS.0, 0x8000 | 0x200);
}

/// The same page: without `PKCS12_NO_PERSIST_KEY` the certificate gets
/// `CERT_KEY_PROV_INFO_PROP_ID`. The container of this test does not exist.
#[test]
fn pades_a_stored_key_is_refused() {
    let store = Identity::self_signed(&RSA).store_that_names_a_container();

    let error = SigningCertificate::in_memory(&store).err().unwrap();

    assert!(matches!(error, PadesError::KeyWasStored), "{error}");
}

#[test]
fn pades_wrong_password_is_an_error() {
    let error = SigningCertificate::from_pfx(&RSA_PFX, "wrong")
        .err()
        .unwrap();

    assert!(matches!(error, PadesError::WrongPassword), "{error}");
}

#[test]
fn pades_damaged_certificate_file_is_an_error() {
    let error = SigningCertificate::from_pfx(b"no pfx", PASSWORD)
        .err()
        .unwrap();

    assert!(matches!(error, PadesError::CertificateFile(_)), "{error}");
}

#[test]
fn pades_certificate_file_with_no_key_is_an_error() {
    let pfx = Identity::self_signed(&RSA).pfx_with_no_key();

    let error = SigningCertificate::from_pfx(&pfx, PASSWORD).err().unwrap();

    assert!(matches!(error, PadesError::NoKey), "{error}");
}

#[test]
fn pades_result_names_the_date_of_the_certificate() {
    for (years, expected) in [
        ((2020, 2050), CertificateDate::Valid),
        ((2020, 2021), CertificateDate::Over),
        ((2048, 2049), CertificateDate::NotYetValid),
    ] {
        let pfx = Identity::self_signed(&Plan { years, ..RSA }).pfx(&[]);
        let certificate = SigningCertificate::from_pfx(&pfx, PASSWORD).unwrap();
        let case = Case::of(&plain_pdf());
        let now = Utc.with_ymd_and_hms(2026, 12, 26, 0, 0, 0).unwrap();

        assert_eq!(certificate.date(now), expected);
        sign_at(
            plain_pdf(),
            &case.output(),
            &signing(&certificate),
            now,
            9000,
        )
        .unwrap();
        valid_signature(&std::fs::read(case.output()).unwrap());
    }
}

#[test]
fn pades_a_key_that_refuses_leaves_no_file() {
    let certificate = Identity::that_may_not_sign().certificate();

    let error = Case::of(&plain_pdf()).refused(&certificate);

    assert!(matches!(error, PadesError::KeyRefused(_)), "{error}");
}

// --- documents that are refused ---

#[test]
fn pades_encrypted_file_is_refused() {
    // The first one needs a password. The second one opens without it.
    for name in ["pdfs/password-open.pdf", "pdfs/password-permission.pdf"] {
        let error = Case::of(&fixture(name)).refused(&rsa());

        assert!(matches!(error, PadesError::Encrypted), "{name}: {error}");
    }
}

#[test]
fn pades_file_that_is_no_pdf_is_refused() {
    let nested = pdf_with(|_, _, catalog| {
        let deep = (0..300).fold(Object::Null, |inner, _| Object::Array(vec![inner]));
        catalog.set("X", deep);
    });
    let cut = plain_pdf()[..150].to_vec();
    for (what, bytes) in [
        ("damaged", b"%PDF-1.7\nno pdf at all".to_vec()),
        ("cut", cut),
        ("empty", Vec::new()),
        ("refused by the guard", nested),
    ] {
        let error = Case::of(&bytes).refused(&rsa());

        assert!(matches!(error, PadesError::Pdf(_)), "{what}: {error}");
    }
}

#[test]
fn pades_file_with_no_page_is_refused() {
    let mut doc = Document::with_version("1.7");
    let pages = dictionary! { "Type" => "Pages", "Kids" => Vec::<Object>::new(), "Count" => 0 };
    let pages = doc.add_object(pages);
    let catalog = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages });
    doc.trailer.set("Root", catalog);
    let mut bytes = Vec::new();
    doc.save_to(&mut bytes).unwrap();

    let error = Case::of(&bytes).refused(&rsa());

    assert!(matches!(error, PadesError::NoPage), "{error}");
}

/// Offsets count from the header for one reader and from the first byte for
/// another one.
#[test]
fn pades_file_with_bytes_before_the_header_is_refused() {
    let error = Case::of(&[b"\n\n", &plain_pdf()[..]].concat()).refused(&rsa());

    assert!(matches!(error, PadesError::Structure(_)), "{error}");
}

/// 12.8.2.2, `/P`: 1 allows no change, 2 allows signatures.
#[test]
fn pades_certified_file_is_signed_only_when_it_allows_that() {
    let certified = |level: i64| {
        pdf_with(|doc, _, catalog| {
            let reference = dictionary! {
                "Type" => "SigRef",
                "TransformMethod" => "DocMDP",
                "TransformParams" => dictionary! { "Type" => "TransformParams", "P" => level },
            };
            let signature = doc.add_object(dictionary! {
                "Type" => "Sig",
                "Reference" => vec![reference.into()],
                "Contents" => Object::String(vec![1], StringFormat::Hexadecimal),
            });
            catalog.set("Perms", dictionary! { "DocMDP" => signature });
        })
    };

    let error = Case::of(&certified(1)).refused(&rsa());
    assert!(matches!(error, PadesError::ChangesForbidden), "{error}");
    valid_signature(&Case::of(&certified(2)).sign(&rsa()));
}

// --- the output ---

#[test]
fn pades_failed_write_keeps_the_output_of_before() {
    let case = Case::of(&plain_pdf());
    std::fs::write(case.output(), b"the file of before").unwrap();
    // An open handle makes the rename fail.
    let open = std::fs::File::open(case.output()).unwrap();
    let mut read_only = std::fs::metadata(case.output()).unwrap().permissions();
    read_only.set_readonly(true);
    std::fs::set_permissions(case.output(), read_only.clone()).unwrap();

    let error = sign_file(&case.input, &case.output(), &rsa()).unwrap_err();

    drop(open);
    assert!(matches!(error, PadesError::Save(_)), "{error}");
    assert_eq!(std::fs::read(case.output()).unwrap(), b"the file of before");
    assert_eq!(std::fs::read_dir(case.folder.path()).unwrap().count(), 2);
    #[allow(clippy::permissions_set_readonly_false)]
    read_only.set_readonly(false);
    std::fs::set_permissions(case.output(), read_only).unwrap();
}

/// A signature that is too large is never cut.
#[test]
fn pades_signature_that_does_not_fit_is_an_error() {
    let case = Case::of(&plain_pdf());

    let certificate = rsa();
    let error = sign_at(
        plain_pdf(),
        &case.output(),
        &signing(&certificate),
        Utc::now(),
        500,
    )
    .unwrap_err();

    assert!(
        matches!(error, PadesError::TooLarge { reserved: 500, needed } if needed > 500),
        "{error}"
    );
    assert!(!case.output().exists());
}

/// The last byte of the place is free for the CMS, and one more is not.
#[test]
fn pades_place_of_the_signature_has_an_exact_limit() {
    let input = plain_pdf();
    let prepared = || {
        let doc = load(&input).unwrap();
        prepare(
            input.clone(),
            doc,
            OlderSignatures::StayRight,
            Utc::now(),
            100,
        )
        .unwrap()
    };

    let full = prepared().finish(&[0xAB; 100]).unwrap();

    assert!(contains(
        &full,
        format!("<{}>", "AB".repeat(100)).as_bytes()
    ));
    assert!(prepared().finish(&[0xAB; 101]).is_err());
}

/// The guard scans the first 8 MB. This file is larger, and it ends with the
/// objects that the update names.
#[test]
fn pades_file_larger_than_the_scan_of_the_guard_is_signed() {
    let input = pdf_with(|doc, _, _| {
        let picture = vec![0x5A; 9 * 1024 * 1024];
        doc.add_object(lopdf::Stream::new(Dictionary::new(), picture));
    });

    let signed = Case::of(&input).sign(&rsa());

    assert!(signed.starts_with(&input));
    let found = &signatures_after(&signed, input.len())[0];
    found.check(&signed).expect("Windows accepts the signature");
}

/// Two tools that share no code with the app or with Windows. The feature
/// `signature-tools` turns this test on: it needs OpenSSL (`PADES_OPENSSL`, or
/// the one of Git for Windows) and pyHanko (`PADES_PYTHON`).
#[cfg(feature = "signature-tools")]
mod tools {
    use super::*;

    /// Runs `program`. A missing program fails the test with its name.
    fn run(program: &str, arguments: &[&str]) -> std::process::Output {
        std::process::Command::new(program)
            .args(arguments)
            .output()
            .unwrap_or_else(|e| panic!("the tool {program} is missing: {e}"))
    }

    /// True when OpenSSL accepts `found` over the bytes that it signs in `file`.
    fn openssl_accepts(found: &Found, file: &[u8]) -> bool {
        let openssl = std::env::var("PADES_OPENSSL")
            .unwrap_or_else(|_| r"C:\Program Files\Git\mingw64\bin\openssl.exe".into());
        let folder = tempfile::tempdir().unwrap();
        let [cms, content] = ["signature.der", "content.bin"].map(|name| folder.path().join(name));
        let [a, b, c, d] = found.range;
        std::fs::write(&cms, &found.cms).unwrap();
        std::fs::write(&content, [&file[a..a + b], &file[c..c + d]].concat()).unwrap();
        // `-noverify`: a test certificate has no issuer that OpenSSL knows.
        let mut arguments = vec!["cms", "-verify", "-binary", "-noverify", "-inform", "DER"];
        let nothing = folder.path().join("out.bin");
        let paths = [("-in", &cms), ("-content", &content), ("-out", &nothing)];
        for (name, path) in &paths {
            arguments.extend([*name, path.to_str().unwrap()]);
        }
        run(&openssl, &arguments).status.success()
    }

    fn pyhanko_says(file: &Path) -> String {
        let python = std::env::var("PADES_PYTHON")
            .expect("PADES_PYTHON names the python.exe of an environment with pyHanko");
        let script = include_str!("check_with_pyhanko.py");
        let output = run(&python, &["-c", script, file.to_str().unwrap()]);
        let errors = String::from_utf8_lossy(&output.stderr).into_owned();
        assert!(output.status.success(), "pyHanko: {errors}");
        String::from_utf8(output.stdout)
            .unwrap()
            .trim()
            .replace('\r', "")
    }

    #[test]
    fn pades_openssl_and_pyhanko_accept_the_file() {
        for input in [plain_pdf(), object_stream_pdf()] {
            for certificate in [rsa(), ecdsa()] {
                let case = Case::of(&input);
                let signed = case.sign(&certificate);
                let found = valid_signature(&signed);
                let mut changed = signed.clone();
                changed[20] ^= 1;

                assert!(openssl_accepts(&found, &signed));
                assert!(!openssl_accepts(&found, &changed), "a changed byte");
                assert_eq!(
                    pyhanko_says(&case.output()),
                    "intact=True valid=True coverage=ENTIRE_FILE changes=NONE /ETSI.CAdES.detached \
                 content_type,message_digest,signing_certificate_v2"
                );
            }
        }
    }
}
