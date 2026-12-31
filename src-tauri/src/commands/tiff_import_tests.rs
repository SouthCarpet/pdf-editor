//! Plan 177 A6, fix round 1, F6: "each page of a TIFF becomes a page of the
//! PDF, in order, upright, with the page settings of the user."
//!
//! `Tiff` writes the files byte by byte from the TIFF 6.0 specification (and
//! the BigTIFF one), so the expected dots are the ones that the test put in.
//! The page of the PDF is a JPEG, so a colour is right within some steps.
use super::option_proof_tests::{page_box, page_ids, pictures, real_test, Desk};
use crate::commands::convert_export::{convert_pdf_export, ExportArgs};
use crate::commands::convert_import::{convert_to_pdf, ImportArgs};
use crate::error::AppResult;
use crate::pipeline::dag::NodeKind;
use crate::services::image_to_pdf::{images_to_pdf, ImportPage, PageSize};
use crate::services::pdf_guard::load_guarded;
use image::{GrayImage, Luma, Rgb, RgbImage};
use std::cell::RefCell;
use std::path::Path;

const RED: [u8; 3] = [220, 20, 20];
const GREEN: [u8; 3] = [20, 200, 20];
const BLUE: [u8; 3] = [20, 20, 220];
const GREY: [u8; 3] = [85, 85, 85];
const BLACK: [u8; 3] = [0, 0, 0];
const WHITE: [u8; 3] = [255, 255, 255];

/// One page of a TIFF: 32 x 16 dots, and the left half has another colour than
/// the right half, so a turn shows.
#[derive(Clone)]
struct Page {
    width: u32,
    height: u32,
    /// Numbers of one dot, and bits of each.
    samples: usize,
    bits: usize,
    /// `PhotometricInterpretation`.
    colours: u16,
    /// The numbers of a dot of the left and of the right half.
    halves: [Vec<u16>; 2],
    /// More entries of type SHORT.
    more: Vec<(u16, Vec<u16>)>,
    /// `NewSubfileType`.
    subfile: Option<u32>,
    /// `Compression` and the packed dots.
    packed: (u16, Option<Vec<u8>>),
}

impl Page {
    fn new(colours: u16, bits: usize, left: &[u16], right: &[u16]) -> Self {
        Self {
            width: 32,
            height: 16,
            samples: left.len(),
            bits,
            colours,
            halves: [left.to_vec(), right.to_vec()],
            more: Vec::new(),
            subfile: None,
            packed: (1, None),
        }
    }

    fn rgb(left: [u8; 3], right: [u8; 3]) -> Self {
        Self::new(2, 8, &left.map(u16::from), &right.map(u16::from))
    }

    fn with(mut self, tag: u16, values: &[u16]) -> Self {
        self.more.push((tag, values.to_vec()));
        self
    }

    fn sized(self, width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            ..self
        }
    }

    fn subfile(self, kind: u32) -> Self {
        Self {
            subfile: Some(kind),
            ..self
        }
    }

    /// The rows, each one from a new byte.
    fn dots(&self, is_little: bool) -> Vec<u8> {
        let mut bytes = Vec::new();
        for _ in 0..self.height {
            let (mut held, mut count) = (0_u16, 0);
            for x in 0..self.width {
                for number in &self.halves[usize::from(x >= self.width / 2)] {
                    if self.bits == 16 {
                        bytes.extend(short(*number, is_little));
                        continue;
                    }
                    held = (held << self.bits) | number;
                    count += self.bits;
                    if count == 8 {
                        bytes.push(held as u8);
                        (held, count) = (0, 0);
                    }
                }
            }
            if count > 0 {
                bytes.push((held << (8 - count)) as u8);
            }
        }
        bytes
    }
}

fn short(number: u16, is_little: bool) -> [u8; 2] {
    match is_little {
        true => number.to_le_bytes(),
        false => number.to_be_bytes(),
    }
}

/// The form of a file, and where its chain of pages ends.
#[derive(Clone, Copy, Default)]
struct Tiff {
    is_big_endian: bool,
    is_big: bool,
    /// The last page leads to this one (from 0) and not to the end.
    goes_back_to: Option<usize>,
}

impl Tiff {
    fn wide(self, number: u64) -> Vec<u8> {
        match (self.is_big, self.is_big_endian) {
            (true, false) => number.to_le_bytes().to_vec(),
            (true, true) => number.to_be_bytes().to_vec(),
            (false, false) => (number as u32).to_le_bytes().to_vec(),
            (false, true) => (number as u32).to_be_bytes().to_vec(),
        }
    }

    fn long(self, number: u32) -> [u8; 4] {
        match self.is_big_endian {
            true => number.to_be_bytes(),
            false => number.to_le_bytes(),
        }
    }

    fn shorts(self, numbers: &[u16]) -> Vec<u8> {
        let bytes = numbers
            .iter()
            .flat_map(|number| short(*number, !self.is_big_endian));
        bytes.collect()
    }

    fn write(self, pages: &[Page]) -> Vec<u8> {
        let mark = if self.is_big_endian { b"MM" } else { b"II" };
        let mut file = mark.to_vec();
        file.extend(self.shorts(&[if self.is_big { 43 } else { 42 }]));
        if self.is_big {
            file.extend(self.shorts(&[8, 0]));
        }
        // The place that leads to the next directory.
        let mut lead = file.len();
        file.extend(self.wide(0));
        let mut starts = Vec::new();
        for page in pages {
            let dots = file.len() as u64;
            let (packing, content) = page.packed.clone();
            let content = content.unwrap_or_else(|| page.dots(!self.is_big_endian));
            let length = content.len() as u32;
            file.extend(content);
            let mut entries: Vec<(u16, u16, u64, Vec<u8>)> = vec![
                (256, 4, 1, self.long(page.width).to_vec()),
                (257, 4, 1, self.long(page.height).to_vec()),
                (259, 3, 1, self.shorts(&[packing])),
                (262, 3, 1, self.shorts(&[page.colours])),
                (273, 4, 1, self.long(dots as u32).to_vec()),
                (277, 3, 1, self.shorts(&[page.samples as u16])),
                (278, 4, 1, self.long(page.height).to_vec()),
                (279, 4, 1, self.long(length).to_vec()),
            ];
            let bits = (258, vec![page.bits as u16; page.samples]);
            for (tag, values) in page.more.iter().chain([&bits]) {
                entries.push((*tag, 3, values.len() as u64, self.shorts(values)));
            }
            if let Some(kind) = page.subfile {
                entries.push((254, 4, 1, self.long(kind).to_vec()));
            }
            entries.sort_by_key(|(tag, ..)| *tag);
            let room = self.wide(0).len();
            for (_, _, _, value) in &mut entries {
                if value.len() > room {
                    let place = file.len() as u64;
                    file.append(value);
                    *value = self.wide(place);
                }
                value.resize(room, 0);
            }
            let start = file.len();
            starts.push(start as u64);
            let address = self.wide(start as u64);
            file.splice(lead..lead + room, address);
            match self.is_big {
                true => file.extend(self.wide(entries.len() as u64)),
                false => file.extend(self.shorts(&[entries.len() as u16])),
            }
            for (tag, kind, count, value) in entries {
                file.extend(self.shorts(&[tag, kind]));
                file.extend(self.wide(count));
                file.extend(value);
            }
            lead = file.len();
            file.extend(self.wide(0));
        }
        if let Some(page) = self.goes_back_to {
            let address = self.wide(starts[page]);
            file.splice(lead..lead + address.len(), address);
        }
        file
    }
}

async fn import(desk: &Desk, inputs: &[&str], page: ImportPage) -> AppResult<()> {
    let args = ImportArgs {
        inputs: inputs.iter().map(|name| desk.text(name)).collect(),
        output: desk.text("made.pdf"),
        page,
        job_id: "import".into(),
    };
    convert_to_pdf(&desk.state, args).await.map(drop)
}

/// The picture of each page, in the order of the pages.
fn made(path: &Path) -> Vec<RgbImage> {
    let doc = load_guarded(path).unwrap();
    let pictures = pictures(&doc).into_iter();
    let read = pictures.map(|picture| image::load_from_memory(&picture.content));
    read.map(|picture| picture.unwrap().into_rgb8()).collect()
}

/// The colours in the middle of the left and of the right half.
fn halves(picture: &RgbImage) -> [[u8; 3]; 2] {
    let (width, height) = picture.dimensions();
    [width / 4, width * 3 / 4].map(|x| picture.get_pixel(x, height / 2).0)
}

fn is_near(made: [[u8; 3]; 2], wanted: [[u8; 3]; 2]) -> bool {
    let near = |a: &u8, b: &u8| a.abs_diff(*b) <= 12;
    let pairs = made.as_flattened().iter().zip(wanted.as_flattened());
    pairs.into_iter().all(|(a, b)| near(a, b))
}

fn halves_of(path: &Path) -> Vec<[[u8; 3]; 2]> {
    made(path).iter().map(halves).collect()
}

fn assert_pages(name: &str, path: &Path, wanted: &[[[u8; 3]; 2]]) {
    let made = halves_of(path);
    let is_right = made.len() == wanted.len()
        && made
            .iter()
            .zip(wanted)
            .all(|(made, wanted)| is_near(*made, *wanted));
    assert!(is_right, "{name}: {made:?} for {wanted:?}");
}

/// The colour table of the pages "palette": all reds, all greens, all blues.
fn table(bits: usize, colours: &[[u8; 3]]) -> Vec<u16> {
    let count = 1 << bits;
    let part = |part: usize| {
        let colour = move |place: usize| colours.get(place).map_or(0, |colour| colour[part]);
        (0..count).map(move |place| u16::from(colour(place)) * 257)
    };
    (0..3).flat_map(part).collect()
}

/// Input: three pages in each form of colour. Expected: the colours of each
/// page, in the tool and in the step of a Pipeline.
#[tokio::test]
async fn each_page_of_a_tiff_is_a_page_with_its_colours() {
    let marked = table(8, &[RED, GREEN, BLUE]);
    let small = table(4, &[WHITE, BLUE, RED]);
    let two = table(1, &[GREEN, RED]);
    let narrow: Vec<u16> = marked.iter().map(|part| part / 257).collect();
    // The colour of a dot is 255 minus ink, minus black (CMYK, 8 and 16 bits).
    let forms: Vec<(&str, Page, [[u8; 3]; 2])> = vec![
        ("colours", Page::rgb(RED, GREEN), [RED, GREEN]),
        (
            "16 bits",
            Page::new(2, 16, &[0xDC00, 0x1400, 0x1400], &[0x1400, 0x1400, 0xDC00]),
            [RED, BLUE],
        ),
        (
            "black and white, 1 is white",
            Page::new(1, 1, &[0], &[1]),
            [BLACK, WHITE],
        ),
        (
            "black and white, 0 is white",
            Page::new(0, 1, &[0], &[1]),
            [WHITE, BLACK],
        ),
        ("shades", Page::new(1, 8, &[85], &[255]), [GREY, WHITE]),
        (
            "shades of 16 bits",
            Page::new(1, 16, &[0x5555], &[0]),
            [GREY, BLACK],
        ),
        (
            "shades of 4 bits",
            Page::new(1, 4, &[5], &[15]),
            [GREY, WHITE],
        ),
        (
            "shades of 4 bits, 0 is white",
            Page::new(0, 4, &[10], &[15]),
            [GREY, BLACK],
        ),
        (
            "shades of 2 bits",
            Page::new(1, 2, &[1], &[3]),
            [GREY, WHITE],
        ),
        (
            "palette",
            Page::new(3, 8, &[1], &[2]).with(320, &marked),
            [GREEN, BLUE],
        ),
        (
            "palette of small numbers",
            Page::new(3, 8, &[1], &[2]).with(320, &narrow),
            [GREEN, BLUE],
        ),
        (
            "palette of 4 bits",
            Page::new(3, 4, &[1], &[2]).with(320, &small),
            [BLUE, RED],
        ),
        (
            "palette of 1 bit",
            Page::new(3, 1, &[0], &[1]).with(320, &two),
            [GREEN, RED],
        ),
        (
            "CMYK",
            Page::new(5, 8, &[0, 255, 255, 0], &[0, 0, 0, 255]),
            [[255, 0, 0], BLACK],
        ),
        (
            "CMYK of 16 bits",
            Page::new(5, 16, &[0, 0xFFFF, 0xFFFF, 0], &[0, 0, 0, 0xFFFF]),
            [[255, 0, 0], BLACK],
        ),
    ];
    let desk = Desk::new();
    for (name, page, wanted) in forms {
        for form in each_form_of_a_file() {
            let first = Page::rgb(RED, WHITE);
            let last = Page::rgb(BLUE, WHITE);
            let file = form.write(&[first, page.clone(), last]);
            std::fs::write(desk.at("scan.tif"), file).unwrap();

            import(&desk, &["scan.tif"], ImportPage::default())
                .await
                .unwrap();

            let wanted = [[RED, WHITE], wanted, [BLUE, WHITE]];
            assert_pages(name, &desk.at("made.pdf"), &wanted);
        }
    }
    let step = NodeKind::ConvertImport {
        extra_inputs: vec![],
        page: ImportPage::default(),
    };
    let made = desk.step(step, &desk.text("scan.tif")).await;
    let wanted = [[RED, WHITE], [[255, 0, 0], BLACK], [BLUE, WHITE]];
    assert_pages("the step", &made[0], &wanted);
}

fn each_form_of_a_file() -> [Tiff; 4] {
    [(false, false), (true, false), (false, true), (true, true)].map(|(is_big_endian, is_big)| {
        Tiff {
            is_big_endian,
            is_big,
            goes_back_to: None,
        }
    })
}

/// Input: pages of different size, each with a turn of its own (6: to the
/// right, 3: upside down, 8: to the left). Expected: each page stands upright
/// and is as large as its picture.
#[tokio::test]
async fn each_page_of_a_tiff_stands_upright_in_its_own_size() {
    let desk = Desk::new();
    let turned = |turn: u16| Page::rgb(RED, BLUE).with(274, &[turn]);
    let pages = [
        Page::rgb(RED, BLUE),
        turned(6),
        turned(3).sized(64, 20),
        turned(8).sized(40, 10),
    ];
    std::fs::write(desk.at("scan.tiff"), Tiff::default().write(&pages)).unwrap();

    import(&desk, &["scan.tiff"], ImportPage::default())
        .await
        .unwrap();

    let doc = load_guarded(desk.at("made.pdf")).unwrap();
    let sizes: Vec<[f32; 4]> = (1..=4)
        .map(|page| page_box(&doc, page, "MediaBox").unwrap())
        .collect();
    let wide = [[32.0, 16.0], [16.0, 32.0], [64.0, 20.0], [10.0, 40.0]];
    assert_eq!(sizes, wide.map(|[width, height]| [0.0, 0.0, width, height]));
    let made = made(&desk.at("made.pdf"));
    let ends = |picture: &RgbImage| {
        let (width, height) = picture.dimensions();
        match width > height {
            true => halves(picture),
            false => [height / 4, height * 3 / 4].map(|y| picture.get_pixel(width / 2, y).0),
        }
    };
    // From the left or from the top. The left end was red.
    let wanted = [[RED, BLUE], [RED, BLUE], [BLUE, RED], [BLUE, RED]];
    for (page, wanted) in made.iter().zip(wanted) {
        assert!(
            is_near(ends(page), wanted),
            "{:?} for {wanted:?}",
            ends(page)
        );
    }
}

/// Input: a small copy (bit 0) and a mask (bit 2) between two pages, a page
/// that says "one page of many" (bit 1), and a file with nothing but a small
/// copy. Expected: the copy and the mask are no pages, and a file is never empty.
#[tokio::test]
async fn a_preview_in_a_tiff_is_no_page() {
    let desk = Desk::new();
    let pages = [
        Page::rgb(RED, WHITE).subfile(0),
        Page::rgb(GREEN, WHITE).sized(16, 8).subfile(1),
        Page::new(1, 1, &[0], &[1]).subfile(4),
        Page::rgb(BLUE, WHITE).subfile(2),
    ];
    std::fs::write(desk.at("scan.tif"), Tiff::default().write(&pages)).unwrap();
    import(&desk, &["scan.tif"], ImportPage::default())
        .await
        .unwrap();
    assert_pages(
        "two pages",
        &desk.at("made.pdf"),
        &[[RED, WHITE], [BLUE, WHITE]],
    );

    std::fs::write(desk.at("scan.tif"), Tiff::default().write(&pages[1..2])).unwrap();
    import(&desk, &["scan.tif"], ImportPage::default())
        .await
        .unwrap();
    assert_pages("only a copy", &desk.at("made.pdf"), &[[GREEN, WHITE]]);
}

/// Input: the last page leads back to the first, to itself, or to the second.
/// Expected: each page one time, and an end.
#[tokio::test]
async fn a_tiff_that_goes_round_has_each_page_once() {
    let desk = Desk::new();
    let pages = [RED, GREEN, BLUE].map(|colour| Page::rgb(colour, WHITE));
    for back in 0..3 {
        let form = Tiff {
            goes_back_to: Some(back),
            ..Tiff::default()
        };
        std::fs::write(desk.at("scan.tif"), form.write(&pages)).unwrap();
        import(&desk, &["scan.tif"], ImportPage::default())
            .await
            .unwrap();
        let wanted = [RED, GREEN, BLUE].map(|colour| [colour, WHITE]);
        assert_pages("round", &desk.at("made.pdf"), &wanted);
    }
}

/// Input: a TIFF and a picture between other files, and the TIFF two times.
/// Expected: the order of the list, and the page settings on each page.
#[tokio::test]
async fn the_pages_of_a_tiff_keep_their_place_between_other_files() {
    let desk = Desk::new();
    let pages = [Page::rgb(RED, WHITE), Page::rgb(GREEN, WHITE)];
    std::fs::write(desk.at("scan.tif"), Tiff::default().write(&pages)).unwrap();
    RgbImage::from_pixel(32, 16, Rgb(BLUE))
        .save(desk.at("one.png"))
        .unwrap();
    let a4 = ImportPage {
        size: PageSize::A4,
        ..ImportPage::default()
    };

    import(&desk, &["scan.tif", "one.png", "scan.tif"], a4)
        .await
        .unwrap();

    let scan = [[RED, WHITE], [GREEN, WHITE]];
    let wanted = [scan[0], scan[1], [BLUE, BLUE], scan[0], scan[1]];
    assert_pages("the list", &desk.at("made.pdf"), &wanted);
    let doc = load_guarded(desk.at("made.pdf")).unwrap();
    for page in 1..=5 {
        let [_, _, width, height] = page_box(&doc, page, "MediaBox").unwrap();
        assert!(
            (width - 841.89).abs() < 0.1 && (height - 595.28).abs() < 0.1,
            "page {page}"
        );
    }
}

/// Input: the dots of page 2 are not in the file, or its directory is not.
/// Expected: the message names the file and the page, and there is no result.
#[tokio::test]
async fn a_damaged_page_of_a_tiff_is_named() {
    let desk = Desk::new();
    let pages = [Page::rgb(RED, WHITE), Page::rgb(GREEN, WHITE)];
    let whole = Tiff::default().write(&pages);
    // The second page is the last thing in the file. Its dots begin it.
    let second = whole.len() / 2 + 4;
    let mut no_directory = whole.clone();
    no_directory.truncate(whole.len() - 60);
    let mut wrong_dots = whole.clone();
    // The first entry of page 2 that says where the dots are (tag 273).
    let entry = [0x11, 0x01, 0x04, 0, 1, 0, 0, 0];
    let at = second
        + whole[second..]
            .windows(8)
            .position(|part| part == entry)
            .unwrap();
    wrong_dots[at + 8..at + 12].copy_from_slice(&0x7FFF_0000_u32.to_le_bytes());
    for (name, bytes) in [("directory", no_directory), ("dots", wrong_dots)] {
        std::fs::write(desk.at("scan.tif"), bytes).unwrap();

        let error = import(&desk, &["scan.tif"], ImportPage::default())
            .await
            .unwrap_err();

        assert_eq!(error.key(), "picture_page_unreadable", "{name}: {error:?}");
        let data = serde_json::to_value(&error).unwrap()["data"].clone();
        assert_eq!(
            (&data["file"], &data["page"]),
            (&"scan.tif".into(), &2.into()),
            "{name}"
        );
        assert!(!desk.at("made.pdf").exists(), "{name}");
        assert_eq!(desk.work_files(), 0, "{name}");
    }
}

/// A page as a JPEG (`Compression` 7), with its colours as JPEG keeps them.
fn jpeg_page(left: u8, right: u8) -> Page {
    let picture = GrayImage::from_fn(32, 16, |x, _| Luma([if x < 16 { left } else { right }]));
    let mut packed = std::io::Cursor::new(Vec::new());
    picture
        .write_to(&mut packed, image::ImageFormat::Jpeg)
        .unwrap();
    Page {
        packed: (7, Some(packed.into_inner())),
        ..Page::new(1, 8, &[left.into()], &[right.into()])
    }
}

/// Input: page 2 has the bits of each byte in the other order (`FillOrder` 2),
/// in each form of its dots, not packed and as PackBits. Expected: the message
/// names the file and the page. The app would show wrong colours.
#[tokio::test]
async fn a_page_with_turned_bits_is_named() {
    let runs = |page: Page| {
        let dots = page.dots(true);
        let packed = dots.chunks(128).flat_map(|part| {
            let count = part.len() as u8 - 1;
            std::iter::once(count).chain(part.iter().copied())
        });
        let packed = (32_773, Some(packed.collect()));
        Page { packed, ..page }
    };
    let palette = table(8, &[RED, GREEN, BLUE]);
    let rows = [
        ("colours", Page::rgb(RED, GREEN)),
        ("PackBits", runs(Page::rgb(RED, GREEN))),
        ("black and white", Page::new(0, 1, &[0], &[1])),
        ("shades of 4 bits", Page::new(1, 4, &[5], &[15])),
        ("palette", Page::new(3, 8, &[1], &[2]).with(320, &palette)),
    ];
    let desk = Desk::new();
    for (name, page) in rows {
        for form in each_form_of_a_file() {
            let first = Page::rgb(RED, WHITE);
            // The usual order is written down too. Such a page is right.
            let usual = form.write(&[first.clone(), page.clone().with(266, &[1])]);
            std::fs::write(desk.at("scan.tif"), usual).unwrap();
            import(&desk, &["scan.tif"], ImportPage::default())
                .await
                .unwrap();
            std::fs::remove_file(desk.at("made.pdf")).unwrap();

            let turned = form.write(&[first, page.clone().with(266, &[2])]);
            std::fs::write(desk.at("scan.tif"), turned).unwrap();
            let answer = import(&desk, &["scan.tif"], ImportPage::default()).await;

            assert!(answer.is_err(), "{name}");
            let error = answer.unwrap_err();
            assert_eq!(error.key(), "picture_page_unreadable", "{name}: {error:?}");
            let data = serde_json::to_value(&error).unwrap()["data"].clone();
            let place = (&data["file"], &data["page"]);
            assert_eq!(place, (&"scan.tif".into(), &2.into()), "{name}");
            assert!(!desk.at("made.pdf").exists(), "{name}");
        }
    }
}

/// The false alarm. A JPEG has one order of its bits, and libtiff does not look
/// at `FillOrder` there.
#[tokio::test]
async fn a_jpeg_page_has_no_turned_bits() {
    let desk = Desk::new();
    for order in [1, 2] {
        let page = jpeg_page(0, 255).with(266, &[order]);
        std::fs::write(desk.at("scan.tif"), Tiff::default().write(&[page])).unwrap();

        import(&desk, &["scan.tif"], ImportPage::default())
            .await
            .unwrap();

        assert_pages("JPEG", &desk.at("made.pdf"), &[[BLACK, WHITE]]);
    }
}

/// The app counts files, and it looks for a cancel after each page too.
#[tokio::test]
async fn a_tiff_counts_as_one_file() {
    let desk = Desk::new();
    let pages = [RED, GREEN, BLUE].map(|colour| Page::rgb(colour, WHITE));
    std::fs::write(desk.at("scan.tif"), Tiff::default().write(&pages)).unwrap();
    let files = [desk.at("scan.tif"), desk.at("scan.tif")];
    let steps = RefCell::new(Vec::new());
    let note = |done| {
        steps.borrow_mut().push(done);
        Ok(())
    };

    images_to_pdf(&files, &desk.at("made.pdf"), &ImportPage::default(), note).unwrap();
    assert_eq!(steps.take(), [0, 0, 0, 1, 1, 1, 1, 2]);

    let stop = |_| anyhow::bail!("cancelled");
    let answer = images_to_pdf(&files, &desk.at("none.pdf"), &ImportPage::default(), stop);
    assert_eq!(answer.unwrap_err().to_string(), "cancelled");
    assert!(!desk.at("none.pdf").exists());
}

/// Two hundred pages, one after the other.
#[tokio::test]
async fn a_tiff_of_two_hundred_pages_has_two_hundred_pages() {
    let desk = Desk::new();
    let shade = |page: u32| [(page % 200) as u8, 100, 50];
    let pages: Vec<Page> = (0..200).map(|page| Page::rgb(shade(page), WHITE)).collect();
    std::fs::write(desk.at("scan.tif"), Tiff::default().write(&pages)).unwrap();

    import(&desk, &["scan.tif"], ImportPage::default())
        .await
        .unwrap();

    let wanted: Vec<_> = (0..200).map(|page| [shade(page), WHITE]).collect();
    assert_pages("200 pages", &desk.at("made.pdf"), &wanted);
}

real_test! {
    /// Input: a PDF of three pages, exported to TIFF by this app (compressed)
    /// and imported again. Expected: three pages in the same order.
    async fn the_tiff_of_our_own_export_comes_back_whole() {
        let desk = Desk::new();
        let colours = ["1 0 0", "0 0.8 0", "0 0 1"];
        let contents = colours.map(|colour| format!("{colour} rg 0 0 100 100 re f"));
        let of = contents.each_ref().map(|content| (200, 100, content.as_str()));
        let input = desk.save("three.pdf", &mut super::option_proof_tests::pages(&of));
        let args: ExportArgs = serde_json::from_value(serde_json::json!({
            "input": input, "out_dir": desk.text("out"), "job_id": "export",
            "options": super::locked_file_tests::export_options("tiff"),
        }))
        .unwrap();
        let tiff = convert_pdf_export(&desk.state, args).await.unwrap().output_paths;
        assert_eq!(tiff.len(), 1, "one file for all pages");
        std::fs::copy(&tiff[0], desk.at("own.tiff")).unwrap();

        import(&desk, &["own.tiff"], ImportPage::default()).await.unwrap();

        let wanted = [[255, 0, 0], [0, 204, 0], [0, 0, 255]].map(|colour| [colour, WHITE]);
        assert_pages("our own", &desk.at("made.pdf"), &wanted);
        assert_eq!(page_ids(&load_guarded(desk.at("made.pdf")).unwrap()).len(), 3);
    }
}
