//! Plan 177 A6, fix round 1, F7: "an ePub goes through mutool to a PDF with A4
//! pages, in the tool and in the step, with no need of LibreOffice. Slovak
//! letters, a picture and the order of the chapters are right. An ePub that is
//! locked or damaged is an error in words."
use super::option_proof_tests::{page_box, page_ids, real_test, Desk};
use crate::commands::convert_import::{convert_to_pdf, ImportArgs};
use crate::error::AppResult;
use crate::pipeline::dag::NodeKind;
use crate::services::image_to_pdf::ImportPage;
use crate::services::pdf_guard::load_guarded;
use image::{ImageFormat, Rgb, RgbImage};
use std::io::Cursor;
use std::path::Path;

/// A ZIP file with the parts as they are (APPNOTE.TXT, 4.3).
fn zip(parts: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let (mut file, mut list) = (Vec::new(), Vec::new());
    for (name, content) in parts {
        let mut sum = flate2::Crc::new();
        sum.update(content);
        let (size, at) = (content.len() as u32, file.len() as u32);
        let mut head = vec![20, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        head.extend(sum.sum().to_le_bytes());
        head.extend(size.to_le_bytes());
        head.extend(size.to_le_bytes());
        head.extend((name.len() as u16).to_le_bytes());
        head.extend([0, 0]);
        file.extend(b"PK\x03\x04");
        file.extend(&head);
        file.extend(name.as_bytes());
        file.extend(content);
        list.extend(b"PK\x01\x02\x14\x00");
        list.extend(&head);
        list.extend([0; 10]);
        list.extend(at.to_le_bytes());
        list.extend(name.as_bytes());
    }
    let (count, at) = ((parts.len() as u16).to_le_bytes(), file.len() as u32);
    let size = list.len() as u32;
    file.append(&mut list);
    file.extend(b"PK\x05\x06\0\0\0\0");
    file.extend(count);
    file.extend(count);
    file.extend(size.to_le_bytes());
    file.extend(at.to_le_bytes());
    file.extend([0, 0]);
    file
}

const LETTERS: &str = "Vypĺňa žltý kôň ďalšie ťažké ódy, šťastný mäkčeň ŕŤĽŽČ";

/// Three chapters. The list of the parts names them in another order than the
/// book, and chapter 2 has a red picture.
fn book() -> Vec<(&'static str, Vec<u8>)> {
    let mut picture = Vec::new();
    RgbImage::from_pixel(120, 80, Rgb([200, 30, 30]))
        .write_to(&mut Cursor::new(&mut picture), ImageFormat::Png)
        .unwrap();
    let chapter = |number: u32, more: &str| {
        format!(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?><html xmlns=\"http://www.w3.org/1999/xhtml\">\
             <head><title>x</title></head><body><h1>Kapitola {number}</h1><p>{LETTERS}</p>{more}</body></html>"
        )
        .into_bytes()
    };
    let item = |id: &str, name: &str, kind: &str| {
        format!("<item id=\"{id}\" href=\"{name}\" media-type=\"{kind}\"/>")
    };
    let page = "application/xhtml+xml";
    let items = [
        item("c3", "c3.xhtml", page),
        item("c1", "c1.xhtml", page),
        item("c2", "c2.xhtml", page),
        item("p", "p.png", "image/png"),
    ];
    let package = format!(
        "<?xml version=\"1.0\"?><package xmlns=\"http://www.idpf.org/2007/opf\" version=\"3.0\" \
         unique-identifier=\"id\"><metadata xmlns:dc=\"http://purl.org/dc/elements/1.1/\">\
         <dc:identifier id=\"id\">x</dc:identifier><dc:title>Kniha</dc:title>\
         <dc:language>sk</dc:language></metadata><manifest>{}</manifest><spine>\
         <itemref idref=\"c1\"/><itemref idref=\"c2\"/><itemref idref=\"c3\"/></spine></package>",
        items.concat()
    );
    let container = "<?xml version=\"1.0\"?><container version=\"1.0\" \
        xmlns=\"urn:oasis:names:tc:opendocument:xmlns:container\"><rootfiles><rootfile \
        full-path=\"OPS/book.opf\" media-type=\"application/oebps-package+xml\"/></rootfiles></container>";
    vec![
        ("mimetype", b"application/epub+zip".to_vec()),
        ("META-INF/container.xml", container.into()),
        ("OPS/book.opf", package.into_bytes()),
        ("OPS/c1.xhtml", chapter(1, "")),
        (
            "OPS/c2.xhtml",
            chapter(2, "<p><img src=\"p.png\" alt=\"\"/></p>"),
        ),
        ("OPS/c3.xhtml", chapter(3, "")),
        ("OPS/p.png", picture),
    ]
}

/// The list of the locked parts, with one part.
fn locks(way: &str, part: &str) -> Vec<u8> {
    format!(
        "<?xml version=\"1.0\"?><encryption xmlns=\"urn:oasis:names:tc:opendocument:xmlns:container\" \
         xmlns:enc=\"http://www.w3.org/2001/04/xmlenc#\"><enc:EncryptedData><enc:EncryptionMethod \
         Algorithm=\"{way}\"/><enc:CipherData><enc:CipherReference URI=\"{part}\"/></enc:CipherData>\
         </enc:EncryptedData></encryption>"
    )
    .into_bytes()
}

async fn import(desk: &Desk, name: &str) -> AppResult<()> {
    let args = ImportArgs {
        inputs: vec![desk.text(name)],
        output: desk.text("made.pdf"),
        page: ImportPage::default(),
        job_id: "import".into(),
    };
    convert_to_pdf(&desk.state, args).await.map(drop)
}

/// The chapters on A4 pages, in their order, with each letter and the picture.
async fn assert_is_the_book(desk: &Desk, path: &Path) {
    let text = desk.state.mupdf.extract_text(path).await.unwrap();
    let places = [1, 2, 3].map(|number| text.find(&format!("Kapitola {number}")));
    assert!(places[0].is_some() && places.is_sorted(), "{text}");
    let lines = text.replace('\n', " ");
    assert_eq!(lines.matches(LETTERS).count(), 3, "{text}");
    let doc = load_guarded(path).unwrap();
    let [_, _, width, height] = page_box(&doc, 1, "MediaBox").unwrap();
    assert!(
        (width - 595.28).abs() < 1.0 && (height - 841.89).abs() < 1.0,
        "{width} x {height}"
    );
    assert_eq!(page_ids(&doc).len(), 3);
    let second = desk.at("second.png");
    let file = crate::services::drawn_file::DrawnFile::as_it_is(path);
    desk.state
        .mupdf
        .render_page_to_png(&file, 1, &second, 36, None)
        .await
        .unwrap();
    let page = image::open(second).unwrap().into_rgb8();
    let is_red = |dot: &&Rgb<u8>| dot.0[0] > 180 && dot.0[1] < 60 && dot.0[2] < 60;
    assert!(
        page.pixels().filter(is_red).count() > 100,
        "no picture on page 2"
    );
}

real_test! {
    /// Input: the book, also with a name that Slovak people give a file.
    /// Expected: a PDF of the three chapters, from the tool and from the step.
    async fn an_epub_becomes_a_pdf_with_its_chapters() {
        let desk = Desk::new();
        std::fs::write(desk.at("Kniha č. 1 100%.EPUB"), zip(&book())).unwrap();

        import(&desk, "Kniha č. 1 100%.EPUB").await.unwrap();
        assert_is_the_book(&desk, &desk.at("made.pdf")).await;

        let step = NodeKind::ConvertImport { extra_inputs: vec![], page: ImportPage::default() };
        let made = desk.step(step, &desk.text("Kniha č. 1 100%.EPUB")).await;
        assert_eq!(made[0].file_name().unwrap(), "Kniha č. 1 100%.pdf");
        assert_is_the_book(&desk, &made[0]).await;
        assert_eq!(desk.work_files(), 0);
    }
}

real_test! {
    /// The false alarm: a book that hides only its fonts opens in every reader.
    async fn an_epub_that_hides_only_a_font_is_not_locked() {
        for way in ["http://www.idpf.org/2008/embedding", "http://ns.adobe.com/pdf/enc#RC"] {
            let desk = Desk::new();
            let mut parts = book();
            parts.push(("META-INF/encryption.xml", locks(way, "OPS/font.otf")));
            std::fs::write(desk.at("book.epub"), zip(&parts)).unwrap();
            import(&desk, "book.epub").await.unwrap();
            assert_is_the_book(&desk, &desk.at("made.pdf")).await;
        }
    }
}

real_test! {
    /// Input: a locked book, and books that lost a part. Expected: an error that
    /// names the file, and no result.
    ///
    /// mutool takes the book with no list for a book of pictures.
    async fn a_locked_or_a_damaged_epub_is_an_error_in_words() {
        let whole = zip(&book());
        let mut locked = book();
        locked.push(("META-INF/encryption.xml", locks("http://www.w3.org/2001/04/xmlenc#aes256-cbc", "OPS/c1.xhtml")));
        let without = |lost: &str| {
            let mut parts = book();
            parts.retain(|(name, _)| *name != lost);
            zip(&parts)
        };
        for (name, bytes, key) in [
            ("locked", zip(&locked), "epub_locked"),
            ("cut", whole[..whole.len() / 2].to_vec(), "file_unreadable"),
            ("no zip", b"not a book".to_vec(), "file_unreadable"),
            ("empty", Vec::new(), "file_unreadable"),
            ("no list", without("META-INF/container.xml"), "file_unreadable"),
            ("no package", without("OPS/book.opf"), "file_unreadable"),
            ("no chapter 2", without("OPS/c2.xhtml"), "file_unreadable"),
        ] {
            let desk = Desk::new();
            std::fs::write(desk.at("book.epub"), bytes).unwrap();

            let answer = import(&desk, "book.epub").await;
            assert!(answer.is_err(), "{name}");
            let error = answer.unwrap_err();
            let step = NodeKind::ConvertImport { extra_inputs: vec![], page: ImportPage::default() };
            let report = desk.run_step(step, &[desk.text("book.epub")]).await;

            assert_eq!(error.key(), key, "{name}: {error:?}");
            let data = serde_json::to_value(&error).unwrap()["data"].clone();
            assert_eq!(data["file"], "book.epub", "{name}");
            assert_eq!(report.errors[0].error.key, key, "{name}, the step");
            assert_eq!(report.files_written, 0, "{name}");
            assert!(!desk.at("made.pdf").exists(), "{name}");
            assert_eq!(desk.work_files(), 0, "{name}");
        }
    }
}
