//! Plan 177 A6, fix round 1, F3: "a class test over `commands_of_the_app()`:
//! each command that takes a PDF and writes a file says what it does with a
//! file with one missing page object and with a file cut at 30, 60 and 90 %:
//! an error in words, or a reason in the table why its result is right."
use super::locked_file_tests::{
    commands_of_the_app, export_options, read, result_of, works_on_a_pdf, Desk,
};
use super::whole_result_tests::{page_id, paper, whole};
use crate::commands::convert_export::convert_pdf_export;
use crate::commands::flatten::make_flat_copy;
use crate::commands::optimize::{optimize_pdf, OptimizeOptions};
use crate::commands::unlock::unlock_pdf;
use crate::error::{AppError, AppResult};
use crate::services::flatten::paper_tests::Paper;
use crate::services::pades::{sign_pades_bb, tests::rsa, OlderSignatures, Signing};
use crate::services::pdf_editor::rotate_pages;
use crate::services::pdf_guard::lock_tests::folder as lock_folder;
use crate::services::pdf_guard::tail_tests::{each_tail, with_later_version};
use crate::services::whole_result::count_pages;
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// These commands show a file and write none.
const SHOWS_A_FILE: &[&str] = &[
    "compare_text_cmd",
    "compare_visual_cmd",
    "detect_scanned_form_fields_cmd",
    "estimate_optimize_cmd",
    "extract_runs_cmd",
    "list_ocr_page_words_cmd",
    "open_document",
    "page_count_cmd",
    "page_is_image_cmd",
    "read_form_fields_cmd",
    "render_pages_cmd",
];

/// These commands write each object of the file as it was, but for the one
/// that the user changes. So a page that was not there before is not lost by
/// them, and the result is as good as the input.
const KEEPS_EACH_OBJECT: &[(&str, &str)] = &[
    (
        "apply_annotations_cmd",
        "changes notes of the open document",
    ),
    ("edit_ocr_page_words_cmd", "changes words of one page"),
    ("replace_run_cmd", "changes a text of one page"),
    ("replace_run_redaction_cmd", "changes a text of one page"),
    ("set_form_values_cmd", "changes values of the form"),
    ("sign_copy_cmd", "adds bytes after the file"),
    ("unlock_pdf_cmd", "takes the lock away"),
];

macro_rules! real_test {
    ($(#[$doc:meta])* async fn $name:ident() $body:block) => {
        $(#[$doc])*
        #[tokio::test]
        #[cfg_attr(
            not(feature = "sidecar-tests"),
            ignore = "needs the real sidecars; --features sidecar-tests"
        )]
        async fn $name() $body
    };
}

fn without_page_two() -> Vec<u8> {
    paper(3, |doc| {
        let page = page_id(doc, 2);
        doc.objects.remove(&page);
    })
}

fn cut_files() -> Vec<(&'static str, Vec<u8>)> {
    let whole = paper(3, |_| ());
    let cut = |percent: usize| whole[..whole.len() * percent / 100].to_vec();
    vec![("30 %", cut(30)), ("60 %", cut(60)), ("90 %", cut(90))]
}

/// Runs `command` for a file with these bytes. The answer must be an error in
/// words, and no file may stay.
async fn assert_refused(command: &str, name: &str, bytes: &[u8]) {
    let desk = Desk::new();
    let file = desk.at("in/damaged.pdf");
    std::fs::write(&file, bytes).unwrap();

    let answer = desk.call(command, &file).await;

    assert_error_in_words(&format!("{command}, {name}"), answer);
    assert_eq!(
        desk.left_behind(),
        Vec::<PathBuf>::new(),
        "{command}, {name}"
    );
}

fn assert_error_in_words(run: &str, answer: AppResult<()>) {
    assert_ne!(answer.as_ref().map_or("", |()| "ok"), "ok", "{run}");
    assert_ne!(key(answer), "internal", "{run}");
}

/// The commands of the app that take a PDF and write a file.
fn writers() -> Vec<String> {
    let commands = commands_of_the_app().into_iter();
    let writes = |name: &String| works_on_a_pdf(name) && !SHOWS_A_FILE.contains(&name.as_str());
    commands.filter(writes).collect()
}

real_test! {
    /// Input: a file that stops after a part of its bytes. Expected: each
    /// command says that it cannot, with no exception.
    async fn no_command_makes_a_result_of_a_cut_file() {
        for command in writers() {
            for (name, bytes) in cut_files() {
                assert_refused(&command, name, &bytes).await;
            }
        }
    }
}

real_test! {
    /// Input: three pages, and the object of page 2 is not in the file.
    /// Expected: no command says "done" with two pages. The exceptions are in
    /// `KEEPS_EACH_OBJECT`, each with its reason.
    async fn no_command_loses_a_page_without_a_word() {
        let is_listed = |command: &String| {
            KEEPS_EACH_OBJECT.iter().any(|(name, _)| name == command)
        };
        for command in writers().iter().filter(|name| !is_listed(name)) {
            assert_refused(command, "no page 2", &without_page_two()).await;
        }
    }
}

real_test! {
    /// Input: three pages, and a mail text or null bytes after the end of the
    /// file. Expected: each command answers and writes the same as for the file
    /// with no such bytes.
    async fn each_command_reads_a_file_with_a_tail() {
        let folder = tempfile::tempdir().unwrap();
        let save = |name: &str, tail: &[u8]| {
            let file = folder.path().join(name);
            std::fs::write(&file, [&paper(3, |_| ())[..], tail].concat()).unwrap();
            file.display().to_string()
        };
        let plain = save("plain.pdf", b"");
        let tails = [(600, "null bytes"), (5_000, "HTML")].map(|(size, kind)| {
            let tail = each_tail(size).into_iter().find(|(name, _)| *name == kind);
            save(&format!("{size}.pdf"), &tail.unwrap().1)
        });
        let (mut done, mut wrong) = (0, Vec::new());
        for command in commands_of_the_app().iter().filter(|name| works_on_a_pdf(name)) {
            let expected = result_of(command, &plain).await;
            done += usize::from(expected.0 == "ok");
            for file in &tails {
                let found = result_of(command, file).await;
                if found != expected {
                    wrong.push(format!("{command}, {file}: {found:?}, not {expected:?}"));
                }
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
        assert!(done > 20, "{done} commands say done");
    }
}

real_test! {
    /// Input: a file whose last save stopped after a part of its bytes. The
    /// version before is whole. Expected: no command gives that version with no
    /// word, also not one that only shows the file.
    async fn no_command_gives_the_version_before_a_cut() {
        let first = paper(3, |_| ());
        let both = with_later_version(&first);
        let added = both.len() - first.len();
        let cuts = [(1, "1 %"), (30, "30 %"), (60, "60 %"), (90, "90 %")];
        for command in commands_of_the_app().iter().filter(|name| works_on_a_pdf(name)) {
            for (part, name) in cuts {
                let cut = &both[..first.len() + added * part / 100];
                assert_refused(command, &format!("later version, {name}"), cut).await;
            }
        }
    }
}

real_test! {
    /// Input: a locked file with a tail, and the right password. Expected:
    /// Unlock gives its three pages.
    async fn unlock_opens_a_file_with_a_tail() {
        let desk = Desk::new();
        let locked = std::fs::read(lock_folder().join("qpdf-aes256-open.pdf")).unwrap();
        let file = desk.at("in/locked.pdf");
        let output = desk.at("out/open.pdf");
        std::fs::write(&file, [&locked[..], &[0; 5_000]].concat()).unwrap();
        let args = json!({
            "input": file, "output": output, "password": "user", "job_id": "tail",
        });

        unlock_pdf(&desk.state, read(args)).await.unwrap();

        assert_eq!(count_pages(Path::new(&output)).unwrap(), 3);
        assert_eq!(desk.left_behind(), [PathBuf::from(output)]);
    }
}

real_test! {
    /// Input: a signed file with a tail, and a second signature. Expected: each
    /// byte of the file stays in its place, and qpdf reads the result with no
    /// warning.
    async fn a_second_signature_after_a_tail_makes_a_right_file() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/signed");
        let signed = std::fs::read(folder.join("pyhanko-rsa.pdf")).unwrap();
        // In the new file the tail stands in the middle, and there the guard
        // against a deep nest looks at the brackets too: no signature.
        let tails = each_tail(5_000).into_iter();
        for (name, tail) in tails.filter(|(name, _)| *name != "brackets") {
            let desk = Desk::new();
            let [output, checked] = ["out/twice.pdf", "out/checked.pdf"].map(|name| desk.at(name));
            let received = [&signed[..], &tail].concat();
            let signing = Signing {
                certificate: &rsa(),
                older: OlderSignatures::StayRight,
                is_cancelled: &|| false,
            };

            sign_pades_bb(received.clone(), Path::new(&output), &signing).unwrap();

            assert!(std::fs::read(&output).unwrap().starts_with(&received), "{name}");
            let [output, checked] = [&output, &checked].map(Path::new);
            desk.state.qpdf.linearize(output, checked, None).await.unwrap();
            assert_eq!(count_pages(checked).unwrap(), count_pages(output).unwrap(), "{name}");
        }
    }
}

/// Each name of the tables is a command that writes, so an old name does not
/// stay there and hide nothing.
#[test]
fn the_tables_name_commands_of_the_app() {
    let commands: BTreeSet<String> = commands_of_the_app();
    let listed = KEEPS_EACH_OBJECT.iter().map(|(name, _)| *name);
    for name in listed.chain(SHOWS_A_FILE.iter().copied()) {
        assert!(commands.contains(name) && works_on_a_pdf(name), "{name}");
    }
}

real_test! {
    /// The class test runs one format of Export. Expected: each of the others
    /// refuses the same file, and so does the step of a Pipeline.
    async fn no_format_of_export_loses_a_page_without_a_word() {
        for format in ["png", "jpg", "tiff", "txt", "html", "docx", "odt", "rtf", "epub", "pdfa"] {
            let desk = Desk::new();
            let file = desk.at("in/damaged.pdf");
            std::fs::write(&file, without_page_two()).unwrap();
            let options = export_options(format);

            let step = json!({ "type": "convert", "options": options, "out_dir": null });
            let step = desk.pipeline(step, &[PathBuf::from(&file)]).await;
            let tool = convert_pdf_export(&desk.state, read(json!({
                "input": file, "options": options, "out_dir": desk.at("out"), "job_id": "damaged",
            })));

            assert_eq!(key(tool.await.map(drop)), "pages_unreadable", "{format}");
            assert_eq!(key(step), "pages_unreadable", "{format}, the step");
            assert_eq!(desk.left_behind(), Vec::<PathBuf>::new(), "{format}");
        }
    }
}

real_test! {
    /// Input: each option of Optimize alone, in the tool and in the step.
    /// Expected: no stage makes two pages of three and says "done".
    async fn no_option_of_optimize_loses_a_page_without_a_word() {
        for options in each_option_alone() {
            let desk = Desk::new();
            let file = desk.at("in/damaged.pdf");
            std::fs::write(&file, without_page_two()).unwrap();

            let step = json!({ "type": "optimize", "options": options });
            let step = desk.pipeline(step, &[PathBuf::from(&file)]).await;
            let tool = optimize(&desk, &file, &options).await;

            assert_eq!(key(tool), "pages_unreadable", "{options:?}");
            assert_eq!(key(step), "pages_unreadable", "{options:?}, the step");
            assert_eq!(desk.left_behind(), Vec::<PathBuf>::new(), "{options:?}");
        }
    }
}

/// The key of the answer. A Pipeline gives the keys of all its files as one
/// text; there the first one is the reason, and the others say that the run
/// stopped.
fn key(answer: AppResult<()>) -> String {
    match answer {
        Ok(()) => "ok".into(),
        Err(AppError::Internal { detail }) => {
            let keys: Vec<String> = serde_json::from_str(&detail).unwrap_or_default();
            keys.into_iter().next().unwrap_or("internal".into())
        }
        Err(error) => error.key().into(),
    }
}

fn each_option_alone() -> Vec<OptimizeOptions> {
    let none = OptimizeOptions::default;
    vec![
        OptimizeOptions {
            linearize: true,
            ..none()
        },
        OptimizeOptions {
            remove_unused: true,
            ..none()
        },
        OptimizeOptions {
            subset_fonts: true,
            ..none()
        },
        OptimizeOptions {
            object_streams: true,
            ..none()
        },
        OptimizeOptions {
            remove_metadata: crate::services::metadata::MetadataField::ALL.to_vec(),
            ..none()
        },
        OptimizeOptions {
            flatten_annotations: true,
            flatten_include_forms: true,
            ..none()
        },
        OptimizeOptions {
            remove_form_data: true,
            ..none()
        },
        OptimizeOptions {
            convert_pdfa: Some(2),
            ..none()
        },
    ]
}

async fn optimize(desk: &Desk, input: &str, options: &OptimizeOptions) -> AppResult<()> {
    let args: Value = json!({
        "input": input, "output": desk.at("out/optimized.pdf"), "options": options,
        "job_id": "damaged",
    });
    optimize_pdf(&desk.state, read(args)).await.map(drop)
}

/// Files of `whole` whose list of the pages is odd. An external program may
/// refuse them, but nobody may say "done" with fewer pages.
const HAS_AN_ODD_LIST: &[&str] = &[
    "/Count is too high",
    "/Count is too low",
    "/Count is zero",
    "/Count is below zero",
    "one page twice",
];

/// A page with nothing but an empty field. Flattened, it shows nothing, as in
/// the input.
fn a_page_with_only_an_empty_field() -> Vec<u8> {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("field.pdf");
    let mut paper = Paper::new(2);
    paper.text(1, "name", [10, 10, 110, 30], "");
    paper.page(1).remove(b"Contents");
    paper.save(&path);
    std::fs::read(path).unwrap()
}

/// A page of one form field with a value, and no content.
fn a_page_with_only_a_field() -> Vec<u8> {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("field.pdf");
    let mut paper = Paper::new(2);
    paper.text(1, "name", [10, 10, 110, 30], "value");
    paper.page(1).remove(b"Contents");
    paper.save(&path);
    std::fs::read(path).unwrap()
}

real_test! {
    /// The false alarms. Input: files that a reader shows whole, some with a
    /// wrong `/Count`, with an empty page or with a page that is only a field.
    /// Expected: the tools that count pages since this round take each of them
    /// and give each page.
    async fn a_whole_file_still_goes_through() {
        let mut files = whole();
        files.push(("one blank page", paper(1, |doc| {
            let page = page_id(doc, 1);
            doc.get_object_mut(page).unwrap().as_dict_mut().unwrap().remove(b"Contents");
        }), 1));
        files.extend([600, 5_000].map(|size| {
            ("a tail", [paper(3, |_| ()), each_tail(size).remove(3).1].concat(), 3)
        }));
        files.push(("a page with only a field", a_page_with_only_a_field(), 2));
        files.push(("a page with only an empty field", a_page_with_only_an_empty_field(), 2));
        let mut wrong = Vec::new();
        for (name, bytes, pages) in files {
            let desk = Desk::new();
            let file = desk.at("in/whole.pdf");
            std::fs::write(&file, bytes).unwrap();
            for options in each_option_alone() {
                let answer = key(optimize(&desk, &file, &options).await);
                let made = count_pages(Path::new(&desk.at("out/optimized.pdf"))).unwrap_or(0);
                // qpdf and mutool say what is wrong with the list of the pages.
                // Nothing is written, now as before.
                let is_refused = answer == "sidecar_failed" && HAS_AN_ODD_LIST.contains(&name)
                    // The flat copy refuses a limit with a sentence of its own.
                    || answer == "flat_protected" && options.flatten_annotations;
                if !is_refused && (answer.as_str(), made) != ("ok", pages) {
                    wrong.push(format!("{name}, {options:?}: {answer}, {made} pages"));
                }
            }
            // mutool alone writes two pages of five when `/Count` says two.
            let export = convert_pdf_export(&desk.state, read(json!({
                "input": file, "options": export_options("png"), "out_dir": desk.at("out/pictures"), "job_id": "whole",
            })));
            let answer = key(export.await.map(drop));
            let made = std::fs::read_dir(desk.at("out/pictures")).map_or(0, Iterator::count);
            if (answer.as_str(), made) != ("ok", pages) {
                wrong.push(format!("{name}, Export: {answer}, {made} pages"));
            }
            let turned = PathBuf::from(desk.at("out/turned.pdf"));
            let answer = rotate_pages(Path::new(&file), &[(pages as u32, 90)], &turned);
            if answer.is_err() || count_pages(&turned).unwrap() != pages {
                wrong.push(format!("{name}, Rotate: {answer:?}"));
            }
            if name == "a limit on changes" {
                continue;
            }
            let args = json!({
                "input": file, "source": file, "without_notes": false,
                "signature_may_go": false, "job_id": "whole",
            });
            let answer = key(make_flat_copy(&desk.state, read(args), |_| ()).await.map(drop));
            let is_refused = answer == "sidecar_failed" && HAS_AN_ODD_LIST.contains(&name);
            if answer != "ok" && !is_refused {
                wrong.push(format!("{name}, flat copy: {answer}"));
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }
}
