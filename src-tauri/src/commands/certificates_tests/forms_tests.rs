//! A form that asks its reader for new looks, as the Forms step leaves it.
//! Oracles: controller call 44 of plan 177 A5; the look into Adobe Reader of
//! 2026-12-27 (a signed copy needs the look of each field and no flag); ISO
//! 32000-1, 12.7.2 (table 218) and 12.7.3.
use super::*;
use crate::services::flatten::paper_tests::{set_all, Paper};
use crate::services::forms::{read_form_fields, set_form_values, FormValueUpdate};
use crate::services::pdf_guard::load_guarded;
use lopdf::{Dictionary, IncrementalDocument, ObjectId};
use std::time::Instant;

const LINE: [i64; 4] = [40, 160, 240, 180];
/// Letters of the ten languages of the app that Latin-1 does not have.
const FAR_LETTERS: &str = "Ľúbi žltý kôň, řeka ěščů, Łódź ąęńś, œuvre";

fn saved(paper: Paper) -> Vec<u8> {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("paper.pdf");
    paper.save(&path);
    fs::read(path).unwrap()
}

/// `paper` with the flag of the Forms step.
fn flagged(mut paper: Paper) -> Vec<u8> {
    paper.form.set("NeedAppearances", true);
    saved(paper)
}

fn one_text(value: &str) -> Paper {
    let mut paper = Paper::new(1);
    paper.text(0, "Name", LINE, value);
    paper
}

/// One field of each kind that a user can fill.
fn empty_form() -> Vec<u8> {
    let mut paper = Paper::new(1);
    let text = |keys: Dictionary| {
        let mut all = dictionary! { "FT" => "Tx" };
        set_all(&mut all, keys);
        all
    };
    paper.field(0, "line", LINE, text(dictionary! {}));
    let lines = text(dictionary! { "Ff" => 1 << 12 });
    paper.field(0, "lines", [40, 110, 240, 150], lines);
    let comb = text(dictionary! { "Ff" => 1 << 24, "MaxLen" => 6 });
    paper.field(0, "comb", [40, 80, 160, 100], comb);
    let options = ["Žilina", "Košice"].map(lopdf::text_string).to_vec();
    let choice = dictionary! { "FT" => "Ch", "Ff" => 1 << 17, "Opt" => options };
    paper.field(0, "choice", [40, 50, 160, 70], choice);
    let mark = paper.drawing(10, 10, "0 g 2 2 6 6 re f", dictionary! {});
    let states = |on: &str| dictionary! { "N" => dictionary! { on => mark, "Off" => mark } };
    let check = dictionary! { "FT" => "Btn", "AS" => "Off", "AP" => states("Yes") };
    paper.field(0, "check", [200, 80, 210, 90], check);
    let radio = paper.field(0, "radio", [0, 0, 0, 0], dictionary! { "FT" => "Btn" });
    let kids = [("A", 200), ("B", 220)].map(|(state, x)| {
        let keys = dictionary! { "Parent" => radio, "AS" => "Off", "AP" => states(state) };
        Object::from(paper.item(0, "Widget", [x, 50, x + 10, 60], keys))
    });
    paper.set(radio, "Kids", kids.to_vec());
    paper.set(radio, "Ff", 1 << 15);
    for key in [&b"Subtype"[..], b"Rect"] {
        let radio = paper.doc.get_object_mut(radio).unwrap();
        radio.as_dict_mut().unwrap().remove(key);
    }
    saved(paper)
}

/// `document` after the Forms step of the app.
fn filled(document: &[u8], values: &[(&str, &str)]) -> Vec<u8> {
    let folder = tempfile::tempdir().unwrap();
    let [input, output] = ["input.pdf", "output.pdf"].map(|name| folder.path().join(name));
    fs::write(&input, document).unwrap();
    let fields = read_form_fields(&input).unwrap();
    let updates = values.iter().map(|(name, value)| FormValueUpdate {
        field_id: fields.iter().find(|f| f.name == *name).unwrap().id.clone(),
        value: Some((*value).to_string()),
    });
    set_form_values(&input, &output, &updates.collect::<Vec<_>>()).unwrap();
    fs::read(output).unwrap()
}

impl Desk {
    fn signed(&self) -> Document {
        load_guarded(self.file("signed.pdf")).unwrap()
    }

    /// The signed copy of `document`, after the checks that hold for each one.
    fn signed_copy_of(document: &[u8]) -> Self {
        let desk = Self::with(document);
        desk.sign(&desk.args()).unwrap();
        assert_eq!(desk.state(), Some(SignatureState::Unchanged));
        assert_eq!(flag_of(&desk.signed()), None);
        assert_eq!(desk.shelf.keys.signed.get(), 1);
        assert_eq!(contents(&desk.files).len(), 2);
        assert_eq!(contents(&desk.work).len(), 0);
        desk
    }

    /// A refusal that comes before the key.
    fn refused_with_no_key(&self) -> AppError {
        let error = self.refused(&self.args());
        assert_eq!(self.shelf.keys.opened.get(), 0);
        error
    }
}

fn form_of(doc: &Document) -> &Dictionary {
    let catalog = doc.catalog().unwrap();
    doc.get_dict_in_dict(catalog, b"AcroForm").unwrap()
}

fn flag_of(doc: &Document) -> Option<&Object> {
    form_of(doc).get(b"NeedAppearances").ok()
}

/// The widget of the field `name`, or its first one.
fn widget<'a>(doc: &'a Document, name: &str) -> &'a Dictionary {
    let name = lopdf::text_string(name);
    let mut all = doc.objects.values().filter_map(|o| o.as_dict().ok());
    all.find(|field| field.get(b"T").is_ok_and(|title| *title == name))
        .expect("the field is in the file")
}

/// The text of a look, with the letters that its font names (`/ToUnicode`).
/// The lines and the cells are not set apart.
fn shown_text(doc: &Document, widget: &Dictionary) -> String {
    let looks = doc.get_dict_in_dict(widget, b"AP").expect("a look");
    let look = doc.dereference(looks.get(b"N").unwrap()).unwrap().1;
    let look = look.as_stream().unwrap();
    let content = look.get_plain_content().unwrap();
    let Ok(resources) = doc.get_dict_in_dict(&look.dict, b"Resources") else {
        return String::new();
    };
    let fonts = doc.get_dict_in_dict(resources, b"Font").unwrap();
    let font = doc.get_dict_in_dict(fonts, b"F").unwrap();
    let names = font.get_deref(b"ToUnicode", doc).unwrap();
    let names = names.as_stream().unwrap().get_plain_content().unwrap();
    let names = String::from_utf8(names).unwrap();
    let letter = |code: &str| {
        let start = names.find(&format!("<{code}> <")).expect("a name") + code.len() + 4;
        let unit = u16::from_str_radix(&names[start..start + 4], 16).unwrap();
        char::from_u32(unit.into()).unwrap()
    };
    let content = String::from_utf8(content).unwrap();
    let shown = content
        .split("> Tj")
        .filter_map(|part| part.rsplit_once('<'));
    shown
        .flat_map(|(_, codes)| (0..codes.len() / 4).map(move |at| &codes[4 * at..4 * at + 4]))
        .map(letter)
        .collect()
}

fn text_in(desk: &Desk, field: &str) -> String {
    let doc = desk.signed();
    shown_text(&doc, widget(&doc, field))
}

// --- signed ---

#[test]
fn a_form_that_the_app_filled_is_signed_with_a_look_in_each_field() {
    let values = [
        ("check", "Yes"),
        ("choice", "Košice"),
        ("comb", "ŽŠČ123"),
        ("line", FAR_LETTERS),
        ("lines", "Prvý riadok\nDruhý ľahký"),
        ("radio", "B"),
    ];
    let document = filled(&empty_form(), &values);
    let before = load_guarded_bytes_of(&document);
    assert_eq!(flag_of(&before), Some(&Object::Boolean(true)));

    let desk = Desk::signed_copy_of(&document);

    assert_eq!(text_in(&desk, "line"), FAR_LETTERS);
    assert_eq!(text_in(&desk, "lines"), "Prvý riadokDruhý ľahký");
    assert_eq!(text_in(&desk, "comb"), "ŽŠČ123");
    assert_eq!(text_in(&desk, "choice"), "Košice");
    // The fields are still fields, and each one has its value.
    let fields = read_form_fields(&desk.file("signed.pdf")).unwrap();
    let fields: Vec<_> = fields
        .iter()
        .filter(|field| field.name != "Signature1")
        .map(|field| (field.name.as_str(), field.value.as_deref().unwrap()))
        .collect();
    assert_eq!(fields, values);
}

fn load_guarded_bytes_of(document: &[u8]) -> Document {
    crate::services::pdf_guard::load_guarded_bytes(document, Path::new("test.pdf")).unwrap()
}

/// Controller call 42: the pending items broke the older signature, and the
/// user agreed.
#[test]
fn a_filled_form_with_a_broken_older_signature_is_signed_after_the_yes() {
    let once = Desk::signed_copy_of(&empty_form());
    let signed = fs::read(once.file("signed.pdf")).unwrap();
    let desk = Desk::with(&filled(&signed, &[("line", "ľahko")]));
    let mut args = desk.args();
    args.older_may_break = true;

    desk.sign(&args).unwrap();

    assert_eq!(desk.state(), Some(SignatureState::Changed));
    assert_eq!(flag_of(&desk.signed()), None);
    assert_eq!(text_in(&desk, "line"), "ľahko");
    assert_eq!(desk.shelf.keys.signed.get(), 1);
}

/// One field with two places on the pages. The value is on the field, and the
/// looks are on its `/Kids`.
#[test]
fn each_place_of_a_field_gets_the_look() {
    let mut paper = Paper::new(2);
    let field = paper.text(0, "Name", LINE, "kôň");
    let kids = [0, 1].map(|page| {
        let keys = dictionary! { "Parent" => field, "T" => format!("kid {page}") };
        Object::from(paper.item(page, "Widget", LINE, keys))
    });
    paper.set(field, "Kids", kids.to_vec());
    let desk = Desk::signed_copy_of(&flagged(paper));

    let doc = desk.signed();
    for kid in ["kid 0", "kid 1"] {
        let kid = doc
            .objects
            .values()
            .filter_map(|o| o.as_dict().ok())
            .find(|o| {
                let title = o.get(b"T").and_then(Object::as_name);
                title.is_ok_and(|title| title == kid.as_bytes())
            });
        assert_eq!(shown_text(&doc, kid.unwrap()), "kôň");
    }
}

#[test]
fn a_password_shows_stars_and_a_hidden_or_locked_field_stays_so() {
    let mut paper = Paper::new(1);
    let secret = paper.text(0, "secret", LINE, "abc");
    paper.set(secret, "Ff", 1 << 13);
    let hidden = paper.text(0, "hidden", [40, 130, 240, 150], "ukryté");
    paper.set(hidden, "F", 2);
    let locked = paper.text(0, "locked", [40, 100, 240, 120], "hotové");
    paper.set(locked, "Ff", 1);

    let desk = Desk::signed_copy_of(&flagged(paper));

    assert_eq!(text_in(&desk, "secret"), "***");
    assert_eq!(text_in(&desk, "hidden"), "ukryté");
    let doc = desk.signed();
    let hidden = widget(&doc, "hidden").get(b"F").unwrap();
    assert_eq!(hidden, &Object::Integer(2));
    let locked = widget(&doc, "locked").get(b"Ff").unwrap();
    assert_eq!(locked, &Object::Integer(1));
}

/// The flag says that the looks in the file are old (12.7.2, table 218).
#[test]
fn a_look_of_before_goes_away_with_the_flag() {
    let mut paper = one_text("nový text");
    let old = paper.look(200, 20, "1 0 0 rg 0 0 200 20 re f");
    let field = paper.field(0, "Old", [40, 100, 240, 120], dictionary! { "FT" => "Tx" });
    paper.set(field, "V", lopdf::text_string("nový text"));
    paper.set(field, "AP", old);

    let desk = Desk::signed_copy_of(&flagged(paper));

    assert_eq!(text_in(&desk, "Old"), "nový text");
}

/// Nobody can add a mark after the signature, so the signed copy has it.
#[test]
fn a_check_box_and_a_radio_button_with_no_look_are_signed_with_their_mark() {
    let mut paper = one_text("x");
    let check = dictionary! { "FT" => "Btn", "V" => "Agree", "AS" => "Agree" };
    paper.field(0, "check", [40, 100, 60, 120], check);
    let radio = dictionary! { "FT" => "Btn", "Ff" => 1 << 15, "V" => "B", "AS" => "B" };
    paper.field(0, "radio", [80, 100, 100, 120], radio);
    let empty = dictionary! { "FT" => "Btn", "AS" => "Off" };
    paper.field(0, "empty", [120, 100, 140, 120], empty);

    let desk = Desk::signed_copy_of(&flagged(paper));

    let doc = desk.signed();
    let looks = |name: &str| {
        let field = widget(&doc, name);
        let states = doc.get_dict_in_dict(field, b"AP").unwrap();
        let states = doc.get_dict_in_dict(states, b"N").unwrap();
        let state = field.get(b"AS").unwrap().as_name().unwrap();
        let content = |state: &[u8]| {
            let look = states.get(state).unwrap();
            let look = doc.dereference(look).unwrap().1.as_stream().unwrap();
            look.get_plain_content().unwrap()
        };
        let has_more_than_off = content(state) != content(b"Off");
        (
            String::from_utf8_lossy(state).into_owned(),
            has_more_than_off,
        )
    };
    assert_eq!(looks("check"), ("Agree".to_string(), true));
    assert_eq!(looks("radio"), ("B".to_string(), true));
    assert_eq!(looks("empty"), ("Off".to_string(), false));
}

#[test]
fn a_form_with_no_fonts_and_no_default_look_is_signed() {
    let mut paper = one_text("ľahko");
    paper.form.remove(b"DR");
    paper.form.remove(b"DA");

    let desk = Desk::signed_copy_of(&flagged(paper));

    assert_eq!(text_in(&desk, "Name"), "ľahko");
}

/// The signature leaves `/XFA` where it is, with the flag and with none.
#[test]
fn an_xfa_form_keeps_its_xfa() {
    let paper = || {
        let mut paper = one_text("ľahko");
        paper.form.set("XFA", Object::string_literal("<xdp/>"));
        paper
    };
    for document in [flagged(paper()), saved(paper())] {
        let desk = Desk::signed_copy_of(&document);

        let xfa = form_of(&desk.signed()).get(b"XFA").unwrap().clone();
        assert_eq!(xfa, Object::string_literal("<xdp/>"));
    }
}

/// The value of a key can be an object of its own (7.3.10).
#[test]
fn a_flag_in_an_object_of_its_own_counts() {
    let mut paper = one_text("ľahko");
    let flag = paper.doc.add_object(true);
    paper.form.set("NeedAppearances", flag);

    let desk = Desk::signed_copy_of(&saved(paper));

    assert_eq!(text_in(&desk, "Name"), "ľahko");
}

// --- not touched ---

/// A form that does not ask keeps each byte, also a field with no look.
#[test]
fn a_form_with_no_flag_keeps_each_byte() {
    let with_look = |flag: Option<bool>| {
        let mut paper = one_text("bez vzhľadu");
        let look = paper.look(200, 20, "1 0 0 rg 0 0 200 20 re f");
        let field = paper.text(0, "Drawn", [40, 100, 240, 120], "iný text");
        paper.set(field, "AP", look);
        if let Some(flag) = flag {
            paper.form.set("NeedAppearances", flag);
        }
        saved(paper)
    };
    for flag in [None, Some(false)] {
        let document = with_look(flag);
        let desk = Desk::with(&document);

        desk.sign(&desk.args()).unwrap();

        let signed = fs::read(desk.file("signed.pdf")).unwrap();
        assert!(signed.starts_with(&document), "{flag:?}");
        assert_eq!(desk.state(), Some(SignatureState::Unchanged), "{flag:?}");
        assert!(!widget(&desk.signed(), "Name").has(b"AP"), "{flag:?}");
    }
}

// --- refused before the key ---

/// U+0378 is no letter in any version of Unicode, so no font has it.
#[test]
fn a_letter_that_no_font_can_draw_stops_the_signature() {
    let mut hidden = one_text("dobre");
    let field = hidden.text(
        0,
        "Name of a hidden field",
        [40, 100, 240, 120],
        "a\u{378}b",
    );
    hidden.set(field, "F", 2);
    for (field, paper) in [
        ("Name", one_text("a\u{378}b")),
        ("Name of a hidden field", hidden),
    ] {
        let error = Desk::with(&flagged(paper)).refused_with_no_key();

        assert_eq!(error.key(), "flat_text_lost");
        let data = serde_json::to_value(&error).unwrap()["data"].clone();
        let expected = serde_json::json!({ "field": field, "page": 1, "letters": "\u{378}" });
        assert_eq!(data, expected);
    }
}

/// A bar code (`/PMD`) is a picture that the reader makes from the value.
#[test]
fn a_bar_code_that_nobody_drew_stops_the_signature() {
    let bar_code = |has_look: bool| {
        let mut paper = Paper::new(1);
        let field = paper.text(0, "Code", LINE, "12345");
        paper.set(field, "PMD", dictionary! { "Type" => "PaperMetaData" });
        if has_look {
            let look = paper.look(200, 20, "0 g 0 0 5 20 re f");
            paper.set(field, "AP", look);
        }
        flagged(paper)
    };

    let error = Desk::with(&bar_code(false)).refused_with_no_key();

    assert_eq!(error.key(), "flat_text_lost");
    assert_eq!(error.detail().as_deref(), Some("Code"));
    Desk::signed_copy_of(&bar_code(true));
}

/// A new look would change the signed document.
#[test]
fn a_flagged_form_with_a_right_older_signature_is_refused() {
    let once = Desk::signed_copy_of(&saved(one_text("ľahko")));
    let signed = fs::read(once.file("signed.pdf")).unwrap();
    let desk = Desk::with(&with_the_flag_appended(&signed));
    let state = signature_state(&desk.file("document.pdf")).unwrap();
    assert_eq!(state, Some(SignatureState::AddedAfter));

    assert_eq!(desk.refused_with_no_key().key(), "sign_form_looks");
}

/// As another program sets the flag: an append, so the signature stays right.
fn with_the_flag_appended(signed: &[u8]) -> Vec<u8> {
    let before = load_guarded_bytes_of(signed);
    let root = before.trailer.get(b"Root").unwrap().as_reference().unwrap();
    let mut catalog = before.catalog().unwrap().clone();
    let mut form = form_of(&before).clone();
    form.set("NeedAppearances", true);
    catalog.set("AcroForm", form);
    let mut both = IncrementalDocument::create_from(signed.to_vec(), before);
    both.new_document.set_object(root, catalog);
    let mut after = Vec::new();
    both.save_to(&mut after).unwrap();
    after
}

#[test]
fn a_cancel_after_the_looks_leaves_no_file() {
    let desk = Desk::with(&flagged(one_text("ľahko")));
    let certificates = &desk.shelf.certificates;

    let result = sign_copy(desk.work.path(), &desk.args(), certificates, None, &|| true);

    assert_eq!(result.unwrap_err().key(), "cancelled");
    assert_eq!(contents(&desk.files).len(), 1);
    assert_eq!(contents(&desk.work).len(), 0);
}

// --- damaged forms ---

/// Each one is signed, or refused with a reason. None hangs or panics.
#[test]
fn a_damaged_form_is_signed_and_its_good_field_has_a_look() {
    type Damage = fn(&mut Paper, ObjectId);
    let cases: [(&str, Damage); 6] = [
        ("a field that is its own parent", |paper, field| {
            paper.set(field, "Parent", field);
        }),
        ("a field in its own /Kids", |paper, field| {
            paper.set(field, "Kids", vec![field.into()]);
        }),
        ("a value that leads to nothing", |paper, _| {
            let other = paper.text(0, "gone", [40, 100, 240, 120], "");
            paper.set(other, "V", Object::Reference((9999, 0)));
        }),
        ("a field with no box", |paper, _| {
            let other = paper.text(0, "no box", LINE, "x");
            paper.set(other, "Rect", Object::Null);
        }),
        ("a field with an area of zero", |paper, _| {
            paper.text(0, "flat", [40, 100, 40, 120], "a\u{378}b");
        }),
        (
            "a widget that stands in the list of the page",
            |paper, _| {
                let rect = LINE.map(Object::from).to_vec();
                let direct = dictionary! {
                    "Type" => "Annot", "Subtype" => "Widget", "FT" => "Tx", "Rect" => rect,
                    "T" => lopdf::text_string("direct"), "V" => lopdf::text_string("priamo"),
                };
                paper.entry(0, direct);
            },
        ),
    ];
    for (name, damage) in cases {
        let mut paper = Paper::new(1);
        let field = paper.text(0, "Name", LINE, "ľahko");
        damage(&mut paper, field);

        let desk = Desk::signed_copy_of(&flagged(paper));

        assert_eq!(text_in(&desk, "Name"), "ľahko", "{name}");
    }
}

#[test]
fn a_list_of_fields_that_holds_itself_is_signed() {
    let mut paper = one_text("ľahko");
    let list = paper.doc.new_object_id();
    let fields = Object::Array(vec![list.into()]);
    paper.doc.set_object(list, fields);
    let document = {
        let mut doc = load_guarded_bytes_of(&flagged(paper));
        let root = doc.trailer.get(b"Root").unwrap().as_reference().unwrap();
        let catalog = doc.get_object_mut(root).unwrap().as_dict_mut().unwrap();
        let form = catalog.get_mut(b"AcroForm").unwrap().as_dict_mut().unwrap();
        form.set("Fields", list);
        let mut bytes = Vec::new();
        doc.save_to(&mut bytes).unwrap();
        bytes
    };

    let desk = Desk::signed_copy_of(&document);

    assert_eq!(text_in(&desk, "Name"), "ľahko");
}

/// The time is printed for the report; no limit, a busy host would break it.
#[test]
fn a_form_with_500_fields_is_signed() {
    let mut paper = Paper::new(10);
    for number in 0..500 {
        let y = 10 + (number % 50) * 3;
        let name = format!("field {number}");
        let page = usize::try_from(number / 50).unwrap();
        paper.text(page, &name, [40, y, 240, y + 12], "Ľubica č. 7");
    }
    let document = flagged(paper);
    let start = Instant::now();

    let desk = Desk::signed_copy_of(&document);

    println!("500 fields: {} ms", start.elapsed().as_millis());
    assert_eq!(text_in(&desk, "field 499"), "Ľubica č. 7");
}
