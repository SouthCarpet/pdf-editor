//! A page keeps what it takes from the nodes above it (plan 177 A6,
//! controller call 36 a). ISO 32000-1, 7.7.3.4: a page can take `/Resources`,
//! `/MediaBox`, `/CropBox` and `/Rotate` from any node above it. A function
//! that writes a new `/Kids` takes the page away from that node.
use super::option_proof_tests::{page_ids, real_test, Desk};
use crate::services::drawn_file::DrawnFile;
use crate::services::ocr_geometry::inherited_page_value;
use crate::services::pdf_editor;
use crate::services::pdf_guard::load_guarded;
use crate::services::stamp_pages::{stamp_pages, PageSpot, StampPlace};
use image::RgbaImage;
use lopdf::{dictionary, Dictionary, Document, Object, ObjectId, Stream};
use std::path::{Path, PathBuf};

const INHERITED: [&str; 4] = ["Resources", "MediaBox", "CropBox", "Rotate"];

/// Four pages with the texts "page 1" to "page 4". The tree has three levels.
/// Pages 1 and 2 have a middle node with all four values, page 3 has another
/// one with two of them, and page 4 takes its size and its font from the root.
fn tree() -> Document {
    let mut doc = Document::with_version("1.7");
    let [root, turned, small] = [(); 3].map(|()| doc.new_object_id());
    let pages = [(turned, 1), (turned, 2), (small, 3), (root, 4)];
    let pages = pages.map(|(parent, number)| add_page(&mut doc, parent, number));
    let kids = |pages: &[ObjectId]| Vec::from_iter(pages.iter().map(|id| Object::Reference(*id)));
    let size = |width: i64, height: i64| vec![0.into(), 0.into(), width.into(), height.into()];

    let fonts = font_resources(&mut doc, "Times-Bold");
    let node = dictionary! { "Type" => "Pages", "Parent" => root, "Count" => 2,
    "Kids" => kids(&pages[..2]), "Resources" => fonts, "MediaBox" => size(300, 200),
    "CropBox" => vec![10.into(), 20.into(), 290.into(), 190.into()], "Rotate" => 90 };
    doc.set_object(turned, node);
    let node = dictionary! { "Type" => "Pages", "Parent" => root, "Count" => 1,
    "Kids" => kids(&pages[2..3]), "MediaBox" => size(150, 120), "Rotate" => 180 };
    doc.set_object(small, node);
    let fonts = font_resources(&mut doc, "Courier");
    let of_root = vec![turned.into(), small.into(), pages[3].into()];
    let node = dictionary! { "Type" => "Pages", "Count" => 4, "Kids" => of_root,
    "Resources" => fonts, "MediaBox" => size(400, 250) };
    doc.set_object(root, node);
    let catalog = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => root });
    doc.trailer.set("Root", catalog);
    doc
}

fn add_page(doc: &mut Document, parent: ObjectId, number: usize) -> ObjectId {
    let text = format!("BT /F1 24 Tf 30 60 Td (page {number}) Tj ET");
    let content = doc.add_object(Stream::new(Dictionary::new(), text.into_bytes()));
    doc.add_object(dictionary! { "Type" => "Page", "Parent" => parent, "Contents" => content })
}

fn font_resources(doc: &mut Document, name: &str) -> Object {
    let font = dictionary! { "Type" => "Font", "Subtype" => "Type1", "BaseFont" => name };
    let font = doc.add_object(font);
    let resources = dictionary! { "Font" => dictionary! { "F1" => font } };
    doc.add_object(resources).into()
}

/// One writer of a page list. `shows` has the old page (from 1) of each page
/// of the result, and `None` for a new page.
struct Written {
    by: &'static str,
    file: PathBuf,
    shows: Vec<Option<usize>>,
}

/// Each function that writes `/Kids`, over the same file.
fn results(desk: &Desk, input: &Path) -> Vec<Written> {
    let mut made = Vec::new();
    let mut add = |by: &'static str, shows: &[usize], write: &dyn Fn(&Path)| {
        let file = desk.at(&format!("{by}.pdf"));
        write(&file);
        let shows = shows
            .iter()
            .map(|page| Some(*page).filter(|page| *page > 0));
        let shows = shows.collect();
        made.push(Written { by, file, shows });
    };
    add("insert first", &[0, 1, 2, 3, 4], &|out| {
        pdf_editor::insert_blank_page(input, -1, out, 77.0, 88.0).unwrap();
    });
    add("insert third", &[1, 2, 0, 3, 4], &|out| {
        pdf_editor::insert_blank_page(input, 1, out, 77.0, 88.0).unwrap();
    });
    add("merge", &[1, 2, 3, 4, 1, 2, 3, 4], &|out| {
        pdf_editor::merge_pdfs(&[input.into(), input.into()], out, |_| Ok(())).unwrap();
    });
    add("reorder", &[4, 3, 2, 1, 1], &|out| {
        pdf_editor::reorder_pages(input, &[4, 3, 2, 1, 1], out).unwrap();
    });
    add("extract", &[2, 3], &|out| {
        pdf_editor::extract_pages(input, &[2, 3], out).unwrap();
    });
    add("delete", &[2, 4], &|out| {
        pdf_editor::delete_pages(input, &[1, 3], out).unwrap();
    });
    let parts = pdf_editor::split_pdf(input, &[2..=4], desk.files.path(), |_| Ok(())).unwrap();
    made.push(Written {
        by: "split",
        file: parts[0].clone(),
        shows: [2, 3, 4].map(Some).to_vec(),
    });
    made
}

/// The four values of page `page` (from 0) as a reader finds them.
fn found(doc: &Document, page: usize) -> [Option<Object>; 4] {
    let id = page_ids(doc)[page];
    INHERITED.map(|key| {
        let value = inherited_page_value(doc, id, key.as_bytes()).unwrap();
        value.map(|value| match value.as_dict() {
            Ok(resources) => font_name(doc, resources),
            Err(_) => value.clone(),
        })
    })
}

/// The object numbers differ from file to file, so the font is its name.
fn font_name(doc: &Document, resources: &Dictionary) -> Object {
    let fonts = resources.get_deref(b"Font", doc);
    let Ok(font) = fonts.and_then(|fonts| fonts.as_dict()?.get_deref(b"F1", doc)) else {
        return Object::Null;
    };
    font.as_dict().unwrap().get(b"BaseFont").unwrap().clone()
}

/// A reader can go down the tree or up from the page. Both ways must agree.
fn is_listed_by_its_parent(doc: &Document, page: usize) -> bool {
    let id = page_ids(doc)[page];
    let parent = doc.get_dictionary(id).unwrap().get(b"Parent").unwrap();
    let parent = doc.get_dictionary(parent.as_reference().unwrap()).unwrap();
    let kids = parent.get(b"Kids").unwrap().as_array().unwrap();
    kids.contains(&Object::Reference(id))
}

/// Input: `tree()`. Expected: each old page has the size, the box, the turn
/// and the font that it had in the input.
#[tokio::test]
async fn each_writer_of_a_page_list_keeps_the_inherited_values() {
    let desk = Desk::new();
    let input = PathBuf::from(desk.save("in.pdf", &mut tree()));
    let before = load_guarded(&input).unwrap();

    for Written { by, file, shows } in results(&desk, &input) {
        let after = load_guarded(&file).unwrap();
        assert_eq!(page_ids(&after).len(), shows.len(), "{by}");
        for (place, old) in shows.iter().enumerate() {
            let Some(old) = old else { continue };
            let expected = found(&before, old - 1);
            assert_eq!(found(&after, place), expected, "{by}, page {old}");
            assert!(is_listed_by_its_parent(&after, place), "{by}, page {old}");
        }
    }
}

/// Input: a page list that names one page two times, as some programs write
/// it. Expected: the merge has both places.
#[tokio::test]
async fn a_merge_keeps_a_page_that_the_list_names_twice() {
    let desk = Desk::new();
    let mut doc = tree();
    let [first, .., last] = page_ids(&doc)[..] else {
        panic!("four pages")
    };
    let root = doc.catalog().unwrap().get(b"Pages").unwrap();
    let root = root.as_reference().unwrap();
    let root = doc.get_dictionary_mut(root).unwrap();
    root.set("Kids", vec![last.into(), first.into(), last.into()]);
    root.set("Count", 3);
    let input = PathBuf::from(desk.save("in.pdf", &mut doc));
    let out = desk.at("out.pdf");

    pdf_editor::merge_pdfs(&[input], &out, |_| Ok(())).unwrap();

    assert_eq!(page_ids(&load_guarded(&out).unwrap()).len(), 3);
}

/// Input: a file whose objects 1 and 2 are the contents of its pages, as many
/// programs number them. Expected: the merge has the text of each page.
/// Version 1.1.0 put its own two objects in their places.
#[tokio::test]
async fn a_merge_loses_no_object_of_the_first_file() {
    let desk = Desk::new();
    let input = PathBuf::from(desk.save("in.pdf", &mut contents_first()));
    let out = desk.at("out.pdf");

    pdf_editor::merge_pdfs(&[input.clone(), input], &out, |_| Ok(())).unwrap();

    let merged = load_guarded(&out).unwrap();
    let contents = page_ids(&merged).into_iter();
    let contents: Vec<Vec<u8>> = contents.map(|page| merged.get_page_content(page)).collect();
    let trimmed: Vec<&[u8]> = contents.iter().map(|text| text.trim_ascii()).collect();
    assert_eq!(trimmed, [b"% one", b"% two", b"% one", b"% two"]);
}

fn contents_first() -> Document {
    let mut doc = Document::with_version("1.7");
    let contents = ["% one", "% two"]
        .map(|text| doc.add_object(Stream::new(Dictionary::new(), text.as_bytes().to_vec())));
    assert_eq!(contents, [(1, 0), (2, 0)]);
    let root = doc.new_object_id();
    let size = vec![0.into(), 0.into(), 100.into(), 100.into()];
    let kids = contents.map(|content| {
        let page = dictionary! { "Type" => "Page", "Parent" => root, "Contents" => content,
        "MediaBox" => size.clone() };
        Object::Reference(doc.add_object(page))
    });
    let node = dictionary! { "Type" => "Pages", "Count" => 2, "Kids" => kids.to_vec() };
    doc.set_object(root, node);
    let catalog = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => root });
    doc.trailer.set("Root", catalog);
    doc
}

/// The picture and the text of each page, as mutool reads them.
async fn looks(desk: &Desk, file: &Path) -> Vec<(RgbaImage, String)> {
    let mupdf = &desk.state.mupdf;
    let pages = page_ids(&load_guarded(file).unwrap()).len() as u32;
    let mut looks = Vec::new();
    for page in 0..pages {
        let png = desk.at("page.png");
        let drawn = DrawnFile::as_it_is(file);
        let drawn = mupdf.render_page_to_png(&drawn, page, &png, 72, None);
        drawn.await.unwrap();
        let picture = image::open(&png).unwrap().to_rgba8();
        let number = page + 1;
        let text = mupdf.text_with_hidden_parts(file, number..=number, None);
        looks.push((picture, text.await.unwrap().trim().to_string()));
    }
    looks
}

real_test! {
    /// Input: `tree()`. Expected: each old page looks as before and has its
    /// text, in the result of each writer.
    async fn a_page_keeps_what_it_inherits_when_the_page_list_is_written() {
        let desk = Desk::new();
        let input = PathBuf::from(desk.save("in.pdf", &mut tree()));
        let before = looks(&desk, &input).await;
        let texts: Vec<&str> = before.iter().map(|(_, text)| text.as_str()).collect();
        assert_eq!(texts, ["page 1", "page 2", "page 3", "page 4"]);

        for Written { by, file, shows } in results(&desk, &input) {
            let after = looks(&desk, &file).await;
            assert_eq!(after.len(), shows.len(), "{by}");
            for ((picture, text), old) in after.iter().zip(&shows) {
                let Some(old) = old else { continue };
                let (old_picture, old_text) = &before[old - 1];
                assert_eq!(text, old_text, "{by}");
                assert!(picture == old_picture, "{by}: the picture of {old_text}");
            }
        }
    }
}

/// Input: `tree()` and a stamp on page 2 only. Expected: the other pages have
/// their values, and page 2 has its font next to the stamp.
#[tokio::test]
async fn a_stamp_keeps_the_inherited_values_too() {
    let desk = Desk::new();
    let input = PathBuf::from(desk.save("in.pdf", &mut tree()));
    let before = load_guarded(&input).unwrap();
    let picture = desk.at("stamp.png");
    RgbaImage::from_pixel(4, 4, image::Rgba([200, 0, 0, 255]))
        .save(&picture)
        .unwrap();
    let place = StampPlace {
        spot: PageSpot::Middle,
        width: 0.2,
        angle: 0.0,
    };
    let out = desk.at("out.pdf");

    stamp_pages(&input, &out, &picture, &place, Some(&[2]), 1.0).unwrap();

    let after = load_guarded(&out).unwrap();
    for page in 0..4 {
        assert_eq!(found(&after, page), found(&before, page), "page {page}");
    }
}
