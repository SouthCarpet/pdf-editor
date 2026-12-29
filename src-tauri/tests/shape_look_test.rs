//! Plan 177 A4 part W: the look of a shape in the saved file. The table
//! `fixtures/shape-cases.json` holds the places in PDF points; the page layer
//! of the app reads the same table (`pendingShapePaint.test.ts`). Its numbers
//! were worked out from the rules of the plan, not read from the code.

use lopdf::content::Content;
use lopdf::{dictionary, Dictionary, Document, Object, ObjectId, Stream};
use pdf_editor_lib::error::AppError;
use pdf_editor_lib::services::annotations::{save_annotations, Annotation, AnnotationRef};
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use tempfile::TempDir;

#[derive(Deserialize)]
struct Case {
    name: String,
    item: Value,
    #[serde(rename = "box")]
    rect: [f32; 4],
    parts: Vec<Part>,
}

/// The ends of the segments of one painted path, and the pen (0: a fill).
#[derive(Deserialize, Debug)]
struct Part {
    points: Vec<[f32; 2]>,
    pen: f32,
}

fn cases() -> Vec<Case> {
    serde_json::from_str(include_str!("fixtures/shape-cases.json")).unwrap()
}

fn annotation(item: &Value) -> Annotation {
    serde_json::from_value(item.clone()).unwrap_or_else(|error| panic!("{error}: {item}"))
}

struct Fixture {
    dir: TempDir,
}

impl Fixture {
    fn new() -> Self {
        let dir = TempDir::new().unwrap();
        let mut doc = Document::with_version("1.7");
        let pages = doc.new_object_id();
        let contents = doc.add_object(Stream::new(dictionary! {}, b"q Q".to_vec()));
        let page = doc.add_object(dictionary! {
            "Type" => "Page", "Parent" => pages, "Contents" => contents,
            "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
            "Resources" => dictionary! {},
        });
        doc.set_object(
            pages,
            dictionary! { "Type" => "Pages", "Kids" => vec![Object::Reference(page)], "Count" => 1 },
        );
        let root = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages });
        doc.trailer.set("Root", root);
        doc.save(dir.path().join("blank.pdf")).unwrap();
        Self { dir }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    fn blank(&self) -> PathBuf {
        self.path("blank.pdf")
    }

    fn save(&self, items: &[Annotation]) -> (Document, Vec<Option<AnnotationRef>>) {
        let output = self.path("shapes.pdf");
        let written = save_annotations(&self.blank(), &output, items, &[]).unwrap();
        (Document::load(output).unwrap(), written)
    }

    fn image(&self) -> String {
        let path = self.path("stamp.png");
        image::RgbaImage::from_pixel(4, 4, image::Rgba([200, 0, 0, 128]))
            .save(&path)
            .unwrap();
        path.to_string_lossy().into_owned()
    }
}

fn id_of(reference: &Option<AnnotationRef>) -> ObjectId {
    let reference = reference.expect("a written annotation");
    (reference.object, reference.generation)
}

fn numbers(object: &Object) -> Vec<f32> {
    let array = object.as_array().unwrap();
    array.iter().map(|n| n.as_float().unwrap()).collect()
}

fn appearance<'a>(doc: &'a Document, annot: &Dictionary) -> &'a Stream {
    let normal = annot.get(b"AP").unwrap().as_dict().unwrap().get(b"N");
    doc.get_object(normal.unwrap().as_reference().unwrap())
        .unwrap()
        .as_stream()
        .unwrap()
}

fn operations(stream: &Stream) -> Vec<lopdf::content::Operation> {
    let bytes = stream
        .decompressed_content()
        .unwrap_or_else(|_| stream.content.clone());
    Content::decode(&bytes).unwrap().operations
}

/// The paths of a stream, read from its operators.
fn painted_parts(stream: &Stream) -> Vec<Part> {
    let mut parts = Vec::new();
    let (mut points, mut pen) = (Vec::new(), 0.0);
    for step in operations(stream) {
        let values: Vec<f32> = step
            .operands
            .iter()
            .filter_map(|o| o.as_float().ok())
            .collect();
        match step.operator.as_str() {
            "w" => pen = values[0],
            "m" | "l" | "c" => points.push([values[values.len() - 2], values[values.len() - 1]]),
            "f" => parts.push(Part {
                points: std::mem::take(&mut points),
                pen: 0.0,
            }),
            "S" => parts.push(Part {
                points: std::mem::take(&mut points),
                pen,
            }),
            "B" => panic!("a fill and its border are two steps, so each has its own opacity"),
            _ => {}
        }
    }
    parts
}

fn near(left: f32, right: f32) -> bool {
    (left - right).abs() < 0.002
}

fn assert_near(name: &str, found: &[f32], expected: &[f32]) {
    let same =
        found.len() == expected.len() && found.iter().zip(expected).all(|(a, b)| near(*a, *b));
    assert!(same, "{name}: found {found:?}, expected {expected:?}");
}

#[test]
fn each_case_of_the_table_has_its_box_and_its_points_in_the_file() {
    let fixture = Fixture::new();
    for case in cases() {
        let (doc, written) = fixture.save(&[annotation(&case.item)]);
        let annot = doc.get_dictionary(id_of(&written[0])).unwrap();
        assert_near(
            &case.name,
            &numbers(annot.get(b"Rect").unwrap()),
            &case.rect,
        );
        let found = painted_parts(appearance(&doc, annot));
        assert_eq!(found.len(), case.parts.len(), "{}: {found:?}", case.name);
        for (part, expected) in found.iter().zip(&case.parts) {
            assert_near(&case.name, &part.points.concat(), &expected.points.concat());
            assert_near(&case.name, &[part.pen], &[expected.pen]);
        }
    }
}

// Oracle: PDF 32000-1, 12.5.5 algorithm 8.1. When /Matrix is absent and /BBox
// is as large as /Rect, the viewer scales nothing. MuPDF turns the box of a
// note around 0, 0 on a turned page, so that box must start there.
#[test]
fn the_box_holds_all_the_paint_and_no_viewer_scales_it() {
    let fixture = Fixture::new();
    let icons = ["comment", "check", "cross", "key", "note", "insert"].map(note);
    let items: Vec<Value> = cases()
        .into_iter()
        .map(|case| case.item)
        .chain(icons)
        .collect();
    for item in items {
        let (doc, written) = fixture.save(&[annotation(&item)]);
        let annot = doc.get_dictionary(id_of(&written[0])).unwrap();
        let rect = numbers(annot.get(b"Rect").unwrap());
        let stream = appearance(&doc, annot);
        let bbox = numbers(stream.dict.get(b"BBox").unwrap());
        if item["type"] == "note" {
            assert_eq!(bbox, [0.0, 0.0, 20.0, 20.0], "{item}");
            assert_eq!(rect, [200.0, 300.0, 220.0, 320.0], "{item}");
        } else {
            assert_eq!(bbox, rect, "{item}");
        }
        assert!(!stream.dict.has(b"Matrix"), "{item}");
        for part in painted_parts(stream) {
            let half = part.pen / 2.0 - 0.001;
            for [x, y] in part.points {
                let inside = x - half >= bbox[0]
                    && x + half <= bbox[2]
                    && y - half >= bbox[1]
                    && y + half <= bbox[3];
                assert!(
                    inside,
                    "{x} {y} with a pen of {} is outside {bbox:?}: {item}",
                    part.pen
                );
            }
        }
    }
}

fn note(icon: &str) -> Value {
    json!({ "type": "note", "page": 0, "x": 200, "y": 300, "contents": "n", "icon": icon, "color": [1, 0.8, 0.2] })
}

fn rectangle(fill: Value) -> Value {
    json!({ "type": "square", "page": 0, "rect": [200, 300, 320, 340], "border_color": [1, 0, 0],
        "border_width": 4, "border_style": "dashed", "fill_color": fill, "corner_radius": 0 })
}

fn line(changes: Value) -> Value {
    changed(
        json!({ "type": "line", "page": 0, "from": [100, 200], "to": [160, 200], "color": [0, 0.4, 0],
            "width": 2, "style": "solid", "arrow_start": "none", "arrow_end": "none" }),
        changes,
    )
}

fn ink(lines: Value) -> Value {
    json!({ "type": "ink", "page": 0, "lines": lines, "color": [0, 0, 1], "width": 3, "opacity": 0.5, "smoothing": true })
}

fn highlight(quads: Value) -> Value {
    json!({ "type": "highlight", "page": 0, "quads": quads, "color": [1, 1, 0], "opacity": 0.5 })
}

fn changed(mut item: Value, changes: Value) -> Value {
    for (key, value) in changes.as_object().unwrap() {
        item[key] = value.clone();
    }
    item
}

/// One item of each kind that the app writes.
fn each_kind(fixture: &Fixture) -> Vec<Value> {
    vec![
        highlight(json!([[200, 340, 320, 340, 200, 300, 320, 300]])),
        note("comment"),
        rectangle(json!([0, 0, 1, 0.4])),
        changed(rectangle(json!(null)), json!({ "type": "circle" })),
        line(json!({ "arrow_end": "open_arrow" })),
        ink(json!([[[200, 300], [260, 340]]])),
        json!({ "type": "free_text", "page": 0, "rect": [30, 100, 270, 140], "contents": "text",
            "style": text_style(), "background_fill": null, "border_color": [0, 0, 0],
            "border_width": 0, "auto_resize": false }),
        json!({ "type": "stamp", "page": 0, "rect": [30, 200, 130, 240], "image_path": fixture.image(),
            "scale": 1, "rotation": 0, "opacity": 1 }),
    ]
}

fn text_style() -> Value {
    serde_json::to_value(pdf_editor_lib::services::text_style::TextStyle::default()).unwrap()
}

// Oracle: PDF 32000-1, table 165, bit 3. A program that obeys it does not
// print an annotation without this flag. No other flag is set.
#[test]
fn every_annotation_has_the_print_flag() {
    let fixture = Fixture::new();
    let field = json!({ "type": "form_field", "page": 0, "rect": [100, 600, 240, 622], "name": "Name",
        "kind": "text", "multiline": false, "font_size": 12 });
    for item in each_kind(&fixture).into_iter().chain([field]) {
        let (doc, written) = fixture.save(&[annotation(&item)]);
        let annot = doc.get_dictionary(id_of(&written[0])).unwrap();
        assert_eq!(annot.get(b"F").ok(), Some(&Object::Integer(4)), "{item}");
    }
}

/// The opacity in force at each paint step.
fn opacities(doc: &Document, annot: &Dictionary) -> Vec<(String, f32, bool)> {
    let stream = appearance(doc, annot);
    let states = stream.dict.get(b"Resources").and_then(Object::as_dict);
    let states = states
        .and_then(|r| r.get(b"ExtGState"))
        .and_then(Object::as_dict);
    let (mut now, mut found) = ((1.0, false), Vec::new());
    for step in operations(stream) {
        match step.operator.as_str() {
            "Q" => now = (1.0, false),
            "gs" => {
                let name = step.operands[0].as_name().unwrap();
                let state = states
                    .as_ref()
                    .unwrap()
                    .get(name)
                    .unwrap()
                    .as_dict()
                    .unwrap();
                let alpha = state.get(b"ca").unwrap().as_float().unwrap();
                assert_eq!(state.get(b"CA").unwrap().as_float().unwrap(), alpha);
                let blend = state.get(b"BM").and_then(Object::as_name);
                now = (alpha, blend.is_ok_and(|name| name == b"Multiply"));
            }
            "f" | "S" => found.push((step.operator, now.0, now.1)),
            _ => {}
        }
    }
    found
}

// Oracle: controller call 18, "The alpha of a fill does not change the border",
// and the brief: "a highlight multiplies with the text under it".
#[test]
fn only_the_fill_the_highlight_and_the_ink_are_transparent() {
    let fixture = Fixture::new();
    let look = |item: Value| {
        let (doc, written) = fixture.save(&[annotation(&item)]);
        opacities(&doc, doc.get_dictionary(id_of(&written[0])).unwrap())
    };
    let step = |name: &str, alpha, multiply| (name.to_string(), alpha, multiply);
    let filled = rectangle(json!([0, 0, 1, 0.4]));
    let both = vec![step("f", 0.4, false), step("S", 1.0, false)];
    assert_eq!(look(filled.clone()), both);
    assert_eq!(look(changed(filled, json!({ "type": "circle" }))), both);
    let quads = json!([[200, 340, 320, 340, 200, 300, 320, 300]]);
    assert_eq!(look(highlight(quads)), [step("f", 0.5, true)]);
    assert_eq!(
        look(ink(json!([[[1, 2], [30, 40]], [[5, 6], [7, 80]]]))),
        [step("S", 0.5, false)]
    );
    assert_eq!(look(line(json!({}))), [step("S", 1.0, false)]);
}

// Oracle: `build_bs`, whose /D the file already had for a dashed line, and plan
// 177 A6, call 21, for the dots: in the stream round ones (no length, round
// ends), as big as the pen and with even steps. The line has 60 points and a pen
// of 2, the rectangle 320 points around it and a pen of 4. The dictionary is for
// a program that draws with flat ends, so its dot has the length of the pen.
#[test]
fn the_dash_of_the_stream_is_the_dash_of_the_dictionary() {
    let fixture = Fixture::new();
    let lines = || (line(json!({})), "style");
    let rectangles = || (rectangle(json!(null)), "border_style");
    let same = |dash: &[f32]| (dash.to_vec(), dash.to_vec(), vec![]);
    let round_ends = vec![1.0];
    for (style, (item, key), (dash, drawn_dash, ends)) in [
        ("solid", lines(), same(&[])),
        ("solid", rectangles(), same(&[])),
        ("dashed", lines(), same(&[3.0, 3.0])),
        ("dashed", rectangles(), same(&[3.0, 3.0])),
        (
            "dotted",
            lines(),
            (vec![2.0, 2.0], vec![0.0, 4.0], round_ends.clone()),
        ),
        (
            "dotted",
            rectangles(),
            (vec![4.0, 4.0], vec![0.0, 8.0], round_ends),
        ),
    ] {
        let (doc, written) = fixture.save(&[annotation(&changed(item, json!({ key: style })))]);
        let annot = doc.get_dictionary(id_of(&written[0])).unwrap();
        let border = annot.get(b"BS").unwrap().as_dict().unwrap();
        assert_eq!(
            border.get(b"D").map(numbers).unwrap_or_default(),
            dash,
            "{style} {key}"
        );
        let steps = operations(appearance(&doc, annot));
        let drawn = steps.iter().find(|step| step.operator == "d");
        let drawn = drawn.map(|step| numbers(&step.operands[0]));
        assert_eq!(drawn.unwrap_or_default(), drawn_dash, "{style} {key}");
        let caps = steps.iter().filter(|step| step.operator == "J");
        let caps: Vec<f32> = caps
            .map(|step| step.operands[0].as_float().unwrap())
            .collect();
        assert_eq!(caps, ends, "{style} {key}");
    }
}

// Oracle: PDF 32000-1, table 177: /RD is the distance from /Rect to the shape.
#[test]
fn rd_gives_a_program_the_rectangle_that_the_user_set() {
    let fixture = Fixture::new();
    for kind in ["square", "circle"] {
        let item = changed(rectangle(json!(null)), json!({ "type": kind }));
        let (doc, written) = fixture.save(&[annotation(&item)]);
        let annot = doc.get_dictionary(id_of(&written[0])).unwrap();
        assert_eq!(
            numbers(annot.get(b"Rect").unwrap()),
            [198.0, 298.0, 322.0, 342.0]
        );
        assert_eq!(numbers(annot.get(b"RD").unwrap()), [2.0; 4]);
    }
}

/// Items that paint nothing. JSON has no NaN, so the page sends `null`.
fn nothing_to_draw() -> Vec<(&'static str, Value)> {
    let square = |changes| changed(rectangle(json!(null)), changes);
    vec![
        ("no quads", highlight(json!([]))),
        (
            "a null in a quad",
            highlight(json!([[1, 2, 3, 4, 5, 6, 7, null]])),
        ),
        (
            "a flat quad",
            highlight(json!([[1, 2, 30, 2, 1, 2, 30, 2]])),
        ),
        (
            "a note with no place",
            changed(note("key"), json!({ "y": null })),
        ),
        (
            "a null corner",
            square(json!({ "rect": [1, null, 30, 40] })),
        ),
        (
            "a null corner of an ellipse",
            square(json!({ "type": "circle", "rect": [null, 2, 30, 40] })),
        ),
        (
            "no border and no fill",
            square(json!({ "border_width": 0 })),
        ),
        ("a null end", line(json!({ "to": [null, 2] }))),
        (
            "a line with no length and no ends",
            line(json!({ "to": [100, 200] })),
        ),
        (
            "a number that is too large",
            line(json!({ "to": [1e39, 200] })),
        ),
        ("no strokes", ink(json!([]))),
        ("an empty stroke", ink(json!([[]]))),
        ("a stroke with one point", ink(json!([[[1, 2]]]))),
        (
            "a stroke that stays on one point",
            ink(json!([[[1, 2], [1, 2]]])),
        ),
        ("a null in a stroke", ink(json!([[[1, 2], [null, 40]]]))),
    ]
}

// N11, false alarm. Oracle: the brief: "The save never fails because of it."
// Such an item is not written, as an empty text is not, and the others are.
#[test]
fn n11_an_item_with_nothing_to_draw_does_not_stop_the_save() {
    let fixture = Fixture::new();
    for (name, item) in nothing_to_draw() {
        let good = annotation(&rectangle(json!(null)));
        let (doc, written) = fixture.save(&[annotation(&item), good]);
        assert_eq!(written[0], None, "{name}");
        let page = *doc.get_pages().get(&1).unwrap();
        let kept: Vec<_> = doc.get_page_annotations(page).unwrap();
        assert_eq!(kept.len(), 1, "{name}");
        assert_eq!(
            kept[0].get(b"Subtype").unwrap().as_name().unwrap(),
            b"Square",
            "{name}"
        );
    }
}

fn save_over(
    input: &Path,
    output: &Path,
    items: &[Annotation],
    replaced: &[AnnotationRef],
) -> Vec<AnnotationRef> {
    let written = save_annotations(input, output, items, replaced).unwrap();
    written.into_iter().flatten().collect()
}

// Oracle: the brief: "No orphan object stays."
#[test]
fn a_replaced_or_removed_item_leaves_no_object_in_the_file() {
    let fixture = Fixture::new();
    let (first, second) = (fixture.path("first.pdf"), fixture.path("second.pdf"));
    let count = |path: &Path| Document::load(path).unwrap().objects.len();
    for item in each_kind(&fixture) {
        // The font of a text is in the resources of the page, so it stays.
        if item["type"] == "free_text" {
            continue;
        }
        let item = annotation(&item);
        let written = save_over(&fixture.blank(), &first, std::slice::from_ref(&item), &[]);
        assert_eq!(written.len(), 1, "{item:?}");
        save_over(&first, &second, std::slice::from_ref(&item), &written);
        assert_eq!(count(&second), count(&first), "replaced: {item:?}");
        save_over(&first, &second, &[], &written);
        assert_eq!(count(&second), count(&fixture.blank()), "removed: {item:?}");
    }
}

// A picture that a second stamp also shows stays when the first one goes.
#[test]
fn a_removed_stamp_keeps_a_picture_that_another_item_shows() {
    let fixture = Fixture::new();
    let (first, shared, output) = (
        fixture.path("a.pdf"),
        fixture.path("b.pdf"),
        fixture.path("c.pdf"),
    );
    let stamp = annotation(&each_kind(&fixture)[7]);
    let written = save_over(&fixture.blank(), &first, &[stamp.clone(), stamp], &[]);
    let mut doc = Document::load(&first).unwrap();
    let image_of = |doc: &Document, item: &AnnotationRef| {
        let annot = doc.get_dictionary((item.object, item.generation)).unwrap();
        let resources = appearance(doc, annot)
            .dict
            .get(b"Resources")
            .unwrap()
            .as_dict()
            .unwrap();
        let images = resources.get(b"XObject").unwrap().as_dict().unwrap();
        images.get(b"Im0").unwrap().as_reference().unwrap()
    };
    let picture = image_of(&doc, &written[0]);
    let annot = doc
        .get_dictionary((written[1].object, written[1].generation))
        .unwrap();
    let normal = annot
        .get(b"AP")
        .unwrap()
        .as_dict()
        .unwrap()
        .get(b"N")
        .unwrap()
        .as_reference()
        .unwrap();
    let resources = doc.get_object_mut(normal).unwrap().as_stream_mut().unwrap();
    resources.dict.set(
        "Resources",
        dictionary! { "XObject" => dictionary! { "Im0" => picture } },
    );
    doc.save(&shared).unwrap();

    save_over(&shared, &output, &[], &written[..1]);
    let saved = Document::load(&output).unwrap();
    assert_eq!(image_of(&saved, &written[1]), picture);
    assert!(saved.get_object(picture).unwrap().as_stream().is_ok());
}

// Oracle: the brief of part W. The box of a shape at the edge of the page
// passes the page by half of the pen, so no viewer makes the shape smaller.
#[test]
fn a_shape_at_the_edge_of_the_page_keeps_its_whole_pen() {
    let fixture = Fixture::new();
    let item = json!({
        "type": "square", "page": 0, "rect": [0, 0, 612, 792], "border_color": [0, 0, 0],
        "border_width": 4, "border_style": "solid", "fill_color": null, "corner_radius": 0
    });
    let (doc, written) = fixture.save(&[annotation(&item)]);
    let annot = doc.get_dictionary(id_of(&written[0])).unwrap();
    let expected = [-2.0, -2.0, 614.0, 794.0];
    assert_eq!(numbers(annot.get(b"Rect").unwrap()), expected);
    let bbox = appearance(&doc, annot).dict.get(b"BBox").unwrap();
    assert_eq!(numbers(bbox), expected);
}

// Oracle: plan 177 A6, controller call 5. The pages of a file with a password
// for opening cannot be read, so the save fails; before, it said "done" and
// wrote no item. A file that only limits its use is written.
#[test]
fn a_document_that_needs_a_password_is_no_silent_success() {
    let fixture = Fixture::new();
    let output = fixture.path("shapes.pdf");
    let pdfs = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/pdfs");
    let items = [annotation(&note("key"))];

    let locked = pdfs.join("password-open.pdf");
    let error = save_annotations(&locked, &output, &items, &[]).unwrap_err();
    assert_eq!(AppError::from(error).key(), "password_required");
    assert!(!output.exists());

    let limited = pdfs.join("password-permission.pdf");
    let written = save_annotations(&limited, &output, &items, &[]).unwrap();
    let doc = Document::load(&output).unwrap();
    let annot = doc.get_dictionary(id_of(&written[0])).unwrap();
    assert!(!painted_parts(appearance(&doc, annot)).is_empty());
}

// Oracle: `src/lib/noteIcons.json`. Each icon starts at a place of its own.
#[test]
fn each_note_gets_the_icon_that_the_user_chose() {
    let fixture = Fixture::new();
    let starts = [
        ("comment", [3.0, 18.5]),
        ("check", [1.5, 9.5]),
        ("cross", [1.5, 15.5]),
        ("key", [10.77, 11.5]),
        ("note", [3.0, 1.0]),
        ("insert", [10.0, 18.0]),
    ];
    for (icon, start) in starts {
        let (doc, written) = fixture.save(&[annotation(&note(icon))]);
        let annot = doc.get_dictionary(id_of(&written[0])).unwrap();
        let parts = painted_parts(appearance(&doc, annot));
        assert_near(icon, &parts[0].points[0], &start);
    }
}
