//! Plan 177 A6, controller call 5: "One answer for all tools: a file that
//! needs a password for opening stops with the existing question or message
//! for the password, before any work. No tool answers ok with nothing done."
//!
//! The list of commands comes from `src/bindings.ts`, which the build makes
//! from the commands of the app. A new command with no entry in `answer_to` is
//! a red test, and a command with the entry `Refuses` runs here for real.
use crate::app_state::AppState;
use crate::commands::certificates::{sign_copy, SignCopyArgs};
use crate::commands::compare::{compare_text, compare_visual};
use crate::commands::compress::compress_pdf;
use crate::commands::convert_export::convert_pdf_export;
use crate::commands::convert_import::convert_to_pdf;
use crate::commands::crop::{crop_pdf, CropOptions};
use crate::commands::detect_form_fields::detect_fields;
use crate::commands::edit_annotations::apply_annotations;
use crate::commands::edit_forms::{read_fields, write_form_values};
use crate::commands::edit_text::{redact_and_replace, replace_text_run, text_runs};
use crate::commands::extract::extract;
use crate::commands::flatten::make_flat_copy;
use crate::commands::merge::merge;
use crate::commands::ocr::{page_is_image_cmd, run_ocr};
use crate::commands::ocr_edit::{edit_words, list_ocr_page_words_cmd};
use crate::commands::optimize::{estimate_optimize, optimize_pdf, OptimizeOptions};
use crate::commands::organize::run_organize;
use crate::commands::pipeline_run::{run_on_each, run_on_files, PipelineRunArgs};
use crate::commands::render::render_pages;
use crate::commands::split::split_into_files;
use crate::commands::stamp_pages::stamp_pages_cmd;
use crate::commands::unlock::unlock_pdf;
use crate::commands::workspace::page_count_cmd;
use crate::error::{AppError, AppResult};
use crate::pipeline::dag::PipelineRunReport;
use crate::services::image_to_pdf::ImportPage;
use crate::services::pades::tests::shelf::Shelf;
use crate::services::pdf_editor as organize;
use crate::services::pdf_guard::lock_tests::{each_form, folder as lock_folder};
use crate::services::whole_result::count_pages;
use crate::services::workspace::inspect_document;
use crate::sidecars::ghostscript::CompressOptions;
use crate::util::progress::ProgressReporter;
use serde::de::DeserializeOwned;
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use tempfile::TempDir;
use tokio_util::sync::CancellationToken;

const LOCKED: &str = "password-open.pdf";
/// Opens with no password and limits the changes.
const LIMITED: &str = "password-permission.pdf";

#[derive(Debug, PartialEq, Eq)]
enum Answer {
    /// The command reads no PDF.
    ReadsNoPdf,
    /// The command has a right answer for a locked file.
    WorksWithALockedFile,
    /// The command stops with this error key and writes nothing.
    Refuses(&'static str),
}

/// The commands that read no PDF.
const NO_PDF: &[&str] = &[
    "add_ocr_language",
    "autosave_delete",
    "autosave_get",
    "autosave_put",
    "build_info",
    "cancel_job",
    "check_for_update",
    "delete_base_copy",
    "delete_work_files",
    "download_ocr_language",
    "download_update",
    "get_update_prefs",
    "hello_command",
    "install_libreoffice",
    "install_update",
    "libreoffice_installed",
    "list_certificates_cmd",
    "list_fonts_cmd",
    "list_ocr_backends",
    "list_ocr_languages",
    "missing_characters_cmd",
    "open_logs_folder",
    "picture_open",
    "picture_without_white",
    "pipeline_preset_create",
    "pipeline_preset_delete",
    "pipeline_preset_get",
    "pipeline_preset_list",
    "pipeline_preset_update",
    "project_add_file",
    "project_add_pipeline",
    "project_create",
    "project_delete",
    "project_export",
    "project_get",
    "project_import",
    "project_list",
    "project_list_files",
    "project_list_pipelines",
    "project_remove_file",
    "project_remove_pipeline",
    "project_update",
    "recent_files_list",
    "recent_files_remove",
    "record_frontend_error",
    "recovery_attempt",
    "session_clear",
    "session_list",
    "session_save",
    "set_skipped_version",
    "set_update_check_enabled",
    "set_update_notice_hidden",
    "signature_create_from_png_bytes",
    "signature_delete",
    "signature_import",
    "signature_list",
    "signature_rename",
    "start_language",
    "startup_paths",
    "work_file_path",
];

const WITH_A_LOCKED_FILE: &[&str] = &[
    // They copy or read the bytes of the file as they are.
    "file_stamp",
    "make_base_copy",
    "save_document",
    "save_flat_copy_cmd",
    // "Cannot check" for a locked file.
    "signature_state",
    "signed_file_is_kept",
    // Unlock asks it and then shows the field for the password.
    "detect_pdf_encryption",
];

/// They refuse a limit on changes too, with one text for both.
const NO_PROTECTED_FILE: &[&str] = &["make_flat_copy_cmd", "sign_copy_cmd"];

const NO_LOCKED_FILE: &[&str] = &[
    "apply_annotations_cmd",
    "compare_text_cmd",
    "compare_visual_cmd",
    "compress_pdf_cmd",
    "convert_pdf_export_cmd",
    "convert_to_pdf_cmd",
    "crop_pdf_cmd",
    "delete_pages_cmd",
    "detect_scanned_form_fields_cmd",
    "edit_ocr_page_words_cmd",
    "estimate_optimize_cmd",
    "extract_pages_cmd",
    "extract_runs_cmd",
    "insert_blank_page_cmd",
    "list_ocr_page_words_cmd",
    "merge_pdfs_cmd",
    "open_document",
    "ocr_pdf_cmd",
    "optimize_pdf_cmd",
    "page_count_cmd",
    "page_is_image_cmd",
    "pipeline_run_cmd",
    "pipeline_run_on_folder_cmd",
    "read_form_fields_cmd",
    "render_pages_cmd",
    "reorder_pages_cmd",
    "replace_run_cmd",
    "replace_run_redaction_cmd",
    "rotate_pages_cmd",
    "set_form_values_cmd",
    "split_pdf_cmd",
    "stamp_pages_cmd",
    "unlock_pdf_cmd",
];

/// What the lists say about a command. `None`: nobody decided it yet.
fn answer_to(command: &str) -> Option<Answer> {
    let table = [
        (NO_PDF, Answer::ReadsNoPdf),
        (WITH_A_LOCKED_FILE, Answer::WorksWithALockedFile),
        (NO_PROTECTED_FILE, Answer::Refuses("flat_protected")),
        (NO_LOCKED_FILE, Answer::Refuses("password_required")),
    ];
    let mut rows = table.into_iter();
    let row = rows.find(|(commands, _)| commands.contains(&command));
    row.map(|(_, answer)| answer)
}

/// True for a command that `Desk::call` runs with a PDF. The others read no
/// PDF, or they copy its bytes as they are.
pub(super) fn works_on_a_pdf(command: &str) -> bool {
    matches!(answer_to(command), Some(Answer::Refuses(_)))
}

/// The names of all commands, from the generated bindings.
pub(super) fn commands_of_the_app() -> BTreeSet<String> {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../src/bindings.ts");
    let bindings = std::fs::read_to_string(file).unwrap();
    let calls = bindings.split("__TAURI_INVOKE").skip(1);
    let names = calls.filter_map(|call| {
        let (before, rest) = call.split_once('"')?;
        let is_call = before.ends_with('(') && !before.contains('\n');
        is_call.then(|| rest.split('"').next().unwrap().to_string())
    });
    names.collect()
}

pub(super) struct Desk {
    files: TempDir,
    pub state: AppState,
}

impl Desk {
    pub fn new() -> Self {
        let files = tempfile::tempdir().unwrap();
        for folder in ["work", "in", "out", "cache"] {
            std::fs::create_dir(files.path().join(folder)).unwrap();
        }
        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .connect_lazy("sqlite::memory:")
            .unwrap();
        let state = AppState::new(pool).with_work_root(files.path().join("work"));
        Self { files, state }
    }

    pub fn at(&self, name: &str) -> String {
        self.files.path().join(name).display().to_string()
    }

    /// Each file under "out", "cache" and "work".
    pub fn left_behind(&self) -> Vec<PathBuf> {
        let folders = ["out", "cache", "work"].map(|name| self.files.path().join(name));
        let entries = folders.iter().flat_map(walkdir::WalkDir::new);
        let files = entries.map(|entry| entry.unwrap().into_path());
        files.filter(|path| path.is_file()).collect()
    }

    async fn organize(
        &self,
        job: impl FnOnce(&Path) -> anyhow::Result<()> + Send + 'static,
    ) -> AppResult<()> {
        let output = self.at("out/out.pdf");
        let target = PathBuf::from(&output);
        run_organize(move || job(&target), &output).await.map(drop)
    }

    /// Runs `command` for `file` with the options of a usual user.
    pub async fn call(&self, command: &str, file: &str) -> AppResult<()> {
        if let Some(answer) = self.look(command, file).await {
            return answer;
        }
        if let Some(answer) = self.edit(command, file).await {
            return answer;
        }
        if let Some(answer) = self.take_pages(command, file).await {
            return answer;
        }
        let answer = self.convert(command, file).await;
        answer.unwrap_or_else(|| panic!("no call for {command}"))
    }

    /// The arguments of a tool with one input and one output, and `extra`.
    fn one(&self, file: &str, extra: Value) -> Value {
        let mut args =
            json!({ "input": file, "output": self.at("out/out.pdf"), "job_id": "locked" });
        let extra = extra.as_object().unwrap().clone();
        args.as_object_mut().unwrap().extend(extra);
        args
    }

    /// The commands that read a file and write none.
    async fn look(&self, command: &str, file: &str) -> Option<AppResult<()>> {
        let state = &self.state;
        let path = PathBuf::from(file);
        let pair =
            json!({ "left": file, "right": file, "job_id": "locked", "dpi": 72, "tolerance": 0.1 });
        let answer = match command {
            "compare_text_cmd" => {
                let args = json!({ "left": file, "right": file, "job_id": "locked" });
                compare_text(state, read(args)).await.map(drop)
            }
            "compare_visual_cmd" => compare_visual(state, read(pair)).await.map(drop),
            "detect_scanned_form_fields_cmd" => {
                detect_fields(state, file.into(), 0, 150).await.map(drop)
            }
            "estimate_optimize_cmd" => {
                let args = json!({ "input": file, "options": optimize_options()["options"] });
                estimate_optimize(state, read(args)).await.map(drop)
            }
            "extract_runs_cmd" => text_runs(path).await.map(drop),
            "list_ocr_page_words_cmd" => list_ocr_page_words_cmd(file.into(), 0).await.map(drop),
            "open_document" => inspect_document(&path).map(drop),
            "page_count_cmd" => page_count_cmd(file.into()).await.map(drop),
            "page_is_image_cmd" => page_is_image_cmd(file.into(), 0).await.map(drop),
            "read_form_fields_cmd" => read_fields(path).await.map(drop),
            "render_pages_cmd" => {
                let args = json!({ "path": file, "pages": 1, "dpi": 72, "job_id": "locked" });
                let cache = self.at("cache");
                render_pages(state, Path::new(&cache), &read(args), |_| {})
                    .await
                    .map(drop)
            }
            _ => return None,
        };
        Some(answer)
    }

    /// The commands of the workspace that write a copy.
    async fn edit(&self, command: &str, file: &str) -> Option<AppResult<()>> {
        let state = &self.state;
        let answer = match command {
            "apply_annotations_cmd" => {
                let args = self.one(file, json!({ "annotations": [], "replaced": [] }));
                apply_annotations(&read(args)).await.map(drop)
            }
            "edit_ocr_page_words_cmd" => {
                let args = self.one(
                    file,
                    json!({ "page_index": 0, "word_ids": [0], "replacement": null }),
                );
                edit_words(&state.pool, read(args)).await.map(drop)
            }
            "replace_run_cmd" => {
                let args = self.one(
                    file,
                    json!({ "page_index": 0, "operator_index": 0, "new_text": "a" }),
                );
                replace_text_run(&read(args)).await
            }
            "replace_run_redaction_cmd" => {
                let args = self.one(file, json!({
                    "page_index": 0, "rect": [0.0, 0.0, 10.0, 10.0], "new_text": "a", "font_size": 9.0,
                }));
                redact_and_replace(&read(args)).await
            }
            "set_form_values_cmd" => {
                write_form_values(&read(self.one(file, json!({ "updates": [] })))).await
            }
            "sign_copy_cmd" => {
                let args: SignCopyArgs = read(json!({
                    "input": file, "source": file, "target": self.at("out/out.pdf"), "keep": [],
                    "certificate": "none", "out_of_date_is_fine": false, "older_may_break": false,
                    "job_id": "locked",
                }));
                let work = self.files.path().join("work");
                sign_copy(&work, &args, &Shelf::full().certificates, None, &|| false)
            }
            "stamp_pages_cmd" => {
                let picture = self.at("in/stamp.png");
                image::RgbaImage::new(4, 4).save(&picture).unwrap();
                let place = json!({ "spot": "middle", "width": 0.5, "angle": 0.0 });
                let args = json!({
                    "input": file, "output": self.at("out/out.pdf"), "picture": picture,
                    "place": place, "pages": null, "opacity": 1.0,
                });
                stamp_pages_cmd(read(args)).await
            }
            _ => return None,
        };
        Some(answer)
    }

    /// The tools that take, move or change whole pages.
    async fn take_pages(&self, command: &str, file: &str) -> Option<AppResult<()>> {
        let state = &self.state;
        let path = PathBuf::from(file);
        let answer = match command {
            "crop_pdf_cmd" => {
                let options = CropOptions::to([10.0, 10.0, 100.0, 100.0]);
                let args = self.one(file, json!({ "options": options }));
                crop_pdf(state, read(args)).await.map(drop)
            }
            "delete_pages_cmd" => {
                self.organize(move |out| organize::delete_pages(&path, &[1], out))
                    .await
            }
            "extract_pages_cmd" => extract(state, read(self.one(file, json!({ "pages": [1] }))))
                .await
                .map(drop),
            "insert_blank_page_cmd" => {
                self.organize(move |out| organize::insert_blank_page(&path, 1, out, 200.0, 200.0))
                    .await
            }
            "merge_pdfs_cmd" => merge(
                state,
                read(self.one(file, json!({ "inputs": [sample(), file] }))),
            )
            .await
            .map(drop),
            "reorder_pages_cmd" => {
                self.organize(move |out| organize::reorder_pages(&path, &[1], out))
                    .await
            }
            "rotate_pages_cmd" => {
                self.organize(move |out| organize::rotate_pages(&path, &[(1, 90)], out))
                    .await
            }
            "split_pdf_cmd" => {
                let args = json!({
                    "input": file, "ranges": [[1, 1]], "out_dir": self.at("out"), "job_id": "locked",
                });
                split_into_files(state, read(args)).await.map(drop)
            }
            _ => return None,
        };
        Some(answer)
    }

    /// The tools that hand the file to a program or to a run.
    async fn convert(&self, command: &str, file: &str) -> Option<AppResult<()>> {
        let state = &self.state;
        let path = PathBuf::from(file);
        let answer = match command {
            "compress_pdf_cmd" => compress_pdf(
                state,
                read(self.one(file, json!({ "options": CompressOptions::default() }))),
            )
            .await
            .map(drop),
            "convert_pdf_export_cmd" => self.export_to_each_format(file).await,
            "convert_to_pdf_cmd" => convert_to_pdf(
                state,
                read(self.one(
                    file,
                    json!({ "inputs": [file], "page": ImportPage::default() }),
                )),
            )
            .await
            .map(drop),
            "make_flat_copy_cmd" => {
                let args = json!({
                    "input": file, "source": file, "without_notes": false, "signature_may_go": false,
                    "job_id": "locked",
                });
                make_flat_copy(state, read(args), |_| ()).await.map(drop)
            }
            "ocr_pdf_cmd" => {
                let options = json!({
                    "language": "eng", "dpi": 150, "psm": 3, "output": "searchable_pdf",
                });
                run_ocr(
                    state,
                    read(self.one(file, json!({ "options": options }))),
                    |_| (),
                )
                .await
                .map(drop)
            }
            "optimize_pdf_cmd" => optimize_pdf(state, read(self.one(file, optimize_options())))
                .await
                .map(drop),
            "pipeline_run_cmd" => self.pipeline(rotate(), &[sample().into(), path]).await,
            "pipeline_run_on_folder_cmd" => self.pipeline_on_each(&path).await,
            // With no password, as the first click on Unlock.
            "unlock_pdf_cmd" => {
                unlock_pdf(state, read(self.one(file, json!({ "password": null }))))
                    .await
                    .map(drop)
            }
            _ => return None,
        };
        Some(answer)
    }

    /// The first answer that is not a refusal, or the last refusal.
    async fn export_to_each_format(&self, file: &str) -> AppResult<()> {
        let mut last = Ok(());
        for format in [
            "png", "jpg", "tiff", "txt", "html", "docx", "odt", "rtf", "epub", "pdfa",
        ] {
            let args = json!({
                "input": file, "options": export_options(format), "out_dir": self.at("out"), "job_id": "locked",
            });
            last = convert_pdf_export(&self.state, read(args)).await.map(drop);
            if !matches!(last, Err(AppError::PasswordRequired)) {
                println!("export to {format}");
                return last;
            }
        }
        last
    }

    pub async fn pipeline(&self, steps: Value, inputs: &[PathBuf]) -> AppResult<()> {
        let args = PipelineRunArgs {
            pipeline: read(self.steps_and_save(steps)),
            inputs: inputs
                .iter()
                .map(|path| path.display().to_string())
                .collect(),
            job_id: "locked".into(),
        };
        let token = CancellationToken::new();
        answer_of(run_on_files(&self.state, &args, &reporter(), token).await)
    }

    async fn pipeline_on_each(&self, file: &Path) -> AppResult<()> {
        let (pipeline, token) = (
            read(self.steps_and_save(rotate())),
            CancellationToken::new(),
        );
        let files = [file.to_path_buf()];
        answer_of(run_on_each(&self.state, &pipeline, &files, &reporter(), token).await)
    }

    fn steps_and_save(&self, step: Value) -> Value {
        let save = json!({ "type": "save", "dir": self.at("out"), "name_template": "{stem}" });
        let nodes = json!([{ "id": "step", "kind": step }, { "id": "save", "kind": save }]);
        json!({ "nodes": nodes, "edges": [{ "from": "step", "to": "save" }] })
    }
}

fn rotate() -> Value {
    json!({ "type": "organize_rotate", "rotations": [[1, 90]] })
}

fn optimize_options() -> Value {
    let options = OptimizeOptions {
        linearize: true,
        remove_unused: true,
        remove_metadata: crate::services::metadata::MetadataField::ALL.to_vec(),
        ..OptimizeOptions::default()
    };
    json!({ "options": options })
}

/// The arguments of a command as the front end sends them.
pub(super) fn read<T: DeserializeOwned>(value: Value) -> T {
    serde_json::from_value(value).unwrap()
}

/// A Pipeline answers with a report. Only the keys of its errors count here.
fn answer_of(report: PipelineRunReport) -> AppResult<()> {
    let keys: Vec<&str> = report
        .errors
        .iter()
        .map(|failed| failed.error.key.as_str())
        .collect();
    match keys.contains(&"password_required") {
        true => Err(AppError::PasswordRequired),
        false if keys.is_empty() => Ok(()),
        false => Err(AppError::Internal {
            detail: format!("{keys:?}"),
        }),
    }
}

fn reporter() -> ProgressReporter {
    let (sender, _receiver) = tokio::sync::mpsc::channel(64);
    ProgressReporter::new("locked".into(), sender)
}

fn fixture(name: &str) -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    root.join("tests/fixtures/pdfs")
        .join(name)
        .display()
        .to_string()
}

fn sample() -> String {
    fixture("sample.pdf")
}

/// Input: every command that reads a PDF, for a file that needs a password,
/// with the lock behind a reference and in the trailer itself. Expected: the
/// key of the table, no file, and no command with no entry. `lock_tests` has
/// each cipher.
#[tokio::test]
#[cfg_attr(
    not(feature = "sidecar-tests"),
    ignore = "needs the real sidecars; --features sidecar-tests"
)]
async fn each_tool_answers_the_same_for_a_locked_file() {
    let folder = tempfile::tempdir().unwrap();
    let forms = [
        "mupdf-aes256-open.pdf",
        "mupdf-rc4-40-open.pdf",
        "mupdf-slovak-password-open.pdf",
        "mupdf-xref-stream-open.pdf",
        "in the trailer, qpdf-aes256-open.pdf",
    ];
    let mut files = vec![fixture(LOCKED)];
    files.extend(forms_in(folder.path(), &forms));
    assert_eq!(files.len(), 6);
    let mut wrong = Vec::new();
    for command in commands_of_the_app() {
        let Some(Answer::Refuses(key)) = answer_to(&command) else {
            continue;
        };
        for file in &files {
            let desk = Desk::new();
            let answer = desk.call(&command, file).await;
            let got = answer.as_ref().map_or_else(AppError::key, |()| "ok");
            if got != key || !desk.left_behind().is_empty() {
                let left = desk.left_behind();
                wrong.push(format!("{command}: {file}: {answer:?} {left:?}"));
            }
        }
        println!("{command}: {key}");
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The locked files `names` of the guard, written into `folder`.
fn forms_in(folder: &Path, names: &[&str]) -> Vec<String> {
    let forms = each_form().into_iter();
    let forms = forms.filter(|(name, _)| names.contains(&name.as_str()));
    let write = |(name, bytes): (String, Vec<u8>)| {
        let file = folder.join(name);
        std::fs::write(&file, bytes).unwrap();
        file.display().to_string()
    };
    forms.map(write).collect()
}

/// No sidecar: this one runs in each `cargo test`.
#[test]
fn each_command_says_what_it_does_with_a_locked_file() {
    let commands = commands_of_the_app();
    assert!(commands.len() > 90, "{} commands", commands.len());
    let undecided: Vec<&String> = commands
        .iter()
        .filter(|name| answer_to(name).is_none())
        .collect();
    assert!(undecided.is_empty(), "no entry in answer_to: {undecided:?}");
}

/// The false alarm: a file that opens with no password and limits changes goes
/// through as before, also with the lock in its trailer. Only the two tools
/// that say it in the dialog refuse it.
#[tokio::test]
#[cfg_attr(
    not(feature = "sidecar-tests"),
    ignore = "needs the real sidecars; --features sidecar-tests"
)]
async fn a_file_that_only_limits_changes_is_not_locked() {
    let forms = ["qpdf-aes256-limits.pdf", "mupdf-aes256-limits.pdf"];
    let forms = forms.map(|name| lock_folder().join(name).display().to_string());
    let mut wrong = Vec::new();
    for command in commands_of_the_app() {
        if !matches!(answer_to(&command), Some(Answer::Refuses(_))) {
            continue;
        }
        let first = result_of(&command, &fixture(LIMITED)).await;
        if first.0 == "password_required" {
            wrong.push(format!("{command}: {first:?}"));
        }
        // The same three pages with the lock in each place.
        let [behind, inside] = [
            result_of(&command, &forms[0]).await,
            result_of(&command, &forms[1]).await,
        ];
        println!("{command}: {behind:?} {inside:?}");
        if behind != inside || inside.0 == "password_required" {
            wrong.push(format!("{command}: {behind:?} {inside:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The key of the answer, and the pages of each PDF that the command wrote.
pub(super) async fn result_of(command: &str, file: &str) -> (&'static str, Vec<usize>) {
    let desk = Desk::new();
    let answer = desk.call(command, file).await;
    let key = answer.as_ref().map_or_else(AppError::key, |()| "ok");
    let written = desk.left_behind().into_iter();
    let pdfs = written.filter(|path| path.extension().is_some_and(|name| name == "pdf"));
    (
        key,
        pdfs.map(|path| count_pages(&path).unwrap_or(0)).collect(),
    )
}

/// Input: a run with a locked file in the middle of the list. Expected: the
/// run stops before any work, the row names that file, and no result is there.
#[tokio::test]
async fn a_locked_file_in_the_middle_of_a_list_stops_the_run_before_its_first_step() {
    let desk = Desk::new();
    let args = PipelineRunArgs {
        pipeline: read(desk.steps_and_save(rotate())),
        inputs: vec![sample(), fixture(LOCKED), fixture("scanned.pdf")],
        job_id: "locked".into(),
    };

    let report = run_on_files(&desk.state, &args, &reporter(), CancellationToken::new()).await;

    assert_eq!(report.errors[0].error.key, "password_required");
    assert_eq!(report.errors[0].input, fixture(LOCKED));
    assert!(desk.left_behind().is_empty(), "{:?}", desk.left_behind());
}

/// The same for a folder: each file is a run of its own, so the others are
/// done.
#[tokio::test]
async fn a_locked_file_in_a_folder_stops_only_itself() {
    let desk = Desk::new();
    let pipeline = read(desk.steps_and_save(rotate()));
    let files = [sample(), fixture(LOCKED), fixture("scanned.pdf")].map(PathBuf::from);

    let token = CancellationToken::new();
    let report = run_on_each(&desk.state, &pipeline, &files, &reporter(), token).await;

    assert_eq!((report.success, report.failed), (2, 1));
    assert_eq!(desk.left_behind().len(), 2);
    assert_eq!(report.errors[0].error.key, "password_required");
    assert_eq!(report.errors[0].input, fixture(LOCKED));
}

/// A run that starts with Unlock takes a locked file.
#[tokio::test]
#[cfg_attr(
    not(feature = "sidecar-tests"),
    ignore = "needs the real qpdf; --features sidecar-tests"
)]
async fn a_pipeline_that_starts_with_unlock_takes_a_locked_file() {
    for (password, expected) in [
        (json!("user"), "ok"),
        (json!("wrong"), "password_invalid"),
        (Value::Null, "password_required"),
    ] {
        let desk = Desk::new();
        let unlock = json!({ "type": "unlock", "password": password });
        let args = PipelineRunArgs {
            pipeline: read(desk.steps_and_save(unlock)),
            inputs: vec![fixture(LOCKED)],
            job_id: "locked".into(),
        };

        let report = run_on_files(&desk.state, &args, &reporter(), CancellationToken::new()).await;

        let key = report
            .errors
            .first()
            .map_or("ok", |failed| failed.error.key.as_str());
        assert_eq!(key, expected, "{password}");
    }
}

/// The values that the tool shows first.
pub(super) fn export_options(format: &str) -> Value {
    json!({
        "format": format, "pages": "all", "dpi": 150, "grey": false, "jpeg_quality": 90,
        "pdfa_version": 2,
    })
}
