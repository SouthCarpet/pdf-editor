//! Articles: a text that runs over pages, as a ring of parts.
use super::{reference, Cut};
use lopdf::{Object, ObjectId};
use std::collections::HashSet;

impl Cut<'_> {
    /// The ring of an article closes over the parts that go. An article with no
    /// part left goes with its title.
    pub(super) fn settle_threads(&mut self) {
        if !self.catalog.has(b"Threads") {
            return;
        }
        let mut threads = self.list_in(&self.catalog, b"Threads");
        threads.retain(|thread| self.thread_stays(thread));
        match threads.is_empty() {
            true => drop(self.catalog.remove(b"Threads")),
            false => self.catalog.set("Threads", threads),
        }
    }

    fn thread_stays(&mut self, thread: &Object) -> bool {
        let Ok(id) = thread.as_reference() else {
            return false;
        };
        let Some(mut dict) = self.dict_at(id).cloned() else {
            return false;
        };
        let parts = self.parts_of_thread(reference(&dict, b"F"));
        let Some(first) = parts.first().copied() else {
            self.gone.insert(id);
            return false;
        };
        for (place, part) in parts.iter().enumerate() {
            let mut bead = self.dict_at(*part).cloned().unwrap_or_default();
            bead.set("N", parts[(place + 1) % parts.len()]);
            bead.set("V", parts[(place + parts.len() - 1) % parts.len()]);
            if *part == first {
                bead.set("T", id);
            }
            self.changed.insert(*part, bead.into());
        }
        dict.set("F", first);
        self.changed.insert(id, dict.into());
        true
    }

    /// The parts on kept pages, in their order. `lose_annotations` noted the
    /// other ones, because a part says on which page it is.
    fn parts_of_thread(&self, first: Option<ObjectId>) -> Vec<ObjectId> {
        let mut seen = HashSet::new();
        let mut parts = Vec::new();
        let mut next = first;
        while let Some(id) = next.filter(|id| seen.insert(*id)) {
            let part = self.dict_at(id);
            if part.is_some() && !self.gone.contains(&id) {
                parts.push(id);
            }
            next = part.and_then(|part| reference(part, b"N"));
        }
        parts
    }
}
