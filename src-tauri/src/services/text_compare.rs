//! Compare > Text: the words that a reader sees, page by page.
//!
//! mutool gives the lines of a page in the order in which the file draws them.
//! That order says nothing to a reader, and an edit moves a line to the end of
//! it. So the lines are put in the order of the page first: from the top to the
//! bottom, and from the left to the right.
use serde::{Deserialize, Serialize};
use similar::{DiffOp, TextDiff};

/// Two baselines closer than this part of the letter size are one row.
const ROW_TOLERANCE: f32 = 0.5;

#[derive(Debug, Clone, Serialize, specta::Type)]
pub struct TextDiffResult {
    /// The pages with a difference. Empty when a document has no text.
    pub pages: Vec<TextDiffPage>,
    pub left: TextSide,
    pub right: TextSide,
}

/// What one document has to compare.
#[derive(Debug, Clone, Default, PartialEq, Serialize, specta::Type)]
pub struct TextSide {
    pub has_text: bool,
    /// The pages (from 1) that are a picture with no text layer.
    pub picture_pages: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
pub struct TextDiffPage {
    /// The page number that the user sees, from 1.
    pub page: u32,
    pub changes: Vec<TextDiffChange>,
}

/// Words next to each other that only one of the two documents has.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
pub struct TextDiffChange {
    pub kind: TextChangeKind,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum TextChangeKind {
    /// Only the first document has the words.
    Removed,
    /// Only the second document has the words.
    Added,
}

/// The words of one page in the order of the page.
pub type PageWords = Vec<String>;

/// The part of the page text of mutool (`stext.json`) that Compare needs.
#[derive(Deserialize)]
struct Page {
    blocks: Vec<Block>,
}

#[derive(Deserialize)]
struct Block {
    /// A block of another kind (a picture) has none.
    #[serde(default)]
    lines: Vec<Line>,
}

#[derive(Deserialize)]
struct Line {
    x: f32,
    y: f32,
    font: Font,
    text: String,
}

#[derive(Deserialize)]
struct Font {
    size: f32,
}

/// The words of each page in `json`, the text of a document as mutool gives it.
pub fn words_of_pages(json: &str) -> serde_json::Result<Vec<PageWords>> {
    let pages: Vec<Page> = serde_json::from_str(json)?;
    Ok(pages.into_iter().map(words_of).collect())
}

fn words_of(page: Page) -> PageWords {
    let lines = page.blocks.into_iter().flat_map(|block| block.lines);
    let rows = rows_of(lines.collect());
    let lines = rows.iter().flatten();
    lines
        .flat_map(|line| line.text.split_whitespace())
        .map(str::to_string)
        .collect()
}

/// The lines as rows from the top to the bottom, each from the left.
fn rows_of(mut lines: Vec<Line>) -> Vec<Vec<Line>> {
    lines.sort_by(|a, b| a.y.total_cmp(&b.y));
    let mut rows: Vec<Vec<Line>> = Vec::new();
    for line in lines {
        match rows.last_mut() {
            Some(row) if line.y - row[0].y <= row[0].font.size * ROW_TOLERANCE => row.push(line),
            _ => rows.push(vec![line]),
        }
    }
    for row in &mut rows {
        row.sort_by(|a, b| a.x.total_cmp(&b.x));
    }
    rows
}

/// The differences of each page number. A page that only one document has
/// differs with all its words.
pub fn differences(left: &[PageWords], right: &[PageWords]) -> Vec<TextDiffPage> {
    let count = left.len().max(right.len());
    let pages = (0..count).map(|index| TextDiffPage {
        page: index as u32 + 1,
        changes: changes(words_at(left, index), words_at(right, index)),
    });
    pages.filter(|page| !page.changes.is_empty()).collect()
}

fn words_at(pages: &[PageWords], index: usize) -> &[String] {
    pages.get(index).map_or(&[], Vec::as_slice)
}

fn as_text(words: &[String]) -> Vec<&str> {
    words.iter().map(String::as_str).collect()
}

fn changes(left: &[String], right: &[String]) -> Vec<TextDiffChange> {
    let (left, right) = (as_text(left), as_text(right));
    let diff = TextDiff::from_slices(&left, &right);
    diff.ops()
        .iter()
        .filter(|op| !matches!(op, DiffOp::Equal { .. }))
        .flat_map(|op| {
            let removed = (TextChangeKind::Removed, left[op.old_range()].join(" "));
            let added = (TextChangeKind::Added, right[op.new_range()].join(" "));
            [removed, added]
        })
        .filter(|(_, text)| !text.is_empty())
        .map(|(kind, text)| TextDiffChange { kind, text })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(x: f32, y: f32, text: &str) -> String {
        format!(r#"{{"wmode":0,"x":{x},"y":{y},"font":{{"size":12}},"text":"{text}"}}"#)
    }

    fn page(lines: &[String]) -> String {
        let lines = lines.join(",");
        format!(r#"[{{"blocks":[{{"type":"image"}},{{"type":"text","lines":[{lines}]}}]}}]"#)
    }

    fn words(text: &[&str]) -> Vec<PageWords> {
        let words = |page: &&str| page.split_whitespace().map(str::to_string).collect();
        text.iter().map(words).collect()
    }

    fn change(kind: TextChangeKind, text: &str) -> TextDiffChange {
        TextDiffChange {
            kind,
            text: text.into(),
        }
    }

    /// The file draws the last line first. A reader starts at the top.
    #[test]
    fn the_words_follow_the_page_and_not_the_file() {
        let drawn = [
            line(20.0, 250.0, "low"),
            line(120.0, 51.0, "right side"),
            line(20.0, 50.0, "left"),
        ];

        let words = words_of_pages(&page(&drawn)).unwrap();

        assert_eq!(words, [["left", "right", "side", "low"]]);
    }

    #[test]
    fn a_changed_word_is_one_removed_and_one_added_word_on_its_page() {
        let left = words(&["same", "the price is 100 euro"]);
        let right = words(&["same", "the price is 250 euro"]);

        let found = differences(&left, &right);

        let changes = vec![
            change(TextChangeKind::Removed, "100"),
            change(TextChangeKind::Added, "250"),
        ];
        assert_eq!(found, [TextDiffPage { page: 2, changes }]);
    }

    #[test]
    fn words_next_to_each_other_are_one_change() {
        let found = differences(&words(&["a d"]), &words(&["a b c d"]));

        let changes = vec![change(TextChangeKind::Added, "b c")];
        assert_eq!(found, [TextDiffPage { page: 1, changes }]);
    }

    #[test]
    fn a_page_that_only_one_document_has_is_a_difference() {
        let found = differences(&words(&["one", "two words"]), &words(&["one"]));

        let changes = vec![change(TextChangeKind::Removed, "two words")];
        assert_eq!(found, [TextDiffPage { page: 2, changes }]);
    }

    #[test]
    fn equal_words_are_no_difference() {
        let text = words(&["the same text", ""]);

        assert_eq!(differences(&text, &text), []);
    }
}
