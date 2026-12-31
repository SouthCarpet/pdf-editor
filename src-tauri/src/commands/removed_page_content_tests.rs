//! A removed page is gone also when a kept page is packed in a rare way or is
//! damaged (plan 177 A6, fix round 1, F2). All pages share one list with the
//! picture `Lone` of the removed page. The packers here follow ISO 32000-1,
//! 7.4, and `the_kept_pages_look_the_same` asks MuPDF and Ghostscript.
use super::option_proof_tests::{page_dict, page_ids, real_test, Desk};
use super::removed_page_tests::{each_way, words};
use crate::error::AppError;
use crate::pipeline::dag::NodeKind;
use crate::services::pdf_editor::{delete_pages, extract_pages, reorder_pages, split_pdf};
use crate::services::pdf_guard::load_guarded;
use flate2::{write::ZlibEncoder, Compression};
use lopdf::{dictionary, Dictionary, Document, Object, ObjectId, Stream};
use std::io::Write;
use std::path::{Path, PathBuf};

mod lists_tests;

// ---- The packers ----

fn flate(bytes: &[u8]) -> Vec<u8> {
    flate_at(bytes, Compression::default())
}

fn flate_at(bytes: &[u8], level: Compression) -> Vec<u8> {
    let mut packer = ZlibEncoder::new(Vec::new(), level);
    packer.write_all(bytes).unwrap();
    packer.finish().unwrap()
}

/// Each byte as a code of its own. The codes get longer as the table of the
/// reader grows, one code earlier or later (`/EarlyChange`).
fn lzw(bytes: &[u8], early_change: usize) -> Vec<u8> {
    let (mut bits, mut width, mut table) = (Vec::new(), 9, 258);
    let mut put = |code: usize, width: usize| {
        bits.extend((0..width).rev().map(|bit| code >> bit & 1 == 1));
    };
    put(256, width);
    for (place, byte) in bytes.iter().enumerate() {
        put(usize::from(*byte), width);
        table += usize::from(place > 0);
        assert!(table < 4000, "this packer never clears the table");
        if table + early_change >= 1 << width {
            width += 1;
        }
    }
    put(257, width);
    let byte = |bits: &[bool]| {
        (0..8).fold(0, |byte, at| {
            byte << 1 | u8::from(bits.get(at) == Some(&true))
        })
    };
    bits.chunks(8).map(byte).collect()
}

fn ascii85(bytes: &[u8]) -> Vec<u8> {
    let mut packed = Vec::new();
    for group in bytes.chunks(4) {
        let mut four = [0; 4];
        four[..group.len()].copy_from_slice(group);
        let number = u32::from_be_bytes(four);
        let letters = [4, 3, 2, 1, 0].map(|power| (number / 85_u32.pow(power) % 85) as u8 + b'!');
        match (number, group.len()) {
            (0, 4) => packed.push(b'z'),
            (_, length) => packed.extend(&letters[..=length]),
        }
    }
    packed.extend(b"~>");
    packed
}

fn hex(bytes: &[u8]) -> Vec<u8> {
    let digits: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    format!("{digits}>").into_bytes()
}

/// Two bytes as they are, then one byte two times, and so on.
fn runs(bytes: &[u8]) -> Vec<u8> {
    let mut packed = Vec::new();
    for part in bytes.chunk_by(|a, b| a == b) {
        match part.len() {
            1 => packed.extend([0, part[0]]),
            length => {
                for piece in vec![part[0]; length].chunks(128) {
                    match piece.len() {
                        1 => packed.extend([0, part[0]]),
                        length => packed.extend([(257 - length) as u8, part[0]]),
                    }
                }
            }
        }
    }
    packed.push(128);
    packed
}

/// Rows of ten bytes, each as the difference to its neighbours: the five kinds
/// of PNG in turn.
fn png_rows(bytes: &[u8]) -> Vec<u8> {
    let mut packed = Vec::new();
    let mut above = [0_u8; 10];
    for (number, row) in padded(bytes).chunks(10).enumerate() {
        let kind = number % 5;
        packed.push(kind as u8);
        for at in 0..10 {
            let (left, corner) = match at {
                0 => (0, 0),
                _ => (i32::from(row[at - 1]), i32::from(above[at - 1])),
            };
            let up = i32::from(above[at]);
            let near = left + up - corner;
            let paeth = match (
                (near - left).abs(),
                (near - up).abs(),
                (near - corner).abs(),
            ) {
                (a, b, c) if a <= b && a <= c => left,
                (_, b, c) if b <= c => up,
                _ => corner,
            };
            let guess = [0, left, up, (left + up) / 2, paeth][kind];
            packed.push((i32::from(row[at]) - guess).rem_euclid(256) as u8);
        }
        above.copy_from_slice(row);
    }
    packed
}

/// Rows of ten bytes, each byte as the difference to the one before it.
fn tiff_rows(bytes: &[u8]) -> Vec<u8> {
    let mut packed = padded(bytes);
    for row in packed.chunks_mut(10) {
        for at in (1..10).rev() {
            row[at] = row[at].wrapping_sub(row[at - 1]);
        }
    }
    packed
}

fn padded(bytes: &[u8]) -> Vec<u8> {
    let mut bytes = bytes.to_vec();
    bytes.resize(bytes.len().next_multiple_of(10), b' ');
    bytes
}

// ---- The tables ----

/// A content in one form: its name, its entries and its bytes.
struct Packed {
    name: &'static str,
    entries: Dictionary,
    bytes: Vec<u8>,
}

fn packed(name: &'static str, entries: Dictionary, bytes: Vec<u8>) -> Packed {
    Packed {
        name,
        entries,
        bytes,
    }
}

fn names(names: &[&str]) -> Object {
    let names = names
        .iter()
        .map(|name| Object::Name(name.as_bytes().to_vec()));
    names.collect::<Vec<_>>().into()
}

fn rows_of_ten(predictor: i64) -> Dictionary {
    dictionary! { "Predictor" => predictor, "Columns" => 10 }
}

/// The parameters of a lock that changes no byte (ISO 32000-2, 7.4.10).
fn open_lock() -> Dictionary {
    dictionary! { "Type" => "CryptFilterDecodeParms", "Name" => "Identity" }
}

/// Each form of a filter that a content can have (ISO 32000-1, 7.4). `F`, `AHx`
/// and the other short names belong to an inline picture, and the readers take
/// them here too.
fn each_form(t: &[u8]) -> Vec<Packed> {
    let null = Object::Null;
    let late = || dictionary! { "EarlyChange" => 0 };
    let early = dictionary! { "EarlyChange" => 1 };
    let mut late_rows = rows_of_ten(12);
    late_rows.set("EarlyChange", 0);
    let bits = dictionary! { "Predictor" => 15, "Columns" => 80, "BitsPerComponent" => 1 };
    vec![
        packed("no filter", dictionary! {}, t.to_vec()),
        packed("null", dictionary! { "Filter" => null.clone() }, t.to_vec()),
        packed(
            "an empty list",
            dictionary! { "Filter" => names(&[]) },
            t.to_vec(),
        ),
        packed("Flate", dictionary! { "Filter" => "FlateDecode" }, flate(t)),
        packed("Fl", dictionary! { "Filter" => "Fl" }, flate(t)),
        packed(
            "Flate in a list",
            dictionary! { "Filter" => names(&["FlateDecode"]) },
            flate(t),
        ),
        packed("LZW", dictionary! { "Filter" => "LZWDecode" }, lzw(t, 1)),
        packed("LZW, short", dictionary! { "Filter" => "LZW" }, lzw(t, 1)),
        packed(
            "LZW, 1",
            dictionary! { "Filter" => "LZWDecode", "DecodeParms" => early },
            lzw(t, 1),
        ),
        packed(
            "LZW, 0",
            dictionary! { "Filter" => "LZWDecode", "DecodeParms" => late() },
            lzw(t, 0),
        ),
        packed(
            "ASCII85",
            dictionary! { "Filter" => "ASCII85Decode" },
            ascii85(t),
        ),
        packed("A85", dictionary! { "Filter" => "A85" }, ascii85(t)),
        packed(
            "ASCIIHex",
            dictionary! { "Filter" => "ASCIIHexDecode" },
            hex(t),
        ),
        packed("AHx", dictionary! { "Filter" => "AHx" }, hex(t)),
        packed(
            "RunLength",
            dictionary! { "Filter" => "RunLengthDecode" },
            runs(t),
        ),
        packed("RL", dictionary! { "Filter" => "RL" }, runs(t)),
        packed(
            "ASCII85, Flate",
            dictionary! { "Filter" => names(&["ASCII85Decode", "FlateDecode"]) },
            ascii85(&flate(t)),
        ),
        packed(
            "AHx, RL, Fl",
            dictionary! { "Filter" => names(&["AHx", "RL", "Fl"]) },
            hex(&runs(&flate(t))),
        ),
        packed(
            "parms null",
            dictionary! { "Filter" => "FlateDecode", "DecodeParms" => null.clone() },
            flate(t),
        ),
        packed(
            "parms a list with null",
            dictionary! { "Filter" => names(&["FlateDecode"]), "DecodeParms" => vec![null.clone()] },
            flate(t),
        ),
        packed(
            "parms a list with null and a dictionary",
            dictionary! { "Filter" => names(&["A85", "LZW"]),
            "DecodeParms" => vec![null, late().into()] },
            ascii85(&lzw(t, 0)),
        ),
        packed(
            "PNG rows",
            dictionary! { "Filter" => "FlateDecode", "DecodeParms" => rows_of_ten(12) },
            flate(&png_rows(t)),
        ),
        packed(
            "PNG rows, a list",
            dictionary! { "Filter" => names(&["FlateDecode"]),
            "DecodeParms" => vec![rows_of_ten(10).into()] },
            flate(&png_rows(t)),
        ),
        packed(
            "PNG rows of bits",
            dictionary! { "Filter" => "FlateDecode", "DecodeParms" => bits },
            flate(&png_rows(t)),
        ),
        packed(
            "PNG rows, DP",
            dictionary! { "Filter" => "Fl", "DP" => rows_of_ten(12) },
            flate(&png_rows(t)),
        ),
        packed(
            "PNG rows, LZW 0",
            dictionary! { "Filter" => "LZWDecode", "DecodeParms" => late_rows },
            lzw(&png_rows(t), 0),
        ),
        packed(
            "TIFF rows",
            dictionary! { "Filter" => "FlateDecode", "DecodeParms" => rows_of_ten(2) },
            flate(&tiff_rows(t)),
        ),
        packed(
            "an open lock with no name",
            dictionary! { "Filter" => "Crypt" },
            t.to_vec(),
        ),
        packed(
            "an open lock",
            dictionary! { "Filter" => "Crypt", "DecodeParms" => open_lock() },
            t.to_vec(),
        ),
        packed(
            "an open lock, Flate",
            dictionary! { "Filter" => names(&["Crypt", "FlateDecode"]),
            "DecodeParms" => vec![open_lock().into(), Object::Null] },
            flate(t),
        ),
    ]
}

const LINES: &str = "0.5 w 60 60 m 70 70 l S\n1 w 60 70 m 70 60 l S\n";
const BOTH: &str = "q 20 0 0 20 10 10 cm /Both Do Q\n";

/// Long enough for LZW codes of 10 and 11 bits.
fn content() -> Vec<u8> {
    [BOTH, &LINES.repeat(20)].concat().into_bytes()
}

/// Damaged contents: up to the damage each one draws `Both`, and after it
/// `Later`. With each one the pictures that its page still names.
fn each_damage() -> Vec<(Packed, &'static [&'static str])> {
    let later = "q 20 0 0 20 40 10 cm /Later Do Q\n";
    let t = [BOTH, &LINES.repeat(20), later].concat().into_bytes();
    let plain = |end: &str| {
        [BOTH, LINES, "q 20 0 0 20 40 10 cm ", end]
            .concat()
            .into_bytes()
    };
    let half = |bytes: Vec<u8>| bytes[..bytes.len() / 2].to_vec();
    let with = |filter: &str| dictionary! { "Filter" => filter };
    // Lines that do not pack well, so the first half holds the first picture.
    let line = |n: u32| {
        format!(
            "{}.{} 60 m 70 {}.{n} l S\n",
            n % 7 + 60,
            n * 7919,
            n % 9 + 60
        )
    };
    let lines: String = (0..300).map(line).collect();
    let long = [BOTH, &lines, later].concat().into_bytes();
    let mut damaged = flate(&long);
    let middle = damaged.len() / 2;
    damaged[middle..middle + 20].fill(0xff);
    let mut no_checksum = flate(&t);
    no_checksum.truncate(no_checksum.len() - 4);
    // Level 0 keeps the letters, so the cut stands inside of the name.
    let mut in_a_name = flate_at(&t, Compression::none());
    let name = in_a_name
        .windows(6)
        .rposition(|word| word == b"/Later")
        .unwrap();
    in_a_name.truncate(name + 3);
    let odd = |mut bytes: Vec<u8>, letter: u8| {
        let middle = bytes.len() / 2;
        bytes[middle] = letter;
        bytes
    };
    let mut short_row = png_rows(&t);
    short_row.truncate(short_row.len() / 2 + 4);
    let rows = dictionary! { "Filter" => "FlateDecode", "DecodeParms" => rows_of_ten(12) };
    vec![
        (
            packed("Flate, cut", with("FlateDecode"), half(flate(&long))),
            &["Both"],
        ),
        (
            packed("Flate, damaged", with("FlateDecode"), damaged),
            &["Both"],
        ),
        (
            packed("Flate, no checksum", with("FlateDecode"), no_checksum),
            &["Both", "Later"],
        ),
        (
            packed("Flate, cut in a name", with("FlateDecode"), in_a_name),
            &["Both", "Later"],
        ),
        (
            packed("LZW, cut", with("LZWDecode"), half(lzw(&t, 1))),
            &["Both"],
        ),
        (
            packed("ASCII85, cut", with("ASCII85Decode"), half(ascii85(&t))),
            &["Both"],
        ),
        (
            packed(
                "ASCII85, odd",
                with("ASCII85Decode"),
                odd(ascii85(&t), 0x7f),
            ),
            &["Both"],
        ),
        (
            packed("ASCIIHex, odd", with("ASCIIHexDecode"), odd(hex(&t), b'x')),
            &["Both"],
        ),
        (
            packed("RunLength, cut", with("RunLengthDecode"), half(runs(&t))),
            &["Both"],
        ),
        (packed("a short row", rows, flate(&short_row)), &["Both"]),
        (
            packed("cut in a name", dictionary! {}, plain("/Lat")),
            &["Both", "Later"],
        ),
        (
            packed("cut in a name with a sign", dictionary! {}, plain("/My#2")),
            &["Both", "My Picture"],
        ),
        (
            packed("cut after the sign", dictionary! {}, plain("/")),
            &["Both"],
        ),
        (
            packed(
                "a name with a sign",
                dictionary! {},
                plain("/My#20Picture Do Q"),
            ),
            &["Both", "My Picture"],
        ),
    ]
}

/// Contents that nobody may write, and one that is too large.
fn each_unreadable() -> Vec<Packed> {
    let t = &content();
    let with = |filter: &str| dictionary! { "Filter" => filter };
    let wide = dictionary! { "Predictor" => 2, "Columns" => 5, "BitsPerComponent" => 16 };
    vec![
        packed("a filter of pictures", with("DCTDecode"), t.clone()),
        packed("JBIG2", with("JBIG2Decode"), t.clone()),
        packed("nobody knows it", with("Nonsense"), t.clone()),
        packed(
            "a lock with a name",
            dictionary! { "Filter" => "Crypt", "DecodeParms" => dictionary! { "Name" => "StdCF" } },
            t.clone(),
        ),
        packed("no name", dictionary! { "Filter" => 5 }, t.clone()),
        packed(
            "the last one",
            dictionary! { "Filter" => names(&["Fl", "DCT"]) },
            flate(t),
        ),
        packed(
            "too large",
            with("FlateDecode"),
            flate(&vec![b' '; 5 * 1024 * 1024]),
        ),
        packed(
            "too large, in runs",
            with("RunLengthDecode"),
            runs(&vec![b' '; 5 * 1024 * 1024]),
        ),
        packed(
            "too large, in letters",
            with("ASCII85Decode"),
            ascii85(&vec![0; 5 * 1024 * 1024]),
        ),
        packed(
            "rows of 16 bits",
            dictionary! { "Filter" => "Fl", "DecodeParms" => wide },
            flate(t),
        ),
    ]
}

// ---- The document ----

/// Where the packed content of a page stands. Each part but the first one has
/// no list of its own, so it takes the names from the list of the page.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Place {
    Page,
    Form,
    Pattern,
    Letter,
    Look,
}

/// One page for each content, and the page to remove in the second place.
/// All pages share one list.
fn book(contents: Vec<(Packed, Place)>) -> Document {
    let mut doc = Document::with_version("1.7");
    let (tree, list) = (doc.new_object_id(), doc.new_object_id());
    let mut pictures = Dictionary::new();
    let each = [
        ("Both", "KEPT-picture"),
        ("Later", "KEPT-latest1"),
        ("My Picture", "KEPT-spaces1"),
        ("Lone", "GONE-picture"),
    ];
    for (name, pixels) in each {
        let dict = dictionary! { "Type" => "XObject", "Subtype" => "Image", "Width" => 2,
        "Height" => 2, "BitsPerComponent" => 8, "ColorSpace" => "DeviceRGB" };
        pictures.set(name, doc.add_object(Stream::new(dict, pixels.into())));
    }
    let shape = dictionary! { "Type" => "XObject", "Subtype" => "Form",
    "BBox" => vec![0.into(), 0.into(), 9.into(), 9.into()] };
    let shape = Stream::new(shape, b"0 0 5 5 re f % GONE-shape".to_vec());
    pictures.set("Hidden", doc.add_object(shape));
    let (mut patterns, mut fonts) = (Dictionary::new(), Dictionary::new());

    let mut kids: Vec<Object> = Vec::new();
    for (number, (content, place)) in contents.into_iter().enumerate() {
        let stream = Stream::new(content.entries, content.bytes);
        let part = format!("Part{number}");
        let mut page = Dictionary::new();
        let drawing = match place {
            Place::Page => {
                let content = doc.add_object(stream);
                kids.push(add_page(&mut doc, (tree, list), page, content));
                remove_me(&mut doc, (tree, list), &mut kids);
                continue;
            }
            Place::Form => {
                pictures.set(part.clone(), doc.add_object(form(stream)));
                format!("/{part} Do")
            }
            Place::Pattern => {
                let mut stream = stream;
                stream
                    .dict
                    .extend(&dictionary! { "Type" => "Pattern", "PatternType" => 1,
                    "PaintType" => 1, "TilingType" => 1, "XStep" => 100, "YStep" => 100,
                    "BBox" => vec![0.into(), 0.into(), 100.into(), 100.into()] });
                patterns.set(part.clone(), doc.add_object(stream));
                format!("/Pattern cs /{part} scn 0 0 100 100 re f")
            }
            Place::Letter => {
                let letter = doc.add_object(stream);
                let font = dictionary! { "Type" => "Font", "Subtype" => "Type3",
                "FontBBox" => vec![0.into(), 0.into(), 100.into(), 100.into()],
                "FontMatrix" => vec![1.into(), 0.into(), 0.into(), 1.into(), 0.into(), 0.into()],
                "FirstChar" => 97, "LastChar" => 97, "Widths" => vec![100.into()],
                "Encoding" => dictionary! { "Differences" => vec![97.into(), "a".into()] },
                "CharProcs" => dictionary! { "a" => letter } };
                fonts.set(part.clone(), font);
                format!("BT /{part} 1 Tf (a) Tj ET")
            }
            Place::Look => {
                let look = doc.add_object(form(stream));
                let item = dictionary! { "Type" => "Annot", "Subtype" => "Stamp",
                "Rect" => vec![0.into(), 0.into(), 100.into(), 100.into()], "F" => 4,
                "AP" => dictionary! { "N" => look } };
                page.set("Annots", vec![item.into()]);
                String::new()
            }
        };
        let content = doc.add_object(Stream::new(dictionary! {}, drawing.into_bytes()));
        kids.push(add_page(&mut doc, (tree, list), page, content));
        remove_me(&mut doc, (tree, list), &mut kids);
    }
    let all = dictionary! { "XObject" => pictures, "Pattern" => patterns, "Font" => fonts };
    doc.set_object(list, all);
    let count = kids.len() as i64;
    doc.set_object(
        tree,
        dictionary! { "Type" => "Pages", "Count" => count, "Kids" => kids },
    );
    let root = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => tree });
    doc.trailer.set("Root", root);
    doc
}

fn form(mut stream: Stream) -> Stream {
    stream
        .dict
        .extend(&dictionary! { "Type" => "XObject", "Subtype" => "Form",
        "BBox" => vec![0.into(), 0.into(), 100.into(), 100.into()] });
    stream
}

fn add_page(
    doc: &mut Document,
    (tree, list): (ObjectId, ObjectId),
    mut page: Dictionary,
    content: ObjectId,
) -> Object {
    page.extend(
        &dictionary! { "Type" => "Page", "Parent" => tree, "Resources" => list,
        "MediaBox" => vec![0.into(), 0.into(), 100.into(), 100.into()], "Contents" => content },
    );
    doc.add_object(page).into()
}

/// Adds the page to remove when `kids` has one page.
fn remove_me(doc: &mut Document, nodes: (ObjectId, ObjectId), kids: &mut Vec<Object>) {
    if kids.len() == 1 {
        let content = "(GONE-text) pop /Hidden Do q 20 0 0 20 9 9 cm /Lone Do Q";
        let content = doc.add_object(Stream::new(dictionary! {}, content.into()));
        kids.push(add_page(doc, nodes, Dictionary::new(), content));
    }
}

/// The names of `kind` in the list of page `page` (from 1), in order.
fn listed(doc: &Document, page: usize, kind: &str) -> Vec<String> {
    let list = page_dict(doc, page).get_deref(b"Resources", doc).unwrap();
    let list = list.as_dict().unwrap().get_deref(kind.as_bytes(), doc);
    let list = list.unwrap().as_dict().unwrap().iter();
    let mut names: Vec<String> = list
        .map(|(name, _)| String::from_utf8(name.clone()).unwrap())
        .collect();
    names.sort();
    names
}

// ---- The tests ----

/// Input: page 2 goes, and each kept page is packed in another form. Expected:
/// each kept page names the one picture that it draws, and no word of page 2
/// is in the file.
#[tokio::test]
async fn each_form_of_a_filter_gives_its_names() {
    let desk = Desk::new();
    let forms = each_form(&content());
    let names: Vec<&str> = forms.iter().map(|form| form.name).collect();
    assert_eq!(names.len(), 30);
    let mut doc = book(forms.into_iter().map(|form| (form, Place::Page)).collect());
    let input = desk.save("in.pdf", &mut doc);
    let output = desk.at("out.pdf");

    delete_pages(Path::new(&input), &[2], &output).unwrap();

    let doc = load_guarded(&output).unwrap();
    let wrong = names.iter().enumerate();
    let wrong = wrong.map(|(at, name)| (name, listed(&doc, at + 1, "XObject")));
    let wrong: Vec<_> = wrong.filter(|(_, listed)| listed != &["Both"]).collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert_eq!(words(&output, "GONE-"), Vec::<String>::new());
    assert_eq!(words(&output, "KEPT-"), ["KEPT-picture"]);
}

/// Input: the same forms, and the picture is drawn in the last line. Expected:
/// each form is read up to its end, also where the codes of LZW get longer.
#[tokio::test]
async fn each_form_of_a_filter_is_read_to_its_end() {
    let desk = Desk::new();
    let forms = each_form(&[&LINES.repeat(20), BOTH].concat().into_bytes());
    let names: Vec<&str> = forms.iter().map(|form| form.name).collect();
    let mut doc = book(forms.into_iter().map(|form| (form, Place::Page)).collect());
    let input = desk.save("in.pdf", &mut doc);
    let output = desk.at("out.pdf");

    delete_pages(Path::new(&input), &[2], &output).unwrap();

    let doc = load_guarded(&output).unwrap();
    let rows = names.iter().enumerate();
    let rows = rows.map(|(at, name)| (name, listed(&doc, at + 1, "XObject")));
    let wrong: Vec<_> = rows.filter(|(_, listed)| listed != &["Both"]).collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Input: a list with the colours that a reader takes with no word in the
/// content (ISO 32000-2, 8.6.5.6), one colour that nobody uses, and a picture
/// of the removed page whose name only begins like such a colour. Expected:
/// the kept page holds the three colours and nothing else.
#[tokio::test]
async fn the_colours_that_no_content_names_stay() {
    let desk = Desk::new();
    let mut doc = book(vec![(
        packed("plain", dictionary! {}, content()),
        Place::Page,
    )]);
    let list = page_dict(&doc, 1).get(b"Resources").unwrap();
    let list = list.as_reference().unwrap();
    let mut colours = Dictionary::new();
    for name in ["DefaultCMYK", "DefaultGray", "DefaultRGB", "Unused"] {
        let white = dictionary! { "WhitePoint" => vec![1.into(), 1.into(), 1.into()] };
        colours.set(name, vec!["CalRGB".into(), white.into()]);
    }
    let list = doc.get_dictionary_mut(list).unwrap();
    list.set("ColorSpace", colours);
    let pictures = list.get_mut(b"XObject").unwrap().as_dict_mut().unwrap();
    let lone = pictures.get(b"Lone").unwrap().clone();
    pictures.set("DefaultLogo", lone);
    let input = desk.save("in.pdf", &mut doc);
    let output = desk.at("out.pdf");

    delete_pages(Path::new(&input), &[2], &output).unwrap();

    let doc = load_guarded(&output).unwrap();
    assert_eq!(
        listed(&doc, 1, "ColorSpace"),
        ["DefaultCMYK", "DefaultGray", "DefaultRGB"]
    );
    assert_eq!(listed(&doc, 1, "XObject"), ["Both"]);
}

/// Input: a content that ends too early or is damaged in the middle. Expected:
/// the names before the damage stay, and each one that a cut word can mean.
#[tokio::test]
async fn a_damaged_content_keeps_the_names_before_the_damage() {
    let desk = Desk::new();
    let (contents, expected): (Vec<Packed>, Vec<&[&str]>) = each_damage().into_iter().unzip();
    let names: Vec<&str> = contents.iter().map(|content| content.name).collect();
    let mut doc = book(
        contents
            .into_iter()
            .map(|content| (content, Place::Page))
            .collect(),
    );
    let input = desk.save("in.pdf", &mut doc);
    let output = desk.at("out.pdf");

    delete_pages(Path::new(&input), &[2], &output).unwrap();

    let doc = load_guarded(&output).unwrap();
    let rows = names.iter().zip(expected).enumerate();
    let rows = rows.map(|(at, (name, expected))| (name, listed(&doc, at + 1, "XObject"), expected));
    let wrong: Vec<_> = rows
        .filter(|(_, listed, expected)| listed != expected)
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert_eq!(words(&output, "GONE-"), Vec::<String>::new());
}

/// The three forms for the parts with no list of their own.
fn in_parts() -> Vec<(Packed, Place)> {
    let mut parts = Vec::new();
    for place in [Place::Form, Place::Pattern, Place::Letter, Place::Look] {
        let mut content = content();
        if place == Place::Letter {
            content = [b"100 0 d0 ".to_vec(), content].concat();
        }
        let forms = ["AHx", "PNG rows", "parms a list with null"];
        let packed = each_form(&content).into_iter();
        let packed = packed.filter(|form| forms.contains(&form.name));
        parts.extend(packed.map(|form| (form, place)));
    }
    parts
}

/// Input: a kept page that draws a part with no list of its own: a drawing, a
/// pattern, a letter, the look of an item. Expected: the page names that part
/// and the picture that the part draws, and nothing else.
#[tokio::test]
async fn a_part_with_no_list_gives_its_names_to_the_page() {
    let desk = Desk::new();
    let parts = in_parts();
    let places: Vec<Place> = parts.iter().map(|(_, place)| *place).collect();
    assert_eq!(places.len(), 12);
    let input = desk.save("in.pdf", &mut book(parts));
    let output = desk.at("out.pdf");

    delete_pages(Path::new(&input), &[2], &output).unwrap();

    let doc = load_guarded(&output).unwrap();
    for (at, place) in places.iter().enumerate() {
        let part = format!("Part{at}");
        let kinds = ["XObject", "Pattern", "Font"];
        let [pictures, patterns, fonts] = kinds.map(|kind| listed(&doc, at + 1, kind));
        let (mut picture, mut pattern, mut font) = (vec!["Both"], vec![], vec![]);
        match place {
            Place::Form => picture.push(&part),
            Place::Pattern => pattern.push(part.as_str()),
            Place::Letter => font.push(part.as_str()),
            Place::Page | Place::Look => {}
        }
        assert_eq!(
            (pictures, patterns, fonts),
            (own(picture), own(pattern), own(font)),
            "{place:?}"
        );
    }
    assert_eq!(words(&output, "GONE-"), Vec::<String>::new());
}

fn own(names: Vec<&str>) -> Vec<String> {
    names.into_iter().map(str::to_string).collect()
}

/// Input: three kept pages, packed as hex, with a list of null, and as runs.
/// Expected: each way in the app that takes page 2 out leaves nothing of it.
#[tokio::test]
async fn each_way_reads_the_rare_forms() {
    let desk = Desk::new();
    let forms = ["ASCIIHex", "parms a list with null", "RunLength"];
    let contents = each_form(&content()).into_iter();
    let contents = contents.filter(|form| forms.contains(&form.name));
    let mut doc = book(contents.map(|form| (form, Place::Page)).collect());
    let input = PathBuf::from(desk.save("in.pdf", &mut doc));
    assert_eq!(
        words(&input, "GONE-"),
        ["GONE-picture", "GONE-shape", "GONE-text"]
    );

    let ways = each_way(&desk, &input).await;

    assert_eq!(ways.len(), 9);
    for file in ways.iter().flat_map(|(_, files)| files) {
        assert_eq!(words(file, "GONE-"), Vec::<String>::new(), "{ways:?}");
        assert_eq!(words(file, "KEPT-"), ["KEPT-picture"], "{ways:?}");
    }
}

/// A document of four pages whose page 3 has `content` at `place`.
fn with_unreadable(desk: &Desk, content: Packed, place: Place) -> PathBuf {
    let good = || packed("plain", dictionary! {}, BOTH.into());
    let contents = vec![
        (good(), Place::Page),
        (content, place),
        (good(), Place::Page),
    ];
    PathBuf::from(desk.save("in.pdf", &mut book(contents)))
}

/// The key of the error with the page that it names.
fn stop(result: anyhow::Result<()>) -> (String, Option<u64>) {
    let error = AppError::from(result.unwrap_err());
    (error.key().to_string(), error.data()["page"].as_u64())
}

/// Input: page 3 has a content that the app cannot read. Expected: a run that
/// takes page 2 out stops, names page 3 and writes nothing. A run that takes
/// no page out works.
#[tokio::test]
async fn a_run_that_cannot_promise_the_removal_writes_nothing() {
    let expected = ("kept_page_unreadable".to_string(), Some(3));
    let page = each_unreadable()
        .into_iter()
        .map(|content| (content, Place::Page));
    let parts = [Place::Form, Place::Pattern, Place::Look].map(|place| {
        let content = packed(
            "nobody knows it",
            dictionary! { "Filter" => "Nonsense" },
            content(),
        );
        (content, place)
    });
    for (content, place) in page.chain(parts) {
        let desk = Desk::new();
        let name = content.name;
        let input = with_unreadable(&desk, content, place);
        let (input, output) = (input.as_path(), desk.at("out.pdf"));
        let results = [
            extract_pages(input, &[1, 3, 4], &output),
            delete_pages(input, &[2], &output),
            reorder_pages(input, &[4, 3, 1], &output),
            split_pdf(input, &[3..=4], desk.files.path(), |_| Ok(())).map(|_| ()),
        ];
        for result in results {
            assert_eq!(stop(result), expected, "{name}, {place:?}");
        }
        let files = std::fs::read_dir(desk.files.path()).unwrap().count();
        assert_eq!(files, 1, "{name}, {place:?}: only the input");

        reorder_pages(input, &[4, 3, 2, 1], &output).unwrap();
        assert_eq!(page_ids(&load_guarded(&output).unwrap()).len(), 4, "{name}");
        assert_eq!(words(&output, "GONE-").len(), 3, "{name}");
    }
}

/// The page that nobody can read goes itself: nothing stands in the way.
#[tokio::test]
async fn a_page_that_nobody_can_read_can_go() {
    let desk = Desk::new();
    let content = packed(
        "nobody knows it",
        dictionary! { "Filter" => "Nonsense" },
        content(),
    );
    let input = with_unreadable(&desk, content, Place::Page);
    let output = desk.at("out.pdf");
    extract_pages(&input, &[1, 4], &output).unwrap();
    assert_eq!(words(&output, "GONE-"), Vec::<String>::new());
}

/// The same stop in the Pipeline: the run says it for the file, and no file
/// stays, also not one of the parts before it.
#[tokio::test]
async fn the_steps_stop_for_a_page_that_nobody_can_read() {
    let steps = [
        NodeKind::Extract { pages: vec![1, 3] },
        NodeKind::OrganizeDelete { pages: vec![2] },
        NodeKind::OrganizeReorder {
            new_order: vec![3, 1, 4],
        },
        NodeKind::Split {
            ranges: vec![[1, 1], [3, 4]],
        },
    ];
    for step in steps {
        let desk = Desk::new();
        let content = packed(
            "nobody knows it",
            dictionary! { "Filter" => "Nonsense" },
            content(),
        );
        let input = with_unreadable(&desk, content, Place::Page);
        let name = format!("{step:?}");
        let report = desk.run_step(step, &[input.display().to_string()]).await;
        assert_eq!(report.output_paths, Vec::<String>::new(), "{name}");
        let error = format!("{:?}", report.errors);
        assert!(error.contains("kept_page_unreadable"), "{name}: {error}");
        assert_eq!(desk.work_files(), 0, "{name}");
        let written = std::fs::read_dir(desk.at("out")).map_or(0, Iterator::count);
        assert_eq!(written, 0, "{name}");
    }
}

/// Each page of `file` as a picture, by MuPDF and by Ghostscript.
fn pictures(desk: &Desk, file: &Path, name: &str) -> Vec<image::RgbImage> {
    let sidecar = |name: &str| {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("sidecars");
        folder.join(format!("{name}-x86_64-pc-windows-msvc.exe"))
    };
    let mut mutool = std::process::Command::new(sidecar("mutool"));
    let to = |program: &str| {
        desk.at(&format!("{name}-{program}-%d.png"))
            .display()
            .to_string()
    };
    mutool
        .args(["draw", "-q", "-r", "72", "-c", "rgb", "-o", &to("m")])
        .arg(file);
    let mut ghostscript = std::process::Command::new(sidecar("gswin64c"));
    ghostscript.args(["-q", "-dNOPAUSE", "-dBATCH", "-sDEVICE=png16m", "-r72"]);
    ghostscript
        .arg(format!("-sOutputFile={}", to("g")))
        .arg(file);
    // A damaged page is an error for both, and they go on.
    mutool.output().unwrap();
    ghostscript.output().unwrap();
    let count = page_ids(&load_guarded(file).unwrap()).len();
    let files = ["m", "g"].map(|program| (1..=count).map(move |page| (program, page)));
    let files = files.into_iter().flatten();
    files
        .map(|(program, page)| {
            let file = desk.at(&format!("{name}-{program}-{page}.png"));
            image::open(file).unwrap().to_rgb8()
        })
        .collect()
}

real_test! {
    /// Page against picture, for each form, each damage and each part: the two
    /// readers draw a kept page as before.
    async fn the_kept_pages_look_the_same() {
        let pages = |contents: Vec<Packed>| contents.into_iter().map(|one| (one, Place::Page));
        let damaged = each_damage().into_iter().map(|(content, _)| content).collect();
        let mut cuts = Vec::new();
        let whole = flate(&content());
        for length in 1..20 {
            let bytes = whole[..whole.len() * length / 20].to_vec();
            cuts.push(packed("a cut", dictionary! { "Filter" => "FlateDecode" }, bytes));
        }
        let books = [
            ("forms", pages(each_form(&content())).collect::<Vec<_>>(), true),
            ("damage", pages(damaged).collect(), true),
            ("cuts", pages(cuts).collect(), false),
            ("parts", in_parts(), true),
        ];
        for (name, contents, each_draws) in books {
            let desk = Desk::new();
            let names: Vec<String> = contents
                .iter()
                .map(|(content, place)| format!("{} {place:?}", content.name))
                .collect();
            let input = PathBuf::from(desk.save("in.pdf", &mut book(contents)));
            let output = desk.at("out.pdf");
            delete_pages(&input, &[2], &output).unwrap();
            let mut before = pictures(&desk, &input, "before");
            // The page that went, in the pictures of both readers.
            before.remove(names.len() + 2);
            before.remove(1);
            let after = pictures(&desk, &output, "after");
            assert_eq!(before.len(), after.len(), "{name}");
            for (at, (before, after)) in before.iter().zip(&after).enumerate() {
                let (reader, page) = (at / names.len(), &names[at % names.len()]);
                assert!(before == after, "{name}, reader {reader}: {page} looks different");
                // Ghostscript draws nothing for `/Filter null`.
                let draws = before.pixels().any(|pixel| pixel.0 != [255; 3]);
                assert!(draws || !each_draws || reader == 1, "{name}: {page} is empty");
            }
        }
    }
}
