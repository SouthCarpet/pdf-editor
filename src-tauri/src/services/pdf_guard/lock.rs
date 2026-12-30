//! Where a file says that it is locked (plan 177 A6, fix round 1, F1).
//!
//! The trailer names the lock under `/Encrypt`: behind a reference (qpdf,
//! Adobe), or as a dictionary in the trailer itself (MuPDF). lopdf 0.44 reads
//! only the first form. It takes a file with the second one for a document
//! with no object, and a tool then says "done" for an empty result.
//!
//! `moved` gives lopdf the same file with the lock behind a reference. It
//! adds an update after the last byte in memory, so each offset stays right.
use lopdf::content::{Content, Operation};
use lopdf::xref::XrefEntry;
use lopdf::{Dictionary, Document, Object};

/// The entries of a trailer that belong to one update, or to an xref stream.
const OF_ONE_UPDATE: [&[u8]; 11] = [
    b"Encrypt",
    b"Size",
    b"Prev",
    b"XRefStm",
    b"Type",
    b"W",
    b"Index",
    b"Length",
    b"Filter",
    b"DecodeParms",
    b"DL",
];

/// What the trailer of a file that lopdf has read says about its lock.
pub(super) enum Lock {
    /// lopdf knows it: no lock, one that it has opened, or one with a password.
    Known,
    /// The lock is in the trailer itself.
    InTrailer(Dictionary),
    /// The entry stands for null, so there is no lock. lopdf reads no object
    /// of such a file.
    Empty,
    /// Nobody can say if the objects are locked.
    Unreadable,
}

pub(super) fn of(document: &Document) -> Lock {
    let Ok(entry) = document.trailer.get(b"Encrypt") else {
        return Lock::Known;
    };
    match entry {
        Object::Dictionary(lock) => Lock::InTrailer(lock.clone()),
        Object::Null => Lock::Empty,
        Object::Reference(id) => match document.objects.get(id) {
            Some(Object::Dictionary(_)) => Lock::Known,
            Some(Object::Null) => Lock::Empty,
            None if !is_in_file(document, id.0) => Lock::Empty,
            _ => Lock::Unreadable,
        },
        _ => Lock::Unreadable,
    }
}

fn is_in_file(document: &Document, number: u32) -> bool {
    let entry = document.reference_table.get(number);
    entry.is_some_and(|entry| !matches!(entry, XrefEntry::Free | XrefEntry::UnusableFree))
}

/// The file in `bytes`, which lopdf read as `document`, with `lock` behind a
/// reference, or with no lock.
pub(super) fn moved(
    bytes: &[u8],
    document: &Document,
    lock: Option<Dictionary>,
) -> lopdf::Result<Vec<u8>> {
    // Offsets count from the header, also when other bytes come before it.
    let header = bytes.windows(5).position(|part| part == b"%PDF-");
    let mut file = bytes[header.unwrap_or(0)..].to_vec();
    file.push(b'\n');
    let mut trailer = document.trailer.clone();
    for key in OF_ONE_UPDATE {
        trailer.remove(key);
    }
    let number = document.max_id + 1;
    let object = file.len();
    let mut entry = "0 1\n0000000000 65535 f \n".to_string();
    if let Some(lock) = lock {
        file.extend(format!("{number} 0 obj\n").bytes());
        file.extend(written(lock)?);
        file.extend(b"\nendobj\n");
        entry = format!("{number} 1\n{object:010} 00000 n \n");
        trailer.set("Encrypt", Object::Reference((number, 0)));
    }
    trailer.set("Size", i64::from(number) + 1);
    trailer.set("Prev", document.xref_start as i64);
    let table = file.len();
    file.extend(format!("xref\n{entry}trailer\n").bytes());
    file.extend(written(trailer)?);
    file.extend(format!("\nstartxref\n{table}\n%%EOF\n").bytes());
    Ok(file)
}

/// `dict` as it stands in a file. lopdf writes an object alone only as a value
/// of a content.
fn written(dict: Dictionary) -> lopdf::Result<Vec<u8>> {
    let operations = vec![Operation::new("", vec![dict.into()])];
    Content { operations }.encode()
}
