//! What one face of a font file is, and if this app may write it into a PDF.
//!
//! The reader takes only the tables that it needs. The fonts of one PC can
//! have hundreds of megabytes, and the list asks for each file.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use anyhow::{ensure, Context, Result};
use ttf_parser::{name_id, Face, Language, Permissions, RawFaceTables};

/// The facts of a face that a PDF can hold.
#[derive(Debug, Clone, PartialEq)]
pub struct FaceFacts {
    pub postscript_name: String,
    /// 1 (narrowest) to 9 (widest); 5 is the normal width.
    pub width: u16,
    pub weight: u16,
    pub italic: bool,
    pub monospace: bool,
    /// The face has a glyph for each character of its family name.
    pub names_itself: bool,
    /// The file has more than one style. A PDF gets the default one.
    pub variable: bool,
}

/// Reads face `index` of `path`. An error says why a PDF cannot hold the
/// face: a damaged file, PostScript outlines, or a licence that forbids it.
pub fn read_facts(path: &Path, index: u32, family: &str) -> Result<FaceFacts> {
    let mut file = FontFile::open(path, index)?;
    let head = file.table(b"head")?;
    let hhea = file.table(b"hhea")?;
    let maxp = file.table(b"maxp")?;
    let name = file.table(b"name")?;
    let cmap = file.table(b"cmap")?;
    let os2 = file.table(b"OS/2").ok();
    let post = file.table(b"post").ok();
    check_outlines(&mut file, &head, &maxp)?;

    let face = Face::from_raw_tables(RawFaceTables {
        head: &head,
        hhea: &hhea,
        maxp: &maxp,
        name: Some(&name),
        cmap: Some(&cmap),
        os2: os2.as_deref(),
        post: post.as_deref(),
        ..Default::default()
    })
    .context("damaged font tables")?;
    ensure!(may_embed(&face), "the licence forbids embedding");

    Ok(FaceFacts {
        postscript_name: postscript_name(&face).context("no PostScript name")?,
        width: face.width().to_number(),
        weight: face.weight().to_number(),
        italic: face.is_italic() || face.is_oblique(),
        monospace: face.is_monospaced(),
        names_itself: family.chars().all(|c| has_glyph(&face, c)),
        variable: file.range(b"fvar").is_ok(),
    })
}

/// The PostScript name of a face. The record for Windows in English wins,
/// because Windows and the saved items use that one.
pub fn postscript_name(face: &Face) -> Option<String> {
    let names = || {
        face.names()
            .into_iter()
            .filter(|name| name.name_id == name_id::POST_SCRIPT_NAME)
    };
    names()
        .filter(|name| name.language() == Language::English_UnitedStates)
        .chain(names())
        .find_map(|name| name.to_string())
        .or_else(|| {
            // Old fonts have only the record for Macs, which is ASCII here.
            names().find_map(|name| String::from_utf8(name.name.to_vec()).ok())
        })
        .filter(|name| !name.is_empty())
}

/// Glyph 0 is the box for a missing character.
pub fn has_glyph(face: &Face, character: char) -> bool {
    face.glyph_index(character)
        .is_some_and(|glyph| glyph.0 != 0)
}

/// The licence bits of the font (`OS/2.fsType`). A font with no such table
/// states no limit.
fn may_embed(face: &Face) -> bool {
    if face.tables().os2.is_none() {
        return true;
    }
    !matches!(face.permissions(), None | Some(Permissions::Restricted))
        && face.is_subsetting_allowed()
        && face.is_outline_embedding_allowed()
}

/// A PDF gets the `glyf` outlines of a face. Each glyph must lie inside its
/// table, so a cut or damaged file is refused here and not at the save.
fn check_outlines(file: &mut FontFile, head: &[u8], maxp: &[u8]) -> Result<()> {
    let glyf_length = file.range(b"glyf").context("no TrueType outlines")?.length;
    let loca = file.table(b"loca").context("no TrueType outlines")?;
    ensure!(head.len() >= 54 && maxp.len() >= 6, "damaged font tables");
    let glyphs = u16::from_be_bytes([maxp[4], maxp[5]]) as usize;
    let long = head[51] == 1;
    let offsets: Vec<u32> = if long {
        loca.chunks_exact(4)
            .map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
            .collect()
    } else {
        loca.chunks_exact(2)
            .map(|b| u32::from(u16::from_be_bytes([b[0], b[1]])) * 2)
            .collect()
    };
    let used = offsets.get(..=glyphs).context("the glyph index is cut")?;
    ensure!(
        used.is_sorted() && used[glyphs] <= glyf_length,
        "the glyph index points outside the outlines"
    );
    Ok(())
}

struct TableRange {
    tag: [u8; 4],
    offset: u32,
    length: u32,
}

/// An open font file with the table directory of one face.
struct FontFile {
    file: File,
    tables: Vec<TableRange>,
}

impl FontFile {
    fn open(path: &Path, index: u32) -> Result<Self> {
        let mut file = File::open(path)?;
        let size = file.metadata()?.len();
        let mut start = 0;
        let mut header: [u8; 12] = read_at(&mut file, 0)?;
        if &header[..4] == b"ttcf" {
            let faces = be32(&header[8..]);
            ensure!(index < faces, "the collection has no face {index}");
            let entry: [u8; 4] = read_at(&mut file, 12 + 4 * u64::from(index))?;
            start = u64::from(be32(&entry));
            header = read_at(&mut file, start)?;
        } else {
            ensure!(index == 0, "the file has one face");
        }
        let count = u16::from_be_bytes([header[4], header[5]]);
        let mut tables = Vec::with_capacity(count.into());
        for record in 0..u64::from(count) {
            let entry: [u8; 16] = read_at(&mut file, start + 12 + 16 * record)?;
            tables.push(TableRange {
                tag: [entry[0], entry[1], entry[2], entry[3]],
                offset: be32(&entry[8..]),
                length: be32(&entry[12..]),
            });
        }
        let inside = |t: &TableRange| u64::from(t.offset) + u64::from(t.length) <= size;
        ensure!(tables.iter().all(inside), "the file is cut");
        Ok(Self { file, tables })
    }

    fn range(&self, tag: &[u8; 4]) -> Result<&TableRange> {
        self.tables
            .iter()
            .find(|table| &table.tag == tag)
            .with_context(|| format!("no table {}", String::from_utf8_lossy(tag)))
    }

    fn table(&mut self, tag: &[u8; 4]) -> Result<Vec<u8>> {
        let &TableRange { offset, length, .. } = self.range(tag)?;
        // `open` checked the range against the size of the file.
        let mut data = vec![0; length as usize];
        self.file.seek(SeekFrom::Start(offset.into()))?;
        self.file.read_exact(&mut data)?;
        Ok(data)
    }
}

fn read_at<const N: usize>(file: &mut File, offset: u64) -> Result<[u8; N]> {
    let mut data = [0; N];
    file.seek(SeekFrom::Start(offset))?;
    file.read_exact(&mut data)?;
    Ok(data)
}

fn be32(bytes: &[u8]) -> u32 {
    u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
}
