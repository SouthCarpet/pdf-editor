//! The tables that find something by its name or its number, and what a
//! table still names after a page went.
use super::{Cut, DEPTH};
use lopdf::{Dictionary, Object, ObjectId};
use std::collections::HashSet;

/// Keys that lead away from a page to its document.
const WAY_BACK: [&[u8]; 8] = [
    b"Parent",
    b"P",
    b"Pg",
    b"Dest",
    b"B",
    b"IRT",
    b"Popup",
    b"StructParent",
];
/// Kinds that belong to the document and not to one page.
const OF_DOCUMENT: [&[u8]; 5] = [
    b"Page",
    b"Pages",
    b"Catalog",
    b"StructElem",
    b"StructTreeRoot",
];

/// An entry of a table: its name or number, and its value.
pub(super) type Pair = (Object, Object);

impl Cut<'_> {
    /// All entries of the name tree or number tree at `root`. `leaf` is the key
    /// of its lists, `Names` or `Nums`.
    pub(super) fn pairs(&self, root: &Dictionary, leaf: &[u8]) -> Vec<Pair> {
        let mut found = Vec::new();
        let mut seen = HashSet::new();
        let mut open = vec![(root.clone(), 0)];
        while let Some((node, depth)) = open.pop() {
            let list = self.list_in(&node, leaf);
            let pairs = list.chunks_exact(2);
            found.extend(pairs.map(|pair| (pair[0].clone(), pair[1].clone())));
            let kids = self.list_in(&node, b"Kids").into_iter().rev();
            let kids = kids.filter_map(|kid| kid.as_reference().ok());
            for kid in kids.filter(|_| depth < DEPTH) {
                let node = self.dict_at(kid).cloned().filter(|_| seen.insert(kid));
                open.extend(node.map(|node| (node, depth + 1)));
            }
        }
        found
    }

    /// A tree with one level. `None` for no entry.
    pub(super) fn table(leaf: &str, pairs: Vec<Pair>) -> Option<Dictionary> {
        let list = pairs.into_iter().flat_map(|(name, value)| [name, value]);
        let list: Vec<Object> = list.collect();
        let mut table = Dictionary::new();
        table.set(leaf, list.clone());
        (!list.is_empty()).then_some(table)
    }

    /// Takes out each named place on a page that goes, and notes its name.
    pub(super) fn settle_places(&mut self) {
        // PDF 1.1: a dictionary in the catalog.
        if let Some(old) = self.dict_in(&self.catalog, b"Dests").cloned() {
            let mut places = Dictionary::new();
            for (name, value) in old.iter() {
                match self.goal(value) {
                    Some(place) => places.set(name.clone(), place),
                    None => drop(self.lost_names.insert(name.clone())),
                }
            }
            self.set_in_catalog("Dests", Some(places));
        }
        let Some(mut names) = self.dict_in(&self.catalog, b"Names").cloned() else {
            return;
        };
        let Some(old) = self.dict_in(&names, b"Dests").cloned() else {
            return;
        };
        let mut places = Vec::new();
        for (name, value) in self.pairs(&old, b"Names") {
            match self.goal(&value) {
                Some(place) => places.push((name, place)),
                None => self.lost_names.extend(name.as_str().map(<[u8]>::to_vec)),
            }
        }
        set_or_remove(&mut names, b"Dests", Self::table("Names", places));
        self.set_in_catalog("Names", Some(names));
    }

    /// The other name tables: attachments, sounds, looks. An entry goes when it
    /// is the very thing that a page that goes held and no kept page holds,
    /// such as the file of an attachment comment.
    pub(super) fn settle_names(&mut self) {
        let Some(mut names) = self.dict_in(&self.catalog, b"Names").cloned() else {
            return;
        };
        let kinds: Vec<Vec<u8>> = names.iter().map(|(kind, _)| kind.clone()).collect();
        let mut kinds: Vec<_> = kinds.into_iter().filter(|kind| kind != b"Dests").collect();
        kinds.retain(|kind| self.dict_in(&names, kind).is_some());
        if kinds.is_empty() {
            return;
        }
        let of_gone = self.reach(self.gone.iter().copied());
        let of_kept = self.reach(self.kept.iter().copied());
        for kind in kinds {
            let old = self.dict_in(&names, &kind).cloned().unwrap_or_default();
            let mut pairs = self.pairs(&old, b"Names");
            let total = pairs.len();
            pairs.retain(|(_, value)| {
                let mut parts = self.parts(value).into_iter();
                !parts.any(|id| of_gone.contains(&id) && !of_kept.contains(&id))
            });
            if pairs.len() < total {
                set_or_remove(&mut names, &kind, Self::table("Names", pairs));
            }
        }
        self.set_in_catalog("Names", Some(names));
    }

    /// The object of `value`, and the content of the file that it describes.
    fn parts(&self, value: &Object) -> Vec<ObjectId> {
        let own = value.as_reference().ok();
        let file = self.resolve(value).and_then(|file| file.as_dict().ok());
        let contents = file.and_then(|file| self.dict_in(file, b"EF"));
        let contents = contents.into_iter().flat_map(|contents| contents.iter());
        let contents = contents.filter_map(|(_, content)| content.as_reference().ok());
        own.into_iter().chain(contents).collect()
    }

    /// Everything that `pages` and their items use.
    fn reach(&self, pages: impl Iterator<Item = ObjectId>) -> HashSet<ObjectId> {
        let mut found: HashSet<ObjectId> = pages.collect();
        let mut open: Vec<ObjectId> = found.iter().copied().collect();
        while let Some(id) = open.pop() {
            let mut next = Vec::new();
            if let Some(object) = self.object(id) {
                references(object, &mut next);
            }
            for id in next {
                if !self.is_of_document(id) && found.insert(id) {
                    open.push(id);
                }
            }
        }
        found
    }

    fn is_of_document(&self, id: ObjectId) -> bool {
        let kind = self.dict_at(id).and_then(|dict| dict.get_type().ok());
        kind.is_some_and(|kind| OF_DOCUMENT.contains(&kind))
    }
}

pub(super) fn set_or_remove(dict: &mut Dictionary, key: &[u8], new: Option<Dictionary>) {
    match new {
        Some(new) => dict.set(key, new),
        None => drop(dict.remove(key)),
    }
}

/// The references in `object`, without the ways back to the document.
fn references(object: &Object, found: &mut Vec<ObjectId>) {
    match object {
        Object::Reference(id) => found.push(*id),
        Object::Array(list) => list.iter().for_each(|value| references(value, found)),
        Object::Dictionary(dict) => of_dict(dict, found),
        Object::Stream(stream) => of_dict(&stream.dict, found),
        _ => {}
    }
}

fn of_dict(dict: &Dictionary, found: &mut Vec<ObjectId>) {
    let forward = dict
        .iter()
        .filter(|(key, _)| !WAY_BACK.contains(&key.as_slice()));
    forward.for_each(|(_, value)| references(value, found));
}
