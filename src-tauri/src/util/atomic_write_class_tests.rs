//! Plan 177 A1, task 1, and fix round 1, finding 1: the class test of the
//! writes into a path the user chose.
//!
//! Every `.rs` file under `src-tauri/src` is read as text. Each call of a
//! writer form fails the test, unless `ALLOWED` names it with a reason. The
//! forms (`WRITERS`):
//! - the lopdf writers `.save(`, `.save_to(`, `.save_modern(`,
//!   `.save_with_options(` (and `.save(` of an image);
//! - the file writers `fs::write(`, `fs::copy(`, `fs::rename(`,
//!   `File::create(`, `File::create_new(`, `File::options(`,
//!   `OpenOptions::new(` (std or tokio);
//! - a process start, `Command::new(`;
//! - each sidecar wrapper method that writes an output file
//!   (`SIDECAR_OUTPUTS`, for example `.compress(` or `.convert(`), when the
//!   call has arguments (`doc.compress()` of lopdf has none).
//!
//! An entry in `ALLOWED` may name only a write into an app-owned path (the
//! app data folder, the work folder, a `WorkFolder`) or a target that is no
//! file. A write into a user path goes through `util::atomic_write`
//! (`save_pdf`, `write_replace`, `copy_replace`, `WorkFolder::commit`),
//! whose own calls are not scanned.
//!
//! Fix round 2, finding 6: no tool stages into the OS temp folder. Every
//! output of an external program goes into a `WorkFolder` first, so no
//! entry names the OS temp folder, and
//! `no_live_code_asks_for_the_os_temp_folder` keeps the forms that ask for
//! it (`TEMP_FORMS`) out of live code.
//!
//! Skipped: `util/atomic_write.rs` (the owner), the `sidecars/` folder (it
//! defines the wrapper methods; `every_sidecar_wrapper_method_is_classified`
//! keeps that list closed), `*_tests.rs` files, the item after
//! `#[cfg(test)]` (or `#[cfg(all(test, ...))]`), and lines that start with
//! `//`. `scripts/list-pdf-writers.ps1` lists the same calls.
//!
//! Known false positives of this text match: a call inside a string literal
//! or a test helper outside a test item; such a call gets an entry with a
//! reason, code is never removed to pass. Known blind spots: a call split so
//! that the form and its `(` are on different lines, a writer reached
//! through an alias (`use std::fs::write as w`), and a `{` or `}` in a char
//! or string literal inside a `#[cfg(test)]` item (it moves the end of the
//! skipped item).

use std::path::Path;

const WRITERS: [&str; 14] = [
    ".save(",
    ".save_to(",
    ".save_modern(",
    ".save_with_options(",
    "fs::copy(",
    "fs::write(",
    "fs::rename(",
    "File::create(",
    "File::create_new(",
    "File::options(",
    "OpenOptions::new(",
    "Command::new(",
    // Not a writer by itself; listed so that a new direct sidecar spec
    // outside `sidecars/` shows up.
    "SidecarRunSpec {",
    "SidecarManager::new(",
];

/// The wrapper methods in `sidecars/` that write an output file. A call
/// site is a member when its parentheses are not empty.
const SIDECAR_OUTPUTS: [&str; 11] = [
    "compress",
    "convert_to_pdfa",
    "decrypt",
    "linearize",
    "flatten_annotations",
    "object_streams_generate",
    "clean_subset_fonts",
    "render_page_to_png",
    "convert_to_format",
    "convert",
    "convert_to_pdf",
];

/// The other public functions in `sidecars/`, with why they write no file
/// that a caller names.
const SIDECAR_NON_WRITERS: [(&str, &str); 13] = [
    ("new", "a constructor"),
    ("resolve_binary", "finds the binary path; reads only"),
    (
        "run",
        "SidecarManager::run; only the wrapper methods call it",
    ),
    ("extract_text", "mutool writes the text to stdout (-o -)"),
    ("dictionary_attack", "pdfcrack reads; it writes no file"),
    ("brute_force", "pdfcrack reads; it writes no file"),
    ("run_qpdf_version", "qpdf --version, stdout only"),
    ("libreoffice_missing", "builds an error value"),
    ("ocr_image", "tesseract writes to stdout"),
    ("ocr_image_with_hocr", "tesseract writes hOCR to stdout"),
    (
        "ocr_image_with_hocr_options",
        "tesseract writes hOCR to stdout",
    ),
    ("stderr_tail", "formats the stderr text of a run"),
    ("or_cancelled", "races a run against its cancellation token"),
];

/// The modules that own the class: their calls are the atomic path itself.
const ATOMIC_MODULE: &str = "util/atomic_write.rs";
const SIDECAR_FOLDER: &str = "sidecars/";

struct Allowed {
    file: &'static str,
    function: &'static str,
    call: &'static str,
    reason: &'static str,
}

/// Entry of `ALLOWED`. `call` is a part of the line text; the entry covers
/// each line of `function` in `file` that holds it.
const fn allow(
    file: &'static str,
    function: &'static str,
    call: &'static str,
    reason: &'static str,
) -> Allowed {
    Allowed {
        file,
        function,
        call,
        reason,
    }
}

const WORK_FOLDER: &str = "the tool writes into a WorkFolder in the app work folder; \
                           WorkFolder::commit puts the result into the user's path with copy_replace";
const RUN_SCRATCH: &str = "the pipeline step writes into the run's WorkFolder (ctx.scratch) in \
                           the app work folder; only run_save_node and copy_into reach a user \
                           path, through NodeCtx::put (an atomic replace)";
const CALLER_WORK_FOLDER: &str = "writes into the scratch folder that the caller gives; the \
                                  command gives a WorkFolder of the run";
const APP_DATA: &str = "writes into the app data folder (util::paths); not a user path";
const PINNED: &str = "opens a handle under a PinnedDir; callers pin only app-owned folders \
                      (the updates folder, the app data stores, the work folder)";

const ALLOWED: [Allowed; 49] = [
    allow(
        "app_state.rs",
        "new",
        "SidecarManager::new(",
        "builds the sidecar runner; writes no file",
    ),
    allow(
        "commands/compare.rs",
        "diff_pages",
        ".render_page_to_png(&",
        "renders into out_dir, the WorkFolder of the run (kept for the viewer, cleared by age)",
    ),
    allow(
        "commands/compare.rs",
        "write_diff_image",
        "diff_img.save(&diff_path)",
        "image::RgbaImage writes the diff PNG into the same WorkFolder",
    ),
    allow(
        "commands/compress.rs",
        "compress_pdf",
        ".compress(&input, &staged,",
        WORK_FOLDER,
    ),
    allow(
        "commands/convert_export.rs",
        "export_into",
        ".convert_to_format(input, &out,",
        WORK_FOLDER,
    ),
    allow(
        "commands/convert_export.rs",
        "export_into",
        ".convert(input, dir,",
        WORK_FOLDER,
    ),
    allow(
        "commands/convert_export.rs",
        "export_raster",
        ".convert_to_format(input, &pattern,",
        WORK_FOLDER,
    ),
    allow(
        "commands/convert_export.rs",
        "export_pdfa",
        ".convert(input, dir, lo_target,",
        WORK_FOLDER,
    ),
    allow(
        "commands/convert_export.rs",
        "export_pdfa",
        ".convert_to_pdfa(input, &gs_out,",
        WORK_FOLDER,
    ),
    allow(
        "commands/convert_import.rs",
        "office_to_pdf",
        ".convert_to_pdf(input, folder.path(),",
        WORK_FOLDER,
    ),
    allow(
        "commands/crop.rs",
        "detect_bbox",
        ".render_page_to_png(input, args.page_index, &png,",
        WORK_FOLDER,
    ),
    allow(
        "commands/meta.rs",
        "open_logs_folder",
        "Command::new(\"explorer\")",
        "opens Explorer on the logs folder; writes no file and is no sidecar",
    ),
    allow(
        "commands/ocr.rs",
        "recognize_page",
        ".render_page_to_png(",
        CALLER_WORK_FOLDER,
    ),
    allow(
        "commands/optimize.rs",
        "dry_run_content_stages",
        "(&current, &next,",
        WORK_FOLDER,
    ),
    allow(
        "commands/optimize.rs",
        "dry_run_structure_stages",
        "(&current, &next,",
        WORK_FOLDER,
    ),
    allow(
        "commands/optimize.rs",
        "prepare_optimized_pdf",
        "(&current, &next,",
        WORK_FOLDER,
    ),
    allow(
        "commands/optimize.rs",
        "optimize_pdfa",
        ".convert(input, scratch,",
        WORK_FOLDER,
    ),
    allow(
        "commands/optimize.rs",
        "optimize_pdfa",
        ".convert_to_pdfa(input, &gs_out,",
        WORK_FOLDER,
    ),
    allow(
        "commands/render.rs",
        "render_page_thumbnail",
        ".render_page_to_png(&source, page_index, &staged,",
        "renders into the staged file of a WorkFolder; render_cached then commits it into \
         the thumbnail cache (app data/thumbnails), not a user path",
    ),
    allow(
        "commands/signatures.rs",
        "save_index",
        "std::fs::write(&path, bytes)",
        APP_DATA,
    ),
    allow(
        "commands/signatures.rs",
        "create_from_bytes",
        "std::fs::write(&path, bytes)",
        APP_DATA,
    ),
    allow(
        "commands/tessdata.rs",
        "add_ocr_language",
        "std::fs::copy(&src, &dst)",
        APP_DATA,
    ),
    allow(
        "commands/unlock.rs",
        "unlock_pdf",
        ".decrypt(&input, &staged,",
        WORK_FOLDER,
    ),
    allow(
        "persistence/settings.rs",
        "save_settings",
        "tokio::fs::write(path, json)",
        APP_DATA,
    ),
    allow(
        "persistence/settings.rs",
        "drop_privacy_strict",
        "tokio::fs::write(path, json)",
        APP_DATA,
    ),
    allow(
        "pipeline/executor.rs",
        "move_result",
        "std::fs::rename(&path, &kept)",
        "moves a run result from the run's WorkFolder into the result WorkFolder; both are in \
         the app work folder",
    ),
    allow(
        "pipeline/executor.rs",
        "run_compress_node",
        ".compress(src, &dst,",
        RUN_SCRATCH,
    ),
    allow(
        "pipeline/executor.rs",
        "optimize_core_stages",
        "(&current, &next,",
        RUN_SCRATCH,
    ),
    allow(
        "pipeline/executor.rs",
        "optimize_pdfa_stage",
        ".convert(current, ctx.scratch,",
        RUN_SCRATCH,
    ),
    allow(
        "pipeline/executor.rs",
        "optimize_pdfa_stage",
        ".convert_to_pdfa(current, &gs_out,",
        RUN_SCRATCH,
    ),
    allow(
        "pipeline/executor.rs",
        "strip_pdf_entries",
        "doc.save(out)",
        RUN_SCRATCH,
    ),
    allow(
        "pipeline/executor.rs",
        "run_unlock_node",
        ".decrypt(src, &dst,",
        RUN_SCRATCH,
    ),
    allow(
        "pipeline/executor.rs",
        "convert_one",
        "tokio::fs::write(&out, text)",
        RUN_SCRATCH,
    ),
    allow(
        "pipeline/executor.rs",
        "convert_one",
        ".convert_to_format(src, &out,",
        RUN_SCRATCH,
    ),
    allow(
        "pipeline/executor.rs",
        "convert_one",
        ".convert(src, dir, target,",
        RUN_SCRATCH,
    ),
    allow(
        "pipeline/executor.rs",
        "convert_raster",
        ".convert_to_format(src, &pattern,",
        RUN_SCRATCH,
    ),
    allow(
        "pipeline/executor.rs",
        "convert_pdfa",
        ".convert(src, dir, lo_target,",
        RUN_SCRATCH,
    ),
    allow(
        "pipeline/executor.rs",
        "convert_pdfa",
        ".convert_to_pdfa(src, &gs_out,",
        RUN_SCRATCH,
    ),
    allow(
        "pipeline/executor.rs",
        "run_convert_import_node",
        ".convert(src, ctx.scratch,",
        RUN_SCRATCH,
    ),
    allow(
        "pipeline/executor.rs",
        "resolve_crop_box",
        ".render_page_to_png(",
        RUN_SCRATCH,
    ),
    allow(
        "pipeline/executor.rs",
        "write_crop_box",
        "doc.save(out)",
        RUN_SCRATCH,
    ),
    allow(
        "pipeline/executor.rs",
        "ocr_one",
        "std::fs::write(&txt, plain)",
        RUN_SCRATCH,
    ),
    allow(
        "services/form_field_detection.rs",
        "detect_scanned_form_fields",
        ".render_page_to_png(&printed_page,",
        CALLER_WORK_FOLDER,
    ),
    allow(
        "services/update_install.rs",
        "run_setup",
        "Command::new(path).spawn()",
        "starts the checked setup file; writes no file",
    ),
    allow(
        "util/crash_logger.rs",
        "write_crash_file",
        "File::create(&path)",
        "writes a crash file into the logs folder (app data); not a user path",
    ),
    allow(
        "util/pinned_dir.rs",
        "open_dir",
        "OpenOptions::new()",
        PINNED,
    ),
    allow(
        "util/pinned_dir.rs",
        "open_file",
        "OpenOptions::new()",
        "opens a file under a PinnedDir for reading only; writes no file",
    ),
    allow(
        "util/pinned_dir.rs",
        "delete_file",
        "OpenOptions::new()",
        PINNED,
    ),
    allow(
        "util/pinned_dir.rs",
        "create_file",
        "OpenOptions::new()",
        PINNED,
    ),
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
    lines_with(file, source, is_writer_line)
}

/// Each line of live code in `source` for which `is_member` holds.
fn lines_with(file: &str, source: &str, is_member: impl Fn(&str) -> bool) -> Vec<Writer> {
    let mut scanner = Scanner::default();
    let mut found = Vec::new();
    for (index, line) in source.lines().enumerate() {
        let live = scanner.is_live_code(line);
        if live && is_member(line) {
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

fn is_writer_line(line: &str) -> bool {
    WRITERS.iter().any(|writer| line.contains(writer)) || has_sidecar_output_call(line)
}

/// True when `line` calls a `SIDECAR_OUTPUTS` method with arguments:
/// `.convert(input, dir, ...)` is a member, `doc.compress()` is not.
fn has_sidecar_output_call(line: &str) -> bool {
    SIDECAR_OUTPUTS.iter().any(|method| {
        let call = format!(".{method}(");
        line.match_indices(&call)
            .any(|(at, _)| !line[at + call.len()..].starts_with(')'))
    })
}

fn source_root() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src")
}

fn all_writers() -> Vec<Writer> {
    let root = source_root();
    let mut found = Vec::new();
    for (relative, source) in live_sources(&root) {
        let owner = relative == ATOMIC_MODULE || relative.starts_with(SIDECAR_FOLDER);
        if !owner {
            found.extend(writers_in(&relative, &source));
        }
    }
    found
}

/// The path (from `root`, with `/`) and the text of each `.rs` file under
/// `root` that is no `*_tests.rs` file.
fn live_sources(root: &Path) -> Vec<(String, String)> {
    let mut sources = Vec::new();
    for entry in walkdir::WalkDir::new(root).sort_by_file_name() {
        let entry = entry.expect("walk src-tauri/src");
        let path = entry.path();
        let relative = path
            .strip_prefix(root)
            .expect("inside src")
            .to_string_lossy()
            .replace('\\', "/");
        if !relative.ends_with(".rs") || relative.ends_with("_tests.rs") {
            continue;
        }
        let source = std::fs::read_to_string(path).expect("read a source file");
        sources.push((relative, source));
    }
    sources
}

/// The forms that ask for the OS temp folder: the `tempfile` crate and
/// `std::env::temp_dir`.
const TEMP_FORMS: [&str; 5] = [
    "tempfile::",
    "tempdir(",
    "TempDir",
    "NamedTempFile",
    "temp_dir(",
];

/// The live code that may ask for the OS temp folder, with the reason. A
/// place that holds document content is never a member.
const TEMP_ALLOWED: [Allowed; 1] = [allow(
    "commands/update.rs",
    "download_update",
    "&std::env::temp_dir(),",
    "the download folder of an app update (a setup file, no document content)",
)];

/// Each line of live code that holds a `TEMP_FORMS` form.
fn temp_folder_uses() -> Vec<Writer> {
    let root = source_root();
    let mut found = Vec::new();
    for (relative, source) in live_sources(&root) {
        found.extend(lines_with(&relative, &source, |line| {
            TEMP_FORMS.iter().any(|form| line.contains(form))
        }));
    }
    found
}

/// Fix round 2, finding 6: a stage file of a tool is in the app work folder,
/// never in the OS temp folder. A known false positive of this text match
/// is a form inside a string literal; such a line gets an entry in
/// `TEMP_ALLOWED` with a reason, code is never removed to pass.
#[test]
fn no_live_code_asks_for_the_os_temp_folder() {
    let unexpected: Vec<Writer> = temp_folder_uses()
        .into_iter()
        .filter(|found| !TEMP_ALLOWED.iter().any(|entry| entry.covers(found)))
        .collect();

    assert!(
        unexpected.is_empty(),
        "stage these in a WorkFolder (AppState::work_folder), not in the OS temp folder: \
         {unexpected:#?}"
    );
}

/// A stale entry would let a later use with the same text pass unseen.
#[test]
fn every_temp_allow_entry_matches_a_line() {
    let found = temp_folder_uses();
    let stale: Vec<&str> = TEMP_ALLOWED
        .iter()
        .filter(|entry| !found.iter().any(|line| entry.covers(line)))
        .map(|entry| entry.call)
        .collect();

    assert!(stale.is_empty(), "entries with no line: {stale:?}");
}

#[test]
fn scanner_finds_each_temp_folder_form() {
    let source = "fn stage() {\n\
                  \x20   let a = tempfile::tempdir()?;\n\
                  \x20   let b = tempdir()?;\n\
                  \x20   let c = TempDir::new()?;\n\
                  \x20   let d = NamedTempFile::new()?;\n\
                  \x20   let e = std::env::temp_dir();\n\
                  \x20   let f = state.work_folder(\"optimize\")?;\n\
                  \x20   // tempfile::tempdir() in a comment\n\
                  }\n\
                  #[cfg(test)]\n\
                  mod tests {\n\
                  \x20   fn fixture() { let g = tempfile::tempdir().unwrap(); }\n\
                  }\n";

    let lines: Vec<usize> = lines_with("x.rs", source, |line| {
        TEMP_FORMS.iter().any(|form| line.contains(form))
    })
    .iter()
    .map(|found| found.line)
    .collect();

    assert_eq!(lines, vec![2, 3, 4, 5, 6]);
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
    let stale: Vec<String> = ALLOWED
        .iter()
        .filter(|entry| !found.iter().any(|writer| entry.covers(writer)))
        .map(|entry| format!("{} {} {}", entry.file, entry.function, entry.call))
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
                  \x20   std::fs::rename(j, k)?;\n\
                  \x20   let f = std::fs::File::create(l)?;\n\
                  \x20   let g = std::fs::File::create_new(m)?;\n\
                  \x20   let h = std::fs::File::options().write(true).open(n)?;\n\
                  \x20   let i = std::fs::OpenOptions::new().write(true).open(o)?;\n\
                  \x20   std::process::Command::new(p).spawn()?;\n\
                  \x20   doc.compress();\n\
                  \x20   state.gs.compress(&input, &output, preset, None).await?;\n\
                  \x20   state\n\
                  \x20       .soffice\n\
                  \x20       .convert(input, dir, \"pdf\", None)\n\
                  \x20       .await?;\n\
                  \x20   mupdf.render_page_to_png(&q, 0, &r, 150, None).await?;\n\
                  }\n";

    let lines: Vec<usize> = writers_in("x.rs", source).iter().map(|w| w.line).collect();

    assert_eq!(
        lines,
        vec![2, 3, 4, 5, 6, 7, 8, 10, 11, 12, 13, 14, 15, 17, 20, 22]
    );
}

/// The wrapper methods of `sidecars/` form a closed list: a new public
/// function there fails this test until it is sorted into
/// `SIDECAR_OUTPUTS` (its call sites are then scanned) or
/// `SIDECAR_NON_WRITERS` (with the reason it writes no file).
#[test]
fn every_sidecar_wrapper_method_is_classified() {
    let folder = source_root().join("sidecars");
    let mut unknown = Vec::new();
    for entry in std::fs::read_dir(&folder).expect("list sidecars") {
        let path = entry.expect("sidecars entry").path();
        let source = std::fs::read_to_string(&path).expect("read a sidecar file");
        for line in source.lines().map(str::trim) {
            let Some(name) = public_function_name(line) else {
                continue;
            };
            let known = SIDECAR_OUTPUTS.contains(&name)
                || SIDECAR_NON_WRITERS.iter().any(|(known, _)| *known == name);
            if !known {
                unknown.push(format!("{}: {name}", path.display()));
            }
        }
    }
    assert!(
        unknown.is_empty(),
        "sort these into SIDECAR_OUTPUTS or SIDECAR_NON_WRITERS: {unknown:#?}"
    );
}

/// `name` of `pub fn name(`, `pub async fn name(` or the `pub(crate)`
/// forms.
fn public_function_name(trimmed: &str) -> Option<&str> {
    let rest = [
        "pub async fn ",
        "pub fn ",
        "pub(crate) async fn ",
        "pub(crate) fn ",
    ]
    .iter()
    .find_map(|prefix| trimmed.strip_prefix(prefix))?;
    let end = rest.find(|c: char| !(c.is_alphanumeric() || c == '_'))?;
    (end > 0).then(|| &rest[..end])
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
