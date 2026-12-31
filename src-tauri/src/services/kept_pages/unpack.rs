//! The words of a content, for `resources` (plan 177 A6, fix round 1, F2).
//!
//! lopdf unpacks a part of the forms that a content can have, and it answers
//! for a damaged one with an error or with nothing. A reader of PDF files
//! draws each of them, and a damaged one up to the damage. So this module
//! reads what MuPDF and Ghostscript read. Both were asked for each case here:
//! a dictionary for a chain of filters counts for none of them, for example,
//! and a predictor with an unknown number is no predictor.
use super::Cut;
use flate2::{Decompress, FlushDecompress, Status};
use lopdf::{dictionary, Dictionary, Object, Stream};
use std::collections::{HashMap, HashSet};

/// A content that unpacks to more is not read. Tests need less memory.
const MOST_CONTENT: usize = if cfg!(test) { 4 } else { 256 } * 1024 * 1024;

/// What a filter needs to know, from `/DecodeParms`.
struct Parms {
    predictor: usize,
    /// Bytes of one sample of each colour, at least 1.
    pixel: usize,
    /// Bytes of one row.
    row: usize,
    has_whole_bytes: bool,
    early_change: i64,
    /// A lock with this name changes no byte (ISO 32000-2, 7.4.10).
    is_open_lock: bool,
}

impl Cut<'_> {
    /// The bytes of `stream` as a reader gets them. `None` when a filter has no
    /// place in a content, or for more than `MOST_CONTENT`.
    pub(super) fn unpacked(&self, stream: &Stream) -> Option<Vec<u8>> {
        let mut bytes = stream.content.clone();
        for (filter, parms) in self.filters(&stream.dict)? {
            bytes = unpack(filter, &parms, &bytes)?;
        }
        Some(bytes)
    }

    /// The filters in their order. MuPDF takes the short keys of an inline
    /// picture too. `/F` is a file in each other case, and nobody opens it.
    fn filters<'b>(&'b self, dict: &'b Dictionary) -> Option<Vec<(&'b [u8], Parms)>> {
        let short = || {
            let value = self.value(dict, b"F");
            value.filter(|value| matches!(value, Object::Name(_) | Object::Array(_)))
        };
        let names = match self.value(dict, b"Filter").or_else(short) {
            None => return Some(Vec::new()),
            Some(Object::Array(list)) => list.iter().map(|name| self.resolve(name)).collect(),
            other => vec![other],
        };
        let parms = self.value(dict, b"DecodeParms");
        let parms = parms.or_else(|| self.value(dict, b"DP"));
        let of = |place: usize| match parms {
            Some(Object::Array(list)) => self.resolve(list.get(place)?)?.as_dict().ok(),
            Some(Object::Dictionary(parms)) if names.len() == 1 => Some(parms),
            _ => None,
        };
        let names = names.iter().enumerate();
        let filters = names.map(|(place, name)| {
            let name = name.as_ref()?.as_name().ok()?;
            Some((name, self.parms(of(place))))
        });
        filters.collect()
    }

    fn parms(&self, dict: Option<&Dictionary>) -> Parms {
        let number = |key: &str, usual: usize| {
            let value = dict.and_then(|dict| self.value(dict, key.as_bytes())?.as_i64().ok());
            value.map_or(usual, |value| value.clamp(0, 1 << 24) as usize)
        };
        let lock = dict.and_then(|dict| self.value(dict, b"Name"));
        let sample = number("Colors", 1).max(1) * number("BitsPerComponent", 8).max(1);
        Parms {
            predictor: number("Predictor", 1),
            pixel: sample.div_ceil(8),
            row: (sample.saturating_mul(number("Columns", 1).max(1))).div_ceil(8),
            has_whole_bytes: number("BitsPerComponent", 8) == 8,
            early_change: number("EarlyChange", 1) as i64,
            is_open_lock: lock
                .is_none_or(|name| name.as_name().is_ok_and(|name| name == b"Identity")),
        }
    }
}

fn unpack(filter: &[u8], parms: &Parms, bytes: &[u8]) -> Option<Vec<u8>> {
    let bytes = match filter {
        b"FlateDecode" | b"Fl" => with_no_predictor(inflated(bytes)?, parms)?,
        b"LZWDecode" | b"LZW" => with_no_predictor(from_lzw(bytes, parms.early_change)?, parms)?,
        b"ASCII85Decode" | b"A85" => from_ascii85(bytes),
        b"ASCIIHexDecode" | b"AHx" => from_hex(bytes),
        b"RunLengthDecode" | b"RL" => from_runs(bytes),
        b"Crypt" if parms.is_open_lock => bytes.to_vec(),
        _ => return None,
    };
    (bytes.len() <= MOST_CONTENT).then_some(bytes)
}

/// The bytes up to the end or to the damage. The two bytes before them and the
/// checksum after them are not read, as in `whole_result::is_cut`.
fn inflated(packed: &[u8]) -> Option<Vec<u8>> {
    let packed = packed.get(2..).unwrap_or_default();
    let mut inflate = Decompress::new(false);
    let mut room = vec![0; 64 * 1024];
    let mut found = Vec::new();
    loop {
        let (read, wrote) = (inflate.total_in(), inflate.total_out());
        let rest = &packed[read as usize..];
        let state = inflate.decompress(rest, &mut room, FlushDecompress::None);
        let new = (inflate.total_out() - wrote) as usize;
        found.extend(&room[..new]);
        if found.len() > MOST_CONTENT {
            return None;
        }
        let goes_on = matches!(state, Ok(Status::Ok | Status::BufError));
        if !goes_on || (new == 0 && inflate.total_in() == read) {
            return Some(found);
        }
    }
}

/// lopdf reads this one, also up to a damage.
fn from_lzw(packed: &[u8], early_change: i64) -> Option<Vec<u8>> {
    let parms = dictionary! { "EarlyChange" => early_change };
    let dict = dictionary! { "Filter" => "LZWDecode", "DecodeParms" => parms };
    let stream = Stream::new(dict, packed.to_vec());
    stream.decompressed_content_with_limit(MOST_CONTENT).ok()
}

/// Four bytes for five letters, up to the first letter with no meaning.
fn from_ascii85(packed: &[u8]) -> Vec<u8> {
    let mut found = Vec::new();
    let (mut group, mut count) = (0_u32, 0);
    let add = |group: u32, letter: u8| group.wrapping_mul(85).wrapping_add(letter.into());
    for letter in packed.iter().filter(|letter| !is_space(letter)) {
        match letter {
            b'z' if count == 0 && found.len() <= MOST_CONTENT => found.extend([0; 4]),
            b'!'..=b'u' => {
                group = add(group, letter - b'!');
                count += 1;
            }
            _ => break,
        }
        if count == 5 {
            found.extend(group.to_be_bytes());
            (group, count) = (0, 0);
        }
    }
    let rest = (count..5).fold(group, |group, _| add(group, 84));
    found.extend(&rest.to_be_bytes()[..usize::saturating_sub(count, 1)]);
    found
}

/// One byte for two digits, up to the first letter that is no digit.
fn from_hex(packed: &[u8]) -> Vec<u8> {
    let letters = packed.iter().filter(|letter| !is_space(letter));
    let digits = letters.map_while(|letter| char::from(*letter).to_digit(16));
    let digits: Vec<u8> = digits.map(|digit| digit as u8).collect();
    let bytes = digits.chunks(2);
    bytes
        .map(|pair| pair[0] << 4 | pair.get(1).unwrap_or(&0))
        .collect()
}

/// Runs of bytes, each with its length before it.
fn from_runs(packed: &[u8]) -> Vec<u8> {
    let mut found = Vec::new();
    let mut rest = packed;
    while let Some((&length, after)) = rest.split_first() {
        let length = usize::from(length);
        let taken = match (length, after.first()) {
            (0..=127, _) => {
                let run = &after[..after.len().min(length + 1)];
                found.extend(run);
                run.len()
            }
            (129.., Some(byte)) => {
                found.extend(std::iter::repeat_n(byte, 257 - length));
                1
            }
            _ => break,
        };
        if found.len() > MOST_CONTENT {
            break;
        }
        rest = &after[taken..];
    }
    found
}

fn is_space(letter: &u8) -> bool {
    letter.is_ascii_whitespace() || *letter == 0
}

/// The bytes before the packer wrote each one as a difference. The last row of
/// a damaged content can be short.
fn with_no_predictor(bytes: Vec<u8>, parms: &Parms) -> Option<Vec<u8>> {
    match parms.predictor {
        2 | 10..=15 if parms.row > MOST_CONTENT => None,
        2 if parms.has_whole_bytes => Some(with_no_tiff_predictor(bytes, parms)),
        2 => None,
        10..=15 => Some(with_no_png_predictor(&bytes, parms)),
        _ => Some(bytes),
    }
}

fn with_no_tiff_predictor(mut bytes: Vec<u8>, parms: &Parms) -> Vec<u8> {
    for row in bytes.chunks_mut(parms.row) {
        for at in parms.pixel..row.len() {
            row[at] = row[at].wrapping_add(row[at - parms.pixel]);
        }
    }
    bytes
}

/// Each row has the number of its kind before it.
fn with_no_png_predictor(bytes: &[u8], parms: &Parms) -> Vec<u8> {
    let mut found = Vec::with_capacity(bytes.len());
    let mut above = vec![0; parms.row];
    for row in bytes.chunks(parms.row + 1) {
        let kind = row[0];
        let mut row = row[1..].to_vec();
        for at in 0..row.len() {
            let before = at.checked_sub(parms.pixel);
            let left = before.map_or(0, |at| row[at]);
            let corner = before.map_or(0, |at| above[at]);
            row[at] = row[at].wrapping_add(guess(kind, left, above[at], corner));
        }
        found.extend(&row);
        row.resize(parms.row, 0);
        above = row;
    }
    found
}

/// ISO/IEC 15948 (PNG), clause 9.
fn guess(kind: u8, left: u8, up: u8, corner: u8) -> u8 {
    match kind {
        1 => left,
        2 => up,
        3 => left.midpoint(up),
        4 => {
            let goal = i16::from(left) + i16::from(up) - i16::from(corner);
            let far = |value: &u8| (goal - i16::from(*value)).abs();
            [left, up, corner].into_iter().min_by_key(far).unwrap_or(0)
        }
        _ => 0,
    }
}

/// The names of a list, each with the kinds of its entries.
pub(super) type Held<'a> = HashMap<&'a [u8], Vec<&'a [u8]>>;

/// The names that a content uses.
#[derive(Clone, Default)]
pub(super) struct Names {
    /// Each name with the kinds that its operators ask for. `None` stands for
    /// each kind.
    whole: HashMap<Vec<u8>, HashSet<Option<&'static [u8]>>>,
    /// Words that touch the end of a content. A cut content can end inside of
    /// a name, so each name that begins like this counts.
    starts: HashSet<Vec<u8>>,
}

impl Names {
    pub(super) fn hold(&self, kind: &[u8], name: &[u8]) -> bool {
        let kinds = self.whole.get(name).into_iter().flatten();
        let mut kinds = kinds.map(|asked| asked.is_none_or(|asked| asked == kind));
        kinds.any(|is_asked| is_asked) || self.starts.iter().any(|start| name.starts_with(start))
    }

    /// Adds `more`, and says if a name is new.
    pub(super) fn add(&mut self, more: Self) -> bool {
        let mut is_new = false;
        for (name, kinds) in more.whole {
            let known = self.whole.entry(name).or_default();
            for kind in kinds {
                is_new |= known.insert(kind);
            }
        }
        for start in more.starts {
            is_new |= self.starts.insert(start);
        }
        is_new
    }

    /// The names that `held` does not have.
    pub(super) fn without(&self, held: &Held) -> Self {
        let is_held = |name: &[u8], asked: &Option<&[u8]>| {
            let kinds = held.get(name);
            kinds.is_some_and(|kinds| asked.is_none_or(|asked| kinds.contains(&asked)))
        };
        let mut left = Self::default();
        for (name, kinds) in &self.whole {
            let kinds = kinds.iter().filter(|asked| !is_held(name, asked));
            let kinds: HashSet<_> = kinds.copied().collect();
            if !kinds.is_empty() {
                left.whole.insert(name.clone(), kinds);
            }
        }
        let is_begun = |start: &Vec<u8>| held.keys().any(|name| name.starts_with(start));
        let starts = self.starts.iter().filter(|start| !is_begun(start));
        left.starts = starts.cloned().collect();
        left
    }

    /// Adds each word of `content` that begins with "/", without that sign. A
    /// word in a text or in the data of a picture counts too: a name too many
    /// only keeps an entry.
    pub(super) fn read(&mut self, content: &[u8]) {
        let mut rest = content;
        while let Some(start) = rest.iter().position(|byte| *byte == b'/') {
            rest = &rest[start + 1..];
            if let Some(end) = rest.iter().position(ends_a_word) {
                let kinds = self.whole.entry(plain_name(&rest[..end])).or_default();
                rest = &rest[end..];
                kinds.insert(asked_kind(rest));
            } else {
                // "#2" at the end is a cut "#20".
                let sign = rest.iter().rposition(|byte| *byte == b'#');
                let sign = sign.filter(|sign| sign + 3 > rest.len());
                let start = plain_name(&rest[..sign.unwrap_or(rest.len())]);
                // Nothing is known about a name that is all gone, and nobody
                // draws it.
                self.starts
                    .extend(Some(start).filter(|start| !start.is_empty()));
                return;
            }
        }
    }
}

fn ends_a_word(byte: &u8) -> bool {
    byte.is_ascii_whitespace() || b"\0()<>[]{}/%".contains(byte)
}

/// The kind of the entry that a name stands for, from the operator `after` it.
fn asked_kind(after: &[u8]) -> Option<&'static [u8]> {
    let (word, after) = next_word(after);
    match word {
        b"Do" => Some(b"XObject"),
        b"gs" => Some(b"ExtGState"),
        b"scn" | b"SCN" => Some(b"Pattern"),
        b"cs" | b"CS" => Some(b"ColorSpace"),
        b"sh" => Some(b"Shading"),
        _ => {
            let is_size =
                !word.is_empty() && word.iter().all(|byte| b"+-.0123456789".contains(byte));
            (is_size && next_word(after).0 == b"Tf").then_some(b"Font")
        }
    }
}

/// The word that `content` begins with, and the bytes after it.
fn next_word(content: &[u8]) -> (&[u8], &[u8]) {
    let start = content.iter().position(|byte| !is_space(byte));
    let content = &content[start.unwrap_or(content.len())..];
    let end = content.iter().position(ends_a_word);
    content.split_at(end.unwrap_or(content.len()))
}

/// A name with its `#20` read as the byte that it stands for.
fn plain_name(written: &[u8]) -> Vec<u8> {
    let mut name = Vec::with_capacity(written.len());
    let mut rest = written;
    while let Some((byte, after)) = rest.split_first() {
        let hex = after.get(..2).filter(|_| *byte == b'#');
        let hex = hex.and_then(|hex| u8::from_str_radix(std::str::from_utf8(hex).ok()?, 16).ok());
        name.push(hex.unwrap_or(*byte));
        rest = &after[if hex.is_some() { 2 } else { 0 }..];
    }
    name
}
