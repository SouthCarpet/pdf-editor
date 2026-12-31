//! What the signatures of a PDF say about the file (plan 177 A5, controller
//! calls 22 to 26), and whether a save may replace that file.
//!
//! The app checks the structure (ISO 32000-1, 12.8.1): `/ByteRange` starts
//! at the first byte and leaves out exactly the `/Contents` of the same
//! signature. Windows checks the CMS (`cms`): the digest of the bytes and the
//! signature over it, with the certificate inside. Nobody checks who signed,
//! the chain of the certificate or its revocation.
//!
//! Only a signature that a field of the form uses says which part of the file
//! is covered (`fields`). Anybody can add a dictionary with a right signature
//! to a file, and no reader shows it.
//!
//! An error is never an answer: what the app cannot check is `CannotCheck`,
//! not `Unchanged` and not `Changed`.
mod cms;
mod fields;
mod scan;

use crate::services::pdf_guard::{load_guarded_objects, MOST_AFTER_THE_END};
use cms::CmsAnswer;
use lopdf::{Dictionary, Document, Object};
use serde::Serialize;
use std::fs::File;
use std::io;
use std::path::Path;

/// The one answer for a file that holds a signature.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum SignatureState {
    /// The last signature covers the whole file.
    Unchanged,
    /// Each signature is right, and the file holds more than they cover.
    AddedAfter,
    /// The signed bytes are not the bytes of the file.
    Changed,
    CannotCheck,
}

/// `/SigFlags` bit 2 (table 219): the file may only be changed by an append,
/// because a signature covers it. Bit 1 says only that a field exists.
const APPEND_ONLY: i64 = 2;

/// The formats that `cms` can check.
const DETACHED_CMS: [&[u8]; 2] = [b"adbe.pkcs7.detached", b"ETSI.CAdES.detached"];
/// A document time stamp (ISO 32000-2, 12.8.5).
const TIME_STAMP: &[u8] = b"ETSI.RFC3161";

/// The state of the file at `path`. `None` when it holds no signature. An
/// error when it cannot be read from the disk.
pub fn signature_state(path: &Path) -> io::Result<Option<SignatureState>> {
    Ok(read(path)?.state)
}

/// What the app knows about the signatures of one file.
struct Reading {
    state: Option<SignatureState>,
    /// Each signature is right, also one that no field uses, so a save would
    /// break one.
    is_right: bool,
}

fn read(path: &Path) -> io::Result<Reading> {
    let bytes = std::fs::read(path)?;
    let document = load_guarded_objects(&bytes, path).ok();
    match document {
        Some(document) => Ok(Reading {
            state: state_of(&document, &bytes),
            is_right: has_only_right_signatures(&document, &bytes),
        }),
        None => {
            let is_signed = is_pdf(&bytes) && scan::scan(&bytes[..])?.signature;
            Ok(Reading {
                state: is_signed.then_some(SignatureState::CannotCheck),
                is_right: false,
            })
        }
    }
}

/// True when a save must not replace the file at `target`: it holds a
/// signature. `is_own_copy` says that the target is as the last save of this
/// document left it. Its signature is broken then, and the save goes on; a
/// signature that is right stays in every case.
///
/// The file is read in parts first, so a target with no signature is never in
/// memory as a whole.
pub fn is_kept(target: &Path, is_own_copy: bool) -> io::Result<bool> {
    let file = match File::open(target) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(error),
    };
    if !scan::scan(file)?.mark {
        return Ok(false);
    }
    let found = read(target)?;
    Ok(found.is_right || (found.state.is_some() && !is_own_copy))
}

/// Readers accept a header in the first 1024 bytes. A text that quotes a
/// signature has none.
fn is_pdf(bytes: &[u8]) -> bool {
    let start = &bytes[..bytes.len().min(1024)];
    start.windows(5).any(|window| window == b"%PDF-")
}

/// The state of the file with these bytes, which `document` was read from.
pub(crate) fn state_of(document: &Document, bytes: &[u8]) -> Option<SignatureState> {
    let found = signatures_of(document, bytes);
    if found.is_empty() {
        // The flag says that a signature is there, and the app finds none.
        return is_append_only(document).then_some(SignatureState::CannotCheck);
    }
    if document.was_encrypted() {
        return Some(SignatureState::CannotCheck);
    }
    Some(one_state(&found, bytes))
}

/// True when a signature of the file is broken or cannot be checked. A new
/// signature on such a file cannot make it right again.
pub(crate) fn has_doubtful_signature(document: &Document, bytes: &[u8]) -> bool {
    let mut found = signatures_of(document, bytes).into_iter();
    found.any(|signature| signature.is_doubtful())
}

fn has_only_right_signatures(document: &Document, bytes: &[u8]) -> bool {
    let found = signatures_of(document, bytes);
    let is_right = |signature: &Signature| matches!(signature.answer, Answer::Right { .. });
    !document.was_encrypted()
        && found.iter().any(is_right)
        && !found.iter().any(Signature::is_doubtful)
}

/// True when one signature of a field is right and covers the whole file.
/// This says nothing about the other ones.
pub(crate) fn is_covered(document: &Document, bytes: &[u8]) -> bool {
    let found = signatures_of(document, bytes);
    let mut ends = found.iter().filter_map(Signature::covered_end);
    ends.any(|end| is_end(bytes, end))
}

/// One signature of the file.
struct Signature {
    answer: Answer,
    /// It is the value of a signature field that the form lists.
    is_in_field: bool,
}

impl Signature {
    fn is_doubtful(&self) -> bool {
        matches!(self.answer, Answer::Changed | Answer::CannotCheck)
    }

    /// The end of the part that it covers, when a reader shows it.
    fn covered_end(&self) -> Option<usize> {
        match self.answer {
            Answer::Right { end } if self.is_in_field => Some(end),
            _ => None,
        }
    }
}

fn signatures_of(document: &Document, bytes: &[u8]) -> Vec<Signature> {
    let in_fields = fields::signatures(document);
    let signatures = signatures_in(document).into_iter();
    signatures
        .map(|signature| Signature {
            answer: check(signature, document, bytes),
            is_in_field: in_fields.contains(&std::ptr::from_ref(signature)),
        })
        .collect()
}

/// Controller call 25: one signature that is wrong decides, then one that
/// cannot be checked, then the part of the file that the signatures of the
/// fields cover.
fn one_state(found: &[Signature], bytes: &[u8]) -> SignatureState {
    let has = |answer: Answer| found.iter().any(|signature| signature.answer == answer);
    if has(Answer::Changed) {
        return SignatureState::Changed;
    }
    if has(Answer::CannotCheck) {
        return SignatureState::CannotCheck;
    }
    match found.iter().filter_map(Signature::covered_end).max() {
        Some(end) if is_end(bytes, end) => SignatureState::Unchanged,
        Some(_) => SignatureState::AddedAfter,
        None => SignatureState::CannotCheck,
    }
}

/// True when nothing but a little white space comes after `end`. Somebody
/// added a longer part after signing.
fn is_end(bytes: &[u8], end: usize) -> bool {
    let after = &bytes[end..];
    after.len() <= MOST_AFTER_THE_END && after.iter().all(|byte| is_white_space(*byte))
}

/// The white space of PDF (ISO 32000-1, table 1).
fn is_white_space(byte: u8) -> bool {
    matches!(byte, 0 | b'\t' | b'\n' | 0x0C | b'\r' | b' ')
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Answer {
    /// The signature is right for the bytes before `end`.
    Right {
        end: usize,
    },
    Changed,
    CannotCheck,
    /// A document time stamp whose place in the file is right. The app does
    /// not check its token. For the other signatures it is something that
    /// was added.
    TimeStamp,
}

fn check(signature: &Dictionary, document: &Document, bytes: &[u8]) -> Answer {
    let Some(contents) = contents_of(signature, document) else {
        return Answer::CannotCheck;
    };
    let [before, after] = match signed_parts(signature, document, contents, bytes) {
        Ok(parts) => parts,
        Err(answer) => return answer,
    };
    if is_time_stamp(signature, document) {
        return Answer::TimeStamp;
    }
    if !DETACHED_CMS.contains(&format_of(signature, document)) {
        return Answer::CannotCheck;
    }
    match cms::check(contents, [&bytes[before], &bytes[after.clone()]]) {
        CmsAnswer::Right => Answer::Right { end: after.end },
        CmsAnswer::Wrong => Answer::Changed,
        CmsAnswer::Unknown => Answer::CannotCheck,
    }
}

/// True for a time stamp of the document. Nobody signs with it.
pub(crate) fn is_time_stamp(signature: &Dictionary, document: &Document) -> bool {
    format_of(signature, document) == TIME_STAMP
}

fn format_of<'a>(signature: &'a Dictionary, document: &'a Document) -> &'a [u8] {
    signature
        .get_deref(b"SubFilter", document)
        .and_then(Object::as_name)
        .unwrap_or_default()
}

fn contents_of<'a>(signature: &'a Dictionary, document: &'a Document) -> Option<&'a [u8]> {
    let contents = signature.get_deref(b"Contents", document).ok()?;
    match contents {
        Object::String(bytes, lopdf::StringFormat::Hexadecimal) if !bytes.is_empty() => Some(bytes),
        _ => None,
    }
}

type Part = std::ops::Range<usize>;

/// The two parts of the file that the signature covers. An answer when they
/// are not the whole file up to their end without the own `/Contents`.
fn signed_parts(
    signature: &Dictionary,
    document: &Document,
    contents: &[u8],
    bytes: &[u8],
) -> Result<[Part; 2], Answer> {
    let parts = parts_of(signature, document).ok_or(Answer::CannotCheck)?;
    if parts.iter().any(|part| part.end > bytes.len()) {
        // A signed byte is not there any more.
        return Err(Answer::Changed);
    }
    let [before, after] = parts.as_slice() else {
        return Err(Answer::Changed);
    };
    let gap = &bytes[before.end..after.start];
    if before.start != 0 || !is_hexadecimal_string(gap, contents) {
        return Err(Answer::Changed);
    }
    Ok([before.clone(), after.clone()])
}

/// The parts that `/ByteRange` names, in the order of the file. `None` when
/// it is no list of such parts: a wrong count, a negative number, an overlap
/// or a step back.
fn parts_of(signature: &Dictionary, document: &Document) -> Option<Vec<Part>> {
    let range = signature.get_deref(b"ByteRange", document).ok()?;
    let numbers: Vec<usize> = range
        .as_array()
        .ok()?
        .iter()
        .map(|number| {
            let (_, number) = document.dereference(number).ok()?;
            usize::try_from(number.as_i64().ok()?).ok()
        })
        .collect::<Option<_>>()?;
    if numbers.len() < 4 || numbers.len() % 2 != 0 {
        return None;
    }
    let parts: Vec<Part> = numbers
        .chunks(2)
        .map(|part| Some(part[0]..part[0].checked_add(part[1])?))
        .collect::<Option<_>>()?;
    let is_in_order = parts.windows(2).all(|pair| pair[0].end <= pair[1].start);
    is_in_order.then_some(parts)
}

/// True when `text` is `<`, the hexadecimal digits of `value` and `>`, with
/// nothing else than white space between the digits.
fn is_hexadecimal_string(text: &[u8], value: &[u8]) -> bool {
    let Some(inside) = text
        .strip_prefix(b"<")
        .and_then(|text| text.strip_suffix(b">"))
    else {
        return false;
    };
    let mut digits = inside
        .iter()
        .filter(|byte| !is_white_space(**byte))
        .map(|byte| char::from(*byte).to_digit(16));
    let expected = value.iter().flat_map(|byte| [byte >> 4, byte & 0xF]);
    for digit in expected {
        // An odd count of digits ends with a zero that is not written.
        if digits.next().unwrap_or(Some(0)) != Some(u32::from(digit)) {
            return false;
        }
    }
    digits.next().is_none()
}

fn is_append_only(document: &Document) -> bool {
    let form = document
        .catalog()
        .and_then(|catalog| catalog.get_deref(b"AcroForm", document))
        .and_then(Object::as_dict);
    let flags = form.and_then(|form| form.get_deref(b"SigFlags", document)?.as_i64());
    flags.is_ok_and(|flags| flags & APPEND_ONLY != 0)
}

/// Each signature of the file, also one that no form lists: a dictionary with
/// a `/ByteRange`, and the value of a signature field that has none.
fn signatures_in(document: &Document) -> Vec<&Dictionary> {
    let mut found = Vec::new();
    for object in document.objects.values() {
        collect(object, document, &mut found);
    }
    found
}

/// Adds the signatures in `object`. An indirect value is an object of its
/// own, so the caller sees it too. `pdf_guard` bounds the depth.
fn collect<'a>(object: &'a Object, document: &Document, found: &mut Vec<&'a Dictionary>) {
    match object {
        Object::Dictionary(dictionary) => {
            if dictionary.has(b"ByteRange") || has_other_value(dictionary, document) {
                found.push(dictionary);
            }
            for (_, value) in dictionary {
                collect(value, document, found);
            }
        }
        Object::Array(items) => {
            for item in items {
                collect(item, document, found);
            }
        }
        _ => {}
    }
}

/// True for a signature field whose value has no `/ByteRange`. The field
/// takes the place of the signature then, and the check cannot read it.
fn has_other_value(field: &Dictionary, document: &Document) -> bool {
    let is_signature_field = field
        .get_deref(b"FT", document)
        .and_then(Object::as_name)
        .is_ok_and(|kind| kind == b"Sig");
    let Some(value) = field.get(b"V").ok().filter(|value| !value.is_null()) else {
        return false;
    };
    let value = document.dereference(value).map(|(_, value)| value);
    let has_range = value
        .and_then(Object::as_dict)
        .is_ok_and(|value| value.has(b"ByteRange"));
    is_signature_field && !has_range
}

#[cfg(test)]
#[path = "signature_check_tests.rs"]
mod tests;
