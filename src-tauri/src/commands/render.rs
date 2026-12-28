// The page pictures of Print (Phase 10 Task 58).
//
// The Rust `mupdf` crate is deferred, so rendering goes through the
// MupdfWrapper sidecar (mutool draw). The renders are cached under
// `%AppData%/PdfEditor/thumbnails/`, so a second print of the same file does
// not render again.
//
// Plan 177 A1, fix round 2, finding 2: the cache key is made from the
// identity of the file content (the SHA-256 of its bytes), the page and the
// DPI. The path is not in the key. A save writes new bytes, so the key
// changes: a render of the bytes from before a save is never served for the
// file after the save. The hash is taken at the start of each run, and again
// before a picture goes into the cache; nothing keeps a hash for a path.
//
// Finding 6: mutool writes into a folder of the run in the app work folder.
// The render then goes into the cache with an atomic replace, and only when
// the file still has the bytes that the key names.
//
// Plan 177 A6, call 3: one command draws all pages, so a form that needs a
// work copy with the looks of its fields (`services/drawn_file.rs`) gets one
// copy for the run, and the copy goes with the folder of the run. The key
// stays the identity of the user's file.
use crate::app_state::AppState;
use crate::commands::ocr::sha256_file;
use crate::error::{AppError, AppResult};
use crate::services::drawn_file::DrawnFile;
use crate::util::paths::app_data_dir;
use crate::util::work_dir::{is_work_file, WorkFolder};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::future::Future;
use std::path::{Path, PathBuf};
use tauri::ipc::Channel;
use tauri::State;
use tokio::sync::OnceCell;
use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone, Deserialize, specta::Type)]
pub struct PagePicturesArgs {
    pub path: String,
    /// The pages from the first one.
    pub pages: u32,
    pub dpi: u32,
    pub job_id: String,
}

/// The paths of the pictures of all pages, for Print. `on_page` gets the
/// number of pages that are done; `cancel_job(job_id)` stops the run.
#[tauri::command]
#[specta::specta]
pub async fn render_pages_cmd(
    state: State<'_, AppState>,
    args: PagePicturesArgs,
    on_page: Channel<u32>,
) -> AppResult<Vec<String>> {
    let cache_dir = app_data_dir().map_err(AppError::from)?.join("thumbnails");
    let on_page = move |done| {
        let _ = on_page.send(done);
    };
    render_pages(&state, &cache_dir, &args, on_page).await
}

/// The body of `render_pages_cmd` for a cache in `cache_dir`.
pub(crate) async fn render_pages(
    state: &AppState,
    cache_dir: &Path,
    args: &PagePicturesArgs,
    on_page: impl Fn(u32) + Send + Sync,
) -> AppResult<Vec<String>> {
    std::fs::create_dir_all(cache_dir).map_err(AppError::from)?;
    let folder = state.work_folder("print")?;
    let run = PageRun {
        state,
        cache_dir,
        args,
        folder: &folder,
        cancel: state.cancellation.register(&args.job_id),
    };
    let mut pictures = Vec::new();
    let drawn = run.draw(&mut pictures, on_page).await;
    state.cancellation.forget(&args.job_id);
    if drawn.is_err() && is_work_file(&state.work_root()?, &args.path) {
        // They show values that the user did not save, and nobody else knows
        // their names.
        for picture in &pictures {
            let _ = std::fs::remove_file(picture);
        }
    }
    folder.finish_with(drawn)?;
    Ok(pictures
        .iter()
        .map(|picture| picture.display().to_string())
        .collect())
}

struct PageRun<'a> {
    state: &'a AppState,
    cache_dir: &'a Path,
    args: &'a PagePicturesArgs,
    /// It holds the copy with the looks, when the file needs one.
    folder: &'a WorkFolder,
    cancel: CancellationToken,
}

impl PageRun<'_> {
    async fn draw(
        &self,
        pictures: &mut Vec<PathBuf>,
        on_page: impl Fn(u32) + Send + Sync,
    ) -> AppResult<()> {
        let input = Path::new(&self.args.path);
        let identity = file_identity(input).await?;
        let drawn = &OnceCell::new();
        for page_index in 0..self.args.pages {
            if self.cancel.is_cancelled() {
                return Err(AppError::Cancelled);
            }
            let page = PageRender {
                input,
                identity: &identity,
                page_index,
                dpi: self.args.dpi,
            };
            let render = |staged: PathBuf| async move {
                let file = || DrawnFile::of(input, self.folder.path());
                let file = drawn.get_or_try_init(file).await?;
                let cancel = Some(self.cancel.clone());
                let mupdf = &self.state.mupdf;
                mupdf
                    .render_page_to_png(file, page_index, &staged, page.dpi, cancel)
                    .await
            };
            pictures.push(render_cached(self.state, self.cache_dir, page, render).await?);
            on_page(page_index + 1);
        }
        Ok(())
    }
}

/// One page of a PDF file to render.
#[derive(Clone, Copy)]
pub(crate) struct PageRender<'a> {
    pub input: &'a Path,
    /// `file_identity` of `input` at the start of the run.
    pub identity: &'a str,
    pub page_index: u32,
    pub dpi: u32,
}

/// The PNG of `page` in `cache_dir`, for the bytes that `page.identity` names.
/// When the cache has no render for these bytes, `render` writes one into
/// the staged file it gets (a file of a run folder in the app work folder),
/// and the render then goes into the cache.
pub(crate) async fn render_cached<F, Fut>(
    state: &AppState,
    cache_dir: &Path,
    page: PageRender<'_>,
    render: F,
) -> AppResult<PathBuf>
where
    F: FnOnce(PathBuf) -> Fut,
    Fut: Future<Output = AppResult<()>>,
{
    let key = cache_key(page.identity, page.page_index, page.dpi);
    let cached = cache_dir.join(format!("{key}.png"));
    if cached.exists() {
        return Ok(cached);
    }

    let folder = state.work_folder("render")?;
    let staged = folder.file("page.png");
    let stored = match render(staged.clone()).await {
        Ok(()) => store_render(&folder, &staged, &cached, page.input, page.identity).await,
        Err(error) => Err(error),
    };
    folder.finish_with(stored).map(|()| cached)
}

/// Puts the staged render at `cached`. The file can change while the
/// renderer reads it; the render is stored only when the file still has the
/// bytes that `identity` names, so no entry holds a render of other bytes.
async fn store_render(
    folder: &WorkFolder,
    staged: &Path,
    cached: &Path,
    input: &Path,
    identity: &str,
) -> AppResult<()> {
    if file_identity(input).await? != identity {
        return Err(AppError::IoError {
            detail: "the file changed during the render".into(),
        });
    }
    folder.commit(staged, cached)
}

/// The identity of the file content: the SHA-256 of the bytes that the file
/// has now. It changes at every save that changes a byte, whatever the
/// path, the size and the file times are.
pub(crate) async fn file_identity(path: &Path) -> AppResult<String> {
    let path = path.to_path_buf();
    tokio::task::spawn_blocking(move || sha256_file(&path))
        .await
        .map_err(AppError::join)?
        .map_err(AppError::from)
}

/// 24 hex digits from the content identity, the page and the DPI. `LOOKS` is
/// in it, because a picture from before plan 177 A6 can have empty fields.
/// `util/uninstall_data.rs` knows a cache file by this name shape.
fn cache_key(identity: &str, page_index: u32, dpi: u32) -> String {
    const LOOKS: &[u8] = b"looks 1|";
    let mut h = Sha256::new();
    h.update(LOOKS);
    h.update(identity.as_bytes());
    h.update(b"|");
    h.update(page_index.to_le_bytes());
    h.update(b"|");
    h.update(dpi.to_le_bytes());
    let digest = h.finalize();
    digest.iter().take(12).map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
#[path = "render_tests.rs"]
mod render_tests;
