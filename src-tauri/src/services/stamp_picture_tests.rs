//! Oracle: plan 177 A5, controller calls 9 and 20, and the brief of part S
//! ("An image file is untrusted input", "White background" and the list of
//! damaged input). Every picture is made here; no file of a person is used.
use super::*;
use image::codecs::jpeg::JpegEncoder;
use std::path::PathBuf;

const RED: Rgba<u8> = Rgba([200, 30, 40, 255]);
const PAPER: Rgba<u8> = Rgba([255, 255, 255, 255]);

fn encoded(picture: &RgbaImage, format: ImageFormat) -> Vec<u8> {
    let mut bytes = Cursor::new(Vec::new());
    let picture = DynamicImage::ImageRgba8(picture.clone());
    let picture = match format {
        ImageFormat::Jpeg | ImageFormat::Bmp => DynamicImage::ImageRgb8(picture.into_rgb8()),
        _ => picture,
    };
    picture.write_to(&mut bytes, format).unwrap();
    bytes.into_inner()
}

struct Fixture {
    folder: tempfile::TempDir,
}

impl Fixture {
    fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        Self { folder }
    }

    fn file(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.folder.path().join(name);
        std::fs::write(&path, bytes).unwrap();
        path
    }

    fn png(&self, picture: &RgbaImage) -> PathBuf {
        self.file("picture.png", &encoded(picture, ImageFormat::Png))
    }
}

fn read_png(bytes: &[u8]) -> RgbaImage {
    image::load_from_memory_with_format(bytes, ImageFormat::Png)
        .unwrap()
        .into_rgba8()
}

/// White paper with a red block in the middle.
fn stamp_on_paper() -> RgbaImage {
    RgbaImage::from_fn(40, 30, |x, y| {
        let is_ink = (10..30).contains(&x) && (10..20).contains(&y);
        if is_ink {
            RED
        } else {
            PAPER
        }
    })
}

/// Something like a photo: every channel changes from pixel to pixel.
fn photo() -> RgbaImage {
    RgbaImage::from_fn(120, 90, |x, y| {
        let channel = |step: u32| ((x * step + y * (step + 4)) % 256) as u8;
        Rgba([channel(3), channel(7), channel(11), 255])
    })
}

fn problem<T: std::fmt::Debug>(result: AppResult<T>) -> &'static str {
    result.expect_err("the file is refused").key()
}

fn darkest(pixel: &Rgba<u8>) -> u8 {
    *pixel.0[..3].iter().min().unwrap()
}

#[test]
fn remove_white_keeps_non_white_pixels() {
    let mut picture = stamp_on_paper();
    without_white(&mut picture, 30);
    for (x, y, pixel) in picture.enumerate_pixels() {
        let expected = match *stamp_on_paper().get_pixel(x, y) {
            PAPER => 0,
            _ => 255,
        };
        assert_eq!(pixel.0[3], expected, "alpha at {x},{y}");
        if expected == 255 {
            assert_eq!(*pixel, RED);
        }
    }
}

/// The band above the tolerance is the soft edge (see the next test), so
/// "above" starts where the band ends.
#[test]
fn remove_white_on_photo_changes_no_pixel_above_tolerance() {
    for tolerance in [5, 30, 80] {
        let mut picture = photo();
        without_white(&mut picture, tolerance);
        let mut kept = 0;
        for (before, after) in photo().pixels().zip(picture.pixels()) {
            if 255 - u16::from(darkest(before)) >= 2 * u16::from(tolerance) {
                assert_eq!(before, after, "tolerance {tolerance}");
                kept += 1;
            }
        }
        assert!(kept > 5000, "the photo has {kept} pixels to keep");
    }
}

#[test]
fn near_white_ends_exactly_at_the_tolerance() {
    let alpha_of = |darkest: u8| {
        let mut picture = RgbaImage::from_pixel(1, 1, Rgba([255, darkest, 255, 255]));
        without_white(&mut picture, 30);
        picture.get_pixel(0, 0).0[3]
    };
    assert_eq!(alpha_of(225), 0, "255 - 30 is near white");
    assert_eq!(alpha_of(224), 9, "one step of 30 in the soft edge");
    assert_eq!(alpha_of(210), 128, "the middle of the soft edge");
    assert_eq!(alpha_of(195), 255, "the soft edge ends");
}

/// A half-covered edge pixel of a dark blue pen is light blue on white
/// paper. On another colour the white must not shine out of it.
#[test]
fn the_soft_edge_has_no_white_in_its_colour() {
    let edge = Rgba([213, 213, 225, 255]);
    let mut picture = RgbaImage::from_pixel(1, 1, edge);
    without_white(&mut picture, 30);
    let Rgba([red, green, blue, alpha]) = *picture.get_pixel(0, 0);
    assert_eq!(alpha, 102);
    assert_eq!([red, green, blue], [150, 150, 180]);
    // Back on white paper it looks as it did.
    for (channel, before) in [red, green, blue].into_iter().zip(edge.0) {
        let share = f32::from(alpha) / 255.0;
        let on_paper = f32::from(channel) * share + 255.0 * (1.0 - share);
        assert!((on_paper - f32::from(before)).abs() <= 1.0, "{on_paper}");
    }
}

/// The encoder of the crate writes no EXIF, so the test puts the part with
/// the turn after the first two bytes of the file.
fn jpeg_with_turn(picture: &RgbaImage, turn: u8) -> Vec<u8> {
    let mut jpeg = Vec::new();
    let rgb = DynamicImage::ImageRgba8(picture.clone()).into_rgb8();
    JpegEncoder::new_with_quality(&mut jpeg, 95)
        .encode_image(&rgb)
        .unwrap();
    let mut exif = b"Exif\0\0MM\0\x2a\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0".to_vec();
    exif.extend([turn, 0, 0, 0, 0, 0, 0]);
    let length = u16::try_from(exif.len() + 2).unwrap().to_be_bytes();
    let mut turned = jpeg[..2].to_vec();
    turned.extend([0xFF, 0xE1]);
    turned.extend(length);
    turned.extend(exif);
    turned.extend(&jpeg[2..]);
    turned
}

/// The upright picture is 48 x 32 with a red corner at the top left. The
/// camera stores it turned and names the turn.
#[test]
fn a_turned_jpeg_is_upright() {
    let upright = RgbaImage::from_fn(48, 32, |x, y| if x < 16 && y < 16 { RED } else { PAPER });
    let stored_by_the_camera = [
        (1, upright.clone()),
        (3, image::imageops::rotate180(&upright)),
        (6, image::imageops::rotate270(&upright)),
        (8, image::imageops::rotate90(&upright)),
    ];
    let files = Fixture::new();
    for (turn, pixels) in stored_by_the_camera {
        let path = files.file("photo.jpg", &jpeg_with_turn(&pixels, turn));
        let picture = read_png(&stored_picture(&path, None).unwrap());
        assert_eq!(picture.dimensions(), (48, 32), "turn {turn}");
        let is_red = |x, y| {
            let Rgba([red, green, _, _]) = *picture.get_pixel(x, y);
            red > 150 && green < 90
        };
        let corners = [is_red(4, 4), is_red(44, 4), is_red(4, 28), is_red(44, 28)];
        assert_eq!(corners, [true, false, false, false], "turn {turn}");
    }
}

#[test]
fn the_content_tells_the_type_and_not_the_name() {
    let files = Fixture::new();
    for format in [
        ImageFormat::Png,
        ImageFormat::Jpeg,
        ImageFormat::Bmp,
        ImageFormat::WebP,
    ] {
        let path = files.file("wrong name.jpg", &encoded(&stamp_on_paper(), format));
        let picture = read_png(&stored_picture(&path, None).unwrap());
        assert_eq!(picture.dimensions(), (40, 30), "{format:?}");
        let Rgba([red, green, _, alpha]) = *picture.get_pixel(20, 15);
        assert!(red > 180 && green < 60 && alpha == 255, "{format:?}");
        assert_eq!(open_picture(&path).unwrap().name, "wrong name");
    }
}

#[test]
fn a_file_that_is_no_picture_is_refused_in_plain_words() {
    let files = Fixture::new();
    let png = encoded(&photo(), ImageFormat::Png);
    let jpeg = encoded(&photo(), ImageFormat::Jpeg);
    let tiff = encoded(&photo(), ImageFormat::Tiff);
    let refused: [(&str, &[u8], &str); 6] = [
        ("0 bytes", b"", "picture_format"),
        ("a text", b"This is no picture at all.", "picture_format"),
        ("a TIFF", &tiff, "picture_format"),
        ("only the first bytes", &png[..12], "picture_damaged"),
        ("half a PNG", &png[..png.len() / 2], "picture_damaged"),
        ("the head of a JPEG", &jpeg[..200], "picture_damaged"),
    ];
    for (name, bytes, key) in refused {
        let path = files.file("picture.png", bytes);
        assert_eq!(problem(open_picture(&path)), key, "{name}: open");
        assert_eq!(
            problem(stored_picture(&path, Some(30))),
            key,
            "{name}: store"
        );
    }
}

/// A BMP with one pixel that claims another size.
fn bmp_that_claims(width: i32, height: i32) -> Vec<u8> {
    let mut bmp = encoded(&RgbaImage::from_pixel(1, 1, RED), ImageFormat::Bmp);
    bmp[18..22].copy_from_slice(&width.to_le_bytes());
    bmp[22..26].copy_from_slice(&height.to_le_bytes());
    bmp
}

/// A PNG head with a right checksum that claims another size.
fn png_that_claims(width: u32, height: u32) -> Vec<u8> {
    let mut png = encoded(&RgbaImage::from_pixel(1, 1, RED), ImageFormat::Png);
    png[16..20].copy_from_slice(&width.to_be_bytes());
    png[20..24].copy_from_slice(&height.to_be_bytes());
    let mut crc = u32::MAX;
    for byte in &png[12..29] {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xEDB8_8320 * (crc & 1));
        }
    }
    png[29..33].copy_from_slice(&(!crc).to_be_bytes());
    png
}

#[test]
fn a_small_file_that_claims_a_huge_picture_is_refused_before_the_decode() {
    let files = Fixture::new();
    for (name, bytes) in [
        ("BMP", bmp_that_claims(60_000, 60_000)),
        ("PNG", png_that_claims(60_000, 60_000)),
        ("one row over the limit", png_that_claims(10_000, 10_001)),
    ] {
        assert!(bytes.len() < 1000);
        let path = files.file("claim.bin", &bytes);
        assert_eq!(problem(open_picture(&path)), "picture_too_large", "{name}");
    }
    // False alarm: the size alone is fine here, and the pixels are missing.
    let path = files.file("claim.bin", &png_that_claims(3000, 2000));
    assert_eq!(problem(open_picture(&path)), "picture_damaged");
}

#[test]
fn a_file_over_40_mb_is_refused_before_the_read() {
    let files = Fixture::new();
    let path = files.file("large.png", b"");
    let file = std::fs::OpenOptions::new().write(true).open(&path).unwrap();
    file.set_len(MAX_FILE_BYTES + 1).unwrap();
    assert_eq!(problem(open_picture(&path)), "picture_too_large");
    file.set_len(MAX_FILE_BYTES).unwrap();
    assert_eq!(problem(open_picture(&path)), "picture_format");
}

#[test]
fn a_picture_one_pixel_high_stays_one_pixel_high() {
    let files = Fixture::new();
    let line = RgbaImage::from_fn(4000, 1, |x, _| if x < 2000 { RED } else { PAPER });
    let path = files.png(&line);
    let picture = read_png(&stored_picture(&path, Some(30)).unwrap());
    assert_eq!(picture.dimensions(), (STORED_SIDE, 1));
    assert_eq!(
        open_picture(&path).unwrap().background,
        PictureBackground::Other
    );
}

#[test]
fn a_white_picture_is_not_stored_when_the_white_goes() {
    let files = Fixture::new();
    let path = files.png(&RgbaImage::from_pixel(50, 50, PAPER));
    let opened = open_picture(&path).unwrap();
    assert_eq!(opened.background, PictureBackground::White);
    assert!(without_white_preview(&opened.preview, 5).unwrap().empty);
    assert_eq!(problem(stored_picture(&path, Some(5))), "picture_empty");
    // With the choice off the user gets the white picture.
    assert!(stored_picture(&path, None).is_ok());
}

#[test]
fn the_choice_is_offered_for_a_white_border_only() {
    let files = Fixture::new();
    let background = |picture: &RgbaImage| open_picture(&files.png(picture)).unwrap().background;

    assert_eq!(background(&stamp_on_paper()), PictureBackground::White);
    // Grey paper of a phone photo is near white at the highest tolerance.
    let grey = RgbaImage::from_pixel(30, 30, Rgba([180, 178, 175, 255]));
    assert_eq!(background(&grey), PictureBackground::White);
    // A dark border around white paper.
    let framed = RgbaImage::from_fn(60, 60, |x, y| {
        let is_paper = (5..55).contains(&x) && (5..55).contains(&y);
        if is_paper {
            PAPER
        } else {
            Rgba([40, 35, 30, 255])
        }
    });
    assert_eq!(background(&framed), PictureBackground::Other);
    assert_eq!(background(&photo()), PictureBackground::Other);
    let clear = RgbaImage::from_fn(30, 30, |x, y| {
        let is_ink = (10..20).contains(&x) && (10..20).contains(&y);
        if is_ink {
            RED
        } else {
            Rgba([255, 255, 255, 0])
        }
    });
    assert_eq!(background(&clear), PictureBackground::Transparent);
}

/// The border of 100 x 1 has 100 pixels, so 60 of them are the limit.
#[test]
fn sixty_percent_of_the_border_is_enough() {
    let files = Fixture::new();
    let background = |white: u32| {
        let line = RgbaImage::from_fn(100, 1, |x, _| if x < white { PAPER } else { RED });
        open_picture(&files.png(&line)).unwrap().background
    };
    assert_eq!(background(60), PictureBackground::White);
    assert_eq!(background(59), PictureBackground::Other);
}

#[test]
fn a_transparent_picture_keeps_its_alpha() {
    let files = Fixture::new();
    let drawn = RgbaImage::from_fn(64, 64, |x, y| Rgba([10, 20, 200, (x * 2 + y) as u8]));
    let path = files.png(&drawn);
    assert_eq!(read_png(&stored_picture(&path, None).unwrap()), drawn);
}

#[test]
fn a_large_picture_is_made_smaller_and_no_dark_edge_appears() {
    let files = Fixture::new();
    // Transparent black beside red: a plain resize would mix black in.
    let drawn = RgbaImage::from_fn(3200, 200, |x, _| if x < 1601 { RED } else { Rgba([0; 4]) });
    let picture = read_png(&stored_picture(&files.png(&drawn), None).unwrap());
    assert_eq!(picture.dimensions(), (1600, 100));
    let edge = picture.get_pixel(800, 50);
    assert!((1..255).contains(&edge.0[3]), "the edge is soft: {edge:?}");
    for (channel, red) in edge.0.iter().zip(RED.0).take(3) {
        assert!(channel.abs_diff(red) <= 2, "{edge:?}");
    }
    let small = files.png(&stamp_on_paper());
    let kept = read_png(&stored_picture(&small, None).unwrap());
    assert_eq!(kept, stamp_on_paper(), "a small picture is never changed");
}

#[test]
fn a_drawn_picture_must_be_a_png_that_shows_something() {
    let png = |picture: &RgbaImage| encoded(picture, ImageFormat::Png);
    let clear = RgbaImage::from_pixel(9, 9, Rgba([0; 4]));
    assert_eq!(
        check_drawn_png(&png(&stamp_on_paper()), 40).unwrap(),
        (40, 30)
    );
    assert_eq!(
        problem(check_drawn_png(&png(&stamp_on_paper()), 39)),
        "picture_too_large"
    );
    assert_eq!(problem(check_drawn_png(&png(&clear), 40)), "picture_empty");
    let jpeg = encoded(&stamp_on_paper(), ImageFormat::Jpeg);
    assert_eq!(problem(check_drawn_png(&jpeg, 40)), "picture_format");
}

/// The stamp from text draws with this font. A letter that it does not have
/// would come from another font, or as an empty box.
#[test]
fn the_font_of_the_text_stamp_has_the_letters_of_the_ten_languages() {
    let letters =
        "AÁÄBCČDĎEÉFGHIÍJKLĹĽMNŇOÓÔPQRŔSŠTŤUÚVWXYÝZŽ aáäbcčdďeéfghiíjklĺľmnňoóôpqrŕsštťuúvwxyýzž \
         ĚŘŮěřů ÀÂÆÇÈÊËÎÏŒÙÛŸàâæçèêëîïœùûÿ ÖÜẞßöü ÌÒìò ĄĆĘŁŃŚŹŻąćęłńśźż ÑñÃÕãõ¿¡ \
         0123456789 .,:;/-–()!?&%+€§№";
    for file in ["FiraSans-Regular.ttf", "FiraSans-Bold.ttf"] {
        let font = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../src/assets/fonts/fira-sans")
            .join(file);
        let bytes = std::fs::read(font).unwrap();
        let face = ttf_parser::Face::parse(&bytes, 0).unwrap();
        let missing: String = letters
            .chars()
            .filter(|letter| face.glyph_index(*letter).is_none())
            .collect();
        assert_eq!(missing, "", "{file}");
    }
}
