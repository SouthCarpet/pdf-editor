//! The annotations of a document, as the list for the user names them.
use super::fields::{Field, FieldKind};
use super::{ItemKind, NoteText, Wishes, NOTE_LETTERS};
use crate::services::pdf_text::text_of;
use lopdf::{Dictionary, Document, Object, ObjectId};

/// Annotation flags (ISO 32000-1, table 165).
const INVISIBLE: i64 = 1;
const HIDDEN: i64 = 1 << 1;
const PRINT: i64 = 1 << 2;
const NO_ROTATE: i64 = 1 << 4;
const NO_VIEW: i64 = 1 << 5;

/// One annotation of one page.
#[derive(Debug, Clone)]
pub struct Item {
    /// From 1.
    pub page: u32,
    pub id: ObjectId,
    pub kind: Kind,
    pub fate: Fate,
    /// It has an appearance that can be seen, so it must be in the copy.
    pub has_look: bool,
    pub prints: bool,
    /// It stays upright on a turned page.
    pub is_upright: bool,
    /// Its layer (`/OC`).
    pub layer: Option<Object>,
    pub note: Option<NoteText>,
    pub has_file: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    Drawn(ItemKind),
    Field(Field),
    Link,
    Popup,
}

/// What happens to an item on the way into the copy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fate {
    /// It becomes a part of the page.
    IntoPage,
    /// A link stays a link, and a field stays one when the user wants that.
    Stays,
    /// The document does not show it.
    Hidden,
    /// The user does not want it in the copy.
    LeftOut,
    /// A signature field that nobody signed.
    EmptySignature,
    /// The window of a note, or a signature with nothing to see.
    NothingToSee,
}

impl Item {
    pub fn read(doc: &Document, page: u32, id: ObjectId, wishes: Wishes) -> Option<Self> {
        let annotation = doc.get_dictionary(id).ok()?;
        let kind = Kind::of(doc, id, annotation);
        let has_look = has_look(doc, annotation);
        let flags = number(doc, annotation, b"F");
        Some(Self {
            page,
            id,
            fate: fate(&kind, flags, Sight::of(doc, annotation), wishes),
            has_look,
            prints: flags & PRINT != 0,
            is_upright: flags & NO_ROTATE != 0,
            layer: annotation.get(b"OC").ok().cloned(),
            note: note(doc, annotation, &kind, page),
            has_file: annotation.has(b"FS"),
            kind,
        })
    }

    pub fn field(&self) -> Option<&Field> {
        match &self.kind {
            Kind::Field(field) => Some(field),
            _ => None,
        }
    }

    /// The user can still fill it in the copy.
    pub fn stays_a_field(&self) -> bool {
        self.fate == Fate::Stays && self.field().is_some()
    }

    pub fn is_signature(&self) -> bool {
        self.field()
            .is_some_and(|field| field.kind == FieldKind::Signature)
    }
}

impl Kind {
    fn of(doc: &Document, id: ObjectId, annotation: &Dictionary) -> Self {
        let subtype = annotation.get(b"Subtype").and_then(Object::as_name);
        Self::Drawn(match subtype.unwrap_or_default() {
            b"Widget" => return Self::Field(Field::of_widget(doc, id)),
            b"Link" => return Self::Link,
            b"Popup" => return Self::Popup,
            b"FreeText" => ItemKind::TextBox,
            b"Highlight" => ItemKind::Highlight,
            b"Underline" => ItemKind::Underline,
            b"StrikeOut" => ItemKind::StrikeOut,
            b"Squiggly" => ItemKind::Squiggly,
            b"Ink" => ItemKind::Drawing,
            b"Line" => ItemKind::Line,
            b"Square" => ItemKind::Rectangle,
            b"Circle" => ItemKind::Ellipse,
            b"Polygon" => ItemKind::Polygon,
            b"PolyLine" => ItemKind::Polyline,
            b"Stamp" => ItemKind::Stamp,
            b"Text" => ItemKind::Note,
            b"Caret" => ItemKind::Caret,
            b"FileAttachment" => ItemKind::AttachedFile,
            b"Redact" => ItemKind::RedactionMark,
            _ => ItemKind::Other,
        })
    }
}

/// What a reader can see of an annotation.
struct Sight {
    has_box: bool,
    has_look: bool,
}

impl Sight {
    fn of(doc: &Document, annotation: &Dictionary) -> Self {
        Self {
            has_box: has_area(doc, annotation.get(b"Rect").ok()),
            has_look: has_look(doc, annotation),
        }
    }
}

fn fate(kind: &Kind, flags: i64, sight: Sight, wishes: Wishes) -> Fate {
    let is_hidden = flags & (INVISIBLE | HIDDEN | NO_VIEW) != 0;
    match kind {
        Kind::Link => Fate::Stays,
        Kind::Popup => Fate::NothingToSee,
        Kind::Field(_) if wishes.fields_stay => Fate::Stays,
        Kind::Field(field) if field.kind == FieldKind::Signature && !field.is_signed => {
            Fate::EmptySignature
        }
        _ if is_hidden => Fate::Hidden,
        Kind::Drawn(ItemKind::Note) if wishes.without_notes => Fate::LeftOut,
        Kind::Field(field) if field.kind == FieldKind::Signature && !sight.has_look => {
            Fate::NothingToSee
        }
        Kind::Field(_) if !sight.has_box => Fate::Hidden,
        _ => Fate::IntoPage,
    }
}

/// The text of a comment. A text box shows its text, and `/Contents` of a
/// field or a link is only a description.
fn note(doc: &Document, annotation: &Dictionary, kind: &Kind, page: u32) -> Option<NoteText> {
    if !matches!(kind, Kind::Drawn(kind) if *kind != ItemKind::TextBox) {
        return None;
    }
    let contents = doc.dereference(annotation.get(b"Contents").ok()?).ok()?.1;
    let text = text_of(contents)?;
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut short: String = text.chars().take(NOTE_LETTERS).collect();
    if short.len() < text.len() {
        short.push('…');
    }
    (!text.is_empty()).then_some(NoteText { page, text: short })
}

/// True when the normal appearance is a stream with a size, in a box with a
/// size. MuPDF draws every such item.
fn has_look(doc: &Document, annotation: &Dictionary) -> bool {
    let rect = annotation.get(b"Rect").ok();
    normal_look(doc, annotation)
        .is_some_and(|look| has_area(doc, rect) && has_area(doc, look.dict.get(b"BBox").ok()))
}

/// `/AP /N`, or its entry for the state in `/AS`.
fn normal_look<'a>(doc: &'a Document, annotation: &'a Dictionary) -> Option<&'a lopdf::Stream> {
    let looks = doc.get_dict_in_dict(annotation, b"AP").ok()?;
    let normal = doc.dereference(looks.get(b"N").ok()?).ok()?.1;
    let state = annotation.get(b"AS").and_then(Object::as_name);
    let look = match normal {
        Object::Dictionary(states) => doc.dereference(states.get(state.ok()?).ok()?).ok()?.1,
        look => look,
    };
    look.as_stream().ok()
}

pub(super) fn has_area(doc: &Document, rect: Option<&Object>) -> bool {
    let rect = crate::services::field_look::numbers(doc, rect).unwrap_or_default();
    matches!(rect[..], [x0, y0, x1, y1] if x0 != x1 && y0 != y1)
}

pub fn number(doc: &Document, dict: &Dictionary, key: &[u8]) -> i64 {
    dict.get(key)
        .and_then(|value| doc.dereference(value))
        .and_then(|(_, value)| value.as_i64())
        .unwrap_or(0)
}
