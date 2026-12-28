//! Reads the finished copy again. Nothing here trusts the steps before: a
//! copy that still has an annotation, a form field or an old object, or that
//! lost an item, gives an error and no report.
use super::draw::{drawn_items, Matrix};
use super::fields::{form, FieldKind};
use super::items::{Fate, Item, Kind};
use super::prepare::{annotations, FieldValue, Prepared, Totals};
use super::{FlattenProblem, FlattenReport, ItemCount, ItemKind};
use crate::error::{AppError, AppResult};
use crate::services::field_look::plain_letters;
use crate::services::pdf_guard::load_guarded;
use lopdf::{Document, ObjectId};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

pub fn check(finished: &Path, prepared: &Prepared) -> AppResult<FlattenReport> {
    let doc = load_guarded(finished).map_err(AppError::pdf_load)?;
    let totals = Totals::of(&doc);
    if totals != prepared.totals {
        let (after, before) = (&totals, &prepared.totals);
        return Err(FlattenProblem::copy_wrong(format!(
            "the copy has {after:?}, the document has {before:?}"
        )));
    }
    let pages = doc.get_pages();
    nothing_is_left(&doc, &pages, prepared)?;
    let drawn = Drawn {
        pages: pages
            .iter()
            .map(|(page, id)| (*page, drawn_items(&doc, *id)))
            .collect(),
    };
    drawn.compare(&prepared.items)?;
    Ok(report(&drawn, prepared, totals))
}

/// The copy has no annotation but those that stay, no form when the form goes,
/// and none of the old objects.
fn nothing_is_left(
    doc: &Document,
    pages: &BTreeMap<u32, ObjectId>,
    prepared: &Prepared,
) -> AppResult<()> {
    let left: usize = pages
        .values()
        .map(|page| annotations(doc, *page).len())
        .sum();
    let left = left - (prepared.totals.links + prepared.totals.fields) as usize;
    if left > 0 {
        return Err(FlattenProblem::copy_wrong(format!(
            "{left} annotations are left"
        )));
    }
    if form(doc).is_some() != prepared.keeps_form {
        let what = if prepared.keeps_form { "lost" } else { "left" };
        return Err(FlattenProblem::copy_wrong(format!("the form is {what}")));
    }
    if let Some(id) = prepared.old.iter().find(|id| doc.objects.contains_key(id)) {
        return Err(FlattenProblem::copy_wrong(format!(
            "the object {} of the document is left",
            id.0
        )));
    }
    Ok(())
}

/// The items that the pages of the copy draw.
struct Drawn {
    pages: HashMap<u32, HashMap<u32, Matrix>>,
}

impl Drawn {
    fn has(&self, item: &Item) -> bool {
        let page = self.pages.get(&item.page);
        page.is_some_and(|page| page.contains_key(&item.id.0))
    }

    /// Each item that can be seen is drawn, and no other one.
    fn compare(&self, items: &[Item]) -> AppResult<()> {
        for item in items {
            let goes_in = item.fate == Fate::IntoPage;
            let is_drawn = self.has(item);
            if goes_in && item.has_look && !is_drawn {
                return Err(wrong_item(item, "is not in the copy"));
            }
            if !goes_in && is_drawn {
                return Err(wrong_item(item, "must not be in the copy"));
            }
        }
        Ok(())
    }
}

fn wrong_item(item: &Item, what: &str) -> AppError {
    let (page, number) = (item.page, item.id.0);
    FlattenProblem::copy_wrong(format!("the item {number} on page {page} {what}"))
}

fn report(drawn: &Drawn, prepared: &Prepared, totals: Totals) -> FlattenReport {
    let items = &prepared.items;
    let count =
        |test: &dyn Fn(&Item) -> bool| items.iter().filter(|item| test(item)).count() as u32;
    let is_drawn_kind = |item: &Item| matches!(item.kind, Kind::Drawn(_));
    let goes_in = |item: &Item| item.fate == Fate::IntoPage;
    let in_copy = |item: &Item| goes_in(item) && drawn.has(item);
    let has_name = |item: &Item| item.fate == Fate::EmptySignature;
    FlattenReport {
        items: by_kind(items.iter().filter(|item| in_copy(item))),
        form_fields: fields(items.iter().filter(|item| goes_in(item))),
        links: totals.links,
        layers: totals.layers,
        hidden_layers: totals.hidden_layers,
        notes: items
            .iter()
            .filter(|item| goes_in(item))
            .filter_map(|item| item.note.clone())
            .collect(),
        notes_left_out: count(&|item| item.fate == Fate::LeftOut),
        hidden_items: count(&|item| item.fate == Fate::Hidden && !item.is_signature()),
        empty_items: prepared.damaged
            + count(&|item| is_drawn_kind(item) && goes_in(item) && !drawn.has(item)),
        prints_now: count(&|item| in_copy(item) && !item.prints),
        signatures: count(&|item| item.is_signature() && !has_name(item)),
        empty_signature_fields: count(&has_name),
        attached_files: count(&|item| item.has_file),
        cut_fields: prepared.cut_fields.clone(),
    }
}

fn by_kind<'a>(items: impl Iterator<Item = &'a Item>) -> Vec<ItemCount> {
    let mut counts: BTreeMap<ItemKind, u32> = BTreeMap::new();
    for item in items {
        if let Kind::Drawn(kind) = item.kind {
            *counts.entry(kind).or_default() += 1;
        }
    }
    let counts = counts.into_iter();
    counts
        .map(|(kind, count)| ItemCount { kind, count })
        .collect()
}

/// A field with three buttons is one field.
fn fields<'a>(items: impl Iterator<Item = &'a Item>) -> u32 {
    let fields: HashSet<ObjectId> = items
        .filter_map(Item::field)
        .filter(|field| field.kind != FieldKind::Signature)
        .map(|field| field.id)
        .collect();
    fields.len() as u32
}

/// The values that are not in `page_text`, the text of the copy. Each place
/// in the text counts for one value only, the longest value first. Lines and
/// cells break a value at any place, so white space does not count.
pub fn missing_values<'a>(values: &'a [FieldValue], page_text: &str) -> Vec<&'a FieldValue> {
    let mut text = plain_letters(page_text);
    let mut values: Vec<(&FieldValue, String)> = values
        .iter()
        .map(|value| (value, plain_letters(&value.text)))
        .filter(|(_, letters)| !letters.is_empty())
        .collect();
    values.sort_by_key(|(_, letters)| std::cmp::Reverse(letters.len()));
    let mut missing = Vec::new();
    for (value, letters) in values {
        match text.find(&letters) {
            Some(at) => text.replace_range(at..at + letters.len(), "\n"),
            None => missing.push(value),
        }
    }
    missing
}
