//! The font of each field text: the font that the field names, when this app
//! can write its letters, else the installed font that is closest.
use super::{FindFont, LostText};
use crate::services::annotations::win_ansi_byte;
use crate::services::font_embed::FontSubsetter;
use anyhow::Result;
use lopdf::{Dictionary, Document, ObjectId};
use std::collections::HashMap;
use tracing::warn;

/// Fonts with many letters, for a value that the font of the field cannot
/// draw. Both are part of Windows.
const WIDE_FONTS: [&str; 2] = ["SegoeUI", "SegoeUISymbol"];

pub struct FieldFonts<'a> {
    find: FindFont<'a>,
    resources: Dictionary,
    fonts: Vec<FieldFont>,
    /// The place in `fonts` by the PostScript name of an installed font.
    installed: HashMap<String, Option<usize>>,
    /// The place in `fonts` by the name in `/DR`.
    own: HashMap<String, Option<usize>>,
}

struct FieldFont {
    object: ObjectId,
    source: Source,
}

enum Source {
    /// Goes into the document, with the letters that the fields use.
    Installed(Box<FontSubsetter>),
    /// The font is in the document as a whole. The widths are those of the
    /// codes from `first`.
    Own { first: i64, widths: Vec<f32> },
}

/// What a font dictionary says about the font.
struct Named {
    base_font: String,
    flags: i64,
}

impl<'a> FieldFonts<'a> {
    pub fn new(find: FindFont<'a>, resources: Dictionary) -> Self {
        Self {
            find,
            resources,
            fonts: Vec::new(),
            installed: HashMap::new(),
            own: HashMap::new(),
        }
    }

    /// The font for `text` in a field whose `/DA` names `alias`.
    pub fn font_for(
        &mut self,
        doc: &mut Document,
        alias: &str,
        text: &str,
    ) -> Result<usize, LostText> {
        let font = self.dictionary(doc, alias);
        let named = Named::of(doc, font.as_ref(), alias);
        let mut fewest: Option<String> = None;
        let own_name = named.own_name().to_string();
        let candidates = [own_name.as_str(), "", named.twin()];
        for name in candidates.into_iter().chain(WIDE_FONTS) {
            // The empty name stands for the font in the file itself.
            let found = if name.is_empty() {
                self.own_font(doc, alias, font.as_ref())
            } else {
                self.installed_font(doc, name)
            };
            let Some(found) = found else { continue };
            let missing = self.missing(found, text);
            if missing.is_empty() {
                self.use_letters(found, text);
                return Ok(found);
            }
            if fewest.as_ref().is_none_or(|few| missing.len() < few.len()) {
                fewest = Some(missing);
            }
        }
        Err(LostText {
            letters: fewest.unwrap_or_else(|| text.to_string()),
        })
    }

    pub fn object(&self, font: usize) -> ObjectId {
        self.fonts[font].object
    }

    pub fn width_em(&self, font: usize, text: &str) -> f32 {
        match &self.fonts[font].source {
            Source::Installed(font) => font.text_width_em(text),
            Source::Own { first, widths } => text
                .chars()
                .filter_map(|letter| own_width(*first, widths, letter))
                .sum(),
        }
    }

    pub fn encode(&self, font: usize, text: &str) -> Vec<u8> {
        match &self.fonts[font].source {
            Source::Installed(font) => font.encode_text_as_cids(text),
            Source::Own { .. } => text.chars().filter_map(win_ansi_byte).collect(),
        }
    }

    /// For each font the name that the file gives to each used letter.
    pub fn letter_names(&self) -> Vec<HashMap<char, char>> {
        let names = |font: &FieldFont| match &font.source {
            Source::Installed(subset) => subset.letter_names(),
            Source::Own { .. } => HashMap::new(),
        };
        self.fonts.iter().map(names).collect()
    }

    /// Writes the installed fonts that a field uses.
    pub fn write(self, doc: &mut Document) -> Result<()> {
        for font in self.fonts {
            let Source::Installed(subset) = font.source else {
                continue;
            };
            if subset.is_unused() {
                continue;
            }
            let (written, _) = subset.write_to_pdf(doc)?;
            // The looks name `font.object` since before the font was written.
            if let Some(dictionary) = doc.objects.remove(&written) {
                doc.set_object(font.object, dictionary);
            }
        }
        Ok(())
    }

    fn dictionary(&self, doc: &Document, alias: &str) -> Option<Dictionary> {
        let fonts = doc.dereference(self.resources.get(b"Font").ok()?).ok()?.1;
        let font = fonts.as_dict().ok()?.get(alias.as_bytes()).ok()?;
        doc.dereference(font).ok()?.1.as_dict().ok().cloned()
    }

    fn installed_font(&mut self, doc: &mut Document, name: &str) -> Option<usize> {
        if let Some(known) = self.installed.get(name) {
            return *known;
        }
        let subset = (self.find)(name).and_then(|font| {
            FontSubsetter::of_font(&font)
                .inspect_err(|error| warn!(font = name, "font not used in a field: {error:#}"))
                .ok()
        });
        let place = subset.map(|subset| {
            let object = doc.new_object_id();
            self.add(object, Source::Installed(Box::new(subset)))
        });
        self.installed.insert(name.to_string(), place);
        place
    }

    /// The font object of the document, when it is embedded as a whole and
    /// its codes are those of WinAnsi.
    fn own_font(
        &mut self,
        doc: &mut Document,
        alias: &str,
        font: Option<&Dictionary>,
    ) -> Option<usize> {
        if let Some(known) = self.own.get(alias) {
            return *known;
        }
        let source = font.and_then(|font| own_source(doc, font));
        let place = source.zip(font).map(|(source, font)| {
            let object = doc.add_object(font.clone());
            self.add(object, source)
        });
        self.own.insert(alias.to_string(), place);
        place
    }

    fn add(&mut self, object: ObjectId, source: Source) -> usize {
        self.fonts.push(FieldFont { object, source });
        self.fonts.len() - 1
    }

    /// The letters of `text` that the font cannot draw, each one once.
    fn missing(&self, font: usize, text: &str) -> String {
        let has = |letter: char| match &self.fonts[font].source {
            Source::Installed(font) => font.cid_for_char(letter).is_some_and(|glyph| glyph != 0),
            Source::Own { first, widths } => own_width(*first, widths, letter).is_some(),
        };
        let mut missing = String::new();
        for letter in text.chars().filter(|letter| *letter != '\n') {
            if (needs_shaping(letter) || !has(letter)) && !missing.contains(letter) {
                missing.push(letter);
            }
        }
        missing
    }

    fn use_letters(&mut self, font: usize, text: &str) {
        if let Source::Installed(subset) = &mut self.fonts[font].source {
            subset.add_text(&text.replace('\n', ""));
        }
    }
}

impl Named {
    fn of(doc: &Document, font: Option<&Dictionary>, alias: &str) -> Self {
        let base_font = font
            .and_then(|font| font.get(b"BaseFont").ok()?.as_name().ok())
            .map_or_else(
                || alias.to_string(),
                |name| String::from_utf8_lossy(name).into_owned(),
            );
        let flags = font.and_then(|font| {
            let descriptor = doc.get_dict_in_dict(font, b"FontDescriptor").ok()?;
            descriptor.get(b"Flags").ok()?.as_i64().ok()
        });
        Self {
            base_font,
            flags: flags.unwrap_or(0),
        }
    }

    /// The name without the mark of a subset (`ABCDEF+`).
    fn own_name(&self) -> &str {
        match self.base_font.split_once('+') {
            Some((mark, name)) if mark.len() == 6 => name,
            _ => &self.base_font,
        }
    }

    /// The font of Windows that is closest: the same kind (with serifs, of
    /// one width, other), weight and slope.
    fn twin(&self) -> &'static str {
        const FIXED: i64 = 1;
        const SERIF: i64 = 1 << 1;
        const ITALIC: i64 = 1 << 6;
        const FORCE_BOLD: i64 = 1 << 18;
        let name = self.own_name().to_lowercase();
        let named = |parts: &[&str]| parts.iter().any(|part| name.contains(part));
        let bold = named(&["bold", "black", "heavy", "hebo", "tibo", "cobo"])
            || self.flags & FORCE_BOLD != 0;
        let italic = named(&["ital", "obli", "tiit", "heob"]) || self.flags & ITALIC != 0;
        let style = usize::from(bold) + 2 * usize::from(italic);
        let is_sans = named(&["helv", "arial", "sans"]);
        if named(&["cour", "mono"]) || (!is_sans && self.flags & FIXED != 0) {
            return [
                "CourierNewPSMT",
                "CourierNewPS-BoldMT",
                "CourierNewPS-ItalicMT",
                "CourierNewPS-BoldItalicMT",
            ][style];
        }
        if !is_sans && (named(&["times", "tiro", "serif"]) || self.flags & SERIF != 0) {
            return [
                "TimesNewRomanPSMT",
                "TimesNewRomanPS-BoldMT",
                "TimesNewRomanPS-ItalicMT",
                "TimesNewRomanPS-BoldItalicMT",
            ][style];
        }
        [
            "ArialMT",
            "Arial-BoldMT",
            "Arial-ItalicMT",
            "Arial-BoldItalicMT",
        ][style]
    }
}

/// `None` when the font is not embedded, is a subset, has two bytes for a
/// letter, or has its own codes.
fn own_source(doc: &Document, font: &Dictionary) -> Option<Source> {
    let name = String::from_utf8_lossy(font.get(b"BaseFont").ok()?.as_name().ok()?).into_owned();
    let is_subset = name
        .split_once('+')
        .is_some_and(|(mark, _)| mark.len() == 6);
    let encoding = doc.dereference(font.get(b"Encoding").ok()?).ok()?.1;
    let descriptor = doc.get_dict_in_dict(font, b"FontDescriptor").ok()?;
    let is_embedded = ["FontFile", "FontFile2", "FontFile3"]
        .iter()
        .any(|key| descriptor.has(key.as_bytes()));
    if is_subset || !is_embedded || encoding.as_name().ok()? != b"WinAnsiEncoding" {
        return None;
    }
    let widths = super::numbers(doc, font.get(b"Widths").ok())?;
    let first = font.get(b"FirstChar").ok()?.as_i64().ok()?;
    Some(Source::Own { first, widths })
}

/// The width of `letter` for size 1. A letter of width 0 is not in the font.
fn own_width(first: i64, widths: &[f32], letter: char) -> Option<f32> {
    let code = i64::from(win_ansi_byte(letter)?);
    let width = widths.get(usize::try_from(code - first).ok()?)?;
    (*width > 0.0).then_some(width / 1000.0)
}

/// Letters that change with their neighbours or stand on them (Arabic,
/// Hebrew, Indic, Thai, a free accent). This writer puts one letter after
/// the other, so it cannot draw them right.
fn needs_shaping(letter: char) -> bool {
    matches!(letter,
        '\u{0300}'..='\u{036f}'
        | '\u{0590}'..='\u{109f}'
        | '\u{1100}'..='\u{11ff}'
        | '\u{1780}'..='\u{18af}'
        | '\u{fb1d}'..='\u{fdff}'
        | '\u{fe00}'..='\u{fe2f}'
        | '\u{fe70}'..='\u{fefc}')
}
