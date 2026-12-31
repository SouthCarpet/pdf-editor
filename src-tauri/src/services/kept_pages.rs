//! A document with some of its pages (plan 177 A6, controller call 30).
//!
//! Extract, Split, Delete and Organize take a page out here, and the steps of
//! the Pipeline call the same functions. lopdf's `delete_pages` only cuts the
//! page out of the page tree: its text, its pictures and the values of its
//! fields stay in the file, and everybody who gets the file can read them.
//!
//! `keep_pages` works the other way round. It starts from the trailer and
//! takes only what a kept page or the document itself uses. First each part
//! that can lead to a page forgets the pages that go (`outline`, `goals`,
//! `fields`, `tags`, `threads`, `labels`, `names`). Then `copy` follows the
//! references, and no reference to a page that is gone is left to follow.
//!
//! `without_form` takes out the form in the same way, and no page (`form`).
//!
//! The source does not change, so a split reads it once for all its parts.
mod actions;
mod copy;
mod fields;
mod form;
mod goals;
mod labels;
mod names;
mod outline;
mod parts;
mod resources;
mod tags;
mod threads;
mod tree;
mod unpack;

use crate::error::AppResult;
use crate::services::whole_result::page_ids;
use lopdf::{Dictionary, Document, Object, ObjectId};
use std::collections::{HashMap, HashSet};

/// Levels of a tree in a file. A real file has a few.
const DEPTH: usize = 64;

/// A document and what each cut of it needs to know.
pub(crate) struct Whole<'a> {
    source: &'a Document,
    /// The pages in the order of the document.
    pages: Vec<ObjectId>,
    /// Each page and each node of a page tree, also a page that is in no tree:
    /// version 1.1.0 left such pages behind.
    nodes: Vec<ObjectId>,
    /// Each object that says on which page it is, with that page.
    on_page: Vec<(ObjectId, ObjectId)>,
    /// The boxes of fields that no page shows and that name no page. Version
    /// 1.1.0 left them behind with the values of the pages that went.
    stray_boxes: Vec<ObjectId>,
}

impl<'a> Whole<'a> {
    pub(crate) fn of(source: &'a Document) -> AppResult<Self> {
        let pages = page_ids(source)?;
        let dicts = || {
            let objects = source.objects.iter();
            objects.filter_map(|(id, object)| Some((*id, object.as_dict().ok()?)))
        };
        let is_node = |dict: &Dictionary| dict.has_type(b"Page") || dict.has_type(b"Pages");
        let nodes = dicts().filter(|(_, dict)| is_node(dict));
        let on_page = dicts().filter_map(|(id, dict)| Some((id, reference(dict, b"P")?)));
        let mut whole = Self {
            nodes: nodes.map(|(id, _)| id).collect(),
            on_page: on_page.collect(),
            stray_boxes: Vec::new(),
            source,
            pages,
        };
        whole.stray_boxes = whole.find_stray_boxes();
        Ok(whole)
    }

    fn find_stray_boxes(&self) -> Vec<ObjectId> {
        let cut = Cut::new(self);
        let nodes = self.nodes.iter().chain(&self.pages);
        let shown: HashSet<ObjectId> = nodes.flat_map(|page| cut.annotations(*page)).collect();
        let is_stray = |dict: &Dictionary| {
            let is = |key, name: &[u8]| {
                let value = dict.get(key).and_then(Object::as_name);
                value.is_ok_and(|value| value == name)
            };
            // A signature that nobody sees can stand on no page.
            is(b"Subtype", b"Widget") && !is(b"FT", b"Sig") && !dict.has(b"P")
        };
        let objects = self.source.objects.iter();
        let boxes = objects.filter(|(_, object)| object.as_dict().is_ok_and(is_stray));
        let boxes = boxes.map(|(id, _)| *id);
        boxes.filter(|id| !shown.contains(id)).collect()
    }

    pub(crate) fn page_count(&self) -> u32 {
        // `page_ids` stops long before this limit.
        u32::try_from(self.pages.len()).unwrap_or(u32::MAX)
    }

    /// The document with the pages of `order` (from 1, each one in the
    /// document). A number that is there twice gives two pages. An error when
    /// nobody can say that the other pages are gone.
    pub(crate) fn keep_pages(&self, order: &[u32]) -> AppResult<Document> {
        let places: Vec<usize> = order.iter().map(|page| *page as usize - 1).collect();
        let mut cut = Cut::new(self);
        cut.build_tree(&places);
        cut.settle_goals();
        if cut.is_smaller {
            cut.lose_annotations();
            cut.settle_fields();
            cut.settle_names();
            cut.settle_outline();
            cut.settle_threads();
            cut.settle_tags();
            cut.settle_labels(&places);
            // Data of other programs, often with a picture of the whole file.
            cut.catalog.remove(b"PieceInfo");
        }
        cut.copy()
    }
}

fn reference(dict: &Dictionary, key: &[u8]) -> Option<ObjectId> {
    dict.get(key).ok()?.as_reference().ok()
}

/// One cut of a `Whole`: what differs from the source.
struct Cut<'a> {
    whole: &'a Whole<'a>,
    /// The objects that differ, and the new ones.
    changed: HashMap<ObjectId, Object>,
    /// The pages that go, and what goes with them. No reference to one of
    /// them stays.
    gone: HashSet<ObjectId>,
    kept: Vec<ObjectId>,
    /// The named places on a page that goes.
    lost_names: HashSet<Vec<u8>>,
    catalog: Dictionary,
    last_id: u32,
    /// A number that no object gets. A reference to an object that is not in
    /// the source stays one: Ghostscript draws nothing for it, and it draws
    /// the part when the key is not there.
    nothing: ObjectId,
    /// True when a page goes, or when one went and left something.
    is_smaller: bool,
    /// True when a page goes now.
    takes_pages: bool,
    /// True when the form goes (`form`). Its scripts go with it.
    loses_form: bool,
}

impl<'a> Cut<'a> {
    fn new(whole: &'a Whole<'a>) -> Self {
        let source = whole.source;
        let highest = source.objects.keys().map(|(id, _)| *id).max();
        let nothing = highest.unwrap_or(0).max(source.max_id) + 1;
        Self {
            whole,
            changed: HashMap::new(),
            gone: HashSet::new(),
            kept: Vec::new(),
            lost_names: HashSet::new(),
            catalog: source.catalog().cloned().unwrap_or_default(),
            last_id: nothing,
            nothing: (nothing, 0),
            is_smaller: false,
            takes_pages: false,
            loses_form: false,
        }
    }

    fn object(&self, id: ObjectId) -> Option<&Object> {
        let source = || self.whole.source.objects.get(&id);
        self.changed.get(&id).or_else(source)
    }

    /// The object that `value` stands for. `None` for null and for a reference
    /// to nothing, which is null in a PDF.
    fn resolve<'b>(&'b self, value: &'b Object) -> Option<&'b Object> {
        let mut value = value;
        for _ in 0..DEPTH {
            match value {
                Object::Null => return None,
                Object::Reference(id) => value = self.object(*id)?,
                other => return Some(other),
            }
        }
        None
    }

    fn dict_at(&self, id: ObjectId) -> Option<&Dictionary> {
        self.object(id)?.as_dict().ok()
    }

    /// The value of `key`, with its reference followed.
    fn value<'b>(&'b self, dict: &'b Dictionary, key: &[u8]) -> Option<&'b Object> {
        self.resolve(dict.get(key).ok()?)
    }

    fn dict_in<'b>(&'b self, dict: &'b Dictionary, key: &[u8]) -> Option<&'b Dictionary> {
        self.value(dict, key)?.as_dict().ok()
    }

    /// The entries of the array `key`; none when there is no array.
    fn list_in(&self, dict: &Dictionary, key: &[u8]) -> Vec<Object> {
        let list = self.value(dict, key).and_then(|list| list.as_array().ok());
        list.cloned().unwrap_or_default()
    }

    fn is_gone(&self, value: &Object) -> bool {
        value.as_reference().is_ok_and(|id| self.gone.contains(&id))
    }

    fn new_id(&mut self) -> ObjectId {
        self.last_id += 1;
        (self.last_id, 0)
    }

    fn add(&mut self, object: impl Into<Object>) -> Object {
        let id = self.new_id();
        self.changed.insert(id, object.into());
        Object::Reference(id)
    }

    /// Puts `new` where `old` was: behind the same reference, or in its place.
    fn instead(&mut self, old: &Object, new: impl Into<Object>) -> Object {
        match old {
            Object::Reference(id) => {
                self.changed.insert(*id, new.into());
                old.clone()
            }
            _ => new.into(),
        }
    }

    /// Changes the entry `key` of the catalog; `None` takes it out.
    fn set_in_catalog(&mut self, key: &str, new: Option<Dictionary>) {
        let old = self.catalog.remove(key.as_bytes());
        if let (Some(old), Some(new)) = (old, new) {
            let new = self.instead(&old, new);
            self.catalog.set(key, new);
        }
    }
}
