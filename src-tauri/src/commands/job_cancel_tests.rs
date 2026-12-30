//! Plan 177 A6, controller call 32: "Each job looks at its token between two
//! files or parts and once more before its result goes to its place. After a
//! cancel no result of this job is at the target."
//!
//! So the row of the job and the disk agree: "Cancelled" means that the folder
//! of the user is as it was, and "Done" that each result is there.
use super::job_progress_tests::{read, Desk, Moment};
use super::locked_file_tests::commands_of_the_app;
use super::option_proof_tests::real_test;
use crate::commands::flatten::{make_flat_copy, FlatCopyStage};
use crate::commands::ocr::run_ocr;
use crate::commands::pipeline_run::{run_on_files, PipelineRunArgs};
use crate::error::AppError;
use crate::pipeline::dag::PipelineRunReport;
use crate::util::progress::{ProgressEvent, ProgressReporter, ProgressText};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::time::Duration;

/// Who tests the cancel of a command that takes a job.
enum Cancel {
    /// A tool of `Desk::run`, in this file.
    Tool(&'static str),
    /// A test with this name in another file.
    Other(&'static str),
    /// The app has no Cancel for it. Its reason.
    None(&'static str),
}

const IN_THE_SAVE_QUEUE: &str = "a step of the save queue; the app shows no Cancel for it";

const JOBS: [(&str, Cancel); 27] = [
    ("merge_pdfs_cmd", Cancel::Tool("merge")),
    ("split_pdf_cmd", Cancel::Tool("split")),
    ("extract_pages_cmd", Cancel::Tool("extract")),
    ("crop_pdf_cmd", Cancel::Tool("crop")),
    ("convert_to_pdf_cmd", Cancel::Tool("pictures to PDF")),
    ("compress_pdf_cmd", Cancel::Tool("compress")),
    ("optimize_pdf_cmd", Cancel::Tool("optimize")),
    ("unlock_pdf_cmd", Cancel::Tool("unlock")),
    ("convert_pdf_export_cmd", Cancel::Tool("export to pictures")),
    ("ocr_pdf_cmd", Cancel::Tool("ocr")),
    (
        "pipeline_run_cmd",
        Cancel::Other("a_cancelled_pipeline_run_leaves_no_result"),
    ),
    (
        "pipeline_run_on_folder_cmd",
        Cancel::Other("a_cancel_between_two_files_keeps_and_counts_the_finished_one"),
    ),
    (
        "compare_visual_cmd",
        Cancel::Other("a_cancel_stops_both_comparisons"),
    ),
    (
        "compare_text_cmd",
        Cancel::Other("a_cancel_stops_both_comparisons"),
    ),
    (
        "sign_copy_cmd",
        Cancel::Other("a_cancelled_key_leaves_no_file_and_no_error"),
    ),
    (
        "render_pages_cmd",
        Cancel::Other("a_cancelled_print_leaves_no_copy_and_no_picture_of_unsaved_values"),
    ),
    (
        "make_flat_copy_cmd",
        Cancel::Other("a_cancelled_flat_copy_leaves_no_copy"),
    ),
    (
        "download_ocr_language",
        Cancel::Other("download_can_be_cancelled_while_the_server_sends_nothing"),
    ),
    ("recovery_attempt", Cancel::None("it writes no file")),
    ("set_form_values_cmd", Cancel::None(IN_THE_SAVE_QUEUE)),
    ("apply_annotations_cmd", Cancel::None(IN_THE_SAVE_QUEUE)),
    ("replace_run_cmd", Cancel::None(IN_THE_SAVE_QUEUE)),
    ("replace_run_redaction_cmd", Cancel::None(IN_THE_SAVE_QUEUE)),
    ("rotate_pages_cmd", Cancel::None(IN_THE_SAVE_QUEUE)),
    ("delete_pages_cmd", Cancel::None(IN_THE_SAVE_QUEUE)),
    ("reorder_pages_cmd", Cancel::None(IN_THE_SAVE_QUEUE)),
    ("insert_blank_page_cmd", Cancel::None(IN_THE_SAVE_QUEUE)),
];

/// Tools that need no external program, with the moments that they have. A
/// tool with one file and one step has no middle.
const PLAIN: [(&str, &[Moment]); 5] = [
    ("merge", &[Moment::Start, Moment::Middle, Moment::End]),
    ("split", &[Moment::Start, Moment::Middle, Moment::End]),
    (
        "pictures to PDF",
        &[Moment::Start, Moment::Middle, Moment::End],
    ),
    ("extract", &[Moment::Start, Moment::End]),
    ("crop", &[Moment::Start, Moment::End]),
];
const WITH_A_PROGRAM: [(&str, &[Moment]); 6] = [
    ("compress", &[Moment::Start, Moment::End]),
    ("optimize", &[Moment::Start, Moment::End]),
    ("unlock", &[Moment::Start, Moment::End]),
    ("export to pictures", &[Moment::Start, Moment::End]),
    ("export to text", &[Moment::Start, Moment::End]),
    ("ocr", &[Moment::Start, Moment::Middle, Moment::End]),
];

type Files = BTreeMap<String, Vec<u8>>;

/// The files that a tool can write: `out.pdf`, `out.txt` and the folder `out`,
/// also a temp file with another name.
fn results(desk: &Desk) -> Files {
    let mut found = Files::new();
    for folder in [desk.files.path(), &desk.files.path().join("out")] {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            let is_mine =
                ["in.pdf", "in.png"].contains(&name.as_str()) || name.starts_with("cache.db");
            if path.is_file() && !is_mine {
                let name = path.strip_prefix(desk.files.path()).unwrap();
                let name = name.to_string_lossy().replace('\\', "/");
                found.insert(name, std::fs::read(&path).unwrap());
            }
        }
    }
    found
}

/// A desk with older files at the targets of the tools.
async fn desk_with_older_files() -> (Desk, Files) {
    let desk = Desk::new().await;
    std::fs::create_dir(desk.at("out")).unwrap();
    for name in [
        "out.pdf",
        "out.txt",
        "out/in_01.pdf",
        "out/in-1.png",
        "out/in.txt",
    ] {
        std::fs::write(desk.at(name), b"older").unwrap();
    }
    let before = results(&desk);
    (desk, before)
}

async fn cancel_each(tools: &[(&str, &[Moment])]) {
    let (desk, before) = desk_with_older_files().await;
    for (tool, moments) in tools {
        for moment in *moments {
            desk.cancel_at(Some(*moment));
            let answer = desk.run(tool).await;
            assert!(
                matches!(answer, Err(AppError::Cancelled)),
                "{tool} at {moment:?}: {answer:?}"
            );
            assert!(
                results(&desk) == before,
                "{tool} at {moment:?} left a result"
            );
        }
    }
    // The same tools do their work when nobody cancels.
    desk.cancel_at(None);
    for (tool, _) in tools {
        let before = results(&desk);
        desk.run(tool).await.unwrap();
        assert!(results(&desk) != before, "{tool} wrote nothing");
    }
}

/// Input: each tool with files, over older files at its targets, and a cancel
/// at the start, after the first file or part, and when each result is
/// complete. Expected: "Cancelled", and the folder is as it was.
#[tokio::test]
async fn a_cancelled_job_leaves_no_result() {
    cancel_each(&PLAIN).await;
}

real_test! {
    /// The same for the tools that wait for another program.
    async fn a_cancelled_job_of_a_program_leaves_no_result() {
        cancel_each(&WITH_A_PROGRAM).await;
    }
}

real_test! {
    /// A cancel at any time: the answer and the disk say the same.
    async fn the_answer_of_a_job_and_the_disk_agree() {
        for (tool, _) in WITH_A_PROGRAM {
            for wait in [1, 40, 160, 400] {
                let (desk, before) = desk_with_older_files().await;
                let user = async {
                    tokio::time::sleep(Duration::from_millis(wait)).await;
                    desk.state.cancellation.cancel("job");
                };
                let (answer, ()) = tokio::join!(desk.run(tool), user);
                let is_as_before = results(&desk) == before;
                let is_cancelled = matches!(answer, Err(AppError::Cancelled));
                assert!(answer.is_ok() || is_cancelled, "{tool}: {answer:?}");
                assert_eq!(is_cancelled, is_as_before, "{tool} after {wait} ms");
            }
        }
    }
}

real_test! {
    /// The user cancels at the start of the last part. The copy would be a
    /// file of the work folder with the name `flat-copy-`.
    async fn a_cancelled_flat_copy_leaves_no_copy() {
        let desk = Desk::new().await;
        let input = desk.paper("in.pdf", 2);
        let args = json!({
            "input": input, "source": input, "without_notes": false,
            "signature_may_go": false, "job_id": "job",
        });
        let answer = make_flat_copy(&desk.state, read(args), |stage| {
            if matches!(stage, FlatCopyStage::Checking) {
                desk.state.cancellation.cancel("job");
            }
        });
        let answer = answer.await;
        assert!(matches!(answer, Err(AppError::Cancelled)), "{answer:?}");
        assert_eq!(std::fs::read_dir(desk.at("work")).unwrap().count(), 0);
    }
}

/// Runs Split and Save over two files. The user cancels when step `at` of the
/// run starts, or with `None` when each result is complete.
async fn cancelled_run(desk: &Desk, at: Option<u32>) -> PipelineRunReport {
    cancelled_steps(desk, at).await.0
}

/// The report, and the numbers of the steps that the run started.
async fn cancelled_steps(desk: &Desk, at: Option<u32>) -> (PipelineRunReport, Vec<u32>) {
    let inputs = ["a.pdf", "b.pdf"].map(|name| desk.paper(name, 2));
    let args: PipelineRunArgs = read(json!({
        "pipeline": {
            "nodes": [
                { "id": "split", "kind": { "type": "split", "ranges": [[1, 1], [2, 2]] } },
                { "id": "save", "kind": { "type": "save", "dir": desk.at("out"), "name_template": "{stem}" } },
                { "id": "turn", "kind": { "type": "organize_rotate", "rotations": [[1, 90]] } },
                { "id": "more", "kind": { "type": "save", "dir": desk.at("out"), "name_template": "turned-{stem}" } },
            ],
            "edges": [
                { "from": "split", "to": "save" },
                { "from": "save", "to": "turn" },
                { "from": "turn", "to": "more" },
            ],
        },
        "inputs": inputs, "job_id": "job",
    }));
    let job = desk.state.begin_job("job");
    // Room for one message: the run waits until the reader took it.
    let (sender, mut receiver) = tokio::sync::mpsc::channel(1);
    let reporter = ProgressReporter::new("job".into(), sender);
    let run = async {
        let report = run_on_files(&desk.state, &args, &reporter, job.cancel.clone()).await;
        drop(reporter);
        report
    };
    let user = async {
        let mut started = Vec::new();
        while let Some(event) = receiver.recv().await {
            if let ProgressEvent::Progress {
                label: Some(ProgressText::PipelineNode { step, .. }),
                ..
            } = event
            {
                started.push(step);
                if Some(step) == at {
                    job.cancel.cancel();
                }
            }
        }
        started
    };
    tokio::join!(run, user)
}

/// A run over a list is one job: also a file that an earlier Save step made
/// is not there after a cancel.
#[tokio::test]
async fn a_cancelled_pipeline_run_leaves_no_result() {
    for at in [Some(1), Some(2), Some(3), None] {
        let desk = Desk::new().await;
        desk.cancel_at(at.is_none().then_some(Moment::End));
        let report = cancelled_run(&desk, at).await;
        assert_eq!((report.success, report.failed), (0, 1), "at {at:?}");
        assert_eq!(report.errors[0].error.key, "cancelled", "at {at:?}");
        assert_eq!(report.files_written, 0, "at {at:?}");
        let out = Path::new(&desk.at("out")).read_dir();
        let files = out.map_or(0, |files| files.count());
        assert_eq!(files, 0, "at {at:?}");
    }
    let desk = Desk::new().await;
    let report = cancelled_run(&desk, Some(9)).await;
    assert_eq!(
        (report.success, report.files_written),
        (1, 8),
        "nobody cancels"
    );
}

/// Who counts the files or parts that a job starts after a cancel.
enum Parts {
    /// A tool of `Desk::run`: it says its share after each part.
    Tool(&'static str),
    /// A test with this name.
    Test(&'static str),
    /// The job has one file, or one program that does all its pages.
    One,
}

const PARTS: [(&str, Parts); 18] = [
    ("merge_pdfs_cmd", Parts::Tool("merge")),
    ("split_pdf_cmd", Parts::Tool("split")),
    ("convert_to_pdf_cmd", Parts::Tool("pictures to PDF")),
    ("compare_visual_cmd", Parts::Tool("compare")),
    (
        "ocr_pdf_cmd",
        Parts::Test("a_cancelled_ocr_does_not_begin_each_page"),
    ),
    (
        "pipeline_run_cmd",
        Parts::Test("a_cancelled_pipeline_run_begins_no_other_step"),
    ),
    (
        "pipeline_run_on_folder_cmd",
        Parts::Test("a_cancel_between_two_files_keeps_and_counts_the_finished_one"),
    ),
    (
        "render_pages_cmd",
        Parts::Test("a_cancelled_print_leaves_no_copy_and_no_picture_of_unsaved_values"),
    ),
    ("extract_pages_cmd", Parts::One),
    ("crop_pdf_cmd", Parts::One),
    ("compress_pdf_cmd", Parts::One),
    ("optimize_pdf_cmd", Parts::One),
    ("unlock_pdf_cmd", Parts::One),
    ("convert_pdf_export_cmd", Parts::One),
    ("compare_text_cmd", Parts::One),
    ("sign_copy_cmd", Parts::One),
    ("make_flat_copy_cmd", Parts::One),
    ("download_ocr_language", Parts::One),
];

real_test! {
    /// Oracle: fix round 1, F10: "a test cancels after part 1 of 3 and counts
    /// the parts that were started". Input: four or five parts, and a cancel
    /// after the first one. Expected: no share of a second one.
    async fn a_job_begins_no_part_after_a_cancel() {
        for (command, parts) in PARTS {
            let Parts::Tool(tool) = parts else { continue };
            let desk = Desk::new().await;
            desk.cancel_at(Some(Moment::Middle));

            let answer = desk.run(tool).await;

            assert!(matches!(answer, Err(AppError::Cancelled)), "{command}");
            assert_eq!(desk.shares().len(), 1, "{command}");
        }
    }
}

real_test! {
    /// OCR reads as many pages at one time as the PC has cores, so some of them
    /// have begun. The others do not begin.
    async fn a_cancelled_ocr_does_not_begin_each_page() {
        let pages = 4 * std::thread::available_parallelism().unwrap().get();
        let desk = Desk::new().await;
        desk.cancel_at(Some(Moment::Middle));
        let args = json!({
            "input": desk.paper("long.pdf", pages), "output": desk.at("out.pdf"), "job_id": "job",
            "options": { "language": "eng", "dpi": 72, "psm": 3, "output": "pdf_plus_text" },
        });

        let answer = run_ocr(&desk.state, read(args), |_| ()).await;

        assert!(matches!(answer, Err(AppError::Cancelled)));
        assert!(desk.shares().len() <= pages / 2);
    }
}

/// Four steps, and a cancel when the first one starts.
#[tokio::test]
async fn a_cancelled_pipeline_run_begins_no_other_step() {
    let desk = Desk::new().await;
    let (report, started) = cancelled_steps(&desk, Some(1)).await;

    assert_eq!(report.errors[0].error.key, "cancelled");
    assert_eq!(started, [1]);
}

/// The commands with a `job_id`, from the arguments in `src/bindings.ts`.
fn commands_with_a_job() -> BTreeSet<String> {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../src/bindings.ts");
    let bindings = std::fs::read_to_string(file).unwrap();
    let types = bindings.split("export type ").skip(1);
    let with_job = types.filter(|text| text.contains("job_id: string"));
    let with_job: Vec<&str> = with_job.filter_map(|text| text.split(' ').next()).collect();
    let takes_job = |command: &String| {
        let call = bindings.find(&format!("(\"{command}\"")).unwrap();
        // The arguments stand before the call, after the name of the function.
        let start = bindings[..call].rfind("=> ").unwrap();
        let line = bindings[..start].rfind('\n').unwrap();
        let args = &bindings[line..start];
        args.contains("jobId: string")
            || with_job
                .iter()
                .any(|name| args.contains(&format!(": {name}")))
    };
    let commands = commands_of_the_app().into_iter();
    // It is the cancel itself.
    let commands = commands.filter(|command| command != "cancel_job");
    commands.filter(takes_job).collect()
}

/// A new command with a job needs an entry that says who tests its cancel.
#[test]
fn each_command_with_a_job_says_who_tests_its_cancel() {
    let listed: BTreeSet<String> = JOBS.iter().map(|(name, _)| name.to_string()).collect();
    assert_eq!(listed, commands_with_a_job());
    let can_stop = JOBS
        .iter()
        .filter(|(_, cancel)| !matches!(cancel, Cancel::None(_)));
    let can_stop: BTreeSet<&str> = can_stop.map(|(name, _)| *name).collect();
    let counted = BTreeSet::from(PARTS.map(|(name, _)| name));
    assert_eq!(counted, can_stop);
    let tested: Vec<&str> = PLAIN
        .iter()
        .chain(&WITH_A_PROGRAM)
        .map(|(tool, _)| *tool)
        .collect();
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let folders = ["commands", "services"].map(|folder| source.join(folder));
    let tests = folders
        .iter()
        .flat_map(|folder| std::fs::read_dir(folder).unwrap());
    let tests = tests.map(|entry| entry.unwrap().path());
    let tests = tests.filter(|path| path.extension().is_some_and(|kind| kind == "rs"));
    let tests: String = tests
        .map(|path| std::fs::read_to_string(path).unwrap())
        .collect();
    for (command, parts) in PARTS {
        if let Parts::Test(test) = parts {
            assert!(tests.contains(&format!("fn {test}(")), "{command}: {test}");
        }
    }
    for (command, cancel) in JOBS {
        match cancel {
            Cancel::Tool(tool) => assert!(tested.contains(&tool), "{command}"),
            Cancel::Other(test) => {
                assert!(tests.contains(&format!("fn {test}(")), "{command}: {test}")
            }
            Cancel::None(reason) => assert!(!reason.is_empty(), "{command}"),
        }
    }
}
