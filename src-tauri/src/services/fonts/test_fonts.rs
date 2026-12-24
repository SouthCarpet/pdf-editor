//! Small fonts for the tests, built in memory. No font of Windows is in this
//! repository. Each glyph is one rectangle of its own width, so the outline
//! of a glyph tells which face it came from.

/// Installable: the font may be embedded and subset.
pub const INSTALLABLE: u16 = 0x0000;
/// Restricted licence: the font must not be embedded.
pub const RESTRICTED: u16 = 0x0002;
/// Editable embedding, but only of the whole font.
pub const NO_SUBSETTING: u16 = 0x0108;

#[derive(Clone, Copy, PartialEq)]
pub enum Outlines {
    TrueType,
    /// An OpenType font with PostScript outlines (`.otf`).
    Cff,
}

#[derive(Clone, Copy)]
pub struct TestFont<'a> {
    pub postscript_name: &'a str,
    /// The characters in code order, each with the width of its rectangle.
    pub glyphs: &'a [(char, i16)],
    pub embedding: u16,
    /// `OS/2.usWidthClass`: 5 is normal, 3 is condensed.
    pub width: u16,
    /// The file has more than one style (an `fvar` table).
    pub variable: bool,
    pub outlines: Outlines,
}

impl<'a> TestFont<'a> {
    pub fn new(postscript_name: &'a str, glyphs: &'a [(char, i16)]) -> Self {
        Self {
            postscript_name,
            glyphs,
            embedding: INSTALLABLE,
            width: 5,
            variable: false,
            outlines: Outlines::TrueType,
        }
    }

    pub fn build(&self) -> Vec<u8> {
        let glyph_count = self.glyphs.len() as u16 + 1;
        let (glyf, loca) = self.glyf_and_loca();
        let mut tables = vec![
            (*b"OS/2", self.os2()),
            (*b"cmap", self.cmap()),
            (*b"head", head()),
            (*b"hhea", hhea(glyph_count)),
            (*b"hmtx", self.hmtx()),
            (*b"maxp", maxp(glyph_count)),
            (*b"name", self.name()),
        ];
        match self.outlines {
            Outlines::TrueType => tables.extend([(*b"glyf", glyf), (*b"loca", loca)]),
            Outlines::Cff => tables.push((*b"CFF ", vec![1, 0, 4, 1])),
        }
        if self.variable {
            tables.push((*b"fvar", vec![0; 16]));
        }
        tables.sort_by_key(|(tag, _)| *tag);
        sfnt(self.outlines, &tables)
    }

    fn glyf_and_loca(&self) -> (Vec<u8>, Vec<u8>) {
        let mut glyf = rectangle(50);
        let mut loca = be(&[0, glyf.len() as i32 / 2]);
        for (_, width) in self.glyphs {
            glyf.extend(rectangle(*width));
            loca.extend(be(&[glyf.len() as i32 / 2]));
        }
        (glyf, loca)
    }

    fn hmtx(&self) -> Vec<u8> {
        let mut out = be(&[100, 0]);
        for (_, width) in self.glyphs {
            out.extend(be(&[*width as i32 + 100, 0]));
        }
        out
    }

    /// One format 12 group for each character.
    fn cmap(&self) -> Vec<u8> {
        let count = self.glyphs.len() as u32;
        let mut out = be(&[0, 1, 3, 10, 0, 12, 12, 0]);
        for value in [16 + 12 * count, 0, count] {
            out.extend(value.to_be_bytes());
        }
        for (index, (character, _)) in self.glyphs.iter().enumerate() {
            for value in [*character as u32, *character as u32, index as u32 + 1] {
                out.extend(value.to_be_bytes());
            }
        }
        out
    }

    /// The name for old Macs comes first, as in the fonts of Windows.
    fn name(&self) -> Vec<u8> {
        let mac = self.postscript_name.as_bytes().to_vec();
        let windows: Vec<u8> = self
            .postscript_name
            .encode_utf16()
            .flat_map(u16::to_be_bytes)
            .collect();
        let mut out = be(&[0, 2, 30]);
        out.extend(be(&[1, 0, 0, 6, mac.len() as i32, 0]));
        out.extend(be(&[
            3,
            1,
            0x409,
            6,
            windows.len() as i32,
            mac.len() as i32,
        ]));
        out.extend(mac);
        out.extend(windows);
        out
    }

    fn os2(&self) -> Vec<u8> {
        let mut out = vec![0u8; 96];
        out[..10].copy_from_slice(&be(&[
            4,
            500,
            400,
            self.width as i32,
            self.embedding as i32,
        ]));
        out[62..64].copy_from_slice(&be(&[0x40]));
        out[88..90].copy_from_slice(&be(&[700]));
        out
    }
}

/// A font collection (`.ttc`) with these faces.
pub fn collection(faces: &[Vec<u8>]) -> Vec<u8> {
    let mut out = b"ttcf\0\x01\0\0".to_vec();
    out.extend((faces.len() as u32).to_be_bytes());
    let mut start = 12 + 4 * faces.len();
    for face in faces {
        out.extend((start as u32).to_be_bytes());
        start += face.len();
    }
    for face in faces {
        let base = out.len() as u32;
        let mut face = face.clone();
        let tables = u16::from_be_bytes([face[4], face[5]]) as usize;
        for record in (0..tables).map(|index| 12 + index * 16) {
            let offset = u32::from_be_bytes(face[record + 8..record + 12].try_into().unwrap());
            face[record + 8..record + 12].copy_from_slice(&(offset + base).to_be_bytes());
        }
        out.extend(face);
    }
    out
}

/// The values as 16-bit words, high byte first.
fn be(values: &[i32]) -> Vec<u8> {
    values
        .iter()
        .flat_map(|value| (*value as u16).to_be_bytes())
        .collect()
}

/// One contour: four corners, each on the curve.
fn rectangle(width: i16) -> Vec<u8> {
    let width = width as i32;
    let mut out = be(&[1, 0, 0, width, 700, 3, 0]);
    out.extend([1u8; 4]);
    out.extend(be(&[0, width, 0, -width, 0, 0, 700, 0]));
    out
}

fn head() -> Vec<u8> {
    let mut out = vec![0u8; 54];
    out[..4].copy_from_slice(&[0, 1, 0, 0]);
    out[12..16].copy_from_slice(&[0x5F, 0x0F, 0x3C, 0xF5]);
    out[18..20].copy_from_slice(&be(&[1000]));
    out[36..44].copy_from_slice(&be(&[0, 0, 1000, 700]));
    out
}

fn hhea(glyph_count: u16) -> Vec<u8> {
    let mut out = vec![0u8; 36];
    out[..8].copy_from_slice(&[0, 1, 0, 0, 0x03, 0x20, 0xFF, 0x38]);
    out[34..36].copy_from_slice(&glyph_count.to_be_bytes());
    out
}

fn maxp(glyph_count: u16) -> Vec<u8> {
    let mut out = vec![0u8; 32];
    out[..4].copy_from_slice(&[0, 1, 0, 0]);
    out[4..6].copy_from_slice(&glyph_count.to_be_bytes());
    out
}

fn sfnt(outlines: Outlines, tables: &[([u8; 4], Vec<u8>)]) -> Vec<u8> {
    let mut out = match outlines {
        Outlines::TrueType => vec![0, 1, 0, 0],
        Outlines::Cff => b"OTTO".to_vec(),
    };
    out.extend(be(&[tables.len() as i32, 0, 0, 0]));
    let mut offset = 12 + 16 * tables.len();
    for (tag, data) in tables {
        out.extend(tag);
        for value in [0, offset as u32, data.len() as u32] {
            out.extend(value.to_be_bytes());
        }
        offset += data.len().next_multiple_of(4);
    }
    for (_, data) in tables {
        out.extend(data);
        out.resize(out.len().next_multiple_of(4), 0);
    }
    out
}
