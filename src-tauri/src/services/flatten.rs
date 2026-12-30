//! "Save to send" (plan 177 A5 part F): a copy of a document in which the
//! annotations and the form fields are part of the page.
//!
//! mutool does the work (`bake`, controller call 12). A probe of 2026-12-27
//! showed what it gets wrong, so the app works before and after it:
//!
//! 1. `prepare` takes out what must not go into the page (hidden items, empty
//!    signature fields, notes when the user wants that) and writes the look
//!    of the text fields (`services/field_look.rs` says why).
//! 2. mutool draws the items into the pages.
//! 3. `finish` repairs what mutool leaves out (the layer of an item, an item
//!    that does not turn with its page) and removes the form and the old
//!    objects, so that no value and no note text stays in the file.
//! 4. `check` reads the finished file again. The report comes from the file
//!    before and the file after, never from what the steps say they did.
//!
//! The caller (`commands/flatten.rs`) runs the steps in a work folder, so a
//! step that fails or is cancelled leaves no file. "Flatten annotations" of
//! Optimize and of the Pipeline runs the same steps, and there the form can
//! stay (`Wishes::fields_stay`).
mod blend;
mod check;
mod draw;
mod fields;
mod finish;
mod items;
mod looks;
#[cfg(test)]
pub(crate) mod paper_tests;
mod prepare;

use crate::error::{AppError, AppResult};
use serde::{Deserialize, Serialize};
use std::path::Path;
use thiserror::Error;

pub use check::missing_values;
pub use fields::has_form;
pub use looks::{asks_for_looks, write_form_looks, write_missing_looks};
pub(crate) use prepare::page_turn;
pub use prepare::{check_source, prepare, FieldValue, Prepared};

/// What the user chose for the copy.
#[derive(Debug, Clone, Copy, Default)]
pub struct Wishes {
    /// Leave the notes out of the copy.
    pub without_notes: bool,
    /// The user knows that the copy has no digital signature.
    pub signature_may_go: bool,
    /// The form fields stay fields, each as it is. Only the other items go
    /// into the page.
    pub fields_stay: bool,
}

/// What the copy holds and what it lost, counted in the file before and in
/// the finished file.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct FlattenReport {
    /// The items that are part of the page now, by kind.
    pub items: Vec<ItemCount>,
    /// The form fields whose look is part of the page now.
    pub form_fields: u32,
    /// Links stay links.
    pub links: u32,
    /// All layers of the file, and those that a reader does not show.
    pub layers: u32,
    pub hidden_layers: u32,
    /// The notes and comments whose text is not in the copy.
    pub notes: Vec<NoteText>,
    /// The notes that the user left out.
    pub notes_left_out: u32,
    /// The items that the document does not show; they are not in the copy.
    pub hidden_items: u32,
    /// The items with nothing to see; they are not in the copy.
    pub empty_items: u32,
    /// The items that did not print before and that print now.
    pub prints_now: u32,
    pub signatures: u32,
    pub empty_signature_fields: u32,
    /// Files in the document that an item held. They are not in the copy.
    pub attached_files: u32,
    /// The names of the fields whose box is too small for their text.
    pub cut_fields: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct ItemCount {
    pub kind: ItemKind,
    pub count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct NoteText {
    /// From 1.
    pub page: u32,
    /// The first `NOTE_LETTERS` letters.
    pub text: String,
}

const NOTE_LETTERS: usize = 80;

/// The kinds that the list names.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, specta::Type,
)]
#[serde(rename_all = "snake_case")]
pub enum ItemKind {
    TextBox,
    Highlight,
    Underline,
    StrikeOut,
    Squiggly,
    Drawing,
    Line,
    Rectangle,
    Ellipse,
    Polygon,
    Polyline,
    /// Stamps, pictures and picture signatures.
    Stamp,
    Note,
    Caret,
    AttachedFile,
    /// The mark of a planned redaction. The text under it stays in the file.
    RedactionMark,
    Other,
}

/// Why there is no copy. Each one has its own key.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum FlattenProblem {
    /// A form field has letters that no font can draw.
    #[error("flat_text_lost: page {page}: {field}")]
    TextLost {
        field: String,
        page: u32,
        letters: String,
    },
    /// The finished copy is not what it must be.
    #[error("flat_copy_wrong: {detail}")]
    CopyWrong { detail: String },
    /// The document has a digital signature and nobody agreed to lose it.
    #[error("flat_signed")]
    Signed,
    /// A password or a permission protects the document.
    #[error("flat_protected")]
    Protected,
    /// The chosen name is a file that the app has open.
    #[error("flat_target_open")]
    TargetOpen,
}

impl FlattenProblem {
    fn copy_wrong(detail: impl Into<String>) -> AppError {
        Self::CopyWrong {
            detail: detail.into(),
        }
        .into()
    }
}

/// True when a password or a permission protects the file. lopdf opens a
/// file with an empty password by itself, so both questions are needed.
pub fn is_protected(path: &Path) -> AppResult<bool> {
    match crate::services::pdf_guard::load_guarded(path) {
        Ok(doc) => Ok(crate::services::pdf_guard::has_lock(&doc)),
        Err(lopdf::Error::InvalidPassword | lopdf::Error::Decryption(_)) => Ok(true),
        Err(error) => Err(AppError::pdf_load(error)),
    }
}

/// Turns the file that mutool wrote into the finished copy and gives the
/// report. An error means that the copy must not reach the user.
pub fn finish(baked: &Path, finished: &Path, prepared: &Prepared) -> AppResult<FlattenReport> {
    finish::finish(baked, finished, prepared)?;
    check::check(finished, prepared)
}
