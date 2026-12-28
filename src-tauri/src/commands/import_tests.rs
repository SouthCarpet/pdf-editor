//! Plan 177 A6, controller call 28: the page around an imported picture. The
//! sizes come from ISO 216 (A4 is 210 x 297 mm) and from the US sizes in
//! inches (Letter 8.5 x 11, Legal 8.5 x 14); a point is 1/72 inch.
use super::option_proof_tests::{page_box, pictures, Desk};
use crate::commands::convert_import::{convert_to_pdf, ImportArgs};
use crate::error::AppResult;
use crate::pipeline::dag::NodeKind;
use crate::services::image_to_pdf::{ImportPage, Orientation, PageSize};
use crate::services::pdf_guard::load_guarded;
use image::{DynamicImage, ImageFormat, Rgb, RgbImage, Rgba, RgbaImage};
use std::io::Cursor;
use std::path::Path;

/// The width and the height of the page, and of the picture with its place.
#[derive(Debug)]
struct Layout {
    page: [f32; 2],
    /// Width, height, and the distance from the left and from the bottom.
    picture: [f32; 4],
}

impl Layout {
    /// Within half a point: nobody sees less.
    fn is(&self, page: [f32; 2], picture: [f32; 4]) -> bool {
        let near = |a: &f32, b: &f32| (a - b).abs() < 0.5;
        self.page.iter().zip(&page).all(|(a, b)| near(a, b))
            && self.picture.iter().zip(&picture).all(|(a, b)| near(a, b))
    }
}

fn layouts(path: &Path) -> Vec<Layout> {
    let doc = load_guarded(path).unwrap();
    let of = |(number, id): (u32, lopdf::ObjectId)| {
        let [_, _, width, height] = page_box(&doc, number as usize, "MediaBox").unwrap();
        let content = doc.get_and_decode_page_content(id).unwrap();
        let place = content
            .operations
            .iter()
            .find(|part| part.operator == "cm")
            .unwrap();
        let place: Vec<f32> = place
            .operands
            .iter()
            .map(|n| n.as_float().unwrap())
            .collect();
        let picture = [place[0], place[3], place[4], place[5]];
        Layout {
            page: [width, height],
            picture,
        }
    };
    doc.get_pages().into_iter().map(of).collect()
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

fn of(size: PageSize, margin_mm: f32) -> ImportPage {
    ImportPage {
        size,
        margin_mm,
        ..ImportPage::default()
    }
}

fn save(desk: &Desk, name: &str, width: u32, height: u32) {
    RgbImage::from_pixel(width, height, Rgb([200, 30, 30]))
        .save(desk.at(name))
        .unwrap();
}

/// Input: a wide and a high picture in one import. Expected: A4 pages that
/// follow each picture, 10 mm (28.35 points) of margin, and the picture in the
/// middle with its proportions.
#[tokio::test]
async fn import_uses_the_page_size_and_the_margins() {
    let desk = Desk::new();
    save(&desk, "wide.png", 300, 100);
    save(&desk, "high.png", 100, 200);

    import(&desk, &["wide.png", "high.png"], of(PageSize::A4, 10.0))
        .await
        .unwrap();

    let made = layouts(&desk.at("made.pdf"));
    assert!(
        made[0].is([841.89, 595.28], [785.2, 261.73, 28.35, 166.77]),
        "{:?}",
        made[0]
    );
    assert!(
        made[1].is([595.28, 841.89], [392.6, 785.2, 101.34, 28.35]),
        "{:?}",
        made[1]
    );

    let step = NodeKind::ConvertImport {
        extra_inputs: vec![],
        page: of(PageSize::A4, 10.0),
    };
    let stepped = desk.step(step, &desk.text("wide.png")).await;
    assert!(layouts(&stepped[0])[0].is([841.89, 595.28], [785.2, 261.73, 28.35, 166.77]));
    assert_eq!(desk.work_files(), 0);
}

/// Input: a square picture. Expected: the two sides of each paper size.
#[tokio::test]
async fn each_page_size_and_orientation_is_the_one_that_the_user_chose() {
    let desk = Desk::new();
    save(&desk, "in.png", 50, 50);
    let own = ImportPage {
        size: PageSize::Own,
        width_mm: 100.0,
        height_mm: 50.0,
        ..ImportPage::default()
    };
    let turned = |page: ImportPage, orientation| ImportPage {
        orientation,
        ..page
    };
    for (page, sides) in [
        (of(PageSize::Letter, 0.0), [612.0, 792.0]),
        (of(PageSize::Legal, 0.0), [612.0, 1008.0]),
        (
            turned(of(PageSize::Letter, 0.0), Orientation::Landscape),
            [792.0, 612.0],
        ),
        (turned(own, Orientation::Landscape), [283.46, 141.73]),
        (turned(own, Orientation::Portrait), [141.73, 283.46]),
    ] {
        import(&desk, &["in.png"], page).await.unwrap();
        let made = &layouts(&desk.at("made.pdf"))[0];
        assert!(
            (made.page[0] - sides[0]).abs() < 0.5 && (made.page[1] - sides[1]).abs() < 0.5,
            "{page:?}: {made:?}"
        );
    }
}

/// The first values give the page of 1.1.0: a point for each pixel. A margin
/// makes the page larger, not the picture smaller.
#[tokio::test]
async fn the_page_is_as_large_as_the_picture_until_the_user_chooses() {
    let desk = Desk::new();
    save(&desk, "in.png", 300, 100);
    save(&desk, "dot.png", 1, 1);
    save(&desk, "long.png", 20_000, 10);

    import(&desk, &["in.png", "dot.png"], ImportPage::default())
        .await
        .unwrap();
    let made = layouts(&desk.at("made.pdf"));
    assert!(
        made[0].is([300.0, 100.0], [300.0, 100.0, 0.0, 0.0]),
        "{:?}",
        made[0]
    );
    assert!(
        made[1].is([1.0, 1.0], [1.0, 1.0, 0.0, 0.0]),
        "{:?}",
        made[1]
    );
    import(&desk, &["in.png"], of(PageSize::Picture, 25.4))
        .await
        .unwrap();
    let made = &layouts(&desk.at("made.pdf"))[0];
    assert!(
        made.is([444.0, 244.0], [300.0, 100.0, 72.0, 72.0]),
        "{made:?}"
    );
    // The PDF specification: a side has 14,400 points at most.
    import(&desk, &["long.png"], ImportPage::default())
        .await
        .unwrap();
    let made = &layouts(&desk.at("made.pdf"))[0];
    assert!(
        made.is([14_400.0, 7.2], [14_400.0, 7.2, 0.0, 0.0]),
        "{made:?}"
    );
}

/// The first picture of the PDF, as a program that shows it reads it.
fn first_picture(path: &Path) -> RgbImage {
    let doc = load_guarded(path).unwrap();
    image::load_from_memory(&pictures(&doc)[0].content)
        .unwrap()
        .into_rgb8()
}

/// Input: 40 x 20 pixels, red on the left and blue on the right, with the EXIF
/// orientation 6 ("turn it 90 degrees to the right to see it"). Expected:
/// 20 x 40 with red at the top.
#[tokio::test]
async fn a_photo_stands_as_the_phone_shows_it() {
    let desk = Desk::new();
    let halves = RgbImage::from_fn(40, 20, |x, _| {
        if x < 20 {
            Rgb([255, 0, 0])
        } else {
            Rgb([0, 0, 255])
        }
    });
    let mut jpeg = Vec::new();
    DynamicImage::from(halves)
        .write_to(&mut Cursor::new(&mut jpeg), ImageFormat::Jpeg)
        .unwrap();
    // APP1: "Exif", a TIFF header, and one entry: tag 0x0112, SHORT, value 6.
    let exif = b"\xFF\xE1\x00\x22Exif\0\0MM\0\x2A\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0\0\0\0\0";
    jpeg.splice(2..2, exif.iter().copied());
    std::fs::write(desk.at("photo.jpg"), jpeg).unwrap();

    import(&desk, &["photo.jpg"], ImportPage::default())
        .await
        .unwrap();

    let made = &layouts(&desk.at("made.pdf"))[0];
    assert!(made.is([20.0, 40.0], [20.0, 40.0, 0.0, 0.0]), "{made:?}");
    let picture = first_picture(&desk.at("made.pdf"));
    let (top, bottom) = (picture.get_pixel(10, 5).0, picture.get_pixel(10, 35).0);
    assert!(top[0] > 200 && top[2] < 60, "red at the top: {top:?}");
    assert!(
        bottom[2] > 200 && bottom[0] < 60,
        "blue at the bottom: {bottom:?}"
    );
}

/// A dot that lets the paper through is white, not black.
#[tokio::test]
async fn a_transparent_picture_lies_on_white() {
    let desk = Desk::new();
    RgbaImage::from_pixel(20, 20, Rgba([0, 0, 0, 0]))
        .save(desk.at("in.png"))
        .unwrap();

    import(&desk, &["in.png"], ImportPage::default())
        .await
        .unwrap();

    let dot = first_picture(&desk.at("made.pdf")).get_pixel(10, 10).0;
    assert!(dot.iter().all(|part| *part > 250), "{dot:?}");
}

#[tokio::test]
async fn a_page_with_no_space_and_a_damaged_picture_give_a_message_and_no_file() {
    let desk = Desk::new();
    save(&desk, "good.png", 50, 50);
    std::fs::write(desk.at("bad.png"), b"\x89PNG\r\n\x1a\nnothing").unwrap();
    std::fs::write(desk.at("letter.docx"), b"PK").unwrap();
    let small = ImportPage {
        size: PageSize::Own,
        width_mm: 5.0,
        ..ImportPage::default()
    };
    for (inputs, page, key) in [
        (&["good.png"][..], of(PageSize::A4, 105.0), "import_margins"),
        (&["good.png"], of(PageSize::A4, -1.0), "import_margins"),
        (&["good.png"], small, "import_page_size"),
        (
            &["good.png", "bad.png"],
            ImportPage::default(),
            "file_unreadable",
        ),
        (
            &["good.png", "letter.docx"],
            ImportPage::default(),
            "import_one_document",
        ),
    ] {
        let error = import(&desk, inputs, page).await.unwrap_err();
        assert_eq!(error.key(), key, "{inputs:?} {page:?}");
        assert!(!desk.at("made.pdf").exists());
    }

    let step = NodeKind::ConvertImport {
        extra_inputs: vec![],
        page: of(PageSize::A4, 105.0),
    };
    let report = desk.run_step(step, &[desk.text("good.png")]).await;
    assert_eq!(report.errors[0].error.key, "import_margins");
    assert_eq!(report.files_written, 0);
}
