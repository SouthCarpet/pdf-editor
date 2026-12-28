//! What a widget says about its form field. A key can be on the widget or on
//! a field over it (ISO 32000-1, 12.7.3.1), so each look goes up the tree.
use crate::services::field_look::{FieldText, Mark, TextKind};
use lopdf::{decode_text_string, Dictionary, Document, Object, ObjectId};

/// Field flags (tables 226, 228 and 230).
const PASSWORD: i64 = 1 << 13;
const MULTILINE: i64 = 1 << 12;
const COMB: i64 = 1 << 24;
const COMBO: i64 = 1 << 17;
const RADIO: i64 = 1 << 15;
const PUSH_BUTTON: i64 = 1 << 16;
/// More levels than any form has. A tree that points at itself ends here.
const MAX_DEPTH: usize = 32;

#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    /// The object with the name. All widgets of a field share it.
    pub id: ObjectId,
    pub name: String,
    pub kind: FieldKind,
    pub is_signed: bool,
    /// What a text field or a choice field shows, or what the picture of a
    /// bar code says.
    pub text: FieldText,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldKind {
    /// A text field or a choice field: it shows a value.
    Text,
    /// Its value is secret and shows as stars.
    Password,
    /// A bar code or a field of a kind that nobody knows.
    Other,
    Button,
    Signature,
}

impl Field {
    pub fn of_widget(doc: &Document, widget: ObjectId) -> Self {
        let line = Line::of(doc, widget);
        let flags = line.number(b"Ff");
        let is_secret = flags & PASSWORD != 0;
        let kind = match line.find(b"FT").and_then(|kind| kind.as_name().ok()) {
            _ if line.find(b"PMD").is_some() => FieldKind::Other,
            Some(b"Tx") if is_secret => FieldKind::Password,
            Some(b"Tx" | b"Ch") => FieldKind::Text,
            Some(b"Btn") => FieldKind::Button,
            Some(b"Sig") => FieldKind::Signature,
            _ => FieldKind::Other,
        };
        Self {
            id: line.named(),
            name: line.full_name(),
            is_signed: matches!(line.find(b"V"), Some(Object::Dictionary(_))),
            text: match kind {
                FieldKind::Button | FieldKind::Signature => FieldText::default(),
                _ => line.text(flags, is_secret),
            },
            kind,
        }
    }

    /// The mark of a check box or a radio button for which the file has no
    /// look. `None` for each other widget.
    pub fn missing_mark(&self, doc: &Document, widget: ObjectId) -> Option<Mark> {
        let line = Line::of(doc, widget);
        let flags = line.number(b"Ff");
        let own = doc.get_dictionary(widget).ok()?;
        let looks = doc.get_dict_in_dict(own, b"AP").ok();
        let has_looks = looks.is_some_and(|looks| looks.has(b"N"));
        if self.kind != FieldKind::Button || flags & PUSH_BUTTON != 0 || has_looks {
            return None;
        }
        let is_radio = flags & RADIO != 0;
        let name = |key: &[u8]| own.get(key).ok()?.as_name().ok();
        // The value of a group of radio buttons names one of them. With no
        // look and no state in the file nobody can say which one.
        let state = match name(b"AS") {
            Some(state) => state.to_vec(),
            None if is_radio => name(b"V").unwrap_or(b"Off").to_vec(),
            None => Self::button_state(doc, widget),
        };
        let style = doc.get_dict_in_dict(own, b"MK").ok();
        let style = style.and_then(|style| style.get(b"CA").ok()?.as_str().ok());
        Some(Mark {
            is_round: style.map_or(is_radio, |style| style == b"l"),
            state,
        })
    }

    /// The state of a button with no `/AS`: its value (`/V`), or "Off" when
    /// there is no value or the button has no look for it.
    pub fn button_state(doc: &Document, widget: ObjectId) -> Vec<u8> {
        let line = Line::of(doc, widget);
        let value = line.find(b"V").and_then(|value| value.as_name().ok());
        let looks = line.steps.first().and_then(|(_, widget)| {
            let looks = doc.get_dict_in_dict(widget, b"AP").ok()?;
            doc.get_dict_in_dict(looks, b"N").ok()
        });
        value
            .filter(|value| looks.is_none_or(|looks| looks.has(value)))
            .unwrap_or(b"Off")
            .to_vec()
    }
}

/// A widget and the fields over it, the widget first.
struct Line<'a> {
    doc: &'a Document,
    steps: Vec<(ObjectId, &'a Dictionary)>,
}

impl<'a> Line<'a> {
    fn of(doc: &'a Document, widget: ObjectId) -> Self {
        let mut steps = Vec::new();
        let mut next = Some(widget);
        while let Some(id) = next.filter(|_| steps.len() < MAX_DEPTH) {
            let Ok(dictionary) = doc.get_dictionary(id) else {
                break;
            };
            steps.push((id, dictionary));
            next = dictionary
                .get(b"Parent")
                .and_then(Object::as_reference)
                .ok();
        }
        Self { doc, steps }
    }

    fn find(&self, key: &[u8]) -> Option<&'a Object> {
        self.steps
            .iter()
            .find_map(|(_, step)| step.get(key).ok())
            .and_then(|value| Some(self.doc.dereference(value).ok()?.1))
    }

    /// `find`, then the value for the whole form.
    fn find_or_form(&self, key: &[u8]) -> Option<&'a Object> {
        self.find(key).or_else(|| {
            let value = form(self.doc)?.get(key).ok()?;
            Some(self.doc.dereference(value).ok()?.1)
        })
    }

    fn number(&self, key: &[u8]) -> i64 {
        let value = self.find(key).and_then(|value| value.as_i64().ok());
        value.unwrap_or(0)
    }

    fn named(&self) -> ObjectId {
        let named = self.steps.iter().find(|(_, step)| step.has(b"T"));
        named.or(self.steps.first()).map_or((0, 0), |(id, _)| *id)
    }

    fn full_name(&self) -> String {
        let names = self.steps.iter().rev().filter_map(|(_, step)| {
            let name = self.doc.dereference(step.get(b"T").ok()?).ok()?.1;
            decode_text_string(name).ok()
        });
        names.collect::<Vec<_>>().join(".")
    }

    fn text(&self, flags: i64, is_secret: bool) -> FieldText {
        let align = self.find_or_form(b"Q").and_then(|q| q.as_i64().ok());
        let look = self.find_or_form(b"DA").and_then(|look| look.as_str().ok());
        let is_choice = self.find(b"FT").and_then(|kind| kind.as_name().ok()) == Some(b"Ch");
        let (text, kind) = if is_choice {
            self.choice(flags)
        } else {
            (self.values().join("\n"), self.text_kind(flags, is_secret))
        };
        FieldText {
            text: if is_secret {
                "*".repeat(text.chars().count())
            } else {
                text
            },
            kind,
            default_look: look.map_or_else(String::new, |look| {
                String::from_utf8_lossy(look).into_owned()
            }),
            align: align.unwrap_or(0),
        }
    }

    fn text_kind(&self, flags: i64, is_secret: bool) -> TextKind {
        let cells = u32::try_from(self.number(b"MaxLen")).unwrap_or(0);
        if flags & MULTILINE != 0 {
            TextKind::Lines
        } else if flags & COMB != 0 && cells > 0 && !is_secret {
            TextKind::Comb(cells)
        } else {
            TextKind::Line
        }
    }

    /// The display text of the selected options.
    fn choice(&self, flags: i64) -> (String, TextKind) {
        let selected = self.values();
        let options = self.options();
        let is_selected = |export: &String| selected.contains(export);
        if flags & COMBO == 0 && !options.is_empty() {
            let rows: Vec<(String, bool)> = options
                .iter()
                .map(|(export, shown)| (shown.clone(), is_selected(export)))
                .collect();
            let marked = rows.iter().filter(|row| row.1).map(|row| row.0.as_str());
            return (marked.collect::<Vec<_>>().join("\n"), TextKind::List(rows));
        }
        // The user can type a text into a combo box that is no option.
        let shown = selected.iter().map(|value| {
            let option = options.iter().find(|(export, _)| export == value);
            option.map_or(value.as_str(), |(_, shown)| shown.as_str())
        });
        (shown.collect::<Vec<_>>().join("\n"), TextKind::Line)
    }

    /// `/V`: one text, a long text in a stream, or a list of texts.
    fn values(&self) -> Vec<String> {
        match self.find(b"V") {
            Some(Object::Array(values)) => values
                .iter()
                .filter_map(|value| text_of(self.doc.dereference(value).ok()?.1))
                .collect(),
            Some(value) => text_of(value).into_iter().collect(),
            None => Vec::new(),
        }
    }

    /// The export value and the display text of each option.
    fn options(&self) -> Vec<(String, String)> {
        let options = self
            .find(b"Opt")
            .and_then(|options| options.as_array().ok());
        let read = |option: &Object| {
            let option = self.doc.dereference(option).ok()?.1;
            let Object::Array(pair) = option else {
                return text_of(option).map(|text| (text.clone(), text));
            };
            let part = |at: usize| text_of(self.doc.dereference(pair.get(at)?).ok()?.1);
            Some((part(0)?, part(1).or_else(|| part(0))?))
        };
        options.into_iter().flatten().filter_map(read).collect()
    }
}

fn text_of(value: &Object) -> Option<String> {
    match value {
        Object::String(..) => decode_text_string(value).ok(),
        Object::Name(name) => Some(String::from_utf8_lossy(name).into_owned()),
        Object::Stream(stream) => {
            let bytes = stream.get_plain_content().ok()?;
            decode_text_string(&Object::string_literal(bytes)).ok()
        }
        _ => None,
    }
}

/// True when the document has a form, or a field that is in no form.
pub fn has_form(doc: &Document) -> bool {
    let is_widget = |object: &Object| {
        let subtype = object.as_dict().and_then(|item| item.get(b"Subtype"));
        subtype.is_ok_and(|subtype| *subtype == Object::from("Widget"))
    };
    form(doc).is_some() || doc.objects.values().any(is_widget)
}

/// `/AcroForm` of the catalog.
pub fn form(doc: &Document) -> Option<&Dictionary> {
    doc.get_dict_in_dict(doc.catalog().ok()?, b"AcroForm").ok()
}
