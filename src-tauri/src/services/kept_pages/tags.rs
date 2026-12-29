//! The tag tree: the order of reading, with the text that a screen reader says
//! for a part (`/ActualText`, `/Alt`, `/E`). An element goes when nothing of
//! its content stays.
use super::names::set_or_remove;
use super::{reference, Cut, DEPTH};
use lopdf::{Dictionary, Object, ObjectId};
use std::collections::HashSet;

/// Texts that stand in for the content of an element.
const SPOKEN: [&[u8]; 3] = [b"ActualText", b"Alt", b"E"];
/// Levels of the tag tree. Deeper ones go.
const TAG_DEPTH: usize = DEPTH * 4;

/// What is left of a part of the tree.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Left {
    /// Content of a kept page. `cut` when a part of it went.
    Content {
        cut: bool,
    },
    /// It never had content, such as an empty cell of a table.
    Empty,
    Nothing,
}

impl Cut<'_> {
    pub(super) fn settle_tags(&mut self) {
        let Some(mut root) = self.dict_in(&self.catalog, b"StructTreeRoot").cloned() else {
            return;
        };
        let mut seen = HashSet::new();
        let mut kids = self.tag_kids(&root);
        kids.retain_mut(|kid| {
            let left = self.settle_tag(kid, None, 0, &mut seen);
            matches!(left, Left::Content { .. })
        });
        if kids.is_empty() {
            self.catalog.remove(b"StructTreeRoot");
            self.catalog.remove(b"MarkInfo");
            return;
        }
        root.set("K", kids);
        self.settle_tag_tables(&mut root);
        self.set_in_catalog("StructTreeRoot", Some(root));
    }

    fn tag_kids(&self, element: &Dictionary) -> Vec<Object> {
        let Ok(kids) = element.get(b"K") else {
            return Vec::new();
        };
        match self.resolve(kids) {
            Some(Object::Array(list)) => list.clone(),
            Some(_) => vec![kids.clone()],
            None => Vec::new(),
        }
    }

    /// `page` is the page of the element above.
    fn settle_tag(
        &mut self,
        tag: &mut Object,
        page: Option<ObjectId>,
        depth: usize,
        seen: &mut HashSet<ObjectId>,
    ) -> Left {
        let on = |stays: bool| match stays {
            true => Left::Content { cut: false },
            false => Left::Nothing,
        };
        let dict = match self.resolve(tag) {
            Some(Object::Integer(_)) => return on(!page.is_some_and(|id| self.gone.contains(&id))),
            Some(Object::Dictionary(dict)) => dict.clone(),
            _ => return Left::Nothing,
        };
        let page = reference(&dict, b"Pg").or(page);
        if dict.has_type(b"MCR") || dict.has_type(b"OBJR") {
            let is_on_gone = page.is_some_and(|id| self.gone.contains(&id));
            let names_gone = dict.get(b"Obj").is_ok_and(|object| self.is_lost(object));
            return on(!is_on_gone && !names_gone);
        }
        let id = tag.as_reference().ok();
        if depth > TAG_DEPTH || id.is_some_and(|id| !seen.insert(id)) {
            return Left::Nothing;
        }
        let (left, dict) = self.settle_element(dict, page, depth, seen);
        match (left, id) {
            (Left::Nothing, id) => self.gone.extend(id),
            (_, Some(id)) => drop(self.changed.insert(id, dict.into())),
            (_, None) => *tag = dict.into(),
        }
        left
    }

    fn settle_element(
        &mut self,
        mut dict: Dictionary,
        page: Option<ObjectId>,
        depth: usize,
        seen: &mut HashSet<ObjectId>,
    ) -> (Left, Dictionary) {
        let mut kids = self.tag_kids(&dict);
        if kids.is_empty() {
            let is_on_gone = page.is_some_and(|id| self.gone.contains(&id));
            // Nobody can say to which page a text with no content belongs.
            let speaks = SPOKEN.iter().any(|key| dict.has(key));
            let is_lost = is_on_gone || speaks;
            return (if is_lost { Left::Nothing } else { Left::Empty }, dict);
        }
        let mut found = Vec::with_capacity(kids.len());
        kids.retain_mut(|kid| {
            let left = self.settle_tag(kid, page, depth + 1, seen);
            found.push(left);
            left != Left::Nothing
        });
        let has_content = found
            .iter()
            .any(|left| matches!(left, Left::Content { .. }));
        let is_cut = found
            .iter()
            .any(|left| matches!(left, Left::Nothing | Left::Content { cut: true }));
        if !has_content {
            let left = if is_cut { Left::Nothing } else { Left::Empty };
            return (left, dict);
        }
        if is_cut {
            // The text speaks for the part that went as well.
            SPOKEN.iter().for_each(|key| drop(dict.remove(key)));
        }
        dict.set("K", kids);
        (Left::Content { cut: is_cut }, dict)
    }

    /// The tables from a page, or from a name, to an element.
    fn settle_tag_tables(&mut self, root: &mut Dictionary) {
        if let Some(old) = self.dict_in(root, b"ParentTree").cloned() {
            let numbers = self.numbers_of_gone();
            let mut pairs = self.pairs(&old, b"Nums");
            pairs.retain(|(number, elements)| {
                let is_of_gone = number
                    .as_i64()
                    .is_ok_and(|number| numbers.contains(&number));
                !is_of_gone && self.has_element(elements)
            });
            set_or_remove(root, b"ParentTree", Self::table("Nums", pairs));
        }
        if let Some(old) = self.dict_in(root, b"IDTree").cloned() {
            let mut pairs = self.pairs(&old, b"Names");
            pairs.retain(|(_, element)| !self.is_lost(element));
            set_or_remove(root, b"IDTree", Self::table("Names", pairs));
        }
    }

    fn has_element(&self, elements: &Object) -> bool {
        let is_lost = self.is_lost(elements);
        !is_lost
            && match self.resolve(elements) {
                Some(Object::Array(list)) => list
                    .iter()
                    .any(|element| self.resolve(element).is_some() && !self.is_lost(element)),
                Some(_) => true,
                None => false,
            }
    }

    /// The numbers under which the pages that go, and their items, stand in the
    /// table. A number that a kept page uses too stays.
    fn numbers_of_gone(&self) -> HashSet<i64> {
        let number = |id: &ObjectId| {
            let dict = self.dict_at(*id)?;
            let number = dict.get(b"StructParents");
            number
                .or_else(|_| dict.get(b"StructParent"))
                .ok()?
                .as_i64()
                .ok()
        };
        let kept: HashSet<i64> = self.kept.iter().filter_map(number).collect();
        let gone = self.gone.iter().filter_map(number);
        gone.filter(|number| !kept.contains(number)).collect()
    }
}
