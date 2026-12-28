//! Plan 177 A6, controller call 28: the options of an export. The width of a
//! page is its name (101 points for page 1), and at 72 dpi a picture is as wide
//! as its page.
use super::option_proof_tests::{pages, pdf_a_part, real_test, widths, Desk};
use crate::commands::convert_export::{
    convert_pdf_export, ExportArgs, ExportFormat, ExportOptions,
};
use crate::error::AppResult;
use crate::pipeline::dag::NodeKind;
use crate::services::pages::PageChoice;
use image::{DynamicImage, GenericImageView};
use lopdf::{dictionary, Document, Object};
use std::path::{Path, PathBuf};

const WORDS: [&str; 5] = ["Alpha", "Bravo", "Charlie", "Delta", "Echo"];

/// Five pages, 101 to 105 points wide, each with a word of its own.
fn five_words() -> Document {
    let content = WORDS.map(|word| format!("1 0 0 rg BT /F 20 Tf 10 100 Td ({word}) Tj ET"));
    let sized: Vec<_> = (101..)
        .zip(&content)
        .map(|(w, text)| (w, 200, text.as_str()))
        .collect();
    let mut doc = pages(&sized);
    let font = doc.add_object(dictionary! {
        "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica",
    });
    for page in doc.get_pages().into_values() {
        let page = doc
            .get_object_mut(page)
            .and_then(Object::as_dict_mut)
            .unwrap();
        page.set(
            "Resources",
            dictionary! { "Font" => dictionary! { "F" => font } },
        );
    }
    doc
}

fn of(format: ExportFormat, pages: &[u32]) -> ExportOptions {
    ExportOptions {
        pages: PageChoice::List(pages.to_vec()),
        dpi: 72,
        ..ExportOptions::of(format)
    }
}

async fn export(desk: &Desk, input: &str, options: ExportOptions) -> AppResult<Vec<PathBuf>> {
    let args = ExportArgs {
        input: input.into(),
        options,
        out_dir: desk.text("made"),
        job_id: "export".into(),
    };
    let made = convert_pdf_export(&desk.state, args).await?;
    Ok(made.output_paths.iter().map(PathBuf::from).collect())
}

/// The files of the tool, after a check that the step makes the same ones.
async fn export_twice(desk: &Desk, input: &str, options: ExportOptions) -> Vec<PathBuf> {
    let made = export(desk, input, options.clone()).await.unwrap();
    let step = NodeKind::Convert {
        options,
        out_dir: None,
    };
    let stepped = desk.step(step, input).await;
    assert_eq!(names(&stepped), names(&made), "the step of the Pipeline");
    made
}

fn names(files: &[PathBuf]) -> Vec<String> {
    let name = |file: &PathBuf| file.file_name().unwrap().to_string_lossy().into_owned();
    files.iter().map(name).collect()
}

fn width_of(picture: &Path) -> u32 {
    image::open(picture).unwrap().width()
}

/// The width and the number of colours of each page of a TIFF.
fn tiff_pages(path: &Path) -> Vec<(u32, u8)> {
    let mut tiff = tiff::decoder::Decoder::new(std::fs::File::open(path).unwrap()).unwrap();
    let mut found = Vec::new();
    loop {
        found.push((
            tiff.dimensions().unwrap().0,
            tiff.colortype().unwrap().num_samples() as u8,
        ));
        if !tiff.more_images() {
            return found;
        }
        tiff.next_image().unwrap();
    }
}

fn words_in(text: &str) -> Vec<&str> {
    WORDS
        .into_iter()
        .filter(|word| text.contains(word))
        .collect()
}

real_test! {
    /// Input: the pages 5, 2 and 2 of a file with five pages and with a percent
    /// sign and Slovak letters in its name. Expected: the pages 2 and 5, once,
    /// and pictures with the numbers of the original.
    async fn export_writes_only_the_chosen_pages() {
        let desk = Desk::new();
        let input = desk.save("50 % zľava.pdf", &mut five_words());
        let before = std::fs::read(&input).unwrap();
        let chosen = [5, 2, 2];

        let png = export_twice(&desk, &input, of(ExportFormat::Png, &chosen)).await;
        assert_eq!(names(&png), ["50 % zľava-2.png", "50 % zľava-5.png"]);
        assert_eq!([width_of(&png[0]), width_of(&png[1])], [102, 105]);
        let jpg = export_twice(&desk, &input, of(ExportFormat::Jpg, &chosen)).await;
        assert_eq!(names(&jpg), ["50 % zľava-2.jpg", "50 % zľava-5.jpg"]);
        assert_eq!([width_of(&jpg[0]), width_of(&jpg[1])], [102, 105]);
        let tiff = export_twice(&desk, &input, of(ExportFormat::Tiff, &chosen)).await;
        assert_eq!(names(&tiff), ["50 % zľava.tiff"]);
        assert_eq!(tiff_pages(&tiff[0]), [(102, 3), (105, 3)]);
        for format in [ExportFormat::Txt, ExportFormat::Html] {
            let made = export_twice(&desk, &input, of(format, &chosen)).await;
            let text = std::fs::read_to_string(&made[0]).unwrap();
            assert_eq!(words_in(&text), ["Bravo", "Echo"], "{format:?}");
        }
        let archive = export_twice(&desk, &input, of(ExportFormat::PdfA, &chosen)).await;
        assert_eq!(widths(&archive[0]), [102.0, 105.0]);

        assert_eq!(std::fs::read(&input).unwrap(), before, "the file of the user");
        assert_eq!(desk.work_files(), 0);
    }
}

/// Runs only where LibreOffice is installed. Its own files go back through it
/// to a PDF, so the test reads what a person would see.
#[tokio::test]
#[cfg_attr(
    not(feature = "libreoffice-tests"),
    ignore = "needs an installed LibreOffice; --features libreoffice-tests"
)]
async fn an_office_export_has_the_text_of_the_chosen_pages() {
    let desk = Desk::new();
    let input = desk.save("Zmluva.pdf", &mut five_words());
    for format in [
        ExportFormat::Docx,
        ExportFormat::Odt,
        ExportFormat::Rtf,
        ExportFormat::Epub,
    ] {
        let made = export(&desk, &input, of(format, &[2, 5])).await.unwrap();
        // mutool reads an EPUB; LibreOffice does not.
        let read = match format {
            ExportFormat::Epub => made[0].clone(),
            _ => {
                let office = &desk.state.soffice;
                office
                    .convert_to_pdf(&made[0], &desk.at("read"), None)
                    .await
                    .unwrap()
            }
        };
        let text = desk.state.mupdf.extract_text(&read).await.unwrap();
        assert_eq!(words_in(&text), ["Bravo", "Echo"], "{format:?}");
    }
}

real_test! {
    /// Input: a page that the file does not have, no page, and a list whose
    /// second file has one page. Expected: a message, and no file anywhere.
    async fn a_missing_page_stops_an_export_before_its_work() {
        let desk = Desk::new();
        let input = desk.save("in.pdf", &mut five_words());
        let short = desk.save("short.pdf", &mut pages(&[(50, 50, "")]));
        let formats = [
            ExportFormat::Png, ExportFormat::Jpg, ExportFormat::Tiff, ExportFormat::Txt,
            ExportFormat::Html, ExportFormat::Docx, ExportFormat::Odt, ExportFormat::Rtf,
            ExportFormat::Epub, ExportFormat::PdfA,
        ];
        for format in formats {
            for (pages, key) in [(&[2, 99][..], "page_missing"), (&[0], "page_missing"), (&[], "no_pages")] {
                let error = export(&desk, &input, of(format, pages)).await.unwrap_err();
                assert_eq!(error.key(), key, "{format:?} {pages:?}");
            }
        }

        let step = NodeKind::Convert { options: of(ExportFormat::Png, &[2]), out_dir: Some(desk.text("made")) };
        let report = desk.run_step(step, &[input, short]).await;

        assert_eq!(report.errors[0].error.key, "page_missing");
        assert_eq!(report.files_written, 0);
        assert!(!desk.at("made").exists());
        assert_eq!(desk.work_files(), 0);
    }
}

/// The first four numbers of the first quantization table of a JPEG.
fn first_table(jpeg: &[u8]) -> [u8; 4] {
    let at = jpeg
        .windows(2)
        .position(|marker| marker == [0xFF, 0xDB])
        .unwrap();
    jpeg[at + 5..at + 9].try_into().unwrap()
}

real_test! {
    /// Input: page 1, 101 points wide, with a red word. Expected: two times the
    /// points at 144 dpi, one channel for grey, and the tables of the JPEG
    /// standard: quality 50 is the table itself and 100 is all ones.
    async fn an_exported_picture_follows_its_resolution_colours_and_quality() {
        let desk = Desk::new();
        let input = desk.save("in.pdf", &mut five_words());
        for format in [ExportFormat::Png, ExportFormat::Jpg] {
            for (dpi, width) in [(72, 101), (144, 202)] {
                let colour = ExportOptions { dpi, ..of(format, &[1]) };
                let grey = ExportOptions { grey: true, ..colour.clone() };
                let colour = image::open(&export_twice(&desk, &input, colour).await[0]).unwrap();
                assert!(matches!(colour, DynamicImage::ImageRgb8(_)), "{format:?}");
                assert_eq!(colour.width(), width, "{format:?} at {dpi} dpi");
                let grey = image::open(&export_twice(&desk, &input, grey).await[0]).unwrap();
                assert!(matches!(grey, DynamicImage::ImageLuma8(_)), "{format:?}");
                assert!(grey.pixels().any(|(_, _, dot)| dot.0[0] < 200), "the word is there");
            }
        }
        let grey = ExportOptions { grey: true, ..of(ExportFormat::Tiff, &[1, 2]) };
        assert_eq!(tiff_pages(&export_twice(&desk, &input, grey).await[0]), [(101, 1), (102, 1)]);
        for (jpeg_quality, table) in [(1, [255; 4]), (50, [16, 11, 12, 14]), (100, [1; 4])] {
            let options = ExportOptions { jpeg_quality, ..of(ExportFormat::Jpg, &[1]) };
            let made = std::fs::read(&export_twice(&desk, &input, options).await[0]).unwrap();
            assert_eq!(first_table(&made), table, "quality {jpeg_quality}");
        }
    }
}

real_test! {
    async fn an_export_to_pdf_a_has_the_version_of_the_user() {
        let desk = Desk::new();
        let input = desk.save("in.pdf", &mut five_words());
        for version in [1, 2, 3] {
            let options = ExportOptions { pdfa_version: version, ..ExportOptions::of(ExportFormat::PdfA) };
            let made = export(&desk, &input, options).await.unwrap();
            assert_eq!(pdf_a_part(&made[0]), Some(version));
        }
    }
}
