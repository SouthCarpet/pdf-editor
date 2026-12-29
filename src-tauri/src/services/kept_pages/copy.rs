//! The last step: everything that the trailer leads to, and nothing else.
use super::resources::Made;
use super::Cut;
use lopdf::{Dictionary, Document, Object, ObjectId, Stream};
use std::collections::{BTreeMap, HashSet};

impl Cut<'_> {
    pub(super) fn copy(mut self) -> Document {
        let source = self.whole.source;
        let mut trailer = source.trailer.clone();
        if let Ok(root) = trailer.get(b"Root").and_then(Object::as_reference) {
            self.changed.insert(root, self.catalog.clone().into());
        }
        let mut open = Vec::new();
        trailer = self.clean_dict(trailer, &mut open);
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
                self.use_own_list(&mut object, &mut made);
            }
            if let Some(object) = self.clean(object, &mut open) {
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
        doc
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

    fn clean_dict(&self, dict: Dictionary, open: &mut Vec<ObjectId>) -> Dictionary {
        let jumps = self.jump(&dict).is_some();
        let mut clean = Dictionary::new();
        for (key, value) in dict {
            let value = match key.as_slice() {
                b"Dest" => self.goal(&value),
                b"D" if jumps => self.goal(&value),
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
