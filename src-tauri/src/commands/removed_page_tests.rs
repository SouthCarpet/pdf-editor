//! A page that the user takes out is gone from the file (plan 177 A6,
//! controller call 30). Each text of `Held` that begins with
//! `GONE-` belongs to page 2, and each one with `KEPT-` to something that a
//! kept page or the document itself still uses. The expected results come from
//! ISO 32000-1, clauses 12.3 (bookmarks and places), 12.4 (labels and
//! articles), 12.5 (comments), 12.7 (forms) and 14.7 (tags).
use super::option_proof_tests::{page_dict, page_ids, real_test, widths, Desk};
use crate::pipeline::dag::NodeKind;
use crate::services::kept_pages::Whole;
use crate::services::pdf_editor::{delete_pages, extract_pages, reorder_pages, split_pdf};
use crate::services::pdf_guard::load_guarded;
use flate2::read::ZlibDecoder;
use lopdf::{dictionary, Dictionary, Document, Object, ObjectId, SaveOptions, Stream};
use std::io::{BufWriter, Read};
use std::path::{Path, PathBuf};

/// Four pages, 101 to 104 points wide. Page 2 is held in each way that a PDF
/// knows.
pub(super) struct Held {
    doc: Document,
    pages: [ObjectId; 4],
    /// The entries of the catalog.
    catalog: Dictionary,
    /// The items on each page.
    items: [Vec<Object>; 4],
}

fn text(value: &str) -> Object {
    Object::string_literal(value)
}

impl Held {
    fn page(&self, number: usize) -> Object {
        self.pages[number - 1].into()
    }

    fn top_of(&self, number: usize) -> Object {
        vec![self.page(number), "Fit".into()].into()
    }

    fn stream(&mut self, dict: Dictionary, content: &str) -> Object {
        self.doc
            .add_object(Stream::new(dict, content.into()))
            .into()
    }

    fn put(&mut self, page: usize, item: Dictionary) -> Object {
        let id: Object = self.doc.add_object(item).into();
        self.items[page - 1].push(id.clone());
        id
    }

    pub(super) fn new() -> Self {
        let mut doc = Document::with_version("1.7");
        let pages = [(); 4].map(|()| doc.new_object_id());
        let items = [(); 4].map(|()| Vec::new());
        let mut held = Self {
            doc,
            pages,
            catalog: Dictionary::new(),
            items,
        };
        held.comments();
        held.form();
        held.places();
        held.bookmarks();
        held.labels_and_article();
        held.tags();
        held.page_tree();
        held
    }

    /// A comment with a reply and a pop-up window, and one with a file.
    fn comments(&mut self) {
        let rect = || vec![10.into(), 10.into(), 30.into(), 30.into()];
        let on = self.page(2);
        let comment = dictionary! { "Type" => "Annot", "Subtype" => "Text", "Rect" => rect(),
        "P" => on.clone(), "Contents" => text("GONE-comment") };
        let comment = self.put(2, comment);
        let popup = dictionary! { "Type" => "Annot", "Subtype" => "Popup", "Rect" => rect(),
        "Parent" => comment.clone(), "Contents" => text("GONE-popup") };
        let popup = self.put(2, popup);
        let id = comment.as_reference().unwrap();
        self.doc.get_dictionary_mut(id).unwrap().set("Popup", popup);
        let reply = dictionary! { "Type" => "Annot", "Subtype" => "Text", "Rect" => rect(),
        "IRT" => comment, "Contents" => text("GONE-reply") };
        self.put(2, reply);

        let mut tables = Vec::new();
        for (name, is_on_page) in [("GONE-attachment", true), ("KEPT-attachment", false)] {
            let content = format!("{name}-content");
            let content = self.stream(dictionary! { "Type" => "EmbeddedFile" }, &content);
            let file = dictionary! { "Type" => "Filespec", "F" => text(name),
            "EF" => dictionary! { "F" => content } };
            let file: Object = self.doc.add_object(file).into();
            if is_on_page {
                let item = dictionary! { "Type" => "Annot", "Subtype" => "FileAttachment",
                "Rect" => rect(), "FS" => file.clone() };
                self.put(2, item);
            }
            tables.extend([text(name), file]);
        }
        let files = dictionary! { "Names" => tables };
        let names = dictionary! { "EmbeddedFiles" => files };
        self.catalog.set("Names", names);
    }

    /// One field on page 2 alone, and one with a box on page 1 and on page 2.
    fn form(&mut self) {
        let rect = || vec![40.into(), 100.into(), 90.into(), 120.into()];
        let shape = || {
            dictionary! { "Type" => "XObject", "Subtype" => "Form",
            "BBox" => vec![0.into(), 0.into(), 50.into(), 20.into()] }
        };
        let widget = || dictionary! { "Type" => "Annot", "Subtype" => "Widget", "Rect" => rect() };

        let look = self.stream(shape(), "/Tx BMC (GONE-look) EMC");
        let mut lone = widget();
        lone.extend(&dictionary! { "FT" => "Tx", "T" => text("GONE-field"),
        "V" => text("GONE-value"), "AP" => dictionary! { "N" => look }, "P" => self.page(2) });
        let lone = self.put(2, lone);

        let shared = self.doc.new_object_id();
        let mut boxes = Vec::new();
        for page in [1, 2] {
            let mut item = widget();
            item.set("Parent", shared);
            if page == 2 {
                item.set("MK", dictionary! { "CA" => text("GONE-caption") });
            }
            boxes.push(self.put(page, item));
        }
        let field = dictionary! { "FT" => "Tx", "T" => text("KEPT-field"),
        "V" => text("KEPT-value"), "Kids" => boxes };
        self.doc.set_object(shared, field);
        let order = vec![lone.clone(), shared.into()];
        let form = dictionary! { "Fields" => vec![lone, shared.into()], "CO" => order };
        let form = self.doc.add_object(form);
        self.catalog.set("AcroForm", form);
    }

    /// Named places in the new and in the old way, links, the open action.
    fn places(&mut self) {
        let mut names = self
            .catalog
            .get(b"Names")
            .unwrap()
            .as_dict()
            .unwrap()
            .clone();
        let place = dictionary! { "D" => self.top_of(3) };
        let list = vec![
            text("GONE-place"),
            self.top_of(2),
            text("KEPT-place"),
            place.into(),
        ];
        let leaf = dictionary! { "Names" => list,
        "Limits" => vec![text("GONE-place"), text("KEPT-place")] };
        let leaf = self.doc.add_object(leaf);
        names.set("Dests", dictionary! { "Kids" => vec![leaf.into()] });
        self.catalog.set("Names", names);
        let old = dictionary! { "GONE-old" => self.top_of(2), "KEPT-old" => self.top_of(3) };
        self.catalog.set("Dests", old);
        self.catalog.set("OpenAction", self.top_of(2));

        let to = |goal: Object| dictionary! { "S" => "GoTo", "D" => goal };
        let goals = [
            ("Dest", self.top_of(2)),
            ("A", to(text("GONE-place")).into()),
            ("A", to(self.top_of(2)).into()),
            ("A", to(vec![1.into(), "Fit".into()].into()).into()),
            ("A", to(text("KEPT-place")).into()),
            ("A", to(self.top_of(3)).into()),
            ("Dest", vec![3.into(), "Fit".into()].into()),
        ];
        for (key, goal) in goals {
            let mut link = dictionary! { "Type" => "Annot", "Subtype" => "Link",
            "Rect" => vec![0.into(), 0.into(), 9.into(), 9.into()] };
            link.set(key, goal);
            self.put(1, link);
        }
    }

    /// A chapter with a lost and a kept section, a lost chapter with a kept
    /// section, and a lost chapter.
    fn bookmarks(&mut self) {
        let ids: Vec<ObjectId> = (0..7).map(|_| self.doc.new_object_id()).collect();
        let [root, one, one_lost, one_kept, two, two_kept, three] = ids[..] else {
            unreachable!()
        };
        let mark = |title: &str, parent: ObjectId, goal: Object| {
            dictionary! { "Title" => text(title), "Parent" => parent, "Dest" => goal }
        };
        let with = |mut mark: Dictionary, more: &[(&str, Object)]| {
            for (key, value) in more {
                mark.set(*key, value.clone());
            }
            mark
        };
        let top = |page| self.top_of(page);
        let marks = [
            (
                root,
                dictionary! { "Type" => "Outlines", "First" => one, "Last" => three, "Count" => 6 },
            ),
            (
                one,
                with(
                    mark("KEPT-chapter", root, top(1)),
                    &[
                        ("First", one_lost.into()),
                        ("Last", one_kept.into()),
                        ("Count", 2.into()),
                        ("Next", two.into()),
                    ],
                ),
            ),
            (
                one_lost,
                with(
                    mark("GONE-bookmark", one, top(2)),
                    &[("Next", one_kept.into())],
                ),
            ),
            (
                one_kept,
                with(
                    mark("KEPT-section", one, text("KEPT-place")),
                    &[("Prev", one_lost.into())],
                ),
            ),
            (
                two,
                with(
                    mark("KEPT-heading", root, top(2)),
                    &[
                        ("First", two_kept.into()),
                        ("Last", two_kept.into()),
                        ("Count", 1.into()),
                        ("Prev", one.into()),
                        ("Next", three.into()),
                    ],
                ),
            ),
            (two_kept, mark("KEPT-under-a-heading", two, top(4))),
            (
                three,
                with(
                    mark("GONE-chapter", root, text("GONE-place")),
                    &[("Prev", two.into())],
                ),
            ),
        ];
        for (id, mark) in marks {
            self.doc.set_object(id, mark);
        }
        self.catalog.set("Outlines", root);
    }

    /// Labels "1", "GONE-label-1", "v", "vi", and two articles: one on page 2,
    /// one that runs over the pages 2, 3 and 4.
    fn labels_and_article(&mut self) {
        let rules = [
            (0, dictionary! { "S" => "D" }),
            (1, dictionary! { "S" => "D", "P" => text("GONE-label-") }),
            (2, dictionary! { "S" => "r", "St" => 5 }),
        ];
        let rules = rules
            .into_iter()
            .flat_map(|(page, rule)| [page.into(), rule.into()]);
        let rules: Vec<Object> = rules.collect();
        self.catalog
            .set("PageLabels", dictionary! { "Nums" => rules });

        let mut threads = Vec::new();
        for (title, on) in [("GONE-article", vec![2]), ("KEPT-article", vec![2, 3, 4])] {
            let thread = self.doc.new_object_id();
            let beads: Vec<ObjectId> = on.iter().map(|_| self.doc.new_object_id()).collect();
            for (place, page) in on.iter().enumerate() {
                let bead = dictionary! { "T" => thread, "P" => self.page(*page),
                "N" => beads[(place + 1) % beads.len()],
                "V" => beads[(place + beads.len() - 1) % beads.len()],
                "R" => vec![0.into(), 0.into(), 9.into(), 9.into()] };
                self.doc.set_object(beads[place], bead);
            }
            let info = dictionary! { "Title" => text(title) };
            self.doc
                .set_object(thread, dictionary! { "F" => beads[0], "I" => info });
            threads.push(thread.into());
        }
        self.catalog.set("Threads", threads);
    }

    /// One element for each page, and one that runs from page 2 to page 3.
    fn tags(&mut self) {
        let root = self.doc.new_object_id();
        let whole = self.doc.new_object_id();
        let mut kids: Vec<Object> = Vec::new();
        let mut table: Vec<Object> = Vec::new();
        for (page, spoken) in [
            (1, "KEPT-spoken"),
            (2, "GONE-spoken"),
            (3, "KEPT-more"),
            (4, "KEPT-last"),
        ] {
            let element = dictionary! { "Type" => "StructElem", "S" => "P", "P" => whole,
            "Pg" => self.page(page), "K" => 0, "ActualText" => text(spoken) };
            let element = self.doc.add_object(element);
            kids.push(element.into());
            table.extend([(page as i64 - 1).into(), vec![element.into()].into()]);
        }
        let part = |page| dictionary! { "Type" => "MCR", "Pg" => self.page(page), "MCID" => 1 };
        let over_two = dictionary! { "Type" => "StructElem", "S" => "P", "P" => whole,
        "K" => vec![part(2).into(), part(3).into()], "Alt" => text("GONE-over-two") };
        kids.push(self.doc.add_object(over_two).into());
        let document =
            dictionary! { "Type" => "StructElem", "S" => "Document", "P" => root, "K" => kids };
        self.doc.set_object(whole, document);
        let tree = dictionary! { "Type" => "StructTreeRoot", "K" => whole,
        "ParentTree" => dictionary! { "Nums" => table } };
        self.doc.set_object(root, tree);
        self.catalog.set("StructTreeRoot", root);
        self.catalog
            .set("MarkInfo", dictionary! { "Marked" => true });
    }

    /// Two levels. All pages take one list with every picture of the document
    /// from the top.
    fn page_tree(&mut self) {
        let font =
            dictionary! { "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica" };
        let font = self.doc.add_object(font);
        let mut pictures = Dictionary::new();
        for (name, content) in [("Both", "KEPT-picture"), ("Lone", "GONE-picture")] {
            let picture = dictionary! { "Type" => "XObject", "Subtype" => "Image", "Width" => 2,
            "Height" => 2, "BitsPerComponent" => 8, "ColorSpace" => "DeviceRGB" };
            pictures.set(name, self.stream(picture, content));
        }
        for (name, content) in [
            ("Shape", "0 0 5 5 re f % KEPT-shape"),
            ("Hidden", "0 0 5 5 re f % GONE-shape"),
        ] {
            let shape = dictionary! { "Type" => "XObject", "Subtype" => "Form",
            "BBox" => vec![0.into(), 0.into(), 9.into(), 9.into()] };
            pictures.set(name, self.stream(shape, content));
        }
        let list = dictionary! { "Font" => dictionary! { "F1" => font }, "XObject" => pictures };
        let [root, left, right] = [(); 3].map(|()| self.doc.new_object_id());
        for number in 1..=4 {
            let own = match number {
                2 => "(GONE-text) Tj ET /Hidden Do q 20 0 0 20 9 9 cm /Lone Do Q".to_string(),
                _ => format!("(KEPT-text-{number}) Tj ET"),
            };
            let content = format!(
                "/P <</MCID 0>> BDC BT /F1 9 Tf 5 60 Td {own} EMC \
                /Shape Do q 20 0 0 20 50 50 cm /Both Do Q"
            );
            let mut page = dictionary! { "Type" => "Page",
            "Parent" => if number < 3 { left } else { right },
            "MediaBox" => vec![0.into(), 0.into(), (100 + number as i64).into(), 150.into()],
            "Contents" => self.stream(dictionary! {}, &content),
            "StructParents" => number as i64 - 1,
            "Annots" => self.items[number - 1].clone() };
            let private = format!("GONE-private-{number}");
            page.set(
                "PieceInfo",
                dictionary! { "Other" => dictionary! { "Private" => text(&private) } },
            );
            if number == 2 {
                let picture = dictionary! { "Width" => 2, "Height" => 2, "BitsPerComponent" => 8,
                "ColorSpace" => "DeviceRGB" };
                page.set("Thumb", self.stream(picture, "GONE-preview"));
            }
            self.doc.set_object(self.pages[number - 1], page);
        }
        for (id, pages) in [(left, [1, 2]), (right, [3, 4])] {
            let kids = pages.map(|page| self.page(page)).to_vec();
            let node =
                dictionary! { "Type" => "Pages", "Parent" => root, "Count" => 2, "Kids" => kids };
            self.doc.set_object(id, node);
        }
        let top = dictionary! { "Type" => "Pages", "Count" => 4, "Resources" => list,
        "Kids" => vec![left.into(), right.into()] };
        self.doc.set_object(root, top);
        self.catalog.set("Type", "Catalog");
        self.catalog.set("Pages", root);
        let catalog = self.doc.add_object(self.catalog.clone());
        self.doc.trailer.set("Root", catalog);
        let info = self
            .doc
            .add_object(dictionary! { "Title" => text("KEPT-title") });
        self.doc.trailer.set("Info", info);
    }

    pub(super) fn save(mut self, desk: &Desk) -> PathBuf {
        PathBuf::from(desk.save("in.pdf", &mut self.doc))
    }
}

/// All bytes of the file, and once more each stream that is packed, unpacked.
/// It reads the file and no table of its objects, so a part that no reader
/// finds is there too.
pub(super) fn unpacked(path: &Path) -> Vec<u8> {
    unpacked_bytes(&std::fs::read(path).unwrap())
}

pub(super) fn unpacked_bytes(bytes: &[u8]) -> Vec<u8> {
    let mut all = bytes.to_vec();
    let mark = b"stream";
    let starts = bytes.windows(mark.len()).enumerate();
    for (at, _) in starts.filter(|(_, word)| word == mark) {
        let packed = &bytes[at + mark.len()..];
        let line = packed
            .iter()
            .take_while(|byte| b"\r\n".contains(byte))
            .count();
        let _ = ZlibDecoder::new(&packed[line..]).read_to_end(&mut all);
    }
    all
}

/// Each word of the file that begins with `mark`.
pub(super) fn words(path: &Path, mark: &str) -> Vec<String> {
    words_in(&unpacked(path), mark)
}

/// Each word that begins with `mark` in bytes that are unpacked.
pub(super) fn words_in(all: &[u8], mark: &str) -> Vec<String> {
    let starts = all.windows(mark.len()).enumerate();
    let starts = starts.filter(|(_, word)| *word == mark.as_bytes());
    let word = |at: usize| {
        let end = |byte: &&u8| byte.is_ascii_alphanumeric() || **byte == b'-';
        let word: Vec<u8> = all[at..].iter().take_while(end).copied().collect();
        String::from_utf8(word).unwrap()
    };
    let mut found: Vec<String> = starts.map(|(at, _)| word(at)).collect();
    found.sort();
    found.dedup();
    found
}

/// Each way in the app that leaves page 2 out: its name and its files.
pub(super) async fn each_way(desk: &Desk, input: &Path) -> Vec<(&'static str, Vec<PathBuf>)> {
    let out = |name: &str| desk.at(name);
    extract_pages(input, &[1, 3, 4], &out("extract.pdf")).unwrap();
    delete_pages(input, &[2], &out("delete.pdf")).unwrap();
    reorder_pages(input, &[1, 3, 4], &out("reorder.pdf")).unwrap();
    reorder_pages(input, &[4, 1, 3], &out("moved.pdf")).unwrap();
    let parts = split_pdf(input, &[1..=1, 3..=4], &out("parts"), |_| Ok(())).unwrap();
    let of = |name: &str| vec![out(name)];
    let mut ways = vec![
        ("Extract", of("extract.pdf")),
        ("Delete", of("delete.pdf")),
        ("Organize", of("reorder.pdf")),
        ("moved pages", of("moved.pdf")),
        ("Split", parts),
    ];
    let steps = [
        (
            "the step Extract",
            NodeKind::Extract {
                pages: vec![1, 3, 4],
            },
        ),
        (
            "the step Delete",
            NodeKind::OrganizeDelete { pages: vec![2] },
        ),
        (
            "the step Reorder",
            NodeKind::OrganizeReorder {
                new_order: vec![1, 3, 4],
            },
        ),
        (
            "the step Split",
            NodeKind::Split {
                ranges: vec![[1, 1], [3, 4]],
            },
        ),
    ];
    for (name, step) in steps {
        ways.push((name, desk.step(step, input.to_str().unwrap()).await));
    }
    ways
}

/// Input: page 2, held in each way that a PDF knows. Expected: no word of it
/// is in the new file, also not in a packed part that no reader finds.
#[tokio::test]
async fn a_removed_page_leaves_nothing_in_the_file() {
    let desk = Desk::new();
    let input = Held::new().save(&desk);
    assert_eq!(
        words(&input, "GONE-").len(),
        25,
        "{:?}",
        words(&input, "GONE-")
    );

    let mut left = Vec::new();
    for (way, files) in each_way(&desk, &input).await {
        for file in files {
            let words = words(&file, "GONE-");
            if !words.is_empty() {
                left.push((way, words));
            }
        }
    }
    assert!(left.is_empty(), "{left:#?}");
}

/// The name of a way to change the pages, and the call with input and output.
type Way = (&'static str, fn(&Path, &Path));

/// The three ways that keep the pages 1, 3 and 4 in one file.
const WAYS: [Way; 3] = [
    ("Extract", |input, output| {
        extract_pages(input, &[1, 3, 4], output).unwrap()
    }),
    ("Delete", |input, output| {
        delete_pages(input, &[2], output).unwrap()
    }),
    ("Organize", |input, output| {
        reorder_pages(input, &[1, 3, 4], output).unwrap()
    }),
];

/// The result of each of the `WAYS` for the document `Held`.
fn kept(check: impl Fn(&str, &Document)) {
    let desk = Desk::new();
    let input = Held::new().save(&desk);
    let output = desk.at("out.pdf");
    for (way, make) in WAYS {
        make(&input, &output);
        assert_eq!(widths(&output), [101.0, 103.0, 104.0], "{way}");
        check(way, &load_guarded(&output).unwrap());
    }
}

fn dict<'a>(doc: &'a Document, value: &'a Object) -> &'a Dictionary {
    doc.dereference(value).unwrap().1.as_dict().unwrap()
}

fn at<'a>(doc: &'a Document, dict: &'a Dictionary, key: &str) -> Option<&'a Object> {
    let value = dict.get(key.as_bytes()).ok()?;
    Some(doc.dereference(value).unwrap().1)
}

fn string(doc: &Document, dict: &Dictionary, key: &str) -> String {
    let value = at(doc, dict, key).unwrap().as_str().unwrap();
    String::from_utf8(value.to_vec()).unwrap()
}

fn list(doc: &Document, dict: &Dictionary, key: &str) -> Vec<Object> {
    let list = at(doc, dict, key).map(|list| list.as_array().unwrap().clone());
    list.unwrap_or_default()
}

/// The page (from 1) that a goal leads to. A name is looked up in both tables.
fn page_of(doc: &Document, goal: &Object) -> usize {
    let goal = doc.dereference(goal).unwrap().1;
    match goal {
        Object::Array(place) => {
            let page = place[0].as_reference().unwrap();
            1 + page_ids(doc).iter().position(|id| *id == page).unwrap()
        }
        Object::Dictionary(place) => page_of(doc, place.get(b"D").unwrap()),
        Object::String(name, _) => {
            let names = at(doc, doc.catalog().unwrap(), "Names").unwrap();
            let places = dict(doc, names.as_dict().unwrap().get(b"Dests").unwrap());
            let places = list(doc, places, "Names");
            let mut pairs = places.chunks(2);
            let pair = pairs.find(|pair| pair[0].as_str().unwrap() == name);
            page_of(doc, &pair.unwrap()[1])
        }
        other => panic!("{other:?}"),
    }
}

/// Everything that a kept page or the document uses is still there.
#[tokio::test]
async fn what_the_kept_pages_use_stays() {
    let desk = Desk::new();
    let input = Held::new().save(&desk);
    let expected = words(&input, "KEPT-");
    for (way, make) in WAYS {
        let output = desk.at("out.pdf");
        make(&input, &output);
        assert_eq!(words(&output, "KEPT-"), expected, "{way}");
    }
}

/// Links to page 2 lead nowhere. The other ones lead to the page that they
/// named, also the one with a page number.
#[tokio::test]
async fn a_link_leads_to_its_page_or_nowhere() {
    kept(|way, doc| {
        let links = list(doc, page_dict(doc, 1), "Annots");
        let links = links.iter().map(|link| dict(doc, link));
        let links =
            links.filter(|link| link.get(b"Subtype").unwrap().as_name().unwrap() == b"Link");
        let goals = links.map(|link| {
            let action = at(doc, link, "A").map(|action| action.as_dict().unwrap());
            let goal = link
                .get(b"Dest")
                .ok()
                .or(action.and_then(|action| action.get(b"D").ok()));
            goal.map(|goal| page_of(doc, goal))
        });
        let goals: Vec<Option<usize>> = goals.collect();
        let nowhere = [None; 4];
        assert_eq!(goals[..4], nowhere, "{way}");
        assert_eq!(goals[4..], [Some(2), Some(2), Some(3)], "{way}");
        assert!(
            !doc.catalog().unwrap().has(b"OpenAction"),
            "{way}: it opened at page 2"
        );
    });
}

/// The rows of the bookmarks: level, title, page.
fn rows(doc: &Document, parent: &Dictionary, level: usize) -> Vec<(usize, String, Option<usize>)> {
    let mut rows = Vec::new();
    let mut next = parent.get(b"First").ok();
    let mut last = None;
    while let Some(id) = next {
        let mark = dict(doc, id);
        assert_eq!(mark.get(b"Prev").ok(), last, "the way back");
        let goal = mark.get(b"Dest").ok().map(|goal| page_of(doc, goal));
        rows.push((level, string(doc, mark, "Title"), goal));
        rows.extend(self::rows(doc, mark, level + 1));
        (last, next) = (next, mark.get(b"Next").ok());
    }
    assert_eq!(parent.get(b"Last").ok(), last, "the last one");
    rows
}

#[tokio::test]
async fn a_bookmark_to_a_removed_page_goes_and_the_other_ones_still_work() {
    kept(|way, doc| {
        let root = dict(doc, doc.catalog().unwrap().get(b"Outlines").unwrap());
        let expected = [
            (0, "KEPT-chapter", Some(1)),
            (1, "KEPT-section", Some(2)),
            (0, "KEPT-heading", None),
            (1, "KEPT-under-a-heading", Some(3)),
        ];
        let expected = expected.map(|(level, title, page)| (level, title.to_string(), page));
        assert_eq!(rows(doc, root, 0), expected, "{way}");
        assert_eq!(root.get(b"Count").unwrap().as_i64().unwrap(), 4, "{way}");
    });
}

/// "GONE-label-" goes with page 2, and "v" and "vi" stay on their pages.
#[tokio::test]
async fn a_kept_page_keeps_its_label() {
    kept(|way, doc| {
        let labels = dict(doc, doc.catalog().unwrap().get(b"PageLabels").unwrap());
        let runs = list(doc, labels, "Nums");
        let run = |pair: &[Object]| {
            let rule = pair[1].as_dict().unwrap();
            let style = rule.get(b"S").unwrap().as_name().unwrap().to_vec();
            let first = rule.get(b"St").map_or(1, |first| first.as_i64().unwrap());
            (pair[0].as_i64().unwrap(), style, first, rule.has(b"P"))
        };
        let runs: Vec<_> = runs.chunks(2).map(run).collect();
        assert_eq!(
            runs,
            [(0, b"D".to_vec(), 1, false), (1, b"r".to_vec(), 5, false)],
            "{way}"
        );
    });
}

/// The field with a box on page 1 and one on page 2 keeps its value and the
/// box on page 1. The field on page 2 alone goes.
#[tokio::test]
async fn a_field_keeps_its_value_and_its_kept_box() {
    kept(|way, doc| {
        let form = dict(doc, doc.catalog().unwrap().get(b"AcroForm").unwrap());
        let fields = list(doc, form, "Fields");
        assert_eq!(fields.len(), 1, "{way}");
        assert_eq!(list(doc, form, "CO"), fields, "{way}");
        let field = dict(doc, &fields[0]);
        assert_eq!(string(doc, field, "V"), "KEPT-value", "{way}");
        let boxes = list(doc, field, "Kids");
        assert_eq!(boxes.len(), 1, "{way}");
        let items = list(doc, page_dict(doc, 1), "Annots");
        assert!(items.contains(&boxes[0]), "{way}: the box is on page 1");
    });
}

/// The article over the pages 2, 3 and 4 is a ring over the last two.
#[tokio::test]
async fn an_article_closes_over_the_part_that_went() {
    kept(|way, doc| {
        let threads = list(doc, doc.catalog().unwrap(), "Threads");
        assert_eq!(threads.len(), 1, "{way}");
        let first = dict(doc, &threads[0]).get(b"F").unwrap();
        let second = dict(doc, first).get(b"N").unwrap();
        let page = |bead| dict(doc, bead).get(b"P").unwrap().as_reference().unwrap();
        assert_eq!([page(first), page(second)], page_ids(doc)[1..], "{way}");
        assert_eq!(
            dict(doc, second).get(b"N").unwrap(),
            first,
            "{way}: the ring"
        );
        assert_eq!(
            dict(doc, first).get(b"V").unwrap(),
            second,
            "{way}: the way back"
        );
    });
}

/// The order of reading has the elements of the kept pages, and the element
/// over two pages has only its part on page 3.
#[tokio::test]
async fn the_tags_of_the_kept_pages_stay() {
    kept(|way, doc| {
        let root = dict(doc, doc.catalog().unwrap().get(b"StructTreeRoot").unwrap());
        let whole = dict(doc, &list(doc, root, "K")[0]).clone();
        let elements = list(doc, &whole, "K");
        let elements: Vec<&Dictionary> = elements.iter().map(|id| dict(doc, id)).collect();
        assert_eq!(elements.len(), 4, "{way}");
        let parts = list(doc, elements[3], "K");
        let parts = parts.iter().map(|part| dict(doc, part).get(b"Pg").unwrap());
        let pages: Vec<ObjectId> = parts.map(|page| page.as_reference().unwrap()).collect();
        assert_eq!(pages, page_ids(doc)[1..2], "{way}");
        let table = list(doc, dict(doc, root.get(b"ParentTree").unwrap()), "Nums");
        let numbers = table.chunks(2).map(|pair| pair[0].as_i64().unwrap());
        assert_eq!(numbers.collect::<Vec<_>>(), [0, 2, 3], "{way}");
    });
}

/// Version 1.1.0 left a removed page in the file. The next change of the pages
/// takes it out, also when no page goes now.
#[tokio::test]
async fn a_page_that_an_older_version_left_behind_goes() {
    let desk = Desk::new();
    let mut held = Held::new();
    held.doc.delete_pages(&[2]);
    let input = held.save(&desk);
    assert!(words(&input, "GONE-").contains(&"GONE-text".to_string()));
    let output = desk.at("out.pdf");
    reorder_pages(&input, &[3, 1, 2], &output).unwrap();
    assert_eq!(widths(&output), [104.0, 101.0, 103.0]);
    // Nobody can say any more that a bookmark or a label belonged to the page.
    let left = words(&output, "GONE-");
    let of_page = [
        "GONE-text",
        "GONE-picture",
        "GONE-shape",
        "GONE-value",
        "GONE-comment",
    ];
    let of_page = of_page.map(str::to_string);
    assert!(of_page.iter().all(|word| !left.contains(word)), "{left:?}");
}

/// The second copy of a form (XFA) holds the values of all pages in one text,
/// so it goes. In memory: the virus scanner of a PC holds a new file with such
/// a part for a moment.
#[test]
fn the_second_copy_of_the_form_goes() {
    let mut held = Held::new();
    let copy = held.stream(dictionary! {}, "GONE-xfa");
    let catalog = held.doc.catalog_mut().unwrap();
    let form = catalog.get(b"AcroForm").unwrap().as_reference().unwrap();
    let form = held.doc.get_dictionary_mut(form).unwrap();
    form.set("XFA", copy);
    let whole = Whole::of(&held.doc).unwrap();
    for (order, stays) in [(vec![1, 3, 4], false), (vec![4, 3, 2, 1], true)] {
        let mut bytes = Vec::new();
        let mut kept = whole.keep_pages(&order).unwrap();
        kept.save_to(&mut bytes).unwrap();
        let has_copy = bytes.windows(8).any(|word| word == b"GONE-xfa");
        assert_eq!(has_copy, stays, "{order:?}");
    }
}

/// Input: a file whose objects stand packed in object streams. Expected: the
/// same as for a plain file.
#[tokio::test]
async fn a_packed_file_leaves_nothing_too() {
    let desk = Desk::new();
    let mut held = Held::new();
    let input = desk.at("packed.pdf");
    let mut file = BufWriter::new(std::fs::File::create(&input).unwrap());
    let packed = SaveOptions::builder()
        .use_object_streams(true)
        .use_xref_streams(true)
        .compression_level(6);
    held.doc
        .save_with_options(&mut file, packed.build())
        .unwrap();
    drop(file);
    let bytes = std::fs::read(&input).unwrap();
    let is_plain = |word: &String| {
        bytes
            .windows(word.len())
            .any(|part| part == word.as_bytes())
    };
    assert!(!words(&input, "GONE-").iter().all(is_plain), "it is packed");
    let output = desk.at("out.pdf");
    delete_pages(&input, &[2], &output).unwrap();
    assert_eq!(words(&output, "GONE-"), Vec::<String>::new());
}

/// Organize with all pages in a new order takes nothing out.
#[tokio::test]
async fn a_new_order_loses_nothing() {
    let desk = Desk::new();
    let input = Held::new().save(&desk);
    let output = desk.at("out.pdf");
    reorder_pages(&input, &[4, 2, 1, 3], &output).unwrap();
    assert_eq!(widths(&output), [104.0, 102.0, 101.0, 103.0]);
    for mark in ["GONE-", "KEPT-"] {
        assert_eq!(words(&output, mark), words(&input, mark));
    }
}

real_test! {
    /// Page against picture: a kept page looks the same as before.
    async fn a_kept_page_looks_the_same() {
        let desk = Desk::new();
        let input = Held::new().save(&desk);
        let output = desk.at("out.pdf");
        delete_pages(&input, &[2], &output).unwrap();
        let mut pictures = Vec::new();
        for (file, page) in [(&input, 0), (&input, 2), (&input, 3), (&output, 0), (&output, 1), (&output, 2)] {
            let picture = desk.at(&format!("{}.png", pictures.len()));
            let drawn = crate::services::drawn_file::DrawnFile::of(file, desk.files.path());
            let drawn = drawn.await.unwrap();
            let mupdf = &desk.state.mupdf;
            mupdf.render_page_to_png(&drawn, page, &picture, 144, None).await.unwrap();
            let picture = image::open(picture).unwrap().to_rgba8();
            assert!(picture.pixels().any(|pixel| pixel.0 != [255; 4]), "it draws");
            pictures.push(picture);
        }
        let (before, after) = pictures.split_at(3);
        assert!(before == after, "a kept page looks different");
    }
}
