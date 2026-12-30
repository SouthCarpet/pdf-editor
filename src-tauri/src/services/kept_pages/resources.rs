//! What a content draws. Many programs give all pages one list with every
//! picture of the document, so a kept page would hold the pictures of the
//! pages that go. Each content gets a list with the names that it uses.
use super::unpack::Names;
use super::Cut;
use lopdf::{Dictionary, Object, ObjectId, Stream};
use std::collections::{HashMap, HashSet};

/// A content that nobody can read here, so nobody knows what it uses.
pub(super) struct Unreadable;

/// The lists that are made: the old list with the entries that stay.
pub(super) type Made = HashMap<(ObjectId, Vec<Vec<u8>>), ObjectId>;

impl Cut<'_> {
    /// Gives `object` (a page, a drawing or a drawn font) a list of its own
    /// when its list names more than it uses.
    pub(super) fn use_own_list(
        &mut self,
        object: &mut Object,
        made: &mut Made,
    ) -> Result<(), Unreadable> {
        let dict = match &*object {
            Object::Dictionary(dict) => dict,
            Object::Stream(stream) => &stream.dict,
            _ => return Ok(()),
        };
        let Some((old, list)) = dict.get(b"Resources").ok().and_then(|old| {
            let list = self.resolve(old)?.as_dict().ok()?;
            Some((old.clone(), list.clone()))
        }) else {
            return Ok(());
        };
        let Some(contents) = self.contents(object) else {
            return Ok(());
        };
        let names = self.names_in(contents, &list).ok_or(Unreadable)?;
        let (list, stays, is_smaller) = self.short_list(&list, &names);
        if !is_smaller {
            return Ok(());
        }
        let new = if let Ok(id) = old.as_reference() {
            let id = *made.entry((id, stays)).or_insert_with(|| {
                let new = self.new_id();
                self.changed.insert(new, list.into());
                new
            });
            Object::Reference(id)
        } else {
            list.into()
        };
        match object {
            Object::Dictionary(dict) => dict.set("Resources", new),
            Object::Stream(stream) => stream.dict.set("Resources", new),
            _ => {}
        }
        Ok(())
    }

    /// `list` with the entries that `names` holds, their names, and whether an
    /// entry went.
    fn short_list(&self, list: &Dictionary, names: &Names) -> (Dictionary, Vec<Vec<u8>>, bool) {
        let (mut short, mut stays, mut is_smaller) = (list.clone(), Vec::new(), false);
        for (kind, value) in list.iter() {
            let Some(Object::Dictionary(entries)) = self.resolve(value) else {
                continue;
            };
            // A reader takes `/DefaultRGB` and its like with no word about it.
            let is_used = |name: &[u8]| names.hold(name) || name.starts_with(b"Default");
            let mut left = Dictionary::new();
            for (name, entry) in entries.iter().filter(|(name, _)| is_used(name)) {
                left.set(name.clone(), entry.clone());
                stays.push([kind.as_slice(), b"/", name].concat());
            }
            if left.len() < entries.len() {
                is_smaller = true;
                short.set(kind.clone(), left);
            }
        }
        (short, stays, is_smaller)
    }

    /// The names that `contents` use. A part that has no list of its own takes
    /// its names from this one, so its words count too. `None` when a content
    /// cannot be read: then nobody knows what it uses.
    fn names_in(&self, contents: Vec<&Stream>, list: &Dictionary) -> Option<Names> {
        let mut names = Names::default();
        let mut seen = HashSet::new();
        let mut open = contents;
        while !open.is_empty() {
            for content in open {
                names.read(&self.unpacked(content)?);
            }
            let parts = self.parts_with_no_list(list, &names, &mut seen);
            let contents = parts.into_iter().filter_map(|part| self.contents(part));
            open = contents.flatten().collect();
        }
        Some(names)
    }

    /// The drawings, patterns and drawn fonts in `list` that `names` hold,
    /// that have no list of their own, and that `seen` does not hold yet.
    fn parts_with_no_list<'b>(
        &'b self,
        list: &'b Dictionary,
        names: &Names,
        seen: &mut HashSet<Vec<u8>>,
    ) -> Vec<&'b Object> {
        let mut parts = Vec::new();
        for kind in [b"XObject".as_slice(), b"Pattern", b"Font"] {
            let Some(entries) = self.dict_in(list, kind) else {
                continue;
            };
            for (name, entry) in entries.iter().filter(|(name, _)| names.hold(name)) {
                let part = self.resolve(entry).filter(|part| draws_with_no_list(part));
                parts.extend(part.filter(|_| seen.insert([kind, b"/", name].concat())));
            }
        }
        parts
    }

    /// The streams that draw `object`. `None` for an object of another kind.
    fn contents<'b>(&'b self, object: &'b Object) -> Option<Vec<&'b Stream>> {
        let dict = match object {
            Object::Stream(stream) => return Some(vec![stream]),
            Object::Dictionary(dict) => dict,
            _ => return None,
        };
        if let Some(glyphs) = self.dict_in(dict, b"CharProcs") {
            let glyphs = glyphs.iter().filter_map(|(_, glyph)| self.resolve(glyph));
            return Some(glyphs.filter_map(|glyph| glyph.as_stream().ok()).collect());
        }
        if !dict.has_type(b"Page") {
            return None;
        }
        let mut found = Vec::new();
        match self.value(dict, b"Contents") {
            Some(Object::Stream(stream)) => found.push(stream),
            Some(Object::Array(list)) => {
                let streams = list.iter().filter_map(|part| self.resolve(part));
                found.extend(streams.filter_map(|part| part.as_stream().ok()));
            }
            _ => {}
        }
        for item in self.items_on(dict) {
            found.extend(self.looks_with_no_list(item));
        }
        Some(found)
    }

    fn items_on<'b>(&'b self, page: &'b Dictionary) -> Vec<&'b Dictionary> {
        let items = self
            .value(page, b"Annots")
            .and_then(|list| list.as_array().ok());
        let items = items
            .into_iter()
            .flatten()
            .filter_map(|item| self.resolve(item));
        items.filter_map(|item| item.as_dict().ok()).collect()
    }

    /// The looks of an item that take their names from the page.
    fn looks_with_no_list<'b>(&'b self, item: &'b Dictionary) -> Vec<&'b Stream> {
        let Some(looks) = self.dict_in(item, b"AP") else {
            return Vec::new();
        };
        let mut found = Vec::new();
        for (_, look) in looks.iter() {
            match self.resolve(look) {
                Some(Object::Stream(stream)) => found.push(stream),
                Some(Object::Dictionary(states)) => {
                    let states = states.iter().filter_map(|(_, state)| self.resolve(state));
                    found.extend(states.filter_map(|state| state.as_stream().ok()));
                }
                _ => {}
            }
        }
        found.retain(|look| !look.dict.has(b"Resources"));
        found
    }
}

/// True for a drawing, a pattern or a drawn font with no list of its own.
fn draws_with_no_list(part: &Object) -> bool {
    match part {
        Object::Stream(stream) => {
            let kind = stream.dict.get(b"Subtype").and_then(Object::as_name);
            let is_picture = kind.is_ok_and(|kind| kind == b"Image");
            !stream.dict.has(b"Resources") && !is_picture
        }
        Object::Dictionary(dict) => dict.has(b"CharProcs") && !dict.has(b"Resources"),
        _ => false,
    }
}
