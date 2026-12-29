//! The encodings are the ones of ISO 32000-2, 7.9.2.2 and Annex D.3, and plain
//! UTF-8, which the standard does not allow and files have.
use super::*;
use std::path::{Path, PathBuf};

fn text(bytes: &[u8]) -> String {
    text_of(&Object::string_literal(bytes)).expect("a string has a text")
}

#[test]
fn a_name_shows_its_letters_in_each_encoding() {
    let cases: [(&str, &[u8], &str); 6] = [
        (
            "UTF-16BE",
            b"\xFE\xFF\x01\x3D\x00u\x00b\x00o\x01\x61",
            "Ľuboš",
        ),
        (
            "UTF-16LE",
            b"\xFF\xFE\x3D\x01u\x00b\x00o\x00\x61\x01",
            "Ľuboš",
        ),
        (
            "UTF-8 with a mark",
            b"\xEF\xBB\xBF\xC4\xBDubo\xC5\xA1",
            "Ľuboš",
        ),
        ("UTF-8 with no mark", b"\xC4\xBDubo\xC5\xA1", "Ľuboš"),
        ("PDFDocEncoding", b"M\xE1ria \x95 \x9D \xA0", "Mária Ł š €"),
        ("ASCII", b"person.name", "person.name"),
    ];
    for (encoding, bytes, expected) in cases {
        assert_eq!(text(bytes), expected, "{encoding}");
    }
}

#[test]
fn the_accents_of_pdf_doc_encoding_are_letters() {
    assert_eq!(text(b"\x18\x19\x1A\x1B\x1C\x1D\x1E\x1F"), "˘ˇˆ˙˝˛˚˜");
}

#[test]
fn each_line_break_is_one_break() {
    for bytes in [&b"one\rtwo"[..], b"one\ntwo", b"one\r\ntwo"] {
        assert_eq!(text(bytes), "one\ntwo", "{bytes:?}");
    }
    assert_eq!(text(b"one\r\n\r\ntwo\r\rthree"), "one\n\ntwo\n\nthree");
    assert_eq!(text(b"\xFE\xFF\x01\x3D\x00\r\x00b"), "Ľ\nb");
    assert_eq!(text(b"one\ttwo"), "one\ttwo");
}

#[test]
fn damaged_text_keeps_the_letters_that_are_there() {
    // Half a pair at the end, a unit that is half a letter, control bytes.
    assert_eq!(text(b"\xFE\xFF\x00a\x00"), "a");
    assert_eq!(text(b"\xFE\xFF\x00a\xD8\x00\x00b"), "a\u{FFFD}b");
    assert_eq!(text(b"a\x00\x01\x7Fb"), "ab");
    assert_eq!(text(b""), "");
}

#[test]
fn a_number_has_no_text() {
    assert_eq!(text_of(&Object::Integer(7)), None);
    assert_eq!(text_of(&Object::Null), None);
}

/// Each reader of a text in the app uses this module. A test may use the one
/// of lopdf: it reads what the app wrote.
#[test]
fn no_code_of_the_app_reads_a_text_with_lopdf() {
    let reader = ["decode", "_text_string"].concat();
    let mut found = Vec::new();
    for file in rust_files(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src")) {
        let name = file.to_string_lossy().replace('\\', "/");
        if name.ends_with("_tests.rs") || name.contains("_tests/") || name.ends_with("/pdf_text.rs")
        {
            continue;
        }
        let code = std::fs::read_to_string(&file).unwrap();
        let live = code.split("#[cfg(test)]").next().unwrap_or_default();
        if live.contains(&reader) {
            found.push(name);
        }
    }
    assert!(found.is_empty(), "use services::pdf_text in {found:#?}");
}

fn rust_files(folder: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files.extend(rust_files(&path));
        } else if path.extension().is_some_and(|kind| kind == "rs") {
            files.push(path);
        }
    }
    files
}
