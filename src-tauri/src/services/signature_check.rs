//! Does a PDF hold a signature? (plan 177 A3 P4). The timed save never
//! writes into a signed file, because a rewrite breaks the signature.
use crate::services::pdf_guard::load_guarded;
use anyhow::{bail, Result};
use lopdf::{Dictionary, Document, Object};
use std::path::Path;

/// `/SigFlags` bit 2: the file may only be changed by an append, because a
/// signature covers it. Bit 1 says only that a signature field exists.
const APPEND_ONLY: i64 = 2;

/// True when the file at `path` holds a signature. An error when the file
/// cannot be read as a PDF: the caller must not take that for "not signed".
pub fn is_signed(path: &Path) -> Result<bool> {
    let doc = load_guarded(path)?;
    if doc.is_encrypted() {
        bail!("the PDF is encrypted, so its objects cannot be read");
    }
    Ok(is_append_only(&doc) || doc.objects.values().any(holds_signature))
}

fn is_append_only(doc: &Document) -> bool {
    let form = doc
        .catalog()
        .and_then(|catalog| catalog.get(b"AcroForm"))
        .and_then(|form| doc.dereference(form))
        .and_then(|(_, form)| form.as_dict());
    let flags = form.and_then(|form| form.get(b"SigFlags")?.as_i64());
    flags.is_ok_and(|flags| flags & APPEND_ONLY != 0)
}

/// True when `object`, or a value inside it, is a signature. An indirect
/// value is an object of its own, so the caller sees it too. The depth is
/// bounded by `pdf_guard`.
fn holds_signature(object: &Object) -> bool {
    match object {
        Object::Dictionary(dict) => is_signature(dict) || dict_holds_signature(dict),
        Object::Stream(stream) => dict_holds_signature(&stream.dict),
        Object::Array(items) => items.iter().any(holds_signature),
        _ => false,
    }
}

fn dict_holds_signature(dict: &Dictionary) -> bool {
    dict.iter().any(|(_, value)| holds_signature(value))
}

/// A signature dictionary (it has a `/ByteRange`), or a signature field that
/// has a value.
fn is_signature(dict: &Dictionary) -> bool {
    let is_signed_field = dict
        .get(b"FT")
        .and_then(Object::as_name)
        .is_ok_and(|kind| kind == b"Sig")
        && dict.get(b"V").is_ok_and(|value| !value.is_null());
    dict.has(b"ByteRange") || is_signed_field
}

#[cfg(test)]
#[path = "signature_check_tests.rs"]
mod tests;
