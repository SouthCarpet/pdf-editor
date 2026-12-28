//! Plan 177 A1, fix round 1, finding 1 (spec 6.8 "Safe save", anti-goal
//! "a save can leave the user's PDF broken or half written"): a tool that
//! writes into a path the user chose writes into the app work folder first
//! and then replaces the target with `util::atomic_write`.
//!
//! One test per write mechanism: Pipeline Save (a copy), a qpdf command, a
//! gs command, a multi-file output (Split) and Convert import. Each holds
//! the target open with no sharing (as Acrobat does) or makes the tool fail,
//! then checks that the target keeps its bytes, that the error names the
//! cause, and that neither the target folder nor the work folder keeps a
//! temp or work file. The qpdf and gs tests run the real sidecars, so they
//! need `--features sidecar-tests`, like the other sidecar tests.

use crate::app_state::AppState;
use crate::error::AppError;
use crate::pipeline::dag::{NodeKind, Pipeline, PipelineEdge, PipelineNode};
use crate::pipeline::executor::run_pipeline;
use crate::pipeline::run_outputs::RunOutputs;
use crate::util::progress::ProgressReporter;
use sqlx::sqlite::SqlitePoolOptions;
use std::path::{Path, PathBuf};
use tempfile::TempDir;
use tokio_util::sync::CancellationToken;

const SAMPLE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/pdfs/sample.pdf"
);
const ORIGINAL: &[u8] = b"the user's own file";

/// A target folder, a work folder and an `AppState` that uses it.
struct Setup {
    out: TempDir,
    work: TempDir,
    state: AppState,
}

fn setup() -> Setup {
    let work = tempfile::tempdir().unwrap();
    let pool = SqlitePoolOptions::new()
        .connect_lazy("sqlite::memory:")
        .unwrap();
    let state = AppState::new(pool).with_work_root(work.path().to_path_buf());
    Setup {
        out: tempfile::tempdir().unwrap(),
        work,
        state,
    }
}

impl Setup {
    /// A file in the target folder with the user's bytes.
    fn users_file(&self, name: &str) -> PathBuf {
        let path = self.out.path().join(name);
        std::fs::write(&path, ORIGINAL).unwrap();
        path
    }

    /// The target folder holds only `names`, and the work folder is empty.
    fn assert_only(&self, names: &[&str]) {
        assert_eq!(entries(self.out.path()), names, "target folder");
        assert_eq!(
            entries(self.work.path()),
            Vec::<String>::new(),
            "work folder"
        );
    }
}

fn entries(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// Holds `path` open with no sharing, so nothing can replace it.
fn hold_open(path: &Path) -> std::fs::File {
    use std::os::windows::fs::OpenOptionsExt;
    std::fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(path)
        .unwrap()
}

fn assert_file_locked<T: std::fmt::Debug>(outcome: &Result<T, AppError>) {
    assert!(
        matches!(outcome, Err(AppError::IoError { detail }) if detail == "file_locked"),
        "expected io_error file_locked, got {outcome:?}"
    );
}

/// `path` still holds the user's bytes (a short message, not a byte dump).
fn assert_users_bytes(path: &Path) {
    let bytes = std::fs::read(path).unwrap();
    assert!(
        bytes == ORIGINAL,
        "{} was replaced: {} bytes, starts {:?}",
        path.display(),
        bytes.len(),
        String::from_utf8_lossy(&bytes[..bytes.len().min(16)])
    );
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

#[tokio::test]
async fn pipeline_save_over_a_locked_file_keeps_its_bytes() {
    let s = setup();
    let target = s.users_file("sample.pdf");
    let pipeline = Pipeline {
        nodes: vec![
            PipelineNode {
                id: "open".into(),
                kind: NodeKind::OpenFile {
                    paths: vec![SAMPLE.into()],
                },
            },
            PipelineNode {
                id: "save".into(),
                kind: NodeKind::Save {
                    dir: text(s.out.path()),
                    name_template: "{stem}".into(),
                },
            },
        ],
        edges: vec![PipelineEdge {
            from: "open".into(),
            to: "save".into(),
        }],
    };
    let (tx, _rx) = tokio::sync::mpsc::channel(64);
    let reporter = ProgressReporter::new("pipeline-save".into(), tx);

    let holder = hold_open(&target);
    let outcome = run_pipeline(
        &s.state,
        &pipeline,
        &[],
        &reporter,
        CancellationToken::new(),
        &RunOutputs::new(&pipeline, &[]),
    )
    .await;
    drop(holder);

    assert_file_locked(&outcome);
    assert_users_bytes(&target);
    s.assert_only(&["sample.pdf"]);
}

/// Split writes two files. The second is open in another program: its
/// bytes stay, and the error names the cause.
#[tokio::test]
async fn split_with_a_locked_second_file_keeps_its_bytes() {
    let s = setup();
    let second = s.users_file("sample_02.pdf");
    let args = crate::commands::split::SplitArgs {
        input: SAMPLE.into(),
        ranges: vec![[1, 1], [1, 1]],
        out_dir: text(s.out.path()),
        job_id: "split-locked".into(),
    };

    let holder = hold_open(&second);
    let outcome = crate::commands::split::split_into_files(&s.state, args).await;
    drop(holder);

    assert_file_locked(&outcome);
    assert_users_bytes(&second);
    s.assert_only(&["sample_01.pdf", "sample_02.pdf"]);
}

#[tokio::test]
async fn convert_import_over_a_locked_file_keeps_its_bytes() {
    let s = setup();
    let inputs = tempfile::tempdir().unwrap();
    let image = inputs.path().join("page.png");
    image::RgbaImage::from_pixel(4, 4, image::Rgba([10, 20, 30, 255]))
        .save(&image)
        .unwrap();
    let target = s.users_file("scan.pdf");
    let args = crate::commands::convert_import::ImportArgs {
        inputs: vec![text(&image)],
        output: text(&target),
        job_id: "import-locked".into(),
        page_size: None,
        custom_width_mm: None,
        custom_height_mm: None,
        orientation: None,
        margins: None,
        custom_margin_mm: None,
        image_fit: None,
        arrangement: None,
    };

    let holder = hold_open(&target);
    let outcome = crate::commands::convert_import::convert_to_pdf(&s.state, args).await;
    drop(holder);

    assert_file_locked(&outcome);
    assert_users_bytes(&target);
    s.assert_only(&["scan.pdf"]);
}

/// A PDF that Ghostscript reads as PostScript, because of its first line, and
/// that stops on an unknown operator. The app can count its page, so the run
/// starts (plan 177 A6). Ghostscript opens its output file before it reads the
/// input, so before this fix the failed run left a broken PDF in place of the
/// user's file.
fn postscript_error_input(folder: &Path) -> PathBuf {
    let path = folder.join("broken-input.pdf");
    let mut bytes = b"%!PS\nthis_operator_is_undefined\n".to_vec();
    bytes.extend(std::fs::read(SAMPLE).unwrap());
    std::fs::write(&path, bytes).unwrap();
    path
}

fn compress_args(input: &Path, output: &Path) -> crate::commands::compress::CompressArgs {
    crate::commands::compress::CompressArgs {
        input: text(input),
        output: text(output),
        preset: crate::commands::compress::CompressionPresetDto::Recommended,
        job_id: "compress-test".into(),
        custom_quality: None,
        custom_dpi: None,
        color_dpi: None,
        gray_dpi: None,
        mono_dpi: None,
        color_mode: None,
        filter: None,
        downsample: None,
        remove_exif: None,
    }
}

#[cfg_attr(
    not(feature = "sidecar-tests"),
    ignore = "requires the real ghostscript binary; --features sidecar-tests"
)]
#[tokio::test]
async fn gs_compress_that_fails_keeps_the_users_file() {
    let s = setup();
    let inputs = tempfile::tempdir().unwrap();
    let target = s.users_file("compressed.pdf");
    let args = compress_args(&postscript_error_input(inputs.path()), &target);

    let outcome = crate::commands::compress::compress_pdf(&s.state, args).await;

    assert!(
        matches!(outcome, Err(AppError::SidecarFailed { .. })),
        "{outcome:?}"
    );
    assert_users_bytes(&target);
    s.assert_only(&["compressed.pdf"]);
}

#[cfg_attr(
    not(feature = "sidecar-tests"),
    ignore = "requires the real ghostscript binary; --features sidecar-tests"
)]
#[tokio::test]
async fn gs_compress_over_a_locked_file_keeps_its_bytes() {
    let s = setup();
    let target = s.users_file("compressed.pdf");
    let args = compress_args(Path::new(SAMPLE), &target);

    let holder = hold_open(&target);
    let outcome = crate::commands::compress::compress_pdf(&s.state, args).await;
    drop(holder);

    assert_file_locked(&outcome);
    assert_users_bytes(&target);
    s.assert_only(&["compressed.pdf"]);
}

/// qpdf repairs a damaged file, writes the output and exits with code 3
/// ("succeeded with warnings"), which the app reports as a failure. Before
/// this fix the user's file was already replaced at that point.
#[cfg_attr(
    not(feature = "sidecar-tests"),
    ignore = "requires the real qpdf binary; --features sidecar-tests"
)]
#[tokio::test]
async fn qpdf_unlock_that_fails_keeps_the_users_file() {
    let s = setup();
    let inputs = tempfile::tempdir().unwrap();
    let damaged = inputs.path().join("damaged.pdf");
    std::fs::write(
        &damaged,
        b"%PDF-1.4\n1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj\n\
          2 0 obj<</Type/Pages/Kids[3 0 R]/Count 1>>endobj\n\
          3 0 obj<</Type/Page/Parent 2 0 R/MediaBox[0 0 10 10]/Contents 4 0 R>>endobj\n\
          4 0 obj<</Length 99999>>stream\nBT ET\nendstream endobj\n\
          trailer<</Root 1 0 R>>\n%%EOF",
    )
    .unwrap();
    let target = s.users_file("unlocked.pdf");
    let args = crate::commands::unlock::UnlockArgs {
        input: text(&damaged),
        output: text(&target),
        password: None,
        job_id: "unlock-damaged".into(),
    };

    let outcome = crate::commands::unlock::unlock_pdf(&s.state, args).await;

    assert!(
        matches!(outcome, Err(AppError::SidecarFailed { exit_code: 3, .. })),
        "{outcome:?}"
    );
    assert_users_bytes(&target);
    s.assert_only(&["unlocked.pdf"]);
}

/// Fix round 2, finding 5. Behaviour: Save copies its work file to the
/// user's file. Input: a plain work file with the bytes "new bytes".
/// Expected: the target holds "new bytes".
#[tokio::test]
async fn save_document_copies_a_plain_work_file_to_the_target() {
    let s = setup();
    let target = s.users_file("form.pdf");
    let staged = s.work.path().join("annotations-1.pdf");
    std::fs::write(&staged, b"new bytes").unwrap();

    let outcome = crate::commands::workspace::replace_document(
        s.work.path().to_path_buf(),
        text(&staged),
        target.clone(),
        None,
    )
    .await;

    assert!(outcome.is_ok(), "{outcome:?}");
    assert_eq!(std::fs::read(&target).unwrap(), b"new bytes");
}

/// Fix round 2, finding 5. Behaviour: Save never copies a linked work file
/// to the user's file. Input: the work file of the save is a second name
/// (hard link) of a file outside the work folder. Expected (the brief of
/// fix round 2): the save is refused, and the target keeps its bytes.
#[tokio::test]
async fn save_document_refuses_a_hard_linked_work_file_and_keeps_the_target() {
    let s = setup();
    let target = s.users_file("form.pdf");
    let other = tempfile::tempdir().unwrap();
    let other_file = other.path().join("contract.pdf");
    std::fs::write(&other_file, b"another document").unwrap();
    let staged = s.work.path().join("annotations-1.pdf");
    std::fs::hard_link(&other_file, &staged).unwrap();

    let outcome = crate::commands::workspace::replace_document(
        s.work.path().to_path_buf(),
        text(&staged),
        target.clone(),
        None,
    )
    .await;

    assert!(
        matches!(outcome, Err(AppError::InvalidArgument { .. })),
        "{outcome:?}"
    );
    assert_users_bytes(&target);
}

/// Plan 177 A5, controller call 22: the guard of a signed file holds for
/// every tool, because each of them ends in the same replace.
const SIGNED: &[u8] = include_bytes!("../../tests/fixtures/signed/pyhanko-rsa.pdf");

fn assert_signed_file_kept<T: std::fmt::Debug>(outcome: &Result<T, AppError>, target: &Path) {
    assert!(
        matches!(outcome, Err(AppError::IoError { detail }) if detail == "signed_file_kept"),
        "expected io_error signed_file_kept, got {outcome:?}"
    );
    assert!(std::fs::read(target).unwrap() == SIGNED, "it was replaced");
}

#[tokio::test]
async fn split_keeps_a_signed_file_with_the_name_of_a_part() {
    let s = setup();
    let second = s.users_file("sample_02.pdf");
    std::fs::write(&second, SIGNED).unwrap();
    let args = crate::commands::split::SplitArgs {
        input: SAMPLE.into(),
        ranges: vec![[1, 1], [1, 1]],
        out_dir: text(s.out.path()),
        job_id: "split-signed".into(),
    };

    let outcome = crate::commands::split::split_into_files(&s.state, args).await;

    assert_signed_file_kept(&outcome, &second);
    s.assert_only(&["sample_01.pdf", "sample_02.pdf"]);
}

#[tokio::test]
async fn merge_keeps_a_signed_target() {
    let s = setup();
    let target = s.users_file("merged.pdf");
    std::fs::write(&target, SIGNED).unwrap();
    let args = crate::commands::merge::MergeArgs {
        inputs: vec![SAMPLE.into(), SAMPLE.into()],
        output: text(&target),
        job_id: "merge-signed".into(),
    };

    let outcome = crate::commands::merge::merge_into(&args, |_| ()).await;

    assert_signed_file_kept(&outcome, &target);
    s.assert_only(&["merged.pdf"]);
}

/// The save of an open document. A stamp of the last save opens the way only
/// into a copy whose signature is already broken.
#[tokio::test]
async fn save_document_replaces_only_the_broken_copy_of_its_own_tab() {
    let s = setup();
    let target = s.users_file("copy.pdf");
    let staged = s.work.path().join("annotations-1.pdf");
    std::fs::write(&staged, b"new bytes").unwrap();
    let save = |expected| {
        let work = s.work.path().to_path_buf();
        crate::commands::workspace::replace_document(work, text(&staged), target.clone(), expected)
    };
    let stamp = || Some(crate::util::file_stamp::FileStamp::of(&target).unwrap());

    std::fs::write(&target, SIGNED).unwrap();
    assert_signed_file_kept(&save(None).await, &target);
    assert_signed_file_kept(&save(stamp()).await, &target);
    let mut broken = SIGNED.to_vec();
    broken[7] = b'6';
    std::fs::write(&target, &broken).unwrap();
    assert!(save(None).await.is_err(), "another tab");
    assert_eq!(std::fs::read(&target).unwrap(), broken);

    assert!(save(stamp()).await.is_ok(), "the tab that wrote it");
    assert_eq!(std::fs::read(&target).unwrap(), b"new bytes");
}
