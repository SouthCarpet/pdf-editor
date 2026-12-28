//! Plan 177 A6: a page that a document does not have stops each page tool and
//! each page step before any work. Before, they left the page out and said
//! that all is done.
use super::option_proof_tests::{pages, widths, Desk};
use crate::commands::extract::{extract, ExtractArgs};
use crate::commands::split::{split_into_files, SplitArgs};
use crate::error::Reason;
use crate::pipeline::dag::NodeKind;
use crate::services::pdf_editor;
use std::path::{Path, PathBuf};

fn three(desk: &Desk, name: &str) -> String {
    desk.save(
        name,
        &mut pages(&[(101, 200, ""), (102, 200, ""), (103, 200, "")]),
    )
}

#[tokio::test]
async fn extract_and_split_stop_for_a_page_that_does_not_exist() {
    let desk = Desk::new();
    let input = three(&desk, "in.pdf");
    let take = |pages: &[u32]| {
        let args = ExtractArgs {
            input: input.clone(),
            pages: pages.to_vec(),
            output: desk.text("made.pdf"),
            job_id: "extract".into(),
        };
        extract(&desk.state, args)
    };
    let cut = |ranges: &[[u32; 2]]| {
        let args = SplitArgs {
            input: input.clone(),
            ranges: ranges.to_vec(),
            out_dir: desk.text("parts"),
            job_id: "split".into(),
        };
        split_into_files(&desk.state, args)
    };

    assert_eq!(take(&[1, 4]).await.unwrap_err().key(), "page_missing");
    assert_eq!(take(&[]).await.unwrap_err().key(), "no_pages");
    assert_eq!(
        cut(&[[1, 2], [3, 9]]).await.unwrap_err().key(),
        "page_missing"
    );
    assert_eq!(cut(&[[0, 2]]).await.unwrap_err().key(), "page_missing");
    assert_eq!(cut(&[]).await.unwrap_err().key(), "no_ranges");
    assert!(!desk.at("made.pdf").exists());
    assert!(!desk.at("parts").exists());
    assert_eq!(desk.work_files(), 0);
}

/// "3-1" is a range that people type, and it means 1 to 3.
#[tokio::test]
async fn a_range_that_runs_back_is_the_same_range() {
    let desk = Desk::new();
    let input = three(&desk, "in.pdf");

    let parts = desk
        .step(
            NodeKind::Split {
                ranges: vec![[3, 1]],
            },
            &input,
        )
        .await;

    assert_eq!(widths(&parts[0]), [101.0, 102.0, 103.0]);
}

/// The page tools of the workspace: delete, turn and move.
#[tokio::test]
async fn the_other_page_tools_stop_for_a_page_that_does_not_exist() {
    let desk = Desk::new();
    let input = PathBuf::from(three(&desk, "in.pdf"));
    let out = desk.at("out.pdf");
    let refused = |made: anyhow::Result<()>| {
        let reason = made.unwrap_err().downcast::<Reason>().unwrap();
        assert_eq!(reason, Reason::PageMissing { page: 4 });
        assert!(!out.exists());
    };

    refused(pdf_editor::delete_pages(&input, &[4], &out));
    refused(pdf_editor::rotate_pages(&input, &[(4, 90)], &out));
    refused(pdf_editor::reorder_pages(&input, &[1, 4], &out));
}

/// Input: a file with three pages and one with one page. Expected: a step that
/// names page 2 writes nothing for the first file.
#[tokio::test]
async fn a_step_asks_each_file_before_it_works_on_the_first() {
    let steps = [
        NodeKind::Extract { pages: vec![2] },
        NodeKind::Split {
            ranges: vec![[1, 2]],
        },
        NodeKind::OrganizeDelete { pages: vec![2] },
        NodeKind::OrganizeRotate {
            rotations: vec![[2, 90]],
        },
        NodeKind::OrganizeReorder {
            new_order: vec![2, 1],
        },
    ];
    for step in steps {
        let desk = Desk::new();
        let long = three(&desk, "long.pdf");
        let short = desk.save("short.pdf", &mut pages(&[(50, 50, "")]));
        let name = format!("{step:?}");

        let report = desk.run_step(step, &[long, short.clone()]).await;

        let errors: Vec<_> = report
            .errors
            .iter()
            .map(|error| error.error.key.as_str())
            .collect();
        assert_eq!(errors, ["page_missing", "run_stopped"], "{name}");
        assert_eq!(
            Path::new(&report.errors[0].input),
            Path::new(&short),
            "{name}"
        );
        assert_eq!(report.files_written, 0, "{name}");
        assert!(!desk.at("out").exists(), "{name}");
    }
}
