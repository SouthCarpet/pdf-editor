//! Is a chapter there up to its end?
//!
//! "Is it right XML" is the wrong question: a reader shows a chapter with
//! `&nbsp;`, an open `<br>` or an attribute with no quotes. So this module asks
//! only for the first tag and for the closing tag of its element. A chapter
//! that somebody cut has no such closing tag.

/// What can stand before the first tag, with its end. A list in a
/// DOCTYPE stands in square brackets and has signs of its own.
const NO_TAG: [(&str, &str); 3] = [("<!--", "-->"), ("<?", "?>"), ("<!", ">")];

/// True for a text with an element that begins and ends.
pub(super) fn is_whole(bytes: &[u8]) -> bool {
    let Some(text) = letters(bytes) else {
        return false;
    };
    let Some(rest) = from_first_tag(&text) else {
        return false;
    };
    let is_end = |letter: char| letter.is_whitespace() || letter == '>' || letter == '/';
    let (name, rest) = rest.split_at(rest.find(is_end).unwrap_or(rest.len()));
    has_closing_tag(rest, name) || is_closed_at_once(rest)
}

/// The text in small letters. `None` for a null byte in it: no text has one,
/// but the two bytes of a letter in UTF-16 can.
fn letters(bytes: &[u8]) -> Option<String> {
    let number: Option<fn([u8; 2]) -> u16> = match bytes {
        [0xFF, 0xFE, ..] | [b'<', 0, ..] => Some(u16::from_le_bytes),
        [0xFE, 0xFF, ..] | [0, b'<', ..] => Some(u16::from_be_bytes),
        _ => None,
    };
    let text = match number {
        Some(number) => {
            let units = bytes.chunks_exact(2).map(|pair| number([pair[0], pair[1]]));
            String::from_utf16_lossy(&units.collect::<Vec<_>>())
        }
        // Only the signs of the tags count, and they are the same in each code.
        None => String::from_utf8_lossy(bytes).into_owned(),
    };
    (!text.contains('\0')).then(|| text.to_lowercase())
}

/// What stands after the `<` of the first tag.
fn from_first_tag(text: &str) -> Option<&str> {
    let mut rest = &text[text.find('<')?..];
    while let Some((start, end)) = NO_TAG.iter().find(|(start, _)| rest.starts_with(start)) {
        let sign = rest.find(['[', '>'])?;
        let after = match *start == "<!" && rest[sign..].starts_with('[') {
            true => sign + rest[sign..].find(']')?,
            false => start.len(),
        };
        let end = after + rest[after..].find(end)? + end.len();
        rest = &rest[end..];
        rest = &rest[rest.find('<')?..];
    }
    rest.strip_prefix('<')
}

fn has_closing_tag(text: &str, name: &str) -> bool {
    let mut places = text.match_indices("</");
    places.any(|(place, _)| {
        let tag = text[place + 2..].strip_prefix(name);
        let after = tag.map(str::trim_start);
        !name.is_empty() && after.is_some_and(|after| after.starts_with('>'))
    })
}

/// True for `<a b="c"/>`, an element with no content.
fn is_closed_at_once(rest: &str) -> bool {
    let end = rest.find('>');
    end.is_some_and(|end| rest[..end].ends_with('/'))
}

#[cfg(test)]
#[path = "text_tests.rs"]
mod tests;
