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
const SIDECAR_OUTPUTS: [&str; 12] = [
    "compress",
    "convert_to_pdfa",
    "decrypt",
    "linearize",
    "flatten_annotations",
    "bake",
    "object_streams_generate",
    "clean_subset_fonts",
    "render_page_to_png",
    "convert_to_format",
    "convert",
    "convert_to_pdf",
];

/// The other public functions in `sidecars/`, with why they write no file
/// that a caller names.
const SIDECAR_NON_WRITERS: [(&str, &str); 15] = [
    ("new", "a constructor"),
    ("resolve_binary", "finds the binary path; reads only"),
    (
        "run",
        "SidecarManager::run; only the wrapper methods call it",
    ),
    ("extract_text", "mutool writes the text to stdout (-o -)"),
    (
        "text_with_hidden_parts",
        "mutool writes the text to stdout (-o -)",
    ),
    ("dictionary_attack", "pdfcrack reads; it writes no file"),
    ("brute_force", "pdfcrack reads; it writes no file"),
    ("run_qpdf_version", "qpdf --version, stdout only"),
    ("libreoffice_missing", "builds an error value"),
    ("is_installed", "looks for LibreOffice; reads only"),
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
        "commands/flatten.rs",
        "make",
        ".bake(&prepared_file, &baked,",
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
        "commands/unlock.rs",
        "unlock_pdf",
        ".decrypt(&input, &staged,",
        WORK_FOLDER,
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
        "services/libreoffice_install.rs",
        "run_hidden",
        "Command::new(program)",
        "starts winget after a click on Install, as the setup does; writes no file and is no \
         sidecar",
    ),
    allow(
        "services/pades/append.rs",
        "prepare",
        ".save_to(&mut file)",
        "writes the update into a Vec in memory; sign_at puts the file at the user's path with \
         write_replace",
    ),
    allow(
        "services/pades/form_looks.rs",
        "written",
        ".save_to(&mut drawn)",
        "writes the form with its looks into a Vec in memory, which the signature then goes after",
    ),
    allow(
        "services/update_install.rs",
        "setup_command",
        "Command::new(path)",
        "starts the checked setup file; writes no file",
    ),
    allow(
        "util/same_file.rs",
        "open",
        "OpenOptions::new()",
        "opens only the facts of a file (no access right); writes no file",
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
        "open_to_delete",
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
    "clear_old_installers",
    "&std::env::temp_dir(),",
    "removes the download folders of version 1.1.0; writes nothing there",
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

/// Plan 177 A1, fix round 2, finding 3. The names that the code gives to
/// an error value.
const ERROR_NAMES: [&str; 6] = ["e", "error", "err", "refused", "failure", "lo_err"];

/// The forms that drop an error value and put a fixed one in its place.
const DROPS_ERROR: [&str; 2] = ["map_err(|_|", "Err(_) =>"];

/// The forms that put the error `name` into a text: as a string, or inside
/// a `format!` (plain, alternate and the two Debug forms).
fn error_text_forms(name: &str) -> [String; 5] {
    [
        format!("{name}.to_string()"),
        format!("{{{name}}}"),
        format!("{{{name}:#}}"),
        format!("{{{name}:?}}"),
        format!("{{{name}:#?}}"),
    ]
}

/// The calls that keep the cause of an I/O error (`error.rs`). A text that
/// is made in the two lines after such a call is the text for an error with
/// no cause that the UI names.
const KEEPS_CAUSE: [&str; 3] = ["io_cause(", "named_cause(", "io_failure("];

/// The two modules of the cause funnel. Their texts are the last step for an
/// error that has no cause that the UI names.
const CAUSE_FUNNEL: [&str; 2] = ["error.rs", ATOMIC_MODULE];

/// Files whose errors go to the UI by another typed route, or to no UI.
const OTHER_ERROR_ROUTES: [(&str, &str); 5] = [
    (
        "main.rs",
        "start messages on stderr before the log exists; they do not go to the UI",
    ),
    (
        "services/release_check.rs",
        "HTTP errors of the update check; no file of the user is read or written",
    ),
    (
        "services/update_cleanup.rs",
        "the start cleanup of old setups; its text goes to the log, not to the UI",
    ),
    (
        "services/update_install.rs",
        "the update download has its own typed status (UpdateInstallStatus, with \
         DiskError), and the text is a second field",
    ),
    (
        "util/uninstall_data.rs",
        "the helper of the uninstaller; its text goes to the uninstall log, not to the UI",
    ),
];

const LOG_TEXT: &str = "the text goes to the log, not to the UI";
const IN_MEMORY: &str = "the step works on data in memory (parse, encode, PDF structure, \
     pipeline shape, lock, time limit or task join) and reads or writes no file, so it has no \
     file error to lose";
const APP_RESOURCE: &str = "an app resource (a model file, an app data path or a helper \
     process), not a document of the user; the text is the detail of its own key";
const DEFAULT_VALUE: &str = "the code goes on with an empty value in place of a part of the \
     loaded PDF that it cannot read from memory; no error goes to the UI";
const FALLBACK_TOOL: &str = "LibreOffice failed, so Ghostscript does the step; a failure of \
     Ghostscript goes on with its own key";
const NOT_AN_ERROR: &str = "a value with the name of an error form, not an error";
const NOTICE_TEXT: &str = "the notice of an OCR engine change; the run goes on with the other \
     engine and has no failed read or save";

/// The live lines that may put an error into a text, with the reason. A
/// line that turns a read error or a save error of a document into a text
/// is never a member: it goes through `AppError::io_cause`.
const ERROR_TEXT_ALLOWED: [Allowed; 77] = [
    allow(
        "commands/certificates.rs",
        "sign_copy_cmd",
        "detail: error.to_string()",
        "the window of the app has no handle; no file is read or written here",
    ),
    allow("commands/meta.rs", "open_logs_folder", "spawn explorer", APP_RESOURCE),
    allow(
        "commands/ocr.rs",
        "recognize_with_fallback",
        "retrying the document with Tesseract",
        LOG_TEXT,
    ),
    allow(
        "commands/ocr.rs",
        "recognize_with_fallback",
        "Tesseract was used for this document",
        NOTICE_TEXT,
    ),
    allow("commands/ocr.rs", "scan_ocr_cache", "OCR cache read failed", LOG_TEXT),
    allow("commands/ocr.rs", "recognize_page", "OCR cache write failed", LOG_TEXT),
    allow("commands/ocr.rs", "load_ocr_subsetter", "could not load OCR font", LOG_TEXT),
    allow("commands/ocr.rs", "append_ocr_overlay", "Err(_) => Vec::new()", DEFAULT_VALUE),
    allow("commands/ocr.rs", "pick_ocr_font", "could not read the font list", LOG_TEXT),
    allow("commands/ocr_edit.rs", "cache_row_removed", "its cache row stays", LOG_TEXT),
    allow("commands/project_io.rs", "project_export", "e.to_string()", IN_MEMORY),
    allow("commands/project_io.rs", "project_import", "e.to_string()", IN_MEMORY),
    allow(
        "commands/signatures.rs",
        "signature_directory",
        "could not resolve app data directory",
        APP_RESOURCE,
    ),
    allow("commands/signatures.rs", "load_index", "map_err(|_| AppError::LibraryDamaged)", IN_MEMORY),
    allow("commands/signatures.rs", "save_index", "could not encode signature index", IN_MEMORY),
    allow(
        "commands/unlock.rs",
        "detect_pdf_encryption",
        "e.to_string().to_lowercase()",
        "reads the text to learn that the PDF needs a password; the error itself goes on through \
         AppError::pdf_load, which keeps the cause",
    ),
    allow("commands/tessdata.rs", "remember_source", "could not store the source", LOG_TEXT),
    allow("commands/update.rs", "internal", "error.to_string()", APP_RESOURCE),
    allow("commands/update.rs", "no_updates_dir", "format!(\"{error:#}\")", APP_RESOURCE),
    allow("commands/update.rs", "clear_old_installers", "could not open the updates folder", LOG_TEXT),
    allow("commands/workspace.rs", "clear_work_dir", "format!(\"{error:#}\")", LOG_TEXT),
    allow("commands/workspace.rs", "clear_work_dir", "e.to_string()", LOG_TEXT),
    allow("commands/workspace.rs", "clear_work_dir", "could not clear the work folder", LOG_TEXT),
    allow("pipeline/executor.rs", "run_pipeline", "e.to_string()", IN_MEMORY),
    allow("pipeline/executor.rs", "optimize_pdfa_stage", "Err(_) =>", FALLBACK_TOOL),
    allow("pipeline/executor.rs", "convert_pdfa", "Err(_) =>", FALLBACK_TOOL),
    allow("pipeline/executor.rs", "recognize_node_pages", "retrying with Tesseract", LOG_TEXT),
    allow("services/field_look/fonts.rs", "installed_font", "font not used in a field", LOG_TEXT),
    allow(
        "services/annotations.rs",
        "embedded_font",
        "font not embedded",
        "the text goes to the log; the UI gets font_not_available, and the file is a font of \
         Windows, not a document of the user",
    ),
    allow("services/fonts/cache.rs", "offered_face", "not offered", LOG_TEXT),
    allow(
        "services/form_field_detection.rs",
        "page_without_annotations",
        "error.to_string()",
        IN_MEMORY,
    ),
    allow(
        "services/libreoffice_install.rs",
        "install_with",
        "error.to_string()",
        "Windows did not start winget; the text is the detail of its own status, no file is read",
    ),
    allow("services/lopdf_ext.rs", "as_name_str", "map_err(|_|", IN_MEMORY),
    allow("services/ocr_edit.rs", "mutate_page_words", "is not a stream", IN_MEMORY),
    allow("services/ocr_edit.rs", "remove_selected_spans", "Err(_) =>", DEFAULT_VALUE),
    allow("services/ocr_edit.rs", "append_page_stream", "Err(_) =>", DEFAULT_VALUE),
    allow("services/ocr_geometry.rs", "wrap_display_content", "{e} {f} cm", NOT_AN_ERROR),
    allow("services/ocr_geometry.rs", "page_geometry", "map_err(|_|", IN_MEMORY),
    allow("services/ocr_geometry.rs", "open_page_state_guard", "Err(_) =>", DEFAULT_VALUE),
    allow("services/ocr_geometry.rs", "add_page_font_resource", "map_err(|_|", IN_MEMORY),
    allow("services/ocr_geometry.rs", "add_page_font_resource", "Err(_) =>", DEFAULT_VALUE),
    allow("services/ocr_languages.rs", "languages_in", "cannot read {}", LOG_TEXT),
    allow("services/ocr_languages.rs", "clear_parts", "could not clear", LOG_TEXT),
    allow("services/ocr_languages.rs", "clear_parts_in", "kept {:?}", LOG_TEXT),
    allow("services/ocr_languages.rs", "parse_list", "e.to_string()", IN_MEMORY),
    allow("services/rapidocr.rs", "load", "could not read RapidOCR dictionary", APP_RESOURCE),
    allow("services/rapidocr.rs", "recognize_sync", "map_err(|_|", IN_MEMORY),
    allow("services/rapidocr.rs", "recognize", "map_err(|_|", IN_MEMORY),
    allow("services/rapidocr.rs", "recognize", "RapidOCR inference task failed", IN_MEMORY),
    allow("services/rapidocr.rs", "verify_file_hash", "is unavailable", APP_RESOURCE),
    allow("services/rapidocr.rs", "verify_file_hash", "could not hash", APP_RESOURCE),
    allow("services/rapidocr.rs", "detection_boxes", "map_err(|_|", IN_MEMORY),
    allow("services/rapidocr.rs", "decode_ctc", "map_err(|_|", IN_MEMORY),
    allow("services/text_edit.rs", "extract_runs", "Err(_) => continue", DEFAULT_VALUE),
    allow("services/text_edit.rs", "replace_run", "e.to_string()", IN_MEMORY),
    allow("sidecars/manager.rs", "wait_with_timeout", "map_err(|_|", IN_MEMORY),
    allow("sidecars/manager.rs", "spawn_with_stdin", "spawn: {e}", APP_RESOURCE),
    allow("sidecars/manager.rs", "run", "e.to_string()", IN_MEMORY),
    allow("sidecars/soffice.rs", "wait_for_soffice", "map_err(|_|", IN_MEMORY),
    allow("sidecars/tesseract.rs", "run", "e.to_string()", IN_MEMORY),
    allow(
        "commands/timed_save.rs",
        "log_not_cleared",
        "could not clear the base copies",
        LOG_TEXT,
    ),
    allow(
        "util/base_copies.rs",
        "delete_base_copy_in",
        "stays until the next start",
        LOG_TEXT,
    ),
    allow(
        "util/base_copies.rs",
        "delete_logged",
        "stays until the next start",
        LOG_TEXT,
    ),
    allow(
        "util/work_dir.rs",
        "delete_work_files_in",
        "Err(_) =>",
        "the arm before this one keeps the I/O error (Refused::Io); this arm is a link or an entry \
         that is no plain file, which has its own key",
    ),
    allow(
        "util/work_dir.rs",
        "keep_for_next_start",
        "work files stay until the next start",
        LOG_TEXT,
    ),
    allow(
        "util/work_dir.rs",
        "refused_root",
        "work folder {}",
        "the app work folder did not open; the text names that folder, so the UI does not name a \
         cause for the file of the user",
    ),
    allow("util/work_dir.rs", "plain_retry_list", "is skipped", LOG_TEXT),
    allow("util/work_dir.rs", "remove_logged", "could not delete the work entry", LOG_TEXT),
    allow(
        "util/work_dir.rs",
        "open_staged",
        "strip_prefix",
        "a check of the path text with no file access; the open of the file in the lines below \
         keeps the I/O error (Refused::Io)",
    ),
    allow(
        "services/picture_object.rs",
        "embed_picture",
        "map_err(|_| PictureProblem::Damaged)",
        IN_MEMORY,
    ),
    allow("services/pades/cms.rs", "problem_of", "Err(_) =>", IN_MEMORY),
    allow("services/signature_check/cms.rs", "check", "Err(_) =>", IN_MEMORY),
    allow("services/stamp_picture.rs", "png_of", "could not encode the picture", IN_MEMORY),
    allow("services/whole_result.rs", "check_whole", "the result does not open", LOG_TEXT),
    allow(
        "services/whole_result.rs",
        "pages",
        "map_err(|_| AppError::PagesUnreadable)",
        IN_MEMORY,
    ),
    allow(
        "services/whole_result.rs",
        "kids",
        "map_err(|_| AppError::PagesUnreadable)",
        IN_MEMORY,
    ),
    allow("services/whole_result.rs", "is_cut", "Err(_) =>", IN_MEMORY),
];

/// True when `line` puts an error value into a text, or drops one.
fn has_error_text(line: &str) -> bool {
    DROPS_ERROR.iter().any(|form| line.contains(form))
        || ERROR_NAMES
            .iter()
            .flat_map(|name| error_text_forms(name))
            .any(|form| holds_form(line, &form))
}

/// True when `line` holds `form`. A form that starts with a name is a whole
/// word (`engine.to_string()` holds `e.to_string()`, and is no member).
fn holds_form(line: &str, form: &str) -> bool {
    line.match_indices(form).any(|(at, _)| {
        let before = line[..at].chars().next_back();
        form.starts_with('{')
            || !before.is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '.')
    })
}

/// Each live line that puts an error into a text and does not keep the
/// cause, outside the funnel modules and the files of `OTHER_ERROR_ROUTES`.
fn error_texts() -> Vec<Writer> {
    let root = source_root();
    let mut found = Vec::new();
    for (relative, source) in live_sources(&root) {
        let skipped = CAUSE_FUNNEL.contains(&relative.as_str())
            || OTHER_ERROR_ROUTES.iter().any(|(file, _)| *file == relative);
        if !skipped {
            found.extend(error_texts_in(&relative, &source));
        }
    }
    found
}

fn error_texts_in(file: &str, source: &str) -> Vec<Writer> {
    let lines: Vec<&str> = source.lines().collect();
    lines_with(file, source, has_error_text)
        .into_iter()
        .filter(|found| !keeps_cause(&lines, found.line))
        .collect()
}

/// True when line `number` (from 1) or one of the two lines before it holds
/// a `KEEPS_CAUSE` call.
fn keeps_cause(lines: &[&str], number: usize) -> bool {
    let from = number.saturating_sub(3);
    lines[from..number]
        .iter()
        .any(|line| KEEPS_CAUSE.iter().any(|call| line.contains(call)))
}

/// Fix round 2, finding 3: no command turns a read error or a save error of
/// a document into its own text. The typed cause (`file_locked`,
/// `disk_full`, `access_denied`) then reaches the UI. Known false positives
/// of this text match: a text for the log, an error type that holds no file
/// error, and a value that is no error. Such a line gets an entry in
/// `ERROR_TEXT_ALLOWED` with its reason; code is never removed to pass.
#[test]
fn no_live_code_turns_a_file_error_into_text() {
    let unexpected: Vec<Writer> = error_texts()
        .into_iter()
        .filter(|found| !ERROR_TEXT_ALLOWED.iter().any(|entry| entry.covers(found)))
        .collect();

    assert!(
        unexpected.is_empty(),
        "keep the cause with AppError::io_cause, AppError::from or AppError::pdf_load: \
         {unexpected:#?}"
    );
}

/// A stale entry would let a later line with the same text pass unseen.
#[test]
fn every_error_text_allow_entry_matches_a_line() {
    let found = error_texts();
    let stale: Vec<&str> = ERROR_TEXT_ALLOWED
        .iter()
        .filter(|entry| !found.iter().any(|line| entry.covers(line)))
        .map(|entry| entry.call)
        .collect();

    assert!(stale.is_empty(), "entries with no line: {stale:?}");
}

#[test]
fn every_error_text_exemption_has_a_reason_and_a_file() {
    let sources = live_sources(&source_root());
    for (file, reason) in OTHER_ERROR_ROUTES {
        assert!(!reason.trim().is_empty(), "{file} has no reason");
        assert!(
            sources.iter().any(|(relative, _)| relative == file),
            "{file} is no live source file"
        );
    }
    for entry in &ERROR_TEXT_ALLOWED {
        assert!(
            !entry.reason.trim().is_empty(),
            "{} has no reason",
            entry.call
        );
    }
}

#[test]
fn scanner_finds_each_error_text_form() {
    let source = "fn load(path: &Path) -> AppResult<Document> {\n\
                  \x20   let a = read(path).map_err(|e| text(e.to_string()))?;\n\
                  \x20   let b = read(path).map_err(|error| text(format!(\"load: {error:#}\")))?;\n\
                  \x20   let c = read(path).map_err(|err| text(format!(\"{err}\")))?;\n\
                  \x20   let d = read(path).map_err(|e| {\n\
                  \x20       AppError::io_cause(&e).unwrap_or_else(|| AppError::Internal {\n\
                  \x20           detail: format!(\"load: {e}\"),\n\
                  \x20       })\n\
                  \x20   })?;\n\
                  \x20   let engine = engine.to_string();\n\
                  \x20   // e.to_string() in a comment\n\
                  \x20   let f = read(path).map_err(|_| text(\"fixed\"))?;\n\
                  \x20   let g = match read(path) {\n\
                  \x20       Err(_) => return fixed(),\n\
                  \x20       Err(refused) => return text(format!(\"x{refused:?}\")),\n\
                  \x20   };\n\
                  }\n\
                  #[cfg(test)]\n\
                  mod tests {\n\
                  \x20   fn fixture() { let f = format!(\"{e}\"); }\n\
                  }\n";

    let lines: Vec<usize> = error_texts_in("x.rs", source)
        .iter()
        .map(|found| found.line)
        .collect();

    assert_eq!(lines, vec![2, 3, 4, 12, 14, 15]);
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
