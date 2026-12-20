//! Plan 177 A1, task 1: the class test of the atomic save.
//!
//! Every `.rs` file under `src-tauri/src` is read as text. A call of a
//! lopdf writer (`.save(`, `.save_to(`, `.save_modern(`,
//! `.save_with_options(`), of `fs::copy(` or of `fs::write(` (std or
//! tokio) outside `util/atomic_write.rs` fails the test, unless `ALLOWED`
//! names it with a reason. Skipped: `*_tests.rs` files, the item after
//! `#[cfg(test)]` (or `#[cfg(all(test, ...))]`), and lines that start with
//! `//`. `scripts/list-pdf-writers.ps1` lists the same calls.
//!
//! Known false positives of this text match: `.save(` of an image type, a
//! `fs::write(` of text or JSON, and a call inside a string literal. Such a
//! call goes on the allow list with a reason; code is never removed to
//! pass. Known blind spot: a `{` or `}` in a char or string literal inside
//! a `#[cfg(test)]` item moves the end of the skipped item.

use std::path::Path;

const WRITERS: [&str; 6] = [
    ".save(",
    ".save_to(",
    ".save_modern(",
    ".save_with_options(",
    "fs::copy(",
    "fs::write(",
];

/// The module that owns the class: its calls are the atomic path itself.
const ATOMIC_MODULE: &str = "util/atomic_write.rs";

struct Allowed {
    file: &'static str,
    function: &'static str,
    call: &'static str,
    reason: &'static str,
}

const ALLOWED: [Allowed; 16] = [
    Allowed {
        file: "commands/convert_export.rs",
        function: "convert_pdf_export_cmd",
        call: "tokio::fs::write(&out, text)",
        reason: "writes the plain-text export (.txt) that the user asked for; not a PDF",
    },
    Allowed {
        file: "commands/ocr.rs",
        function: "write_ocr_outputs",
        call: "std::fs::write(&txt_path, plain_text)",
        reason: "writes the OCR text file (.txt) beside the output; not a PDF",
    },
    Allowed {
        file: "commands/project_io.rs",
        function: "project_export",
        call: "tokio::fs::write(&output_path, bytes)",
        reason: "writes a project export as JSON; not a PDF",
    },
    Allowed {
        file: "commands/signatures.rs",
        function: "save_index",
        call: "std::fs::write(&path, bytes)",
        reason: "writes the signature index (JSON) in the app data folder; not a PDF, not a user path",
    },
    Allowed {
        file: "commands/signatures.rs",
        function: "create_from_bytes",
        call: "std::fs::write(&path, bytes)",
        reason: "writes a signature image (PNG) in the app data folder; not a PDF, not a user path",
    },
    Allowed {
        file: "persistence/settings.rs",
        function: "save_settings",
        call: "tokio::fs::write(path, json)",
        reason: "writes settings.json in the app data folder; not a PDF, not a user path",
    },
    Allowed {
        file: "persistence/settings.rs",
        function: "drop_privacy_strict",
        call: "tokio::fs::write(path, json)",
        reason: "rewrites settings.json in the app data folder; not a PDF, not a user path",
    },
    Allowed {
        file: "pipeline/executor.rs",
        function: "convert_one",
        call: "tokio::fs::write(&out, text)",
        reason: "the pipeline export step writes a plain-text file (.txt); not a PDF",
    },
    Allowed {
        file: "pipeline/executor.rs",
        function: "ocr_one",
        call: "std::fs::write(&txt, plain)",
        reason: "the pipeline OCR step writes a .txt into the run's scratch folder; not a PDF, not a user path",
    },
    Allowed {
        file: "commands/compare.rs",
        function: "compare_visual_cmd",
        call: ".save(&diff_path_for_thread)",
        reason: "image::RgbaImage writes a PNG of the visual diff into the compare output folder; not a PDF",
    },
    Allowed {
        file: "services/diff_engine.rs",
        function: "visual_diff_pdfs",
        call: "diff_img.save(&diff_path)",
        reason: "image::RgbaImage writes a PNG of the page diff; not a PDF",
    },
    Allowed {
        file: "commands/tessdata.rs",
        function: "add_ocr_language",
        call: "std::fs::copy(&src, &dst)",
        reason: "copies an OCR language model into the app data folder (paths::tessdata_extra_dir); not a user path",
    },
    Allowed {
        file: "pipeline/executor.rs",
        function: "materialize_final",
        call: "std::fs::copy(src, &dst)",
        reason: "moves the run results out of the run's scratch folder into a folder under std::env::temp_dir(); not a user path",
    },
    Allowed {
        file: "pipeline/executor.rs",
        function: "strip_pdf_entries",
        call: "doc.save(out)",
        reason: "the pipeline strip step writes ctx.scratch_pdf(), a file in the run's scratch folder; not a user path",
    },
    Allowed {
        file: "pipeline/executor.rs",
        function: "write_crop_box",
        call: "doc.save(out)",
        reason: "the pipeline crop step writes ctx.scratch_pdf(), a file in the run's scratch folder; not a user path",
    },
    Allowed {
        file: "pipeline/executor.rs",
        function: "run_save_node",
        call: "std::fs::copy(src, &dst)",
        reason: "OPEN LIMIT: the pipeline Save node copies a result into the folder the user chose (a user path), \
                 but pipeline/executor.rs is not in the A1 file list; change it to atomic_write::copy_replace \
                 when the plan allows that file",
    },
];

#[derive(Debug, Clone, PartialEq, Eq)]
struct Writer {
    file: String,
    line: usize,
    function: String,
    text: String,
}

impl Writer {
    fn is_allowed(&self) -> bool {
        ALLOWED.iter().any(|entry| entry.covers(self))
    }
}

impl Allowed {
    fn covers(&self, writer: &Writer) -> bool {
        writer.file == self.file
            && writer.function == self.function
            && writer.text.contains(self.call)
    }
}

/// The item after a test attribute, until its braces close (or its `;`
/// when it has no body).
#[derive(Default)]
struct TestItem {
    depth: i32,
    opened: bool,
}

impl TestItem {
    /// Feeds one line of the item; true when the item ends on it.
    fn ends_on(&mut self, line: &str) -> bool {
        let opens = line.matches('{').count() as i32;
        let closes = line.matches('}').count() as i32;
        self.depth += opens - closes;
        self.opened |= opens > 0;
        if self.opened {
            self.depth <= 0
        } else {
            line.trim_end().ends_with(';')
        }
    }
}

#[derive(Default)]
struct Scanner {
    test_item: Option<TestItem>,
    function: String,
}

impl Scanner {
    /// True when `line` is code outside a test item and not a comment.
    fn is_live_code(&mut self, line: &str) -> bool {
        let trimmed = line.trim();
        if let Some(item) = self.test_item.as_mut() {
            if item.ends_on(line) {
                self.test_item = None;
            }
            return false;
        }
        if let Some(rest) = after_test_attribute(trimmed) {
            let mut item = TestItem::default();
            if rest.is_empty() || !item.ends_on(rest) {
                self.test_item = Some(item);
            }
            return false;
        }
        if trimmed.starts_with("//") {
            return false;
        }
        if let Some(name) = function_name(trimmed) {
            self.function = name.to_string();
        }
        true
    }
}

/// The text after `#[cfg(test)]` or `#[cfg(all(test, ...))]`, or `None`
/// when the line is no test attribute.
fn after_test_attribute(trimmed: &str) -> Option<&str> {
    let rest = trimmed.strip_prefix("#[cfg(")?;
    let rest = rest.strip_prefix("all(").unwrap_or(rest);
    let after = rest.strip_prefix("test")?;
    if !(after.starts_with(',') || after.starts_with(')')) {
        return None;
    }
    let end = trimmed.find(']')?;
    Some(trimmed[end + 1..].trim())
}

/// The name in `fn name(` or `fn name<`, wherever `fn ` starts a word.
fn function_name(trimmed: &str) -> Option<&str> {
    let start = trimmed
        .match_indices("fn ")
        .find(|(index, _)| *index == 0 || trimmed.as_bytes()[index - 1] == b' ')?
        .0;
    let rest = &trimmed[start + 3..];
    let end = rest.find(|c: char| !(c.is_alphanumeric() || c == '_'))?;
    (end > 0).then(|| &rest[..end])
}

fn writers_in(file: &str, source: &str) -> Vec<Writer> {
    let mut scanner = Scanner::default();
    let mut found = Vec::new();
    for (index, line) in source.lines().enumerate() {
        let live = scanner.is_live_code(line);
        if live && WRITERS.iter().any(|writer| line.contains(writer)) {
            found.push(Writer {
                file: file.to_string(),
                line: index + 1,
                function: scanner.function.clone(),
                text: line.trim().to_string(),
            });
        }
    }
    found
}

fn source_root() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src")
}

fn all_writers() -> Vec<Writer> {
    let root = source_root();
    let mut found = Vec::new();
    for entry in walkdir::WalkDir::new(&root).sort_by_file_name() {
        let entry = entry.expect("walk src-tauri/src");
        let path = entry.path();
        let relative = path
            .strip_prefix(&root)
            .expect("inside src")
            .to_string_lossy()
            .replace('\\', "/");
        let is_rust = relative.ends_with(".rs");
        if !is_rust || relative.ends_with("_tests.rs") || relative == ATOMIC_MODULE {
            continue;
        }
        let source = std::fs::read_to_string(path).expect("read a source file");
        found.extend(writers_in(&relative, &source));
    }
    found
}

#[test]
fn no_direct_pdf_save_outside_atomic_write() {
    let unexpected: Vec<Writer> = all_writers()
        .into_iter()
        .filter(|writer| !writer.is_allowed())
        .collect();

    assert!(
        unexpected.is_empty(),
        "write these through util::atomic_write (save_pdf, copy_replace) or add an \
         allow-list entry with a reason: {unexpected:#?}"
    );
}

/// A stale entry would let a later call with the same text pass unseen.
#[test]
fn every_allow_list_entry_matches_a_call() {
    let found = all_writers();
    let stale: Vec<&str> = ALLOWED
        .iter()
        .filter(|entry| !found.iter().any(|writer| entry.covers(writer)))
        .map(|entry| entry.reason)
        .collect();

    assert!(
        stale.is_empty(),
        "allow-list entries with no call: {stale:#?}"
    );
}

#[test]
fn every_allow_list_entry_has_a_reason() {
    let missing: Vec<&str> = ALLOWED
        .iter()
        .filter(|entry| entry.reason.trim().is_empty())
        .map(|entry| entry.call)
        .collect();

    assert!(missing.is_empty(), "entries with no reason: {missing:?}");
}

#[test]
fn scanner_finds_each_writer_form() {
    let source = "fn write_all(doc: &mut Document) {\n\
                  \x20   doc.save(a)?;\n\
                  \x20   doc.save_to(&mut b)?;\n\
                  \x20   doc.save_modern(&mut c)?;\n\
                  \x20   doc.save_with_options(&mut d, options)?;\n\
                  \x20   std::fs::copy(e, f)?;\n\
                  \x20   tokio::fs::copy(g, h).await?;\n\
                  \x20   std::fs::write(i, bytes)?;\n\
                  \x20   let unrelated = doc.page_count();\n\
                  }\n";

    let lines: Vec<usize> = writers_in("x.rs", source).iter().map(|w| w.line).collect();

    assert_eq!(lines, vec![2, 3, 4, 5, 6, 7, 8]);
}

#[test]
fn scanner_skips_test_items_and_comments() {
    let source = "fn live() {\n\
                  \x20   // doc.save(comment)?;\n\
                  \x20   doc.save(kept)?;\n\
                  }\n\
                  #[cfg(test)]\n\
                  mod tests {\n\
                  \x20   fn fixture() { doc.save(skipped)?; }\n\
                  }\n\
                  #[cfg(test)] use crate::skipped_import;\n\
                  #[cfg(all(test, windows))]\n\
                  fn windows_fixture() {\n\
                  \x20   std::fs::copy(skipped, too)?;\n\
                  }\n\
                  fn after() {\n\
                  \x20   std::fs::copy(also, kept)?;\n\
                  }\n";

    let found: Vec<(usize, String)> = writers_in("x.rs", source)
        .into_iter()
        .map(|writer| (writer.line, writer.function))
        .collect();

    assert_eq!(
        found,
        vec![(3, "live".to_string()), (15, "after".to_string())]
    );
}
