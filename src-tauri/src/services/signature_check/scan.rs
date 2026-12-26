//! The marks of a signature in the bytes of a file, read in parts and with no
//! structure (plan 177 A5, controller calls 22 and 26).
//!
//! A signature names the place of its `/Contents` in the file, so its
//! dictionary stands there in plain text, never in a compressed object. A
//! file with no mark therefore holds no signature that is right.
use std::io::{self, Read};

const PART: usize = 64 * 1024;
/// Longer than every word that counts here, also when each letter of a name
/// is written as `#xx`.
const LONGEST_WORD: usize = 48;

/// What the bytes say.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) struct Marks {
    /// A name that a signature needs: `/ByteRange`, or one that starts with
    /// `/Sig`.
    pub mark: bool,
    /// One object with a `/ByteRange` array next to a `/Contents` string.
    pub signature: bool,
}

/// Reads `file` to its end, or to the first object that is a signature.
pub(super) fn scan(mut file: impl Read) -> io::Result<Marks> {
    let mut part = vec![0; PART];
    let mut words = Words::default();
    loop {
        let length = match file.read(&mut part) {
            Ok(0) => break,
            Ok(length) => length,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        };
        part[..length].iter().for_each(|byte| words.take(*byte));
        if words.marks.signature {
            return Ok(words.marks);
        }
    }
    words.end_of_word();
    Ok(words.marks)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Key {
    ByteRange,
    Contents,
}

#[derive(Default)]
struct Words {
    /// The word that the scan is in, cut after `LONGEST_WORD`.
    word: Vec<u8>,
    /// The key before the byte that comes, with white space at most between.
    key: Option<Key>,
    /// What the object holds so far.
    has_range: bool,
    has_contents: bool,
    marks: Marks,
}

impl Words {
    fn take(&mut self, byte: u8) {
        match byte {
            _ if super::is_white_space(byte) => self.end_of_word(),
            b'(' | b')' | b'<' | b'>' | b'[' | b']' | b'{' | b'}' | b'%' => {
                self.end_of_word();
                self.value_starts(byte);
            }
            b'/' => {
                self.end_of_word();
                self.key = None;
                self.word.push(byte);
            }
            _ => {
                if self.word.is_empty() {
                    self.key = None;
                }
                if self.word.len() < LONGEST_WORD {
                    self.word.push(byte);
                }
            }
        }
    }

    fn value_starts(&mut self, first: u8) {
        match (self.key.take(), first) {
            (Some(Key::ByteRange), b'[') => self.has_range = true,
            (Some(Key::Contents), b'<') => self.has_contents = true,
            _ => {}
        }
        self.marks.signature |= self.has_range && self.has_contents;
    }

    fn end_of_word(&mut self) {
        if self.word.first() == Some(&b'/') {
            self.end_of_name();
        } else if self.word == b"endobj" {
            self.has_range = false;
            self.has_contents = false;
        }
        self.word.clear();
    }

    fn end_of_name(&mut self) {
        let name = plain_name(&self.word[1..]);
        self.marks.mark |= name == b"ByteRange" || name.starts_with(b"Sig");
        self.key = match name.as_slice() {
            b"ByteRange" => Some(Key::ByteRange),
            b"Contents" => Some(Key::Contents),
            _ => None,
        };
    }
}

/// The name with each `#xx` as the byte that it stands for (7.3.5).
fn plain_name(written: &[u8]) -> Vec<u8> {
    let mut name = Vec::with_capacity(written.len());
    let mut rest = written;
    while let [first, after @ ..] = rest {
        let escaped = (*first == b'#').then(|| byte_of(after)).flatten();
        name.push(escaped.unwrap_or(*first));
        rest = if escaped.is_some() {
            &after[2..]
        } else {
            after
        };
    }
    name
}

fn byte_of(digits: &[u8]) -> Option<u8> {
    let text = std::str::from_utf8(digits.get(..2)?).ok()?;
    u8::from_str_radix(text, 16).ok()
}
