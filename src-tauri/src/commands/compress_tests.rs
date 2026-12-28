//! Plan 177 A6, controller call 28: the presets and "Custom" of Compress. The
//! expected JPEG tables come from Annex K of the JPEG standard and the scale
//! of the IJG library: quality 50 is the table itself, 100 is all ones, and 1
//! is all 255.
use super::option_proof_tests::{pages, pictures, real_test, with_picture, Desk};
use crate::commands::compress::{compress_pdf, CompressArgs, CompressResult};
use crate::pipeline::dag::NodeKind;
use crate::services::drawn_file::DrawnFile;
use crate::services::pdf_guard::load_guarded;
use crate::sidecars::ghostscript::{CompressOptions, CompressionPreset};
use lopdf::{dictionary, Document, Object, Stream};
use std::path::Path;

async fn compress(desk: &Desk, input: &str, options: CompressOptions) -> CompressResult {
    let args = CompressArgs {
        input: input.into(),
        output: desk.text("small.pdf"),
        options,
        job_id: "compress".into(),
    };
    compress_pdf(&desk.state, args).await.unwrap()
}

fn custom(quality: u8, dpi: u16) -> CompressOptions {
    CompressOptions {
        quality,
        dpi,
        ..CompressionPreset::Custom.into()
    }
}

/// What a test reads from the first picture of a file.
#[derive(Debug, PartialEq)]
struct Picture {
    width: i64,
    colours: String,
    /// The first four numbers of the first table of its JPEG.
    table: Option<[u8; 4]>,
}

fn picture_in(path: &Path) -> Picture {
    let doc = load_guarded(path).unwrap();
    let drawn = pictures(&doc);
    let picture = drawn.iter().find(|picture| {
        let colours = picture.dict.get(b"ColorSpace");
        colours.is_ok()
    });
    let picture = picture.expect("a picture");
    let colours = picture.dict.get(b"ColorSpace").unwrap();
    let colours = match doc.dereference(colours).unwrap().1 {
        Object::Name(name) => String::from_utf8(name.clone()).unwrap(),
        other => format!("{other:?}"),
    };
    Picture {
        width: picture.dict.get(b"Width").unwrap().as_i64().unwrap(),
        colours,
        table: first_table(&picture.content),
    }
}

/// The start of the first quantization table (marker FF DB, two bytes of
/// length, one byte with the number of the table).
fn first_table(jpeg: &[u8]) -> Option<[u8; 4]> {
    let at = jpeg.windows(2).position(|marker| marker == [0xFF, 0xDB])?;
    jpeg.get(at + 5..at + 9)?.try_into().ok()
}

real_test! {
    /// Input: a picture of 288 pixels on 288 points, so 72 dpi. Expected: the
    /// tables of the standard, half the pixels at 36 dpi, and never more
    /// pixels than there were.
    async fn custom_compress_follows_its_quality_and_resolution() {
        let desk = Desk::new();
        let input = desk.save("in.pdf", &mut with_picture(288));
        let made = desk.at("small.pdf");
        for (quality, dpi, table, width) in [
            (1, 300, [255, 255, 255, 255], 288),
            (50, 300, [16, 11, 12, 14], 288),
            (100, 300, [1, 1, 1, 1], 288),
            (50, 36, [16, 11, 12, 14], 144),
        ] {
            compress(&desk, &input, custom(quality, dpi)).await;
            let expected = Picture { width, colours: "DeviceRGB".into(), table: Some(table) };
            assert_eq!(picture_in(&made), expected, "quality {quality}, {dpi} dpi");
        }

        let step = NodeKind::Compress { options: custom(50, 36) };
        let stepped = desk.step(step, &input).await;
        assert_eq!(picture_in(&stepped[0]), picture_in(&made), "the step of the Pipeline");
    }
}

/// A page with a picture of 150 dpi that has the soft shades and the grain of a
/// photo. Ghostscript makes a JPEG of such a picture by itself.
fn photo() -> Document {
    let mut doc = with_picture(600);
    let wave = |at: usize, length: f32| 127.0 + 80.0 * (at as f32 / length).sin();
    let dot = |at: usize| {
        let (x, y) = (at % 600, at / 600);
        let grain =
            |colour| ((x * x * 7919 + y * y * 104_729 + colour * x * y * 31) % 8191 % 29) as f32;
        [
            (wave(x, 37.0) + grain(1)) as u8,
            (wave(y, 29.0) + grain(2)) as u8,
            (wave(x + y, 53.0) + grain(3)) as u8,
        ]
    };
    let picture = doc.objects.values_mut().find_map(|object| {
        let stream = object.as_stream_mut().ok()?;
        stream.dict.has(b"Width").then_some(stream)
    });
    picture
        .unwrap()
        .set_content((0..600 * 600).flat_map(dot).collect());
    doc
}

real_test! {
    /// Input: one photo and the three presets. Expected: each one is
    /// coarser than the one before, and Recommended writes the table that it
    /// wrote in 1.1.0 (0.76 of the standard one: 12, 8, 9, 11).
    async fn each_preset_has_a_quality_of_its_own() {
        let desk = Desk::new();
        let input = desk.save("in.pdf", &mut photo());
        let mut first = Vec::new();
        for preset in [CompressionPreset::Recommended, CompressionPreset::High, CompressionPreset::Maximum] {
            compress(&desk, &input, preset.into()).await;
            first.push(picture_in(&desk.at("small.pdf")).table.expect("a JPEG"));
        }
        // Quality 60 is 0.8 of the table and quality 40 is 1.25 of it.
        assert_eq!(first, [[12, 8, 9, 11], [13, 9, 10, 11], [20, 14, 15, 18]]);
    }
}

/// The colours of page 1, without the grey ones.
async fn colours_on_page(desk: &Desk, path: &Path) -> usize {
    let folder = desk.state.work_folder("look").unwrap();
    let drawn = DrawnFile::of(path, folder.path()).await.unwrap();
    let png = folder.file("page.png");
    desk.state
        .mupdf
        .render_page_to_png(&drawn, 0, &png, 72, None)
        .await
        .unwrap();
    let picture = image::open(&png).unwrap().to_rgb8();
    folder.finish_with(Ok(())).unwrap();
    assert!(
        picture.pixels().any(|pixel| pixel.0[0] < 200),
        "the page is not empty"
    );
    picture
        .pixels()
        .filter(|pixel| pixel.0[0].abs_diff(pixel.0[1]) > 2 || pixel.0[1].abs_diff(pixel.0[2]) > 2)
        .count()
}

real_test! {
    /// Input: a red box, a blue line and red text, with no picture, and a page
    /// with a colour picture. Expected: no colour is left, and Keep keeps them.
    async fn grey_makes_the_drawings_and_the_text_grey_too() {
        let desk = Desk::new();
        let drawing = "1 0 0 rg 20 20 60 60 re f 0 0 1 RG 4 w 100 20 m 180 90 l S \
                       BT /F 30 Tf 20 120 Td (Hello) Tj ET";
        let mut vector = pages(&[(200, 200, drawing)]);
        let font = vector.add_object(dictionary! {
            "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica",
        });
        let page = vector.get_pages()[&1];
        vector.get_object_mut(page).unwrap().as_dict_mut().unwrap()
            .set("Resources", dictionary! { "Font" => dictionary! { "F" => font } });
        let vector = desk.save("vector.pdf", &mut vector);
        let photo = desk.save("photo.pdf", &mut with_picture(288));
        let made = desk.at("small.pdf");
        for input in [&vector, &photo] {
            compress(&desk, input, custom(80, 150)).await;
            assert!(colours_on_page(&desk, &made).await > 100, "Keep: {input}");
            compress(&desk, input, CompressOptions { grey: true, ..custom(80, 150) }).await;
            assert_eq!(colours_on_page(&desk, &made).await, 0, "Grey: {input}");
        }
        assert_eq!(picture_in(&made).colours, "DeviceGray");
    }
}

/// A page of 288 points with a scan of one bit for each dot, 1200 dots wide.
fn black_and_white_scan() -> Document {
    let mut doc = with_picture(1200);
    let row = |y: usize| {
        (0..150).map(move |x| {
            if (x / 5 + y / 40) % 2 == 0 {
                0xF0
            } else {
                0xFF
            }
        })
    };
    for object in doc.objects.values_mut() {
        if let Ok(stream) = object.as_stream_mut() {
            if stream.dict.has(b"Width") {
                stream.dict.set("ColorSpace", "DeviceGray");
                stream.dict.set("BitsPerComponent", 1);
                stream.set_content((0..1200).flat_map(row).collect());
            }
        }
    }
    doc
}

real_test! {
    /// Expected: letters of a scan stay sharp, so its one bit for each dot stays
    /// and no JPEG is made of it.
    async fn a_black_and_white_scan_stays_black_and_white() {
        let desk = Desk::new();
        let input = desk.save("scan.pdf", &mut black_and_white_scan());

        compress(&desk, &input, custom(20, 72)).await;

        let doc = load_guarded(desk.at("small.pdf")).unwrap();
        let bits: Vec<_> = pictures(&doc).iter().map(|picture| {
            picture.dict.get(b"ImageMask").is_ok()
                || picture.dict.get(b"BitsPerComponent").unwrap().as_i64().unwrap() == 1
        }).collect();
        assert_eq!(bits, [true]);
    }
}

real_test! {
    /// Input: a picture with a mask that hides its left half. Expected: the
    /// left half of the page stays white.
    async fn a_picture_keeps_its_mask() {
        let desk = Desk::new();
        let mut doc = with_picture(288);
        let mask = (0..288 * 288).map(|at| if at % 288 < 144 { 0 } else { 255 }).collect();
        let mask = doc.add_object(Stream::new(dictionary! {
            "Type" => "XObject", "Subtype" => "Image", "Width" => 288, "Height" => 288,
            "ColorSpace" => "DeviceGray", "BitsPerComponent" => 8,
        }, mask));
        for object in doc.objects.values_mut() {
            if let Ok(stream) = object.as_stream_mut() {
                if stream.dict.get(b"ColorSpace").and_then(Object::as_name).is_ok_and(|name| name == b"DeviceRGB") {
                    stream.dict.set("SMask", mask);
                }
            }
        }
        let input = desk.save("mask.pdf", &mut doc);

        compress(&desk, &input, custom(50, 72)).await;

        let folder = desk.state.work_folder("look").unwrap();
        let drawn = DrawnFile::of(&desk.at("small.pdf"), folder.path()).await.unwrap();
        let png = folder.file("page.png");
        desk.state.mupdf.render_page_to_png(&drawn, 0, &png, 72, None).await.unwrap();
        let picture = image::open(&png).unwrap().to_rgb8();
        assert_eq!(picture.get_pixel(60, 144).0, [255; 3], "hidden");
        assert_ne!(picture.get_pixel(230, 144).0, [255; 3], "shown");
    }
}
