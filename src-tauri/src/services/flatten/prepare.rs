//! The step before mutool: takes out what must not go into the page and
//! gives mutool a file that it draws right.
use super::fields::{Field, FieldKind};
use super::items::{number, Fate, Item, Kind};
use super::looks::{asks_for_looks, write_looks, write_marks, LostLetters, TextItem};
use super::{is_protected, FlattenProblem, Wishes};
use crate::error::{AppError, AppResult};
use crate::services::field_look::FindFont;
use crate::services::pdf_guard::load_guarded;
use crate::services::signature_check::signature_state;
use crate::util::atomic_write::save_pdf;
use lopdf::{Dictionary, Document, Object, ObjectId};
use std::collections::HashSet;
use std::path::Path;

/// What the later steps need to know of the file before.
#[derive(Debug)]
pub struct Prepared {
    pub(super) items: Vec<Item>,
    /// Entries of `/Annots` that are no annotation.
    pub(super) damaged: u32,
    pub(super) cut_fields: Vec<String>,
    pub(super) totals: Totals,
    /// The objects of the items and of the form. The copy has none of them.
    pub(super) old: HashSet<ObjectId>,
    pub values: Vec<FieldValue>,
    /// The copy has the form of the document.
    pub(super) keeps_form: bool,
}

/// A value that must be in the text of the copy.
#[derive(Debug, Clone, PartialEq)]
pub struct FieldValue {
    pub field: String,
    pub page: u32,
    pub text: String,
    /// The file had the look of this field, and the look can show another
    /// text than the value (`1 234,50 €` for `1234.5`).
    pub had_look: bool,
}

/// What must be the same before and after.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Totals {
    pub pages: u32,
    pub links: u32,
    /// The places of form fields on the pages.
    pub fields: u32,
    pub layers: u32,
    pub hidden_layers: u32,
}

/// Refuses a file that the app may not flatten as the user asks: one with a
/// protection, or one with a signature that nobody agreed to lose.
pub fn check_source(source: &Path, wishes: Wishes) -> AppResult<()> {
    if is_protected(source)? {
        return Err(FlattenProblem::Protected.into());
    }
    if !wishes.signature_may_go && signature_state(source)?.is_some() {
        return Err(FlattenProblem::Signed.into());
    }
    Ok(())
}

/// Writes `output`, the file for mutool, from `input`.
pub fn prepare(input: &Path, output: &Path, wishes: Wishes, find: FindFont) -> AppResult<Prepared> {
    let mut doc = load_guarded(input).map_err(AppError::pdf_load)?;
    let mut prepared = read_items(&mut doc, wishes);
    if !wishes.fields_stay {
        draw_fields(&mut doc, &mut prepared, find)?;
    }
    forget_in_structure(&mut doc, &prepared.old);
    save_pdf(&mut doc, output)?;
    Ok(prepared)
}

/// Gives each field that goes into the page its look.
fn draw_fields(doc: &mut Document, prepared: &mut Prepared, find: FindFont) -> AppResult<()> {
    let writes_all = asks_for_looks(doc);
    let to_draw = |item: &&mut Item| item.fate == Fate::IntoPage;
    write_marks(doc, prepared.items.iter_mut().filter(to_draw))?;
    let shown = |item| shown_field(item, writes_all);
    let looks = write_looks(doc, &prepared.items, shown, LostLetters::Stop, find)?;
    prepared.cut_fields = looks.cut_fields;
    prepared.values = looks.values;
    set_button_states(doc, &prepared.items);
    Ok(())
}

/// Lists the items and leaves on each page only those that go into it, and
/// those that stay.
fn read_items(doc: &mut Document, wishes: Wishes) -> Prepared {
    let mut pages = PageItems::new(doc, wishes.fields_stay);
    let mut items = Vec::new();
    for (page, page_id) in doc.get_pages() {
        let of_page: Vec<Item> = pages
            .take(doc, page_id)
            .into_iter()
            .filter_map(|id| Item::read(doc, page, id, wishes))
            .collect();
        let stay = of_page
            .iter()
            .filter(|item| matches!(item.fate, Fate::IntoPage | Fate::Stays))
            .map(|item| Object::Reference(item.id))
            .collect();
        set_annotations(doc, page_id, stay);
        items.extend(of_page);
    }
    let keeps_form = wishes.fields_stay && super::fields::form(doc).is_some();
    let old = old_objects(doc, &items, wishes);
    let count = |test: &dyn Fn(&Item) -> bool| items.iter().filter(|i| test(i)).count() as u32;
    let (links, fields) = (
        count(&|item| item.kind == Kind::Link),
        count(&Item::stays_a_field),
    );
    for item in items.iter().filter(|item| item.is_gone()) {
        doc.objects.remove(&item.id);
    }
    Prepared {
        damaged: pages.damaged,
        cut_fields: Vec::new(),
        totals: Totals {
            links,
            fields,
            ..Totals::of(doc)
        },
        old,
        keeps_form,
        values: Vec::new(),
        items,
    }
}

impl Item {
    /// mutool must not see it.
    fn is_gone(&self) -> bool {
        !matches!(self.fate, Fate::IntoPage | Fate::Stays)
    }
}

/// Gives each annotation an object of its own, with a number that is free as
/// a name: mutool calls its picture `/Annot<number>`, and a second picture
/// with the same name on a page replaces the first one.
struct PageItems {
    names: HashSet<u32>,
    seen: HashSet<ObjectId>,
    damaged: u32,
    fields_stay: bool,
}

impl PageItems {
    fn new(doc: &Document, fields_stay: bool) -> Self {
        Self {
            fields_stay,
            names: names_in_use(doc),
            seen: HashSet::new(),
            damaged: 0,
        }
    }

    fn take(&mut self, doc: &mut Document, page: ObjectId) -> Vec<ObjectId> {
        let entries = annotations(doc, page);
        entries
            .into_iter()
            .filter_map(|entry| self.own_object(doc, entry))
            .collect()
    }

    fn own_object(&mut self, doc: &mut Document, entry: Object) -> Option<ObjectId> {
        let id = entry.as_reference().ok();
        let annotation = doc.dereference(&entry).ok().map(|(_, value)| value.clone());
        let Some(Object::Dictionary(annotation)) = annotation else {
            self.damaged += u32::from(!matches!(annotation, Some(Object::Null)));
            return None;
        };
        // The form names a field by its number, and mutool does not draw it.
        let is_field = matches!(annotation.get(b"Subtype"), Ok(Object::Name(k)) if k == b"Widget");
        let keeps_number = self.fields_stay && is_field;
        let has_free_name = |id: &ObjectId| keeps_number || !self.names.contains(&id.0);
        if let Some(id) = id.filter(has_free_name).filter(|id| self.seen.insert(*id)) {
            return Some(id);
        }
        loop {
            let id = doc.new_object_id();
            if !self.names.contains(&id.0) {
                doc.set_object(id, annotation);
                self.seen.insert(id);
                return Some(id);
            }
        }
    }
}

/// The numbers in the names `/Annot<number>` that a page uses already, for
/// example in a copy that this app made before.
fn names_in_use(doc: &Document) -> HashSet<u32> {
    let mut names = HashSet::new();
    for page in doc.get_pages().into_values() {
        let Ok(resources) = crate::services::annotations::page_resources_copy(doc, page) else {
            continue;
        };
        let Ok(pictures) = doc.get_dict_in_dict(&resources, b"XObject") else {
            continue;
        };
        names.extend(pictures.iter().filter_map(|(name, _)| {
            let number = name.strip_prefix(b"Annot")?;
            std::str::from_utf8(number).ok()?.parse::<u32>().ok()
        }));
    }
    names
}

/// The entries of `/Annots`. Something else than an array is damaged, and no
/// reader shows it.
pub(super) fn annotations(doc: &Document, page: ObjectId) -> Vec<Object> {
    let read = || {
        let entries = doc.get_dictionary(page).ok()?.get(b"Annots").ok()?;
        doc.dereference(entries).ok()?.1.as_array().ok().cloned()
    };
    read().unwrap_or_default()
}

pub(super) fn set_annotations(doc: &mut Document, page: ObjectId, annotations: Vec<Object>) {
    let Ok(page) = doc.get_object_mut(page).and_then(Object::as_dict_mut) else {
        return;
    };
    if annotations.is_empty() {
        page.remove(b"Annots");
    } else {
        page.set("Annots", annotations);
    }
}

/// The items that the copy has not, and every field of a form that goes.
fn old_objects(doc: &Document, items: &[Item], wishes: Wishes) -> HashSet<ObjectId> {
    let mut old: HashSet<ObjectId> = items
        .iter()
        .filter(|item| item.fate != Fate::Stays)
        .map(|item| item.id)
        .collect();
    if wishes.fields_stay {
        return old;
    }
    let children = |of: &Dictionary, key: &[u8]| -> Vec<ObjectId> {
        let list = of.get(key).and_then(|list| doc.dereference(list));
        let list = list.ok().and_then(|(_, list)| list.as_array().ok());
        let list = list.into_iter().flatten();
        list.filter_map(|child| child.as_reference().ok()).collect()
    };
    let mut open = super::fields::form(doc).map_or_else(Vec::new, |form| children(form, b"Fields"));
    open.extend(items.iter().filter_map(|item| Some(item.field()?.id)));
    let mut seen = HashSet::new();
    while let Some(field) = open.pop() {
        if let (true, Ok(dictionary)) = (seen.insert(field), doc.get_dictionary(field)) {
            open.extend(children(dictionary, b"Kids"));
            old.insert(field);
        }
    }
    old
}

/// The field of a text item that goes into the page, and if its look in the
/// file stays. `/NeedAppearances` says that the looks in the file are old, so
/// then all of them are written.
fn shown_field(item: &Item, writes_all: bool) -> Option<TextItem<'_>> {
    TextItem::of(item, writes_all).filter(|_| item.fate == Fate::IntoPage)
}

/// A button with no `/AS`: readers show the look of its value or of "Off",
/// mutool shows nothing. True when a button got its state.
pub(super) fn set_button_states(doc: &mut Document, items: &[Item]) -> bool {
    let mut has_new = false;
    for item in items {
        let is_button = item
            .field()
            .is_some_and(|field| field.kind == FieldKind::Button);
        let has_state = |widget: &Dictionary| widget.has(b"AS");
        if !is_button || doc.get_dictionary(item.id).is_ok_and(has_state) {
            continue;
        }
        let state = Field::button_state(doc, item.id);
        if let Ok(widget) = doc.get_object_mut(item.id).and_then(Object::as_dict_mut) {
            has_new |= state != b"Off";
            widget.set("AS", Object::Name(state));
        }
    }
    has_new
}

/// A tagged file names its items in the structure tree (`/OBJR`). Without
/// this step the items would stay in the copy, with their texts and values.
fn forget_in_structure(doc: &mut Document, old: &HashSet<ObjectId>) {
    let names_old = |object: &Object| {
        let Ok(dictionary) = object.as_dict() else {
            return false;
        };
        let target = dictionary.get(b"Obj").and_then(Object::as_reference);
        dictionary.has_type(b"OBJR") && target.is_ok_and(|target| old.contains(&target))
    };
    let own_objects: HashSet<ObjectId> = doc
        .objects
        .iter()
        .filter(|(_, object)| names_old(object))
        .map(|(id, _)| *id)
        .collect();
    let is_old = |object: &Object| match object {
        Object::Reference(id) => own_objects.contains(id),
        other => names_old(other),
    };
    for object in doc.objects.values_mut() {
        remove_where(object, &is_old);
    }
    for id in own_objects {
        doc.objects.remove(&id);
    }
}

/// Removes each value for which `is_old` says true, on every level.
fn remove_where(object: &mut Object, is_old: &dyn Fn(&Object) -> bool) {
    match object {
        Object::Array(values) => {
            values.retain(|value| !is_old(value));
            values
                .iter_mut()
                .for_each(|value| remove_where(value, is_old));
        }
        Object::Dictionary(dictionary) => {
            let keys = dictionary.iter().filter(|(_, value)| is_old(value));
            let keys: Vec<Vec<u8>> = keys.map(|(key, _)| key.clone()).collect();
            for key in keys {
                dictionary.remove(&key);
            }
            dictionary
                .iter_mut()
                .for_each(|(_, value)| remove_where(value, is_old));
        }
        _ => {}
    }
}

impl Totals {
    /// Counted in `doc` as it is.
    pub fn of(doc: &Document) -> Self {
        let pages = doc.get_pages();
        let entries = pages.values().flat_map(|page| annotations(doc, *page));
        let entries: Vec<Object> = entries.collect();
        let count = |kind: &[u8]| {
            let is_kind = |entry: &&Object| {
                let annotation = doc.dereference(entry).and_then(|(_, a)| a.as_dict());
                let subtype = annotation.and_then(|a| a.get(b"Subtype")?.as_name());
                subtype.is_ok_and(|subtype| subtype == kind)
            };
            entries.iter().filter(is_kind).count() as u32
        };
        let layers = Layers::of(doc);
        Self {
            links: count(b"Link"),
            fields: count(b"Widget"),
            pages: pages.len() as u32,
            layers: layers.all.len() as u32,
            hidden_layers: layers.hidden() as u32,
        }
    }
}

/// `/OCProperties`: the layers and what a reader shows at the start.
#[derive(Default)]
struct Layers {
    all: Vec<ObjectId>,
    on: Vec<ObjectId>,
    off: Vec<ObjectId>,
    starts_off: bool,
}

impl Layers {
    fn of(doc: &Document) -> Self {
        let Ok(properties) = doc
            .catalog()
            .and_then(|catalog| doc.get_dict_in_dict(catalog, b"OCProperties"))
        else {
            return Self::default();
        };
        let list = |from: &Dictionary, key: &[u8]| -> Vec<ObjectId> {
            let list = from.get(key).and_then(|list| doc.dereference(list));
            let list = list.and_then(|(_, list)| list.as_array());
            let list = list.map_or(&[][..], Vec::as_slice).iter();
            list.filter_map(|layer| layer.as_reference().ok()).collect()
        };
        let start = doc.get_dict_in_dict(properties, b"D").ok();
        let start = start.cloned().unwrap_or_default();
        let base = start.get(b"BaseState").and_then(Object::as_name);
        Self {
            all: list(properties, b"OCGs"),
            on: list(&start, b"ON"),
            off: list(&start, b"OFF"),
            starts_off: base.is_ok_and(|base| base == b"OFF"),
        }
    }

    fn hidden(&self) -> usize {
        let is_hidden = |layer: &&ObjectId| {
            self.off.contains(layer) || (self.starts_off && !self.on.contains(layer))
        };
        self.all.iter().filter(is_hidden).count()
    }
}

/// The turn of a page, which a page can get from the pages over it.
pub(crate) fn page_turn(doc: &Document, page: ObjectId) -> i64 {
    let mut next = Some(page);
    for _ in 0..32 {
        let Some(dictionary) = next.and_then(|id| doc.get_dictionary(id).ok()) else {
            break;
        };
        if dictionary.has(b"Rotate") {
            return number(doc, dictionary, b"Rotate").rem_euclid(360);
        }
        next = dictionary
            .get(b"Parent")
            .and_then(Object::as_reference)
            .ok();
    }
    0
}
