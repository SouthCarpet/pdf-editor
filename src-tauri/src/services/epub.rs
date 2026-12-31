//! Can an ePub be read? (Plan 177 A6, fix round 1, F7.)
//!
//! A shop locks the chapters of a book, and `META-INF/encryption.xml` in the
//! book lists the locked parts. mutool says only that the book may be locked,
//! also for a book that hides nothing but its fonts, which every reader opens.
//! And it takes a ZIP file with no `META-INF/container.xml` for a book of
//! pictures, so the text would go without a word. An ePub is a ZIP file, and
//! this module reads these two small parts of it.
//!
//! mutool also ends well for a chapter that is cut or damaged: its page is
//! empty or stops in the middle. So each part with text is looked at before
//! mutool runs (`text`).
mod text;

use flate2::read::DeflateDecoder;
use flate2::Crc;
use std::io::Read;
use std::path::Path;

/// Each ePub has it: it says where the book is.
const CONTAINER: &[u8] = b"META-INF/container.xml";
const LIST_OF_LOCKS: &[u8] = b"META-INF/encryption.xml";
/// A part that unpacks to more is not read. A long book in one part has some
/// millions of letters. Tests need less memory.
const MOST_BYTES: usize = if cfg!(test) { 4 } else { 64 } * 1024 * 1024;
const TEXT_ENDINGS: [&[u8]; 4] = [b"xhtml", b"html", b"htm", b"xml"];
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
    /// It has no list of its parts, or a part with text is damaged.
    NoBook,
}

pub fn look_at(path: &Path) -> std::io::Result<Epub> {
    let bytes = std::fs::read(path)?;
    if part(&bytes, CONTAINER).is_none() {
        return Ok(Epub::NoBook);
    }
    if part(&bytes, LIST_OF_LOCKS).is_some_and(|list| needs_key(&list)) {
        return Ok(Epub::Locked);
    }
    Ok(match has_whole_text(&bytes) {
        true => Epub::Open,
        false => Epub::NoBook,
    })
}

/// True when each part with text is there from its first byte to its last one.
fn has_whole_text(zip: &[u8]) -> bool {
    let Some(entries) = entries(zip) else {
        return false;
    };
    let mut texts = entries.into_iter().filter(|(name, _)| is_text(name));
    texts.all(|(_, entry)| whole_content(zip, entry).is_some_and(|part| text::is_whole(&part)))
}

/// True for the name of a chapter. macOS adds a part `._x` for a part `x`, with
/// data of its own, and no reader opens it.
fn is_text(name: &[u8]) -> bool {
    let file = name.rsplit(|byte| *byte == b'/').next().unwrap_or(name);
    let ending = file.rsplit(|byte| *byte == b'.').next();
    let ending = ending.unwrap_or_default().to_ascii_lowercase();
    TEXT_ENDINGS.contains(&&ending[..])
        && !file.starts_with(b"._")
        && !name.starts_with(b"META-INF/")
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
    let mut entries = entries(zip)?.into_iter();
    let (_, entry) = entries.find(|(known, _)| *known == name)?;
    content(zip, entry)
}

/// The content of the part at `entry`, when it is the one that the list
/// describes: its size and its sum (APPNOTE.TXT, 4.4.7 to 4.4.9). A part above
/// the limit of `content` comes back short, so it is not whole.
fn whole_content(zip: &[u8], entry: usize) -> Option<Vec<u8>> {
    let content = content(zip, entry)?;
    let mut sum = Crc::new();
    sum.update(&content);
    let is_whole =
        content.len() == long(zip, entry + 24)? && sum.sum() as usize == long(zip, entry + 16)?;
    is_whole.then_some(content)
}

/// The content of the part that the list names at `entry`, or its first bytes
/// when it is longer than `MOST_BYTES`.
fn content(zip: &[u8], entry: usize) -> Option<Vec<u8>> {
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
    reader
        .take(MOST_BYTES as u64 + 1)
        .read_to_end(&mut content)
        .ok()?;
    Some(content)
}

/// Each part that the list of the ZIP file names: its name, and where the list
/// names it.
fn entries(zip: &[u8]) -> Option<Vec<(&[u8], usize)>> {
    // The end of the file says where the list begins.
    let end = zip.windows(4).rposition(|mark| mark == b"PK\x05\x06")?;
    let mut entry = long(zip, end + 16)?;
    let mut found = Vec::new();
    while zip.get(entry..entry + 4)? == b"PK\x01\x02" {
        let length = short(zip, entry + 28)?;
        found.push((zip.get(entry + 46..entry + 46 + length)?, entry));
        entry += 46 + length + short(zip, entry + 30)? + short(zip, entry + 32)?;
    }
    Some(found)
}

fn short(zip: &[u8], at: usize) -> Option<usize> {
    let bytes = zip.get(at..at + 2)?.try_into().ok()?;
    Some(u16::from_le_bytes(bytes).into())
}

fn long(zip: &[u8], at: usize) -> Option<usize> {
    let bytes = zip.get(at..at + 4)?.try_into().ok()?;
    usize::try_from(u32::from_le_bytes(bytes)).ok()
}
