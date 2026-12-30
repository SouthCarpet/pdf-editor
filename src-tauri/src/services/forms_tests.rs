//! What the list of fields says about a file, and what a save writes back.
use super::*;
use crate::services::flatten::paper_tests::Paper;
use crate::services::pdf_guard::load_guarded;
use lopdf::dictionary;
use tempfile::{tempdir, TempDir};

const BOX: [i64; 4] = [20, 100, 200, 140];
const MULTILINE: i64 = 1 << 12;

struct Desk {
    folder: TempDir,
}

impl Desk {
    fn with(paper: Paper) -> Self {
        let desk = Self {
            folder: tempdir().unwrap(),
        };
        paper.save(&desk.file("in.pdf"));
        desk
    }

    fn file(&self, name: &str) -> std::path::PathBuf {
        self.folder.path().join(name)
    }

    fn fields(&self) -> Vec<FormField> {
        read_form_fields(&self.file("in.pdf")).unwrap()
    }

    fn one(&self) -> FormField {
        let [field] = <[FormField; 1]>::try_from(self.fields()).unwrap();
        field
    }

    /// Saves `value` in `field` and gives what the new file holds.
    fn saved(&self, field: ObjectId, value: &str) -> Object {
        let update = FormValueUpdate {
            field_id: format_id(field),
            value: Some(value.to_owned()),
        };
        let output = self.file("out.pdf");
        set_form_values(&self.file("in.pdf"), &output, &[update]).unwrap();
        let doc = load_guarded(&output).unwrap();
        doc.get_dictionary(field)
            .unwrap()
            .get(b"V")
            .unwrap()
            .clone()
    }
}

/// One text field with the bytes `value` in the file.
fn text_field(value: &[u8], flags: i64) -> (Desk, ObjectId) {
    let mut paper = Paper::new(1);
    let keys = dictionary! { "FT" => "Tx", "V" => Object::string_literal(value), "Ff" => flags };
    let field = paper.field(0, "note", BOX, keys);
    (Desk::with(paper), field)
}

#[test]
fn a_value_with_lines_keeps_its_lines() {
    for in_file in [
        &b"one\rtwo\r\rfour"[..],
        b"one\ntwo\n\nfour",
        b"one\r\ntwo\r\n\r\nfour",
    ] {
        let (desk, field) = text_field(in_file, MULTILINE);
        let read = desk.one();
        assert!(read.multiline);
        assert_eq!(
            read.value.as_deref(),
            Some("one\ntwo\n\nfour"),
            "{in_file:?}"
        );

        let saved = desk.saved(field, "one\ntwo\n\nfour\nfive");
        assert_eq!(text_of(&saved).as_deref(), Some("one\ntwo\n\nfour\nfive"));
    }
}

#[test]
fn a_value_of_200_lines_with_letters_of_a_language_comes_back_whole() {
    let lines: Vec<String> = (1..=200).map(|line| format!("riadok č. {line}")).collect();
    let (desk, field) = text_field(b"", MULTILINE);

    let saved = desk.saved(field, &lines.join("\n"));

    assert_eq!(text_of(&saved), Some(lines.join("\n")));
}

#[test]
fn a_field_of_one_line_gets_no_line_break() {
    let (desk, field) = text_field(b"old", 0);
    assert!(!desk.one().multiline);

    let saved = desk.saved(field, "one\r\ntwo\nthree\rfour");

    assert_eq!(text_of(&saved).as_deref(), Some("one two three four"));
}

#[test]
fn a_save_changes_no_byte_of_a_field_that_nobody_edited() {
    let raw = b"one\rtwo \x95 \xE1";
    let mut paper = Paper::new(1);
    let keys = |value: &[u8]| {
        dictionary! {
            "FT" => "Tx", "V" => Object::string_literal(value), "Ff" => MULTILINE,
            "T" => Object::string_literal(b"M\xE1ria".to_vec()),
        }
    };
    let edited = paper.field(0, "", BOX, keys(b"old"));
    let other = paper.field(0, "", BOX, keys(raw));
    let desk = Desk::with(paper);

    desk.saved(edited, "new");

    let doc = load_guarded(desk.file("out.pdf")).unwrap();
    let value = |field, key: &[u8]| {
        let field = doc.get_dictionary(field).unwrap();
        field.get(key).unwrap().as_str().unwrap().to_vec()
    };
    assert_eq!(value(other, b"V"), raw);
    // The name in the file stays as it is, also in the field with a new value.
    assert_eq!(value(edited, b"T"), b"M\xE1ria");
}

#[test]
fn a_null_value_is_no_value_and_an_empty_text_is_an_empty_text() {
    let mut paper = Paper::new(1);
    paper.field(
        0,
        "a",
        BOX,
        dictionary! { "FT" => "Tx", "V" => Object::Null },
    );
    paper.field(
        0,
        "b",
        BOX,
        dictionary! { "FT" => "Tx", "V" => Object::string_literal("") },
    );
    paper.field(0, "c", BOX, dictionary! { "FT" => "Tx" });

    let values = Desk::with(paper).fields().into_iter();

    assert_eq!(
        values.map(|field| field.value).collect::<Vec<_>>(),
        [None, Some(String::new()), None]
    );
}

#[test]
fn a_value_in_a_stream_is_the_value() {
    let mut paper = Paper::new(1);
    let stream = lopdf::Stream::new(dictionary! {}, b"one\rtwo".to_vec());
    let stream = paper.doc.add_object(stream);
    let keys = dictionary! { "FT" => "Tx", "V" => stream, "Ff" => MULTILINE };
    paper.field(0, "long", BOX, keys);

    assert_eq!(Desk::with(paper).one().value.as_deref(), Some("one\ntwo"));
}

#[test]
fn a_name_shows_its_letters_in_each_encoding() {
    let names: [&[u8]; 5] = [
        b"\xFE\xFF\x01\x3D\x00u\x00b\x00o\x01\x61",
        b"\xFF\xFE\x3D\x01u\x00b\x00o\x00\x61\x01",
        b"\xEF\xBB\xBF\xC4\xBDubo\xC5\xA1",
        b"\xC4\xBDubo\xC5\xA1",
        // PDFDocEncoding has no letter Ľ.
        b"\x95ubo\x9D",
    ];
    let shown = names.map(|name| {
        let mut paper = Paper::new(1);
        let keys = dictionary! { "FT" => "Tx", "T" => Object::string_literal(name) };
        paper.field(0, "", BOX, keys);
        Desk::with(paper).one().name
    });
    assert_eq!(shown, ["Ľuboš", "Ľuboš", "Ľuboš", "Ľuboš", "Łuboš"]);
}

#[test]
fn a_field_with_two_widgets_has_two_boxes_on_their_pages() {
    let mut paper = Paper::new(3);
    let places = [(2, [10, 10, 60, 30]), (0, BOX)];
    paper.field_at(&places, "twice", dictionary! { "FT" => "Tx" });

    let field = Desk::with(paper).one();

    let place = |page_index, rect| FieldBox { page_index, rect };
    assert_eq!(
        field.boxes,
        [
            place(Some(2), [10.0, 10.0, 60.0, 30.0]),
            place(Some(0), [20.0, 100.0, 200.0, 140.0]),
        ]
    );
    assert_eq!(
        (field.page_index, field.rect),
        (Some(2), field.boxes[0].rect)
    );
}

#[test]
fn a_field_with_no_name_or_no_page_is_in_the_list() {
    let mut paper = Paper::new(1);
    let nameless = paper.field(0, "", BOX, dictionary! { "FT" => "Tx" });
    paper.field_at(&[], "nowhere", dictionary! { "FT" => "Tx" });
    let mut desk = Desk::with(paper).fields();
    desk.sort_by_key(|field| field.boxes.len());

    assert_eq!(desk[0].name, "nowhere");
    assert_eq!((desk[0].page_index, desk[0].boxes.len()), (None, 0));
    assert_eq!(
        (desk[1].name.as_str(), &desk[1].id),
        ("", &format_id(nameless))
    );
}

/// Plan 177 A6, controller call 36: a person reads "row 2" before "row 10".
#[test]
fn fields_of_a_page_are_in_the_order_of_their_numbers() {
    let mut paper = Paper::new(2);
    paper.field(1, "row 1", BOX, dictionary! { "FT" => "Tx" });
    for name in ["row 10", "row 2", "row 1"] {
        paper.field(0, name, BOX, dictionary! { "FT" => "Tx" });
    }

    let names: Vec<String> = Desk::with(paper)
        .fields()
        .into_iter()
        .map(|field| field.name)
        .collect();

    assert_eq!(names, ["row 1", "row 2", "row 10", "row 1"]);
}

#[test]
fn a_signature_field_says_what_is_in_it() {
    let signature = |format: &str| dictionary! { "Type" => "Sig", "SubFilter" => format };
    let states = [
        None,
        Some(Object::Null),
        Some(signature("ETSI.CAdES.detached").into()),
        Some(signature("ETSI.RFC3161").into()),
    ]
    .map(|value: Option<Object>| {
        let mut paper = Paper::new(1);
        let mut keys = dictionary! { "FT" => "Sig" };
        if let Some(value) = value {
            keys.set("V", value);
        }
        paper.field(0, "Signature1", BOX, keys);
        let field = Desk::with(paper).one();
        assert_eq!(field.value, None);
        field.signature
    });
    assert_eq!(
        states,
        [
            Some(SignatureFieldState::Empty),
            Some(SignatureFieldState::Empty),
            Some(SignatureFieldState::Signed),
            Some(SignatureFieldState::TimeStamp),
        ]
    );
}

#[test]
fn a_choice_field_is_no_field_with_lines() {
    // Bit 13 has this meaning only for a text field.
    let mut paper = Paper::new(1);
    let keys =
        dictionary! { "FT" => "Ch", "Ff" => MULTILINE, "Opt" => vec![Object::string_literal("a")] };
    paper.field(0, "choice", BOX, keys);

    assert!(!Desk::with(paper).one().multiline);
}
