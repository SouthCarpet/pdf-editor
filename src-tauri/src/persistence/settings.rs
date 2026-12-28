//! `settings.json`, the settings that the backend reads.
//!
//! The setters read the file, change only their own key and write the file
//! back with every other key as it was, also a key that this version does
//! not know. One lock (`SETTINGS_LOCK`) covers the whole read, change and
//! write, and the write is an atomic replace (`atomic_write`). A file that
//! does not read as settings (damaged, or Windows refuses the read) is never
//! written.
use crate::error::Reason;
use crate::util::atomic_write::write_replace;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    Light,
    Dark,
    #[default]
    System,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub theme: Theme,
    pub default_compress_preset: String,
    pub default_ocr_language: String,
    /// The answer to the update-check question. `None`: the user has not
    /// answered yet, and the key is not in the file. Read it through
    /// `update_check_effective`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub update_check_enabled: Option<bool>,
    /// "Skip this version" of the update notice (`X.Y.Z`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub skipped_version: Option<String>,
    /// "Don't show again" of the update notice. The check still runs.
    pub update_notice_hidden: bool,
    /// The language that the setup stored for the first start. The UI reads it
    /// through `start_language` and keeps the user's choice itself.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start_language: Option<String>,
    /// The OCR languages that the app downloaded itself. Settings names
    /// another added file "Added by you".
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub downloaded_ocr_languages: Vec<String>,
    pub log_level: String,
    pub max_recent_files: u32,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: Theme::System,
            default_compress_preset: "recommended".into(),
            default_ocr_language: "eng".into(),
            update_check_enabled: None,
            skipped_version: None,
            update_notice_hidden: false,
            start_language: None,
            downloaded_ocr_languages: Vec::new(),
            log_level: "info".into(),
            max_recent_files: 20,
        }
    }
}

/// The codes of `start_language`: the ten languages of version 1.2.0. The
/// setup offers the same list in the same order (`packaging/pdf-editor.iss`,
/// `AddStartLanguageBox`; `tests/install_contract_test.rs` compares them).
pub const START_LANGUAGES: [&str; 10] = [
    "en-GB", "en-US", "sk", "cs", "fr", "de", "it", "pl", "es", "pt",
];

/// `start_language` when it is one of the ten codes. A missing or damaged file
/// has none. This read never writes.
pub async fn start_language(path: &Path) -> Option<String> {
    let code = load_settings(path).await.ok()?.start_language?;
    START_LANGUAGES.contains(&code.as_str()).then_some(code)
}

/// The update check is on until the user turns it off (spec 6.3).
pub fn update_check_effective(settings: &AppSettings) -> bool {
    settings.update_check_enabled.unwrap_or(true)
}

/// What the update check and the update notice need to know.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct UpdatePrefs {
    /// The effective value: a request may leave the app.
    pub enabled: bool,
    /// The user has answered the first-start line. Also true for a file that
    /// cannot be used: `enabled` is then false and no line shows.
    pub answered: bool,
    pub skipped_version: Option<String>,
    pub notice_hidden: bool,
}

impl UpdatePrefs {
    fn of(settings: AppSettings) -> Self {
        Self {
            enabled: update_check_effective(&settings),
            answered: settings.update_check_enabled.is_some(),
            skipped_version: settings.skipped_version,
            notice_hidden: settings.update_notice_hidden,
        }
    }

    fn of_unusable_file() -> Self {
        Self {
            enabled: false,
            answered: true,
            skipped_version: None,
            notice_hidden: false,
        }
    }
}

type JsonObject = Map<String, Value>;

/// Held from the read to the end of the write.
static SETTINGS_LOCK: Mutex<()> = Mutex::new(());

/// The stored keys; none for a missing file. Any other read error, text that
/// is no JSON object and a value of the wrong type are errors.
fn read_stored(path: &Path) -> Result<JsonObject> {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(JsonObject::new()),
        Err(error) => return Err(error).with_context(|| format!("read {}", path.display())),
    };
    let stored: JsonObject = serde_json::from_slice(&bytes).context(Reason::SettingsDamaged)?;
    typed(&stored)?;
    Ok(stored)
}

fn typed(stored: &JsonObject) -> Result<AppSettings> {
    serde_json::from_value(Value::Object(stored.clone())).context(Reason::SettingsDamaged)
}

fn write_stored(path: &Path, settings: &impl Serialize) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).ok();
    }
    let json = serde_json::to_vec_pretty(settings).context("serialize settings")?;
    write_replace(path, &json).with_context(|| format!("write {}", path.display()))
}

/// Reads the file, applies `edit` and writes the file when a key changed.
/// The whole step runs on one blocking thread under the lock, so a caller
/// that goes away cannot leave it half done.
async fn change(
    path: &Path,
    edit: impl FnOnce(&mut JsonObject) + Send + 'static,
) -> Result<AppSettings> {
    let path: PathBuf = path.to_path_buf();
    tokio::task::spawn_blocking(move || {
        let _held = SETTINGS_LOCK.lock().unwrap_or_else(PoisonError::into_inner);
        let stored = read_stored(&path)?;
        let mut next = stored.clone();
        drop_privacy_strict(&mut next);
        edit(&mut next);
        if next != stored {
            write_stored(&path, &next)?;
        }
        typed(&next)
    })
    .await
    .context("settings task")?
}

pub async fn load_settings(path: &Path) -> Result<AppSettings> {
    let path = path.to_path_buf();
    tokio::task::spawn_blocking(move || typed(&read_stored(&path)?))
        .await
        .context("settings task")?
}

/// Writes the whole file from `settings`. The setters below keep keys that
/// this version does not know; this function does not.
pub async fn save_settings(path: &Path, settings: &AppSettings) -> Result<()> {
    let (path, settings) = (path.to_path_buf(), settings.clone());
    tokio::task::spawn_blocking(move || {
        let _held = SETTINGS_LOCK.lock().unwrap_or_else(PoisonError::into_inner);
        write_stored(&path, &settings)
    })
    .await
    .context("settings task")?
}

/// Plan 119 removed the "strict privacy" switch: it never blocked a
/// request, and the update consent is the only network control. A stored
/// `privacy_strict: true` turns the consent off once; the key is then
/// dropped, so a later consent change stands.
fn drop_privacy_strict(stored: &mut JsonObject) {
    if stored.remove("privacy_strict") == Some(Value::Bool(true)) {
        stored.insert("update_check_enabled".into(), false.into());
    }
}

/// The update settings as the app uses them. A missing file and a file with
/// no answer are on and not answered; a file that cannot be read, parsed or
/// migrated counts as off, so a broken settings file never lets a request
/// through.
pub async fn update_prefs(path: &Path) -> UpdatePrefs {
    change(path, |_| {})
        .await
        .map_or_else(|_| UpdatePrefs::of_unusable_file(), UpdatePrefs::of)
}

/// The effective update-check consent, the gate of every request.
pub async fn update_check_enabled(path: &Path) -> bool {
    update_prefs(path).await.enabled
}

/// Stores the answer to the update-check question.
pub async fn set_update_check_enabled(path: &Path, enabled: bool) -> Result<()> {
    set_key(path, "update_check_enabled", Some(enabled.into())).await
}

/// Stores the version that the update notice skips; `None` skips nothing.
pub async fn set_skipped_version(path: &Path, version: Option<String>) -> Result<()> {
    set_key(path, "skipped_version", version.map(Value::from)).await
}

/// Hides the update notice for good, or shows it again.
pub async fn set_update_notice_hidden(path: &Path, hidden: bool) -> Result<()> {
    set_key(path, "update_notice_hidden", Some(hidden.into())).await
}

/// The OCR languages that the app downloaded; none for a file that cannot be
/// used.
pub async fn downloaded_ocr_languages(path: &Path) -> Vec<String> {
    load_settings(path)
        .await
        .map(|settings| settings.downloaded_ocr_languages)
        .unwrap_or_default()
}

/// Stores that the file of `code` comes from a download, or from the user.
pub async fn set_ocr_language_downloaded(path: &Path, code: &str, downloaded: bool) -> Result<()> {
    const KEY: &str = "downloaded_ocr_languages";
    let code = Value::from(code);
    change(path, move |stored| {
        let mut codes = match stored.remove(KEY) {
            Some(Value::Array(codes)) => codes,
            _ => Vec::new(),
        };
        codes.retain(|stored| *stored != code);
        if downloaded {
            codes.push(code);
        }
        if !codes.is_empty() {
            stored.insert(KEY.into(), codes.into());
        }
    })
    .await
    .map(|_| ())
}

/// Stores one key, or removes it, and keeps every other key.
async fn set_key(path: &Path, key: &'static str, value: Option<Value>) -> Result<()> {
    change(path, move |stored| {
        match value {
            Some(value) => stored.insert(key.into(), value),
            None => stored.remove(key),
        };
    })
    .await
    .map(|_| ())
}
