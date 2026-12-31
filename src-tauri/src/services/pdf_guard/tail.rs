//! Bytes after the end of a file.
//!
//! A mail program or a web server can add bytes to a PDF. MuPDF and
//! Ghostscript still read it. lopdf looks for the end only in the last 512
//! bytes, and qpdf in the last 1,000. So both get the file with no such tail.
//! The file on the disk stays, and what appends to it starts from all its
//! bytes.
//!
//! A part of a later version looks like a tail too: the last save was cut, and
//! its bytes stand after the end of the version before. Without them the file
//! opens as the old version, and nobody says a word. So bytes with a word of
//! the structure of a PDF are no tail, and the file is damaged.
use super::LopdfError;

const HEADER: &[u8] = b"%PDF-";
const END: &[u8] = b"%%EOF";
/// lopdf looks for `startxref` in so many bytes before the end.
const NEAR_THE_END: usize = 25;
/// Words that a later version has (ISO 32000-1, 7.3.10 and 7.5). Some programs
/// write the header once more.
const OF_A_VERSION: [&[u8]; 7] = [
    HEADER,
    b"obj",
    b"endobj",
    b"endstream",
    b"xref",
    b"startxref",
    b"trailer",
];

/// The part of `bytes` up to the end of its last version. An error when a part
/// of a later version comes after it.
pub(super) fn without_tail(bytes: &[u8]) -> Result<&[u8], LopdfError> {
    let Some(end) = end_of_last_version(bytes) else {
        return Ok(bytes);
    };
    let (file, tail) = bytes.split_at(end);
    let is_version = OF_A_VERSION.iter().any(|word| has_word(tail, word));
    match is_version || is_begun_version(tail) {
        true => Err(LopdfError::InvalidOffset(end)),
        false => Ok(file),
    }
}

/// The word `%%EOF` alone can stand in a tail too. The one of a version comes
/// after the place of its table.
fn end_of_last_version(bytes: &[u8]) -> Option<usize> {
    let is_end = |at: &usize| {
        let before = &bytes[at.saturating_sub(NEAR_THE_END)..*at];
        bytes[*at..].starts_with(END) && has_word(before, b"startxref")
    };
    let at = (0..bytes.len()).rev().find(is_end)?;
    Some(at + END.len())
}

/// True when `word` stands in `bytes` with no letter beside it. "object" in a
/// text of a mail is no "obj".
fn has_word(bytes: &[u8], word: &[u8]) -> bool {
    let is_letter = |at: Option<usize>| {
        let byte = at.and_then(|at| bytes.get(at));
        byte.is_some_and(u8::is_ascii_alphabetic)
    };
    let mut places = bytes.windows(word.len()).enumerate();
    places.any(|(at, part)| {
        part == word && !is_letter(at.checked_sub(1)) && !is_letter(Some(at + word.len()))
    })
}

/// True when `tail` is the start of the first line of a version, such as
/// "12 0 ob": the cut stands before the end of its first word. A web server can
/// leave a "0" after a file, and that is no number of an object.
fn is_begun_version(tail: &[u8]) -> bool {
    let is_space = |byte: &u8| byte.is_ascii_whitespace() || *byte == 0;
    let words = tail.split(is_space).filter(|word| !word.is_empty());
    let words: Vec<&[u8]> = words.take(4).collect();
    let is_number = |word: &[u8]| word.iter().all(u8::is_ascii_digit);
    let is_object = |word: &[u8]| is_number(word) && !word.starts_with(b"0");
    match words[..] {
        [word] => is_object(word) || b"xref".starts_with(word) || HEADER.starts_with(word),
        [number, version] => is_object(number) && is_number(version),
        [number, version, word] => {
            is_object(number) && is_number(version) && b"obj".starts_with(word)
        }
        _ => false,
    }
}
