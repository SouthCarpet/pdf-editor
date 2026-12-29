//! Plan 177 A6, controller call 28: Compare > Text reads the words that a
//! person sees, page by page, and a document with no text is never "equal".
use super::option_proof_tests::{pages, pictures, real_test, with_picture, Desk};
use crate::commands::compare::{compare_text, compare_visual, CompareArgs, CompareTextArgs};
use crate::error::AppResult;
use crate::services::text_compare::TextChangeKind::{self, Added, Removed};
use crate::services::text_compare::{TextDiffResult, TextSide};
use lopdf::{dictionary, Document, Object};
use std::future::Future;
use std::time::Duration;

/// A page of 400 x 400 points for each content, with Helvetica as `/F`.
fn written(contents: &[String]) -> Document {
    let sized: Vec<_> = contents
        .iter()
        .map(|text| (400, 400, text.as_str()))
        .collect();
    let mut doc = pages(&sized);
    let font = doc.add_object(dictionary! {
        "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica",
    });
    for page in doc.get_pages().into_values() {
        let page = doc
            .get_object_mut(page)
            .and_then(Object::as_dict_mut)
            .unwrap();
        page.set(
            "Resources",
            dictionary! { "Font" => dictionary! { "F" => font } },
        );
    }
    doc
}

/// One line of text at `x`, `y`.
fn line(size: u32, x: u32, y: u32, text: &str) -> String {
    format!("BT /F {size} Tf {x} {y} Td ({text}) Tj ET ")
}

async fn compare(desk: &Desk, left: &str, right: &str) -> AppResult<TextDiffResult> {
    let args = CompareTextArgs {
        left: left.into(),
        right: right.into(),
        job_id: "c".into(),
    };
    compare_text(&desk.state, args).await
}

/// The changes as page, kind and text.
fn changes(result: &TextDiffResult) -> Vec<(u32, TextChangeKind, &str)> {
    let mut found = Vec::new();
    for page in &result.pages {
        let changes = page.changes.iter();
        found.extend(changes.map(|change| (page.page, change.kind, change.text.as_str())));
    }
    found
}

const WITH_TEXT: TextSide = TextSide {
    has_text: true,
    picture_pages: Vec::new(),
};

real_test! {
    /// Input: two files of two pages. The second one has another price on page
    /// 2, another letter size, and draws the last line of a page first.
    /// Expected: the price is the one difference, under the number of its page.
    async fn compare_text_reads_the_words_of_both_files() {
        let desk = Desk::new();
        let left = desk.save("left.pdf", &mut written(&[
            line(12, 40, 300, "Contract of work") + &line(12, 40, 100, "Signed in Nitra"),
            line(12, 40, 300, "The price is 100 euro"),
        ]));
        let right = desk.save("right.pdf", &mut written(&[
            line(16, 60, 90, "Signed in Nitra") + &line(16, 60, 320, "Contract of work"),
            line(16, 60, 320, "The price is 250 euro"),
        ]));

        let result = compare(&desk, &left, &right).await.unwrap();

        assert_eq!(changes(&result), [(2, Removed, "100"), (2, Added, "250")]);
        assert_eq!([&result.left, &result.right], [&WITH_TEXT; 2]);
        let same = compare(&desk, &left, &left).await.unwrap();
        assert_eq!(changes(&same), []);
        assert_eq!(desk.work_files(), 0);
    }
}

real_test! {
    /// Input: a page of text, and a page that is a picture. Expected: the scan
    /// has no text and page 1 is a picture, on the side where it stands.
    async fn a_scan_says_that_it_has_no_text() {
        let desk = Desk::new();
        let text = desk.save("text.pdf", &mut written(&[line(12, 40, 300, "Hello")]));
        let mut scan = with_picture(288);
        assert_eq!(pictures(&scan).len(), 1);
        let scan = desk.save("scan.pdf", &mut scan);
        let no_text = TextSide { has_text: false, picture_pages: vec![1] };

        let result = compare(&desk, &text, &scan).await.unwrap();
        assert_eq!((&result.left, &result.right), (&WITH_TEXT, &no_text));
        assert_eq!(changes(&result), []);
        let twice = compare(&desk, &scan, &scan).await.unwrap();
        assert_eq!([&twice.left, &twice.right], [&no_text; 2]);
    }
}

real_test! {
    /// Input: 300 pages, and the same ones with another word on the last page
    /// and one page more.
    async fn a_long_document_is_compared_to_its_last_page() {
        let desk = Desk::new();
        let text = |page: usize| line(12, 40, 300, &format!("This is page number {page}"));
        let mut contents: Vec<String> = (1..=300).map(text).collect();
        let left = desk.save("left.pdf", &mut written(&contents));
        contents[299] = line(12, 40, 300, "This is page number last");
        contents.push(line(12, 40, 300, "An annex"));
        let right = desk.save("right.pdf", &mut written(&contents));

        let result = compare(&desk, &left, &right).await.unwrap();

        let expected = [(300, Removed, "300"), (300, Added, "last"), (301, Added, "An annex")];
        assert_eq!(changes(&result), expected);
    }
}

/// Runs `job` and cancels it as soon as it is known under its name.
async fn cancelled<T>(desk: &Desk, job: impl Future<Output = T>) -> T {
    tokio::pin!(job);
    loop {
        tokio::select! {
            done = &mut job => return done,
            () = tokio::time::sleep(Duration::from_millis(1)) => desk.state.cancellation.cancel("c"),
        }
    }
}

real_test! {
    async fn a_cancel_stops_both_comparisons() {
        let desk = Desk::new();
        let content = line(12, 40, 300, "Hello");
        let input = desk.save("long.pdf", &mut written(&vec![content; 200]));

        let text = cancelled(&desk, compare(&desk, &input, &input)).await;
        assert_eq!(text.unwrap_err().key(), "cancelled");
        let args = CompareArgs {
            left: input.clone(), right: input.clone(), job_id: "c".into(), dpi: 150, tolerance: 0.1,
        };
        let visual = cancelled(&desk, compare_visual(&desk.state, args)).await;
        assert_eq!(visual.unwrap_err().key(), "cancelled");
        assert_eq!(desk.work_files(), 0);
    }
}
