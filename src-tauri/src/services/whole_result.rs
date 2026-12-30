//! Does the new file still hold what the old one held? (Plan 177 A6,
//! controller call 1.)
//!
//! Ghostscript goes on after an error. It leaves out a page that it cannot
//! read, writes an empty page for a content that it cannot read, and ends
//! with success. So the app counts the pages of the input before the run and
//! compares the result with it. No page is drawn for the check.
//!
//! A page that is empty in the result is right when it is empty in the input.
//! It is a loss when a content stream of the input stops before its end: then
//! nobody knows what the page showed, and Ghostscript prints nothing.
use crate::error::{AppError, AppResult};
use crate::services::ocr_geometry::inherited_page_value;
use crate::services::pdf_guard::{load_guarded, load_guarded_objects};
use lopdf::{Dictionary, Document, Object, ObjectId, Stream};
use std::collections::HashSet;
use std::path::Path;

/// Levels of a page tree. A real file has a few.
const TREE_DEPTH: usize = 256;
/// Pages of one file. A tree that names itself has no end.
const MOST_PAGES: usize = 1_000_000;

/// The number of pages of the file at `path`. A file that needs a password
/// asks for it, and a file whose pages cannot be counted is an error.
pub fn count_pages(path: &Path) -> AppResult<usize> {
    Ok(count_and_claim(path)?.0)
}

/// The number of pages, and whether `/Count` of the file says the same.
/// mutool and LibreOffice read only as many pages as `/Count` says.
pub fn count_and_claim(path: &Path) -> AppResult<(usize, bool)> {
    let bytes = std::fs::read(path)?;
    let doc = load_guarded_objects(&bytes, path).map_err(AppError::pdf_load)?;
    let pages = page_ids(&doc)?.len();
    let tree = doc
        .catalog()
        .and_then(|root| root.get_deref(b"Pages", &doc));
    let tree = tree.and_then(Object::as_dict);
    let claim = tree.and_then(|tree| tree.get_deref(b"Count", &doc)?.as_i64());
    Ok((pages, claim.is_ok_and(|claim| claim == pages as i64)))
}

/// `Ok` when `output` has `expected` pages and no page that lost its content.
/// `input` is read again only when a page of the output is empty.
pub fn check_whole(input: &Path, expected: usize, output: &Path) -> AppResult<()> {
    let empty = empty_pages(output, expected)?;
    if empty.is_empty() {
        return Ok(());
    }
    let source = load_guarded(input).map_err(AppError::pdf_load)?;
    let source_pages = page_ids(&source)?;
    let is_lost = |page: &usize| {
        let id = source_pages.get(*page);
        id.is_none_or(|id| has_cut_content(&source, *id))
    };
    match empty.into_iter().find(is_lost) {
        None => Ok(()),
        Some(page) => Err(no_result(format!("page {} is empty", page + 1))),
    }
}

/// The places of the pages in `output` that show nothing. An `output` that
/// does not open, or that has another number of pages, is an error.
fn empty_pages(output: &Path, expected: usize) -> AppResult<Vec<usize>> {
    let written = load_guarded(output).map_err(|error| {
        let other = AppError::io_cause(&error);
        other.unwrap_or_else(|| no_result(format!("it does not open: {error}")))
    })?;
    let ids = page_ids(&written)?;
    if ids.len() != expected {
        return Err(no_result(format!("{} of {expected} pages", ids.len())));
    }
    let places = 0..expected;
    Ok(places
        .filter(|place| draws_nothing(&written.get_page_content(ids[*place])))
        .collect())
}

fn no_result(reason: String) -> AppError {
    tracing::warn!("the result is not whole: {reason}");
    AppError::PagesUnreadable
}

/// The pages in their order. A page that is named twice is there twice. An
/// entry of the tree that is not in the file is an error, not a page less.
///
/// lopdf's `get_pages` passes over an entry with no `/Type`, which a reader
/// shows, and over an entry that is not there.
pub(crate) fn page_ids(doc: &Document) -> AppResult<Vec<ObjectId>> {
    let mut found = Vec::new();
    let root = doc.catalog().and_then(|catalog| catalog.get(b"Pages"));
    let root = root.and_then(Object::as_reference);
    let mut open = vec![(root.map_err(|_| AppError::PagesUnreadable)?, 0)];
    while let Some((id, depth)) = open.pop() {
        let entry = doc.get_dictionary(id).ok();
        let entry = entry.filter(|_| depth < TREE_DEPTH && found.len() < MOST_PAGES);
        let entry = entry.ok_or(AppError::PagesUnreadable)?;
        match kids(doc, entry) {
            Some(kids) => open.extend(kids?.into_iter().rev().map(|kid| (kid, depth + 1))),
            None => found.push(id),
        }
    }
    if found.is_empty() {
        return Err(AppError::PagesUnreadable);
    }
    Ok(found)
}

/// `None` for a page.
fn kids(doc: &Document, entry: &Dictionary) -> Option<AppResult<Vec<ObjectId>>> {
    let kids = entry.get_deref(b"Kids", doc).ok()?.as_array().ok()?;
    let ids = kids.iter().map(Object::as_reference);
    let ids: Result<Vec<ObjectId>, _> = ids.collect();
    Some(ids.map_err(|_| AppError::PagesUnreadable))
}

/// True for a content with nothing but numbers and the operators that save,
/// restore and move. Ghostscript writes `q 0.1 0 0 0.1 0 0 cm Q`.
fn draws_nothing(content: &[u8]) -> bool {
    content
        .split(u8::is_ascii_whitespace)
        .filter(|word| !word.is_empty())
        .all(|word| matches!(word, b"q" | b"Q" | b"cm") || is_number(word))
}

fn is_number(word: &[u8]) -> bool {
    std::str::from_utf8(word).is_ok_and(|word| word.parse::<f64>().is_ok())
}

/// True when a content stream of the page, or a form that the page can draw,
/// stops before its end.
fn has_cut_content(doc: &Document, page: ObjectId) -> bool {
    let streams = doc.get_page_contents(page).into_iter();
    let mut streams = streams.filter_map(|id| doc.get_object(id).ok()?.as_stream().ok());
    streams.any(is_cut) || has_cut_form(doc, page)
}

fn has_cut_form(doc: &Document, page: ObjectId) -> bool {
    let resources = inherited_page_value(doc, page, b"Resources").ok().flatten();
    let mut open: Vec<&Dictionary> = resources
        .and_then(|found| found.as_dict().ok())
        .into_iter()
        .collect();
    let mut seen = HashSet::new();
    while let Some(resources) = open.pop() {
        for form in forms(doc, resources, &mut seen) {
            if is_cut(form) {
                return true;
            }
            let own = form.dict.get_deref(b"Resources", doc);
            open.extend(own.and_then(Object::as_dict).ok());
        }
    }
    false
}

/// The forms in `resources` that `seen` does not hold yet.
fn forms<'a>(
    doc: &'a Document,
    resources: &'a Dictionary,
    seen: &mut HashSet<ObjectId>,
) -> Vec<&'a Stream> {
    let objects = resources.get_deref(b"XObject", doc);
    let Ok(objects) = objects.and_then(Object::as_dict) else {
        return Vec::new();
    };
    let ids = objects
        .iter()
        .filter_map(|(_, value)| value.as_reference().ok());
    ids.filter(|id| seen.insert(*id))
        .filter_map(|id| doc.get_object(id).ok()?.as_stream().ok())
        .filter(|stream| is_form(stream))
        .collect()
}

fn is_form(stream: &Stream) -> bool {
    let kind = stream.dict.get(b"Subtype").and_then(Object::as_name);
    kind.is_ok_and(|kind| kind == b"Form")
}

/// True for a compressed stream that has no end. The checksum after the end
/// is not read: a file with a wrong one is common, and its page is whole.
pub(crate) fn is_cut(stream: &Stream) -> bool {
    let filters = stream.filters().unwrap_or_default();
    if filters.first().copied() != Some(b"FlateDecode") {
        return false;
    }
    let Some(packed) = stream.content.get(2..) else {
        return true;
    };
    let mut inflate = flate2::Decompress::new(false);
    let mut room = vec![0; 32 * 1024];
    loop {
        let (read, wrote) = (inflate.total_in(), inflate.total_out());
        let rest = &packed[read as usize..];
        match inflate.decompress(rest, &mut room, flate2::FlushDecompress::None) {
            Ok(flate2::Status::StreamEnd) => return false,
            Err(_) => return true,
            Ok(_) if (inflate.total_in(), inflate.total_out()) == (read, wrote) => return true,
            Ok(_) => {}
        }
    }
}
