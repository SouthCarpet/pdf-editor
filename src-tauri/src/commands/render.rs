// Phase 10 Task 58: render_page_thumbnail (the page renders that Print uses).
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
// file after the save. The hash is taken at each call; nothing keeps a hash
// for a path.
//
// Finding 6: mutool writes into a folder of the run in the app work folder.
// The render then goes into the cache with an atomic replace, and only when
// the file still has the bytes that the key names.
use crate::app_state::AppState;
use crate::commands::ocr::sha256_file;
use crate::error::{AppError, AppResult};
use crate::util::paths::app_data_dir;
use crate::util::work_dir::WorkFolder;
use sha2::{Digest, Sha256};
use std::future::Future;
use std::path::{Path, PathBuf};
use tauri::State;

#[tauri::command]
#[specta::specta]
pub async fn render_page_thumbnail(
    state: State<'_, AppState>,
    path: String,
    page_index: u32,
    dpi: u32,
) -> AppResult<String> {
    let cache_dir = app_data_dir().map_err(AppError::from)?.join("thumbnails");
    let input = PathBuf::from(&path);
    let page = PageRender {
        input: &input,
        page_index,
        dpi,
    };
    let rendered = render_page(&state, &cache_dir, page).await?;
    Ok(rendered.display().to_string())
}

/// The body of `render_page_thumbnail` for a cache in `cache_dir`.
pub(crate) async fn render_page(
    state: &AppState,
    cache_dir: &Path,
    page: PageRender<'_>,
) -> AppResult<PathBuf> {
    std::fs::create_dir_all(cache_dir).map_err(AppError::from)?;
    let (mupdf, source) = (state.mupdf.clone(), page.input.to_path_buf());
    render_cached(state, cache_dir, page, |staged| async move {
        mupdf
            .render_page_to_png(&source, page.page_index, &staged, page.dpi, None)
            .await
    })
    .await
}

/// One page of a PDF file to render.
#[derive(Clone, Copy)]
pub(crate) struct PageRender<'a> {
    pub input: &'a Path,
    pub page_index: u32,
    pub dpi: u32,
}

/// The PNG of `page` in `cache_dir`, for the bytes that the file has now.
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
    let identity = file_identity(page.input).await?;
    let key = cache_key(&identity, page.page_index, page.dpi);
    let cached = cache_dir.join(format!("{key}.png"));
    if cached.exists() {
        return Ok(cached);
    }

    let folder = state.work_folder("render")?;
    let staged = folder.file("page.png");
    let stored = match render(staged.clone()).await {
        Ok(()) => store_render(&folder, &staged, &cached, page.input, &identity).await,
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
async fn file_identity(path: &Path) -> AppResult<String> {
    let path = path.to_path_buf();
    tokio::task::spawn_blocking(move || sha256_file(&path))
        .await
        .map_err(AppError::join)?
        .map_err(AppError::from)
}

/// 24 hex digits from the content identity, the page and the DPI.
/// `util/uninstall_data.rs` knows a cache file by this name shape.
fn cache_key(identity: &str, page_index: u32, dpi: u32) -> String {
    let mut h = Sha256::new();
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
