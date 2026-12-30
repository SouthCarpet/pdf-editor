//! The new page tree: one level, with each page complete in itself.
use super::{reference, Cut, DEPTH};
use lopdf::{dictionary, Dictionary, Object, ObjectId};
use std::collections::{HashMap, HashSet};

/// What a page can take from a node above it.
const INHERITED: [&[u8]; 4] = [b"Resources", b"MediaBox", b"CropBox", b"Rotate"];

impl Cut<'_> {
    /// Makes the tree with the pages at `places` (from 0) and notes each other
    /// page and each old node as gone. The old nodes name every page, so a kept
    /// page must not lead to one.
    pub(super) fn build_tree(&mut self, places: &[usize]) {
        let whole = self.whole;
        let Some(root) = reference(&self.catalog, b"Pages") else {
            return;
        };
        let used: HashSet<ObjectId> = places.iter().map(|place| whole.pages[*place]).collect();
        self.takes_pages = whole.pages.iter().any(|page| !used.contains(page));
        let nodes = whole.nodes.iter().chain(&whole.pages).copied();
        self.gone = nodes
            .filter(|id| *id != root && !used.contains(id))
            .collect();
        let is_page = |id: &ObjectId| {
            let page = self.dict_at(*id);
            page.is_some_and(|page| !page.has_type(b"Pages"))
        };
        self.is_smaller = self.gone.iter().any(is_page) || !whole.stray_boxes.is_empty();

        let mut taken = HashSet::new();
        let mut shared = HashMap::new();
        for place in places {
            let id = whole.pages[*place];
            let page = self.whole_page(id, root, &mut shared);
            // A page that is there twice is two objects, so each one can have
            // its own turn. Its content stays one.
            let id = if taken.insert(id) { id } else { self.new_id() };
            self.changed.insert(id, page.into());
            self.kept.push(id);
        }
        let kids: Vec<Object> = self.kept.iter().map(|id| Object::Reference(*id)).collect();
        let count = kids.len() as i64;
        let tree = dictionary! { "Type" => "Pages", "Kids" => kids, "Count" => count };
        self.changed.insert(root, tree.into());
    }

    /// The page with what it took from the nodes above it.
    fn whole_page(
        &mut self,
        id: ObjectId,
        root: ObjectId,
        shared: &mut HashMap<ObjectId, Object>,
    ) -> Dictionary {
        let source = self.whole.source;
        let mut page = source.get_dictionary(id).cloned().unwrap_or_default();
        for key in INHERITED {
            if page.has(key) {
                continue;
            }
            if let Some((node, value)) = self.inherited(&page, key) {
                let value = match value {
                    // One copy for all pages.
                    Object::Dictionary(_) => {
                        let copy = shared.get(&node).cloned();
                        copy.unwrap_or_else(|| self.add(value))
                    }
                    other => other,
                };
                if key == b"Resources" {
                    shared.insert(node, value.clone());
                }
                page.set(key, value);
            }
        }
        page.set("Type", "Page");
        page.set("Parent", root);
        if self.is_smaller {
            // Data of the program that made the page. Illustrator keeps the
            // drawings of all pages there.
            page.remove(b"PieceInfo");
        }
        page
    }

    /// The value of `key` in the nearest node above `page`, with that node.
    fn inherited(&self, page: &Dictionary, key: &[u8]) -> Option<(ObjectId, Object)> {
        let source = self.whole.source;
        let mut above = reference(page, b"Parent")?;
        for _ in 0..DEPTH * 4 {
            let node = source.get_dictionary(above).ok()?;
            if let Ok(value) = node.get(key) {
                return Some((above, value.clone()));
            }
            above = reference(node, b"Parent")?;
        }
        None
    }

    /// The annotations of a page that goes, unless a kept page shows them too.
    /// Their pop-up windows go with them.
    pub(super) fn lose_annotations(&mut self) {
        let of_kept = self.kept.iter().flat_map(|page| self.annotations(*page));
        let shown: HashSet<ObjectId> = of_kept.collect();
        let listed = self.gone.iter().flat_map(|page| self.annotations(*page));
        let on_page = self.whole.on_page.iter();
        let placed = on_page.filter(|(_, page)| self.gone.contains(page));
        let lost = listed.chain(placed.map(|(id, _)| *id));
        let lost = lost.chain(self.whole.stray_boxes.iter().copied());
        let lost: Vec<ObjectId> = lost.filter(|id| !shown.contains(id)).collect();
        let popup = |id: &ObjectId| reference(self.dict_at(*id)?, b"Popup");
        let popups: Vec<ObjectId> = lost.iter().filter_map(popup).collect();
        self.gone.extend(lost);
        self.gone
            .extend(popups.into_iter().filter(|id| !shown.contains(id)));
    }

    /// The annotations of a page that are objects of their own.
    pub(super) fn annotations(&self, page: ObjectId) -> Vec<ObjectId> {
        let page = self.dict_at(page).cloned().unwrap_or_default();
        let list = self.list_in(&page, b"Annots").into_iter();
        list.filter_map(|item| item.as_reference().ok()).collect()
    }
}
