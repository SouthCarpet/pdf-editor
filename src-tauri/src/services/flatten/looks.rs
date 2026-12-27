//! Writes the looks of the text fields into the document. Two callers: "Save
//! to send", before mutool draws them, and the certificate signature, for a
//! form that asks its reader for new looks (plan 177 A5, controller calls 41
//! and 44).
use super::fields::{form, Field, FieldKind};
use super::items::{has_area, Item};
use super::prepare::{annotations, set_annotations, FieldValue};
use super::FlattenProblem;
use crate::error::AppResult;
use crate::services::field_look::{visible_text, FindFont, Look, LookWriter};
use lopdf::{Dictionary, Document, Object, ObjectId};
use std::collections::HashSet;

/// True for `/NeedAppearances true` (ISO 32000-1, table 218): a reader draws
/// the fields again when it opens the file. Adobe Reader counts that as an
/// edit and then shows no signature.
pub fn asks_for_looks(doc: &Document) -> bool {
    let flag = form(doc).and_then(|form| form.get(b"NeedAppearances").ok());
    let flag = flag.and_then(|flag| doc.dereference(flag).ok());
    flag.is_some_and(|(_, flag)| matches!(flag, Object::Boolean(true)))
}

/// One text field on a page.
pub(super) struct TextItem<'a> {
    field: &'a Field,
    /// The look in the file stays.
    keeps_look: bool,
}

impl<'a> TextItem<'a> {
    /// `None` for an item that shows no text.
    pub(super) fn of(item: &'a Item, writes_all: bool) -> Option<Self> {
        let field = item.field()?;
        let keeps_look = match field.kind {
            FieldKind::Text => item.has_look && !writes_all,
            FieldKind::Password => item.has_look,
            _ => return None,
        };
        Some(Self { field, keeps_look })
    }
}

/// What `write_looks` found out about the fields.
pub(super) struct Looks {
    /// Each value that a page shows.
    pub values: Vec<FieldValue>,
    /// The names of the fields whose box is too small for their text.
    pub cut_fields: Vec<String>,
}

/// Writes the look of each item for which `shown` gives a field with no look
/// to keep. mutool and the readers take the looks as they are after that.
pub(super) fn write_looks<'a>(
    doc: &mut Document,
    items: &'a [Item],
    shown: impl Fn(&'a Item) -> Option<TextItem<'a>>,
    find: FindFont,
) -> AppResult<Looks> {
    let resources = form(doc).and_then(|form| doc.get_dict_in_dict(form, b"DR").ok());
    let mut writer = LookWriter::new(find, resources.cloned().unwrap_or_default());
    let mut values = Vec::new();
    let mut cut_fields = Vec::new();
    for item in items {
        let Some(TextItem { field, keeps_look }) = shown(item) else {
            continue;
        };
        let look = if keeps_look {
            Look::default()
        } else {
            write_look(doc, &mut writer, item, field)?
        };
        if look.is_cut && !cut_fields.contains(&field.name) {
            cut_fields.push(field.name.clone());
        }
        // The text in a layer that nobody sees is in no page text.
        if field.kind == FieldKind::Text && item.layer.is_none() {
            let text = visible_text(&field.text.text);
            values.push((look, keeps_look, field.name.clone(), item.page, text));
        }
    }
    let names = writer.write_fonts(doc)?;
    let value = |(look, had_look, field, page, text): (Look, bool, String, u32, String)| {
        let text = names.as_read(look, &text);
        FieldValue {
            field,
            page,
            text,
            had_look,
        }
    };
    if let Some(form) = form_mut(doc) {
        form.remove(b"NeedAppearances");
    }
    Ok(Looks {
        values: values.into_iter().map(value).collect(),
        cut_fields,
    })
}

fn write_look(
    doc: &mut Document,
    writer: &mut LookWriter,
    item: &Item,
    field: &Field,
) -> AppResult<Look> {
    let written = writer.write(doc, item.id, &field.text)?;
    written.map_err(|lost| text_lost(item, field, lost.letters).into())
}

fn text_lost(item: &Item, field: &Field, letters: String) -> FlattenProblem {
    FlattenProblem::TextLost {
        field: field.name.clone(),
        page: item.page,
        letters,
    }
}

/// Writes the look of each text field and each choice field, and takes away
/// `/NeedAppearances`. The fields stay fields. A hidden field gets its look
/// too, because a script or a printer can show it.
pub fn write_form_looks(doc: &mut Document, find: FindFont) -> AppResult<()> {
    let items = widgets_with_a_box(doc);
    for item in &items {
        refuse_unknown_kind(item)?;
    }
    write_looks(doc, &items, |item| TextItem::of(item, true), find)?;
    Ok(())
}

/// A bar code that a reader must draw from the value. This app cannot draw
/// it, and with no flag nobody does.
fn refuse_unknown_kind(item: &Item) -> AppResult<()> {
    match item.field() {
        Some(field)
            if field.kind == FieldKind::Other && !item.has_look && !field.text.text.is_empty() =>
        {
            Err(text_lost(item, field, field.text.text.clone()).into())
        }
        _ => Ok(()),
    }
}

/// The form fields on the pages, each widget once. A field with no size shows
/// nothing in any reader.
fn widgets_with_a_box(doc: &mut Document) -> Vec<Item> {
    let mut seen = HashSet::new();
    let mut widgets = Vec::new();
    for (page, page_id) in doc.get_pages() {
        for id in own_objects(doc, page_id) {
            let has_box = |widget: &Dictionary| has_area(doc, widget.get(b"Rect").ok());
            if seen.insert(id) && doc.get_dictionary(id).is_ok_and(has_box) {
                let item = Item::read(doc, page, id, false);
                widgets.extend(item.filter(|item| item.field().is_some()));
            }
        }
    }
    widgets
}

/// The annotations of the page. One that stands in the list itself gets an
/// object of its own, so that a look can be written into it.
fn own_objects(doc: &mut Document, page: ObjectId) -> Vec<ObjectId> {
    let mut entries = annotations(doc, page);
    let mut has_new = false;
    for entry in &mut entries {
        if matches!(entry, Object::Dictionary(_)) {
            let annotation = std::mem::replace(entry, Object::Null);
            *entry = doc.add_object(annotation).into();
            has_new = true;
        }
    }
    let ids = entries.iter().filter_map(|entry| entry.as_reference().ok());
    let ids = ids.collect();
    if has_new {
        set_annotations(doc, page, entries);
    }
    ids
}

fn form_mut(doc: &mut Document) -> Option<&mut Dictionary> {
    let catalog = doc.trailer.get(b"Root").ok()?.as_reference().ok()?;
    let form = doc.get_dictionary(catalog).ok()?.get(b"AcroForm").ok()?;
    if let Ok(form) = form.as_reference() {
        return doc.get_object_mut(form).ok()?.as_dict_mut().ok();
    }
    let catalog = doc.get_object_mut(catalog).ok()?.as_dict_mut().ok()?;
    catalog.get_mut(b"AcroForm").ok()?.as_dict_mut().ok()
}
