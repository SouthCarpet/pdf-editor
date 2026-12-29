//! The bookmarks. One that led to a page that goes, goes too. When a bookmark
//! under it stays, it stays as a heading that leads nowhere.
use super::{reference, Cut, DEPTH};
use lopdf::{Dictionary, Object, ObjectId};
use std::collections::HashSet;

/// A bookmark that stays, and how many rows it takes with the ones under it.
struct Row {
    id: ObjectId,
    rows: i64,
}

impl Cut<'_> {
    pub(super) fn settle_outline(&mut self) {
        let Some(mut root) = self.dict_in(&self.catalog, b"Outlines").cloned() else {
            return;
        };
        let id = match reference(&self.catalog, b"Outlines") {
            Some(id) => id,
            None => self.new_id(),
        };
        let items = self.bookmarks(&root, id, 0, &mut HashSet::new());
        if items.is_empty() {
            self.catalog.remove(b"Outlines");
            return;
        }
        let is_open = count(&root) > 0;
        frame(&mut root, &items, is_open);
        self.changed.insert(id, root.into());
        self.catalog.set("Outlines", id);
    }

    /// The bookmarks under `parent` that stay, as a chain of their own.
    fn bookmarks(
        &mut self,
        parent: &Dictionary,
        parent_id: ObjectId,
        depth: usize,
        seen: &mut HashSet<ObjectId>,
    ) -> Vec<Row> {
        let mut items = Vec::new();
        let mut next = reference(parent, b"First").filter(|_| depth < DEPTH);
        while let Some(id) = next.filter(|id| seen.insert(*id)) {
            let Some(item) = self.dict_at(id).cloned() else {
                break;
            };
            next = reference(&item, b"Next");
            items.extend(self.bookmark(id, item, depth, seen));
        }
        for (place, row) in items.iter().enumerate() {
            let mut item = self.dict_at(row.id).cloned().unwrap_or_default();
            item.set("Parent", parent_id);
            let before = place.checked_sub(1).and_then(|place| items.get(place));
            link(&mut item, "Prev", before);
            link(&mut item, "Next", items.get(place + 1));
            self.changed.insert(row.id, item.into());
        }
        items
    }

    fn bookmark(
        &mut self,
        id: ObjectId,
        mut item: Dictionary,
        depth: usize,
        seen: &mut HashSet<ObjectId>,
    ) -> Option<Row> {
        let had_items = item.has(b"First");
        let under = self.bookmarks(&item, id, depth + 1, seen);
        let leads = self.leads_on(&item);
        if under.is_empty() && (leads == Some(false) || (leads.is_none() && had_items)) {
            return None;
        }
        if leads == Some(false) {
            item.remove(b"Dest");
            item.remove(b"A");
        }
        let is_open = count(&item) > 0;
        let rows = frame(&mut item, &under, is_open);
        self.changed.insert(id, item.into());
        Some(Row { id, rows: 1 + rows })
    }

    /// `None` for a bookmark that leads nowhere, `Some(false)` when its page
    /// goes.
    fn leads_on(&self, item: &Dictionary) -> Option<bool> {
        if let Ok(place) = item.get(b"Dest") {
            return Some(self.goal(place).is_some());
        }
        item.get(b"A").ok().map(|action| !self.is_lost_jump(action))
    }
}

fn count(item: &Dictionary) -> i64 {
    item.get(b"Count").and_then(Object::as_i64).unwrap_or(0)
}

fn link(item: &mut Dictionary, key: &str, to: Option<&Row>) {
    match to {
        Some(row) => item.set(key, row.id),
        None => drop(item.remove(key.as_bytes())),
    }
}

/// Writes the ends and the number of `under` into `item`, and gives the rows
/// that an open item shows. The number of a closed item is below 0.
fn frame(item: &mut Dictionary, under: &[Row], is_open: bool) -> i64 {
    link(item, "First", under.first());
    link(item, "Last", under.last());
    let rows: i64 = under.iter().map(|row| row.rows).sum();
    match (rows, is_open) {
        (0, _) => drop(item.remove(b"Count")),
        (rows, true) => item.set("Count", rows),
        (rows, false) => item.set("Count", -rows),
    }
    if is_open {
        rows
    } else {
        0
    }
}
