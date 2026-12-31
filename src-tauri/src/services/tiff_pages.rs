//! The pages of a TIFF (plan 177 A6, fix round 1, F6). A scanner writes a
//! document of many pages into one file, and the crate `image` reads only the
//! first picture of it.
//!
//! A TIFF is a chain of directories, one for each picture, and the header says
//! where the first one is. So this module walks the chain, and for each page it
//! gives `image` a view of the file whose header leads to that page, as the last
//! one of the chain. The file itself does not change, and one page at a time is
//! in memory.
use anyhow::{bail, Context, Result};
use image::metadata::Orientation;
use image::{DynamicImage, ImageFormat, ImageReader, Rgb, RgbImage};
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{self, BufReader, Read, Seek, SeekFrom};
use std::path::Path;
use tiff::decoder::{Decoder, DecodingResult};

const SUBFILE_KIND: u16 = 254;
const BITS: u16 = 258;
const PACKING: u16 = 259;
const COLOURS: u16 = 262;
const BIT_ORDER: u16 = 266;
const TURN: u16 = 274;
const SAMPLES: u16 = 277;
const COLOUR_TABLE: u16 = 320;

/// `SUBFILE_KIND`: a small copy of another page, or a mask for one.
const NO_PAGE: u64 = 0b101;
/// `BIT_ORDER`: the first dot of a byte is in its lowest bit.
const LOWEST_FIRST: u64 = 2;
/// `PACKING`: a JPEG has one order of its bits, and no reader turns them.
const JPEG: u64 = 7;
/// `COLOURS`: numbers of a colour table, and shades with 0 for black.
const FROM_TABLE: u64 = 3;
const BLACK_IS_ZERO: u64 = 1;

/// Other bytes for a place of the file.
type Change = (u64, Vec<u8>);

/// A file with other bytes at some places.
struct View<R> {
    file: R,
    at: u64,
    changes: Vec<Change>,
}

impl<R: Read> Read for View<R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let count = self.file.read(buffer)?;
        for (start, bytes) in &self.changes {
            for (place, byte) in (*start..).zip(bytes) {
                let place = place.checked_sub(self.at).map(|place| place as usize);
                if let Some(place) = place.filter(|place| *place < count) {
                    buffer[place] = *byte;
                }
            }
        }
        self.at += count as u64;
        Ok(count)
    }
}

impl<R: Seek> Seek for View<R> {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        self.at = self.file.seek(to)?;
        Ok(self.at)
    }
}

/// One entry of a directory.
#[derive(Clone, Copy)]
struct Entry {
    kind: u16,
    count: u64,
    /// Where its value stands, or the place that leads to it.
    value_at: u64,
}

struct Directory {
    entries: HashMap<u16, Entry>,
    next: u64,
    /// Where `next` stands.
    next_at: u64,
}

/// A TIFF with the places of its pages.
pub struct TiffPages {
    file: BufReader<File>,
    is_little: bool,
    /// The large form of the format (BigTIFF).
    is_big: bool,
    pages: Vec<u64>,
}

impl TiffPages {
    /// `None` for a file that is no TIFF.
    pub fn open(path: &Path) -> Result<Option<Self>> {
        let mut file = BufReader::new(File::open(path)?);
        let mut mark = Vec::new();
        file.by_ref().take(4).read_to_end(&mut mark)?;
        let (is_little, is_big) = match mark[..] {
            [b'I', b'I', 42, 0] => (true, false),
            [b'M', b'M', 0, 42] => (false, false),
            [b'I', b'I', 43, 0] => (true, true),
            [b'M', b'M', 0, 43] => (false, true),
            _ => return Ok(None),
        };
        let mut tiff = Self {
            file,
            is_little,
            is_big,
            pages: Vec::new(),
        };
        tiff.pages = tiff.find_pages()?;
        Ok(Some(tiff))
    }

    pub fn count(&self) -> usize {
        self.pages.len()
    }

    /// Where the header says where the first directory is.
    fn header_at(&self) -> u64 {
        self.wide() as u64
    }

    /// The directories of the pages, in their order. A chain that comes back to
    /// a directory ends there. A directory that cannot be read counts as a
    /// page: `read` then says which one it is.
    fn find_pages(&mut self) -> Result<Vec<u64>> {
        let mut next = self.place(self.header_at())?;
        let first = next;
        let mut seen = HashSet::new();
        let mut pages = Vec::new();
        while next != 0 && seen.insert(next) {
            let Ok(directory) = self.directory(next) else {
                pages.push(next);
                break;
            };
            let kind = self.number(&directory, SUBFILE_KIND).unwrap_or(0);
            if kind & NO_PAGE == 0 {
                pages.push(next);
            }
            next = directory.next;
        }
        if pages.is_empty() {
            // Nothing says that it is a page, and the file has nothing else.
            pages.push(first);
        }
        Ok(pages)
    }

    /// Bytes of a place in the file, and of the number of values of an entry.
    fn wide(&self) -> usize {
        if self.is_big {
            8
        } else {
            4
        }
    }

    fn bytes_at(&mut self, at: u64, count: usize) -> io::Result<Vec<u8>> {
        let mut bytes = vec![0; count];
        self.file.seek(SeekFrom::Start(at))?;
        self.file.read_exact(&mut bytes)?;
        Ok(bytes)
    }

    /// The number that stands in `bytes`, eight at most.
    fn number_of(&self, bytes: &[u8]) -> u64 {
        let add = |sum: u64, byte: &u8| (sum << 8) | u64::from(*byte);
        match self.is_little {
            true => bytes.iter().rev().fold(0, add),
            false => bytes.iter().fold(0, add),
        }
    }

    /// A place in the file that stands at `at`.
    fn place(&mut self, at: u64) -> io::Result<u64> {
        let bytes = self.bytes_at(at, self.wide())?;
        Ok(self.number_of(&bytes))
    }

    fn directory(&mut self, at: u64) -> io::Result<Directory> {
        let wide = self.wide();
        let (head, size) = if self.is_big { (8, 20) } else { (2, 12) };
        let count = self.bytes_at(at, head)?;
        // The format has 65,536 tags, each one once.
        let count = self.number_of(&count).min(1 << 16) as usize;
        let start = at + head as u64;
        let bytes = self.bytes_at(start, count * size + wide)?;
        let (list, next) = bytes.split_at(count * size);
        let entry = |(index, entry): (usize, &[u8])| {
            let of_tag = Entry {
                kind: self.number_of(&entry[2..4]) as u16,
                count: self.number_of(&entry[4..4 + wide]),
                value_at: start + (index * size + 4 + wide) as u64,
            };
            (self.number_of(&entry[..2]) as u16, of_tag)
        };
        Ok(Directory {
            entries: list.chunks_exact(size).enumerate().map(entry).collect(),
            next: self.number_of(next),
            next_at: start + (count * size) as u64,
        })
    }

    /// The first number of an entry.
    fn number(&mut self, directory: &Directory, tag: u16) -> Option<u64> {
        let entry = directory.entries.get(&tag)?;
        let size = size_of(entry.kind)?;
        let is_inline = entry.count.saturating_mul(size as u64) <= self.wide() as u64;
        let at = match is_inline {
            true => entry.value_at,
            false => self.place(entry.value_at).ok()?,
        };
        let bytes = self.bytes_at(at, size).ok()?;
        Some(self.number_of(&bytes))
    }

    /// The page `index` (from 0), as a reader shows it.
    pub fn read(&mut self, index: usize) -> Result<DynamicImage> {
        let at = self.pages[index];
        let directory = self.directory(at)?;
        self.refuse_turned_bits(&directory)?;
        let bits = self.number(&directory, BITS).unwrap_or(1);
        let is_one = self.number(&directory, SAMPLES).unwrap_or(1) == 1;
        let colours = self.number(&directory, COLOURS).filter(|_| is_one);
        let mut picture = match (colours, bits) {
            (Some(FROM_TABLE), 1..=8) => {
                let table = self.colour_table(&directory, bits)?;
                self.small_numbers(at, &directory, bits, &table)?
            }
            // The crate `image` has no shades of 2 and 4 bits.
            (Some(0 | BLACK_IS_ZERO), 2 | 4) => {
                self.small_numbers(at, &directory, bits, &shades(bits))?
            }
            _ => {
                let view = self.view(self.only(at, &directory).into())?;
                let decoder = ImageReader::with_format(view, ImageFormat::Tiff).into_decoder()?;
                DynamicImage::from_decoder(decoder)?
            }
        };
        let turn = self.number(&directory, TURN);
        let turn = turn.and_then(|turn| Orientation::from_exif(turn.try_into().ok()?));
        picture.apply_orientation(turn.unwrap_or(Orientation::NoTransforms));
        Ok(picture)
    }

    /// The crate `image` does not turn the bits, so it would give wrong colours.
    fn refuse_turned_bits(&mut self, directory: &Directory) -> Result<()> {
        let is_turned = self.number(directory, BIT_ORDER) == Some(LOWEST_FIRST);
        if is_turned && self.number(directory, PACKING) != Some(JPEG) {
            bail!("TIFF {BIT_ORDER}: {LOWEST_FIRST}");
        }
        Ok(())
    }

    /// The colours of `COLOUR_TABLE`: all reds, all greens, all blues.
    fn colour_table(&mut self, directory: &Directory, bits: u64) -> Result<Vec<Rgb<u8>>> {
        let entry = directory.entries.get(&COLOUR_TABLE).copied();
        let entry = entry.context("TIFF 320")?;
        let count = 1 << bits;
        let at = self.place(entry.value_at)?;
        let bytes = self.bytes_at(at, count * 3 * 2)?;
        let numbers = bytes.chunks_exact(2).map(|pair| self.number_of(pair));
        let numbers: Vec<u64> = numbers.collect();
        // Some programs write one byte for a colour and not two.
        let is_small = numbers.iter().all(|number| *number < 256);
        let part = |place: usize| (numbers[place] >> if is_small { 0 } else { 8 }) as u8;
        let colour = |place| Rgb([part(place), part(place + count), part(place + 2 * count)]);
        Ok((0..count).map(colour).collect())
    }

    /// A page whose dots are numbers of `colours`. The crate `tiff` unpacks
    /// them when the page says that they are shades.
    fn small_numbers(
        &mut self,
        at: u64,
        directory: &Directory,
        bits: u64,
        colours: &[Rgb<u8>],
    ) -> Result<DynamicImage> {
        let mut changes = Vec::from(self.only(at, directory));
        if let Some(entry) = directory.entries.get(&COLOURS) {
            let is_table = self.number(directory, COLOURS) == Some(FROM_TABLE);
            changes.extend(is_table.then(|| (entry.value_at, self.bytes_of(BLACK_IS_ZERO, 2))));
        }
        let mut decoder = Decoder::new(self.view(changes)?)?;
        let (width, height) = decoder.dimensions()?;
        let DecodingResult::U8(rows) = decoder.read_image()? else {
            bail!("TIFF 258: {bits}");
        };
        let bits = bits as usize;
        let row = (width as usize * bits).div_ceil(8);
        let dot = |x: u32, y: u32| {
            let place = x as usize * bits;
            let byte = *rows.get(y as usize * row + place / 8)? as usize;
            let number = (byte >> (8 - bits - place % 8)) & ((1 << bits) - 1);
            colours.get(number).copied()
        };
        let picture = RgbImage::from_fn(width, height, |x, y| dot(x, y).unwrap_or(Rgb([0; 3])));
        Ok(picture.into())
    }

    /// The changes that make the directory at `at` the only one.
    fn only(&self, at: u64, directory: &Directory) -> [Change; 2] {
        let wide = self.wide();
        [
            (self.header_at(), self.bytes_of(at, wide)),
            (directory.next_at, vec![0; wide]),
        ]
    }

    fn bytes_of(&self, number: u64, size: usize) -> Vec<u8> {
        let mut bytes = number.to_le_bytes()[..size].to_vec();
        if !self.is_little {
            bytes.reverse();
        }
        bytes
    }

    fn view(&mut self, changes: Vec<Change>) -> io::Result<BufReader<View<&mut File>>> {
        let file = self.file.get_mut();
        file.seek(SeekFrom::Start(0))?;
        Ok(BufReader::new(View {
            file,
            at: 0,
            changes,
        }))
    }
}

/// From black to white, in even steps.
fn shades(bits: u64) -> Vec<Rgb<u8>> {
    let last = (1_u32 << bits) - 1;
    let shade = |step: u32| Rgb([(step * 255 / last) as u8; 3]);
    (0..=last).map(shade).collect()
}

/// Bytes of one number of an entry: BYTE, SHORT, LONG and LONG8.
fn size_of(kind: u16) -> Option<usize> {
    match kind {
        1 => Some(1),
        3 => Some(2),
        4 => Some(4),
        16 => Some(8),
        _ => None,
    }
}
