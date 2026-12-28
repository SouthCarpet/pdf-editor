//! Oracle: plan 177 A5, controller calls 7 and 19, and the brief of part S
//! ("A watermark goes into the content of a page the app did not make"). The
//! tests read the saved file, run its page content with `drawn_pictures` and
//! ask where the picture is on the page that the user sees.
use super::*;
use lopdf::content::Content;
use std::path::PathBuf;

const MIDDLE: StampPlace = StampPlace {
    spot: PageSpot::Middle,
    width: 0.8,
    angle: 0.0,
};
const DIAGONAL: StampPlace = StampPlace {
    angle: 45.0,
    ..MIDDLE
};

struct Fixture {
    folder: tempfile::TempDir,
}

impl Fixture {
    fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        Self { folder }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.folder.path().join(name)
    }

    /// A picture that does not compress, so a second copy shows in the size.
    fn picture(&self, width: u32, height: u32) -> PathBuf {
        let mut state = 1u32;
        let noise = image::RgbaImage::from_fn(width, height, |_, _| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            image::Rgba(state.to_be_bytes())
        });
        let path = self.path("stamp.png");
        noise.save(&path).unwrap();
        path
    }

    fn stamp(&self, doc: &mut Document, place: StampPlace, pages: &[u32]) -> Document {
        let picture = self.picture(40, 20);
        doc.save(self.path("in.pdf")).unwrap();
        let output = self.path("out.pdf");
        stamp_pages(
            &self.path("in.pdf"),
            &output,
            &picture,
            &place,
            Some(pages),
            0.25,
        )
        .unwrap();
        load_guarded(&output).unwrap()
    }
}

/// A document whose pages have these dictionaries. `parent` goes into the
/// node above them, as inherited values.
fn document(pages: Vec<Dictionary>, parent: Dictionary) -> Document {
    let mut doc = Document::with_version("1.7");
    add_page_tree(&mut doc, pages, parent);
    doc
}

fn add_page_tree(doc: &mut Document, pages: Vec<Dictionary>, mut parent: Dictionary) {
    let tree = doc.new_object_id();
    let count = pages.len() as i64;
    let kids: Vec<Object> = pages
        .into_iter()
        .map(|mut page| {
            page.set("Type", "Page");
            page.set("Parent", tree);
            Object::Reference(doc.add_object(page))
        })
        .collect();
    parent.set("Type", "Pages");
    parent.set("Kids", kids);
    parent.set("Count", count);
    doc.objects.insert(tree, parent.into());
    let catalog = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => tree });
    doc.trailer.set("Root", catalog);
}

fn area(numbers: [i64; 4]) -> Object {
    numbers
        .iter()
        .map(|side| Object::from(*side))
        .collect::<Vec<_>>()
        .into()
}

fn letter() -> Dictionary {
    dictionary! { "MediaBox" => area([0, 0, 600, 800]) }
}

fn stream(doc: &mut Document, content: &str) -> ObjectId {
    doc.add_object(Stream::new(Dictionary::new(), content.as_bytes().to_vec()))
}

fn page_id(doc: &Document, number: u32) -> ObjectId {
    doc.get_pages()[&number]
}

type Matrix = [f32; 6];

/// `first` and then `second`, as `cm` joins them.
fn joined(first: Matrix, second: Matrix) -> Matrix {
    let [a, b, c, d, e, f] = first;
    let [g, h, i, j, k, l] = second;
    [
        a * g + b * i,
        a * h + b * j,
        c * g + d * i,
        c * h + d * j,
        e * g + f * i + k,
        e * h + f * j + l,
    ]
}

/// Each `/name Do` of the page: the name, the matrix, and whether the state
/// had a colour or a look that the page left behind.
struct DrawnPicture {
    name: String,
    matrix: Matrix,
    state: Vec<String>,
}

fn drawn_pictures(doc: &Document, page: ObjectId) -> Vec<DrawnPicture> {
    let content = Content::decode(&doc.get_page_content(page)).unwrap();
    let first = ([1.0, 0.0, 0.0, 1.0, 0.0, 0.0], Vec::new());
    let (mut state, mut kept): ((Matrix, Vec<String>), Vec<_>) = (first, Vec::new());
    let mut drawn = Vec::new();
    for operation in &content.operations {
        let name = || {
            let name = operation.operands[0].as_name().unwrap();
            String::from_utf8(name.to_vec()).unwrap()
        };
        match operation.operator.as_str() {
            "q" => kept.push(state.clone()),
            // A `Q` too many does nothing in a reader.
            "Q" => state = kept.pop().unwrap_or(state),
            "cm" => {
                let numbers: Vec<f32> = operation
                    .operands
                    .iter()
                    .map(|number| number.as_float().unwrap())
                    .collect();
                state.0 = joined(numbers.try_into().unwrap(), state.0);
            }
            "gs" => state.1.push(name()),
            "rg" | "g" | "Tr" => state.1.push(operation.operator.clone()),
            "Do" => drawn.push(DrawnPicture {
                name: name(),
                matrix: state.0,
                state: state.1.clone(),
            }),
            _ => {}
        }
    }
    assert!(kept.is_empty(), "each q has its Q");
    drawn
}

fn the_stamp(doc: &Document, page: ObjectId) -> DrawnPicture {
    let mut drawn = drawn_pictures(doc, page);
    drawn.pop().expect("the page draws the stamp last")
}

/// The matrix of the stamp on the page as the user sees it: turned by
/// `/Rotate` with the clock, and with the corner of `seen` at 0, 0.
fn as_seen(matrix: Matrix, [x0, y0, x1, y1]: [f32; 4], rotate: i32) -> Matrix {
    let view = match rotate {
        0 => [1.0, 0.0, 0.0, 1.0, -x0, -y0],
        90 => [0.0, -1.0, 1.0, 0.0, -y0, x1],
        180 => [-1.0, 0.0, 0.0, -1.0, x1, y1],
        270 => [0.0, 1.0, -1.0, 0.0, y1, -x0],
        _ => unreachable!(),
    };
    joined(matrix, view)
}

fn assert_near(actual: Matrix, expected: Matrix, what: &str) {
    let is_near = actual
        .iter()
        .zip(expected)
        .all(|(a, e)| (a - e).abs() < 0.05);
    assert!(is_near, "{what}: {actual:?} is not {expected:?}");
}

fn image_count(doc: &Document) -> usize {
    let is_image = |object: &&Object| {
        let subtype = object
            .as_stream()
            .and_then(|stream| stream.dict.get(b"Subtype"));
        subtype
            .and_then(Object::as_name)
            .is_ok_and(|name| name == b"Image")
    };
    doc.objects.values().filter(is_image).count()
}

#[test]
fn a_watermark_on_100_pages_has_one_picture() {
    let files = Fixture::new();
    let picture = files.picture(200, 100);
    let mut doc = document(vec![letter(); 100], Dictionary::new());
    doc.save(files.path("in.pdf")).unwrap();
    let pages: Vec<u32> = (1..=100).collect();

    let output = files.path("out.pdf");
    stamp_pages(
        &files.path("in.pdf"),
        &output,
        &picture,
        &DIAGONAL,
        None,
        0.25,
    )
    .unwrap();

    let stamped = load_guarded(&output).unwrap();
    assert_eq!(image_count(&stamped), 2, "the picture and its soft mask");
    for page in pages {
        assert_eq!(drawn_pictures(&stamped, page_id(&stamped, page)).len(), 1);
    }
    // 200 x 100 pixels of noise take 80 000 bytes, and a page takes about
    // 600. A second picture would pass the limit.
    let size = std::fs::metadata(&output).unwrap().len();
    assert!((80_000..150_000).contains(&size), "{size} bytes");
}

/// 0.8 of the page width, the form of the picture (40 x 20), and the middle.
#[test]
fn a_watermark_is_upright_in_the_middle_of_what_the_user_sees() {
    let media = [0, 0, 600, 800];
    let crop = [50, 100, 350, 600];
    let files = Fixture::new();
    for rotate in [0, 90, 180, 270] {
        for seen in [media, crop] {
            let page = dictionary! {
                "MediaBox" => area(media),
                "CropBox" => area(seen),
                "Rotate" => rotate,
                "UserUnit" => 2.5,
            };
            let mut doc = document(vec![page], Dictionary::new());
            let stamped = files.stamp(&mut doc, MIDDLE, &[1]);

            let seen = seen.map(|side| side as f32);
            let (mut width, mut height) = (seen[2] - seen[0], seen[3] - seen[1]);
            if rotate % 180 == 90 {
                (width, height) = (height, width);
            }
            let stamp = the_stamp(&stamped, page_id(&stamped, 1));
            let (w, h) = (width * 0.8, width * 0.4);
            assert_near(
                as_seen(stamp.matrix, seen, rotate),
                [w, 0.0, 0.0, h, (width - w) / 2.0, (height - h) / 2.0],
                &format!("rotate {rotate}, visible {seen:?}"),
            );
        }
    }
}

#[test]
fn a_watermark_turns_against_the_clock_and_stays_on_the_page() {
    let files = Fixture::new();
    let mut doc = document(vec![letter()], Dictionary::new());
    let stamped = files.stamp(&mut doc, DIAGONAL, &[1]);
    // 480 x 240 turned by 45 degrees takes 509 x 509 of 600 x 800.
    let side = |length: f32| length * std::f32::consts::FRAC_1_SQRT_2;
    let (long, short) = (side(480.0), side(240.0));
    let expected = [
        long,
        long,
        -short,
        short,
        300.0 - (long - short) / 2.0,
        400.0 - (long + short) / 2.0,
    ];
    let page = page_id(&stamped, 1);
    assert_near(the_stamp(&stamped, page).matrix, expected, "45 degrees");

    // A wide and low page: the picture gets smaller, not cut.
    let strip = dictionary! { "MediaBox" => area([0, 0, 600, 60]) };
    let mut doc = document(vec![strip], Dictionary::new());
    let stamped = files.stamp(&mut doc, DIAGONAL, &[1]);
    let [a, b, c, d, e, f] = the_stamp(&stamped, page_id(&stamped, 1)).matrix;
    let ys = [f, f + b, f + d, f + b + d];
    let xs = [e, e + a, e + c, e + a + c];
    assert!(ys.iter().all(|y| (0.0..=60.0).contains(y)), "{ys:?}");
    assert!(xs.iter().all(|x| (0.0..=600.0).contains(x)), "{xs:?}");
    assert!((a / b - 1.0).abs() < 0.01, "still 45 degrees");
}

#[test]
fn a_stamp_goes_to_each_of_the_nine_places() {
    let files = Fixture::new();
    // The margin is 3 % of 600. The picture is 120 x 60.
    let (left, center, right) = (18.0, 240.0, 462.0);
    let (bottom, middle, top) = (18.0, 370.0, 722.0);
    for (spot, x, y) in [
        (PageSpot::TopLeft, left, top),
        (PageSpot::Top, center, top),
        (PageSpot::TopRight, right, top),
        (PageSpot::Left, left, middle),
        (PageSpot::Middle, center, middle),
        (PageSpot::Right, right, middle),
        (PageSpot::BottomLeft, left, bottom),
        (PageSpot::Bottom, center, bottom),
        (PageSpot::BottomRight, right, bottom),
    ] {
        let place = StampPlace {
            spot,
            width: 0.2,
            angle: 0.0,
        };
        let mut doc = document(vec![letter()], Dictionary::new());
        let stamped = files.stamp(&mut doc, place, &[1]);
        let stamp = the_stamp(&stamped, page_id(&stamped, 1));
        assert_near(
            stamp.matrix,
            [120.0, 0.0, 0.0, 60.0, x, y],
            &format!("{spot:?}"),
        );
    }
}

/// The states that old content leaves behind. Each one would move, scale or
/// colour a stamp that only follows it.
#[test]
fn old_content_does_not_reach_the_watermark() {
    let files = Fixture::new();
    for content in [
        "0.1 0 0 0.1 300 20 cm 1 0 0 rg 0 0 10 10 re f",
        "q 2 0 0 2 0 0 cm 3 Tr",
        "q q 5 0 0 5 9 9 cm Q",
        "Q 3 0 0 3 0 0 cm",
        "Q Q Q 3 0 0 3 0 0 cm q 2 0 0 2 0 0 cm",
        "(q q q) Tj % q q\n/q gs 4 0 0 4 0 0 cm",
        "",
    ] {
        let mut doc = document(vec![letter()], Dictionary::new());
        let contents = stream(&mut doc, content);
        let page = page_id(&doc, 1);
        doc.get_dictionary_mut(page)
            .unwrap()
            .set("Contents", contents);

        let stamped = files.stamp(&mut doc, MIDDLE, &[1]);

        let stamp = the_stamp(&stamped, page_id(&stamped, 1));
        assert_near(stamp.matrix, [480.0, 0.0, 0.0, 240.0, 60.0, 280.0], content);
        assert_eq!(stamp.state, ["PdfEditorStamp1"], "{content}");
    }
}

/// The wrap must not change the old picture: it keeps its own state.
#[test]
fn old_content_looks_as_before() {
    let files = Fixture::new();
    let mut doc = document(vec![letter()], Dictionary::new());
    let parts = ["2 0 0 2 0 0 cm 0 g", "10 0 0 10 5 5 cm /Old Do"];
    let parts = parts.map(|part| Object::Reference(stream(&mut doc, part)));
    let page = page_id(&doc, 1);
    let page = doc.get_dictionary_mut(page).unwrap();
    page.set("Contents", parts.to_vec());

    let stamped = files.stamp(&mut doc, MIDDLE, &[1]);

    let drawn = drawn_pictures(&stamped, page_id(&stamped, 1));
    assert_eq!(drawn.len(), 2);
    assert_eq!(drawn[0].name, "Old");
    assert_eq!(drawn[0].matrix, [20.0, 0.0, 0.0, 20.0, 10.0, 10.0]);
    assert_eq!(drawn[0].state, ["g"]);
}

/// The content of the page that the user left out, with its resources.
fn page_parts(doc: &Document, number: u32) -> (Vec<u8>, Option<Dictionary>) {
    let page = page_id(doc, number);
    let resources = inherited_page_value(doc, page, b"Resources").unwrap();
    let resources = resources.map(|value| value.as_dict().unwrap().clone());
    (doc.get_page_content(page), resources)
}

#[test]
fn a_page_that_the_user_left_out_stays_as_it_was() {
    type Share = fn(&mut Document, [ObjectId; 2]);
    let shares: [(&str, Share); 5] = [
        ("one stream", |doc, pages| {
            let shared = stream(doc, "/Old Do");
            for page in pages {
                doc.get_dictionary_mut(page)
                    .unwrap()
                    .set("Contents", shared);
            }
        }),
        ("one array object", |doc, pages| {
            let part = Object::Reference(stream(doc, "/Old Do"));
            let shared = doc.add_object(vec![part]);
            for page in pages {
                doc.get_dictionary_mut(page)
                    .unwrap()
                    .set("Contents", shared);
            }
        }),
        ("one resources object", |doc, pages| {
            let shared = doc.add_object(dictionary! { "XObject" => dictionary! {} });
            for page in pages {
                doc.get_dictionary_mut(page)
                    .unwrap()
                    .set("Resources", shared);
            }
        }),
        ("one XObject dictionary", |doc, pages| {
            let shared = doc.add_object(dictionary! {});
            for page in pages {
                let own = dictionary! { "XObject" => shared, "ExtGState" => shared };
                doc.get_dictionary_mut(page).unwrap().set("Resources", own);
            }
        }),
        ("the resources of the parent", |doc, pages| {
            let page = doc.get_dictionary(pages[0]).unwrap();
            let tree = page.get(b"Parent").unwrap().as_reference().unwrap();
            let resources = dictionary! { "XObject" => dictionary! {} };
            doc.get_dictionary_mut(tree)
                .unwrap()
                .set("Resources", resources);
        }),
    ];
    let files = Fixture::new();
    for (name, share) in shares {
        let mut doc = document(vec![letter(), letter()], Dictionary::new());
        let pages = [page_id(&doc, 1), page_id(&doc, 2)];
        share(&mut doc, pages);
        let before = page_parts(&doc, 2);

        let stamped = files.stamp(&mut doc, MIDDLE, &[1]);

        let stamp = the_stamp(&stamped, page_id(&stamped, 1));
        assert_eq!(stamp.name, "PdfEditorStamp1", "{name}");
        let (content, resources) = page_parts(&stamped, 2);
        assert_eq!(content, before.0, "{name}");
        assert_eq!(resources, before.1, "{name}");
        // Also not through a dictionary that both pages point to.
        let shown = format!("{:?}", stamped.objects);
        let named = shown.matches("PdfEditorStamp1").count();
        assert_eq!(named, 2, "{name}: one image name and one look name");
    }
}

#[test]
fn one_page_object_in_two_places_gets_a_watermark_on_one_of_them() {
    let files = Fixture::new();
    let mut doc = document(vec![letter(), letter()], Dictionary::new());
    let tree = doc
        .catalog()
        .unwrap()
        .get(b"Pages")
        .unwrap()
        .as_reference()
        .unwrap();
    let twice = vec![Object::Reference(page_id(&doc, 1)); 2];
    doc.get_dictionary_mut(tree).unwrap().set("Kids", twice);

    let stamped = files.stamp(&mut doc, MIDDLE, &[2]);

    let on = |page| drawn_pictures(&stamped, page_id(&stamped, page)).len();
    assert_eq!((on(1), on(2)), (0, 1));
}

#[test]
fn a_name_that_the_page_uses_is_not_replaced() {
    let files = Fixture::new();
    let mut doc = document(vec![letter()], Dictionary::new());
    let old = stream(&mut doc, "old");
    let look = doc.add_object(dictionary! { "Type" => "ExtGState", "LW" => 7 });
    let resources = dictionary! {
        "XObject" => dictionary! { "PdfEditorStamp1" => old, "PdfEditorStamp2" => old },
        "ExtGState" => dictionary! { "PdfEditorStamp1" => look },
        "Font" => dictionary! { "F1" => old },
    };
    let page = page_id(&doc, 1);
    doc.get_dictionary_mut(page)
        .unwrap()
        .set("Resources", resources.clone());

    let stamped = files.stamp(&mut doc, MIDDLE, &[1]);

    let stamp = the_stamp(&stamped, page_id(&stamped, 1));
    assert_eq!(stamp.name, "PdfEditorStamp3");
    assert_eq!(stamp.state, ["PdfEditorStamp2"]);
    let (_, after) = page_parts(&stamped, 1);
    let after = after.unwrap();
    for (category, entries) in &resources {
        let kept = after.get(category).unwrap().as_dict().unwrap();
        for (name, object) in entries.as_dict().unwrap() {
            assert_eq!(kept.get(name).unwrap(), object);
        }
    }
}

/// The opacity is in the look, and the transparency of the picture in the
/// soft mask. Both need version 1.4.
#[test]
fn the_opacity_and_the_alpha_are_in_the_file() {
    let files = Fixture::new();
    let mut doc = document(vec![letter()], Dictionary::new());
    doc.version = "1.3".into();
    let stamped = files.stamp(&mut doc, MIDDLE, &[1]);

    let (_, resources) = page_parts(&stamped, 1);
    let resources = resources.unwrap();
    let entry = |category: &[u8]| {
        let entries = resources.get(category).unwrap().as_dict().unwrap();
        entries
            .get(b"PdfEditorStamp1")
            .unwrap()
            .as_reference()
            .unwrap()
    };
    let look = stamped.get_dictionary(entry(b"ExtGState")).unwrap();
    for key in [b"ca", b"CA"] {
        assert_eq!(look.get(key).unwrap().as_float().unwrap(), 0.25);
    }
    let image = stamped
        .get_object(entry(b"XObject"))
        .unwrap()
        .as_stream()
        .unwrap();
    let mask = image.dict.get(b"SMask").unwrap().as_reference().unwrap();
    let mask = stamped.get_object(mask).unwrap().as_stream().unwrap();
    let picture = image::open(files.path("stamp.png")).unwrap().into_rgba8();
    let alpha: Vec<u8> = picture.pixels().map(|pixel| pixel.0[3]).collect();
    assert_eq!(mask.decompressed_content().unwrap(), alpha);
    assert_eq!(stamped.version, "1.4");
}

#[test]
fn a_request_that_makes_no_sense_writes_nothing() {
    let files = Fixture::new();
    let picture = files.picture(4, 4);
    document(vec![letter(); 3], Dictionary::new())
        .save(files.path("in.pdf"))
        .unwrap();
    let width = |width| StampPlace { width, ..MIDDLE };
    let wrong = "invalid_argument";
    let requests: [(&str, StampPlace, &[u32], f32, &str); 8] = [
        ("no page", MIDDLE, &[], 0.5, "no_pages"),
        ("a page after the end", MIDDLE, &[1, 4], 0.5, "page_missing"),
        ("page 0", MIDDLE, &[0], 0.5, "page_missing"),
        ("no width", width(0.0), &[1], 0.5, wrong),
        ("wider than the page", width(1.5), &[1], 0.5, wrong),
        ("no number", width(f32::NAN), &[1], 0.5, wrong),
        ("more than opaque", MIDDLE, &[1], 1.1, wrong),
        ("less than nothing", MIDDLE, &[1], -0.1, wrong),
    ];
    let output = files.path("out.pdf");
    for (name, place, pages, opacity, key) in requests {
        let result = stamp_pages(
            &files.path("in.pdf"),
            &output,
            &picture,
            &place,
            Some(pages),
            opacity,
        );
        assert_eq!(result.unwrap_err().key(), key, "{name}");
        assert!(!output.exists(), "{name}");
    }
}

#[test]
fn a_file_that_cannot_be_changed_stays_as_it_was() {
    let files = Fixture::new();
    let picture = files.picture(4, 4);
    let fixtures = Path::new(FIXTURES);
    document(vec![letter()], Dictionary::new())
        .save(files.path("good.pdf"))
        .unwrap();
    let nested = format!(
        "%PDF-1.7\n1 0 obj\n{}{}\nendobj\n",
        "[".repeat(5000),
        "]".repeat(5000)
    );
    std::fs::write(files.path("nested.pdf"), nested).unwrap();
    let gone = files.path("gone.png");
    let output = files.path("out.pdf");
    std::fs::write(&output, "old").unwrap();
    for (input, picture, key) in [
        (
            fixtures.join("password-open.pdf"),
            &picture,
            "password_required",
        ),
        (files.path("nested.pdf"), &picture, "pdf_nested"),
        (files.path("good.pdf"), &gone, "picture_missing"),
    ] {
        let result = stamp_pages(&input, &output, picture, &MIDDLE, Some(&[1]), 0.5);
        assert_eq!(result.unwrap_err().key(), key, "{}", input.display());
        assert_eq!(std::fs::read(&output).unwrap(), b"old");
    }
}

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/pdfs");
