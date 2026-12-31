//! Each way from a page to a content that takes a name from the list of the
//! page (ISO 32000-2, 7.8.3, 8.7, 9.6.4, 11.6.5 and 12.5.5), times each list
//! of its own that does not have the name. MuPDF and Ghostscript were asked
//! for each row: at least one of them draws the picture of the page's list.
use super::*;

/// How a page leads to the content.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Way {
    Form,
    Look,
    Pattern,
    Letter,
    MaskOfAlpha,
    MaskOfLight,
    LetterOfState,
    /// The graphics state of a shading. The two readers draw the shading
    /// without it, and other ones follow it.
    MaskOfShading,
    LetterOfShading,
}

const EACH_WAY: [Way; 9] = [
    Way::Form,
    Way::Look,
    Way::Pattern,
    Way::Letter,
    Way::MaskOfAlpha,
    Way::MaskOfLight,
    Way::LetterOfState,
    Way::MaskOfShading,
    Way::LetterOfShading,
];

/// The value of `/Resources` of a part that does not have the name `name`.
fn each_list(name: &str) -> Vec<(&'static str, Option<Object>)> {
    let lost = || Object::Reference((90_000, 0));
    let of = |kind: &str, entry: Object| {
        let entries = dictionary! { name => entry };
        Some(dictionary! { kind => entries }.into())
    };
    vec![
        ("no list", None),
        ("null", Some(Object::Null)),
        ("a reference to nothing", Some(lost())),
        ("no dictionary", Some(5.into())),
        ("an empty list", Some(dictionary! {}.into())),
        (
            "a list without the name",
            Some(dictionary! { "ProcSet" => names(&["PDF"]), "XObject" => dictionary! {} }.into()),
        ),
        ("the name is null", of("XObject", Object::Null)),
        ("the name leads to nothing", of("XObject", lost())),
        (
            "the name of another kind",
            of("ExtGState", dictionary! { "LW" => 1 }.into()),
        ),
    ]
}

fn square() -> Object {
    vec![0.into(), 0.into(), 100.into(), 100.into()].into()
}

fn picture(pixels: &str) -> Stream {
    assert_eq!(pixels.len(), 12);
    let dict = dictionary! { "Type" => "XObject", "Subtype" => "Image", "Width" => 2,
    "Height" => 2, "BitsPerComponent" => 8, "ColorSpace" => "DeviceRGB" };
    Stream::new(dict, pixels.into())
}

fn draws(name: &str) -> String {
    format!("q 60 0 0 60 20 20 cm /{name} Do Q")
}

/// A document whose pages share one list. Page 2 is the one that goes.
struct Shared {
    doc: Document,
    nodes: (ObjectId, ObjectId),
    list: Dictionary,
    kids: Vec<Object>,
}

impl Shared {
    fn new() -> Self {
        let mut doc = Document::with_version("1.7");
        let nodes = (doc.new_object_id(), doc.new_object_id());
        Self {
            doc,
            nodes,
            list: Dictionary::new(),
            kids: Vec::new(),
        }
    }

    fn put(&mut self, kind: &str, name: &str, entry: impl Into<Object>) {
        if !self.list.has(kind.as_bytes()) {
            self.list.set(kind, Dictionary::new());
        }
        let entries = self.list.get_mut(kind.as_bytes()).unwrap();
        entries.as_dict_mut().unwrap().set(name, entry);
    }

    fn put_picture(&mut self, name: &str, pixels: &str) {
        let picture = self.doc.add_object(picture(pixels));
        self.put("XObject", name, picture);
    }

    fn page(&mut self, content: &str, page: Dictionary) {
        let content = Stream::new(dictionary! {}, content.into());
        let content = self.doc.add_object(content);
        let page = add_page(&mut self.doc, self.nodes, page, content);
        self.kids.push(page);
        if self.kids.len() == 1 {
            self.put_picture("Lone", "GONE-picture");
            self.put_picture("InMask", "GONE-in-mask");
            let mask = self.mask("Alpha", None, &draws("InMask"));
            self.put("ExtGState", "GoneState", mask);
            let content = "(GONE-text) pop /Lone Do /GoneState gs 0 0 9 9 re f";
            self.page(content, Dictionary::new());
        }
    }

    fn mask(&mut self, kind: &str, list: Option<Object>, content: &str) -> Dictionary {
        let mut group = form(Stream::new(dictionary! {}, content.into()));
        let space = dictionary! { "S" => "Transparency", "CS" => "DeviceRGB" };
        group.dict.set("Group", space);
        with_list(&mut group.dict, list);
        let group = self.doc.add_object(group);
        dictionary! { "Type" => "ExtGState",
        "SMask" => dictionary! { "Type" => "Mask", "S" => kind, "G" => group } }
    }

    fn font(&mut self, list: Option<Object>, content: &str) -> Dictionary {
        let letter = format!("100 0 d0 {content}").into_bytes();
        let letter = self.doc.add_object(Stream::new(dictionary! {}, letter));
        let mut font = dictionary! { "Type" => "Font", "Subtype" => "Type3", "FontBBox" => square(),
        "FontMatrix" => vec![1.into(), 0.into(), 0.into(), 1.into(), 0.into(), 0.into()],
        "FirstChar" => 97, "LastChar" => 97, "Widths" => vec![100.into()],
        "Encoding" => dictionary! { "Differences" => vec![97.into(), "a".into()] },
        "CharProcs" => dictionary! { "a" => letter } };
        with_list(&mut font, list);
        font
    }

    fn shading(&mut self, state: Dictionary) -> Dictionary {
        let green = || vec![0.into(), 1.into(), 0.into()];
        let step = dictionary! { "FunctionType" => 2, "Domain" => vec![0.into(), 1.into()],
        "C0" => green(), "C1" => green(), "N" => 1 };
        let shading = dictionary! { "ShadingType" => 2, "ColorSpace" => "DeviceRGB",
        "Coords" => vec![0.into(), 0.into(), 100.into(), 0.into()], "Function" => step };
        dictionary! { "Type" => "Pattern", "PatternType" => 2, "Shading" => shading,
        "ExtGState" => state }
    }

    /// The part that draws `content`, with the kind of list that it stands in
    /// and the words that lead to it as `part`. A look stands in no list.
    fn part(
        &mut self,
        way: Way,
        part: &str,
        list: Option<Object>,
        content: &str,
    ) -> (&'static str, Object, String) {
        let fill = "0 0 100 100 re f";
        let stream = Stream::new(dictionary! {}, content.into());
        let (kind, entry, words): (_, Object, _) = match way {
            Way::Form | Way::Look => {
                let mut form = form(stream);
                with_list(&mut form.dict, list);
                ("XObject", form.into(), format!("/{part} Do"))
            }
            Way::Pattern => {
                let mut tile = form(stream);
                tile.dict.remove(b"Subtype");
                tile.dict
                    .extend(&dictionary! { "Type" => "Pattern", "PatternType" => 1,
                    "PaintType" => 1, "TilingType" => 1, "XStep" => 100, "YStep" => 100 });
                with_list(&mut tile.dict, list);
                (
                    "Pattern",
                    tile.into(),
                    format!("/Pattern cs /{part} scn {fill}"),
                )
            }
            Way::Letter => {
                let font = self.font(list, content);
                ("Font", font.into(), format!("BT /{part} 1 Tf (a) Tj ET"))
            }
            Way::MaskOfAlpha | Way::MaskOfLight => {
                let kind = if way == Way::MaskOfAlpha {
                    "Alpha"
                } else {
                    "Luminosity"
                };
                let state = self.mask(kind, list, content);
                (
                    "ExtGState",
                    state.into(),
                    format!("/{part} gs 0 0 1 rg {fill}"),
                )
            }
            Way::LetterOfState => {
                let font = self.font(list, content);
                let font = self.doc.add_object(font);
                let state = dictionary! { "Font" => vec![font.into(), 1.into()] };
                (
                    "ExtGState",
                    state.into(),
                    format!("BT /{part} gs (a) Tj ET"),
                )
            }
            Way::MaskOfShading | Way::LetterOfShading => {
                let way = if way == Way::MaskOfShading {
                    Way::MaskOfLight
                } else {
                    Way::LetterOfState
                };
                let (_, state, _) = self.part(way, part, list, content);
                let state = self.doc.get_dictionary(state.as_reference().unwrap());
                let state = state.unwrap().clone();
                let shading = self.shading(state);
                (
                    "Pattern",
                    shading.into(),
                    format!("/Pattern cs /{part} scn {fill}"),
                )
            }
        };
        (kind, self.doc.add_object(entry).into(), words)
    }

    /// Adds a page that shows the part, and says which list names it.
    fn page_with(
        &mut self,
        way: Way,
        part: &str,
        list: Option<Object>,
        content: &str,
    ) -> &'static str {
        let (kind, entry, words) = self.part(way, part, list, content);
        if way == Way::Look {
            let item = dictionary! { "Type" => "Annot", "Subtype" => "Stamp", "F" => 4,
            "Rect" => square(), "AP" => dictionary! { "N" => entry } };
            self.page("", dictionary! { "Annots" => vec![item.into()] });
            return "";
        }
        self.put(kind, part, entry);
        self.page(&words, Dictionary::new());
        kind
    }

    fn finish(mut self) -> Document {
        let (tree, list) = self.nodes;
        self.doc.set_object(list, self.list);
        let count = self.kids.len() as i64;
        let pages = dictionary! { "Type" => "Pages", "Count" => count, "Kids" => self.kids };
        self.doc.set_object(tree, pages);
        let root = dictionary! { "Type" => "Catalog", "Pages" => tree };
        let root = self.doc.add_object(root);
        self.doc.trailer.set("Root", root);
        self.doc
    }
}

fn with_list(part: &mut Dictionary, list: Option<Object>) {
    if let Some(list) = list {
        part.set("Resources", list);
    }
}

/// One kept page for each way and each list. Each one draws a picture of its
/// own, which only the list of the pages has.
struct Table {
    doc: Document,
    rows: Vec<String>,
    /// The names that page `row` needs, as `kind/name`.
    needed: Vec<Vec<String>>,
}

fn table(ways: &[Way], lists: std::ops::Range<usize>) -> Table {
    let mut shared = Shared::new();
    let (mut rows, mut needed) = (Vec::new(), Vec::new());
    for way in ways {
        for place in lists.clone() {
            let number = rows.len();
            let (part, only) = (format!("Part{number}"), format!("Only{number}"));
            let (list_name, list) = each_list(&only).swap_remove(place);
            shared.put_picture(&only, &format!("KEPT-row{number:04}"));
            let kind = shared.page_with(*way, &part, list, &draws(&only));
            let mut names = vec![format!("XObject/{only}")];
            names.extend((!kind.is_empty()).then(|| format!("{kind}/{part}")));
            names.sort();
            needed.push(names);
            rows.push(format!("{way:?}, {list_name}"));
        }
    }
    let doc = shared.finish();
    Table { doc, rows, needed }
}

/// Each name in the list of page `page` (from 1), as `kind/name`.
fn all_listed(doc: &Document, page: usize) -> Vec<String> {
    let list = page_dict(doc, page).get_deref(b"Resources", doc).unwrap();
    let kinds = list.as_dict().unwrap().iter();
    let kinds = kinds.map(|(kind, _)| String::from_utf8(kind.clone()).unwrap());
    let mut all: Vec<String> = kinds
        .flat_map(|kind| {
            let names = listed(doc, page, &kind).into_iter();
            names.map(move |name| format!("{kind}/{name}"))
        })
        .collect();
    all.sort();
    all
}

/// Input: page 2 goes, and each kept page has one row of the table. Expected:
/// the page names its part and the picture that only this part draws.
#[tokio::test]
async fn each_part_gives_the_page_the_names_that_its_own_list_has_not() {
    let desk = Desk::new();
    let mut table = table(&EACH_WAY, 0..9);
    assert_eq!(table.rows.len(), 81);
    let input = desk.save("in.pdf", &mut table.doc);
    let output = desk.at("out.pdf");

    delete_pages(Path::new(&input), &[2], &output).unwrap();

    let doc = load_guarded(&output).unwrap();
    let rows = table.rows.iter().zip(&table.needed).enumerate();
    let rows = rows.map(|(at, (row, needed))| (row, all_listed(&doc, at + 1), needed));
    let wrong: Vec<_> = rows
        .filter(|(_, listed, needed)| listed != *needed)
        .collect();
    assert!(wrong.is_empty(), "{} rows: {wrong:#?}", wrong.len());
    assert_eq!(words(&output, "GONE-"), Vec::<String>::new());
}

/// Input: each row of the table once more. Expected: each way in the app that
/// takes page 2 out keeps the three pictures and nothing of page 2.
#[tokio::test]
async fn each_way_keeps_what_only_a_part_draws() {
    for way in EACH_WAY {
        for lists in [0..3, 3..6, 6..9] {
            let desk = Desk::new();
            let mut table = table(&[way], lists);
            let input = PathBuf::from(desk.save("in.pdf", &mut table.doc));
            for (name, files) in each_way(&desk, &input).await {
                let mut kept: Vec<String> =
                    files.iter().flat_map(|file| words(file, "KEPT-")).collect();
                kept.sort();
                let run = format!("{name}, {:?}", table.rows);
                assert_eq!(
                    kept,
                    ["KEPT-row0000", "KEPT-row0001", "KEPT-row0002"],
                    "{run}"
                );
                let gone = files.iter().flat_map(|file| words(file, "GONE-"));
                assert_eq!(gone.collect::<Vec<_>>(), Vec::<String>::new(), "{run}");
            }
        }
    }
}

/// Parts inside of a form with a list of its own. For each way: the picture of
/// the form has the same name as the one of the page, or the form has none.
///
/// Both readers draw a form with the nearest list that has the name. For each
/// other part MuPDF takes the nearest one too, and Ghostscript the one of the
/// page, so both pictures stay.
fn inside_of_a_form() -> (Document, Vec<(String, bool)>) {
    let mut shared = Shared::new();
    let mut rows = Vec::new();
    for way in EACH_WAY.into_iter().filter(|way| *way != Way::Look) {
        for has_name in [true, false] {
            let number = rows.len();
            let (outer, only) = (format!("Outer{number}"), format!("Only{number}"));
            shared.put_picture(&only, &format!("KEPT-row{number:04}"));
            let (kind, entry, words) = shared.part(way, "Inner", None, &draws(&only));
            let mut list = dictionary! { kind => dictionary! { "Inner" => entry } };
            if has_name {
                let nearest = shared.doc.add_object(picture("KEPT-nearest"));
                if kind != "XObject" {
                    list.set("XObject", Dictionary::new());
                }
                let pictures = list.get_mut(b"XObject").unwrap().as_dict_mut().unwrap();
                pictures.set(only, nearest);
            }
            shared.page_with(Way::Form, &outer, Some(list.into()), &words);
            rows.push((
                format!("{way:?}, {has_name}"),
                way != Way::Form || !has_name,
            ));
        }
    }
    (shared.finish(), rows)
}

/// Expected: see `inside_of_a_form`.
#[tokio::test]
async fn a_part_inside_of_a_form_takes_its_names_from_both_lists() {
    let desk = Desk::new();
    let (mut doc, rows) = inside_of_a_form();
    let input = desk.save("in.pdf", &mut doc);
    let output = desk.at("out.pdf");

    delete_pages(Path::new(&input), &[2], &output).unwrap();

    let doc = load_guarded(&output).unwrap();
    for (at, (row, is_needed)) in rows.iter().enumerate() {
        let mut names = vec![format!("Outer{at}")];
        names.extend(is_needed.then(|| format!("Only{at}")));
        names.sort();
        assert_eq!(listed(&doc, at + 1, "XObject"), names, "{row}");
    }
    assert_eq!(words(&output, "GONE-"), Vec::<String>::new());
}

/// The false alarms: nothing of page 2 stays for a part that does not need it.
///
/// Input: a state with no mask; parts whose own list has the name of the
/// picture on page 2; a font in the list itself, with the whole list as its
/// own; two pages with one state.
#[tokio::test]
async fn a_part_with_a_whole_list_keeps_nothing_of_the_removed_page() {
    let mut shared = Shared::new();
    let none = dictionary! { "SMask" => "None" };
    shared.put("ExtGState", "NoMask", none);
    shared.page("/NoMask gs 0 0 9 9 re f", Dictionary::new());
    for (number, way) in EACH_WAY.into_iter().enumerate() {
        let own = shared.doc.add_object(picture("KEPT-its-own"));
        let own = dictionary! { "XObject" => dictionary! { "Lone" => own } };
        shared.page_with(
            way,
            &format!("Part{number}"),
            Some(own.into()),
            &draws("Lone"),
        );
    }
    shared.put_picture("Both", "KEPT-by-font");
    let whole = shared.nodes.1.into();
    let font = shared.font(Some(whole), &draws("Both"));
    shared.put("Font", "Direct", font);
    shared.page("BT /Direct 1 Tf (a) Tj ET", Dictionary::new());
    shared.put_picture("Two", "KEPT-by-two1");
    let state = shared.mask("Alpha", None, &draws("Two"));
    let state = shared.doc.add_object(state);
    shared.put("ExtGState", "Two", state);
    shared.page("/Two gs 0 0 90 90 re f", Dictionary::new());
    shared.page("/Two gs 0 0 90 90 re f", Dictionary::new());
    let desk = Desk::new();
    let input = desk.save("in.pdf", &mut shared.finish());
    let output = desk.at("out.pdf");

    delete_pages(Path::new(&input), &[2], &output).unwrap();

    assert_eq!(words(&output, "GONE-"), Vec::<String>::new());
    let kept = ["KEPT-by-font", "KEPT-by-two1", "KEPT-its-own"];
    assert_eq!(words(&output, "KEPT-"), kept);
    let doc = load_guarded(&output).unwrap();
    let two = ["ExtGState/Two", "XObject/Two"];
    assert_eq!([all_listed(&doc, 12), all_listed(&doc, 13)], [two, two]);
}

/// Input: a mask that uses its own state, and a chain of 100 states, the last
/// one with a picture. Expected: the run ends, and each state stays.
#[tokio::test]
async fn states_that_lead_to_each_other_come_to_an_end() {
    let mut shared = Shared::new();
    let round = shared.mask("Alpha", None, "/Round gs /Round gs 0 0 90 90 re f");
    shared.put("ExtGState", "Round", round);
    shared.page("/Round gs 0 0 90 90 re f", Dictionary::new());
    for number in 0..100 {
        let next = format!("/Chain{:03} gs 0 0 90 90 re f", number + 1);
        let content = if number == 99 { draws("Last") } else { next };
        let state = shared.mask("Alpha", None, &content);
        shared.put("ExtGState", &format!("Chain{number:03}"), state);
    }
    shared.put_picture("Last", "KEPT-in-last");
    shared.page("/Chain000 gs 0 0 90 90 re f", Dictionary::new());
    let desk = Desk::new();
    let input = desk.save("in.pdf", &mut shared.finish());
    let output = desk.at("out.pdf");

    delete_pages(Path::new(&input), &[2], &output).unwrap();

    let doc = load_guarded(&output).unwrap();
    assert_eq!(all_listed(&doc, 1), ["ExtGState/Round"]);
    assert_eq!(listed(&doc, 2, "ExtGState").len(), 100);
    assert_eq!(listed(&doc, 2, "XObject"), ["Last"]);
    assert_eq!(words(&output, "GONE-"), Vec::<String>::new());
}

/// Input: page 3 has a mask, or a letter of a state, that nobody can read.
/// Expected: a run that takes page 2 out names page 3 and writes nothing.
#[tokio::test]
async fn a_mask_that_nobody_can_read_stops_the_run() {
    for way in [Way::MaskOfLight, Way::LetterOfState, Way::MaskOfShading] {
        let mut shared = Shared::new();
        shared.page("0 0 9 9 re f", Dictionary::new());
        shared.page_with(way, "Part", None, "UNREADABLE");
        for object in shared.doc.objects.values_mut() {
            if let Object::Stream(stream) = object {
                if stream.content.ends_with(b"UNREADABLE") {
                    stream.dict.set("Filter", "Nonsense");
                }
            }
        }
        let desk = Desk::new();
        let input = desk.save("in.pdf", &mut shared.finish());
        let output = desk.at("out.pdf");

        let result = delete_pages(Path::new(&input), &[2], &output);

        let expected = ("kept_page_unreadable".to_string(), Some(3));
        assert_eq!(stop(result), expected, "{way:?}");
        assert!(!output.exists(), "{way:?}");
    }
}

real_test! {
    /// Page against picture, for each row of the table and each part inside of
    /// a form: MuPDF and Ghostscript draw a kept page as before.
    async fn a_page_with_parts_of_each_list_looks_the_same() {
        let (inside, rows) = inside_of_a_form();
        let rows = rows.into_iter().map(|(row, _)| row).collect();
        let table = table(&EACH_WAY, 0..9);
        for (mut doc, rows) in [(table.doc, table.rows), (inside, rows)] {
            let rows: Vec<String> = rows;
            let desk = Desk::new();
            let input = PathBuf::from(desk.save("in.pdf", &mut doc));
            let output = desk.at("out.pdf");
            delete_pages(&input, &[2], &output).unwrap();
            let mut before = pictures(&desk, &input, "before");
            before.remove(rows.len() + 2);
            before.remove(1);
            let after = pictures(&desk, &output, "after");
            assert_eq!(before.len(), after.len());
            let pages = before.iter().zip(&after).enumerate();
            let wrong = pages.filter(|(_, (before, after))| before != after);
            let wrong: Vec<_> = wrong.map(|(at, _)| (at / rows.len(), &rows[at % rows.len()])).collect();
            assert!(wrong.is_empty(), "reader, row: {wrong:#?}");
        }
    }
}
