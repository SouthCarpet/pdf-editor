//! Plan 177 A6, fix round 1, F4: "the option takes the form out: the fields,
//! their boxes on the pages, their values, looks and actions, the XFA copy,
//! and the objects that only they used. Nothing of a value stays in the
//! unpacked file. Comments, links and other items stay."
//!
//! Each text that begins with `SECRET` is written in a field, and each one with
//! `KEPT` is something else in the same file. The places of a value come from
//! ISO 32000-1, clauses 12.6.4.16 (scripts), 12.7 (forms), 12.8 (signatures)
//! and 14.7 (tags).
use super::option_proof_tests::{optimize, page_dict, page_ids, pages, real_test, Desk};
use super::removed_page_tests::{unpacked, unpacked_bytes, words, words_in, Held};
use crate::commands::optimize::OptimizeOptions;
use crate::pipeline::dag::NodeKind;
use crate::services::flatten::paper_tests::Paper;
use crate::services::kept_pages::Whole;
use crate::services::pdf_guard::load_guarded;
use lopdf::{dictionary, Dictionary, Document, Object, Stream, StringFormat};
use std::path::Path;

fn text(value: &str) -> Object {
    Object::string_literal(value)
}

/// `value` as Acrobat writes it for letters that PDFDocEncoding has not.
fn wide(value: &str) -> Object {
    let units = value.encode_utf16().flat_map(u16::to_be_bytes);
    let bytes = [0xFE, 0xFF].into_iter().chain(units).collect();
    Object::String(bytes, StringFormat::Hexadecimal)
}

/// Two pages with a comment, a highlight, a link, and a form.
struct Form {
    doc: Document,
    form: Dictionary,
    fields: Vec<Object>,
    catalog: Dictionary,
}

impl Form {
    fn new() -> Self {
        let doc = pages(&[
            (300, 200, "BT (KEPT-text-1) Tj ET"),
            (300, 200, "BT (KEPT-text-2) Tj ET"),
        ]);
        let first = page_ids(&doc)[0];
        let rect = || vec![200.into(), 10.into(), 220.into(), 30.into()];
        let items = [
            dictionary! { "Type" => "Annot", "Subtype" => "Text", "Rect" => rect(), "P" => first,
            "Contents" => text("KEPT-comment") },
            dictionary! { "Type" => "Annot", "Subtype" => "Highlight", "Rect" => rect(),
            "QuadPoints" => vec![200.into(), 30.into(), 220.into(), 30.into(), 200.into(), 10.into(), 220.into(), 10.into()],
            "Contents" => text("KEPT-highlight") },
            dictionary! { "Type" => "Annot", "Subtype" => "Link", "Rect" => rect(),
            "A" => dictionary! { "S" => "URI", "URI" => text("https://example.org/KEPT-link") } },
        ];
        let mut form = Self {
            doc,
            form: Dictionary::new(),
            fields: Vec::new(),
            catalog: Dictionary::new(),
        };
        for item in items {
            form.show(1, item);
        }
        form
    }

    fn page(&mut self, page: u32) -> &mut Dictionary {
        let id = page_ids(&self.doc)[page as usize - 1];
        self.doc.get_dictionary_mut(id).unwrap()
    }

    fn item(&mut self, item: impl Into<Object>) -> Object {
        self.doc.add_object(item).into()
    }

    fn stream(&mut self, content: &str) -> Object {
        self.item(Stream::new(dictionary! {}, content.into()))
    }

    /// Puts `item` on `page` and gives its reference.
    fn show(&mut self, page: u32, item: Dictionary) -> Object {
        let item = self.item(item);
        let mut list = match self.page(page).get(b"Annots") {
            Ok(list) => list.as_array().unwrap().clone(),
            Err(_) => Vec::new(),
        };
        list.push(item.clone());
        self.page(page).set("Annots", list);
        item
    }

    fn look(&mut self, value: &str) -> Dictionary {
        let look = Stream::new(
            dictionary! { "Type" => "XObject", "Subtype" => "Form",
            "BBox" => vec![0.into(), 0.into(), 90.into(), 20.into()] },
            format!("/Tx BMC BT ({value}) Tj ET EMC").into_bytes(),
        );
        dictionary! { "N" => self.item(look) }
    }

    /// The box of a field, with a look and with `keys`.
    fn widget(&mut self, look: &str, keys: Dictionary) -> Dictionary {
        let look = self.look(look);
        let mut widget = dictionary! { "Type" => "Annot", "Subtype" => "Widget", "AP" => look,
        "Rect" => vec![10.into(), 100.into(), 100.into(), 120.into()] };
        widget.extend(&keys);
        widget
    }

    /// A field that is one with its box, on page 1.
    fn field(&mut self, keys: Dictionary) -> Object {
        let widget = self.widget("SECRET-look", keys);
        let field = self.show(1, widget);
        self.fields.push(field.clone());
        field
    }

    fn finish(mut self) -> Document {
        if !self.fields.is_empty() {
            self.form.set("Fields", self.fields.clone());
        }
        if !self.form.is_empty() {
            self.catalog.set("AcroForm", self.form.clone());
        }
        let keys = self.catalog.clone();
        self.doc.catalog_mut().unwrap().extend(&keys);
        self.doc
    }
}

fn text_field(form: &mut Form) {
    form.field(
        dictionary! { "FT" => "Tx", "T" => text("SECRET-name"), "Ff" => 1 << 12,
        "V" => text("SECRET-line-1\nSECRET-line-2"), "DV" => text("SECRET-before"),
        "RV" => text("<body><p>SECRET-rich</p></body>"), "TU" => text("SECRET-hint") },
    );
}

fn choice(form: &mut Form) {
    form.field(dictionary! { "FT" => "Ch", "T" => text("choice"),
    "Opt" => vec![text("SECRET-one"), vec![text("SECRET-2"), text("SECRET-two")].into()],
    "V" => text("SECRET-two"), "I" => vec![1.into()] });
}

fn check_box(form: &mut Form) {
    let states = dictionary! { "SECRET-on" => form.stream("SECRET-tick"),
    "Off" => form.stream("SECRET-empty") };
    form.field(
        dictionary! { "FT" => "Btn", "T" => text("box"), "V" => "SECRET-on",
        "AS" => "SECRET-on", "AP" => dictionary! { "N" => states },
        "MK" => dictionary! { "CA" => text("SECRET-caption") } },
    );
}

fn radio_group(form: &mut Form) {
    let group = form.doc.new_object_id();
    let boxes = [("SECRET-a", 1), ("SECRET-b", 2)].map(|(state, page)| {
        let widget = form.widget(state, dictionary! { "Parent" => group, "AS" => state });
        form.show(page, widget)
    });
    let field = dictionary! { "FT" => "Btn", "Ff" => 1 << 15, "T" => text("group"),
    "V" => "SECRET-b", "Opt" => vec![text("SECRET-first"), text("SECRET-second")],
    "Kids" => boxes.to_vec() };
    form.doc.set_object(group, field);
    form.fields.push(group.into());
}

fn password_field(form: &mut Form) {
    form.field(
        dictionary! { "FT" => "Tx", "Ff" => 1 << 13, "T" => text("pin"),
        "V" => wide("SECRET-heslo-ž") },
    );
}

/// Three levels, and the value stands in the highest one.
fn nested_field(form: &mut Form) {
    let [top, middle] = [(); 2].map(|()| form.doc.new_object_id());
    let widget = form.widget("SECRET-deep", dictionary! { "Parent" => middle });
    let widget = form.show(2, widget);
    form.doc.set_object(
        top,
        dictionary! { "FT" => "Tx", "T" => text("top"),
        "V" => wide("SECRET-top"), "Kids" => vec![middle.into()] },
    );
    form.doc.set_object(
        middle,
        dictionary! { "T" => text("SECRET-middle"), "Parent" => top,
        "Kids" => vec![widget] },
    );
    form.fields.push(top.into());
}

/// No `/AcroForm`: the boxes and a parent that only they name.
fn field_in_no_list(form: &mut Form) {
    let parent = form
        .doc
        .add_object(dictionary! { "FT" => "Tx", "V" => text("SECRET-parent") });
    let widget = form.widget("SECRET-loose", dictionary! { "Parent" => parent });
    form.show(1, widget);
}

fn field_on_two_pages(form: &mut Form) {
    let field = form.doc.new_object_id();
    let boxes = [1, 2].map(|page| {
        let widget = form.widget("SECRET-twice", dictionary! { "Parent" => field });
        form.show(page, widget)
    });
    form.doc.set_object(
        field,
        dictionary! { "FT" => "Tx", "T" => text("twice"),
        "V" => text("SECRET-twice"), "Kids" => boxes.to_vec() },
    );
    form.fields.push(field.into());
}

/// The catalog names the signature too, and keeps its certificates.
fn signature_field(form: &mut Form) {
    let named = || vec![text("SECRET-locked")];
    let of_field = dictionary! { "Type" => "SigRef", "TransformMethod" => "FieldMDP",
    "TransformParams" => dictionary! { "Action" => "Include", "Fields" => named() } };
    let signature = form.item(dictionary! { "Type" => "Sig", "Name" => text("SECRET-signer"),
    "Reason" => text("SECRET-reason"), "Reference" => vec![of_field.into()],
    "ByteRange" => vec![0.into(), 1.into(), 2.into(), 3.into()], "Contents" => text("SECRET-cms") });
    let lock = form.item(
        dictionary! { "Type" => "SigFieldLock", "Action" => "Include",
        "Fields" => named() },
    );
    form.field(
        dictionary! { "FT" => "Sig", "T" => text("sign"), "V" => signature.clone(),
        "Lock" => lock },
    );
    form.form.set("SigFlags", 3);
    form.catalog
        .set("Perms", dictionary! { "DocMDP" => signature });
    let certificate = form.stream("SECRET-certificate");
    let store = form.item(dictionary! { "Certs" => vec![certificate] });
    form.catalog.set("DSS", store);
}

fn xfa(form: &mut Form) {
    form.field(dictionary! { "FT" => "Tx", "T" => text("xfa"), "V" => text("SECRET-value") });
    let data = form.stream("<xfa:data><a>SECRET-xfa</a></xfa:data>");
    form.form.set("XFA", vec![text("datasets"), data]);
    form.catalog.set("NeedsRendering", true);
    let picture = form.stream("SECRET-xfa-picture");
    let pictures = dictionary! { "Names" => vec![text("SECRET-file"), picture] };
    form.catalog
        .set("Names", dictionary! { "XFAImages" => pictures });
}

/// Scripts of the field, of a page, of the document, of its opening and of a
/// link. The one in the document is packed.
fn scripts(form: &mut Form) {
    let script = |code: &str| dictionary! { "S" => "JavaScript", "JS" => text(code) };
    let on_field = script("event.value = 'SECRET-sum'");
    form.field(
        dictionary! { "FT" => "Tx", "T" => text("sum"), "V" => text("SECRET-7"),
        "AA" => dictionary! { "C" => on_field } },
    );
    form.form.set("CO", form.fields.clone());

    let code = "this.getField('sum').value = 'SECRET-document';\n".repeat(20);
    let mut packed = Stream::new(dictionary! {}, code.into_bytes());
    packed.compress().unwrap();
    let packed = form.item(packed);
    let of_document = form.item(dictionary! { "S" => "JavaScript", "JS" => packed });
    let free = form.item(script("console.println('KEPT-start')"));
    let beep = vec![0.into(), 0.into(), 9.into(), 9.into()];
    let beep = dictionary! { "Type" => "Annot", "Subtype" => "Link", "Rect" => beep,
    "A" => script("app.beep(0) // KEPT-beep") };
    form.show(1, beep);
    let names = vec![text("KEPT-a"), free, text("KEPT-b"), of_document];
    form.catalog.set(
        "Names",
        dictionary! { "JavaScript" => dictionary! { "Names" => names } },
    );

    let next = dictionary! { "S" => "URI", "URI" => text("https://example.org/KEPT-next") };
    let mut open = script("this.getField('sum').value = 'SECRET-open'");
    open.set("Next", next);
    form.catalog.set("OpenAction", open);
    let leave = dictionary! { "JS" => wide("this.getField('sum').value = 'SECRET-leave'"),
    "S" => "JavaScript" };
    form.page(2).set("AA", dictionary! { "C" => leave });
    let rect = vec![0.into(), 0.into(), 9.into(), 9.into()];
    let link = dictionary! { "Type" => "Annot", "Subtype" => "Link", "Rect" => rect,
    "Contents" => text("KEPT-script-link"), "A" => script("getField('sum').value = 'SECRET-link'") };
    form.show(2, link);
}

/// One element of a field, one of a text, and one with both.
fn tagged_form(form: &mut Form) {
    let field = form.field(dictionary! { "FT" => "Tx", "T" => text("tagged"),
    "V" => text("SECRET-tagged"), "StructParent" => 1 });
    let page: Object = page_ids(&form.doc)[0].into();
    form.page(1).set("StructParents", 0);
    let [root, whole] = [(); 2].map(|()| form.doc.new_object_id());
    let held = || dictionary! { "Type" => "OBJR", "Obj" => field.clone(), "Pg" => page.clone() };
    let element = |kind: &str, kids: Vec<Object>, spoken: &str| {
        dictionary! { "Type" => "StructElem", "S" => kind, "P" => whole, "Pg" => page.clone(),
        "K" => kids, "ActualText" => text(spoken) }
    };
    let of_field = element("Form", vec![held().into()], "SECRET-spoken");
    let of_text = element("P", vec![0.into()], "KEPT-spoken");
    let of_both = element("P", vec![1.into(), held().into()], "SECRET-both");
    let kids = [of_field, of_text, of_both].map(|element| form.item(element));
    let table = vec![
        0.into(),
        vec![kids[1].clone(), kids[2].clone()].into(),
        1.into(),
        kids[0].clone(),
    ];
    form.doc.set_object(
        whole,
        dictionary! { "Type" => "StructElem", "S" => "Document",
        "P" => root, "K" => kids.to_vec() },
    );
    form.doc.set_object(
        root,
        dictionary! { "Type" => "StructTreeRoot", "K" => whole,
        "ParentTree" => dictionary! { "Nums" => table } },
    );
    form.catalog.set("StructTreeRoot", root);
    form.catalog
        .set("MarkInfo", dictionary! { "Marked" => true });
}

/// A field that stands in the list and on no page, and one that stands in no
/// list and on no page.
fn field_on_no_page(form: &mut Form) {
    let hidden = form.item(dictionary! { "FT" => "Tx", "T" => text("hidden"),
    "V" => text("SECRET-hidden") });
    form.fields.push(hidden);
    let stray = form.widget("SECRET-stray", dictionary! { "V" => text("SECRET-old") });
    form.item(stray);
    form.item(dictionary! { "FT" => "Tx", "V" => text("SECRET-orphan") });
}

/// The box stands in the list of the page itself, with no number of its own.
fn box_with_no_number(form: &mut Form) {
    let widget = form.widget(
        "SECRET-inline",
        dictionary! { "FT" => "Tx",
        "V" => text("SECRET-inline") },
    );
    let mut list = form
        .page(1)
        .get(b"Annots")
        .unwrap()
        .as_array()
        .unwrap()
        .clone();
    list.push(widget.into());
    let list = form.item(list);
    form.page(1).set("Annots", list);
}

/// Each value is an object of its own, one of them a stream.
fn values_with_a_number(form: &mut Form) {
    let (plain, long) = (form.item(text("SECRET-far")), form.stream("SECRET-stream"));
    form.field(dictionary! { "FT" => "Tx", "T" => text("far"), "V" => plain, "RV" => long });
}

/// A small picture of the page, and data of another program.
fn copies_in_the_page(form: &mut Form) {
    form.field(dictionary! { "FT" => "Tx", "T" => text("copy"), "V" => text("SECRET-value") });
    let picture = form.stream("SECRET-preview");
    let data = || dictionary! { "Other" => dictionary! { "Private" => text("SECRET-private") } };
    form.page(1).set("Thumb", picture);
    form.page(1).set("PieceInfo", data());
    form.catalog.set("PieceInfo", data());
}

/// A link hides the field, and a named place leads to it.
fn actions_and_places(form: &mut Form) {
    let field = form.field(dictionary! { "FT" => "Tx", "T" => text("goal"),
    "V" => text("SECRET-goal") });
    let hide = dictionary! { "S" => "Hide", "T" => field.clone() };
    let link = dictionary! { "Type" => "Annot", "Subtype" => "Link", "A" => hide,
    "Rect" => vec![0.into(), 0.into(), 9.into(), 9.into()], "Contents" => text("KEPT-hide") };
    form.show(2, link);
    let page: Object = page_ids(&form.doc)[1].into();
    let place = |on: Object| Object::from(vec![on, "Fit".into()]);
    let places = vec![
        text("KEPT-place"),
        place(page),
        text("to-field"),
        place(field),
    ];
    form.catalog.set(
        "Names",
        dictionary! { "Dests" => dictionary! { "Names" => places } },
    );
}

/// An action of a link, with a word to find it.
fn uri(word: &str) -> Dictionary {
    dictionary! { "S" => "URI", "URI" => text(&format!("https://example.org/{word}")) }
}

/// The three actions that only a form needs, each with its field by name and by
/// reference (ISO 32000-1, 12.6.4.10, 12.7.5.2 and 12.7.5.3). No page shows the
/// field. They stand in a link, a page, a bookmark and the opening.
fn actions_of_a_form(form: &mut Form) {
    let field = form.item(dictionary! { "FT" => "Tx", "T" => text("SECRET-name"),
    "V" => text("SECRET-value") });
    form.fields.push(field.clone());
    let fields = || vec![text("SECRET-name"), field.clone()];
    let reset = dictionary! { "S" => "ResetForm", "Fields" => fields() };
    let send = dictionary! { "S" => "SubmitForm", "Fields" => fields(),
    "F" => dictionary! { "FS" => "URL", "F" => text("https://example.org/SECRET-server") } };
    let hide = dictionary! { "S" => "Hide", "T" => fields() };
    let then = |action: &Dictionary, next: Object| {
        let mut action = action.clone();
        action.set("Next", next);
        action
    };
    let link = |action: Dictionary, word: &str| {
        dictionary! { "Type" => "Annot", "Subtype" => "Link", "A" => action,
        "Rect" => vec![0.into(), 0.into(), 9.into(), 9.into()], "Contents" => text(word) }
    };
    let hide_far = form.item(then(&hide, uri("KEPT-far").into()));
    let last = vec![hide_far, uri("KEPT-last").into()];
    form.show(2, link(reset.clone(), "KEPT-link-1"));
    form.show(2, link(then(&send, last.into()), "KEPT-link-2"));
    form.show(
        2,
        link(then(&uri("KEPT-first"), hide.clone().into()), "KEPT-link-3"),
    );
    // The virus guard lets nobody read a file that opens an address by itself.
    let named = dictionary! { "S" => "Named", "N" => "KEPT-leave" };
    form.page(2).set(
        "AA",
        dictionary! { "O" => hide.clone(), "C" => then(&reset, named.into()) },
    );
    let page: Object = page_ids(&form.doc)[1].into();
    let jump = dictionary! { "S" => "GoTo", "D" => vec![page, "Fit".into()] };
    form.catalog.set("OpenAction", then(&hide, jump.into()));
    let outline = form.doc.new_object_id();
    let mark = form.item(
        dictionary! { "Title" => text("KEPT-mark"), "Parent" => outline,
        "A" => then(&send, uri("KEPT-bookmark").into()) },
    );
    let outline_dict = dictionary! { "Type" => "Outlines", "First" => mark.clone(),
    "Last" => mark, "Count" => 1 };
    form.doc.set_object(outline, outline_dict);
    form.catalog.set("Outlines", outline);
}

/// The table of named looks holds the look of a field too.
fn look_with_a_name(form: &mut Form) {
    let widget = form.widget(
        "SECRET-look",
        dictionary! { "FT" => "Tx", "T" => text("look") },
    );
    let looks = widget.get(b"AP").unwrap().as_dict().unwrap();
    let look = looks.get(b"N").unwrap().clone();
    let field = form.show(1, widget);
    form.fields.push(field);
    let other = form.stream("KEPT-look");
    let table = vec![text("KEPT-a"), other, text("SECRET-b"), look];
    form.catalog.set(
        "Names",
        dictionary! { "AP" => dictionary! { "Names" => table } },
    );
}

type Fill = fn(&mut Form);

/// The virus guard of a PC lets nobody read a file with one of these forms, so
/// they are never on the disk.
const IN_MEMORY: [(&str, Fill); 2] = [("scripts", scripts), ("XFA", xfa)];

/// Each form of a field, and each place that can hold its value.
const EACH_FORM: [(&str, Fill); 17] = [
    ("a text with two lines", text_field),
    ("a choice", choice),
    ("a check box", check_box),
    ("a radio group", radio_group),
    ("a password field", password_field),
    ("a field in /Kids", nested_field),
    ("a field with no /AcroForm", field_in_no_list),
    ("a field on two pages", field_on_two_pages),
    ("a signature field", signature_field),
    ("a tagged form", tagged_form),
    ("a field on no page", field_on_no_page),
    ("a box with no number", box_with_no_number),
    ("values with a number", values_with_a_number),
    ("copies in the page", copies_in_the_page),
    ("actions and places", actions_and_places),
    ("actions of a form", actions_of_a_form),
    ("a look with a name", look_with_a_name),
];

fn each_form() -> Vec<(&'static str, Document)> {
    let made = EACH_FORM.into_iter().map(|(name, fill)| {
        let mut form = Form::new();
        fill(&mut form);
        (name, form.finish())
    });
    made.collect()
}

/// The ways to write "SECRET" in the bytes of an unpacked file that are there.
fn secrets_in(path: &Path) -> Vec<String> {
    secrets_in_bytes(&unpacked(path))
}

fn secrets_in_bytes(bytes: &[u8]) -> Vec<String> {
    let small = bytes.to_ascii_lowercase();
    let units = |swap: bool| -> Vec<u8> {
        let pair = |byte: u8| if swap { [byte, 0] } else { [0, byte] };
        b"SECRET".iter().flat_map(|byte| pair(*byte)).collect()
    };
    let hex = |bytes: &[u8]| -> Vec<u8> {
        let digits: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
        digits.into_bytes()
    };
    let ways = [
        ("plain", b"SECRET".to_vec()),
        ("UTF-16BE", units(false)),
        ("UTF-16LE", units(true)),
        ("hex", hex(b"SECRET")),
        ("hex of UTF-16BE", hex(&units(false))),
        ("hex of UTF-16LE", hex(&units(true))),
    ];
    let is_in = |way: &[u8]| {
        let bytes = if way.is_ascii() && !way.contains(&0) && way != b"SECRET" {
            &small[..]
        } else {
            bytes
        };
        bytes.windows(way.len()).any(|window| window == way)
    };
    let found = ways.iter().filter(|(_, way)| is_in(way));
    found.map(|(name, _)| name.to_string()).collect()
}

fn no_form() -> OptimizeOptions {
    OptimizeOptions {
        remove_form_data: true,
        ..OptimizeOptions::default()
    }
}

fn content_of_pages(path: &Path) -> Vec<Vec<u8>> {
    let doc = load_guarded(path).unwrap();
    let pages = page_ids(&doc).into_iter();
    pages.map(|page| doc.get_page_content(page)).collect()
}

/// The search finds a value in each way that a file can write it. Without this
/// a red search could be a blind one.
#[tokio::test]
async fn the_search_finds_each_value_of_the_input() {
    let desk = Desk::new();
    for (name, mut doc) in each_form() {
        let input = desk.save("in.pdf", &mut doc);
        assert_ne!(
            secrets_in(Path::new(&input)),
            Vec::<String>::new(),
            "{name}"
        );
    }
    let found = |value: Object| {
        let mut doc = pages(&[(10, 10, "")]);
        doc.catalog_mut().unwrap().set("Test", value);
        secrets_in(Path::new(&desk.save("in.pdf", &mut doc)))
    };
    assert_eq!(found(wide("SECRET")), ["hex of UTF-16BE"]);
    assert_eq!(found(text("SECRET")), ["plain"]);
}

/// Input: each form of `each_form`. Expected: no value in the bytes of the
/// result, each comment, link and script of the rest as before, and the same
/// content on each page.
#[tokio::test]
async fn no_value_of_a_form_stays_and_the_rest_does() {
    let desk = Desk::new();
    for (name, mut doc) in each_form() {
        let input = desk.save("in.pdf", &mut doc);

        let made = optimize(&desk, &input, no_form()).await;

        assert_eq!(secrets_in(&made), Vec::<String>::new(), "{name}");
        let input = Path::new(&input);
        assert_eq!(words(&made, "KEPT"), words(input, "KEPT"), "{name}");
        assert_eq!(content_of_pages(&made), content_of_pages(input), "{name}");
        assert_eq!(items_on(&made, 1), ["Text", "Highlight", "Link"], "{name}");
        let doc = load_guarded(&made).unwrap();
        assert!(!doc.catalog().unwrap().has(b"AcroForm"), "{name}");
    }
}

/// Input: scripts that work with a field, in each place that can hold one, and
/// two that do not. And an XFA form with its data and its picture. Expected: no
/// value in the bytes, the link and the next step of the first action are there,
/// and so are the two free scripts.
#[test]
fn scripts_of_a_field_and_xfa_go_and_other_scripts_stay() {
    let bytes = |mut doc: Document| {
        let mut bytes = Vec::new();
        doc.save_to(&mut bytes).unwrap();
        unpacked_bytes(&bytes)
    };

    for (name, fill) in IN_MEMORY {
        let mut form = Form::new();
        fill(&mut form);
        let doc = form.finish();

        let made = Whole::of(&doc).unwrap().without_form().unwrap();

        assert!(!made.catalog().unwrap().has(b"AcroForm"), "{name}");
        let made = bytes(made);
        assert_eq!(secrets_in_bytes(&made), Vec::<String>::new(), "{name}");
        let before = bytes(doc);
        assert_ne!(secrets_in_bytes(&before), Vec::<String>::new(), "{name}");
        assert_eq!(words_in(&made, "KEPT"), words_in(&before, "KEPT"), "{name}");
    }
}

/// Input: a script of a page with one word that stands for the form. Expected:
/// the script is empty, for each word alone.
#[test]
fn each_word_of_a_form_empties_its_script() {
    for word in [
        "this.getField('a')",
        "this.getNthFieldName(0)",
        "xfa.host",
        "this.resetForm()",
        "event.value",
        "event.target",
        "this.calculateNow()",
    ] {
        let mut form = Form::new();
        text_field(&mut form);
        let script = text(&format!("{word}; 'SECRET-in-script'"));
        let open = dictionary! { "S" => "JavaScript", "JS" => script };
        form.page(2).set("AA", dictionary! { "O" => open });

        let made = Whole::of(&form.finish()).unwrap().without_form().unwrap();

        let page = page_dict(&made, 2);
        let actions = page.get(b"AA").unwrap().as_dict().unwrap();
        let action = actions.get(b"O").unwrap().as_dict().unwrap();
        assert_eq!(action.get(b"JS").unwrap(), &text(""), "{word}");
    }
}

/// The addresses that a reader opens for `value`, in their order. "GoTo" for a
/// jump, and the kind of each other action.
fn run_of(doc: &Document, value: Option<&Object>) -> Vec<String> {
    let mut found = Vec::new();
    let mut open: Vec<Object> = value.cloned().into_iter().collect();
    while let Some(value) = open.pop() {
        assert!(found.len() < 50, "a circle: {found:?}");
        match doc.dereference(&value).unwrap().1 {
            Object::Array(list) => open.extend(list.iter().rev().cloned()),
            Object::Dictionary(action) => {
                let kind = action.get(b"S").unwrap().as_name().unwrap();
                let address = action.get(b"URI").and_then(Object::as_str);
                let name = address.unwrap_or(kind);
                found.push(String::from_utf8(name.to_vec()).unwrap());
                open.extend(action.get(b"Next").ok().cloned());
            }
            other => panic!("no action: {other:?}"),
        }
    }
    found
}

/// Input: chains of actions, each one written in its place or as an object of
/// its own. Expected: the actions of a form are gone, the other ones run in the
/// order of before, and the link stays.
#[test]
fn the_other_actions_of_a_chain_keep_their_order() {
    let step = |name: &str| dictionary! { "S" => "URI", "URI" => text(name) };
    type Make<'a> = &'a dyn Fn(&mut dyn FnMut(Dictionary) -> Object) -> Object;
    let of_form = |kind: &str| dictionary! { "S" => kind, "T" => text("SECRET") };
    let then = |mut action: Dictionary, next: Object| {
        action.set("Next", next);
        action
    };
    let rows: [(&str, Make, &[&str]); 9] = [
        ("alone", &|put| put(of_form("Hide")), &[]),
        (
            "first",
            &|put| {
                let next = put(step("a"));
                put(then(of_form("ResetForm"), next))
            },
            &["a"],
        ),
        (
            "in the middle",
            &|put| {
                let last = put(step("b"));
                let middle = put(then(of_form("SubmitForm"), last));
                put(then(step("a"), middle))
            },
            &["a", "b"],
        ),
        (
            "last",
            &|put| {
                let last = put(of_form("Hide"));
                put(then(step("a"), last))
            },
            &["a"],
        ),
        (
            "before a list",
            &|put| {
                let b = put(step("b"));
                let a = put(then(step("a"), b));
                let c = put(step("c"));
                let hide = put(then(of_form("Hide"), c));
                let d = put(step("d"));
                put(then(of_form("ResetForm"), vec![a, hide, d].into()))
            },
            &["a", "b", "c", "d"],
        ),
        (
            "in a list",
            &|put| {
                let list = [step("b"), of_form("Hide"), step("c")].map(&mut *put);
                put(then(step("a"), list.to_vec().into()))
            },
            &["a", "b", "c"],
        ),
        (
            "a list of them",
            &|put| {
                let list = [of_form("Hide"), of_form("ResetForm")].map(&mut *put);
                put(then(step("a"), list.to_vec().into()))
            },
            &["a"],
        ),
        (
            "three in a row",
            &|put| {
                let last = put(of_form("Hide"));
                let middle = put(then(of_form("SubmitForm"), last));
                put(then(of_form("ResetForm"), middle))
            },
            &[],
        ),
        (
            "before a jump",
            &|put| {
                let jump = put(dictionary! { "S" => "GoTo", "D" => vec![1.into(), "Fit".into()] });
                put(then(of_form("Hide"), jump))
            },
            &["GoTo"],
        ),
    ];
    for (name, make, expected) in rows {
        for is_far in [false, true] {
            let mut form = Form::new();
            text_field(&mut form);
            let action = make(&mut |action| match is_far {
                true => form.item(action),
                false => action.into(),
            });
            let link = dictionary! { "Type" => "Annot", "Subtype" => "Link", "A" => action,
            "Rect" => vec![0.into(), 0.into(), 9.into(), 9.into()] };
            form.show(2, link);

            let made = Whole::of(&form.finish()).unwrap().without_form().unwrap();

            let list = page_dict(&made, 2).get_deref(b"Annots", &made).unwrap();
            let link = made.dereference(&list.as_array().unwrap()[0]).unwrap().1;
            let link = link.as_dict().unwrap();
            assert!(link.has_type(b"Annot"), "{name}");
            let run = run_of(&made, link.get(b"A").ok());
            assert_eq!(run, expected, "{name}, objects: {is_far}");
        }
    }
}

/// Input: a link to page 1 with a place, and one with an action, in a file with
/// a form. Expected: both still lead to page 1.
#[test]
fn a_link_keeps_its_page_when_the_form_goes() {
    let mut form = Form::new();
    text_field(&mut form);
    let page: Object = page_ids(&form.doc)[0].into();
    let place = vec![page, "Fit".into()];
    let jump = dictionary! { "S" => "GoTo", "D" => place.clone() };
    for (key, value) in [("Dest", place.into()), ("A", Object::from(jump))] {
        let mut link = dictionary! { "Type" => "Annot", "Subtype" => "Link",
        "Rect" => vec![0.into(), 0.into(), 9.into(), 9.into()] };
        link.set(key, value);
        form.show(2, link);
    }

    let made = Whole::of(&form.finish()).unwrap().without_form().unwrap();

    let list = page_dict(&made, 2).get_deref(b"Annots", &made).unwrap();
    let links = list.as_array().unwrap().iter();
    let links: Vec<_> = links
        .map(|link| made.dereference(link).unwrap().1.as_dict().unwrap())
        .collect();
    let jump = links[1].get_deref(b"A", &made).unwrap().as_dict().unwrap();
    let first: Object = page_ids(&made)[0].into();
    for place in [links[0].get(b"Dest"), jump.get(b"D")] {
        assert_eq!(place.unwrap().as_array().unwrap()[0], first);
    }
}

/// A chain that comes back to itself ends, and an element of the tag tree with
/// a name like an action stays.
#[test]
fn a_circle_of_actions_ends_and_a_tag_is_no_action() {
    let mut form = Form::new();
    text_field(&mut form);
    let [first, second] = [(); 2].map(|()| form.doc.new_object_id());
    let hide = |next| dictionary! { "S" => "Hide", "T" => text("SECRET"), "Next" => next };
    form.doc.set_object(first, hide(second));
    let back: Object = vec![first.into(), uri("KEPT-round").into()].into();
    form.doc.set_object(second, hide(second));
    form.doc
        .get_dictionary_mut(second)
        .unwrap()
        .set("Next", back);
    form.page(2).set("AA", dictionary! { "O" => first });
    let root = form.doc.new_object_id();
    let tag = form.item(dictionary! { "S" => "Hide", "P" => root, "K" => 0,
    "Alt" => text("KEPT-tag") });
    let tree = dictionary! { "Type" => "StructTreeRoot", "K" => tag };
    form.doc.set_object(root, tree);
    form.catalog.set("StructTreeRoot", root);

    let made = Whole::of(&form.finish()).unwrap().without_form().unwrap();

    let actions = page_dict(&made, 2).get(b"AA").unwrap().as_dict().unwrap();
    let run = run_of(&made, actions.get(b"O").ok());
    assert_eq!(run, ["https://example.org/KEPT-round"]);
    let mut bytes = Vec::new();
    made.clone().save_to(&mut bytes).unwrap();
    assert!(words_in(&unpacked_bytes(&bytes), "KEPT").contains(&"KEPT-tag".to_string()));
}

/// The kinds of the items on `page`. An entry that is null would be a fault.
fn items_on(path: &Path, page: usize) -> Vec<String> {
    let doc = load_guarded(path).unwrap();
    let list = page_dict(&doc, page).get(b"Annots").unwrap();
    let (_, list) = doc.dereference(list).unwrap();
    let kind = |item: &Object| {
        let (_, item) = doc.dereference(item).unwrap();
        let kind = item.as_dict().unwrap().get(b"Subtype").unwrap();
        String::from_utf8(kind.as_name().unwrap().to_vec()).unwrap()
    };
    list.as_array().unwrap().iter().map(kind).collect()
}

/// The false alarm. Input: the file of `removed_page_tests`, which has a
/// comment, an attachment, bookmarks, places, labels, articles, tags and a
/// form. Expected: only the parts of the form are gone.
#[tokio::test]
async fn a_document_loses_its_form_and_nothing_else() {
    let desk = Desk::new();
    let input = Held::new().save(&desk);

    let made = optimize(&desk, &input.display().to_string(), no_form()).await;

    let of_form = [
        "GONE-caption",
        "GONE-field",
        "GONE-look",
        "GONE-preview",
        "GONE-private-1",
        "GONE-private-2",
        "GONE-private-3",
        "GONE-private-4",
        "GONE-value",
        "KEPT-field",
        "KEPT-value",
    ];
    let lost = |mark: &str| -> Vec<String> {
        let left = words(&made, mark);
        let all = words(&input, mark).into_iter();
        all.filter(|word| !left.contains(word)).collect()
    };
    assert_eq!([lost("GONE"), lost("KEPT")].concat(), of_form);
}

real_test! {
    /// Input: the same forms, with the options that write the file once more
    /// after the form is out, and in the step of a Pipeline. Expected: no value
    /// in the result.
    async fn no_value_of_a_form_stays_with_the_other_options() {
        let desk = Desk::new();
        let more = [
            OptimizeOptions { object_streams: true, ..no_form() },
            OptimizeOptions { remove_unused: true, linearize: true, ..no_form() },
            OptimizeOptions { convert_pdfa: Some(2), ..no_form() },
        ];
        for (name, mut doc) in each_form() {
            let input = desk.save("in.pdf", &mut doc);
            for options in &more {
                let made = optimize(&desk, &input, options.clone()).await;
                assert_eq!(secrets_in(&made), Vec::<String>::new(), "{name}, {options:?}");
            }
            let step = NodeKind::Optimize { options: no_form() };
            let made = desk.step(step, &input).await;
            assert_eq!(secrets_in(&made[0]), Vec::<String>::new(), "{name}, the step");
        }
    }
}

real_test! {
    /// Input: a field with a value, "Flatten annotations" with its fields, and
    /// "Remove form data". Expected: the value is a text of the page, as the
    /// first option says, and there is no form.
    async fn a_flattened_field_stays_as_text_of_the_page() {
        let desk = Desk::new();
        let input = desk.at("in.pdf");
        let mut paper = Paper::new(1);
        paper.text(0, "name", [10, 100, 200, 120], "Visible");
        paper.save(&input);
        let options = OptimizeOptions {
            flatten_annotations: true, flatten_include_forms: true, ..no_form()
        };

        let made = optimize(&desk, &input.display().to_string(), options).await;

        let text = desk.state.mupdf.extract_text(&made).await.unwrap();
        assert!(text.contains("Visible"), "{text}");
        assert!(!load_guarded(&made).unwrap().catalog().unwrap().has(b"AcroForm"));
    }
}
