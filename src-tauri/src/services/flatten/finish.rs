//! The step after mutool: puts back what mutool leaves out, and removes the
//! form and the old objects.
use super::blend::mode_around;
use super::draw::{drawn_items, inverse, item_name, moved_box, then, turn, Matrix};
use super::items::{Fate, Item};
use super::prepare::{page_turn, Prepared};
use crate::error::{AppError, AppResult};
use crate::services::annotations::page_resources_copy;
use crate::services::field_look::numbers;
use crate::services::pdf_guard::load_guarded;
use crate::util::atomic_write::save_pdf;
use anyhow::Result;
use lopdf::{dictionary, Dictionary, Document, Object, ObjectId, Stream};
use std::path::Path;

pub fn finish(baked: &Path, finished: &Path, prepared: &Prepared) -> AppResult<()> {
    let mut doc = load_guarded(baked).map_err(AppError::pdf_load)?;
    let pages = doc.get_pages();
    for item in &prepared.items {
        if let (Fate::IntoPage, Some(page)) = (item.fate, pages.get(&item.page)) {
            wrap(&mut doc, *page, item)?;
        }
    }
    if !prepared.keeps_form {
        remove_form(&mut doc);
    }
    for id in &prepared.old {
        doc.objects.remove(id);
    }
    save_pdf(&mut doc, finished)?;
    Ok(())
}

/// Puts the drawing of an item with a layer, of an upright item on a turned
/// page, or of an item whose group hides its blend mode, into a drawing of its
/// own with that layer, that turn and that mode.
fn wrap(doc: &mut Document, page: ObjectId, item: &Item) -> Result<()> {
    let page_turn = page_turn(doc, page);
    let is_turned = item.is_upright && page_turn != 0;
    let name = item_name(item.id.0);
    let mode = drawing_of(doc, page, &name).and_then(|drawing| mode_around(doc, drawing));
    if item.layer.is_none() && !is_turned && mode.is_none() {
        return Ok(());
    }
    let Some(place) = drawn_items(doc, page).remove(&item.id.0) else {
        return Ok(());
    };
    let mut resources = page_resources_copy(doc, page)?;
    let mut drawings = doc.get_dict_in_dict(&resources, b"XObject")?.clone();
    let mut drawing = drawings.get(name.as_bytes())?.as_reference()?;
    let matrix = if is_turned {
        turned(doc, drawing, place, page_turn)
    } else {
        IDENTITY
    };
    if mode.is_some() {
        let group = alone(doc, drawing);
        drawing = doc.add_object(group);
    }
    let wrapper = wrapper(doc, drawing, matrix, item.layer.clone(), mode);
    drawings.set(name, doc.add_object(wrapper));
    resources.set("XObject", drawings);
    let page = doc.get_object_mut(page)?.as_dict_mut()?;
    page.set("Resources", resources);
    Ok(())
}

fn drawing_of(doc: &Document, page: ObjectId, name: &str) -> Option<ObjectId> {
    let resources = page_resources_copy(doc, page).ok()?;
    let drawings = doc.get_dict_in_dict(&resources, b"XObject").ok()?;
    drawings.get(name.as_bytes()).ok()?.as_reference().ok()
}

const IDENTITY: Matrix = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

/// The turn that keeps the item upright. The upper left corner of its box
/// stays at its place (ISO 32000-1, table 165, NoRotate).
fn turned(doc: &Document, drawing: ObjectId, place: Matrix, degrees: i64) -> Matrix {
    let Some(back) = inverse(place) else {
        return IDENTITY;
    };
    let [left, _, _, top] = moved_box(drawing_box(doc, drawing), place);
    then(then(place, turn(degrees, [left, top])), back)
}

/// The box of a drawing, in the space of the page content around it.
fn drawing_box(doc: &Document, drawing: ObjectId) -> [f32; 4] {
    let read = || {
        let dictionary = &doc.get_object(drawing).ok()?.as_stream().ok()?.dict;
        let area: [f32; 4] = numbers(doc, dictionary.get(b"BBox").ok())?
            .try_into()
            .ok()?;
        let matrix = numbers(doc, dictionary.get(b"Matrix").ok());
        let matrix = matrix.and_then(|matrix| matrix.try_into().ok());
        Some(moved_box(area, matrix.unwrap_or(IDENTITY)))
    };
    read().unwrap_or_default()
}

fn wrapper(
    doc: &Document,
    drawing: ObjectId,
    matrix: Matrix,
    layer: Option<Object>,
    mode: Option<Vec<u8>>,
) -> Stream {
    let mut resources = drawing_resources(drawing);
    let mut set_mode = "";
    if let Some(mode) = mode {
        let state = dictionary! { "Type" => "ExtGState", "BM" => Object::Name(mode) };
        resources.set("ExtGState", dictionary! { "G" => state });
        set_mode = "/G gs ";
    }
    let area = moved_box(drawing_box(doc, drawing), matrix);
    let mut dictionary = form(area, resources);
    if let Some(layer) = layer {
        dictionary.set("OC", layer);
    }
    let matrix: Vec<String> = matrix.iter().map(f32::to_string).collect();
    let content = format!("q {set_mode}{} cm /A Do Q", matrix.join(" "));
    Stream::new(dictionary, content.into_bytes())
}

/// `drawing` in a group that does not see the page (`/I true`), so the blend
/// mode in the look has no page to mix with and counts one time only.
fn alone(doc: &Document, drawing: ObjectId) -> Stream {
    let mut dictionary = form(drawing_box(doc, drawing), drawing_resources(drawing));
    dictionary.set("Group", dictionary! { "S" => "Transparency", "I" => true });
    Stream::new(dictionary, b"/A Do".to_vec())
}

fn form(area: [f32; 4], resources: Dictionary) -> Dictionary {
    dictionary! {
        "Type" => "XObject",
        "Subtype" => "Form",
        "BBox" => area.map(Object::Real).to_vec(),
        "Resources" => resources,
    }
}

fn drawing_resources(drawing: ObjectId) -> Dictionary {
    dictionary! { "XObject" => dictionary! { "A" => drawing } }
}

/// The form, and what says that the file is signed.
fn remove_form(doc: &mut Document) {
    let catalog = doc.trailer.get(b"Root").and_then(Object::as_reference);
    let catalog = catalog.and_then(|id| doc.get_object_mut(id)?.as_dict_mut());
    if let Ok(catalog) = catalog {
        remove_keys(catalog, &[b"AcroForm", b"Perms", b"DSS"]);
    }
}

fn remove_keys(dictionary: &mut Dictionary, keys: &[&[u8]]) {
    for key in keys {
        dictionary.remove(key);
    }
}
