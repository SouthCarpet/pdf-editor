//! Plan 177 A1, fix round 2, finding 2: the render cache of Print never
//! serves a render of bytes that the file no longer has. Finding 6: the
//! renderer writes into the app work folder, and the render then goes into
//! the cache.
//!
//! The tests use a fake renderer in place of the mutool sidecar. It writes
//! the bytes of the input file into the output, so the "pixels" of a render
//! are the content of the file at the time of the render.

use super::{file_identity, render_cached, PageRender};
use crate::app_state::AppState;
use crate::error::{AppError, AppResult};
use sqlx::sqlite::SqlitePoolOptions;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;
use tempfile::TempDir;

const BEFORE: &[u8] = b"before the save";
/// The same length as `BEFORE`.
const AFTER: &[u8] = b"after the save.";

struct Setup {
    docs: TempDir,
    cache: TempDir,
    work: TempDir,
    state: AppState,
    /// How many times the fake renderer ran.
    renders: Arc<AtomicUsize>,
    /// The staged path of each run of the fake renderer.
    staged: Arc<Mutex<Vec<PathBuf>>>,
}

fn setup() -> Setup {
    let work = tempfile::tempdir().unwrap();
    let pool = SqlitePoolOptions::new()
        .connect_lazy("sqlite::memory:")
        .unwrap();
    Setup {
        docs: tempfile::tempdir().unwrap(),
        cache: tempfile::tempdir().unwrap(),
        state: AppState::new(pool).with_work_root(work.path().to_path_buf()),
        work,
        renders: Arc::default(),
        staged: Arc::default(),
    }
}

impl Setup {
    fn file(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.docs.path().join(name);
        std::fs::write(&path, bytes).unwrap();
        path
    }

    /// Renders page 1 of `input` with the fake renderer.
    async fn render(&self, input: &Path) -> AppResult<PathBuf> {
        self.render_then(input, || {}).await
    }

    /// The same; `during` runs after the fake renderer read the input and
    /// before it returns.
    async fn render_then(&self, input: &Path, during: impl FnOnce()) -> AppResult<PathBuf> {
        let page = PageRender {
            input,
            identity: &file_identity(input).await?,
            page_index: 0,
            dpi: 300,
        };
        let (source, renders, staged_log) = (
            input.to_path_buf(),
            self.renders.clone(),
            self.staged.clone(),
        );
        let fake = |staged: PathBuf| async move {
            renders.fetch_add(1, Ordering::SeqCst);
            std::fs::write(&staged, std::fs::read(&source)?)?;
            staged_log.lock().unwrap().push(staged);
            during();
            Ok(())
        };
        render_cached(&self.state, self.cache.path(), page, fake).await
    }

    fn renders(&self) -> usize {
        self.renders.load(Ordering::SeqCst)
    }
}

fn names(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

fn modified(path: &Path) -> SystemTime {
    std::fs::metadata(path).unwrap().modified().unwrap()
}

/// Writes `bytes` into the file at `path` and gives it the time `stamp`.
fn overwrite(path: &Path, bytes: &[u8], stamp: SystemTime) {
    std::fs::write(path, bytes).unwrap();
    let file = std::fs::File::options().write(true).open(path).unwrap();
    file.set_modified(stamp).unwrap();
}

/// Behaviour: after new bytes are written into the same path, a render for
/// Print shows the new bytes, not the cached render of the old ones.
/// Inputs: one path; first `BEFORE`, then `AFTER`, with the same length and
/// the same modified time (only the content changes).
/// Expected: the second render holds `AFTER`.
/// Oracle: the bytes of the render (the fake renderer writes the content of
/// the file), which is what a fresh render of the new file gives.
#[tokio::test]
async fn a_render_after_a_save_over_the_same_path_shows_the_new_bytes() {
    let s = setup();
    let doc = s.file("doc.pdf", BEFORE);
    let first = s.render(&doc).await.unwrap();
    assert_eq!(std::fs::read(&first).unwrap(), BEFORE);

    overwrite(&doc, AFTER, modified(&doc));
    let second = s.render(&doc).await.unwrap();

    assert_eq!(std::fs::read(&second).unwrap(), AFTER);
}

/// Behaviour: a file that did not change is not rendered again.
/// Inputs: two renders of one unchanged file.
/// Expected: the renderer ran one time, and both renders are one file.
/// Oracle: the run count of the fake renderer and the two paths.
#[tokio::test]
async fn a_second_render_of_an_unchanged_file_comes_from_the_cache() {
    let s = setup();
    let doc = s.file("doc.pdf", BEFORE);

    let first = s.render(&doc).await.unwrap();
    let second = s.render(&doc).await.unwrap();

    assert_eq!(s.renders(), 1);
    assert_eq!(first, second);
}

/// Behaviour: a file whose bytes come back to an earlier state gets the
/// render of those bytes.
/// Inputs: `BEFORE`, then `AFTER`, then `BEFORE` again, one render each.
/// Expected: the third render holds `BEFORE`.
/// Oracle: the bytes of the third render.
#[tokio::test]
async fn a_file_that_gets_its_old_bytes_back_shows_the_old_bytes() {
    let s = setup();
    let doc = s.file("doc.pdf", BEFORE);
    s.render(&doc).await.unwrap();
    overwrite(&doc, AFTER, modified(&doc));
    s.render(&doc).await.unwrap();

    overwrite(&doc, BEFORE, modified(&doc));
    let third = s.render(&doc).await.unwrap();

    assert_eq!(std::fs::read(&third).unwrap(), BEFORE);
}

/// Behaviour: a render made while the file changed is not stored, so the
/// cache never holds a render under the key of other bytes.
/// Inputs: the file changes from `BEFORE` to `AFTER` during the render.
/// Expected: the call fails, the cache is empty, the work folder is empty,
/// and the next render holds `AFTER`.
/// Oracle: the cache content and the bytes of the next render.
#[tokio::test]
async fn a_render_of_a_file_that_changed_during_the_render_is_not_stored() {
    let s = setup();
    let doc = s.file("doc.pdf", BEFORE);

    let outcome = s
        .render_then(&doc, || std::fs::write(&doc, AFTER).unwrap())
        .await;

    assert!(
        matches!(
            &outcome,
            Err(AppError::Reason(crate::error::Reason::FileChanged))
        ),
        "{outcome:?}"
    );
    assert_eq!(names(s.cache.path()), Vec::<String>::new());
    assert_eq!(names(s.work.path()), Vec::<String>::new());
    let next = s.render(&doc).await.unwrap();
    assert_eq!(std::fs::read(&next).unwrap(), AFTER);
}

/// Behaviour: the renderer writes into a run folder of the app work folder;
/// the render then goes into the cache and the run folder is removed.
/// Inputs: one render.
/// Expected: the staged file is `<work>\render-<uuid>\page.png`; after the
/// call the work folder is empty and the cache holds one PNG whose name is
/// 24 hex digits (the name shape that the uninstall cleanup knows).
/// Oracle: the staged path that the fake renderer got, and the folders.
#[tokio::test]
async fn the_render_is_staged_in_the_work_folder_and_then_put_into_the_cache() {
    let s = setup();
    let doc = s.file("doc.pdf", BEFORE);

    let rendered = s.render(&doc).await.unwrap();

    let staged = s.staged.lock().unwrap().clone();
    assert_eq!(staged.len(), 1);
    let run_folder = staged[0].parent().unwrap();
    assert_eq!(run_folder.parent().unwrap(), s.work.path());
    let run_name = run_folder.file_name().unwrap().to_string_lossy();
    assert_eq!(&run_name[..7], "render-");
    assert_eq!(staged[0].file_name().unwrap(), "page.png");
    assert_eq!(names(s.work.path()), Vec::<String>::new());
    let cached = names(s.cache.path());
    assert_eq!(cached.len(), 1);
    assert_eq!(rendered, s.cache.path().join(&cached[0]));
    let key = cached[0].strip_suffix(".png").unwrap();
    assert_eq!(key.len(), 24);
    assert!(key.bytes().all(|c| c.is_ascii_hexdigit()), "{key}");
}

/// Behaviour: a renderer that fails stores nothing.
/// Inputs: a renderer that returns an error.
/// Expected: the error comes back; the cache and the work folder are empty.
/// Oracle: the returned error and the two folders.
#[tokio::test]
async fn a_failed_render_stores_nothing() {
    let s = setup();
    let doc = s.file("doc.pdf", BEFORE);
    let page = PageRender {
        input: &doc,
        identity: &file_identity(&doc).await.unwrap(),
        page_index: 0,
        dpi: 300,
    };
    let failing = |_staged: PathBuf| async {
        Err(AppError::Internal {
            detail: "the renderer failed".into(),
        })
    };

    let outcome = render_cached(&s.state, s.cache.path(), page, failing).await;

    assert!(
        matches!(&outcome, Err(AppError::Internal { detail }) if detail == "the renderer failed"),
        "{outcome:?}"
    );
    assert_eq!(names(s.cache.path()), Vec::<String>::new());
    assert_eq!(names(s.work.path()), Vec::<String>::new());
}

/// Behaviour: each page and each DPI has its own render.
/// Inputs: one file; page 1 at 300 DPI, page 2 at 300 DPI, page 1 at 150.
/// Expected: three different cache files.
/// Oracle: the count of files in the cache.
#[tokio::test]
async fn each_page_and_each_dpi_has_its_own_cache_entry() {
    let s = setup();
    let doc = s.file("doc.pdf", BEFORE);
    let fake = |staged: PathBuf| async move {
        std::fs::write(&staged, b"render")?;
        Ok(())
    };

    for (page_index, dpi) in [(0, 300), (1, 300), (0, 150)] {
        let page = PageRender {
            input: &doc,
            identity: &file_identity(&doc).await.unwrap(),
            page_index,
            dpi,
        };
        render_cached(&s.state, s.cache.path(), page, fake)
            .await
            .unwrap();
    }

    assert_eq!(names(s.cache.path()).len(), 3);
}
