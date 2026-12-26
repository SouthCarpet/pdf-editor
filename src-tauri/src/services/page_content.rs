//! What a page draws: the rule "this page is an image" (plan 177 A4, N8).
//!
//! A page is an image when it draws at least one picture and shows no text
//! that a reader can select. The rule looks at one page, never at the whole
//! document, and it reads what the page draws, not what its resources list.
//!
//! The content is read with a small scanner and not with `Content::decode`:
//! that parser recurses into nested arrays, and `pdf_guard` refuses every
//! page with an inline image in front of it. The scanner has no recursion.
use crate::services::ocr_geometry::inherited_page_value;
use lopdf::{Dictionary, Document, Object, ObjectId};
use std::collections::HashSet;

/// True for a page that OCR can give a text layer: it is an image, and it has
/// no OCR layer of this app. A layer with no word counts too, so that a photo
/// with no text is not offered again and again. A page whose content cannot
/// be read is no image.
pub fn is_image_page(doc: &Document, page_id: ObjectId) -> bool {
    !has_ocr_layer(doc, page_id) && draws_only_pictures(doc, page_id)
}

/// The index (from 0) of each page that `is_image_page` finds.
pub fn image_pages(doc: &Document) -> Vec<u32> {
    doc.get_pages()
        .into_iter()
        .filter(|(_, page_id)| is_image_page(doc, *page_id))
        .map(|(number, _)| number - 1)
        .collect()
}

/// True when the page has an OCR layer that this app wrote.
pub(crate) fn has_ocr_layer(doc: &Document, page_id: ObjectId) -> bool {
    // `get_page_contents` follows a `/Contents` that is a stream, an array of
    // streams, or a reference to either.
    doc.get_page_contents(page_id).into_iter().any(|stream_id| {
        doc.get_object(stream_id)
            .and_then(Object::as_stream)
            .and_then(|stream| stream.dict.get(b"AnimusOcrLayer"))
            .is_ok_and(|marker| matches!(marker, Object::Boolean(true)))
    })
}

/// One content stream to read, with the resources that its names use.
struct Part<'a> {
    content: Vec<u8>,
    resources: Option<&'a Dictionary>,
}

fn draws_only_pictures(doc: &Document, page_id: ObjectId) -> bool {
    let resources = inherited_page_value(doc, page_id, b"Resources")
        .ok()
        .flatten();
    let mut parts = vec![Part {
        content: doc.get_page_content(page_id),
        resources: resources.and_then(|value| value.as_dict().ok()),
    }];
    // A form that is drawn many times, or that draws itself, is read once.
    let mut seen_forms = HashSet::new();
    let mut has_picture = false;
    while let Some(part) = parts.pop() {
        for drawn in drawn_by(&part.content) {
            match drawn {
                Drawn::Text => return false,
                Drawn::InlineImage => has_picture = true,
                Drawn::Object(name) => {
                    match x_object(doc, part.resources, &name, &mut seen_forms) {
                        Some(XObject::Image) => has_picture = true,
                        Some(XObject::Form(content, own)) => parts.push(Part {
                            content,
                            // A form with no resources uses those of its page.
                            resources: own.or(part.resources),
                        }),
                        None => {}
                    }
                }
            }
        }
    }
    has_picture
}

enum XObject<'a> {
    Image,
    Form(Vec<u8>, Option<&'a Dictionary>),
}

/// The object that `/name Do` draws. None for a name with no object, and for
/// a form that was read before.
fn x_object<'a>(
    doc: &'a Document,
    resources: Option<&'a Dictionary>,
    name: &[u8],
    seen_forms: &mut HashSet<ObjectId>,
) -> Option<XObject<'a>> {
    let objects = resources?.get(b"XObject").ok()?;
    let (_, objects) = doc.dereference(objects).ok()?;
    let (id, object) = doc
        .dereference(objects.as_dict().ok()?.get(name).ok()?)
        .ok()?;
    let stream = object.as_stream().ok()?;
    match stream.dict.get(b"Subtype").and_then(Object::as_name).ok()? {
        b"Image" => Some(XObject::Image),
        b"Form" if id.is_none_or(|id| seen_forms.insert(id)) => {
            let own = stream.dict.get(b"Resources").ok();
            let own = own.and_then(|value| doc.dereference(value).ok());
            let content = stream
                .decompressed_content()
                .unwrap_or_else(|_| stream.content.clone());
            Some(XObject::Form(
                content,
                own.and_then(|(_, value)| value.as_dict().ok()),
            ))
        }
        _ => None,
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Drawn {
    /// A text that is more than spaces, in any render mode. Invisible text
    /// (mode 3) is text: a reader selects it.
    Text,
    InlineImage,
    /// `/name Do`.
    Object(Vec<u8>),
}

/// What the operators of one content stream draw, without the paths.
fn drawn_by(content: &[u8]) -> Vec<Drawn> {
    let mut scanner = Scanner { content, at: 0 };
    let mut drawn = Vec::new();
    let mut name = None;
    let mut has_text = false;
    while let Some(token) = scanner.next_token() {
        match token {
            Token::Name(value) => name = Some(value),
            Token::Text => has_text = true,
            Token::Word(word) => {
                match word {
                    b"Tj" | b"TJ" | b"'" | b"\"" if has_text => drawn.push(Drawn::Text),
                    b"Do" => drawn.extend(name.take().map(Drawn::Object)),
                    b"BI" => {
                        drawn.push(Drawn::InlineImage);
                        scanner.skip_inline_image();
                    }
                    // A number is an operand, not the end of an operator.
                    _ if is_number(word) => continue,
                    _ => {}
                }
                name = None;
                has_text = false;
            }
        }
    }
    drawn
}

/// The `q` and `Q` of a content that have no partner.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct StateBalance {
    /// Each `Q` with no `q` before it.
    pub closes_too_many: usize,
    /// Each `q` with no `Q` after it.
    pub leaves_open: usize,
}

/// Counts `q` and `Q`, but not in strings, names, comments and the data of
/// inline images.
pub(crate) fn state_balance(content: &[u8]) -> StateBalance {
    let mut scanner = Scanner { content, at: 0 };
    let mut balance = StateBalance::default();
    while let Some(token) = scanner.next_token() {
        match token {
            Token::Word(b"q") => balance.leaves_open += 1,
            Token::Word(b"Q") if balance.leaves_open > 0 => balance.leaves_open -= 1,
            Token::Word(b"Q") => balance.closes_too_many += 1,
            Token::Word(b"BI") => scanner.skip_inline_image(),
            _ => {}
        }
    }
    balance
}

fn is_number(word: &[u8]) -> bool {
    word.iter()
        .all(|byte| byte.is_ascii_digit() || b"+-.".contains(byte))
}

enum Token<'a> {
    Name(Vec<u8>),
    /// A string that holds more than spaces.
    Text,
    /// An operator or a number.
    Word(&'a [u8]),
}

struct Scanner<'a> {
    content: &'a [u8],
    at: usize,
}

const DELIMITERS: &[u8] = b"()<>[]{}/%";

fn is_space(byte: u8) -> bool {
    byte.is_ascii_whitespace() || byte == 0
}

impl<'a> Scanner<'a> {
    fn peek(&self, ahead: usize) -> Option<u8> {
        self.content.get(self.at + ahead).copied()
    }

    /// The bytes up to the first one that `ends` accepts.
    fn take_until(&mut self, ends: impl Fn(u8) -> bool) -> &'a [u8] {
        let rest = &self.content[self.at..];
        let length = rest
            .iter()
            .position(|byte| ends(*byte))
            .unwrap_or(rest.len());
        self.at += length;
        &rest[..length]
    }

    fn next_token(&mut self) -> Option<Token<'a>> {
        loop {
            self.take_until(|byte| !is_space(byte));
            match self.peek(0)? {
                b'%' => {
                    self.take_until(|byte| byte == b'\n' || byte == b'\r');
                }
                b'/' => {
                    self.at += 1;
                    let raw = self.take_until(|byte| is_space(byte) || DELIMITERS.contains(&byte));
                    return Some(Token::Name(decoded_name(raw)));
                }
                b'(' => {
                    if self.skip_literal_string() {
                        return Some(Token::Text);
                    }
                }
                b'<' if self.peek(1) != Some(b'<') => {
                    self.at += 1;
                    let digits = self.take_until(|byte| byte == b'>');
                    if digits.iter().any(u8::is_ascii_hexdigit) {
                        return Some(Token::Text);
                    }
                }
                byte if DELIMITERS.contains(&byte) => self.at += 1,
                _ => {
                    return Some(Token::Word(
                        self.take_until(|byte| is_space(byte) || DELIMITERS.contains(&byte)),
                    ))
                }
            }
        }
    }

    /// Goes past `( ... )`. True when the string holds more than spaces.
    fn skip_literal_string(&mut self) -> bool {
        let mut depth = 0;
        let mut has_text = false;
        while let Some(byte) = self.peek(0) {
            self.at += 1;
            match byte {
                b'(' => depth += 1,
                b')' => depth -= 1,
                b'\\' => self.at += 1,
                _ => {}
            }
            if depth == 0 {
                break;
            }
            // The bracket that opens the string is no text of its own.
            has_text |= !is_space(byte) && (byte != b'(' || depth > 1);
        }
        has_text
    }

    /// Goes past the data of an inline image. `EI` can also be a part of the
    /// data, so it counts only between two spaces and in front of plain text.
    fn skip_inline_image(&mut self) {
        while let Some(token) = self.next_token() {
            if matches!(token, Token::Word(b"ID")) {
                break;
            }
        }
        while self.at < self.content.len() {
            let rest = &self.content[self.at..];
            if is_space(rest[0]) && rest[1..].starts_with(b"EI") && is_plain_text(&rest[3..]) {
                self.at += 3;
                return;
            }
            self.at += 1;
        }
    }
}

/// True when `rest` starts with a space (or is empty) and its next bytes are
/// text, as they are after the end of an inline image.
fn is_plain_text(rest: &[u8]) -> bool {
    rest.first().is_none_or(|byte| is_space(*byte))
        && rest
            .iter()
            .take(12)
            .all(|byte| is_space(*byte) || (b' '..=b'~').contains(byte))
}

/// A name with its `#20` escapes read.
fn decoded_name(raw: &[u8]) -> Vec<u8> {
    let mut name = Vec::with_capacity(raw.len());
    let mut rest = raw;
    while let Some((&first, after)) = rest.split_first() {
        let escaped = (first == b'#')
            .then(|| after.get(..2))
            .flatten()
            .and_then(|digits| std::str::from_utf8(digits).ok())
            .and_then(|digits| u8::from_str_radix(digits, 16).ok());
        name.push(escaped.unwrap_or(first));
        rest = if escaped.is_some() {
            &after[2..]
        } else {
            after
        };
    }
    name
}

#[cfg(test)]
#[path = "page_content_tests.rs"]
pub(crate) mod tests;
