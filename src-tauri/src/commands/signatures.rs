//! The picture library of the user: picture signatures and stamps (plan 062
//! T6.1, plan 177 A5 part S). One folder holds `index.json` and one PNG for
//! each entry.
//!
//! The index names every picture, so it is the truth. Both kinds of file go
//! through `write_replace`, and the order of the writes keeps the two in
//! step: a new picture is on the disk before the index names it, and a
//! picture goes only after the index does not name it any more. An index that
//! cannot be read is an error, and nothing writes over it.
use crate::error::{AppError, AppResult};
use crate::util::atomic_write::{write_replace, SaveError};
use image::{ImageDecoder, ImageFormat, ImageReader};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fmt::Write as _;
use std::io::{Cursor, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Manager};

pub const MAX_SIGNATURE_BYTES: usize = 4 * 1024 * 1024;
pub const MAX_SIGNATURE_DIMENSION: u32 = 4096;

const INDEX_FILE: &str = "index.json";

/// What a picture of the library is for. Each panel lists its own kind.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum SignatureKind {
    /// Also an entry with no `kind`: version 1.1.0 wrote only these.
    #[default]
    Signature,
    Stamp,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct SignatureRecord {
    pub id: String,
    pub name: String,
    pub kind: SignatureKind,
    pub file_path: String,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct SignatureIndex {
    signatures: Vec<SignatureIndexEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct SignatureIndexEntry {
    id: String,
    name: String,
    #[serde(default)]
    kind: SignatureKind,
    width: u32,
    height: u32,
}

/// A picture that comes into the library.
struct NewPicture<'a> {
    png: &'a [u8],
    name: &'a str,
    kind: SignatureKind,
}

fn invalid(detail: impl Into<String>) -> AppError {
    AppError::InvalidArgument {
        detail: detail.into(),
    }
}

fn io_error(detail: impl Into<String>) -> AppError {
    AppError::IoError {
        detail: detail.into(),
    }
}

/// A file of the signature library that could not be read or written. A
/// lock, a full disk or a refused access keeps its cause (plan 177 A1, fix
/// round 2, finding 3); any other error says `what` failed and why.
fn io_failure(what: String, error: &std::io::Error) -> AppError {
    AppError::io_cause(error).unwrap_or_else(|| io_error(format!("{what}: {error}")))
}

fn signature_directory(app: &AppHandle) -> AppResult<PathBuf> {
    app.path()
        .app_data_dir()
        .map(|path| path.join("signatures"))
        .map_err(|error| io_error(format!("could not resolve app data directory: {error}")))
}

fn normalize_name(name: &str) -> AppResult<String> {
    let name = name.trim();
    if name.is_empty() {
        return Err(invalid("signature name must not be empty"));
    }
    Ok(name.to_owned())
}

/// Two commands can run at once, and each one reads the index, changes it and
/// writes it back.
static LIBRARY_LOCK: Mutex<()> = Mutex::new(());

type WriteFile = fn(&Path, &[u8]) -> Result<(), SaveError>;

struct Library {
    directory: PathBuf,
    /// `write_replace`. The tests give a disk that is full.
    write: WriteFile,
    _lock: MutexGuard<'static, ()>,
}

impl Library {
    fn open(directory: PathBuf) -> Self {
        Self::with_writer(directory, write_replace)
    }

    fn with_writer(directory: PathBuf, write: WriteFile) -> Self {
        // A panic of another command leaves whole files, so the lock is fine.
        let _lock = LIBRARY_LOCK.lock().unwrap_or_else(PoisonError::into_inner);
        Self {
            directory,
            write,
            _lock,
        }
    }

    fn index_path(&self) -> PathBuf {
        self.directory.join(INDEX_FILE)
    }

    fn picture_path(&self, id: &str) -> PathBuf {
        self.directory.join(format!("{id}.png"))
    }

    fn load_index(&self) -> AppResult<SignatureIndex> {
        let path = self.index_path();
        let bytes = match std::fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == ErrorKind::NotFound => {
                return Ok(SignatureIndex::default())
            }
            Err(error) => {
                let what = format!("could not read {}", path.display());
                return Err(io_failure(what, &error));
            }
        };
        let index: SignatureIndex =
            serde_json::from_slice(&bytes).map_err(|_| AppError::LibraryDamaged)?;
        // The id is a part of a path that a delete removes.
        let is_sound = index
            .signatures
            .iter()
            .all(|entry| is_library_id(&entry.id));
        is_sound.then_some(index).ok_or(AppError::LibraryDamaged)
    }

    fn save_index(&self, index: &SignatureIndex) -> AppResult<()> {
        let bytes = serde_json::to_vec_pretty(index)
            .map_err(|error| io_error(format!("could not encode signature index: {error}")))?;
        Ok((self.write)(&self.index_path(), &bytes)?)
    }

    fn record(&self, entry: &SignatureIndexEntry) -> SignatureRecord {
        SignatureRecord {
            id: entry.id.clone(),
            name: entry.name.clone(),
            kind: entry.kind,
            file_path: self.picture_path(&entry.id).to_string_lossy().into_owned(),
            width: entry.width,
            height: entry.height,
        }
    }

    fn list(&self) -> AppResult<Vec<SignatureRecord>> {
        let index = self.load_index()?;
        Ok(index
            .signatures
            .iter()
            .map(|entry| self.record(entry))
            .collect())
    }

    /// Stores `picture`. The same picture of the same kind is there once: the
    /// answer is then the entry that exists, with the name that it has.
    fn add(&self, picture: &NewPicture) -> AppResult<SignatureRecord> {
        let name = normalize_name(picture.name)?;
        let (width, height) = validate_png(picture.png)?;
        let mut index = self.load_index()?;
        if let Some(entry) = self.stored(&index, picture) {
            return Ok(self.record(entry));
        }
        std::fs::create_dir_all(&self.directory).map_err(|error| {
            let what = format!(
                "could not create signature directory {}",
                self.directory.display()
            );
            io_failure(what, &error)
        })?;

        let id = self.free_id(picture.png);
        let path = self.picture_path(&id);
        (self.write)(&path, picture.png)?;
        let entry = SignatureIndexEntry {
            id,
            name,
            kind: picture.kind,
            width,
            height,
        };
        index.signatures.insert(0, entry.clone());
        if let Err(error) = self.save_index(&index) {
            let _ = std::fs::remove_file(path);
            return Err(error);
        }
        Ok(self.record(&entry))
    }

    /// The entry whose file holds the bytes of `picture` now. An entry whose
    /// file is gone or changed does not count.
    fn stored<'a>(
        &self,
        index: &'a SignatureIndex,
        picture: &NewPicture,
    ) -> Option<&'a SignatureIndexEntry> {
        let hash = short_hash(picture.png);
        index.signatures.iter().find(|entry| {
            entry.kind == picture.kind
                && entry.id.contains(&hash)
                && std::fs::read(self.picture_path(&entry.id))
                    .is_ok_and(|bytes| bytes == picture.png)
        })
    }

    fn free_id(&self, bytes: &[u8]) -> String {
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        let base_id = format!("{timestamp}-{}", short_hash(bytes));
        let mut id = base_id.clone();
        let mut suffix = 2;
        while self.picture_path(&id).exists() {
            id = format!("{base_id}-{suffix}");
            suffix += 1;
        }
        id
    }

    fn import(&self, path: &Path, kind: SignatureKind) -> AppResult<SignatureRecord> {
        if !path
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| extension.eq_ignore_ascii_case("png"))
        {
            return Err(invalid("signature import accepts PNG files only"));
        }
        let png = std::fs::read(path)
            .map_err(|error| io_failure(format!("could not read {}", path.display()), &error))?;
        let name = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or("Signature");
        self.add(&NewPicture {
            png: &png,
            name,
            kind,
        })
    }

    fn rename(&self, id: &str, name: &str) -> AppResult<SignatureRecord> {
        let name = normalize_name(name)?;
        let mut index = self.load_index()?;
        let entry = index
            .signatures
            .iter_mut()
            .find(|entry| entry.id == id)
            .ok_or_else(|| invalid("signature was not found"))?;
        entry.name = name;
        let updated = entry.clone();
        self.save_index(&index)?;
        Ok(self.record(&updated))
    }

    /// Takes the entry out of the index and then removes its picture. When
    /// Windows keeps the picture, the entry comes back: the user sees that
    /// the picture is still there and can try again.
    fn delete(&self, id: &str) -> AppResult<()> {
        let before = self.load_index()?;
        let mut index = before.clone();
        index.signatures.retain(|entry| entry.id != id);
        if index.signatures.len() == before.signatures.len() {
            return Err(invalid("signature was not found"));
        }
        self.save_index(&index)?;
        let path = self.picture_path(id);
        match std::fs::remove_file(&path) {
            Err(error) if error.kind() != ErrorKind::NotFound => {
                let what = format!("could not delete {}", path.display());
                self.save_index(&before)?;
                Err(io_failure(what, &error))
            }
            _ => Ok(()),
        }
    }
}

/// The form of the ids that `free_id` makes: digits, hex and dashes.
fn is_library_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
}

/// Reads the size from the header first, so a small file that claims a huge
/// picture is refused before the decoder takes memory for it.
fn validate_png(bytes: &[u8]) -> AppResult<(u32, u32)> {
    if bytes.len() > MAX_SIGNATURE_BYTES {
        return Err(invalid(format!(
            "signature PNG exceeds the {MAX_SIGNATURE_BYTES} byte limit"
        )));
    }
    let not_decoded =
        |error: image::ImageError| invalid(format!("signature PNG could not be decoded: {error}"));
    let decoder = ImageReader::with_format(Cursor::new(bytes), ImageFormat::Png)
        .into_decoder()
        .map_err(not_decoded)?;
    let (width, height) = decoder.dimensions();
    if width > MAX_SIGNATURE_DIMENSION || height > MAX_SIGNATURE_DIMENSION {
        return Err(invalid(format!(
            "signature PNG exceeds {MAX_SIGNATURE_DIMENSION} x {MAX_SIGNATURE_DIMENSION} pixels"
        )));
    }
    image::DynamicImage::from_decoder(decoder).map_err(not_decoded)?;
    Ok((width, height))
}

/// The first 8 bytes of the SHA-256, in hex.
fn short_hash(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut hash = String::with_capacity(16);
    for byte in &digest[..8] {
        let _ = write!(hash, "{byte:02x}");
    }
    hash
}

fn library(app: &AppHandle) -> AppResult<Library> {
    Ok(Library::open(signature_directory(app)?))
}

#[tauri::command]
#[specta::specta]
pub fn signature_list(app: AppHandle) -> AppResult<Vec<SignatureRecord>> {
    library(&app)?.list()
}

#[tauri::command]
#[specta::specta]
pub fn signature_import(
    app: AppHandle,
    path: String,
    kind: SignatureKind,
) -> AppResult<SignatureRecord> {
    library(&app)?.import(Path::new(&path), kind)
}

#[tauri::command]
#[specta::specta]
pub fn signature_create_from_png_bytes(
    app: AppHandle,
    bytes: Vec<u8>,
    name: String,
    kind: SignatureKind,
) -> AppResult<SignatureRecord> {
    library(&app)?.add(&NewPicture {
        png: &bytes,
        name: &name,
        kind,
    })
}

#[tauri::command]
#[specta::specta]
pub fn signature_rename(app: AppHandle, id: String, name: String) -> AppResult<SignatureRecord> {
    library(&app)?.rename(&id, &name)
}

#[tauri::command]
#[specta::specta]
pub fn signature_delete(app: AppHandle, id: String) -> AppResult<()> {
    library(&app)?.delete(&id)
}

#[cfg(test)]
#[path = "signatures_tests.rs"]
mod tests;
