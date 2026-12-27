//! The copy looks as the document does.
use super::*;
use crate::services::annotations::{save_annotations, Annotation};
use lopdf::{Dictionary, ObjectId, Stream};

type Draw = fn(&mut Paper, usize);

/// One page for each item, so that a failure names the item.
const CASES: [(&str, Draw); 11] = [
    ("stamp", |paper, page| {
        stamp(paper, page, [100, 100, 150, 125]);
    }),
    ("partly outside the page", |paper, page| {
        stamp(paper, page, [270, 180, 340, 240]);
    }),
    ("turned page", |paper, page| {
        stamp(paper, page, [100, 100, 150, 125]);
        paper.page(page).set("Rotate", 90);
    }),
    ("cropped page", |paper, page| {
        stamp(paper, page, [100, 100, 150, 125]);
        let area = [50, 50, 200, 150].map(Object::from).to_vec();
        paper.page(page).set("CropBox", area);
    }),
    ("page with its own unit", |paper, page| {
        stamp(paper, page, [100, 100, 150, 125]);
        paper.page(page).set("UserUnit", 2);
    }),
    ("moved and turned drawing", |paper, page| {
        let matrix = [0, 1, -1, 0, 7, 9].map(Object::from).to_vec();
        let content = "1 0 0 rg 0 0 100 50 re f 0 g 0 0 20 20 re f";
        let look = paper.drawing(100, 50, content, dictionary! { "Matrix" => matrix });
        item_with(paper, page, "Stamp", [100, 100, 150, 180], look);
    }),
    ("multiply", |paper, page| {
        let under = paper.drawing(100, 50, "0 1 1 rg 0 0 100 50 re f", dictionary! {});
        item_with(paper, page, "Stamp", [90, 90, 130, 130], under);
        let state = dictionary! { "G" => dictionary! { "BM" => "Multiply" } };
        let resources = dictionary! { "Resources" => dictionary! { "ExtGState" => state } };
        let over = paper.drawing(100, 50, "/G gs 1 1 0 rg 0 0 100 50 re f", resources);
        item_with(paper, page, "Highlight", [100, 100, 150, 125], over);
    }),
    ("soft mask", |paper, page| {
        let mask = paper.doc.add_object(grey(vec![40, 200], dictionary! {}));
        let image = grey(vec![0, 90], dictionary! { "SMask" => mask });
        let image = paper.doc.add_object(image);
        let images = dictionary! { "XObject" => dictionary! { "I" => image } };
        let content = "0 0 1 rg 0 0 50 50 re f 100 0 0 50 0 0 cm /I Do";
        let look = paper.drawing(100, 50, content, dictionary! { "Resources" => images });
        item_with(paper, page, "Stamp", [100, 100, 150, 125], look);
    }),
    ("check box with its own mark", |paper, page| {
        let mark = paper.drawing(100, 50, "0 0.5 0 rg 10 10 80 30 re f", dictionary! {});
        let states = dictionary! { "N" => dictionary! { "Agree" => mark } };
        let keys = dictionary! {
            "FT" => "Btn", "V" => "Agree", "AS" => "Agree", "AP" => states,
        };
        paper.field(page, "check", [100, 100, 120, 120], keys);
    }),
    ("field with its own drawing", |paper, page| {
        let look = paper.look(100, 50, "1 0.8 0.8 rg 0 0 100 50 re f 0 g 5 5 40 10 re f");
        let field = paper.text(page, "drawn", BOX, "");
        paper.set(field, "AP", look);
    }),
    ("two items at one place", |paper, page| {
        stamp(paper, page, [100, 100, 150, 125]);
        let look = paper.drawing(100, 50, "0 1 0 rg 0 0 60 50 re f", dictionary! {});
        item_with(paper, page, "Stamp", [110, 105, 160, 130], look);
    }),
];

fn stamp(paper: &mut Paper, page: usize, rect: [i64; 4]) {
    let content = "1 0 0 rg 0 0 100 50 re f 0 0 1 rg 0 0 50 25 re f";
    let look = paper.drawing(100, 50, content, dictionary! {});
    item_with(paper, page, "Stamp", rect, look);
}

fn item_with(paper: &mut Paper, page: usize, kind: &str, rect: [i64; 4], look: ObjectId) {
    let keys = dictionary! { "AP" => dictionary! { "N" => look } };
    paper.item(page, kind, rect, keys);
}

/// A grey picture of 2 x 1 pixels.
fn grey(values: Vec<u8>, keys: Dictionary) -> Stream {
    let mut picture = dictionary! {
        "Type" => "XObject", "Subtype" => "Image", "Width" => 2, "Height" => 1,
        "BitsPerComponent" => 8, "ColorSpace" => "DeviceGray",
    };
    set_all(&mut picture, keys);
    Stream::new(picture, values)
}

fn has_colour(picture: &RgbaImage) -> bool {
    let is_coloured = |pixel: &image::Rgba<u8>| pixel[0] != pixel[1] || pixel[1] != pixel[2];
    picture.pixels().any(is_coloured)
}

mutool_test! {
    async fn flatten_keeps_the_look_of_each_item() {
        let mut paper = Paper::new(CASES.len());
        for (page, (_, draw)) in CASES.iter().enumerate() {
            draw(&mut paper, page);
        }
        let desk = Desk::with(paper);
        let copy = desk.copy().await;
        assert_eq!(annotations(&read(&copy)), NO_FILES);
        for (page, (name, _)) in (0..).zip(CASES) {
            let before = desk.picture(&desk.document(), page).await;
            let after = desk.picture(Path::new(&copy.path), page).await;
            let (largest, share) = difference(&before, &after);
            assert!(largest <= 8, "{name}: {largest} of 255, {share} of the page");
            assert!(has_colour(&before), "{name}: the item is in the document");
        }
    }
}

/// What the app itself writes, on one page.
fn app_items(picture: &Path) -> Vec<Annotation> {
    let picture = picture.display().to_string();
    let items = serde_json::json!([
        { "type": "highlight", "page": 0, "quads": [[10, 20, 60, 20, 10, 8, 60, 8]],
          "color": [1.0, 0.9, 0.0], "opacity": 0.5 },
        { "type": "square", "page": 0, "rect": [10, 150, 60, 190],
          "border_color": [1.0, 0.0, 0.0], "border_width": 2.0, "border_style": "dashed",
          "fill_color": [0.0, 0.0, 1.0, 0.3], "corner_radius": 0.0 },
        { "type": "circle", "page": 0, "rect": [70, 150, 120, 190],
          "border_color": [0.0, 0.5, 0.0], "border_width": 1.0, "border_style": "dotted",
          "fill_color": null },
        { "type": "line", "page": 0, "from": [130, 150], "to": [180, 190],
          "color": [0.0, 0.0, 0.0], "width": 2.0, "style": "solid", "arrow_start": "none",
          "arrow_end": "closed_arrow" },
        { "type": "ink", "page": 0, "lines": [[[190, 150], [210, 190], [230, 150]]],
          "color": [0.5, 0.0, 0.5], "width": 3.0, "opacity": 0.6, "smoothing": true },
        { "type": "stamp", "page": 0, "rect": [240, 150, 290, 190], "image_path": picture,
          "scale": 1.0, "rotation": 20.0, "opacity": 0.8 },
        { "type": "note", "page": 0, "x": 20.0, "y": 130.0, "contents": "Pozri ďalej",
          "icon": "comment", "color": [1.0, 0.8, 0.0] },
        { "type": "free_text", "page": 0, "rect": [60, 90, 290, 130],
          "contents": "Žltý kôň ľúbi čaj\nĺŕäň šťž", "style": serde_json::to_value(
              crate::services::text_style::TextStyle::default()).unwrap(),
          "background_fill": [1.0, 1.0, 0.8, 1.0], "border_color": [0.0, 0.0, 0.0],
          "border_width": 1.0, "auto_resize": false },
    ]);
    serde_json::from_value(items).unwrap()
}

mutool_test! {
    async fn the_pending_items_of_this_app_look_the_same_in_the_copy() {
        let desk = Desk::with(Paper::new(1));
        let picture = desk.files.path().join("stamp.png");
        let shade = |x: u32, _| image::Rgba([200, 30, 30, (x * 12) as u8]);
        RgbaImage::from_fn(20, 16, shade).save(&picture).unwrap();
        let pending = desk.files.path().join("pending.pdf");
        save_annotations(&desk.document(), &pending, &app_items(&picture), &[]).unwrap();

        let input = pending.display().to_string();
        let copy = desk.make(FlatCopyArgs { input, ..desk.args() }).await.unwrap();

        let count: u32 = copy.report.items.iter().map(|item| item.count).sum();
        assert_eq!(count, 8);
        let before = desk.picture(&pending, 0).await;
        let after = desk.picture_of_copy(&copy).await;
        let (largest, share) = difference(&before, &after);
        assert!(largest <= 8, "{largest} of 255, {share} of the page");
    }
}

/// The letters of the languages of the app that are not in ASCII.
const TEXTS: [&str; 8] = [
    "Vďaka, že ľúbiš ĺŕäň",
    "Příliš žluťoučký kůň",
    "Œuvre d'été, ça où",
    "Größe Äpfel ẞ",
    "perché più così",
    "Zażółć gęślą jaźń Łódź",
    "¿Qué? ¡Año!",
    "coração não",
];

mutool_test! {
    async fn the_letters_of_all_languages_are_whole_in_the_page() {
        // Automatic size, as the fields of this app have it: the case that
        // mutool alone draws with nothing to see.
        let mut paper = Paper::new(TEXTS.len());
        for (page, text) in TEXTS.iter().enumerate() {
            let field = paper.text(page, text, [40, 60, 240, 84], text);
            paper.set(field, "DA", Object::string_literal("/Helv 0 Tf 0 g"));
        }
        let desk = Desk::with(paper);
        let copy = desk.copy().await;
        assert_eq!(copy.report.cut_fields, NO_FILES);
        for (page, text) in (0..).zip(TEXTS) {
            let picture = desk.picture(Path::new(&copy.path), page).await;
            let has_ink = |y: &u32| (80..480).any(|x| picture.get_pixel(x, *y)[0] < 128);
            // The box is y 60 to 84 from below, so rows 232 to 280 from above.
            let rows: Vec<u32> = (232..280).filter(has_ink).collect();
            let (top, bottom) = (rows[0], rows[rows.len() - 1]);
            assert!(bottom - top >= 12, "{text}: rows {top} to {bottom}");
            assert!(top > 233 && bottom < 278, "{text}: rows {top} to {bottom}");
        }
    }
}

mutool_test! {
    async fn an_upright_item_stays_upright_on_a_turned_page() {
        // The lower left quarter is blue. On the page turned by 90 degrees it
        // must be at the lower left of the item again.
        let mut paper = Paper::new(1);
        let look = paper.look(40, 40, "1 0 0 rg 0 0 40 40 re f 0 0 1 rg 0 0 20 20 re f");
        let keys = dictionary! { "AP" => look, "F" => 4 + 16 };
        paper.item(0, "Stamp", [100, 60, 140, 100], keys);
        paper.page(0).set("Rotate", 90);
        let desk = Desk::with(paper);
        let copy = desk.copy().await;
        let picture = desk.picture_of_copy(&copy).await;
        // A point (x, y) of the page is shown at (y, x) from the upper left.
        // The corner (100, 100) stays, and the item lies right of and under it.
        let shown = |right: u32, down: u32| {
            let pixel = picture.get_pixel((100 + right) * 2, (100 + down) * 2);
            [pixel[0], pixel[1], pixel[2]]
        };
        assert_eq!(shown(10, 10), RED_PIXEL);
        assert_eq!(shown(30, 30), RED_PIXEL);
        assert_eq!(shown(10, 30), [0, 0, 255]);
    }
}

mutool_test! {
    async fn an_item_in_a_hidden_layer_stays_hidden() {
        let mut paper = Paper::new(1);
        let layers = paper.layers(&[true, false]);
        for (layer, x) in [(layers[0], 100), (layers[1], 200)] {
            let look = paper.look(100, 50, RED);
            let keys = dictionary! { "AP" => look, "OC" => layer };
            paper.item(0, "Stamp", [x, 100, x + 50, 125], keys);
        }
        let desk = Desk::with(paper);
        let copy = desk.copy().await;
        let picture = desk.picture_of_copy(&copy).await;
        assert_eq!(colour_at(&picture, 120, 110), WHITE);
        assert_eq!(colour_at(&picture, 220, 110), RED_PIXEL);
        assert_eq!((copy.report.layers, copy.report.hidden_layers), (2, 1));
    }
}

mutool_test! {
    async fn an_item_that_the_document_hides_is_not_in_the_copy() {
        for flags in [1, 2, 32, 4 + 2, 4 + 32] {
            let mut paper = Paper::new(1);
            let look = paper.look(100, 50, RED);
            let keys = dictionary! { "AP" => look, "F" => flags };
            paper.item(0, "Stamp", [100, 100, 150, 125], keys);
            let desk = Desk::with(paper);
            let copy = desk.copy().await;
            let picture = desk.picture_of_copy(&copy).await;
            assert_eq!(colour_at(&picture, 120, 110), WHITE, "flags {flags}");
            assert_eq!(copy.report.hidden_items, 1, "flags {flags}");
            assert!(!all_bytes(&read(&copy)).contains("1 0 0 rg"), "flags {flags}");
        }
    }
}

mutool_test! {
    async fn a_highlight_with_no_drawing_is_drawn() {
        let mut paper = Paper::new(1);
        let quads = [100, 125, 150, 125, 100, 100, 150, 100].map(Object::from).to_vec();
        let yellow = vec![1.into(), 1.into(), 0.into()];
        let keys = dictionary! { "QuadPoints" => quads, "C" => yellow };
        paper.item(0, "Highlight", [100, 100, 150, 125], keys);
        let desk = Desk::with(paper);
        let copy = desk.copy().await;
        let picture = desk.picture_of_copy(&copy).await;
        assert_eq!(colour_at(&picture, 125, 112), [255, 255, 0]);
        assert_eq!(copy.report.items, [counted(ItemKind::Highlight, 1)]);
    }
}

// ---- forms ----

mutool_test! {
    async fn need_appearances_decides_if_the_drawing_or_the_value_counts() {
        // pdf.js, the viewer of this app, draws the value when the form says
        // that its drawings are old, else the drawing of the file.
        for (is_old, expected) in [(true, WHITE), (false, RED_PIXEL)] {
            let mut paper = Paper::new(1);
            let look = paper.look(200, 20, "1 0 0 rg 0 0 200 20 re f");
            let field = paper.text(0, "name", BOX, "x");
            paper.set(field, "AP", look);
            paper.form.set("NeedAppearances", is_old);
            let desk = Desk::with(paper);
            let copy = desk.copy().await;
            let picture = desk.picture_of_copy(&copy).await;
            assert_eq!(colour_at(&picture, 200, 70), expected, "NeedAppearances {is_old}");
        }
    }
}

mutool_test! {
    async fn a_field_with_no_value_shows_its_background_only() {
        let mut paper = Paper::new(1);
        let colours = dictionary! { "BG" => vec![1.into(), 0.into(), 0.into()] };
        paper.field(0, "empty", BOX, dictionary! { "FT" => "Tx", "MK" => colours });
        let desk = Desk::with(paper);
        let copy = desk.copy().await;
        let picture = desk.picture_of_copy(&copy).await;
        assert_eq!(colour_at(&picture, 45, 70), RED_PIXEL);
        assert_eq!(copy.report.form_fields, 1);
    }
}

mutool_test! {
    async fn a_button_with_no_state_shows_the_look_of_its_value_or_of_off() {
        let blue_pixel = [0, 0, 255];
        for (value, expected) in [
            (Some("Yes"), RED_PIXEL),
            (None, blue_pixel),
            // The value of a radio group that is the state of another button.
            (Some("Other"), blue_pixel),
        ] {
            let mut paper = Paper::new(1);
            let yes = paper.drawing(100, 50, RED, dictionary! {});
            let off = paper.drawing(100, 50, "0 0 1 rg 0 0 100 50 re f", dictionary! {});
            let states = dictionary! { "N" => dictionary! { "Yes" => yes, "Off" => off } };
            let mut keys = dictionary! { "FT" => "Btn", "AP" => states };
            if let Some(value) = value {
                keys.set("V", value);
            }
            paper.field(0, "check", [100, 100, 120, 110], keys);
            let desk = Desk::with(paper);
            let copy = desk.copy().await;
            let picture = desk.picture_of_copy(&copy).await;
            assert_eq!(colour_at(&picture, 110, 105), expected, "value {value:?}");
        }
    }
}

mutool_test! {
    async fn an_empty_signature_field_draws_nothing() {
        let mut paper = Paper::new(1);
        paper.field(0, "sign here", [40, 60, 240, 160], dictionary! { "FT" => "Sig" });
        let desk = Desk::with(paper);
        let copy = desk.copy().await;
        assert_eq!(copy.report.empty_signature_fields, 1);
        assert_eq!(copy.report.form_fields, 0);
        let nothing = Desk::with(Paper::new(1));
        let expected = nothing.picture(&nothing.document(), 0).await;
        let picture = desk.picture_of_copy(&copy).await;
        assert_eq!(difference(&expected, &picture).0, 0);
    }
}
