use crate::error::reason::{pdf_part, unreadable_file};
use crate::error::Reason;
use crate::services::flatten::page_turn;
use crate::services::kept_pages::Whole;
use crate::services::pages::{refuse_empty, refuse_missing};
use crate::services::whole_result::page_ids;
use crate::util::atomic_write::save_pdf;
use anyhow::Result;
use lopdf::{Document, Object, ObjectId};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};

fn load_each(inputs: &[PathBuf], step: impl Fn(usize) -> Result<()>) -> Result<Vec<Document>> {
    let mut docs = Vec::with_capacity(inputs.len());
    for input in inputs {
        let doc = crate::services::pdf_guard::load_guarded(input);
        docs.push(doc.map_err(|error| unreadable_file(input, error))?);
        step(docs.len())?;
    }
    Ok(docs)
}

/// `step` gets the number of the files that are read, and an error of it stops
/// the merge.
pub fn merge_pdfs(
    inputs: &[PathBuf],
    output: &Path,
    step: impl Fn(usize) -> Result<()>,
) -> Result<()> {
    if inputs.is_empty() {
        anyhow::bail!(Reason::NoFile);
    }
    let docs = load_each(inputs, step)?;

    let mut merged = Document::with_version("1.7");
    let mut max_id = 1u32;
    let mut pages = Vec::new();
    let mut documents_objects = BTreeMap::new();

    for doc in docs {
        let mut doc = in_one_list(&doc)?;
        doc.renumber_objects_with(max_id);
        max_id = doc.max_id + 1;
        pages.extend(doc.get_pages().into_values());
        documents_objects.extend(doc.objects);
    }

    // Behind every object of the inputs, which are numbered from 1.
    let catalog_id = (max_id, 0);
    let pages_id = (max_id + 1, 0);
    let mut kids = Vec::new();

    for page_id in pages {
        if let Some(Object::Dictionary(page)) = documents_objects.get_mut(&page_id) {
            page.set("Parent", pages_id);
            kids.push(Object::Reference(page_id));
        }
    }
    merged.objects = documents_objects;

    let count = kids.len() as i64;
    let mut pages_dict = lopdf::Dictionary::new();
    pages_dict.set("Type", "Pages");
    pages_dict.set("Kids", kids);
    pages_dict.set("Count", count);
    merged
        .objects
        .insert(pages_id, Object::Dictionary(pages_dict));

    let mut catalog = lopdf::Dictionary::new();
    catalog.set("Type", "Catalog");
    catalog.set("Pages", pages_id);
    merged
        .objects
        .insert(catalog_id, Object::Dictionary(catalog));
    merged.trailer.set("Root", catalog_id);

    // We inserted objects with IDs greater than merged.max_id (which only counts
    // ids handed out by new_object_id()). Without updating it lopdf's save()
    // writes a truncated xref and the Pages Kids array dangles to objects that
    // re-parse as non-Dictionary, producing a 0-page output.
    merged.max_id = merged
        .objects
        .keys()
        .map(|(id, _)| *id)
        .max()
        .unwrap_or(merged.max_id);
    merged.renumber_objects();
    merged.compress();

    save_pdf(&mut merged, output)?;
    Ok(())
}

/// The document with all its pages in one list, each page complete in itself.
/// A page can take its size, its turn and its fonts from a node of the page
/// tree, so no function writes a `/Kids` without this step. A page that the
/// tree names two times is two pages in the list.
fn in_one_list(doc: &Document) -> Result<Document> {
    let whole = Whole::of(doc)?;
    let all: Vec<u32> = (1..=whole.page_count()).collect();
    Ok(whole.keep_pages(&all)?)
}

/// The ranges of a split as the user means them: "3-1" is 1 to 3.
pub fn split_ranges(typed: &[[u32; 2]]) -> Vec<RangeInclusive<u32>> {
    let ordered = |[a, b]: &[u32; 2]| *a.min(b)..=*a.max(b);
    typed.iter().map(ordered).collect()
}

/// A split needs a range, and each end of a range is a page of the document.
pub fn check_ranges(ranges: &[RangeInclusive<u32>], total: u32) -> Result<(), Reason> {
    if ranges.is_empty() {
        return Err(Reason::NoRanges);
    }
    refuse_missing(ranges.iter().flat_map(|r| [*r.start(), *r.end()]), total)
}

/// `step` gets the number of the parts that are written, and an error of it
/// stops the split.
pub fn split_pdf(
    input: &Path,
    ranges: &[RangeInclusive<u32>],
    out_dir: &Path,
    step: impl Fn(usize) -> Result<()>,
) -> Result<Vec<PathBuf>> {
    let doc = crate::services::pdf_guard::load_guarded(input)?;
    let whole = Whole::of(&doc)?;
    check_ranges(ranges, whole.page_count())?;
    std::fs::create_dir_all(out_dir).ok();
    let stem = input
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("split");
    let mut outputs = Vec::new();
    for (i, range) in ranges.iter().enumerate() {
        let pages: Vec<u32> = range.clone().collect();
        let out = out_dir.join(format!("{stem}_{:02}.pdf", i + 1));
        save_pages(&whole, &pages, &out)?;
        outputs.push(out);
        step(outputs.len())?;
    }
    Ok(outputs)
}

/// The pages of `pages`, in the order of the document.
pub fn extract_pages(input: &Path, pages: &[u32], output: &Path) -> Result<()> {
    let doc = crate::services::pdf_guard::load_guarded(input)?;
    let whole = Whole::of(&doc)?;
    refuse_empty(pages)?;
    refuse_missing(pages.iter().copied(), whole.page_count())?;
    let pages: BTreeSet<u32> = pages.iter().copied().collect();
    save_pages(&whole, &Vec::from_iter(pages), output)
}

pub fn delete_pages(input: &Path, pages: &[u32], output: &Path) -> Result<()> {
    let doc = crate::services::pdf_guard::load_guarded(input)?;
    let whole = Whole::of(&doc)?;
    refuse_empty(pages)?;
    refuse_missing(pages.iter().copied(), whole.page_count())?;
    let pages: HashSet<u32> = pages.iter().copied().collect();
    let left = (1..=whole.page_count()).filter(|page| !pages.contains(page));
    save_pages(&whole, &Vec::from_iter(left), output)
}

/// A page that `new_order` does not name goes. A page that it names twice is
/// there twice, and each copy can have its own turn.
pub fn reorder_pages(input: &Path, new_order: &[u32], output: &Path) -> Result<()> {
    let doc = crate::services::pdf_guard::load_guarded(input)?;
    let whole = Whole::of(&doc)?;
    refuse_missing(new_order.iter().copied(), whole.page_count())?;
    save_pages(&whole, new_order, output)
}

/// The one way out for each function that takes a page out of a document.
fn save_pages(whole: &Whole, order: &[u32], output: &Path) -> Result<()> {
    let mut doc = whole.keep_pages(order)?;
    doc.compress();
    Ok(save_pdf(&mut doc, output)?)
}

/// Turns each named page clockwise by the angle, on top of the turn that the
/// page has already. A page can have its turn from a node above it.
pub fn rotate_pages(input: &Path, page_rotations: &[(u32, i64)], output: &Path) -> Result<()> {
    let mut doc = crate::services::pdf_guard::load_guarded(input)?;
    let pages = page_ids(&doc)?;
    let numbers: Vec<u32> = page_rotations.iter().map(|(page, _)| *page).collect();
    refuse_empty(&numbers)?;
    refuse_missing(numbers, pages.len() as u32)?;
    for (page, angle) in page_rotations {
        let id = pages[*page as usize - 1];
        let turn = (page_turn(&doc, id) + angle).rem_euclid(360);
        if let Ok(page) = doc.get_dictionary_mut(id) {
            page.set("Rotate", turn);
        }
    }
    doc.compress();
    save_pdf(&mut doc, output)?;
    Ok(())
}

/// Insert a single blank page into the document AFTER the given 0-based
/// page index. Pass a negative index (`-1`) to insert before the first
/// page. The new page's MediaBox is `(0, 0, width, height)` in PDF
/// user-space (72 pt) units. Phase 11 Task 63 — Organize tool.
///
/// `after_page_index` is `impl Into<i64>` so pipeline callers can keep
/// passing `u32` (0 = after the first page) while `insert_blank_page_cmd`
/// can pass `-1` for prepend.
pub fn insert_blank_page(
    input: &Path,
    after_page_index: impl Into<i64>,
    output: &Path,
    width: f32,
    height: f32,
) -> Result<()> {
    let after_page_index = after_page_index.into();
    let source = crate::services::pdf_guard::load_guarded(input)?;
    let mut doc = match source.get_pages().len() {
        // Organize took every page away, and a blank page comes.
        0 => source,
        _ => in_one_list(&source)?,
    };
    let pages_id: ObjectId = doc
        .catalog()
        .ok()
        .and_then(|c| c.get(b"Pages").ok())
        .and_then(|o| o.as_reference().ok())
        .ok_or_else(|| pdf_part("/Pages"))?;

    // Create an empty content stream for the blank page.
    let contents_id = doc.add_object(Object::Stream(lopdf::Stream::new(
        lopdf::Dictionary::new(),
        Vec::new(),
    )));

    let mut blank = lopdf::Dictionary::new();
    blank.set("Type", Object::Name(b"Page".to_vec()));
    blank.set("Parent", pages_id);
    blank.set(
        "MediaBox",
        vec![
            Object::Real(0.0),
            Object::Real(0.0),
            Object::Real(width),
            Object::Real(height),
        ],
    );
    blank.set("Resources", lopdf::Dictionary::new());
    blank.set("Contents", Object::Reference(contents_id));
    let blank_id = doc.add_object(Object::Dictionary(blank));

    // Splice the blank into /Pages /Kids at the requested position.
    let pages_map = doc.get_pages();
    let mut kid_order: Vec<ObjectId> = (1..=pages_map.len() as u32)
        .filter_map(|n| pages_map.get(&n).copied())
        .collect();
    let insert_at = if after_page_index < 0 {
        0
    } else {
        (after_page_index as usize)
            .saturating_add(1)
            .min(kid_order.len())
    };
    kid_order.insert(insert_at, blank_id);

    if let Some(obj) = doc.objects.get_mut(&pages_id) {
        if let Ok(d) = obj.as_dict_mut() {
            d.set(
                "Kids",
                kid_order
                    .iter()
                    .map(|id| Object::Reference(*id))
                    .collect::<Vec<_>>(),
            );
            d.set("Count", kid_order.len() as i64);
        }
    }
    doc.compress();
    save_pdf(&mut doc, output)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::pdf_guard::load_guarded;
    use tempfile::tempdir;

    fn write_n_page_pdf(path: &Path, n: u32) {
        let mut doc = Document::with_version("1.7");
        let pages_id = doc.new_object_id();
        let mut kids = Vec::new();
        for _ in 0..n {
            let contents_id = doc.add_object(Object::Stream(lopdf::Stream::new(
                lopdf::Dictionary::new(),
                Vec::new(),
            )));
            let mut page = lopdf::Dictionary::new();
            page.set("Type", Object::Name(b"Page".to_vec()));
            page.set("Parent", pages_id);
            page.set(
                "MediaBox",
                vec![
                    Object::Integer(0),
                    Object::Integer(0),
                    Object::Integer(595),
                    Object::Integer(842),
                ],
            );
            page.set("Resources", lopdf::Dictionary::new());
            page.set("Contents", Object::Reference(contents_id));
            let page_id = doc.add_object(Object::Dictionary(page));
            kids.push(Object::Reference(page_id));
        }
        let count = kids.len() as i64;
        let mut pages_dict = lopdf::Dictionary::new();
        pages_dict.set("Type", "Pages");
        pages_dict.set("Kids", kids);
        pages_dict.set("Count", count);
        doc.objects.insert(pages_id, Object::Dictionary(pages_dict));
        let catalog_id = doc.new_object_id();
        let mut catalog = lopdf::Dictionary::new();
        catalog.set("Type", "Catalog");
        catalog.set("Pages", pages_id);
        doc.objects.insert(catalog_id, Object::Dictionary(catalog));
        doc.trailer.set("Root", catalog_id);
        doc.save(path).expect("write fixture pdf");
    }

    fn page_count(path: &Path) -> usize {
        load_guarded(path).unwrap().get_pages().len()
    }

    fn kid_ids(path: &Path) -> Vec<ObjectId> {
        let doc = load_guarded(path).unwrap();
        let pages = doc.get_pages();
        (1..=pages.len() as u32)
            .filter_map(|n| pages.get(&n).copied())
            .collect()
    }

    fn page_rotate(path: &Path, page_1based: u32) -> i64 {
        let doc = load_guarded(path).unwrap();
        let pages = doc.get_pages();
        let page_id = *pages.get(&page_1based).expect("page");
        doc.get_object(page_id)
            .ok()
            .and_then(|obj| obj.as_dict().ok())
            .and_then(|dict| dict.get(b"Rotate").ok())
            .and_then(|obj| obj.as_i64().ok())
            .unwrap_or(0)
    }

    #[test]
    fn reorder_empty_keep_list_drops_every_original_page() {
        let tmp = tempdir().unwrap();
        let src = tmp.path().join("src.pdf");
        write_n_page_pdf(&src, 2);
        let out = tmp.path().join("empty.pdf");
        reorder_pages(&src, &[], &out).unwrap();
        assert_eq!(page_count(&out), 0);
    }

    #[test]
    fn delete_all_pages_also_yields_empty_document() {
        let tmp = tempdir().unwrap();
        let src = tmp.path().join("src.pdf");
        write_n_page_pdf(&src, 2);
        let out = tmp.path().join("deleted.pdf");
        delete_pages(&src, &[1, 2], &out).unwrap();
        assert_eq!(page_count(&out), 0);
    }

    #[test]
    fn empty_reorder_then_prepend_blank_yields_one_page() {
        let tmp = tempdir().unwrap();
        let src = tmp.path().join("src.pdf");
        write_n_page_pdf(&src, 2);
        let empty = tmp.path().join("empty.pdf");
        reorder_pages(&src, &[], &empty).unwrap();
        let out = tmp.path().join("blank.pdf");
        insert_blank_page(&empty, -1i32, &out, 595.0, 842.0).unwrap();
        assert_eq!(page_count(&out), 1);
    }

    #[test]
    fn insert_blank_after_negative_one_prepends_before_page_one() {
        let tmp = tempdir().unwrap();
        let src = tmp.path().join("src.pdf");
        write_n_page_pdf(&src, 2);
        let before = kid_ids(&src);
        let out = tmp.path().join("prepended.pdf");
        insert_blank_page(&src, -1i32, &out, 595.0, 842.0).unwrap();
        let after = kid_ids(&out);
        assert_eq!(after.len(), 3);
        assert_eq!(after[1], before[0]);
        assert_eq!(after[2], before[1]);
        assert_ne!(after[0], before[0]);
    }

    #[test]
    fn insert_blank_after_zero_still_inserts_after_the_first_page() {
        let tmp = tempdir().unwrap();
        let src = tmp.path().join("src.pdf");
        write_n_page_pdf(&src, 2);
        let before = kid_ids(&src);
        let out = tmp.path().join("after-first.pdf");
        insert_blank_page(&src, 0u32, &out, 595.0, 842.0).unwrap();
        let after = kid_ids(&out);
        assert_eq!(after.len(), 3);
        assert_eq!(after[0], before[0]);
        assert_eq!(after[2], before[1]);
        assert_ne!(after[1], before[0]);
    }

    #[test]
    fn reorder_repeated_index_then_rotate_copy_leaves_original_unrotated() {
        let tmp = tempdir().unwrap();
        let src = tmp.path().join("src.pdf");
        write_n_page_pdf(&src, 1);
        let dup = tmp.path().join("dup.pdf");
        reorder_pages(&src, &[1, 1], &dup).unwrap();
        assert_eq!(page_count(&dup), 2);
        let rotated = tmp.path().join("rot.pdf");
        rotate_pages(&dup, &[(2, 90)], &rotated).unwrap();
        assert_eq!(page_rotate(&rotated, 1), 0);
        assert_eq!(page_rotate(&rotated, 2), 90);
    }

    /// The user sees the page as the file turns it and adds a turn to that, so
    /// the file has the sum. A page of a tree can have its turn from above.
    #[test]
    fn a_turn_comes_on_top_of_the_turn_of_the_page() {
        let tmp = tempdir().unwrap();
        let src = tmp.path().join("src.pdf");
        write_n_page_pdf(&src, 3);
        let mut doc = load_guarded(&src).unwrap();
        let first = doc.get_pages()[&1];
        doc.get_dictionary_mut(first).unwrap().set("Rotate", 180);
        let root = doc.catalog().unwrap().get(b"Pages").unwrap();
        let root = root.as_reference().unwrap();
        doc.get_dictionary_mut(root).unwrap().set("Rotate", 270);
        doc.save(&src).unwrap();

        let out = tmp.path().join("turned.pdf");
        rotate_pages(&src, &[(1, 90), (2, 180)], &out).unwrap();
        assert_eq!(page_rotate(&out, 1), 270);
        assert_eq!(page_rotate(&out, 2), 90, "270 from above and 180");
        let third = load_guarded(&out).unwrap();
        let third = third.get_dictionary(third.get_pages()[&3]).unwrap();
        assert!(!third.has(b"Rotate"), "page 3 stays as it was");
    }
}
