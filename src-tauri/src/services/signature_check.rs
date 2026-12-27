//! What the signatures of a PDF say about the file (plan 177 A5, controller
//! calls 22 to 26), and whether a save may replace that file.
//!
//! The app checks the structure (ISO 32000-1, 12.8.1): `/ByteRange` starts
//! at the first byte and leaves out exactly the `/Contents` of the same
//! signature. Windows checks the CMS (`cms`): the digest of the bytes and the
//! signature over it, with the certificate inside. Nobody checks who signed,
//! the chain of the certificate or its revocation.
//!
//! An error is never an answer: what the app cannot check is `CannotCheck`,
//! not `Unchanged` and not `Changed`.
mod cms;
mod scan;

use crate::services::pdf_guard::load_guarded_objects;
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

impl SignatureState {
    /// True when no signature is broken, so a save would break one.
    fn is_right(self) -> bool {
        matches!(self, Self::Unchanged | Self::AddedAfter)
    }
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
    let bytes = std::fs::read(path)?;
    let document = load_guarded_objects(&bytes, path).ok();
    match document.filter(|document| !document.is_encrypted()) {
        Some(document) => Ok(state_of(&document, &bytes)),
        None => {
            let is_signed = is_pdf(&bytes) && scan::scan(&bytes[..])?.signature;
            Ok(is_signed.then_some(SignatureState::CannotCheck))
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
    let state = signature_state(target)?;
    Ok(state.is_some_and(|state| state.is_right() || !is_own_copy))
}

/// Readers accept a header in the first 1024 bytes. A text that quotes a
/// signature has none.
fn is_pdf(bytes: &[u8]) -> bool {
    let start = &bytes[..bytes.len().min(1024)];
    start.windows(5).any(|window| window == b"%PDF-")
}

/// The state of the file with these bytes, which `document` was read from.
pub(crate) fn state_of(document: &Document, bytes: &[u8]) -> Option<SignatureState> {
    let answers = answers(document, bytes);
    if answers.is_empty() {
        // The flag says that a signature is there, and the app finds none.
        return is_append_only(document).then_some(SignatureState::CannotCheck);
    }
    if document.was_encrypted() {
        return Some(SignatureState::CannotCheck);
    }
    Some(one_state(&answers, bytes))
}

/// True when a signature of the file is broken or cannot be checked. A new
/// signature on such a file cannot make it right again.
pub(crate) fn has_doubtful_signature(document: &Document, bytes: &[u8]) -> bool {
    let mut answers = answers(document, bytes).into_iter();
    answers.any(|answer| matches!(answer, Answer::Changed | Answer::CannotCheck))
}

/// True when one signature is right and covers the whole file. This says
/// nothing about the other ones.
pub(crate) fn is_covered(document: &Document, bytes: &[u8]) -> bool {
    let mut answers = answers(document, bytes).into_iter();
    answers.any(|answer| matches!(answer, Answer::Right { end } if is_end(bytes, end)))
}

fn answers(document: &Document, bytes: &[u8]) -> Vec<Answer> {
    let signatures = signatures_in(document).into_iter();
    signatures
        .map(|signature| check(signature, document, bytes))
        .collect()
}

/// Controller call 25: one signature that is wrong decides, then one that
/// cannot be checked, then the part of the file that the signatures cover.
fn one_state(answers: &[Answer], bytes: &[u8]) -> SignatureState {
    if answers.contains(&Answer::Changed) {
        return SignatureState::Changed;
    }
    if answers.contains(&Answer::CannotCheck) {
        return SignatureState::CannotCheck;
    }
    let ends = answers.iter().filter_map(|answer| match answer {
        Answer::Right { end } => Some(*end),
        _ => None,
    });
    match ends.max() {
        Some(end) if is_end(bytes, end) => SignatureState::Unchanged,
        Some(_) => SignatureState::AddedAfter,
        None => SignatureState::CannotCheck,
    }
}

/// True when nothing but white space comes after `end`.
fn is_end(bytes: &[u8], end: usize) -> bool {
    bytes[end..].iter().all(|byte| is_white_space(*byte))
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
    let format = signature
        .get_deref(b"SubFilter", document)
        .and_then(Object::as_name)
        .unwrap_or_default();
    if format == TIME_STAMP {
        return Answer::TimeStamp;
    }
    if !DETACHED_CMS.contains(&format) {
        return Answer::CannotCheck;
    }
    match cms::check(contents, [&bytes[before], &bytes[after.clone()]]) {
        CmsAnswer::Right => Answer::Right { end: after.end },
        CmsAnswer::Wrong => Answer::Changed,
        CmsAnswer::Unknown => Answer::CannotCheck,
    }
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
