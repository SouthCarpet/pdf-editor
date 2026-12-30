//! Each form of a lock gets one answer from each reader (plan 177 A6, fix
//! round 1, F1). The files of `tests/fixtures/locked` say with their names
//! what they are: `open` needs the password `user`, `limits` opens with none.
//! The oracle is qpdf: it asks for a password for the same files.
use super::*;
use crate::services::whole_result::page_ids;
use std::path::PathBuf;

const TEXT_OF_PAGE_1: &[u8] = b"4c6f636b656420706167652031";

pub(crate) fn folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/locked")
}

/// The files of the folder, and each one of qpdf also with its lock in the
/// trailer of a later version.
pub(crate) fn each_form() -> Vec<(String, Vec<u8>)> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(folder()).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_str().unwrap().to_string();
        if !name.ends_with(".pdf") {
            continue;
        }
        let bytes = std::fs::read(&path).unwrap();
        if name.starts_with("qpdf") {
            let lock = part(&bytes, b"14 0 obj\n", b"\nendobj");
            found.push((format!("in the trailer, {name}"), with_lock(&bytes, &lock)));
        }
        found.push((name, bytes));
    }
    found.sort();
    found
}

fn place(bytes: &[u8], word: &[u8]) -> usize {
    let mut places = bytes.windows(word.len());
    places.rposition(|part| part == word).unwrap()
}

/// What stands between the last `start` and the `end` after it.
fn part(bytes: &[u8], start: &[u8], end: &[u8]) -> String {
    let rest = &bytes[place(bytes, start) + start.len()..];
    let end = rest.windows(end.len()).position(|part| part == end);
    String::from_utf8(rest[..end.unwrap()].to_vec()).unwrap()
}

/// `bytes` with a later version, whose trailer has `lock` under `/Encrypt`.
fn with_lock(bytes: &[u8], lock: &str) -> Vec<u8> {
    let trailer = part(bytes, b"trailer", b"startxref");
    let trailer = trailer.replace("/Encrypt 14 0 R", "");
    let trailer = trailer.trim_end().strip_suffix(">>").unwrap();
    let table = part(bytes, b"startxref\n", b"\n%%EOF");
    let mut file = bytes.to_vec();
    let next = file.len();
    let update = format!(
        "xref\n0 0\ntrailer{trailer} /Prev {table} /Encrypt {lock} >>\nstartxref\n{next}\n%%EOF\n"
    );
    file.extend(update.bytes());
    file
}

/// What the readers of the guard say about a file.
#[derive(Debug, PartialEq)]
enum Answer {
    AsksForThePassword,
    Opens { pages: usize, has_lock: bool },
    Another(String),
}

fn answer(document: Result<Document, LopdfError>) -> Answer {
    match document {
        Err(LopdfError::InvalidPassword) => Answer::AsksForThePassword,
        Err(error) => Answer::Another(error.to_string()),
        Ok(document) => Answer::Opens {
            pages: page_ids(&document).map_or(0, |ids| ids.len()),
            has_lock: has_lock(&document),
        },
    }
}

#[test]
fn each_form_of_a_lock_gets_one_answer() {
    let files = each_form();
    // 21 files, and the 10 of qpdf in a second form.
    assert_eq!(files.len(), 31);
    let mut wrong = Vec::new();
    for (name, bytes) in files {
        let path = Path::new(&name);
        let expected = match name.ends_with("-open.pdf") {
            true => Answer::AsksForThePassword,
            false => Answer::Opens {
                pages: 3,
                has_lock: true,
            },
        };
        let all = answer(load_guarded_bytes(&bytes, path));
        let objects = answer(load_guarded_objects(&bytes, path));
        println!("{name}: {all:?}");
        if all != expected || objects != expected {
            wrong.push(format!("{name}: {all:?}, {objects:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The bytes are read with the key: a page has its text, not only its place.
#[test]
fn a_file_that_only_limits_changes_opens_with_its_text() {
    let mut read = 0;
    for (name, bytes) in each_form() {
        if name.ends_with("-open.pdf") {
            continue;
        }
        let document = load_guarded_bytes(&bytes, Path::new(&name)).unwrap();
        let content = document.get_page_content(page_ids(&document).unwrap()[0]);
        let has_text = content
            .windows(TEXT_OF_PAGE_1.len())
            .any(|part| part == TEXT_OF_PAGE_1);
        assert!(has_text, "{name}: {}", String::from_utf8_lossy(&content));
        read += 1;
    }
    assert_eq!(read, 15);
}

/// Unlock asks this reader: the document says that it has a lock.
#[test]
fn unlock_sees_each_form_of_a_lock() {
    for (name, bytes) in each_form() {
        let document = load_even_locked_bytes(&bytes, Path::new(&name)).unwrap();
        assert!(has_lock(&document), "{name}");
    }
}

/// A file with no lock whose trailer has the word: ISO 32000-1, 7.3.9 and
/// 7.3.10 make null of all three.
#[test]
fn an_entry_that_stands_for_null_is_no_lock() {
    let sample = std::fs::read(folder().join("../pdfs/sample.pdf")).unwrap();
    let null_object = "900 0 obj\nnull\nendobj\n";
    for (lock, more) in [("null", ""), ("900 0 R", ""), ("900 0 R", null_object)] {
        let file = with_object(&sample, more, lock);
        let expected = Answer::Opens {
            pages: 1,
            has_lock: false,
        };
        let path = Path::new("null.pdf");
        assert_eq!(
            answer(load_guarded_bytes(&file, path)),
            expected,
            "{lock} {more}"
        );
        assert_eq!(
            answer(load_guarded_objects(&file, path)),
            expected,
            "{lock} {more}"
        );
    }
}

/// Nobody knows then if the bytes are locked: no question for a password, and
/// no document.
#[test]
fn a_lock_that_nobody_can_read_is_a_damaged_file() {
    let sample = std::fs::read(folder().join("../pdfs/sample.pdf")).unwrap();
    let number = "900 0 obj\n17\nendobj\n";
    for (lock, more) in [("17", ""), ("900 0 R", number)] {
        let file = with_object(&sample, more, lock);
        let error = load_guarded_bytes(&file, Path::new("odd.pdf")).unwrap_err();
        assert_eq!(AppError::pdf_load(error).key(), "pdf_corrupted", "{lock}");
    }
}

/// `with_lock` with object 900 in the later version when `object` is not empty.
fn with_object(bytes: &[u8], object: &str, lock: &str) -> Vec<u8> {
    let mut file = bytes.to_vec();
    file.push(b'\n');
    let at = file.len();
    file.extend(object.bytes());
    let table = file.len();
    let entry = match object.is_empty() {
        true => "0 0\n".into(),
        false => format!("900 1\n{at:010} 00000 n \n"),
    };
    let (root, old) = (
        part(bytes, b"/Root ", b" R"),
        part(bytes, b"startxref\n", b"\n%%EOF"),
    );
    let trailer = format!("<< /Size 901 /Root {root} R /Prev {old} /Encrypt {lock} >>");
    file.extend(format!("xref\n{entry}trailer\n{trailer}\nstartxref\n{table}\n%%EOF\n").bytes());
    file
}

/// Bytes before the header move each offset.
#[test]
fn a_lock_in_the_trailer_is_found_behind_other_bytes() {
    for kind in ["open", "limits"] {
        let bytes = std::fs::read(folder().join(format!("mupdf-aes256-{kind}.pdf"))).unwrap();
        let file = [b"a line of a mail program\r\n".as_slice(), &bytes].concat();
        let answer = answer(load_guarded_bytes(&file, Path::new("mail.pdf")));
        match kind {
            "open" => assert_eq!(answer, Answer::AsksForThePassword),
            _ => assert_eq!(
                answer,
                Answer::Opens {
                    pages: 3,
                    has_lock: true
                }
            ),
        }
    }
}

/// lopdf answers `is_encrypted` only for a reference, so the question stands
/// in `pdf_guard.rs` alone.
#[test]
fn only_the_guard_asks_lopdf_about_a_lock() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut asked = Vec::new();
    for entry in walkdir::WalkDir::new(root) {
        let path = entry.unwrap().into_path();
        let name = path.file_name().unwrap().to_str().unwrap();
        if !name.ends_with(".rs") || name.starts_with("pdf_guard") || name == "lock_tests.rs" {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        let lines = text.lines().filter(|line| line.contains(".is_encrypted()"));
        asked.extend(lines.map(|line| format!("{}: {}", path.display(), line.trim())));
    }
    assert!(asked.is_empty(), "use pdf_guard::has_lock: {asked:#?}");
}
