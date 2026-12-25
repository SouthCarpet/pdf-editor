//! Oracle: ISO 32000-1, 7.8.3 (inherited resources), 8.9.7 (inline images),
//! 8.10 (form objects), 9.3.6 (render mode 3) and 9.4.3 (text operators);
//! and plan 177 A4, controller call 11: an image page has no text that a
//! reader can select and at least one picture.
use super::*;
use lopdf::{dictionary, Stream};

/// The word TEST as a picture of 417 by 208 pixels.
const WORD: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/images/word_test.png"
);

/// One page of a test document. The names `Im0` (the word TEST), `Fm0` (a
/// form that draws it) and `F1` (Helvetica) are in its resources.
pub(crate) struct Page {
    content: Vec<u8>,
    own_resources: bool,
    entries: Dictionary,
}

pub(crate) fn page(content: impl AsRef<[u8]>) -> Page {
    Page {
        content: content.as_ref().to_vec(),
        own_resources: true,
        entries: dictionary! {
            "MediaBox" => vec![0.into(), 0.into(), 600.into(), 800.into()],
        },
    }
}

/// A scan: one picture with a word, 104 by 52 points, and nothing else.
pub(crate) fn scan() -> Page {
    page("q 104 0 0 52 90 400 cm /Im0 Do Q")
}

pub(crate) fn text_page() -> Page {
    page("BT /F1 24 Tf 90 700 Td (typed words) Tj ET")
}

impl Page {
    pub(crate) fn with(mut self, key: &str, value: impl Into<Object>) -> Page {
        self.entries.set(key, value.into());
        self
    }

    fn with_resources_of_its_parent(mut self) -> Page {
        self.own_resources = false;
        self
    }
}

fn add_picture(doc: &mut Document) -> ObjectId {
    let word = image::open(WORD).unwrap().to_luma8();
    let mut picture = Stream::new(
        dictionary! {
            "Type" => "XObject",
            "Subtype" => "Image",
            "Width" => i64::from(word.width()),
            "Height" => i64::from(word.height()),
            "ColorSpace" => "DeviceGray",
            "BitsPerComponent" => 8,
        },
        word.into_raw(),
    );
    picture.compress().unwrap();
    doc.add_object(picture)
}

fn add_form(doc: &mut Document, content: &str, resources: Option<Dictionary>) -> ObjectId {
    let mut entries = dictionary! {
        "Type" => "XObject",
        "Subtype" => "Form",
        "BBox" => vec![0.into(), 0.into(), 600.into(), 800.into()],
    };
    if let Some(resources) = resources {
        entries.set("Resources", resources);
    }
    doc.add_object(Stream::new(entries, content.as_bytes().to_vec()))
}

pub(crate) fn document(pages: Vec<Page>) -> Document {
    let mut doc = Document::with_version("1.7");
    let picture = add_picture(&mut doc);
    let font = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica",
        "Encoding" => "WinAnsiEncoding",
    });
    let drawing_form = add_form(
        &mut doc,
        "q 417 0 0 208 90 400 cm /Inner Do Q",
        Some(dictionary! { "XObject" => dictionary! { "Inner" => picture } }),
    );
    let plain_form = add_form(&mut doc, "q 417 0 0 208 90 400 cm /Im0 Do Q", None);
    let text_form = add_form(&mut doc, "BT /F1 12 Tf (words) Tj ET", None);
    let own_form = add_form(&mut doc, "/Fm3 Do", None);
    let resources = dictionary! {
        "Font" => dictionary! { "F1" => font },
        "XObject" => dictionary! {
            "Im0" => picture,
            "Fm0" => drawing_form,
            "Fm1" => plain_form,
            "Fm2" => text_form,
            "Fm3" => own_form,
        },
    };
    let pages_id = doc.new_object_id();
    let count = pages.len() as i64;
    let mut kids = Vec::new();
    for page in pages {
        let content = doc.add_object(Stream::new(dictionary! {}, page.content));
        let mut entries = page.entries;
        entries.set("Type", "Page");
        entries.set("Parent", pages_id);
        entries.set("Contents", content);
        if page.own_resources {
            entries.set("Resources", resources.clone());
        }
        kids.push(doc.add_object(entries).into());
    }
    let tree = dictionary! {
        "Type" => "Pages", "Kids" => kids, "Count" => count, "Resources" => resources,
    };
    doc.objects.insert(pages_id, tree.into());
    let catalog = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
    doc.trailer.set("Root", catalog);
    doc
}

fn is_image(page: Page) -> bool {
    image_pages(&document(vec![page])) == [0]
}

/// N8: a page that is an image.
#[test]
fn n8_a_page_with_a_picture_and_no_text_is_an_image() {
    let inline_image = b"q 9 0 0 9 0 0 cm BI /W 2 /H 2 /BPC 8 /CS /G ID \x00 EI\xff(\x01 EI Q";
    let cases = [
        ("a scan", scan()),
        // The rule of the plan has no size. OCR of such a page does no harm.
        ("a small logo", page("q 20 0 0 10 90 700 cm /Im0 Do Q")),
        ("lines and a picture", page("0 0 m 9 9 l S /Im0 Do")),
        ("an inline image", page(inline_image)),
        ("a picture inside a form", page("/Fm0 Do")),
        ("a form with the names of its page", page("/Fm1 Do")),
        ("a form that draws itself", page("/Fm3 Do /Im0 Do")),
        ("a name with an escape", page("/Im#30 Do")),
        ("a text of spaces", page("BT /F1 12 Tf (  ) Tj ET /Im0 Do")),
        ("a text that is not drawn", page("(words) pop /Im0 Do")),
        ("a comment", page("% BT (words) Tj ET\n/Im0 Do")),
        ("inherited resources", scan().with_resources_of_its_parent()),
    ];
    for (name, page) in cases {
        assert!(is_image(page), "{name}");
    }
}

/// N8: a page that is no image.
#[test]
fn n8_a_page_with_text_or_with_no_picture_is_no_image() {
    let cases = [
        ("a blank page", page("")),
        ("lines only", page("0 0 m 600 800 l S 9 9 90 90 re f")),
        ("a page with text", text_page()),
        (
            "a picture with a caption",
            page("/Im0 Do BT /F1 9 Tf (Figure 1) Tj ET"),
        ),
        (
            "invisible text over a scan",
            page("/Im0 Do BT 3 Tr /F1 9 Tf (words) Tj ET"),
        ),
        (
            "text in an array",
            page("/Im0 Do BT [(wo) -20 (rds)] TJ ET"),
        ),
        ("text in hex", page("/Im0 Do BT <0041> Tj ET")),
        ("a nested string", page("/Im0 Do BT ((a)\\)) ' ET")),
        ("text inside a form", page("/Im0 Do /Fm2 Do")),
        (
            "text after an inline image",
            page("BI /W 1 /H 1 /BPC 8 /CS /G ID \x01 EI BT (words) Tj ET"),
        ),
        ("a name with no object", page("/Gone Do")),
        (
            "text with inherited resources",
            text_page().with_resources_of_its_parent(),
        ),
    ];
    for (name, page) in cases {
        assert!(!is_image(page), "{name}");
    }
}

/// N8: the rule looks at the page. In a long text document the average of
/// the document says "no scan", and the scanned page is still found.
#[test]
fn n8_a_scanned_page_inside_a_text_document_is_an_image() {
    let doc = document(vec![text_page(), text_page(), scan(), text_page(), scan()]);

    assert_eq!(image_pages(&doc), [2, 4]);
}

#[test]
fn a_page_with_an_ocr_layer_with_no_word_is_not_offered_again() {
    let mut doc = document(vec![scan()]);
    let page_id = doc.get_pages()[&1];
    let layer = doc.add_object(Stream::new(
        dictionary! { "AnimusOcrLayer" => true },
        vec![],
    ));
    let page = doc.get_object_mut(page_id).unwrap().as_dict_mut().unwrap();
    let content = page.get(b"Contents").unwrap().clone();
    page.set("Contents", vec![content, layer.into()]);

    assert!(image_pages(&doc).is_empty());
}

/// A content stream that ends in the middle of a string, a name or an inline
/// image is read to its end and stops there.
#[test]
fn damaged_content_ends_the_scan() {
    for content in [
        "(",
        "(\\",
        "<",
        "/",
        "/#",
        "/#4",
        "Do",
        "BI",
        "BI ID ",
        "BI ID  EI",
    ] {
        let image = content.starts_with("BI");
        assert_eq!(is_image(page(content)), image, "{content}");
    }
}
