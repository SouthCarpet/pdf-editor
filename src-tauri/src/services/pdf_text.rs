//! The one reader of a text in a PDF: names, values, comments (ISO 32000-2,
//! 7.9.2.2). `decode_text_string` of lopdf is not enough: it drops each tab
//! and line break of a PDFDocEncoded text, so a value with lines comes out as
//! one line, and it knows no UTF-16LE and no UTF-8 without a mark.
use lopdf::Object;

/// The text of a string, a name or a text stream, with `\n` for each line
/// break. `None` for an object of another kind.
pub(crate) fn text_of(value: &Object) -> Option<String> {
    match value {
        Object::String(bytes, _) => Some(read(bytes)),
        Object::Name(name) => Some(String::from_utf8_lossy(name).into_owned()),
        Object::Stream(stream) => Some(read(&stream.get_plain_content().ok()?)),
        _ => None,
    }
}

fn read(bytes: &[u8]) -> String {
    let text = match bytes {
        [0xFE, 0xFF, units @ ..] => utf16(units, u16::from_be_bytes),
        [0xFF, 0xFE, units @ ..] => utf16(units, u16::from_le_bytes),
        [0xEF, 0xBB, 0xBF, letters @ ..] => String::from_utf8_lossy(letters).into_owned(),
        _ => unmarked(bytes),
    };
    text.replace("\r\n", "\n").replace('\r', "\n")
}

fn utf16(bytes: &[u8], unit: fn([u8; 2]) -> u16) -> String {
    let units = bytes.chunks_exact(2).map(|pair| unit([pair[0], pair[1]]));
    let letters = char::decode_utf16(units);
    letters
        .map(|letter| letter.unwrap_or(char::REPLACEMENT_CHARACTER))
        .collect()
}

/// PDFDocEncoding by the standard. Some programs write plain UTF-8 there: a
/// real text in PDFDocEncoding is almost never valid UTF-8 past ASCII.
fn unmarked(bytes: &[u8]) -> String {
    let is_utf8 = !bytes.is_ascii() && !bytes.iter().any(|byte| (0x18..0x20).contains(byte));
    match std::str::from_utf8(bytes) {
        Ok(text) if is_utf8 => text.to_owned(),
        _ => bytes
            .iter()
            .filter_map(|byte| pdf_doc_letter(*byte))
            .collect(),
    }
}

/// The letters of PDFDocEncoding that Latin-1 has not (Annex D.3).
const ACCENTS_FROM_0X18: [char; 8] = ['˘', 'ˇ', 'ˆ', '˙', '˝', '˛', '˚', '˜'];
const SIGNS_FROM_0X80: [char; 31] = [
    '•', '†', '‡', '…', '—', '–', 'ƒ', '⁄', '‹', '›', '−', '‰', '„', '“', '”', '‘', '’', '‚', '™',
    'ﬁ', 'ﬂ', 'Ł', 'Œ', 'Š', 'Ÿ', 'Ž', 'ı', 'ł', 'œ', 'š', 'ž',
];

fn pdf_doc_letter(byte: u8) -> Option<char> {
    match byte {
        b'\t' | b'\n' | b'\r' => Some(char::from(byte)),
        0x18..=0x1F => Some(ACCENTS_FROM_0X18[usize::from(byte - 0x18)]),
        0x80..=0x9E => Some(SIGNS_FROM_0X80[usize::from(byte - 0x80)]),
        0xA0 => Some('€'),
        0x00..=0x17 | 0x7F | 0x9F => None,
        _ => Some(char::from(byte)),
    }
}

#[cfg(test)]
#[path = "pdf_text_tests.rs"]
mod tests;
