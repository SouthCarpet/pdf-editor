//! A file with bytes after its end, and a file whose last version is cut. The
//! oracle for the first one is the same file with no such bytes. MuPDF and
//! Ghostscript read each of these tails too.
use super::lock_tests::each_form;
use super::*;
use crate::services::whole_result::page_ids;
use lopdf::{dictionary, IncrementalDocument, Stream};

const SIZES: [usize; 4] = [513, 600, 5_000, 1_000_000];

/// `size` bytes that repeat `part`.
fn repeated(part: &[u8], size: usize) -> Vec<u8> {
    part.iter().copied().cycle().take(size).collect()
}

/// As many whole lines as `size` holds, then spaces.
fn whole_lines(line: &[u8], size: usize) -> Vec<u8> {
    let mut lines = line.repeat(size / line.len());
    lines.resize(size, b' ');
    lines
}

/// Bytes with no order, the same ones in each run.
fn random(size: usize) -> Vec<u8> {
    let mut state = 0x2545_F491_4F6C_DD1D_u64;
    let next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state as u8
    };
    std::iter::repeat_with(next).take(size).collect()
}

/// Each kind of a tail that means nothing.
pub(crate) fn each_tail(size: usize) -> Vec<(&'static str, Vec<u8>)> {
    let mail = b"\n<html><p>This object was checked: 1 0 0.</p></html>\n";
    vec![
        ("null bytes", vec![0; size]),
        ("spaces", vec![b' '; size]),
        ("line ends", repeated(b"\r\n", size)),
        ("HTML", whole_lines(mail, size)),
        ("random bytes", random(size)),
        (
            "the word of the end",
            repeated(b"\n%%EOF of the mail", size),
        ),
        // The guard against a deep nest must not look here.
        ("brackets", vec![b'['; size]),
    ]
}

/// `bytes` with a later version that adds a content of 2,000 bytes.
pub(crate) fn with_later_version(bytes: &[u8]) -> Vec<u8> {
    let before = load_guarded_bytes(bytes, Path::new("test.pdf")).unwrap();
    let mut both = IncrementalDocument::create_from(bytes.to_vec(), before);
    let content = Stream::new(dictionary! {}, vec![b'%'; 2_000]);
    both.new_document.add_object(content);
    let mut after = Vec::new();
    both.save_to(&mut after).unwrap();
    assert!(after.starts_with(bytes), "the edit is an append");
    after
}

fn fixture(name: &str) -> Vec<u8> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    std::fs::read(folder.join(name)).unwrap()
}

/// A file with a table, and one with an xref stream and object streams.
fn each_structure() -> Vec<(&'static str, Vec<u8>)> {
    let table = fixture("pdfs/sample.pdf");
    let mut document = load_guarded_bytes(&table, Path::new("test.pdf")).unwrap();
    let mut streams = Vec::new();
    document.save_modern(&mut streams).unwrap();
    let has = |bytes: &[u8], word: &[u8]| bytes.windows(word.len()).any(|part| part == word);
    assert!(has(&table, b"trailer") && !has(&streams, b"trailer"));
    assert!(has(&streams, b"/ObjStm"));
    vec![("a table", table), ("streams", streams)]
}

/// What both readers say: the number of pages and the lock, or the error.
fn answers(bytes: &[u8]) -> [Result<(usize, bool), String>; 2] {
    let path = Path::new("test.pdf");
    let documents = [
        load_guarded_bytes(bytes, path),
        load_guarded_objects(bytes, path),
    ];
    documents.map(|document| match document {
        Ok(document) => Ok((page_ids(&document).unwrap().len(), has_lock(&document))),
        Err(error) => Err(AppError::pdf_load(error).key().to_string()),
    })
}

#[test]
fn a_tail_changes_nothing_for_a_reader() {
    for (name, bytes) in each_structure() {
        let expected = answers(&bytes);
        assert!(expected[0].is_ok(), "{name}");
        for size in SIZES {
            for (tail, added) in each_tail(size) {
                let longer = [&bytes[..], &added].concat();
                assert_eq!(answers(&longer), expected, "{name}, {tail}, {size}");
            }
        }
    }
}

/// The end of an answer that a web server sends in parts, and a number that no
/// object has: an object number has no zero before it.
#[test]
fn a_zero_after_the_end_is_no_start_of_a_version() {
    for (name, bytes) in each_structure() {
        for tail in [&b"\r\n0\r\n\r\n"[..], b"01", b"0 0"] {
            let longer = [&bytes[..], tail].concat();
            assert_eq!(answers(&longer), answers(&bytes), "{name}, {tail:?}");
        }
    }
}

/// The lock of a file moves in the same bytes, so its place must not count
/// from the end of the tail.
#[test]
fn a_locked_file_with_a_tail_keeps_its_answer() {
    let forms = each_form();
    assert_eq!(forms.len(), 31);
    for (name, bytes) in forms {
        let longer = [&bytes[..], &random(5_000)].concat();
        assert_eq!(answers(&longer), answers(&bytes), "{name}");
    }
}

/// Input: a later version that stops after each number of its first 60 bytes
/// and after each hundredth of it. Expected: the file is damaged. The version
/// before never opens in its place.
#[test]
fn a_cut_later_version_never_opens_as_the_version_before() {
    for (name, bytes) in each_structure() {
        let both = with_later_version(&bytes);
        let added = both.len() - bytes.len();
        let end = both.windows(5).rposition(|part| part == b"%%EOF").unwrap();
        let start = bytes.len();
        let first = both[start..]
            .iter()
            .position(|byte| !byte.is_ascii_whitespace());
        let first = start + first.unwrap() + 1;
        let cuts = (first..first + 60).chain((1..100).map(|part| start + added * part / 100));
        for cut in cuts.filter(|cut| (first..end).contains(cut)) {
            let refused = Err("pdf_corrupted".to_string());
            let expected = [refused.clone(), refused];
            assert_eq!(
                answers(&both[..cut]),
                expected,
                "{name}, {cut} of {start} + {added}"
            );
        }
        assert_eq!(answers(&both), answers(&bytes), "{name}");
    }
}

/// The same for a version with no header line, as Acrobat and the signer of
/// the app write it.
#[test]
fn the_first_words_of_a_version_are_no_tail() {
    let (_, bytes) = each_structure().remove(0);
    let version = b"\n12 0 obj\n<< /Type /Annot >>\nendobj\n";
    let table = b"xref\n0 1\n0000000000 65535 f \ntrailer\n<< >>\n";
    for version in [&version[..], &table[..]] {
        let first = usize::from(version[0] == b'\n') + 1;
        for cut in first..=version.len() {
            let both = [&bytes[..], b"\n", &version[..cut]].concat();
            let text = String::from_utf8_lossy(&version[..cut]);
            assert_eq!(answers(&both)[0], Err("pdf_corrupted".into()), "{text:?}");
        }
    }
}

#[test]
fn a_file_with_no_end_stays_damaged() {
    for (name, bytes) in each_structure() {
        let end = bytes.windows(5).rposition(|part| part == b"%%EOF").unwrap();
        for tail in [&b""[..], &[0; 600]] {
            let cut = [&bytes[..end], tail].concat();
            assert_eq!(answers(&cut)[0], Err("pdf_corrupted".into()), "{name}");
        }
    }
}
