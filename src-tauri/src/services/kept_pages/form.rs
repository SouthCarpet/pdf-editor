//! A document with no form (plan 177 A6, fix round 1, F4).
//!
//! "Remove form data" of Optimize works here. The key `/AcroForm` is only the
//! list of the fields: the boxes stand on the pages, the values in the fields,
//! and the tag tree, the scripts, the signature and the copy as XML hold them
//! once more. So each part that leads to a field forgets it, and `copy` takes
//! only what the rest of the document uses.
use super::{reference, Cut, Whole};
use crate::error::AppResult;
use crate::services::pdf_text::text_of;
use lopdf::{Dictionary, Document, Object, ObjectId, StringFormat};
use std::collections::HashSet;

/// Words of a script that reads or writes a field. Such a script can hold the
/// text of a value, and with no form it has nothing to do.
const FORM_WORDS: [&str; 7] = [
    "getField",
    "getNthFieldName",
    "xfa",
    "resetForm",
    "event.value",
    "event.target",
    "calculateNow",
];

/// Parts of the catalog that belong to the form or to its signatures.
/// `/PieceInfo` holds data of other programs, often with the values.
const OF_FORM: [&[u8]; 5] = [
    b"AcroForm",
    b"NeedsRendering",
    b"Perms",
    b"DSS",
    b"PieceInfo",
];

impl Whole<'_> {
    /// The document with no field, no box of a field and nothing of a value.
    /// Its comments, its links and its other items stay.
    pub(crate) fn without_form(&self) -> AppResult<Document> {
        let mut cut = Cut::new(self);
        cut.kept.clone_from(&self.pages);
        cut.loses_form = true;
        cut.gone = cut.parts_of_form();
        cut.clear_pages();
        for key in OF_FORM {
            cut.catalog.remove(key);
        }
        cut.lose_xfa_pictures();
        cut.settle_goals();
        cut.settle_names();
        if !cut.gone.is_empty() {
            cut.settle_tags();
        }
        cut.copy()
    }
}

impl Cut<'_> {
    /// Each field and each box. A form can have boxes that its list does not
    /// name, and fields that no page shows.
    fn parts_of_form(&self) -> HashSet<ObjectId> {
        let objects = self.whole.source.objects.iter();
        let boxes = objects.filter(|(_, object)| object.as_dict().is_ok_and(is_box));
        let mut open: Vec<ObjectId> = boxes.map(|(id, _)| *id).collect();
        if let Some(form) = self.dict_in(&self.catalog, b"AcroForm") {
            open.extend(references(&self.list_in(form, b"Fields")));
        }
        let pages = self.whole.nodes.iter().chain(&self.whole.pages);
        let pages: HashSet<&ObjectId> = pages.collect();
        let mut found = HashSet::new();
        while let Some(id) = open.pop() {
            // A damaged list can name a page, and no page goes here.
            let Some(field) = self.dict_at(id).filter(|_| !pages.contains(&id)) else {
                continue;
            };
            if found.insert(id) {
                open.extend(references(&self.list_in(field, b"Kids")));
                open.extend(reference(field, b"Parent"));
            }
        }
        found
    }

    /// Takes the boxes out of the list of each page, and what can show them
    /// once more: the small picture of the page and data of other programs.
    fn clear_pages(&mut self) {
        for id in self.kept.clone() {
            let Some(mut page) = self.dict_at(id).cloned() else {
                continue;
            };
            page.remove(b"PieceInfo");
            let mut items = self.list_in(&page, b"Annots");
            let total = items.len();
            items.retain(|item| {
                let item_dict = self.resolve(item).and_then(|item| item.as_dict().ok());
                !self.is_gone(item) && !item_dict.is_some_and(is_box)
            });
            if items.len() < total {
                page.remove(b"Thumb");
                page.set("Annots", items);
            }
            self.changed.insert(id, page.into());
        }
    }

    fn lose_xfa_pictures(&mut self) {
        if let Some(mut names) = self.dict_in(&self.catalog, b"Names").cloned() {
            names.remove(b"XFAImages");
            self.set_in_catalog("Names", Some(names));
        }
    }

    /// An empty script in the place of one that works with a field. A script
    /// that cannot be read can hold a value too.
    pub(super) fn script_without_form(&self, script: Object) -> Object {
        let text = match self.resolve(&script) {
            Some(Object::Stream(stream)) => {
                let bytes = self.unpacked(stream);
                bytes.and_then(|bytes| text_of(&Object::String(bytes, StringFormat::Literal)))
            }
            Some(other) => text_of(other),
            None => None,
        };
        let is_free = |text: String| !FORM_WORDS.iter().any(|word| text.contains(word));
        match text.is_some_and(is_free) {
            true => script,
            false => Object::string_literal(""),
        }
    }
}

fn is_box(dict: &Dictionary) -> bool {
    let kind = dict.get(b"Subtype").and_then(Object::as_name);
    kind.is_ok_and(|kind| kind == b"Widget")
}

fn references(list: &[Object]) -> Vec<ObjectId> {
    let list = list.iter();
    list.filter_map(|item| item.as_reference().ok()).collect()
}
