//! The incremental update of a signature (ISO 32000-1, 7.5.6 and 12.8.1).
//!
//! The old bytes stay in front and do not change. After them come the
//! signature field with an invisible widget on page 1, the signature
//! dictionary, and new versions of the page, the form and the catalog.
use super::{OlderSignatures, PadesError};
use crate::services::flatten::asks_for_looks;
use crate::services::pdf_text::text_of;
use crate::services::signature_check::has_doubtful_signature;
use chrono::{DateTime, Utc};
use lopdf::{
    dictionary, Dictionary, Document, IncrementalDocument, Object, ObjectId, StringFormat,
};
use sha2::{Digest, Sha256};
use std::ops::Range;

/// Ten digits, the width of the largest offset. The real numbers take the
/// same space.
const OFFSET_PLACEHOLDER: i64 = 9_999_999_999;
/// Annotation flags (table 165): print (4) and locked (128).
const PRINT_AND_LOCKED: i64 = 4 | 128;
/// `/SigFlags` (table 219): a signature exists (1), changes only by an
/// append (2).
const SIGNED_APPEND_ONLY: i64 = 1 | 2;
/// The largest object number of Acrobat (ISO 32000-1, table C.1).
const MAX_OBJECT_NUMBER: i64 = 8_388_607;

/// The complete file with an empty place for the signature.
pub(super) struct Prepared {
    bytes: Vec<u8>,
    /// `/Contents` with its `<` and `>`: the only bytes that are not signed.
    contents: Range<usize>,
}

impl Prepared {
    /// SHA-256 over the two parts that `/ByteRange` names.
    pub(super) fn digest(&self) -> [u8; 32] {
        let mut hash = Sha256::new();
        hash.update(&self.bytes[..self.contents.start]);
        hash.update(&self.bytes[self.contents.end..]);
        hash.finalize().into()
    }

    /// Puts `cms` into its place. The zeros after it stay (12.8.3.3).
    pub(super) fn finish(mut self, cms: &[u8]) -> Result<Vec<u8>, PadesError> {
        let place = &mut self.bytes[self.contents.start + 1..self.contents.end - 1];
        let reserved = place.len() / 2;
        if cms.len() > reserved {
            return Err(PadesError::TooLarge {
                needed: cms.len(),
                reserved,
            });
        }
        let digits = cms.iter().flat_map(|byte| [byte >> 4, byte & 0xF]);
        for (target, digit) in place.iter_mut().zip(digits) {
            *target = b"0123456789ABCDEF"[usize::from(digit)];
        }
        Ok(self.bytes)
    }
}

/// Appends the update to `bytes`, which `document` was read from. `room` is
/// the number of bytes that the place for the CMS holds.
pub(super) fn prepare(
    bytes: Vec<u8>,
    document: Document,
    older: OlderSignatures,
    now: DateTime<Utc>,
    room: usize,
) -> Result<Prepared, PadesError> {
    check(&bytes, &document, older)?;
    let page_id = *document.get_pages().get(&1).ok_or(PadesError::NoPage)?;
    let catalog_id = document.trailer.get(b"Root")?.as_reference()?;
    let old_length = bytes.len();
    let mut update = begin_update(bytes, document, now);
    let name = free_field_name(update.get_prev_documents());
    let field_id = update.new_document.new_object_id();
    // The signature dictionary has the highest number, so it is written last.
    let signature_id = update.new_document.add_object(signature(now, room));
    let field = widget(&name, page_id, signature_id);
    update
        .new_document
        .set_object(field_id, Object::Dictionary(field));
    add_to_page(&mut update, page_id, field_id)?;
    add_to_form(&mut update, catalog_id, field_id)?;
    name_the_extension(&mut update, catalog_id)?;

    let mut file = Vec::new();
    update
        .save_to(&mut file)
        .map_err(|e| PadesError::Pdf(lopdf::Error::IO(e)))?;
    blank_second_header(&mut file[old_length..]);
    // The next program appends here. Its first object must not stand behind
    // `%%EOF` on one line (7.5.5).
    file.push(b'\n');
    set_byte_range(file, old_length, signature_id, room)
}

/// lopdf starts an update with a header line. An update has none (7.5.6), so
/// spaces take its place: the offsets of the objects after it stay right.
fn blank_second_header(update: &mut [u8]) {
    let start = usize::from(update.first() == Some(&b'\n'));
    let line = &mut update[start..];
    if line.starts_with(b"%PDF-") {
        let end = line.iter().position(|byte| *byte == b'\n');
        line[..end.unwrap_or(0)].fill(b' ');
    }
}

/// The states that make an append unsafe or useless.
fn check(bytes: &[u8], document: &Document, older: OlderSignatures) -> Result<(), PadesError> {
    if document.is_encrypted() || document.was_encrypted() {
        return Err(PadesError::Encrypted);
    }
    // lopdf counts the offsets of such a file from its header, and its
    // writer counts them from the first byte.
    if !bytes.starts_with(b"%PDF-") {
        return Err(PadesError::Structure("there are bytes before its header"));
    }
    if forbids_changes(document) {
        return Err(PadesError::ChangesForbidden);
    }
    if older == OlderSignatures::StayRight && has_doubtful_signature(document, bytes) {
        return Err(PadesError::OlderSignature);
    }
    if asks_for_looks(document) {
        return Err(PadesError::FormAsksForLooks);
    }
    Ok(())
}

/// True for a certified file whose author allows no change (12.8.2.2, `/P`
/// 1): a second signature would break the first one.
fn forbids_changes(document: &Document) -> bool {
    certification_level(document).is_ok_and(|level| level == 1)
}

fn certification_level(document: &Document) -> lopdf::Result<i64> {
    let permissions = document.catalog()?.get_deref(b"Perms", document)?;
    let signature = permissions.as_dict()?.get_deref(b"DocMDP", document)?;
    let references = signature.as_dict()?.get_deref(b"Reference", document)?;
    let first = references
        .as_array()?
        .first()
        .ok_or(lopdf::Error::DictKey("Reference".into()))?;
    let (_, reference) = document.dereference(first)?;
    let parameters = reference
        .as_dict()?
        .get_deref(b"TransformParams", document)?;
    parameters.as_dict()?.get(b"P")?.as_i64()
}

fn begin_update(bytes: Vec<u8>, document: Document, now: DateTime<Utc>) -> IncrementalDocument {
    let version = document.version.clone();
    let size = document.trailer.get(b"Size").and_then(Object::as_i64);
    let mut update = IncrementalDocument::create_from(bytes, document);
    let new = &mut update.new_document;
    new.version = version;
    // `/Size` can count objects that lopdf did not load (a hybrid file). A
    // new object must not take the number of one of them.
    let last_number = size
        .ok()
        .map(|size| size - 1)
        .filter(|last| (1..=MAX_OBJECT_NUMBER).contains(last))
        .and_then(|last| u32::try_from(last).ok());
    new.max_id = new.max_id.max(last_number.unwrap_or(0));
    // The key belongs to the old trailer, which `/Prev` leads to.
    new.trailer.remove(b"XRefStm");
    renew_file_id(&mut new.trailer, now);
    update
}

/// The second part of `/ID` changes with each update (14.4).
fn renew_file_id(trailer: &mut Dictionary, now: DateTime<Utc>) {
    let Ok([_, changing]) = trailer
        .get_mut(b"ID")
        .and_then(Object::as_array_mut)
        .map(Vec::as_mut_slice)
    else {
        return;
    };
    let mut hash = Sha256::new();
    hash.update(changing.as_str().unwrap_or_default());
    hash.update(now.timestamp_micros().to_be_bytes());
    let id = hash.finalize()[..16].to_vec();
    *changing = Object::String(id, StringFormat::Hexadecimal);
}

/// The first of `Signature1`, `Signature2`, ... that no field of the form has.
fn free_field_name(document: &Document) -> String {
    let taken = root_field_names(document).unwrap_or_default();
    (1..)
        .map(|number| format!("Signature{number}"))
        .find(|name| !taken.contains(name))
        .expect("the list of names has an end")
}

fn root_field_names(document: &Document) -> lopdf::Result<Vec<String>> {
    let form = document.catalog()?.get_deref(b"AcroForm", document)?;
    let fields = form.as_dict()?.get_deref(b"Fields", document)?;
    let names = fields.as_array()?.iter().filter_map(|field| {
        let (_, field) = document.dereference(field).ok()?;
        let name = field.as_dict().ok()?.get_deref(b"T", document).ok()?;
        text_of(name)
    });
    Ok(names.collect())
}

pub(super) fn signature(now: DateTime<Utc>, room: usize) -> Dictionary {
    dictionary! {
        "Type" => "Sig",
        "Filter" => "Adobe.PPKLite",
        "SubFilter" => "ETSI.CAdES.detached",
        "M" => Object::string_literal(now.format("D:%Y%m%d%H%M%SZ").to_string()),
        "ByteRange" => vec![
            0.into(),
            OFFSET_PLACEHOLDER.into(),
            OFFSET_PLACEHOLDER.into(),
            OFFSET_PLACEHOLDER.into(),
        ],
        "Contents" => Object::String(vec![0; room], StringFormat::Hexadecimal),
    }
}

/// The field and its only widget in one dictionary. A rectangle with no size
/// is an invisible signature (12.7.4.5).
fn widget(name: &str, page_id: ObjectId, signature_id: ObjectId) -> Dictionary {
    dictionary! {
        "Type" => "Annot",
        "Subtype" => "Widget",
        "FT" => "Sig",
        "T" => Object::string_literal(name),
        "V" => signature_id,
        "P" => page_id,
        "Rect" => vec![0.into(), 0.into(), 0.into(), 0.into()],
        "F" => PRINT_AND_LOCKED,
    }
}

fn add_to_page(
    update: &mut IncrementalDocument,
    page_id: ObjectId,
    field_id: ObjectId,
) -> Result<(), PadesError> {
    let page = new_version(update, page_id)?;
    match add_reference(page, b"Annots", field_id)? {
        Some(array_id) => extend_array(update, array_id, field_id),
        None => Ok(()),
    }
}

fn add_to_form(
    update: &mut IncrementalDocument,
    catalog_id: ObjectId,
    field_id: ObjectId,
) -> Result<(), PadesError> {
    let form = dictionary_under(update, catalog_id, b"AcroForm")?;
    let flags = form.get(b"SigFlags").and_then(Object::as_i64).unwrap_or(0);
    form.set("SigFlags", flags | SIGNED_APPEND_ONLY);
    match add_reference(form, b"Fields", field_id)? {
        Some(array_id) => extend_array(update, array_id, field_id),
        None => Ok(()),
    }
}

/// Says that the file uses `ETSI.CAdES.detached`, which ISO 32000-1 does not
/// know (EN 319 142-1, 5.6).
fn name_the_extension(
    update: &mut IncrementalDocument,
    catalog_id: ObjectId,
) -> Result<(), PadesError> {
    let extensions = dictionary_under(update, catalog_id, b"Extensions")?;
    if !extensions.has(b"ESIC") {
        extensions.set(
            "ESIC",
            dictionary! { "BaseVersion" => "1.7", "ExtensionLevel" => 2 },
        );
    }
    Ok(())
}

/// The dictionary `id` as this update writes it.
fn new_version(
    update: &mut IncrementalDocument,
    id: ObjectId,
) -> Result<&mut Dictionary, PadesError> {
    update.opt_clone_object_to_new_document(id)?;
    Ok(update.new_document.get_object_mut(id)?.as_dict_mut()?)
}

/// The dictionary under `key` of `holder_id`, direct or an object of its own.
fn dictionary_under<'a>(
    update: &'a mut IncrementalDocument,
    holder_id: ObjectId,
    key: &[u8],
) -> Result<&'a mut Dictionary, PadesError> {
    let holder = new_version(update, holder_id)?;
    let own_id = holder.get(key).and_then(Object::as_reference).ok();
    match own_id {
        Some(id) => new_version(update, id),
        None => dictionary_in(new_version(update, holder_id)?, key),
    }
}

/// The direct dictionary under `key`. It is new when the key has no value.
fn dictionary_in<'a>(
    holder: &'a mut Dictionary,
    key: &[u8],
) -> Result<&'a mut Dictionary, PadesError> {
    if holder.get(key).map_or(true, Object::is_null) {
        holder.set(key, Dictionary::new());
    }
    Ok(holder.get_mut(key)?.as_dict_mut()?)
}

/// Adds `item` to the array under `key`. Gives the number of the array when
/// it is an object of its own: the caller extends that one.
fn add_reference(
    holder: &mut Dictionary,
    key: &[u8],
    item: ObjectId,
) -> Result<Option<ObjectId>, PadesError> {
    if let Ok(array_id) = holder.get(key).and_then(Object::as_reference) {
        return Ok(Some(array_id));
    }
    if holder.get(key).map_or(true, Object::is_null) {
        holder.set(key, Vec::<Object>::new());
    }
    holder.get_mut(key)?.as_array_mut()?.push(item.into());
    Ok(None)
}

fn extend_array(
    update: &mut IncrementalDocument,
    array_id: ObjectId,
    item: ObjectId,
) -> Result<(), PadesError> {
    update.opt_clone_object_to_new_document(array_id)?;
    let array = update.new_document.get_object_mut(array_id)?;
    array.as_array_mut()?.push(item.into());
    Ok(())
}

/// Finds the place of the signature in the new part of `file` and writes the
/// real `/ByteRange`: everything except `/Contents`.
fn set_byte_range(
    mut file: Vec<u8>,
    old_length: usize,
    signature_id: ObjectId,
    room: usize,
) -> Result<Prepared, PadesError> {
    const NOT_FOUND: PadesError = PadesError::Structure("the new signature is not in the file");
    // The offsets of lopdf have 32 bits.
    if u32::try_from(file.len()).is_err() {
        return Err(PadesError::Structure("it is larger than 4 GB"));
    }
    let header = format!("\n{} {} obj\n", signature_id.0, signature_id.1);
    let object =
        old_length + last_position(&file[old_length..], header.as_bytes()).ok_or(NOT_FOUND)?;
    let contents_key = b"/Contents<";
    let contents_start = object
        + first_position(&file[object..], contents_key).ok_or(NOT_FOUND)?
        + contents_key.len()
        - 1;
    let contents = contents_start..contents_start + 2 * room + 2;
    if file.get(contents.end - 1) != Some(&b'>') {
        return Err(NOT_FOUND);
    }

    let empty = byte_range([
        0,
        OFFSET_PLACEHOLDER,
        OFFSET_PLACEHOLDER,
        OFFSET_PLACEHOLDER,
    ]);
    let place = object
        + first_position(&file[object..contents.start], empty.as_bytes()).ok_or(NOT_FOUND)?;
    let after = file.len() - contents.end;
    let real = byte_range([0, contents.start as i64, contents.end as i64, after as i64]);
    let real = format!("{real:<width$}", width = empty.len());
    file[place..place + empty.len()].copy_from_slice(real.as_bytes());
    Ok(Prepared {
        bytes: file,
        contents,
    })
}

fn byte_range([a, b, c, d]: [i64; 4]) -> String {
    format!("/ByteRange[{a} {b} {c} {d}]")
}

fn first_position(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

fn last_position(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).rposition(|w| w == needle)
}
