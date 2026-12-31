//! Plan 177 A6, fix round 1, F7: "an ePub goes through mutool to a PDF with A4
//! pages, in the tool and in the step, with no need of LibreOffice. Slovak
//! letters, a picture and the order of the chapters are right. An ePub that is
//! locked or damaged is an error in words."
use super::option_proof_tests::{page_box, page_ids, real_test, Desk};
use crate::commands::convert_import::{convert_to_pdf, ImportArgs};
use crate::error::AppResult;
use crate::pipeline::dag::NodeKind;
use crate::services::epub::{look_at, Epub};
use crate::services::image_to_pdf::ImportPage;
use crate::services::pdf_guard::load_guarded;
use flate2::{write::DeflateEncoder, Compression};
use image::{ImageFormat, Rgb, RgbImage};
use std::io::{Cursor, Write};
use std::path::Path;

type Part = (&'static str, Vec<u8>);

/// A ZIP file with the parts as they are (APPNOTE.TXT, 4.3).
fn zip(parts: &[Part]) -> Vec<u8> {
    zip_with(parts, 0)
}

/// `zip` with the parts as they are (`way` 0) or packed (8).
fn zip_with(parts: &[Part], way: u8) -> Vec<u8> {
    let (mut file, mut list) = (Vec::new(), Vec::new());
    for (name, content) in parts {
        let mut sum = flate2::Crc::new();
        sum.update(content);
        let (full_size, at) = (content.len() as u32, file.len() as u32);
        let content = &match way {
            0 => content.clone(),
            _ => deflated(content),
        };
        let size = content.len() as u32;
        // The 8 says that a name is in UTF-8.
        let mut head = vec![20, 0, 0, 8, way, 0, 0, 0, 0, 0];
        head.extend(sum.sum().to_le_bytes());
        head.extend(size.to_le_bytes());
        head.extend(full_size.to_le_bytes());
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

fn deflated(content: &[u8]) -> Vec<u8> {
    let mut packer = DeflateEncoder::new(Vec::new(), Compression::default());
    packer.write_all(content).unwrap();
    packer.finish().unwrap()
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

// ---- Damaged chapters ----

/// The place of chapter 2 in `book`.
const SECOND: usize = 4;

/// The text of chapter 2 of `book`.
fn second() -> String {
    String::from_utf8(book().remove(SECOND).1).unwrap()
}

/// The book with another chapter 2.
fn book_with(second: Vec<u8>) -> Vec<Part> {
    let mut parts = book();
    parts[SECOND].1 = second;
    parts
}

/// Books that mutool shows whole, each with "chapter 2 has its heading".
fn whole_books() -> Vec<(&'static str, Vec<u8>, bool)> {
    let page = |body: &str| {
        format!("<html xmlns=\"http://www.w3.org/1999/xhtml\"><head><title>x</title></head><body>{body}</body></html>")
    };
    let head = "<h1>Kapitola 2</h1>";
    let in_code = |code: &str| second().replace("utf-8", code);
    let wide: Vec<u8> = "\u{feff}"
        .encode_utf16()
        .chain(in_code("utf-16").encode_utf16())
        .flat_map(u16::to_le_bytes)
        .collect();
    let old: Vec<u8> = in_code("windows-1250")
        .chars()
        .map(|letter| {
            u8::try_from(letter)
                .ok()
                .filter(u8::is_ascii)
                .unwrap_or(0xE1)
        })
        .collect();
    let long = format!("{head}<p>{}</p>", "slovo ".repeat(500_000));
    let texts = [
        ("an entity", page(&format!("{head}<p>a&nbsp;b</p>")), true),
        ("an open tag", page(&format!("{head}<p>a<br>b<p>c")), true),
        ("no quotes", page(&format!("{head}<p class=a>b</p>")), true),
        ("a bare sign", page(&format!("{head}<p>A & B</p>")), true),
        (
            "a picture only",
            page("<img src=\"p.png\" alt=\"\"/>"),
            false,
        ),
        ("a title only", page(""), false),
        (
            "a comment at the end",
            format!("{}\n<!-- a program -->\n", second()),
            true,
        ),
        ("a byte order mark", format!("\u{feff}{}", second()), true),
        ("three million letters", page(&long), true),
    ];
    let mut books: Vec<_> = texts
        .into_iter()
        .map(|(name, text, has_head)| (name, zip(&book_with(text.into_bytes())), has_head))
        .collect();
    books.push(("UTF-16", zip(&book_with(wide)), true));
    books.push(("windows-1250", zip(&book_with(old)), true));
    books.push(("packed parts", zip_with(&book(), 8), true));
    let renamed = |name: &'static str, in_package: &str| {
        let mut parts = book();
        parts[SECOND].0 = name;
        let package = String::from_utf8(parts[2].1.clone()).unwrap();
        parts[2].1 = package.replace("c2.xhtml", in_package).into_bytes();
        zip(&parts)
    };
    books.push((
        "a Slovak name",
        renamed("OPS/žltá kapitola.xhtml", "žltá kapitola.xhtml"),
        true,
    ));
    books.push((
        "a name with a sign",
        renamed("OPS/part 2.xhtml", "part%202.xhtml"),
        true,
    ));
    // macOS and some shops add parts that no reader opens.
    let mut more = book();
    more.push(("__MACOSX/OPS/._c2.xhtml", vec![0, 5, 22, 7, 0]));
    more.push((
        "META-INF/com.apple.ibooks.display-options.xml",
        b"\0".to_vec(),
    ));
    books.push(("parts of another program", zip(&more), true));
    books
}

/// Books with a chapter 2 that mutool shows as an empty page or in part.
fn damaged_books() -> Vec<(&'static str, Vec<u8>)> {
    let text = second().into_bytes();
    let part = |percent: usize| text[..text.len() * percent / 100].to_vec();
    let with_null = [&part(50)[..], b"\0\0", &text[text.len() / 2..]].concat();
    let too_long = format!("<html>{}</html>", " ".repeat(5 * 1024 * 1024));
    let texts = [
        ("null bytes", with_null),
        ("no tag", b"Kapitola 2 is only a plain text".to_vec()),
        ("empty", Vec::new()),
        ("spaces", b"  \n ".to_vec()),
        ("cut at half", part(50)),
        ("cut at 90 %", part(90)),
        (
            "letters with no order",
            b"\x00\x01\x02 not a chapter \xff\xfe".repeat(40),
        ),
        ("more than the app reads", too_long.into_bytes()),
    ];
    let mut books: Vec<_> = texts
        .into_iter()
        .map(|(name, text)| (name, zip_with(&book_with(text), 8)))
        .collect();
    let whole = zip_with(&book(), 8);
    let name = b"OPS/c2.xhtml";
    let in_list = whole
        .windows(name.len())
        .rposition(|word| word == name)
        .unwrap()
        - 46;
    let in_file = whole
        .windows(name.len())
        .position(|word| word == name)
        .unwrap()
        + name.len();
    // The letters of the chapter change, and its tags stay.
    let stored = zip(&book());
    let letter = stored
        .windows(10)
        .position(|word| word == b"Kapitola 2")
        .unwrap();
    for (name, bytes, at) in [
        ("damaged ZIP data", &whole, in_file + 200),
        ("a wrong sum", &whole, in_list + 16),
        ("a wrong size", &whole, in_list + 24),
        ("another letter", &stored, letter),
    ] {
        let mut bytes = bytes.clone();
        bytes[at] ^= 0x15;
        books.push((name, bytes));
    }
    books
}

/// No program: what the app says about each book before mutool runs.
#[test]
fn each_part_with_text_is_whole_or_the_book_is_damaged() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("book.epub");
    let whole = whole_books().into_iter();
    let whole = whole.map(|(name, bytes, _)| (name, bytes, true));
    let damaged = damaged_books().into_iter();
    let damaged = damaged.map(|(name, bytes)| (name, bytes, false));
    for (name, bytes, is_whole) in whole.chain(damaged) {
        std::fs::write(&path, bytes).unwrap();
        let answer = look_at(&path).unwrap();
        assert_eq!(matches!(answer, Epub::Open), is_whole, "{name}");
    }
}

real_test! {
    /// The false alarms: mutool shows each chapter of these books.
    async fn a_book_that_a_reader_shows_whole_becomes_a_pdf() {
        for (name, bytes, has_head) in whole_books() {
            let desk = Desk::new();
            std::fs::write(desk.at("book.epub"), bytes).unwrap();

            let answer = import(&desk, "book.epub").await;

            assert!(answer.is_ok(), "{name}: {answer:?}");
            let text = desk.state.mupdf.extract_text(&desk.at("made.pdf")).await.unwrap();
            let heads: &[u32] = if has_head { &[1, 2, 3] } else { &[1, 3] };
            let places: Vec<_> = heads.iter().map(|number| text.find(&format!("Kapitola {number}"))).collect();
            assert!(places[0].is_some() && places.is_sorted(), "{name}: {places:?}");
            assert!(page_ids(&load_guarded(desk.at("made.pdf")).unwrap()).len() >= 3, "{name}");
        }
    }
}

real_test! {
    /// Input: chapter 2 of 3 is damaged. Expected: an error that names the file,
    /// and no result, in the tool and in the step.
    async fn a_book_with_a_damaged_chapter_is_an_error_in_words() {
        for (name, bytes) in damaged_books() {
            let desk = Desk::new();
            std::fs::write(desk.at("book.epub"), bytes).unwrap();

            let answer = import(&desk, "book.epub").await;
            let step = NodeKind::ConvertImport { extra_inputs: vec![], page: ImportPage::default() };
            let report = desk.run_step(step, &[desk.text("book.epub")]).await;

            assert!(answer.is_err(), "{name}");
            let error = answer.unwrap_err();
            assert_eq!(error.key(), "file_unreadable", "{name}: {error:?}");
            let data = serde_json::to_value(&error).unwrap()["data"].clone();
            assert_eq!(data["file"], "book.epub", "{name}");
            assert_eq!(report.errors[0].error.key, "file_unreadable", "{name}, the step");
            assert_eq!(report.files_written, 0, "{name}");
            assert!(!desk.at("made.pdf").exists(), "{name}");
            assert_eq!(desk.work_files(), 0, "{name}");
        }
    }
}
