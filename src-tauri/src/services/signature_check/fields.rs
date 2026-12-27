//! The signatures that the form uses: the value (`/V`) of each signature field
//! that a reader finds from `/AcroForm /Fields` (ISO 32000-1, 12.7.2, 12.7.3.1
//! and 12.7.4.5).
use lopdf::{Dictionary, Document, Object};
use std::collections::HashSet;

/// A field with what it gets from the fields over it.
struct Field<'a> {
    dictionary: &'a Dictionary,
    /// `/FT`
    kind: Option<&'a Object>,
    /// `/V`
    value: Option<&'a Object>,
}

/// The dictionaries of the signatures, by their place in `document`. The
/// place is the same through each reference to one object.
pub(super) fn signatures(document: &Document) -> HashSet<*const Dictionary> {
    let form = document
        .catalog()
        .and_then(|catalog| catalog.get_deref(b"AcroForm", document))
        .and_then(Object::as_dict);
    let mut found = HashSet::new();
    let mut seen = HashSet::new();
    let mut open = form.map_or_else(|_| Vec::new(), |form| list(form, b"Fields", document));
    let mut open: Vec<Field> = open
        .drain(..)
        .map(|top| Field::new(top, None, document))
        .collect();
    while let Some(field) = open.pop() {
        // A damaged tree can lead back to a field.
        if !seen.insert(std::ptr::from_ref(field.dictionary)) {
            continue;
        }
        found.extend(field.signature().map(std::ptr::from_ref));
        let kids = list(field.dictionary, b"Kids", document).into_iter();
        open.extend(kids.map(|kid| Field::new(kid, Some(&field), document)));
    }
    found
}

impl<'a> Field<'a> {
    fn new(dictionary: &'a Dictionary, over: Option<&Field<'a>>, document: &'a Document) -> Self {
        let own = |key: &[u8]| dictionary.get_deref(key, document).ok();
        Self {
            dictionary,
            kind: own(b"FT").or(over.and_then(|over| over.kind)),
            value: own(b"V").or(over.and_then(|over| over.value)),
        }
    }

    fn signature(&self) -> Option<&'a Dictionary> {
        let kind = self.kind.and_then(|kind| kind.as_name().ok());
        let value = self.value.filter(|_| kind == Some(b"Sig"));
        value.and_then(|value| value.as_dict().ok())
    }
}

/// The dictionaries in the array under `key`.
fn list<'a>(of: &'a Dictionary, key: &[u8], document: &'a Document) -> Vec<&'a Dictionary> {
    let entries = of.get_deref(key, document).and_then(Object::as_array);
    let entries = entries.map_or(&[][..], Vec::as_slice).iter();
    entries
        .filter_map(|entry| document.dereference(entry).ok()?.1.as_dict().ok())
        .collect()
}
