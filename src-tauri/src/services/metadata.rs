//! Removes the metadata that the user chose from a document.
//!
//! The rule: after a run with at least one chosen field, `/Info` holds only the
//! known fields that stay, and no XMP is left in the file. An XMP repeats the
//! fields under other names and keeps a history, so a kept field that stands
//! only there moves to `/Info` first.
use lopdf::{text_string, Dictionary, Document, Object, ObjectId, Stream};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum MetadataField {
    Title,
    Author,
    Subject,
    Keywords,
    Creator,
    Producer,
    CreationDate,
    ModDate,
}

use MetadataField as Field;

impl Field {
    pub const ALL: [Field; 8] = [
        Field::Title,
        Field::Author,
        Field::Subject,
        Field::Keywords,
        Field::Creator,
        Field::Producer,
        Field::CreationDate,
        Field::ModDate,
    ];

    /// The name in `/Info` and the name in an XMP (PDF 32000-1, 14.3.3, and
    /// the XMP specification, part 1).
    fn names(self) -> (&'static str, &'static str) {
        match self {
            Field::Title => ("Title", "dc:title"),
            Field::Author => ("Author", "dc:creator"),
            Field::Subject => ("Subject", "dc:description"),
            Field::Keywords => ("Keywords", "pdf:Keywords"),
            Field::Creator => ("Creator", "xmp:CreatorTool"),
            Field::Producer => ("Producer", "pdf:Producer"),
            Field::CreationDate => ("CreationDate", "xmp:CreateDate"),
            Field::ModDate => ("ModDate", "xmp:ModifyDate"),
        }
    }

    fn is_date(self) -> bool {
        matches!(self, Field::CreationDate | Field::ModDate)
    }

    /// The value of this field in the text of an XMP, as `/Info` writes it.
    fn in_xmp(self, xmp: &str) -> Option<Object> {
        let value = xmp_value(xmp, self.names().1)?;
        if self.is_date() {
            return pdf_date(&value).map(Object::string_literal);
        }
        Some(text_string(&value))
    }
}

/// Removes `fields`. Nothing chosen: the document stays as it is.
pub fn remove(doc: &mut Document, fields: &[Field]) {
    if fields.is_empty() {
        return;
    }
    let info = kept_info(doc, fields);
    doc.trailer.remove(b"Info");
    if !info.is_empty() {
        let info = doc.add_object(info);
        doc.trailer.set("Info", info);
    }
    remove_xmp(doc);
    // The old `/Info` and what only it used would stay in the file.
    doc.prune_objects();
}

fn kept_info(doc: &Document, removed: &[Field]) -> Dictionary {
    let old = doc.trailer.get_deref(b"Info", doc);
    let old = old.and_then(Object::as_dict).ok();
    let xmp = document_xmp(doc);
    let mut info = Dictionary::new();
    for field in Field::ALL.iter().filter(|field| !removed.contains(field)) {
        let name = field.names().0;
        let value = old.and_then(|old| old.get_deref(name.as_bytes(), doc).ok().cloned());
        let value = value.or_else(|| field.in_xmp(xmp.as_deref()?));
        if let Some(value) = value {
            info.set(name, value);
        }
    }
    info
}

/// The XMP of the document as text. Empty parts and other encodings give what
/// is readable.
fn document_xmp(doc: &Document) -> Option<String> {
    let catalog = doc.catalog().ok()?;
    let stream = catalog.get_deref(b"Metadata", doc).ok()?.as_stream().ok()?;
    let plain = stream.decompressed_content().ok();
    let bytes = plain.as_ref().unwrap_or(&stream.content);
    Some(String::from_utf8_lossy(bytes).into_owned())
}

/// The text of the element or of the attribute `name`. A list (`rdf:Seq`,
/// `rdf:Alt`) gives its entries with a comma between them.
fn xmp_value(xmp: &str, name: &str) -> Option<String> {
    let value = element_text(xmp, name).or_else(|| attribute(xmp, name))?;
    Some(value).filter(|value| !value.is_empty())
}

fn element_text(xmp: &str, name: &str) -> Option<String> {
    let (_, rest) = xmp.split_once(&format!("<{name}>"))?;
    let (inside, _) = rest.split_once(&format!("</{name}>"))?;
    // Each part after a `<` starts with the tag; its text follows the `>`.
    let texts = inside.split('<').map(|part| match part.split_once('>') {
        Some((_, text)) => text.trim(),
        None => part.trim(),
    });
    let texts: Vec<&str> = texts.filter(|text| !text.is_empty()).collect();
    Some(plain(&texts.join(", ")))
}

fn attribute(xmp: &str, name: &str) -> Option<String> {
    let (_, rest) = xmp.split_once(&format!("{name}="))?;
    let quote = rest.chars().next().filter(|c| matches!(c, '"' | '\''))?;
    let (value, _) = rest[1..].split_once(quote)?;
    Some(plain(value.trim()))
}

/// The five entities of XML. `&amp;` is the last one, so a text is read once.
fn plain(text: &str) -> String {
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

/// `2026-12-28T10:15:00+01:00` as `D:20261228101500+01'00'`.
fn pdf_date(xmp: &str) -> Option<String> {
    let date = chrono::DateTime::parse_from_rfc3339(xmp).ok()?;
    let zone = date.format("%:z").to_string().replace(':', "'");
    Some(format!("D:{}{zone}'", date.format("%Y%m%d%H%M%S")))
}

/// Takes the XMP of the document, of each page and of each picture and font.
fn remove_xmp(doc: &mut Document) {
    let is_xmp = |object: &Object| {
        let stream = object.as_stream().ok();
        stream.is_some_and(|stream| stream.dict.has_type(b"Metadata"))
    };
    let xmp = doc.objects.iter().filter(|(_, object)| is_xmp(object));
    let xmp: Vec<ObjectId> = xmp.map(|(id, _)| *id).collect();
    for id in xmp {
        doc.objects.remove(&id);
    }
    doc.objects.values_mut().for_each(forget_xmp);
}

fn forget_xmp(object: &mut Object) {
    match object {
        Object::Dictionary(dict) | Object::Stream(Stream { dict, .. }) => {
            dict.remove(b"Metadata");
            dict.iter_mut().for_each(|(_, value)| forget_xmp(value));
        }
        Object::Array(items) => items.iter_mut().for_each(forget_xmp),
        _ => {}
    }
}

#[cfg(test)]
#[path = "metadata_tests.rs"]
mod tests;
