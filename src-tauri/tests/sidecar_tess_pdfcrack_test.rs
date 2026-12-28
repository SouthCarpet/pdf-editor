use pdf_editor_lib::services::ocr_engine::{
    build_invisible_text_stream, OcrBackend, OcrRecognitionOptions,
};
use pdf_editor_lib::services::ocr_languages::OcrLanguageStore;
use pdf_editor_lib::sidecars::{
    manager::SidecarManager, pdfcrack::PdfcrackWrapper, tesseract::TesseractWrapper,
};
use std::path::Path;
use tempfile::TempDir;

/// Mechanism M4 (plan 177 A3): `eng` is in the folder of the setup and `fra`
/// in the folder of the user. `fra` is a copy of the Polish file: the repo has
/// no French one, and Tesseract reads any language file under any name. A
/// language that is not in the one folder of the run is only a warning to
/// Tesseract, which then reads with the others. So the image holds a letter
/// that only the added file has: without it the run reads "stowo".
#[tokio::test]
#[cfg_attr(
    not(feature = "sidecar-tests"),
    ignore = "requires real tesseract binary + tessdata + image fixture; --features sidecar-tests"
)]
async fn tesseract_reads_a_bundled_and_an_added_language_in_one_run() {
    let dir = TempDir::new().unwrap();
    let (bundled, data) = (dir.path().join("bundled"), dir.path().join("data"));
    std::fs::create_dir_all(&bundled).unwrap();
    std::fs::create_dir_all(data.join("tessdata-extra")).unwrap();
    let source = Path::new("resources/tessdata");
    std::fs::copy(
        source.join("eng.traineddata"),
        bundled.join("eng.traineddata"),
    )
    .unwrap();
    std::fs::copy(
        source.join("pol.traineddata"),
        data.join("tessdata-extra/fra.traineddata"),
    )
    .unwrap();
    let store = OcrLanguageStore::new(bundled, Some(data));
    let tesseract = TesseractWrapper::new(SidecarManager::new(2), store);
    let image = Path::new("tests/fixtures/images/polish_word.png");

    let text = tesseract.ocr_image(image, "eng+fra", None).await.unwrap();

    assert_eq!(text.trim(), "słowo");
}

#[tokio::test]
#[cfg_attr(
    not(feature = "sidecar-tests"),
    ignore = "requires real tesseract binary + tessdata + image fixture; --features sidecar-tests"
)]
async fn tesseract_ocr_image_returns_text() {
    let mgr = SidecarManager::new(2);
    let t = TesseractWrapper::new(mgr, OcrLanguageStore::bundled_only());
    let text = t
        .ocr_image(
            Path::new("tests/fixtures/images/word_test.png"),
            "eng",
            None,
        )
        .await
        .expect("ocr");
    assert!(text.to_uppercase().contains("TEST"));
}

#[tokio::test]
#[cfg_attr(
    not(feature = "sidecar-tests"),
    ignore = "requires real tesseract binary + tessdata + image fixture; --features sidecar-tests"
)]
async fn tesseract_trait_text_layer_is_deterministic() {
    let backend = TesseractWrapper::new(SidecarManager::new(2), OcrLanguageStore::bundled_only());
    let backend: &dyn OcrBackend = &backend;
    let image = Path::new("tests/fixtures/images/word_test.png");
    let options = OcrRecognitionOptions {
        psm: 7,
        cancellation: None,
    };

    let first = backend
        .recognize(image, "eng", &options)
        .await
        .expect("first OCR pass");
    let second = backend
        .recognize(image, "eng", &options)
        .await
        .expect("second OCR pass");

    assert!(!first.is_empty(), "fixture must produce recognized words");
    assert_eq!(first, second);
    assert_eq!(
        build_invisible_text_stream(&first, 417, 208, 200.0, 100.0, None),
        build_invisible_text_stream(&second, 417, 208, 200.0, 100.0, None)
    );
}

#[tokio::test]
#[cfg_attr(
    not(feature = "sidecar-tests"),
    ignore = "requires real pdfcrack binary + password-protected fixture; --features sidecar-tests"
)]
async fn pdfcrack_dictionary_finds_user_password() {
    let mgr = SidecarManager::new(2);
    let p = PdfcrackWrapper::new(mgr);
    let tmp = TempDir::new().unwrap();
    let wordlist = tmp.path().join("words.txt");
    std::fs::write(&wordlist, "wrong1\nwrong2\nuser\nwrong3\n").unwrap();
    let pwd = p
        .dictionary_attack(
            Path::new("tests/fixtures/pdfs/password-open.pdf"),
            &wordlist,
            None,
        )
        .await
        .expect("attack");
    assert_eq!(pwd, Some("user".to_string()));
}

/// The password of the file is "user". Input: its letters with lengths that
/// hold it, lengths that do not, and other letters.
#[tokio::test]
#[cfg_attr(
    not(feature = "sidecar-tests"),
    ignore = "requires real pdfcrack binary + password-protected fixture; --features sidecar-tests"
)]
async fn pdfcrack_tries_the_characters_and_the_lengths_of_the_user() {
    let p = PdfcrackWrapper::new(SidecarManager::new(2));
    let locked = Path::new("tests/fixtures/pdfs/password-open.pdf");
    for (letters, shortest, longest, found) in [
        ("resu", 1, 4, Some("user")),
        ("resu", 4, 4, Some("user")),
        ("resu", 1, 3, None),
        ("resu", 5, 5, None),
        ("abcd", 1, 4, None),
    ] {
        let password = p.brute_force(locked, letters, shortest, longest, None);
        let password = password.await.expect("attack");
        assert_eq!(password.as_deref(), found, "{letters} {shortest}-{longest}");
    }
}
