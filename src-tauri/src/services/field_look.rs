//! The look of a text field or a choice field, drawn as the viewer (pdf.js)
//! draws it (plan 177 A5 part F).
//!
//! MuPDF can write these looks too, but it draws a value with letters outside
//! Latin-1 (ľ, č, ř) too low, so the box cuts them; with an automatic text
//! size nothing is visible (probe of 2026-12-27, mutool 1.27.0). So the app
//! writes the look and mutool only puts it into the page.
//!
//! A value with a letter that no font can draw is `LostText`: nobody gets a
//! copy with a letter that is not there.
mod da;
mod fonts;
mod frame;
mod layout;
mod mark;
#[cfg(test)]
#[path = "field_look_tests.rs"]
mod tests;

use crate::services::fonts::SystemFont;
use anyhow::Result;
use da::DefaultLook;
use fonts::FieldFonts;
use frame::Frame;
use layout::{Placed, Shape, TextBox};
use lopdf::{dictionary, Dictionary, Document, Object, ObjectId, Stream};
use std::collections::HashMap;

pub use mark::Mark;

/// What the look needs to know of one field.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FieldText {
    /// The text as the user reads it: the display text of a choice.
    pub text: String,
    pub kind: TextKind,
    /// `/DA`, the font, the size and the colour.
    pub default_look: String,
    /// `/Q`: 0 left, 1 centre, 2 right.
    pub align: i64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub enum TextKind {
    #[default]
    Line,
    Lines,
    /// One cell for each letter; the number of the cells.
    Comb(u32),
    /// The rows of a list box, each with "is selected".
    List(Vec<(String, bool)>),
}

/// The letters of a value that no font can draw.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LostText {
    pub letters: String,
}

/// How to find an installed font by its PostScript name.
pub type FindFont<'a> = &'a dyn Fn(&str) -> Option<SystemFont>;

/// Writes the looks of many fields. They share the fonts, which
/// `write_fonts` puts into the document at the end.
pub struct LookWriter<'a> {
    fonts: FieldFonts<'a>,
}

impl<'a> LookWriter<'a> {
    /// `resources` is `/DR` of the form.
    pub fn new(find: FindFont<'a>, resources: Dictionary) -> Self {
        Self {
            fonts: FieldFonts::new(find, resources),
        }
    }

    /// Gives `widget` a new `/AP`.
    pub fn write(
        &mut self,
        doc: &mut Document,
        widget: ObjectId,
        field: &FieldText,
    ) -> Result<Result<Look, LostText>> {
        let frame = Frame::of(doc, doc.get_dictionary(widget)?);
        let look = DefaultLook::parse(&field.default_look);
        let drawn = match self.draw(doc, &frame, &look, field) {
            Ok(drawn) => drawn,
            Err(lost) => return Ok(Err(lost)),
        };
        let content = format!("{}/Tx BMC\n{}EMC\n", frame.paint(), drawn.content);
        let mut form = dictionary! {
            "Type" => "XObject",
            "Subtype" => "Form",
            "BBox" => vec![0.into(), 0.into(), frame.width.into(), frame.height.into()],
            "Matrix" => frame.matrix(),
        };
        if let Some(font) = drawn.look.font {
            let fonts = dictionary! { "F" => self.fonts.object(font) };
            form.set("Resources", dictionary! { "Font" => fonts });
        }
        let form = doc.add_object(Stream::new(form, content.into_bytes()));
        let widget = doc.get_object_mut(widget)?.as_dict_mut()?;
        widget.set("AP", dictionary! { "N" => form });
        Ok(Ok(drawn.look))
    }

    /// Puts the fonts of the looks into `doc`.
    pub fn write_fonts(self, doc: &mut Document) -> Result<LetterNames> {
        let names = self.fonts.letter_names();
        self.fonts.write(doc)?;
        Ok(LetterNames(names))
    }

    fn draw(
        &mut self,
        doc: &mut Document,
        frame: &Frame,
        look: &DefaultLook,
        field: &FieldText,
    ) -> Result<Drawn, LostText> {
        let rows = match &field.kind {
            TextKind::List(rows) => rows.iter().map(|(text, _)| text.as_str()).collect(),
            _ => field.text.clone(),
        };
        let rows: String = visible_text(&rows);
        if rows.trim().is_empty() {
            return Ok(Drawn::default());
        }
        let font = self.fonts.font_for(doc, &look.font, &rows)?;
        let measure = |text: &str| self.fonts.width_em(font, text);
        let place = TextBox {
            width: frame.width,
            height: frame.height,
            size: look.size,
            align: field.align,
            measure: &measure,
        };
        let text = visible_text(&field.text);
        let placed = match &field.kind {
            TextKind::Line => place.arrange(Shape::Line(&text)),
            TextKind::Lines => place.arrange(Shape::Lines(&text)),
            TextKind::Comb(cells) => place.arrange(Shape::Comb(&text, *cells)),
            TextKind::List(rows) => place.arrange(Shape::List(rows)),
        };
        Ok(Drawn {
            content: self.content(font, frame, look, &placed),
            look: Look {
                font: Some(font),
                is_cut: placed.is_cut,
            },
        })
    }

    fn content(&self, font: usize, frame: &Frame, look: &DefaultLook, placed: &Placed) -> String {
        let mut out = format!(
            "q\n1 1 {} {} re W n\n",
            frame.width - 2.0,
            frame.height - 2.0
        );
        for [x, y, width, height] in &placed.marked_rows {
            out += &format!("0.600006 0.756866 0.854904 rg\n{x} {y} {width} {height} re f\n");
        }
        out += &format!("BT\n{}\n/F {} Tf\n", look.colour, placed.size);
        for run in &placed.runs {
            let bytes = self.fonts.encode(font, &run.text);
            let hex: String = bytes.iter().map(|byte| format!("{byte:02X}")).collect();
            out += &format!("1 0 0 1 {} {} Tm\n<{hex}> Tj\n", run.x, run.y);
        }
        out + "ET\nQ\n"
    }
}

#[derive(Default)]
struct Drawn {
    content: String,
    look: Look,
}

/// One look that was written.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Look {
    /// The font, for `LetterNames`. `None` when the field has no text.
    font: Option<usize>,
    /// The box is too small for the text, so a part of it cannot be seen.
    pub is_cut: bool,
}

/// A font can have one picture for two letters (the Latin and the Cyrillic
/// `ə`). A PDF gives each picture one name, so a reader finds one of the two.
pub struct LetterNames(Vec<HashMap<char, char>>);

impl LetterNames {
    /// `text` with the letters that a reader of the copy finds.
    pub fn as_read(&self, look: Look, text: &str) -> String {
        let names = look.font.and_then(|font| self.0.get(font));
        let name = |letter: char| names.and_then(|names| names.get(&letter).copied());
        text.chars().map(|c| name(c).unwrap_or(c)).collect()
    }
}

/// `text` with its letters in one piece (NFC), a space for each tab and with
/// no character that only steers other characters.
pub fn visible_text(text: &str) -> String {
    compose(text)
        .replace("\r\n", "\n")
        .chars()
        .filter_map(|character| match character {
            '\r' | '\n' => Some('\n'),
            '\t' | '\u{00a0}' => Some(' '),
            '\u{00ad}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' => None,
            '\u{2060}'..='\u{2069}' | '\u{feff}' => None,
            other if other.is_control() => None,
            other => Some(other),
        })
        .collect()
}

/// The letters of `text` for a comparison: with no white space, and with one
/// form for each letter that Unicode calls the same (`ﬁ` is `fi`). A reader
/// can give any of them for the same picture.
pub fn plain_letters(text: &str) -> String {
    let text = normalize(&visible_text(text), Form::Compatible);
    text.chars().filter(|c| !c.is_whitespace()).collect()
}

/// The Unicode form C: `e` and an acute accent become `é`. Fonts have the
/// composed letter, and pdf.js composes a value the same way.
fn compose(text: &str) -> String {
    normalize(text, Form::Composed)
}

#[derive(Clone, Copy)]
enum Form {
    Composed,
    Compatible,
}

#[cfg(windows)]
fn normalize(text: &str, form: Form) -> String {
    use windows::Win32::Globalization::{NormalizationC, NormalizationKC, NormalizeString};
    if text.is_ascii() {
        return text.to_string();
    }
    let form = match form {
        Form::Composed => NormalizationC,
        Form::Compatible => NormalizationKC,
    };
    let wide: Vec<u16> = text.encode_utf16().collect();
    // One UTF-16 unit gives at most 18 units (Unicode, UAX 15, table 8).
    let mut normal = vec![0u16; wide.len() * 18];
    // SAFETY: both slices are valid for the call and carry their lengths.
    let length = unsafe { NormalizeString(form, &wide, Some(&mut normal)) };
    match usize::try_from(length) {
        Ok(length) if length > 0 => String::from_utf16_lossy(&normal[..length]),
        _ => text.to_string(),
    }
}

#[cfg(not(windows))]
fn normalize(text: &str, _form: Form) -> String {
    text.to_string()
}

/// The numbers of an array, for example `/Rect`.
pub(crate) fn numbers(doc: &Document, array: Option<&Object>) -> Option<Vec<f32>> {
    let array = doc.dereference(array?).ok()?.1.as_array().ok()?;
    array
        .iter()
        .map(|value| doc.dereference(value).ok()?.1.as_float().ok())
        .collect()
}
