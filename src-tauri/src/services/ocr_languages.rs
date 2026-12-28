//! The languages of Tesseract OCR (plan 177 A3, P2): which files count, which
//! folder a run reads, and how a language is added or downloaded.
//!
//! Folders:
//! - `resources/tessdata`, next to the app: the files of the setup. Never
//!   written.
//! - `tessdata-extra`, in the app data folder: added and downloaded files. A
//!   language is looked up here first.
//! - `tessdata-merged`, in the app data folder: copies. Tesseract reads one
//!   folder for all languages of a run, so a run whose files are in both
//!   folders above gets copies here. A copy is made again when its source has
//!   another size or time.
//!
//! One lock (`files`) keeps a run and a change of the files apart. Each run
//! holds it for reading until Tesseract ends; whoever puts a file in place
//! holds it for writing. The app is a single instance, so a lock in the
//! process is enough. Every file is written as `<name>.part`, flushed to the
//! disk and renamed, so no reader sees half a file, also after a crash.
//!
//! The download list (`resources/ocr-languages.json`) is compiled into the
//! app. The size and the SHA-256 come from it, never from the server.
use crate::error::Reason;
use crate::error::{AppError, AppResult};
use crate::services::update_install::{
    check_hash, open, stream_to, Download, Failure, UpdateInstallStatus,
};
use crate::util::atomic_write::{rename_error, SaveError};
use crate::util::pinned_dir::{delete_on_close, PinnedDir, Refused};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::sync::{OwnedRwLockReadGuard, OwnedRwLockWriteGuard, RwLock};
use tokio_util::sync::CancellationToken;

pub const EXTRA_DIR: &str = "tessdata-extra";
pub const MERGED_DIR: &str = "tessdata-merged";
const EXTENSION: &str = "traineddata";
const PART_SUFFIX: &str = ".traineddata.part";
/// The largest file of `tessdata_best` that the list may name.
const MAX_LANGUAGE_BYTES: u64 = 64 * 1024 * 1024;
const DOWNLOAD_BASE: &str = "https://github.com/SouthCarpet/pdf-editor/releases/download";
const LIST_JSON: &str = include_str!("../../resources/ocr-languages.json");

/// `^[A-Za-z][A-Za-z0-9_]{1,30}$` and no device name of Windows. The code
/// becomes a part of a path and of the command line of Tesseract.
pub fn is_language_code(code: &str) -> bool {
    let shape = (2..=31).contains(&code.len())
        && code.starts_with(|c: char| c.is_ascii_alphabetic())
        && code.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
    shape && !is_device_name(code)
}

fn is_device_name(code: &str) -> bool {
    let lower = code.to_ascii_lowercase();
    let numbered = |prefix: &str| {
        lower
            .strip_prefix(prefix)
            .is_some_and(|rest| rest.len() == 1 && rest.as_bytes()[0].is_ascii_digit())
    };
    ["con", "prn", "aux", "nul"].contains(&lower.as_str()) || numbered("com") || numbered("lpt")
}

/// The language code of `<code>.traineddata`, in any case of the extension.
fn code_of(path: &Path) -> Option<&str> {
    let extension = path.extension()?.to_str()?;
    let code = path.file_stem()?.to_str()?;
    (extension.eq_ignore_ascii_case(EXTENSION) && is_language_code(code)).then_some(code)
}

fn file_name(code: &str) -> String {
    format!("{code}.{EXTENSION}")
}

/// A language file that Tesseract can read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installed {
    pub code: String,
    pub path: PathBuf,
    pub size: u64,
    pub bundled: bool,
}

/// The files of `dir` that are languages: `<code>.traineddata` with content.
/// A folder that is missing or does not open has none.
fn languages_in(dir: &Path, bundled: bool) -> Vec<Installed> {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) => {
            if error.kind() != io::ErrorKind::NotFound {
                tracing::warn!(target: "ocr", "cannot read {}: {error}", dir.display());
            }
            return Vec::new();
        }
    };
    let mut found: Vec<Installed> = entries
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            let code = code_of(&path)?.to_owned();
            let meta = std::fs::metadata(&path).ok()?;
            (meta.is_file() && meta.len() > 0).then_some(Installed {
                code,
                path,
                size: meta.len(),
                bundled,
            })
        })
        .collect();
    found.sort_by(|a, b| a.code.cmp(&b.code));
    found
}

/// The languages of Tesseract in the folders of the app.
#[derive(Debug, Clone)]
pub struct OcrLanguageStore {
    bundled: PathBuf,
    /// The app data folder; `None` when Windows gives none. Then only the
    /// files of the setup count.
    data: Option<PathBuf>,
    files: Arc<RwLock<()>>,
}

/// The folder of one Tesseract run. While it lives, no file in it changes.
#[derive(Debug)]
pub struct RunFolder {
    pub dir: PathBuf,
    /// The value of `-l`: the codes of the files that were found.
    pub languages: String,
    _held: OwnedRwLockReadGuard<()>,
}

impl OcrLanguageStore {
    pub fn new(bundled: PathBuf, data: Option<PathBuf>) -> Self {
        Self {
            bundled,
            data,
            files: Arc::default(),
        }
    }

    /// The folders of this app. Only computes paths; creates nothing.
    pub fn of_app() -> Self {
        Self::new(bundled_dir(), crate::util::paths::ocr_data_dir().ok())
    }

    /// Only the files next to the app (tests with the real Tesseract).
    pub fn bundled_only() -> Self {
        Self::new(bundled_dir(), None)
    }

    /// Every language that works now, one entry for each code.
    pub fn installed(&self) -> Vec<Installed> {
        let mut found = match &self.data {
            Some(data) => languages_in(&data.join(EXTRA_DIR), false),
            None => Vec::new(),
        };
        for language in languages_in(&self.bundled, true) {
            if find(&found, &language.code).is_none() {
                found.push(language);
            }
        }
        found
    }

    /// The files of `languages` (`eng` or `eng+fra`). The codes are compared
    /// with the installed files, so no other text reaches a path or the
    /// command line.
    pub fn resolve(&self, languages: &str) -> AppResult<Vec<Installed>> {
        let wanted: Vec<&str> = languages
            .split('+')
            .map(str::trim)
            .filter(|code| !code.is_empty())
            .collect();
        if wanted.is_empty() {
            return Err(Reason::OcrLanguageNone.into());
        }
        let installed = self.installed();
        if installed.is_empty() {
            return Err(AppError::OcrNoLanguage);
        }
        let missing: Vec<&str> = wanted
            .iter()
            .copied()
            .filter(|code| find(&installed, code).is_none())
            .collect();
        if !missing.is_empty() {
            return Err(AppError::OcrLanguageMissing {
                detail: missing.join(", "),
            });
        }
        Ok(wanted
            .iter()
            .filter_map(|code| find(&installed, code).cloned())
            .collect())
    }

    /// A short code of the files of `languages`: another file, another size
    /// or another time gives another code. The key of the page cache has it.
    pub fn files_code(&self, languages: &str) -> AppResult<String> {
        let mut hash = Sha256::new();
        for file in self.resolve(languages)? {
            let meta = std::fs::metadata(&file.path)?;
            let modified = meta.modified()?;
            hash.update(format!("{} {} {modified:?}\n", file.code, meta.len()));
        }
        let hash = hash.finalize();
        Ok(hash.iter().take(8).map(|b| format!("{b:02x}")).collect())
    }

    /// The one lookup of every Tesseract run: the folder that holds all
    /// files of `languages`.
    pub async fn open_for_run(&self, languages: &str) -> AppResult<RunFolder> {
        let held = self.files.clone().read_owned().await;
        let found = self.resolve(languages)?;
        if let Some(dir) = self.ready_folder(&found) {
            return Ok(run_folder(dir, &found, held));
        }
        drop(held);
        let held = self.files.clone().write_owned().await;
        let (store, languages) = (self.clone(), languages.to_owned());
        tokio::task::spawn_blocking(move || store.merge_for_run(&languages, held))
            .await
            .map_err(AppError::join)?
    }

    /// The folder of a run that needs no copy: the one folder of all files,
    /// or the merged folder when each copy in it is up to date.
    fn ready_folder(&self, found: &[Installed]) -> Option<PathBuf> {
        let first = found.first()?.path.parent()?;
        if found.iter().all(|file| file.path.parent() == Some(first)) {
            return Some(first.to_path_buf());
        }
        let merged = self.data.as_ref()?.join(MERGED_DIR);
        found
            .iter()
            .all(|file| is_current_copy(&file.path, &merged.join(file_name(&file.code))))
            .then_some(merged)
    }

    /// Copies the files that the merged folder does not have yet. `held` keeps
    /// every run away until the copies are in place.
    fn merge_for_run(
        &self,
        languages: &str,
        held: OwnedRwLockWriteGuard<()>,
    ) -> AppResult<RunFolder> {
        let found = self.resolve(languages)?;
        let dir = match self.ready_folder(&found) {
            Some(dir) => dir,
            None => self.merge(&found)?,
        };
        Ok(run_folder(dir, &found, held.downgrade()))
    }

    fn merge(&self, found: &[Installed]) -> AppResult<PathBuf> {
        let folder = self.pin(MERGED_DIR)?;
        let dir = self.data_path(MERGED_DIR)?;
        for file in found {
            if is_current_copy(&file.path, &dir.join(file_name(&file.code))) {
                continue;
            }
            let source = File::open(&file.path)?;
            let meta = source.metadata()?;
            let part = PartFile::open_new(&folder, &file.code)?;
            part.fill(source, meta.len())?;
            part.file.set_modified(meta.modified()?)?;
            part.place()?;
        }
        Ok(dir)
    }

    fn data_path(&self, name: &str) -> io::Result<PathBuf> {
        let data = self
            .data
            .as_ref()
            .ok_or_else(|| io::Error::other("Windows gave no app data folder"))?;
        Ok(data.join(name))
    }

    /// Opens the folder `name` in the app data folder, creates it when it is
    /// missing and refuses a link.
    fn pin(&self, name: &str) -> io::Result<PinnedDir> {
        let path = self.data_path(name)?;
        let data = path.parent().unwrap_or(&path);
        std::fs::create_dir_all(data)?;
        let data = PinnedDir::shared_base(data)?;
        match data.shared_child(name.as_ref()) {
            Err(refused) if refused.is_missing() => data.create_dir(name.as_ref()),
            opened => Ok(opened?),
        }
    }

    /// Copies the language file `source` of the user into `tessdata-extra`
    /// and gives its code. Blocks while a run reads the files.
    pub fn add(&self, source: &Path) -> AppResult<String> {
        let refused = || AppError::OcrLanguageFile {
            detail: source
                .file_name()
                .unwrap_or(source.as_os_str())
                .to_string_lossy()
                .into_owned(),
        };
        let code = code_of(source).ok_or_else(refused)?;
        let file = File::open(source)?;
        let size = file.metadata()?.len();
        if size == 0 {
            return Err(refused());
        }
        self.add_from(code, file, size)?;
        Ok(code.to_owned())
    }

    fn add_from(&self, code: &str, source: impl Read, size: u64) -> AppResult<()> {
        let folder = self.pin(EXTRA_DIR)?;
        let part = PartFile::open_new(&folder, code)?;
        part.fill(source, size)?;
        let _held = self.files.blocking_write();
        Ok(part.place()?)
    }

    /// Downloads `language` into `tessdata-extra`. `progress` gets each new
    /// whole percent. A failure, a cancel and a dropped call leave no file.
    pub async fn download<D: Download>(
        &self,
        release: &str,
        language: &ListedLanguage,
        transport: &D,
        cancel: &CancellationToken,
        progress: impl FnMut(u32) + Send,
    ) -> OcrDownload {
        let work = self.fetch(release, language, transport, progress);
        tokio::select! {
            biased;
            () = cancel.cancelled() => OcrDownload::of(OcrDownloadStatus::Cancelled),
            result = work => match result {
                Ok(()) => OcrDownload::of(OcrDownloadStatus::Installed),
                Err(failed) => failed,
            },
        }
    }

    async fn fetch<D: Download>(
        &self,
        release: &str,
        language: &ListedLanguage,
        transport: &D,
        progress: impl FnMut(u32) + Send,
    ) -> Result<(), OcrDownload> {
        let url = format!("{DOWNLOAD_BASE}/{release}/{}", language.file);
        let mut body = open(transport, &url).await.map_err(OcrDownload::failed)?;
        let folder = self.pin(EXTRA_DIR).map_err(OcrDownload::disk)?;
        let part = PartFile::open_new(&folder, &language.code).map_err(OcrDownload::disk)?;
        let mut sink = ProgressSink::new(&part.file, language.size, progress);
        let streamed = stream_to(&mut body, &mut sink, language.size).await;
        let disk_error = sink.error.take();
        let hash = streamed.map_err(|failure| match disk_error {
            Some(error) => OcrDownload::disk(error),
            None => OcrDownload::failed(failure),
        })?;
        check_hash(hash, &language.sha256).map_err(OcrDownload::failed)?;
        let _held = self.files.write().await;
        part.place().map_err(OcrDownload::disk)
    }

    /// Deletes the `.part` files that a closed app left. A file that a
    /// download of this app writes now is held open and stays.
    pub fn clear_parts(&self) {
        let Some(data) = &self.data else { return };
        let Ok(data) = PinnedDir::shared_base(data) else {
            return;
        };
        for name in [EXTRA_DIR, MERGED_DIR] {
            if let Err(refused) = clear_parts_in(&data, name) {
                tracing::warn!(target: "ocr", "could not clear {name}: {refused}");
            }
        }
    }

    /// Every row of Settings > Components: the languages of the download
    /// list in its order, then the other installed ones. `downloaded` are the
    /// codes that the app downloaded itself.
    pub fn overview(
        &self,
        list: &Result<LanguageList, String>,
        downloaded: &[String],
    ) -> OcrLanguageOverview {
        let mut installed = self.installed();
        let mut languages = Vec::new();
        for listed in list.iter().flat_map(|list| &list.languages) {
            let position = installed
                .iter()
                .position(|file| file.code.eq_ignore_ascii_case(&listed.code));
            languages.push(match position {
                Some(at) => row(installed.remove(at), Some(listed.name.clone()), downloaded),
                None => OcrLanguageRow {
                    code: listed.code.clone(),
                    name: Some(listed.name.clone()),
                    size: listed.size,
                    source: None,
                },
            });
        }
        languages.extend(
            installed
                .into_iter()
                .map(|file| row(file, None, downloaded)),
        );
        OcrLanguageOverview {
            languages,
            download_error: list.as_ref().err().cloned(),
        }
    }
}

fn row(file: Installed, name: Option<String>, downloaded: &[String]) -> OcrLanguageRow {
    let source = if file.bundled {
        OcrLanguageSource::App
    } else if downloaded.contains(&file.code) {
        OcrLanguageSource::Downloaded
    } else {
        OcrLanguageSource::User
    };
    OcrLanguageRow {
        code: file.code,
        name,
        size: file.size,
        source: Some(source),
    }
}

/// NTFS compares names without case, and so does this.
fn find<'a>(languages: &'a [Installed], code: &str) -> Option<&'a Installed> {
    languages
        .iter()
        .find(|language| language.code.eq_ignore_ascii_case(code))
}

fn run_folder(dir: PathBuf, found: &[Installed], held: OwnedRwLockReadGuard<()>) -> RunFolder {
    let codes: Vec<&str> = found.iter().map(|file| file.code.as_str()).collect();
    RunFolder {
        dir,
        languages: codes.join("+"),
        _held: held,
    }
}

fn is_current_copy(source: &Path, copy: &Path) -> bool {
    let stamp = |path: &Path| -> io::Result<_> {
        let meta = std::fs::metadata(path)?;
        Ok((meta.len(), meta.modified()?))
    };
    matches!((stamp(source), stamp(copy)), (Ok(a), Ok(b)) if a == b)
}

fn clear_parts_in(data: &PinnedDir, name: &str) -> Result<(), Refused> {
    let folder = match data.shared_child(name.as_ref()) {
        Err(refused) if refused.is_missing() => return Ok(()),
        opened => opened?,
    };
    for entry in folder.entries()? {
        let is_part = entry.name.to_string_lossy().ends_with(PART_SUFFIX);
        if is_part && !entry.is_dir && !entry.is_link {
            if let Err(refused) = folder.delete_file(&entry.name) {
                tracing::warn!(target: "ocr", "kept {:?}: {refused}", entry.name);
            }
        }
    }
    Ok(())
}

/// The folder of the files that the setup installs.
fn bundled_dir() -> PathBuf {
    let beside_the_app = std::env::current_exe()
        .ok()
        .and_then(|exe| Some(exe.parent()?.join("resources/tessdata")))
        .filter(|dir| dir.exists());
    beside_the_app.unwrap_or_else(|| {
        std::env::var("CARGO_MANIFEST_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("."))
            .join("resources/tessdata")
    })
}

/// `<code>.traineddata.part`, open and not shared for writing. Dropping it
/// before `place` deletes it.
struct PartFile<'a> {
    folder: &'a PinnedDir,
    name: String,
    file: File,
    placed: bool,
}

impl<'a> PartFile<'a> {
    /// A `.part` file that a crash left is deleted first. One that another
    /// add or download writes now is held open, so this fails.
    fn open_new(folder: &'a PinnedDir, code: &str) -> Result<Self, SaveError> {
        let name = file_name(code);
        let part = format!("{name}.part");
        let file = match folder.create_file(part.as_ref()) {
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                folder
                    .delete_file(part.as_ref())
                    .map_err(|refused| SaveError::from(io::Error::from(refused)))?;
                folder.create_file(part.as_ref())
            }
            created => created,
        }?;
        Ok(Self {
            folder,
            name,
            file,
            placed: false,
        })
    }

    /// Copies `source`, which must have exactly `size` bytes.
    fn fill(&self, mut source: impl Read, size: u64) -> io::Result<()> {
        let copied = io::copy(&mut source, &mut &self.file)?;
        if copied == size {
            return Ok(());
        }
        Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            format!("{copied} / {size} B"),
        ))
    }

    /// Flushes the file to the disk and gives it its final name, in place of
    /// an older file.
    fn place(mut self) -> Result<(), SaveError> {
        self.file.sync_all()?;
        self.folder
            .replace_into(&self.file, self.name.as_ref())
            .map_err(|error| rename_error(error, &self.folder.path().join(&self.name)))?;
        self.placed = true;
        Ok(())
    }
}

impl Drop for PartFile<'_> {
    fn drop(&mut self) {
        if !self.placed {
            let _ = delete_on_close(&self.file);
        }
    }
}

/// Writes to the `.part` file, reports each new whole percent and keeps the
/// cause of a failed write.
struct ProgressSink<'a, P> {
    file: &'a File,
    size: u64,
    written: u64,
    percent: u32,
    progress: P,
    error: Option<SaveError>,
}

impl<'a, P: FnMut(u32)> ProgressSink<'a, P> {
    fn new(file: &'a File, size: u64, progress: P) -> Self {
        Self {
            file,
            size,
            written: 0,
            percent: 0,
            progress,
            error: None,
        }
    }
}

impl<P: FnMut(u32)> Write for ProgressSink<'_, P> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let written = self.file.write(bytes).inspect_err(|error| {
            self.error = Some(
                SaveError::named_cause(error)
                    .unwrap_or_else(|| SaveError::Other(error.to_string())),
            );
        })?;
        self.written += written as u64;
        let percent = (self.written * 100 / self.size.max(1)) as u32;
        if percent != self.percent {
            self.percent = percent;
            (self.progress)(percent);
        }
        Ok(written)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file.flush()
    }
}

/// One language that the app can download.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ListedLanguage {
    pub code: String,
    pub name: String,
    pub file: String,
    pub size: u64,
    pub sha256: String,
}

impl ListedLanguage {
    fn is_valid(&self) -> bool {
        is_language_code(&self.code)
            && self.file == file_name(&self.code)
            && (1..=MAX_LANGUAGE_BYTES).contains(&self.size)
            && self.sha256.len() == 64
            && self
                .sha256
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    }
}

/// `resources/ocr-languages.json`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct LanguageList {
    pub release: String,
    pub languages: Vec<ListedLanguage>,
}

/// The list of this app.
pub fn language_list() -> Result<LanguageList, String> {
    parse_list(LIST_JSON)
}

/// Refuses the whole list when one entry is wrong: a damaged list must not
/// start a download.
fn parse_list(json: &str) -> Result<LanguageList, String> {
    let list: LanguageList = serde_json::from_str(json).map_err(|e| e.to_string())?;
    match list.languages.iter().find(|entry| !entry.is_valid()) {
        Some(entry) => Err(entry.code.clone()),
        None => Ok(list),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum OcrLanguageSource {
    /// The setup installed it.
    App,
    Downloaded,
    User,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct OcrLanguageRow {
    pub code: String,
    /// The own name of the language; none for a code outside the list.
    pub name: Option<String>,
    /// Bytes of the installed file, or of the download.
    pub size: u64,
    /// Where the installed file comes from; none when it is not installed.
    pub source: Option<OcrLanguageSource>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct OcrLanguageOverview {
    pub languages: Vec<OcrLanguageRow>,
    /// Why the app can download no language. The installed ones still work.
    pub download_error: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum OcrDownloadStatus {
    Installed,
    Cancelled,
    /// GitHub does not have the file (HTTP 404), or the list has no such code.
    NotFound,
    /// Offline, another HTTP error or a transfer that stopped.
    DownloadFailed,
    /// Too large, another SHA-256 or an address that is not allowed.
    WrongFile,
    /// `detail` is the cause of `util::atomic_write::SaveError`.
    DiskError,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct OcrDownload {
    pub status: OcrDownloadStatus,
    pub detail: Option<String>,
}

impl OcrDownload {
    pub fn of(status: OcrDownloadStatus) -> Self {
        Self {
            status,
            detail: None,
        }
    }

    fn failed(failure: Failure) -> Self {
        let status = match failure.status {
            UpdateInstallStatus::DownloadFailed if failure.http == Some(404) => {
                OcrDownloadStatus::NotFound
            }
            UpdateInstallStatus::TooLarge
            | UpdateInstallStatus::ChecksumMismatch
            | UpdateInstallStatus::BlockedHost => OcrDownloadStatus::WrongFile,
            _ => OcrDownloadStatus::DownloadFailed,
        };
        tracing::warn!(target: "ocr", "language download failed: {}", failure.detail);
        Self {
            status,
            detail: Some(failure.detail),
        }
    }

    fn disk(error: impl Into<SaveError>) -> Self {
        Self {
            status: OcrDownloadStatus::DiskError,
            detail: Some(error.into().to_string()),
        }
    }
}

#[cfg(test)]
#[path = "ocr_languages_tests.rs"]
mod tests;
