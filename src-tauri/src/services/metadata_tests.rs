//! The expected values come from PDF 32000-1 (14.3.2 and 14.3.3) and from the
//! rule at the head of `metadata.rs`.
use super::*;
use lopdf::dictionary;

const XMP: &str = r#"<x:xmpmeta><rdf:RDF><rdf:Description pdf:Producer="Old &amp; Co">
<dc:title><rdf:Alt><rdf:li xml:lang="x-default">Zmluva č. 5</rdf:li></rdf:Alt></dc:title>
<dc:creator><rdf:Seq><rdf:li>Jana</rdf:li><rdf:li>Peter</rdf:li></rdf:Seq></dc:creator>
<xmp:CreateDate>2026-12-28T10:15:00+01:00</xmp:CreateDate>
</rdf:Description></rdf:RDF></x:xmpmeta>"#;

fn xmp_stream(text: &str) -> Stream {
    let dict = dictionary! { "Type" => "Metadata", "Subtype" => "XML" };
    Stream::new(dict, text.as_bytes().to_vec())
}

fn document(info: Option<Dictionary>, xmp: Option<&str>) -> Document {
    let mut doc = Document::with_version("1.7");
    let mut catalog = dictionary! { "Type" => "Catalog" };
    if let Some(xmp) = xmp {
        let xmp = doc.add_object(xmp_stream(xmp));
        catalog.set("Metadata", xmp);
    }
    let root = doc.add_object(catalog);
    doc.trailer.set("Root", root);
    if let Some(info) = info {
        let info = doc.add_object(info);
        doc.trailer.set("Info", info);
    }
    doc
}

/// The text of `name` in `/Info`.
fn info(doc: &Document, name: &str) -> Option<String> {
    let info = doc.trailer.get_deref(b"Info", doc).ok()?.as_dict().ok()?;
    let value = info.get_deref(name.as_bytes(), doc).ok()?;
    Some(lopdf::decode_text_string(value).unwrap())
}

fn bytes(doc: &mut Document) -> Vec<u8> {
    let mut bytes = Vec::new();
    doc.save_to(&mut bytes).unwrap();
    bytes
}

fn holds(bytes: &[u8], part: &str) -> bool {
    bytes.windows(part.len()).any(|at| at == part.as_bytes())
}

/// Every field except those in `kept`.
fn all_but(kept: &[Field]) -> Vec<Field> {
    let all = Field::ALL.into_iter();
    all.filter(|field| !kept.contains(field)).collect()
}

#[test]
fn a_kept_field_stays_and_the_others_and_unknown_ones_go() {
    let old = dictionary! {
        "Title" => text_string("Zmluva č. 5"), "Author" => text_string("Jana"),
        "Company" => text_string("Secret Ltd"),
    };
    let mut doc = document(Some(old), None);

    remove(&mut doc, &all_but(&[Field::Title]));

    assert_eq!(info(&doc, "Title").as_deref(), Some("Zmluva č. 5"));
    assert_eq!(info(&doc, "Author"), None);
    let bytes = bytes(&mut doc);
    assert!(!holds(&bytes, "Jana"));
    assert!(!holds(&bytes, "Secret Ltd"));
}

#[test]
fn a_value_in_an_object_of_its_own_goes_from_the_file() {
    let mut doc = document(None, None);
    let author = doc.add_object(text_string("Jana"));
    let old = doc.add_object(dictionary! { "Author" => author });
    doc.trailer.set("Info", old);

    remove(&mut doc, &[Field::Author]);

    assert!(!doc.trailer.has(b"Info"));
    assert!(!holds(&bytes(&mut doc), "Jana"));
}

#[test]
fn a_kept_field_that_stands_only_in_the_xmp_moves_to_info() {
    let mut doc = document(None, Some(XMP));

    remove(
        &mut doc,
        &all_but(&[
            Field::Title,
            Field::Author,
            Field::Producer,
            Field::CreationDate,
        ]),
    );

    assert_eq!(info(&doc, "Title").as_deref(), Some("Zmluva č. 5"));
    assert_eq!(info(&doc, "Author").as_deref(), Some("Jana, Peter"));
    assert_eq!(info(&doc, "Producer").as_deref(), Some("Old & Co"));
    let created = info(&doc, "CreationDate");
    assert_eq!(created.as_deref(), Some("D:20261228101500+01'00'"));
    assert!(!holds(&bytes(&mut doc), "xmpmeta"));
}

#[test]
fn info_wins_over_the_xmp() {
    let old = dictionary! { "Title" => text_string("New name") };
    let mut doc = document(Some(old), Some(XMP));

    remove(&mut doc, &[Field::Author]);

    assert_eq!(info(&doc, "Title").as_deref(), Some("New name"));
}

#[test]
fn the_xmp_of_a_page_and_of_a_nested_dictionary_goes() {
    let mut doc = document(None, None);
    let page = doc.add_object(xmp_stream("page author Jana"));
    let nested = doc.add_object(xmp_stream("picture author Peter"));
    let holder = doc.add_object(dictionary! {
        "Metadata" => page, "Inner" => vec![Object::from(dictionary! { "Metadata" => nested })],
    });
    let root = doc.trailer.get(b"Root").unwrap().as_reference().unwrap();
    doc.get_dictionary_mut(root).unwrap().set("Holder", holder);

    remove(&mut doc, &[Field::Title]);

    let holder = doc.get_dictionary(holder).unwrap();
    assert!(!holder.has(b"Metadata"));
    let bytes = bytes(&mut doc);
    assert!(!holds(&bytes, "Jana"));
    assert!(!holds(&bytes, "Peter"));
}

#[test]
fn nothing_chosen_changes_nothing() {
    let old = dictionary! { "Company" => text_string("Own Ltd") };
    let mut doc = document(Some(old), Some(XMP));

    remove(&mut doc, &[]);

    assert_eq!(info(&doc, "Company").as_deref(), Some("Own Ltd"));
    assert!(doc.catalog().unwrap().has(b"Metadata"));
}

#[test]
fn a_file_with_no_metadata_works() {
    let mut doc = document(None, None);

    remove(&mut doc, &Field::ALL);

    assert!(!doc.trailer.has(b"Info"));
    assert!(doc.catalog().is_ok());
}
