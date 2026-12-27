//! An item whose group hides its blend mode (finding F2 of the check of plan
//! 177 A5). Oracle: the picture of the document. The page is coloured, so a
//! mode that counts two times or not at all gives another colour. mutool draws
//! both files here; the pictures of pdf.js and Ghostscript are in the report.
use super::*;
use lopdf::{Dictionary, ObjectId, Stream};

type Look = fn(&mut Paper) -> ObjectId;

const AREA: &str = "/G gs 1 0.9 0.2 rg 0 0 100 50 re f";
const TWO_AREAS: &str = "/G gs 1 0.9 0.2 rg 0 0 70 50 re f 0.3 0.9 0.8 rg 40 0 60 50 re f";

fn keys(state: Dictionary, group: Option<Dictionary>) -> Dictionary {
    let states = dictionary! { "ExtGState" => dictionary! { "G" => state } };
    let mut keys = dictionary! { "Resources" => states };
    if let Some(group) = group {
        keys.set("Group", group);
    }
    keys
}

fn group() -> Option<Dictionary> {
    Some(dictionary! { "S" => "Transparency" })
}

fn mode(name: &str) -> Dictionary {
    dictionary! { "BM" => name }
}

/// The looks that get their mode around them.
const MOVED: [(&str, Look); 5] = [
    ("highlight", |paper| {
        paper.drawing(100, 50, AREA, keys(mode("Multiply"), group()))
    }),
    ("two areas", |paper| {
        paper.drawing(100, 50, TWO_AREAS, keys(mode("Multiply"), group()))
    }),
    ("opacity too", |paper| {
        let state = dictionary! { "BM" => "Multiply", "ca" => 0.4 };
        paper.drawing(100, 50, AREA, keys(state, group()))
    }),
    ("another mode", |paper| {
        paper.drawing(100, 50, AREA, keys(mode("ColorBurn"), group()))
    }),
    ("a form in the look", |paper| {
        let inner = paper.drawing(100, 50, AREA, keys(mode("Multiply"), group()));
        let forms = dictionary! { "XObject" => dictionary! { "D" => inner } };
        paper.drawing(100, 50, "/D Do", dictionary! { "Resources" => forms })
    }),
];

/// The looks that stay as mutool wrote them.
const KEPT: [(&str, Look); 5] = [
    ("no group", |paper| {
        paper.drawing(100, 50, AREA, keys(mode("Multiply"), None))
    }),
    ("opacity and no mode", |paper| {
        paper.drawing(100, 50, AREA, keys(dictionary! { "ca" => 0.4 }, group()))
    }),
    ("two areas, order counts", |paper| {
        paper.drawing(100, 50, TWO_AREAS, keys(mode("Overlay"), group()))
    }),
    ("a group with no page in it", |paper| {
        let isolated = dictionary! { "S" => "Transparency", "I" => true };
        paper.drawing(100, 50, AREA, keys(mode("Multiply"), Some(isolated)))
    }),
    ("soft mask", |paper| {
        let grey = dictionary! { "S" => "Transparency", "CS" => "DeviceGray" };
        let mask = dictionary! { "Group" => grey };
        let mask = paper.drawing(100, 50, "0.6 g 0 0 100 50 re f", mask);
        let mask = dictionary! { "S" => "Luminosity", "G" => mask };
        let state = dictionary! { "BM" => "Multiply", "SMask" => mask };
        paper.drawing(100, 50, AREA, keys(state, group()))
    }),
];

/// One coloured page for each look.
fn paper(looks: &[(&str, Look)]) -> Paper {
    let mut paper = Paper::new(looks.len());
    for (page, (_, look)) in looks.iter().enumerate() {
        let colours = "0.6 0.8 1 rg 0 0 300 200 re f 0.9 0.6 0.7 rg 120 0 30 200 re f";
        let colours = Stream::new(dictionary! {}, colours.as_bytes().to_vec());
        let colours = paper.doc.add_object(colours);
        paper.page(page).set("Contents", colours);
        let look = look(&mut paper);
        // pdf.js shows no highlight with no `/QuadPoints`.
        let quad = [100, 150, 200, 150, 100, 100, 200, 100];
        let keys = dictionary! {
            "AP" => dictionary! { "N" => look },
            "QuadPoints" => quad.map(Object::from).to_vec(),
        };
        paper.item(page, "Highlight", [100, 100, 200, 150], keys);
    }
    paper
}

/// The same pages turned, with upright items in a layer.
fn turned_paper(looks: &[(&str, Look)]) -> Paper {
    const PRINT_AND_NO_ROTATE: i64 = 4 + 16;
    let mut paper = paper(looks);
    let layer = paper.layers(&[false])[0];
    for page in 0..looks.len() {
        paper.page(page).set("Rotate", 90);
        let items = paper.page(page).get(b"Annots").unwrap().clone();
        let item = items.as_array().unwrap()[0].as_reference().unwrap();
        paper.set(item, "F", PRINT_AND_NO_ROTATE);
        paper.set(item, "OC", layer);
    }
    paper
}

/// The groups with `/I true` in the file, and the modes that stand in a form
/// with no group and one drawing: what the app puts around a look.
fn modes_around(doc: &Document) -> Vec<String> {
    let forms = doc
        .objects
        .values()
        .filter_map(|object| object.as_stream().ok());
    let added = forms.filter(|form| form.content.starts_with(b"q /G gs"));
    let mode = |form: &Stream| {
        let resources = form.dict.get(b"Resources").unwrap().as_dict().unwrap();
        let states = resources.get(b"ExtGState").unwrap().as_dict().unwrap();
        let state = states.get(b"G").unwrap().as_dict().unwrap();
        String::from_utf8(state.get(b"BM").unwrap().as_name().unwrap().to_vec()).unwrap()
    };
    added.map(mode).collect()
}

async fn assert_same_pictures(desk: &Desk, copy: &FlatCopy, looks: &[(&str, Look)]) {
    for (page, (name, _)) in (0..).zip(looks) {
        let before = desk.picture(&desk.document(), page).await;
        let after = desk.picture(Path::new(&copy.path), page).await;
        let (largest, share) = difference(&before, &after);
        assert!(
            largest <= 2,
            "{name}: {largest} of 255, {share} of the page"
        );
    }
}

mutool_test! {
    async fn a_look_whose_group_hides_its_mode_keeps_its_colours() {
        let desk = Desk::with(paper(&MOVED));

        let copy = desk.copy().await;

        assert_same_pictures(&desk, &copy, &MOVED).await;
        let mut modes = modes_around(&read(&copy));
        modes.sort();
        assert_eq!(modes, ["ColorBurn", "Multiply", "Multiply", "Multiply", "Multiply"]);
    }
}

mutool_test! {
    async fn a_look_that_the_mode_would_change_stays_as_it_is() {
        let desk = Desk::with(paper(&KEPT));

        let copy = desk.copy().await;

        assert_same_pictures(&desk, &copy, &KEPT).await;
        assert_eq!(modes_around(&read(&copy)), NO_FILES);
    }
}

// The layer, the turn and the mode are all in the one drawing around the look.
mutool_test! {
    async fn an_upright_highlight_on_a_turned_page_keeps_its_colours_and_its_layer() {
        let desk = Desk::with(turned_paper(&MOVED));

        let copy = desk.copy().await;

        assert_same_pictures(&desk, &copy, &MOVED).await;
        assert_eq!(modes_around(&read(&copy)).len(), MOVED.len());
    }
}

mutool_test! {
    async fn an_upright_item_that_stays_gets_its_layer_and_no_mode() {
        let desk = Desk::with(turned_paper(&KEPT));

        let copy = desk.copy().await;

        assert_same_pictures(&desk, &copy, &KEPT).await;
        assert_eq!(modes_around(&read(&copy)), NO_FILES);
    }
}
