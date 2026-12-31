//! Which names a content takes from the list of its page.
//!
//! A page leads to other contents: drawings, looks of its items, patterns,
//! letters that are drawings, and the masks of its graphics states. Each one
//! can have a list of its own. MuPDF and Ghostscript were asked: a name that
//! this list does not have comes from a list around it, also when the list is
//! empty, null or not in the file. So nobody asks here "has it a list". Each
//! part gives the names that its own list does not have to the content that
//! leads to it.
use super::unpack::{Held, Names};
use super::Cut;
use lopdf::{Dictionary, Object, Stream};
use std::collections::{HashMap, HashSet};

/// The kinds of a list that can lead to a content.
const LEADS_TO_CONTENT: [&[u8]; 4] = [b"XObject", b"Pattern", b"Font", b"ExtGState"];

/// A content on the way from a page, and what it takes from outside.
struct Part<'b> {
    list: Option<&'b Dictionary>,
    /// The entries of `list`.
    held: Held<'b>,
    /// Both readers draw a form with the nearest list that has the name. For
    /// each other part Ghostscript asks the page first and MuPDF the nearest
    /// list, so its names count for every list around it.
    is_form: bool,
    /// The names for the nearest list that has them, and for every list.
    nearest: Names,
    every: Names,
    /// The parts that lead to this one.
    users: HashSet<usize>,
}

impl Part<'_> {
    fn is_used(&self, kind: &[u8], name: &[u8]) -> bool {
        self.nearest.hold(kind, name) || self.every.hold(kind, name)
    }
}

/// The parts that a content leads to, each one once.
struct Walk<'b> {
    cut: &'b Cut<'b>,
    parts: Vec<Part<'b>>,
    places: HashMap<(*const Object, bool), usize>,
    /// The parts that got new names.
    open: Vec<usize>,
}

impl Cut<'_> {
    /// The names that `object` and its parts take from the list of `object`.
    /// `None` when a content cannot be read: then nobody knows what it uses.
    pub(super) fn names_in(&self, object: &Object) -> Option<Names> {
        let mut walk = Walk {
            cut: self,
            parts: Vec::new(),
            places: HashMap::new(),
            open: Vec::new(),
        };
        let first = walk.place_of(object, true)?;
        for look in self.looks_on(object) {
            walk.lead(first, look, true)?;
        }
        while let Some(place) = walk.open.pop() {
            walk.follow(place)?;
        }
        let first = walk.parts.swap_remove(first);
        let mut names = first.nearest;
        names.add(first.every);
        Some(names)
    }

    /// The contents behind an entry of a list, each with "is it a form".
    fn behind<'b>(&'b self, kind: &[u8], entry: &'b Object) -> Vec<(&'b Object, bool)> {
        let entry = self.resolve(entry);
        let dict = entry.and_then(|entry| entry.as_dict().ok());
        match (kind, entry) {
            (b"XObject", Some(form @ Object::Stream(stream))) if !is_picture(stream) => {
                vec![(form, true)]
            }
            (b"Pattern", Some(tile @ Object::Stream(_))) => vec![(tile, false)],
            (b"Pattern", Some(Object::Dictionary(shading))) => {
                let state = self.dict_in(shading, b"ExtGState");
                state.map_or(Vec::new(), |state| self.behind_state(state))
            }
            (b"Font", Some(font)) if dict.is_some_and(is_drawn) => vec![(font, false)],
            (b"ExtGState", _) => dict.map_or(Vec::new(), |state| self.behind_state(state)),
            _ => Vec::new(),
        }
    }

    /// The mask of a graphics state, and its font with drawn letters.
    fn behind_state<'b>(&'b self, state: &'b Dictionary) -> Vec<(&'b Object, bool)> {
        let mask = self.dict_in(state, b"SMask");
        let mask = mask.and_then(|mask| self.value(mask, b"G"));
        let mask = mask.filter(|group| group.as_stream().is_ok());
        let font = self.value(state, b"Font");
        let font = font.and_then(|font| self.resolve(font.as_array().ok()?.first()?));
        let font = font.filter(|font| font.as_dict().is_ok_and(is_drawn));
        let parts = mask.into_iter().chain(font);
        parts.map(|part| (part, false)).collect()
    }

    /// The looks of the items on `page`. None for another object.
    fn looks_on<'b>(&'b self, page: &'b Object) -> Vec<&'b Object> {
        let page = page.as_dict().ok().filter(|dict| dict.has_type(b"Page"));
        let items = page.and_then(|page| self.value(page, b"Annots"));
        let items = items.and_then(|items| items.as_array().ok());
        let items = items.into_iter().flatten();
        let items = items.filter_map(|item| self.resolve(item)?.as_dict().ok());
        let looks = items.filter_map(|item| self.dict_in(item, b"AP"));
        let looks = looks.flat_map(|looks| looks.iter());
        let mut found = Vec::new();
        for look in looks.filter_map(|(_, look)| self.resolve(look)) {
            match look {
                Object::Dictionary(states) => {
                    found.extend(states.iter().filter_map(|(_, state)| self.resolve(state)));
                }
                look => found.push(look),
            }
        }
        found.retain(|look| look.as_stream().is_ok());
        found
    }

    /// The entries of `list`. One that stands for null is none.
    fn held_by<'b>(&'b self, list: &'b Dictionary) -> Held<'b> {
        let mut held = Held::new();
        for (kind, entries) in list.iter() {
            let entries = self
                .resolve(entries)
                .and_then(|entries| entries.as_dict().ok());
            for (name, entry) in entries.into_iter().flatten() {
                if self.resolve(entry).is_some() {
                    held.entry(name).or_default().push(kind);
                }
            }
        }
        held
    }
}

impl<'b> Walk<'b> {
    /// Where `object` stands in `parts`. It is read when it is new.
    fn place_of(&mut self, object: &'b Object, is_form: bool) -> Option<usize> {
        let key = (std::ptr::from_ref(object), is_form);
        if let Some(place) = self.places.get(&key) {
            return Some(*place);
        }
        let dict = match object {
            Object::Stream(stream) => Some(&stream.dict),
            other => other.as_dict().ok(),
        };
        let mut nearest = Names::default();
        for content in self.cut.contents(object).unwrap_or_default() {
            nearest.read(&self.cut.unpacked(content)?);
        }
        let list = dict.and_then(|dict| self.cut.dict_in(dict, b"Resources"));
        let place = self.parts.len();
        self.parts.push(Part {
            list,
            held: list.map_or(Held::new(), |list| self.cut.held_by(list)),
            is_form,
            nearest,
            every: Names::default(),
            users: HashSet::new(),
        });
        self.places.insert(key, place);
        self.open.push(place);
        Some(place)
    }

    /// `user` leads to `object`, so it gets the names that `object` takes from
    /// outside.
    fn lead(&mut self, user: usize, object: &'b Object, is_form: bool) -> Option<()> {
        let place = self.place_of(object, is_form)?;
        self.parts[place].users.insert(user);
        self.give(place, user);
        Some(())
    }

    /// Follows each name of the part at `place`, then tells its users.
    fn follow(&mut self, place: usize) -> Option<()> {
        let cut = self.cut;
        let list = self.parts[place].list;
        let kinds = LEADS_TO_CONTENT.iter();
        let kinds = kinds.filter_map(|kind| Some((*kind, cut.dict_in(list?, kind)?)));
        for (kind, entries) in kinds {
            for (name, entry) in entries.iter() {
                if self.parts[place].is_used(kind, name) {
                    for (object, is_form) in cut.behind(kind, entry) {
                        self.lead(place, object, is_form)?;
                    }
                }
            }
        }
        for user in self.parts[place].users.clone() {
            self.give(place, user);
        }
        Some(())
    }

    /// Adds the names that the part at `place` takes from outside to `user`.
    fn give(&mut self, place: usize, user: usize) {
        let part = &self.parts[place];
        let names = part.nearest.without(&part.held);
        let mut every = part.every.clone();
        let nearest = if part.is_form {
            names
        } else {
            every.add(names);
            Names::default()
        };
        let user_part = &mut self.parts[user];
        let is_new = user_part.nearest.add(nearest) | user_part.every.add(every);
        if is_new && !self.open.contains(&user) {
            self.open.push(user);
        }
    }
}

fn is_drawn(font: &Dictionary) -> bool {
    font.has(b"CharProcs")
}

fn is_picture(stream: &Stream) -> bool {
    let kind = stream.dict.get(b"Subtype").and_then(Object::as_name);
    kind.is_ok_and(|kind| kind == b"Image")
}
