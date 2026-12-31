//! Class test (plan 177 A6, controller call 6): a sentence of the app about a
//! failure is a key with values, never a text in one language.
//!
//! Class: each place of the live code that builds the free text of an error.
//! Those are the variants of `AppError` with a `detail`, and the messages of
//! `anyhow`. The list below is closed. A new place makes this test red: give a
//! `Reason` there, or add the place with the kind of its text.
//!
//! The scan is a text match for a line. It does not see a text that a helper
//! with another name builds, and it takes a pattern (`Internal { detail }`)
//! for a place when the pattern has no `..` and no `=>` on its line.
use super::Reason;
use crate::util::atomic_write_class_tests::{lines_with, live_sources, source_root};
use serde_json::Value;
use std::collections::BTreeMap;

/// The text comes from Windows, a library or an external program. It stands
/// behind a translated sentence.
const FOREIGN: &str = "foreign text";
/// A path, a code, a number or an address, with no word of the app.
const VALUE: &str = "value";
/// A fault of the program that no user can cause, or a text that goes to the
/// log. The text of `internal` says that it is for a report.
const FAULT: &str = "program fault";
/// The caller gives the user a key of its own for each of these texts.
const HIDDEN: &str = "the caller answers with its own key";

/// File, function, number of places, kind of their text.
const PLACES: &[(&str, &str, usize, &str)] = &[
    ("app_state.rs", "library", 1, FAULT),
    ("commands/certificates.rs", "sign_copy_cmd", 1, FAULT),
    ("commands/project_io.rs", "project_export", 1, FAULT),
    ("commands/signatures.rs", "io_failure", 1, FOREIGN),
    ("commands/signatures.rs", "internal", 1, FAULT),
    ("commands/tessdata.rs", "download_ocr_language", 1, FAULT),
    ("commands/update.rs", "internal", 1, FAULT),
    ("commands/update.rs", "not_stored", 1, FOREIGN),
    ("error.rs", "join", 1, FAULT),
    ("error.rs", "from", 2, FOREIGN),
    ("error.rs", "file_error", 1, FOREIGN),
    ("error.rs", "damaged_pdf", 1, FOREIGN),
    ("persistence/settings.rs", "write_stored", 2, FAULT),
    ("persistence/settings.rs", "change", 1, FAULT),
    ("persistence/settings.rs", "load_settings", 1, FAULT),
    ("persistence/settings.rs", "save_settings", 1, FAULT),
    ("pipeline/executor.rs", "find_node", 1, FAULT),
    ("services/annotations.rs", "validate_removals", 1, FAULT),
    ("services/annotations.rs", "saved_own_fields", 2, FAULT),
    ("services/annotations.rs", "saved_own_field", 2, FAULT),
    ("services/annotations.rs", "ensure_page_font", 1, FAULT),
    ("services/crop.rs", "auto_detect_bbox_from_image", 1, FAULT),
    // The number of the entry in the file that is wrong.
    ("services/tiff_pages.rs", "colour_table", 1, VALUE),
    ("services/tiff_pages.rs", "refuse_turned_bits", 1, VALUE),
    ("services/tiff_pages.rs", "small_numbers", 1, VALUE),
    ("services/flatten/check.rs", "check", 1, HIDDEN),
    ("services/flatten/check.rs", "nothing_is_left", 3, HIDDEN),
    ("services/flatten/check.rs", "wrong_item", 1, HIDDEN),
    ("services/flatten.rs", "copy_wrong", 1, HIDDEN),
    ("services/font_embed.rs", "new_from_path", 1, HIDDEN),
    ("services/font_embed.rs", "new_from_bytes", 1, HIDDEN),
    ("services/font_embed.rs", "face", 1, FAULT),
    ("services/font_embed.rs", "build_subset", 4, FAULT),
    ("services/font_embed.rs", "build_subset_long", 3, FAULT),
    ("services/font_embed.rs", "write_to_pdf", 1, FAULT),
    ("services/fonts/face.rs", "read_facts", 3, HIDDEN),
    ("services/fonts/face.rs", "check_outlines", 4, HIDDEN),
    ("services/fonts/face.rs", "open", 3, HIDDEN),
    ("services/fonts/face.rs", "range", 1, HIDDEN),
    ("services/fonts/system.rs", "listed", 1, FAULT),
    ("services/fonts/system.rs", "listed_faces", 1, FAULT),
    ("services/fonts/system.rs", "system_name", 1, FAULT),
    ("services/fonts.rs", "check_file", 1, HIDDEN),
    (
        "services/form_field_detection.rs",
        "page_without_annotations",
        1,
        FOREIGN,
    ),
    ("services/forms.rs", "set_form_values", 1, FAULT),
    (
        "services/ocr_edit.rs",
        "available_replacement_font_name",
        1,
        FAULT,
    ),
    ("services/ocr_engine.rs", "ocr_pdf_add_text_layer", 1, FAULT),
    (
        "services/ocr_geometry.rs",
        "add_page_font_resource",
        1,
        FAULT,
    ),
    ("services/pdf_guard.rs", "guard_path", 1, FOREIGN),
    ("services/pdf_renderer.rs", "render_page_to_png", 1, FAULT),
    ("services/pdf_renderer.rs", "render_page_to_jpeg", 1, FAULT),
    (
        "services/pdf_renderer.rs",
        "render_pages_to_jpegs",
        1,
        FAULT,
    ),
    ("services/rapidocr.rs", "recognize_sync", 2, FAULT),
    ("services/rapidocr.rs", "raster_open_error", 1, FOREIGN),
    ("services/rapidocr.rs", "detection_boxes", 4, FAULT),
    ("services/rapidocr.rs", "decode_ctc", 3, FAULT),
    ("services/stamp_pages.rs", "check", 1, VALUE),
    ("services/text_edit.rs", "replace_run", 1, FOREIGN),
    ("sidecars/manager.rs", "run_program", 2, FOREIGN),
    ("sidecars/smoke.rs", "run_qpdf_version", 2, FAULT),
    ("sidecars/soffice.rs", "libreoffice_missing", 1, VALUE),
    ("sidecars/tesseract.rs", "run", 1, FAULT),
    ("util/atomic_write.rs", "from", 1, FOREIGN),
    ("util/base_copies.rs", "delete_base_copy_in", 1, FAULT),
    ("util/paths.rs", "app_data_path", 1, FAULT),
    ("util/paths.rs", "app_data_dir", 1, FAULT),
    ("util/paths.rs", "work_dir", 1, FAULT),
    ("util/paths.rs", "base_copies_dir", 1, FAULT),
    ("util/paths.rs", "updates_dir_in", 1, FAULT),
    ("util/paths.rs", "real_local_app_data", 1, FAULT),
    ("util/paths.rs", "refuse_in_unit_test", 1, FAULT),
    ("util/work_dir.rs", "check_label", 1, FAULT),
    ("util/work_dir.rs", "not_a_work_file", 1, FAULT),
    ("util/work_dir.rs", "open_staged", 1, FAULT),
];

const FORMS: [&str; 14] = [
    "AppError::PdfCorrupted {",
    "AppError::SidecarFailed {",
    "AppError::InvalidArgument {",
    "AppError::IoError {",
    "AppError::Internal {",
    "AppError::LibreofficeMissing {",
    "Self::CopyWrong {",
    "rapid_error(",
    "copy_wrong(",
    "bail!(",
    "anyhow!(",
    "ensure!(",
    ".context(",
    ".with_context(",
];

/// A `Reason` or an `AppError` in place of a text.
const TYPED: [&str; 5] = [
    "Reason::",
    "pdf_part(",
    "not_a_pdf(",
    "locked_field(",
    "bail!(AppError::",
];

fn is_place(line: &str) -> bool {
    let is_pattern = line.contains("..") || line.contains("=>") || line.contains("fn ");
    let is_typed = TYPED.iter().any(|typed| line.contains(typed));
    !is_pattern && !is_typed && FORMS.iter().any(|form| line.contains(form))
}

fn found_places() -> BTreeMap<(String, String), usize> {
    let mut found = BTreeMap::new();
    for (file, source) in live_sources(&source_root()) {
        for place in lines_with(&file, &source, is_place) {
            *found.entry((file.clone(), place.function)).or_default() += 1;
        }
    }
    found
}

#[test]
fn no_text_of_the_app_reaches_the_user_in_one_language_only() {
    let listed = PLACES
        .iter()
        .map(|(file, function, count, _)| ((file.to_string(), function.to_string()), *count));
    let listed: BTreeMap<_, _> = listed.collect();
    let found = found_places();
    let new: Vec<_> = found
        .iter()
        .filter(|(place, count)| listed.get(*place) != Some(*count))
        .collect();
    let stale: Vec<_> = listed.keys().filter(|p| !found.contains_key(*p)).collect();
    assert!(
        new.is_empty() && stale.is_empty(),
        "give a Reason with a text in errors.json, or list the place with its kind.\n\
         new or another number: {new:#?}\nlisted and not there: {stale:#?}"
    );
}

fn catalog(language: &str) -> Value {
    let path = format!(
        "{}/../src/locales/{language}/errors.json",
        env!("CARGO_MANIFEST_DIR")
    );
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// The names between `{{` and `}}`.
fn placeholders(text: &str) -> Vec<&str> {
    let parts = text.split("{{").skip(1);
    parts.filter_map(|part| part.split("}}").next()).collect()
}

#[test]
fn each_reason_has_a_text_in_english_and_slovak_and_gives_its_values() {
    for language in ["en-GB", "sk"] {
        let texts = catalog(language);
        for (key, values) in Reason::ALL {
            let text = texts[*key].as_str().unwrap_or_default();
            assert!(!text.is_empty(), "{language} has no text for {key}");
            for name in placeholders(text) {
                assert!(values.contains(&name), "{language} {key} has no {name}");
            }
        }
    }
}

#[test]
fn a_reason_goes_through_anyhow_with_its_values() {
    use anyhow::Context;
    let reason = Reason::PageMissing { page: 9 };
    let failed: anyhow::Result<()> = Err(anyhow::Error::new(reason)).context("read the form");
    let error = super::AppError::from(failed.unwrap_err());
    let json = serde_json::to_value(&error).unwrap();
    assert_eq!(
        json,
        serde_json::json!({ "key": "page_missing", "data": { "page": 9 } })
    );
}

#[test]
fn a_damaged_pdf_and_an_error_of_windows_lose_the_words_of_the_app() {
    use anyhow::Context;
    let damaged: Result<(), _> = Err(lopdf::Error::NoOutline);
    let damaged = super::AppError::from(damaged.context("load PDF form").unwrap_err());
    assert_eq!(damaged.key(), "pdf_corrupted");
    assert_eq!(damaged.detail(), Some(lopdf::Error::NoOutline.to_string()));
    let refused: Result<(), _> = Err(std::io::Error::other("text of Windows"));
    let refused = super::AppError::from(refused.context("read a file").unwrap_err());
    assert_eq!(
        (refused.key(), refused.detail().unwrap().as_str()),
        ("io_error", "text of Windows")
    );
}
