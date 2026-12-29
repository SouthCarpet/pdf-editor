//! The form: a field goes when each of its boxes was on a page that goes.
use super::{reference, Cut, DEPTH};
use lopdf::{Dictionary, Object, ObjectId};
use std::collections::HashSet;

impl Cut<'_> {
    pub(super) fn settle_fields(&mut self) {
        self.catalog.remove(b"NeedsRendering");
        let Some(mut form) = self.dict_in(&self.catalog, b"AcroForm").cloned() else {
            return;
        };
        let mut seen = HashSet::new();
        let mut fields = self.list_in(&form, b"Fields");
        fields.retain(|field| self.field_stays(field, 0, &mut seen));
        if !fields.iter().any(|field| self.is_signature(field, 0)) {
            form.remove(b"SigFlags");
        }
        form.set("Fields", fields);
        if form.has(b"CO") {
            let mut order = self.list_in(&form, b"CO");
            order.retain(|field| !self.is_gone(field));
            form.set("CO", order);
        }
        // The same form once more as XML, with the values of all pages. A
        // reader shows the fields of the pages when it is not there.
        form.remove(b"XFA");
        self.set_in_catalog("AcroForm", Some(form));
    }

    /// Takes the boxes on the pages that go out of `field`. `false` when none
    /// is left: then the field goes, and its value with it. A field with no
    /// box at all stays, because it is on no page.
    fn field_stays(&mut self, field: &Object, depth: usize, seen: &mut HashSet<ObjectId>) -> bool {
        let Ok(id) = field.as_reference() else {
            return true;
        };
        if self.gone.contains(&id) {
            self.lose_signature(id);
            return false;
        }
        let Some(mut dict) = self.dict_at(id).cloned() else {
            return false;
        };
        let mut kids = self.list_in(&dict, b"Kids");
        let total = kids.len();
        if total == 0 || depth > DEPTH || !seen.insert(id) {
            return true;
        }
        kids.retain(|kid| self.field_stays(kid, depth + 1, seen));
        if kids.is_empty() {
            self.gone.insert(id);
            self.lose_signature(id);
            return false;
        }
        if kids.len() < total {
            dict.set("Kids", kids);
            self.changed.insert(id, dict.into());
        }
        true
    }

    /// The catalog can name the signature of a field too (`/Perms`).
    fn lose_signature(&mut self, field: ObjectId) {
        let value = self.dict_at(field).and_then(|dict| reference(dict, b"V"));
        let signature = value.filter(|id| {
            let value = self.dict_at(*id);
            value.is_some_and(|value| value.has(b"ByteRange"))
        });
        self.gone.extend(signature);
    }

    fn is_signature(&self, field: &Object, depth: usize) -> bool {
        let dict = self.resolve(field).and_then(|field| field.as_dict().ok());
        let is_own = |dict: &Dictionary| {
            let kind = self.value(dict, b"FT").and_then(|kind| kind.as_name().ok());
            kind == Some(b"Sig")
        };
        let has_kid = |dict: &Dictionary| {
            let mut kids = self.list_in(dict, b"Kids").into_iter();
            depth < DEPTH && kids.any(|kid| self.is_signature(&kid, depth + 1))
        };
        dict.is_some_and(|dict| is_own(dict) || has_kid(dict))
    }
}
