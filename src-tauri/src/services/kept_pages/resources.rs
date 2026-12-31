//! What a content draws. Many programs give all pages one list with every
//! picture of the document, so a kept page would hold the pictures of the
//! pages that go. Each content gets a list with the names that it uses.
use super::unpack::Names;
use super::Cut;
use lopdf::{Dictionary, Object, ObjectId, Stream};
use std::collections::HashMap;

/// A content that nobody can read here, so nobody knows what it uses.
pub(super) struct Unreadable;

/// The lists that are made: the old list with the entries that stay.
pub(super) type Made = HashMap<(ObjectId, Vec<Vec<u8>>), ObjectId>;

impl Cut<'_> {
    /// `use_own_list` for `object` and for each part that stands in it. A font
    /// with drawn letters can stand in a list with no number of its own.
    pub(super) fn use_own_lists(
        &mut self,
        object: &mut Object,
        made: &mut Made,
    ) -> Result<(), Unreadable> {
        self.use_own_list(object, made)?;
        let parts: Vec<&mut Object> = match object {
            Object::Array(list) => list.iter_mut().collect(),
            Object::Dictionary(dict) => dict.iter_mut().map(|(_, value)| value).collect(),
            Object::Stream(stream) => stream.dict.iter_mut().map(|(_, value)| value).collect(),
            _ => return Ok(()),
        };
        parts
            .into_iter()
            .try_for_each(|part| self.use_own_lists(part, made))
    }

    /// Gives `object` (a page, a drawing or a drawn font) a list of its own
    /// when its list names more than it uses.
    fn use_own_list(&mut self, object: &mut Object, made: &mut Made) -> Result<(), Unreadable> {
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
        if self.contents(object).is_none() {
            return Ok(());
        }
        let names = self.names_in(object).ok_or(Unreadable)?;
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
            let is_silent = |name: &[u8]| kind == b"ColorSpace" && name.starts_with(b"Default");
            let is_used = |name: &[u8]| names.hold(kind, name) || is_silent(name);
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

    /// The streams that draw `object`. `None` for an object of another kind.
    pub(super) fn contents<'b>(&'b self, object: &'b Object) -> Option<Vec<&'b Stream>> {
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
        Some(found)
    }
}
