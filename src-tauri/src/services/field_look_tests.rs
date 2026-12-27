//! Oracles: pdf.js 5, `pdf.worker.mjs` (`_getAppearance`, `_computeFontSize`,
//! `_splitLine`), the viewer whose look the copy must have, and ISO 32000-1,
//! 12.7.3.3. The numbers are worked out by hand from the rules there: a line
//! is 1.35 times the size, 0.35 of it under the text; 2 points stay free on
//! each side and 1 point over and under the text.
use super::layout::{Placed, Shape, TextBox};
use super::*;

/// Each letter is half as wide as the size.
fn half(text: &str) -> f32 {
    text.chars().count() as f32 * 0.5
}

fn arranged(size: f32, align: i64, shape: Shape) -> Placed {
    let place = TextBox {
        width: 104.0,
        height: 29.0,
        size,
        align,
        measure: &half,
    };
    place.arrange(shape)
}

fn near(found: f32, expected: f32) {
    assert!((found - expected).abs() < 0.02, "{found}, not {expected}");
}

fn texts(placed: &Placed) -> Vec<&str> {
    placed.runs.iter().map(|run| run.text.as_str()).collect()
}

#[test]
fn an_automatic_size_fills_the_height_for_a_short_text() {
    // (29 - 2) / 1.35 = 20
    let placed = arranged(0.0, 0, Shape::Line("abc"));
    near(placed.size, 20.0);
    near(placed.runs[0].x, 2.0);
    // 1 + 0.35 / 1.35 * 27 = 8
    near(placed.runs[0].y, 8.0);
}

#[test]
fn an_automatic_size_gets_smaller_for_a_long_text() {
    // (104 - 4) / (20 letters * 0.5) = 10
    let placed = arranged(0.0, 0, Shape::Line("aaaaaaaaaaaaaaaaaaaa"));
    near(placed.size, 10.0);
    assert!(!placed.is_cut);
}

#[test]
fn a_text_in_the_centre_and_at_the_right_edge() {
    // "abcd" of size 10 is 20 wide.
    near(arranged(10.0, 1, Shape::Line("abcd")).runs[0].x, 42.0);
    near(arranged(10.0, 2, Shape::Line("abcd")).runs[0].x, 82.0);
}

#[test]
fn a_text_that_is_wider_than_its_box_is_cut() {
    assert!(arranged(10.0, 0, Shape::Line("aaaaaaaaaaaaaaaaaaaaaaa")).is_cut);
    assert!(!arranged(10.0, 0, Shape::Line("aaaaaaaaaaaaaaaaaaaa")).is_cut);
}

#[test]
fn a_comb_has_one_letter_in_each_cell() {
    // Four cells of 26 points.
    let placed = arranged(10.0, 0, Shape::Comb("abc", 4));
    assert_eq!(texts(&placed), ["a", "b", "c"]);
    let places: Vec<f32> = placed.runs.iter().map(|run| run.x).collect();
    assert_eq!(places, [2.0, 28.0, 54.0]);
    assert!(arranged(10.0, 0, Shape::Comb("abcde", 4)).is_cut);
}

#[test]
fn lines_break_after_a_space_and_at_each_new_line() {
    // 20 letters of size 10 fit into a line.
    let text = "first line with words\nnext";
    let placed = arranged(10.0, 0, Shape::Lines(text));
    assert_eq!(texts(&placed), ["first line with ", "words", "next"]);
    // Two lines of 13.5 fit into the box, three do not.
    assert!(placed.is_cut);
    near(placed.runs[0].y - placed.runs[1].y, 13.5);
}

#[test]
fn a_word_that_is_longer_than_a_line_breaks_at_the_edge() {
    let placed = arranged(10.0, 0, Shape::Lines("aaaaaaaaaaaaaaaaaaaaaaa"));
    let lengths: Vec<usize> = texts(&placed).iter().map(|text| text.len()).collect();
    assert_eq!(lengths, [20, 3]);
}

#[test]
fn an_automatic_size_shows_all_lines() {
    let placed = arranged(0.0, 0, Shape::Lines("one\ntwo\nthree\nfour"));
    // 27 / 4 / 1.35 = 5
    near(placed.size, 5.0);
    assert!(!placed.is_cut);
}

#[test]
fn a_list_box_marks_the_selected_row_and_scrolls_to_it() {
    let rows: Vec<(String, bool)> = ["a", "b", "c", "d"]
        .iter()
        .map(|text| (text.to_string(), *text == "d"))
        .collect();
    // Rows of 13.5: two fit, so the list starts at the third row.
    let placed = arranged(10.0, 0, Shape::List(&rows));
    assert_eq!(texts(&placed), ["c", "d"]);
    let [mark] = placed.marked_rows[..] else {
        panic!("one row is marked")
    };
    near(mark[1], 2.0);
}

#[test]
fn a_box_with_no_room_still_gets_its_text() {
    let place = TextBox {
        width: 3.0,
        height: 1.0,
        size: 0.0,
        align: 0,
        measure: &half,
    };
    let placed = place.arrange(Shape::Line("abc"));
    assert_eq!(texts(&placed), ["abc"]);
    assert!(placed.is_cut && placed.size > 0.0);
}

#[test]
fn the_default_look_has_a_font_a_size_and_a_colour() {
    let look = DefaultLook::parse("0 0 1 rg /Helv 9.5 Tf");
    assert_eq!((look.font.as_str(), look.size), ("Helv", 9.5));
    assert_eq!(look.colour, "0 0 1 rg");
    let look = DefaultLook::parse("0.2 g/TiRo 0 Tf");
    assert_eq!((look.font.as_str(), look.size), ("TiRo", 0.0));
    assert_eq!(look.colour, "0.2 g");
}

#[test]
fn a_damaged_default_look_is_black_helvetica() {
    for source in ["", "Tf", "rg", "/Helv x y rg"] {
        let look = DefaultLook::parse(source);
        assert_eq!(look.font, "Helvetica", "{source}");
        assert_eq!(look.size, 0.0, "{source}");
        assert_eq!(look.colour, "0 g", "{source}");
    }
}

#[test]
fn letters_in_two_parts_become_one_and_marks_of_direction_go_away() {
    assert_eq!(
        visible_text("e\u{0301}\u{200e}a\u{00ad}\tb\r\nc\rd"),
        "éa b\nc\nd"
    );
    assert_eq!(plain_letters("ﬁ x\u{00a0}y\n"), "fixy");
}

// ---- in a document ----

struct Written {
    doc: Document,
    result: Result<Look, LostText>,
}

/// One field of 100 x 20 points with `keys`, written with the fonts of
/// Windows.
fn write(keys: Dictionary, field: &FieldText) -> Written {
    let mut doc = Document::with_version("1.7");
    let mut widget = dictionary! {
        "Type" => "Annot", "Subtype" => "Widget",
        "Rect" => vec![10.into(), 10.into(), 110.into(), 30.into()],
    };
    crate::services::flatten::paper_tests::set_all(&mut widget, keys);
    let widget = doc.add_object(widget);
    let find = |name: &str| crate::services::fonts::system_fonts().find(name);
    let mut writer = LookWriter::new(&find, Dictionary::new());
    let result = writer.write(&mut doc, widget, field).unwrap();
    writer.write_fonts(&mut doc).unwrap();
    Written { doc, result }
}

fn line(text: &str) -> FieldText {
    FieldText {
        text: text.into(),
        default_look: "/Helv 10 Tf 0 g".into(),
        ..FieldText::default()
    }
}

impl Written {
    fn form(&self) -> &Stream {
        let mut forms = self.doc.objects.values().filter_map(|object| {
            let stream = object.as_stream().ok()?;
            stream.dict.has(b"BBox").then_some(stream)
        });
        forms.next().unwrap()
    }

    fn fonts(&self) -> Vec<String> {
        let names = self.doc.objects.values().filter_map(|object| {
            let font = object.as_dict().ok()?;
            let is_whole = font.get(b"Subtype").ok()?.as_name().ok()? == b"Type0";
            let name = font.get(b"BaseFont").ok()?.as_name().ok()?;
            is_whole.then(|| String::from_utf8_lossy(&name[7..]).into_owned())
        });
        names.collect()
    }
}

#[test]
fn a_font_that_is_not_there_gets_the_closest_font_of_windows() {
    let fonts_of = |look: &str| {
        let field = FieldText {
            default_look: format!("/{look} 10 Tf"),
            ..line("ľ")
        };
        write(Dictionary::new(), &field).fonts()
    };
    assert_eq!(fonts_of("Helv"), ["ArialMT"]);
    assert_eq!(fonts_of("HeBo"), ["Arial-BoldMT"]);
    assert_eq!(fonts_of("TiRo"), ["TimesNewRomanPSMT"]);
    assert_eq!(
        fonts_of("Courier-BoldOblique"),
        ["CourierNewPS-BoldItalicMT"]
    );
}

#[test]
fn a_letter_that_arial_does_not_have_comes_from_a_wider_font() {
    let written = write(Dictionary::new(), &line("ok ✔"));
    assert!(written.result.is_ok());
    assert_eq!(written.fonts(), ["SegoeUISymbol"]);
}

#[test]
fn letters_that_no_font_can_draw_are_named_once() {
    let written = write(Dictionary::new(), &line("a\u{12000}b\u{12000}"));
    let lost = written.result.unwrap_err();
    assert_eq!(lost.letters, "\u{12000}");
}

#[test]
fn arabic_is_lost_text_because_its_letters_would_not_join() {
    assert!(write(Dictionary::new(), &line("مرحبا")).result.is_err());
}

#[test]
fn two_letters_with_one_picture_are_read_as_the_first_one() {
    // Arial draws U+0259 and U+04D9 with one glyph.
    let mut doc = Document::with_version("1.7");
    let widget = doc.add_object(dictionary! {
        "Rect" => vec![0.into(), 0.into(), 100.into(), 20.into()],
    });
    let find = |name: &str| crate::services::fonts::system_fonts().find(name);
    let mut writer = LookWriter::new(&find, Dictionary::new());
    let text = "\u{0259} \u{04d9}";
    let look = writer
        .write(&mut doc, widget, &line(text))
        .unwrap()
        .unwrap();
    let names = writer.write_fonts(&mut doc).unwrap();
    assert_eq!(names.as_read(look, text), "\u{0259} \u{0259}");
}

#[test]
fn a_turned_field_is_as_wide_as_its_box_is_high() {
    // ISO 32000-1, table 189: `/R` turns the field against the clock.
    let turn = dictionary! { "MK" => dictionary! { "R" => 90 } };
    let written = write(turn, &line("a"));
    let form = &written.form().dict;
    let area = numbers(&written.doc, form.get(b"BBox").ok()).unwrap();
    let matrix = numbers(&written.doc, form.get(b"Matrix").ok()).unwrap();
    assert_eq!(area, [0.0, 0.0, 20.0, 100.0]);
    assert_eq!(matrix, [0.0, 1.0, -1.0, 0.0, 100.0, 0.0]);
}

#[test]
fn a_border_and_a_background_are_drawn_with_no_text() {
    let look = dictionary! {
        "MK" => dictionary! {
            "BG" => vec![0.9.into()],
            "BC" => vec![1.into(), 0.into(), 0.into()],
        },
        "BS" => dictionary! { "W" => 2, "S" => "D", "D" => vec![4.into(), 2.into()] },
    };
    let written = write(look, &line(""));
    let content = String::from_utf8(written.form().content.clone()).unwrap();
    assert!(content.contains("0.9 g\n0 0 100 20 re f\n"), "{content}");
    assert!(
        content.contains("1 0 0 RG\n2 w\n[4 2] 0 d\n1 1 98 18 re S\n"),
        "{content}"
    );
    assert!(!content.contains("BT"), "{content}");
}
