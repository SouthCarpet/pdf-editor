// The fonts that the text tools offer (plan 177 A4 part F).
//
// A PDF from this app holds TrueType outlines (`font_embed`), so the list has
// only the families with a face that has such outlines and whose licence bits
// allow embedding and subsetting. `FontList::hidden_families` counts the
// installed families that are left out: PostScript outlines (`.otf` with a
// CFF table), old bitmap fonts (`.fon`), fonts with a restricted licence and
// damaged files.
//
// `is_standard_14` tells that a PDF names the font (Type1) and does not
// embed it. A save never changes the font: when the face is gone or cannot be
// embedded, the save gives `FontNotAvailable` with the name.

mod cache;
mod face;
mod system;
#[cfg(test)]
pub(crate) mod test_fonts;
#[cfg(test)]
#[path = "fonts_tests.rs"]
mod tests;

use std::sync::LazyLock;

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub use cache::{FontCache, FontSource, ListedFace, RegisteredFont};
pub(crate) use face::{has_glyph, postscript_name};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct SystemFont {
    pub family: String,
    pub postscript_name: String,
    /// "Regular" / "Bold" / "Italic" / "BoldItalic".
    pub style: String,
    /// CSS-style numeric weight, 100..900. 400 = regular, 700 = bold.
    pub weight: u16,
    pub italic: bool,
    pub monospace: bool,
    /// Absolute filesystem path of the font file (empty for Standard 14).
    pub file_path: String,
    /// The number of the face in its file: 0 for a `.ttf`, any face for a
    /// `.ttc`.
    pub face_index: u32,
    /// False for a font such as Wingdings, which has no letters. A list
    /// shows the name of such a family in another font.
    pub names_itself: bool,
    /// True for the 14 PDF native fonts; these never need embedding.
    pub is_standard_14: bool,
}

impl SystemFont {
    /// The file still has this face, and a PDF can hold it.
    pub fn check_file(&self) -> anyhow::Result<()> {
        let facts = face::read_facts(self.file_path.as_ref(), self.face_index, &self.family)?;
        anyhow::ensure!(
            facts.postscript_name == self.postscript_name,
            "the file has the face {} now",
            facts.postscript_name
        );
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct FontList {
    /// The Standard 14 fonts, then the installed faces by family. In a
    /// family the faces of normal width come before narrow and wide ones.
    pub fonts: Vec<SystemFont>,
    /// Installed families that a PDF from this app cannot hold.
    pub hidden_families: u32,
}

/// The font of a text item is not on this PC, or a PDF cannot hold it.
/// `AppError` makes `font_not_available` from it.
#[derive(Debug, Clone, PartialEq, Error)]
#[error("font not available: {font}")]
pub struct FontNotAvailable {
    /// The PostScript name that the item asks for.
    pub font: String,
}

/// The fonts of this PC, for every part of the app.
pub fn system_fonts() -> &'static FontCache {
    static FONTS: LazyLock<FontCache> = LazyLock::new(|| FontCache::new(system::WindowsFonts));
    &FONTS
}

/// Standard 14 PDF fonts. These are always renderable without embedding.
/// (family, postscript_name, style, weight, italic, monospace)
const STANDARD_14: &[(&str, &str, &str, u16, bool, bool)] = &[
    ("Helvetica", "Helvetica", "Regular", 400, false, false),
    ("Helvetica", "Helvetica-Bold", "Bold", 700, false, false),
    ("Helvetica", "Helvetica-Oblique", "Italic", 400, true, false),
    (
        "Helvetica",
        "Helvetica-BoldOblique",
        "BoldItalic",
        700,
        true,
        false,
    ),
    ("Times", "Times-Roman", "Regular", 400, false, false),
    ("Times", "Times-Bold", "Bold", 700, false, false),
    ("Times", "Times-Italic", "Italic", 400, true, false),
    ("Times", "Times-BoldItalic", "BoldItalic", 700, true, false),
    ("Courier", "Courier", "Regular", 400, false, true),
    ("Courier", "Courier-Bold", "Bold", 700, false, true),
    ("Courier", "Courier-Oblique", "Italic", 400, true, true),
    (
        "Courier",
        "Courier-BoldOblique",
        "BoldItalic",
        700,
        true,
        true,
    ),
    ("Symbol", "Symbol", "Regular", 400, false, false),
    ("ZapfDingbats", "ZapfDingbats", "Regular", 400, false, false),
];

fn standard_14_fonts() -> Vec<SystemFont> {
    STANDARD_14
        .iter()
        .map(
            |(family, ps, style, weight, italic, monospace)| SystemFont {
                family: (*family).to_string(),
                postscript_name: (*ps).to_string(),
                style: (*style).to_string(),
                weight: *weight,
                italic: *italic,
                monospace: *monospace,
                file_path: String::new(),
                face_index: 0,
                names_itself: !matches!(*family, "Symbol" | "ZapfDingbats"),
                is_standard_14: true,
            },
        )
        .collect()
}

/// The characters of `text` with no glyph, each one once, in the order of the
/// text. A line end needs no glyph.
pub(crate) fn distinct_missing(text: &str, has_glyph: impl Fn(char) -> bool) -> Vec<char> {
    let mut missing = Vec::new();
    for c in text.chars().filter(|c| !matches!(c, '\r' | '\n')) {
        if !has_glyph(c) && !missing.contains(&c) {
            missing.push(c);
        }
    }
    missing
}

/// True if `postscript_name` is one of the 14 native PDF fonts.
pub fn is_standard_14(postscript_name: &str) -> bool {
    STANDARD_14
        .iter()
        .any(|(_, ps, _, _, _, _)| *ps == postscript_name)
}
