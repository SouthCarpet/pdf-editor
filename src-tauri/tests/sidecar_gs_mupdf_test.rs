use pdf_editor_lib::sidecars::{
    ghostscript::CompressionPreset, ghostscript::GhostscriptWrapper, manager::SidecarManager,
    mupdf::MupdfWrapper,
};
use std::path::Path;
use tempfile::TempDir;

/// Fifty pages. Ghostscript and MuPDF can end with success after a warning, so
/// each test reads the output: a file that exists is no proof.
const SOURCE: &str = "tests/fixtures/pdfs/large.pdf";

fn page_count(pdf: &Path) -> usize {
    lopdf::Document::load(pdf)
        .expect("the output is a PDF")
        .get_pages()
        .len()
}

#[tokio::test]
#[cfg_attr(
    not(feature = "sidecar-tests"),
    ignore = "requires real ghostscript binary + generated fixtures; --features sidecar-tests"
)]
async fn ghostscript_compresses_with_preset() {
    let mgr = SidecarManager::new(2);
    let gs = GhostscriptWrapper::new(mgr);
    let tmp = TempDir::new().unwrap();
    let out = tmp.path().join("c.pdf");
    gs.compress(
        Path::new(SOURCE),
        &out,
        CompressionPreset::Recommended.into(),
        None,
    )
    .await
    .expect("compress");
    assert_eq!(page_count(&out), 50);
}

#[tokio::test]
#[cfg_attr(
    not(feature = "sidecar-tests"),
    ignore = "requires real mutool binary + generated fixtures; --features sidecar-tests"
)]
async fn mupdf_clean_subsets_fonts() {
    let mgr = SidecarManager::new(2);
    let m = MupdfWrapper::new(mgr);
    let tmp = TempDir::new().unwrap();
    let out = tmp.path().join("clean.pdf");
    m.clean_subset_fonts(Path::new(SOURCE), &out, None)
        .await
        .expect("clean");
    assert_eq!(page_count(&out), 50);
}
