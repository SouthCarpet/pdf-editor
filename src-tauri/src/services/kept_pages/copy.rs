//! The last step: everything that the trailer leads to, and nothing else.
use super::resources::{Made, Unreadable};
use super::Cut;
use crate::error::{AppError, AppResult, Reason};
use lopdf::{Dictionary, Document, Object, ObjectId, Stream};
use std::collections::{BTreeMap, HashSet};

impl Cut<'_> {
    /// An error when a page goes and a content that stays cannot be read: its
    /// list can hold a picture of the page that goes.
    pub(super) fn copy(mut self) -> AppResult<Document> {
        let source = self.whole.source;
        let mut trailer = source.trailer.clone();
        if let Ok(root) = trailer.get(b"Root").and_then(Object::as_reference) {
            self.changed.insert(root, self.catalog.clone().into());
        }
        let mut open = Vec::new();
        trailer = self.clean_dict(trailer, &mut open);
        // A program that finds `/Encrypt` here takes the file for a locked one.
        let nothing = Object::Reference(self.nothing);
        trailer = trailer
            .into_iter()
            .filter(|(_, value)| *value != nothing)
            .collect();
        let mut made = Made::new();
        let mut seen: HashSet<ObjectId> = HashSet::new();
        let mut objects = BTreeMap::new();
        while let Some(id) = open.pop() {
            if !seen.insert(id) {
                continue;
            }
            let Some(mut object) = self.object(id).cloned() else {
                continue;
            };
            if self.is_smaller {
                let own = self.use_own_lists(&mut object, &mut made);
                if matches!(own, Err(Unreadable)) && self.takes_pages {
                    return Err(self.unreadable(id));
                }
            }
            let object = self.rest_of(object);
            if let Some(object) = object.and_then(|object| self.clean(object, &mut open)) {
                objects.insert(id, object);
            }
        }
        let mut doc = Document::new();
        doc.version.clone_from(&source.version);
        doc.binary_mark.clone_from(&source.binary_mark);
        doc.reference_table.cross_reference_type = source.reference_table.cross_reference_type;
        doc.max_id = objects.keys().map(|(id, _)| *id).max().unwrap_or(0);
        doc.trailer = trailer;
        doc.objects = objects;
        Ok(doc)
    }

    /// The first kept page that shows the content of `object`.
    fn unreadable(&self, object: ObjectId) -> AppError {
        let pages = &self.whole.pages;
        let place = pages
            .iter()
            .position(|page| self.kept.contains(page) && self.leads_to(*page, object));
        match place {
            Some(place) => Reason::KeptPageUnreadable {
                page: place as u32 + 1,
            }
            .into(),
            None => AppError::PagesUnreadable,
        }
    }

    /// True when `object` is `page` or a part of it, and not of another page.
    fn leads_to(&self, page: ObjectId, object: ObjectId) -> bool {
        let others = self.whole.nodes.iter().chain(&self.whole.pages);
        let mut seen: HashSet<ObjectId> = others.copied().collect();
        let mut open = vec![page];
        while let Some(id) = open.pop() {
            if id == object {
                return true;
            }
            let Some(part) = self.object(id).cloned() else {
                continue;
            };
            let mut found = Vec::new();
            self.clean(part, &mut found);
            open.extend(found.into_iter().filter(|id| seen.insert(*id)));
        }
        false
    }

    /// `value` with no reference to something that goes, and the other
    /// references in `open`. `None` when `value` itself goes.
    fn clean(&self, value: Object, open: &mut Vec<ObjectId>) -> Option<Object> {
        match value {
            Object::Reference(id) => {
                let stays = !self.is_lost(&value) && !self.is_lost_jump(&value);
                stays.then(|| {
                    open.push(id);
                    value
                })
            }
            Object::Array(list) => {
                // A place in a list can have a meaning, so it stays.
                let list = list.into_iter();
                let list = list.map(|value| self.clean(value, open).unwrap_or(Object::Null));
                Some(Object::Array(list.collect()))
            }
            Object::Dictionary(dict) => {
                let dict = self.clean_dict(dict, open);
                Some(Object::Dictionary(dict))
            }
            Object::Stream(stream) => {
                let dict = self.clean_dict(stream.dict, open);
                Some(Object::Stream(Stream { dict, ..stream }))
            }
            other => Some(other),
        }
    }

    /// True for a reference to an object that is not in the source.
    fn is_nothing(&self, value: &Object) -> bool {
        let id = value.as_reference().ok();
        id.is_some_and(|id| !self.gone.contains(&id) && self.object(id).is_none())
    }

    fn clean_dict(&self, dict: Dictionary, open: &mut Vec<ObjectId>) -> Dictionary {
        let jumps = self.jump(&dict).is_some();
        let mut clean = Dictionary::new();
        for (key, value) in dict {
            let Some(value) = self.without_form_actions(&key, value) else {
                continue;
            };
            let value = match key.as_slice() {
                b"Dest" => self.goal(&value),
                b"D" if jumps => self.goal(&value),
                b"JS" if self.loses_form => Some(self.script_without_form(value)),
                _ if self.is_nothing(&value) => {
                    clean.set(key, self.nothing);
                    continue;
                }
                _ if self.is_lost_jump(&value) => None,
                _ => Some(value),
            };
            if let Some(value) = value.and_then(|value| self.clean(value, open)) {
                clean.set(key, value);
            }
        }
        clean
    }
}
