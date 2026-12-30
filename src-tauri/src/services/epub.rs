//! Can an ePub be read? (Plan 177 A6, fix round 1, F7.)
//!
//! A shop locks the chapters of a book, and `META-INF/encryption.xml` in the
//! book lists the locked parts. mutool says only that the book may be locked,
//! also for a book that hides nothing but its fonts, which every reader opens.
//! And it takes a ZIP file with no `META-INF/container.xml` for a book of
//! pictures, so the text would go without a word. An ePub is a ZIP file, and
//! this module reads these two small parts of it.
use flate2::read::DeflateDecoder;
use std::io::Read;
use std::path::Path;

/// Each ePub has it: it says where the book is.
const CONTAINER: &[u8] = b"META-INF/container.xml";
const LIST_OF_LOCKS: &[u8] = b"META-INF/encryption.xml";
/// The list is some lines of text.
const MOST_BYTES: u64 = 4 * 1024 * 1024;
/// The two ways to hide a font. They need no key.
const FONT_ONLY: [&str; 2] = [
    "http://www.idpf.org/2008/embedding",
    "http://ns.adobe.com/pdf/enc#RC",
];

/// True for a file with the name of an ePub.
pub fn is_epub(path: &Path) -> bool {
    let extension = path.extension();
    extension.is_some_and(|name| name.eq_ignore_ascii_case("epub"))
}

pub enum Epub {
    Open,
    /// A chapter or a picture of the book needs the key of its shop.
    Locked,
    NoBook,
}

pub fn look_at(path: &Path) -> std::io::Result<Epub> {
    let bytes = std::fs::read(path)?;
    if part(&bytes, CONTAINER).is_none() {
        return Ok(Epub::NoBook);
    }
    Ok(match part(&bytes, LIST_OF_LOCKS) {
        Some(list) if needs_key(&list) => Epub::Locked,
        _ => Epub::Open,
    })
}

fn needs_key(list: &[u8]) -> bool {
    let list = String::from_utf8_lossy(list).into_owned();
    let methods = list.split("EncryptionMethod").skip(1);
    let mut ways = methods.filter_map(|method| {
        let (_, way) = method.split('>').next()?.split_once("Algorithm=")?;
        way.get(1..)?.split(['"', '\'']).next()
    });
    ways.any(|way| !FONT_ONLY.contains(&way))
}

/// The content of the part `name` of a ZIP file.
fn part(zip: &[u8], name: &[u8]) -> Option<Vec<u8>> {
    let entry = entry_of(zip, name)?;
    let (way, size, at) = (
        short(zip, entry + 10)?,
        long(zip, entry + 20)?,
        long(zip, entry + 42)?,
    );
    // The part has its name and more in front of it once again.
    let start = at + 30 + short(zip, at + 26)? + short(zip, at + 28)?;
    let packed = zip.get(start..start + size)?;
    if way == 0 {
        return Some(packed.to_vec());
    }
    let mut content = Vec::new();
    let reader = DeflateDecoder::new(packed);
    reader.take(MOST_BYTES).read_to_end(&mut content).ok()?;
    Some(content)
}

/// Where the list of the parts names `name`.
fn entry_of(zip: &[u8], name: &[u8]) -> Option<usize> {
    // The end of the file says where the list begins.
    let end = zip.windows(4).rposition(|mark| mark == b"PK\x05\x06")?;
    let mut entry = long(zip, end + 16)?;
    while zip.get(entry..entry + 4)? == b"PK\x01\x02" {
        let length = short(zip, entry + 28)?;
        if zip.get(entry + 46..entry + 46 + length)? == name {
            return Some(entry);
        }
        entry += 46 + length + short(zip, entry + 30)? + short(zip, entry + 32)?;
    }
    None
}

fn short(zip: &[u8], at: usize) -> Option<usize> {
    let bytes = zip.get(at..at + 2)?.try_into().ok()?;
    Some(u16::from_le_bytes(bytes).into())
}

fn long(zip: &[u8], at: usize) -> Option<usize> {
    let bytes = zip.get(at..at + 4)?.try_into().ok()?;
    usize::try_from(u32::from_le_bytes(bytes)).ok()
}
