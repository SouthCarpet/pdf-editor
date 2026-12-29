//! What a content draws. Many programs give all pages one list with every
//! picture of the document, so a kept page would hold the pictures of the
//! pages that go. Each content gets a list with the names that it uses.
use super::Cut;
use crate::services::whole_result::is_cut;
use lopdf::{Dictionary, Object, ObjectId, Stream};
use std::collections::{HashMap, HashSet};

/// A content that unpacks to more is not read, and its list stays whole.
const MOST_CONTENT: usize = 256 * 1024 * 1024;

/// The words that begin with "/" in a content, without that sign.
type Names = HashSet<Vec<u8>>;
/// The lists that are made: the old list with the entries that stay.
pub(super) type Made = HashMap<(ObjectId, Vec<Vec<u8>>), ObjectId>;

impl Cut<'_> {
    /// Gives `object` (a page, a drawing or a drawn font) a list of its own
    /// when its list names more than it uses.
    pub(super) fn use_own_list(&mut self, object: &mut Object, made: &mut Made) {
        let dict = match &*object {
            Object::Dictionary(dict) => dict,
            Object::Stream(stream) => &stream.dict,
            _ => return,
        };
        let Some((old, list)) = dict.get(b"Resources").ok().and_then(|old| {
            let list = self.resolve(old)?.as_dict().ok()?;
            Some((old.clone(), list.clone()))
        }) else {
            return;
        };
        let Some(names) = self.names_in(object, &list) else {
            return;
        };
        let (list, stays, is_smaller) = self.short_list(&list, &names);
        if !is_smaller {
            return;
        }
        let new = match old.as_reference() {
            Ok(id) => {
                let id = *made.entry((id, stays)).or_insert_with(|| {
                    let new = self.new_id();
                    self.changed.insert(new, list.into());
                    new
                });
                Object::Reference(id)
            }
            Err(_) => list.into(),
        };
        match object {
            Object::Dictionary(dict) => dict.set("Resources", new),
            Object::Stream(stream) => stream.dict.set("Resources", new),
            _ => {}
        }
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
            let is_used = |name: &[u8]| names.contains(name) || name.starts_with(b"Default");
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

    /// The names that `object` uses. A part that has no list of its own takes
    /// its names from this one, so its words count too. `None` when a content
    /// cannot be read to its end: then nobody knows what it uses.
    fn names_in(&self, object: &Object, list: &Dictionary) -> Option<Names> {
        let mut names = Names::new();
        for content in self.contents(object)? {
            read_names(content, &mut names)?;
        }
        let mut seen = HashSet::new();
        loop {
            let parts = self.parts_with_no_list(list, &names, &mut seen);
            if parts.is_empty() {
                return Some(names);
            }
            for part in parts {
                for content in self.contents(part)? {
                    read_names(content, &mut names)?;
                }
            }
        }
    }

    /// The drawings, patterns and drawn fonts in `list` that `names` holds,
    /// that have no list of their own, and that `seen` does not hold yet.
    fn parts_with_no_list(
        &self,
        list: &Dictionary,
        names: &Names,
        seen: &mut HashSet<Vec<u8>>,
    ) -> Vec<&Object> {
        let mut parts = Vec::new();
        for kind in [b"XObject".as_slice(), b"Pattern", b"Font"] {
            let Some(entries) = self.dict_in(list, kind) else {
                continue;
            };
            for (name, entry) in entries.iter().filter(|(name, _)| names.contains(*name)) {
                let part = self.resolve_whole(entry);
                let part = part.filter(|part| draws_with_no_list(part));
                parts.extend(part.filter(|_| seen.insert([kind, b"/", name].concat())));
            }
        }
        parts
    }

    /// `resolve` with the life of the cut, for an entry of a borrowed list.
    fn resolve_whole(&self, entry: &Object) -> Option<&Object> {
        let object = self.object(entry.as_reference().ok()?)?;
        match object {
            Object::Reference(id) => self.object(*id),
            other => Some(other),
        }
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

/// Adds each word of `content` that begins with "/". A word in a text or in the
/// data of a picture counts too: a name too many only keeps an entry.
fn read_names(content: &Stream, names: &mut Names) -> Option<()> {
    let bytes = unpacked(content)?;
    let ends = |byte: &u8| byte.is_ascii_whitespace() || b"\0()<>[]{}/%".contains(byte);
    let mut rest = bytes.as_slice();
    while let Some(start) = rest.iter().position(|byte| *byte == b'/') {
        rest = &rest[start + 1..];
        let end = rest.iter().position(ends).unwrap_or(rest.len());
        names.insert(plain_name(&rest[..end]));
        rest = &rest[end..];
    }
    Some(())
}

/// A name with its `#20` read as the byte that it stands for.
fn plain_name(written: &[u8]) -> Vec<u8> {
    let mut name = Vec::with_capacity(written.len());
    let mut rest = written;
    while let Some((byte, after)) = rest.split_first() {
        let hex = after.get(..2).filter(|_| *byte == b'#');
        let hex = hex.and_then(|hex| u8::from_str_radix(std::str::from_utf8(hex).ok()?, 16).ok());
        name.push(hex.unwrap_or(*byte));
        rest = &after[if hex.is_some() { 2 } else { 0 }..];
    }
    name
}

/// The content of `stream`, or `None` when it is packed in a way that lopdf
/// does not read, or stops before its end.
fn unpacked(stream: &Stream) -> Option<Vec<u8>> {
    if !stream.dict.has(b"Filter") {
        return Some(stream.content.clone());
    }
    let is_plain = match stream.dict.get(b"DecodeParms") {
        Ok(Object::Dictionary(_) | Object::Null) | Err(_) => true,
        Ok(_) => false,
    };
    stream
        .filters()
        .ok()
        .filter(|_| is_plain && !is_cut(stream))?;
    stream.decompressed_content_with_limit(MOST_CONTENT).ok()
}
