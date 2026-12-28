# Install contract

Plan 119 replaces the per-machine MSI with a per-user Inno Setup 6 setup.
This page lists what the old MSI installed, where PDF Editor keeps its data,
what the new setup installs, and how the setup and the app find an earlier
install. Owner decisions (2026-10-12): the setup detects an old MSI and
stops with a message to uninstall it first (no automatic migration, no
administrator rights); the setup EXE is unsigned and ships with SHA-256
sums.

## Old MSI (plan 047, `src-tauri/windows/main.wxs`)

| Item | Value |
|---|---|
| Product name | `PDF Editor` |
| UpgradeCode | `{7C8D4E2A-9B1F-4D3A-8A6B-1E2F3C4D5E6F}` (`tauri.conf.json` `bundle.windows.wix.upgradeCode`) |
| Packed UpgradeCode | `A2E4D8C7F1B9A3D4A8B6E1F2C3D4E5F6` |
| ProductCode | New for every build (`Id="*"`) |
| Scope | Per-machine (`InstallScope="perMachine"`), needs administrator rights |
| Install path | `%ProgramFiles%\PDF Editor\` (the wizard lets the user choose another folder) |
| Uninstall entry | `HKLM\Software\Microsoft\Windows\CurrentVersion\Uninstall\{ProductCode}` |
| Uninstall keeps | Every user data store below. The MSI removes only its own files, shortcuts and registry values. |

Every MSI built since 2026-08-17 carries the fixed UpgradeCode. The earlier
WiX 4 template never produced a working MSI (`main.wxs` header).

## File associations

The MSI and the setup write the same per-user keys:

| Extension | Key | Behaviour |
|---|---|---|
| `.pdf` | `HKCU\Software\Classes\.pdf\OpenWithProgids` value `PdfEditor.pdf.1` | "Open with" entry only. The setup never claims `.pdf` as the default and has no task for it; the user's default PDF app does not change |
| `.pdf-pipeline` | `HKCU\Software\Classes\.pdf-pipeline` = `PdfEditor.pipeline.1` | Owned |
| `.pdf-project` | `HKCU\Software\Classes\.pdf-project` = `PdfEditor.project.1` | Owned |

Each ProgId has `shell\open\command` = `"<install dir>\pdf-editor.exe" "%1"`.

## User data

The app creates these stores at first use. The setup writes one of them: a
first install creates `settings.json` when it does not exist (see "Settings
file of a first install"). An update, a reinstall and an MSI uninstall keep
all of them.

| Store | Path | Owner |
|---|---|---|
| Backend settings | `%APPDATA%\PdfEditor\PdfEditor\data\settings.json` | `util/paths.rs` `settings_path` (`directories::ProjectDirs::from("com", "PdfEditor", "PdfEditor")`) |
| Database | `%APPDATA%\PdfEditor\PdfEditor\data\app.db` (SQLite WAL: also `app.db-wal`, `app.db-shm`). Tables: recent files, projects, project files and pipelines, pipeline presets, autosave (the recovery record of each document with unsaved work: the pending annotations and typed form values and, after a save, the optional fields `savedPath`, `stamp` (size and time of that file), `basePath` (its base copy) and `timedAt` (time of the last automatic save)), last session, jobs history, OCR hOCR cache | `util/paths.rs` `db_path`; the record: `src/lib/recoveryRecord.ts` |
| Projects | `%APPDATA%\PdfEditor\PdfEditor\data\projects\` | `util/paths.rs` `projects_dir` |
| Pipeline presets | `%APPDATA%\PdfEditor\PdfEditor\data\pipeline-presets\` | `util/paths.rs` `pipeline_presets_dir` |
| Added and downloaded OCR languages | `%APPDATA%\PdfEditor\PdfEditor\data\tessdata-extra\`: `<code>.traineddata`, and `<code>.traineddata.part` while the app writes one | `services/ocr_languages.rs` |
| Merged OCR languages | `%APPDATA%\PdfEditor\PdfEditor\data\tessdata-merged\`: copies, only after an OCR run whose languages are partly in the program folder and partly in `tessdata-extra` (see "OCR languages") | `services/ocr_languages.rs` |
| Thumbnail cache | `%APPDATA%\PdfEditor\PdfEditor\data\thumbnails\`: the page images of Print, `<24 hex digits>.png`. The name comes from the SHA-256 of the file content, the page, the resolution and the version of the drawing (since 1.2.0: the fields of a form have their text), so a file that changed gets a new image and an image of earlier content is never shown. The app does not delete these files | `commands/render.rs` (`render_cached`) |
| Logs | `%APPDATA%\PdfEditor\PdfEditor\data\logs\`: daily `pdf-editor.<date>.log` (7 kept), crash files `<timestamp>.<kind>.txt` | `util/logging.rs`, `util/crash_logger.rs` |
| Signatures | `%APPDATA%\com.pdfeditor.app\signatures\` (Tauri `app_data_dir`, from the identifier `com.pdfeditor.app`) | `commands/signatures.rs` |
| WebView data | `%LOCALAPPDATA%\com.pdfeditor.app\EBWebView\` (WebView2 profile) | Tauri / WebView2 |
| Frontend stores (in the WebView localStorage) | `pdf-editor-app` (theme, language, save folder, zoom, open-last, recovery interval `autosaveIntervalSec`, minutes of the automatic save into the file `autosaveToFileIntervalMin` with 0 for Off, the languages of the last OCR of an open document `ocrLanguage`), `pdf-editor-prefill`, `pdf-editor.fontUses` (how often you chose each font; the first choice deletes `pdf-editor.recentFonts` of 1.1.0), `pdf-editor.recentColors.<tool>`, `theme`, `onboarded`, `i18nextLng` (a copy of the chosen language) | `src/stores/appStore.ts`, `src/stores/prefillStore.ts`, `src/lib/fontUses.ts`, `src/lib/recentColors.ts`, `src/components/ThemeProvider.tsx`, `src/components/Onboarding.tsx`, `src/i18n/index.ts` |
| Tool work files | `%APPDATA%\PdfEditor\PdfEditor\data\work\`: `<label>-<uuid>.pdf` files of the toolbar Save, Organize, Edit -> Text, Scanned text and OCR of an open document, and `<label>-<uuid>\` subfolders where an external program (Ghostscript, qpdf, MuPDF, Tesseract, LibreOffice), Split, Optimize, OCR (page images), Crop auto-detect, Find fields, Compare, Print (a page image before it goes into the cache) and each pipeline run write before the result goes to the target. Each run deletes its own files, with two exceptions that the app shows after the run: `compare-<uuid>\` (the images of Compare) and `pipeline-result-<uuid>\` (the result of a pipeline that does not end with a **Save** step). A file or subfolder that a delete cannot remove is logged and named in `.retry-delete`, and the user gets a short note. At each start the app tries the entries of `.retry-delete` again, whatever their age, and deletes every other entry older than 24 hours; an entry that a program still holds stays for a later start. The app never follows a link when it lists, reads, copies or deletes here: an entry that is a link stays, `.retry-delete` is read and written through the folder handle as a plain file and is skipped when it is a link or has a second hard link, and a `work` folder that is itself a link is not used. The PDF code and the external programs open their work files by path, in a run folder that the app holds open | `util/paths.rs` `work_dir`, `util/work_dir.rs` (`work_file_path_in`, `delete_work_files_in`, `clear_work_dir_in`, `WorkFolder`), `util/pinned_dir.rs`, `commands/workspace.rs` (the commands) |
| Base copies | `%APPDATA%\PdfEditor\PdfEditor\data\base-copies\base-<uuid>.pdf`: a full copy of a document that you saved, made by the first automatic save after it and used for undo and for the next saves. One for each open document at most, and one more for each watermark that Undo can take back (it goes with that step). The app deletes it at the next manual save, at **Continue without saving**, at the close of the tab and at its own exit (the last window closes, or the app exits to start an update). A recovery record can name it; then it stays until the user restores or discards that work. At each start and at each exit the app deletes the copies that no recovery record names, and none when it cannot read the records. The exit waits at most 2 seconds for this. After a crash, an end in the Task Manager, a power cut or a Windows shutdown that ends the process, the next start does it. A `base-copies` folder that is a link is not used | `util/paths.rs` `base_copies_dir`, `util/base_copies.rs`, `commands/timed_save.rs` |
| Save temporary files | `.<file name>.<8 hex digits>.tmp` next to the target of every write into a place the user chose, only while the write runs; deleted when the write fails. A crash during the write, or a delete that Windows refuses after a failed write, can leave one | `util/atomic_write.rs` (`save_pdf`, `write_replace`, `copy_replace`, `replace_known`: the same replace, refused when the target is not the file of the last save) |
| Temporary files | The app puts no copy of your document into `%TEMP%`: Compare and the pipeline use the tool work folder above (the **Save** and **Convert** steps of a pipeline copy the result to the output folder with `copy_replace`). Two things are still there: the public word list of password recovery (`recovery-top-1k-<uuid>.txt`, one file for each dictionary run with the built-in list; it holds no user data and the app does not delete it), and the scratch files that an external program makes for itself while it runs (the app passes `TEMP` and `TMP` to Ghostscript, qpdf, MuPDF and Tesseract; Ghostscript needs them) | `src/components/recovery/RecoveryWizard.tsx`, `sidecars/manager.rs` |
| Update downloads | `%LOCALAPPDATA%\PDF Editor\updates\pdf-editor-update-<random>\` (see "Update download and start" and "Cleanup of old downloads"). Version 1.1.0 used `%TEMP%\pdf-editor-update-<random>\` | `util/paths.rs` `updates_dir`, `commands/update.rs` |

Keys of `settings.json` for the update check and the setup
(`src-tauri/src/persistence/settings.rs`):

- `update_check_enabled`: the stored answer to the update check and the only
  network control. No key means that the user has not answered: the check
  counts as on, the first-start line shows, and no automatic check runs
  until the answer. A saved `true` or `false` stays as it is.
- `skipped_version`: the `X.Y.Z` of **Skip this version**.
- `update_notice_hidden`: `true` after **Don't show again**. The check still
  runs.
- `start_language`: the language that the user chose in the setup, one of
  `en-GB`, `en-US`, `sk`, `cs`, `fr`, `de`, `it`, `pl`, `es`, `pt`. The app
  reads it on a start with no stored language choice and never writes it. A
  stored choice always wins. A code with no language files in this build
  opens English (UK), and another value counts as absent.

The app never overwrites a `settings.json` it cannot parse; it reads it as
"checks off" and shows the write error. A change of one key keeps every
other key, also an unknown one.

The "Strict privacy mode" switch and its keys are gone (plan 119): the
switch never blocked a request. Migration: when `settings.json` still holds
`privacy_strict: true`, the app sets `update_check_enabled` to `false` once
and drops the key; `privacy_strict: false` is only dropped. The frontend
drops `privacyStrict` from `pdf-editor-app` the next time it stores that
blob.

## Runtime payload

`packaging/payload.json` lists all 80 files, with the same layout as the MSI
(`tauri.conf.json` `bundle.externalBin` and `bundle.resources`):

| Kind | Count | Source | Installed to |
|---|---|---|---|
| Application | 1 | `src-tauri/target/release/pdf-editor.exe` | `{app}\pdf-editor.exe` |
| Sidecars | 5 | `src-tauri/sidecars/<name>-x86_64-pc-windows-msvc.exe` | `{app}\qpdf.exe`, `gswin64c.exe`, `mutool.exe`, `tesseract.exe`, `pdfcrack.exe` |
| Sidecar DLLs | 61 | `src-tauri/sidecars/*.dll` | `{app}\sidecars\` (`SidecarManager` puts this folder on the child `PATH`) |
| Tesseract data | 5 | `src-tauri/resources/tessdata/` (ces, deu, eng, pol, slk) | `{app}\resources\tessdata\`. `eng` always; `ces`, `deu`, `pol` and `slk` only with their task (key `task` in `payload.json`) |
| RapidOCR | 7 | `src-tauri/resources/ocr/` (2 ONNX models, `onnxruntime.dll`, dictionary, 2 licences, provenance note) | `{app}\resources\ocr\` |
| Font licence | 1 | `src/assets/fonts/fira-sans/OFL.txt` (SIL OFL 1.1 of Fira Sans, whose four TTF files sit inside the app) | `{app}\resources\licenses\FiraSans-OFL.txt` |

`{app}` is `%LOCALAPPDATA%\Programs\PDF Editor`.

- **PDFium:** not needed. No code loads it (`git grep -i pdfium` finds no
  use in `src-tauri` or `scripts`). Rendering uses MuPDF (`mutool`).
- **LibreOffice:** not bundled (owner decision, ledger 9482). See
  "LibreOffice" below.
- **WebView2:** the setup checks the registry (`pv` under
  `EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}`). When it is
  missing, the first install shows the task `webview2`, which downloads and
  runs the Microsoft bootstrapper. A silent setup without WebView2 stops
  before it copies files. An interactive update without WebView2 installs
  the files and names the download page on the last page.
- **Visual C++ runtime:** the sidecar DLL set carries its own
  `vcruntime140*.dll` and `msvcp140*.dll` in `{app}\sidecars\`.

Third-party licence inventory: [THIRD-PARTY-NOTICES.md](../THIRD-PARTY-NOTICES.md).
The inventory is repository documentation; it adds no installer payload files.
The payload already includes the two OCR licence texts listed above. Every
DLL row names its licence; four rows have no identified exact build, and the
eight Visual C++ runtime DLLs ship unmodified as qpdf's Windows archive ships
them (THIRD-PARTY-NOTICES, "Sidecar DLL inventory").

## Per-user setup (`packaging/pdf-editor.iss`)

| Item | Value |
|---|---|
| AppId | `{77A403B7-BE43-4976-BB7B-4C0CE4E8D7CA}` (fixed; never change it) |
| Install path | `%LOCALAPPDATA%\Programs\PDF Editor` (no folder page) |
| Rights | `PrivilegesRequired=lowest`; no administrator rights |
| Uninstall entry | `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\{77A403B7-BE43-4976-BB7B-4C0CE4E8D7CA}_is1` |
| File name | `pdf-editor-setup-X.Y.Z.exe`, plus a `SHA256SUMS.txt` line |
| Signature | None (unsigned EXE). Compare the SHA-256 sum. |
| Language of the setup | English only, no language dialog |
| Windows | 10 and 11, 64-bit (`MinVersion=10.0`, `ArchitecturesAllowed=x64compatible`) |

Behaviour when the setup starts:

1. **Old MSI found:** the setup shows the installed version, location and
   product code, tells the user to uninstall PDF Editor in Windows Settings
   first and says that the data stay. It then exits without changes. A
   silent setup exits with the same result and only logs it.
2. **Earlier setup install found** (the same AppId): update, reinstall or
   downgrade. The setup shows no tasks page. The Ready page names the
   installed version and the folder, and the new version when it differs; Cancel there changes
   nothing. A silent setup updates and reinstalls, and refuses a downgrade.
3. **First install:** the tasks page (next section).
4. After the files are installed, only on a first install: the settings
   file, then the task `webview2`, then the task `libreoffice`. A failure
   goes to the last page and the setup log, and never stops the install.
5. **Start of PDF Editor:** exactly once. An interactive setup offers it on
   the last page (first `[Run]` entry, `postinstall nowait skipifsilent`). A
   silent update starts it without a question (second `[Run]` entry,
   `nowait`, check `SilentUpdateLaunch`). A silent first install starts
   nothing. No start happens without WebView2.

The install flow shows no message box, with one exception: the stop for the
old MSI. The uninstaller still asks its two questions.

### Tasks page

Only an interactive first install shows it. Every task is ticked.

| Task | What it does | Shown |
|---|---|---|
| `desktopicon` | Desktop shortcut | Always |
| `startmenu` | Start menu entry | Always |
| `ocr\slk`, `ocr\ces`, `ocr\deu`, `ocr\pol` | The `.traineddata` file of the language. English has no task: it is always installed | Always |
| `libreoffice` | Installs LibreOffice (see "LibreOffice") | LibreOffice is missing |
| `webview2` | Installs the WebView2 Runtime | WebView2 is missing |

Below the tasks, the list **Language of PDF Editor** has the ten codes of
`start_language`. The default is the Windows language when it is in the
list, else `en-GB`.

An update keeps the tasks of the earlier setup (`UsePreviousTasks`). A task
that the earlier setup did not know counts as ticked. So an update from
1.1.0 keeps your choice about the desktop shortcut, the Start menu entry and
all OCR languages. The tasks `libreoffice` and `webview2` do not exist on an
update and in a silent setup.

A silent first install takes the defaults: desktop shortcut, Start menu
entry, all OCR languages, the Windows language as the start language, no
LibreOffice.

### Settings file of a first install

The setup writes
`%APPDATA%\PdfEditor\PdfEditor\data\settings.json` with exactly
`{"start_language":"<code>"}` (UTF-8, no byte order mark). It writes only on
a first install and only when the file does not exist. It writes
`settings.json.setup` first and renames it; the rename never replaces a
file. When a step fails, the setup deletes that draft and goes on, and the
log says so. An update, a reinstall and a downgrade never touch the file.

The uninstaller removes the program files (also the OCR files of the tasks),
the shortcuts and the file association keys. LibreOffice and WebView2 stay:
they are programs of their own. It never claims or changes the default `.pdf` app. User
data: see "Uninstall choices" below.

## Uninstall choices

An interactive uninstall asks two questions; both default to No:

| Question | Part passed to `pdf-editor.exe --remove-user-data` | What goes |
|---|---|---|
| Remove your PDF Editor data too? | `app-data` | In `%APPDATA%\PdfEditor\PdfEditor\data`: the files `settings.json`, `app.db`, `app.db-wal`, `app.db-shm`. In its folders only the files the app names: `projects\*.pdf-project`, `pipeline-presets\*.pdf-pipeline`, `*.traineddata` and `*.traineddata.part` in `tessdata-extra` and `tessdata-merged`, `thumbnails\<24 hex digits>.png`, `logs\pdf-editor.YYYY-MM-DD.log` and `logs\YYYY-MM-DD_HH-MM-SS.panic.txt` / `.crash.txt`, `base-copies\base-<uuid>.pdf`. The WebView2 profile `%LOCALAPPDATA%\com.pdfeditor.app\EBWebView` as a whole (it holds the frontend stores above). In `%LOCALAPPDATA%\PDF Editor\updates`: the downloaded setups and `SHA256SUMS.txt`, of any age, also in the `pdf-editor-update-*` folders. |
| Remove your saved signatures too? | `signatures` | In `%APPDATA%\com.pdfeditor.app\signatures`: `index.json` and the `*.png` pictures of the signatures and stamps |

Rules (`src-tauri/src/util/uninstall_data.rs`, tests in
`uninstall_data_tests.rs` over an isolated tree):

- The delete set comes only from fixed names in `uninstall_data.rs`
  (`APP_DATA_FILES`, `APP_DATA_STORES`, `WEBVIEW_DIR`, `SIGNATURES_DIR`,
  `SIGNATURE_INDEX`). No setting and no argument can make it larger.
- A `*.pdf` file is never deleted, also inside the listed folders. One
  exception: `base-<uuid>.pdf` in `base-copies`, which the app makes itself.
  Exported PDFs saved anywhere else are never touched.
- Every file outside the list stays, also an unknown file (for example
  `notes.txt` or `photo.jpg`) inside a listed folder, and every subfolder
  of `projects`, `pipeline-presets`, `tessdata-extra`, `tessdata-merged`,
  `thumbnails`, `logs`, `base-copies`
  and `signatures`. A folder that still holds anything stays; empty folders
  up to (not including) `%APPDATA%` and `%LOCALAPPDATA%` go.
- Exception: `EBWebView` goes as a whole except `*.pdf` files, also files
  that another program put there. Its subfolders go when they are empty.
- A read-only app file is deleted.
- Handles (`src-tauri/src/util/pinned_dir.rs`): every check reads an open
  handle, and every deletion goes through a handle; no path is checked and
  then used again.
  - Pin: before it deletes anything, the app opens every folder of the
    part and every folder between it and `%APPDATA%` / `%LOCALAPPDATA%`
    (`CreateFileW` with `FILE_FLAG_BACKUP_SEMANTICS |
    FILE_FLAG_OPEN_REPARSE_POINT`, share mode read only: no
    `FILE_SHARE_WRITE`, no `FILE_SHARE_DELETE`). On each handle it checks that the folder is a
    folder and not a reparse point (`GetFileInformationByHandleEx`,
    `FileAttributeTagInfo`) and that its real path
    (`GetFinalPathNameByHandleW`) is the expected path. The handles stay
    open until the part ends. While they are open, Windows refuses to
    rename these folders and (NTFS) any folder above them, and refuses a
    second open of them with write access (sharing violation, os error 32),
    so none of them can be swapped for a link, in place or by rename; tests
    prove this with a rename and a write open between the pin and the
    deletion.
  - Refusal: when one of these folders is a reparse point (junction,
    symbolic link, mount point), its real path is not the expected path, or
    Windows does not open it, the whole part is refused: nothing in it is
    deleted and the exit code is 3. The other part still runs.
  - Walk: a subfolder of `EBWebView` is pinned the same way when the walk
    enters it. A file is opened with `DELETE` access and
    `FILE_FLAG_OPEN_REPARSE_POINT`, checked on that handle (a file, not a
    reparse point, the expected path) and deleted through it
    (`SetFileInformationByHandle`, `FileDispositionInfoEx` with POSIX
    semantics, or `FileDispositionInfo` where that is not supported). An
    empty folder goes the same way through its own handle.
- A reparse point inside a folder (a junction, a symbolic link, a OneDrive
  placeholder) is never followed and never deleted, also when it appears
  after the folder was listed. It stays, so its folder stays too.
- Paths longer than 260 characters work. A OneDrive placeholder is a
  reparse point, so it stays (see `KNOWN_ISSUES.md`).
- Limits: `%APPDATA%` and `%LOCALAPPDATA%` themselves are used as Windows
  gives them (a link there is followed). The refusal to rename or write-open
  a pinned folder is tested on NTFS only (see `KNOWN_ISSUES.md`, "Limits of
  the link protection").
- Threat model: the pins protect against links and wrong paths that exist
  before the uninstaller opens the folders, and against changes while it
  holds them, as far as the Windows sharing rules allow. Another program
  that runs under the same user account is outside this protection,
  because Windows does not separate programs of one user.
- Exit codes: 0 done, 1 a file could not be deleted, 2 no user folders,
  3 a part was refused (a link, a moved folder or a folder Windows does not
  open).
- A silent uninstall asks nothing, never runs the removal and keeps all
  data. Two No answers keep all data too.
- The uninstaller logs the exit code; a non-zero code shows a message with
  the folder to clean by hand. Exit code 3 has its own message
  (`RemoveDataRefused`): a data folder is a link or Windows did not open
  it, so nothing in that part was deleted.
- The uninstaller touches nothing in `%TEMP%`. These things can stay there:
  the work folders of version 1.1.0 and earlier (`pdf-editor-diff-<job>\`
  and pipeline folders), the `pdf-editor-update-<random>\` download folders
  of version 1.1.0, and the public word list of password recovery
  (`recovery-top-1k-<uuid>.txt`).
- The tool work folder `data\work\` is not in the delete set. It stays with
  any files and subfolders in it (and its `.retry-delete` list), and so does
  the `data` folder that holds it.

## OCR languages

`src-tauri/src/services/ocr_languages.rs` is the one lookup of every Tesseract
run (OCR of a document, the OCR step of a pipeline) and of every language list
in the app.

- A language is a file `<code>.traineddata` with content. The code matches
  `^[A-Za-z][A-Za-z0-9_]{1,30}$` and is no device name of Windows (`con`).
- The app looks in `tessdata-extra` first, then in
  `<app folder>\resources\tessdata`. It never writes the second folder.
- Tesseract reads one folder for a run. When all files of the run are in one
  folder, it reads that folder. Else the app copies the files into
  `tessdata-merged`. It copies a file again when the source has another size
  or time.
- One lock keeps a run and a change of a file apart. Every file is written as
  `.part`, flushed and renamed. The start of the app deletes `.part` files
  that a closed app left.
- **Install** gets
  `https://github.com/SouthCarpet/pdf-editor/releases/download/ocr-data-1/<code>.traineddata`
  (that release is published together with version 1.2.0),
  with the allowed hosts of the update download. The size and the SHA-256 are
  compiled into the app (`src-tauri/resources/ocr-languages.json`). The
  download stops at the first byte over the size.
- `settings.json` key `downloaded_ocr_languages`: the codes that the app
  downloaded. It only sets the text **Downloaded** or **Added by you** in
  Settings. No key means none.

## LibreOffice

PDF Editor does not bundle LibreOffice. The app
(`util/install_detect.rs` `find_libreoffice`, used by `sidecars/soffice.rs`)
and the setup (`LibreOfficeInstalled` in `pdf-editor.iss`) use the same
rule:

1. Read the default value of each key, in this order:
   `HKLM\SOFTWARE\LibreOffice\UNO\InstallPath` (64-bit view),
   `HKLM\SOFTWARE\WOW6432Node\LibreOffice\UNO\InstallPath` (32-bit install),
   `HKCU\SOFTWARE\LibreOffice\UNO\InstallPath` (per-user install).
2. The value is the LibreOffice `program` folder. LibreOffice counts as
   installed when `<that folder>\soffice.exe` exists.

Before the registry, the app also accepts a portable tree at
`<app folder>\resources\libreoffice\App\libreoffice\program\soffice.exe`
(developer builds; the setup never ships it). When nothing is found, Office
conversion fails with the error key `libreoffice_missing` and the download
page `https://www.libreoffice.org/download/download-libreoffice/`. PDF/A
export always uses Ghostscript.

When LibreOffice is missing, an interactive first install shows the task
`libreoffice`, ticked. After the file copy the setup runs
`winget install --id TheDocumentFoundation.LibreOffice -e --disable-interactivity --accept-package-agreements --accept-source-agreements`
from `%LOCALAPPDATA%\Microsoft\WindowsApps\winget.exe` with a hidden window
and waits for it. winget checks the manifest hash; the log keeps the exit
code. The setup window shows "Installing LibreOffice. This can take several
minutes...".

The call has no `--silent` on purpose. With `--silent`, winget runs
`msiexec /quiet`, and Windows Installer then hides the administrator prompt
too, so the install fails for a normal user. Without it, winget runs
`msiexec /passive`: Windows shows its own small progress window and asks for
administrator rights.

When `winget.exe` is not there, does not start or reports an error, the last
page of the setup says so and names the download page. The setup opens no
page and starts no command shell. An update, a reinstall and a silent setup
never install LibreOffice. `src-tauri/tests/install_contract_test.rs` fails
when the keys, `soffice.exe`, the URL, the winget id or the winget arguments
drift apart.

**Install** in Settings > Components runs the same command, with no console
window (`src-tauri/src/services/libreoffice_install.rs`). LibreOffice counts as
installed when the rule above finds it after winget ends, whatever the exit
code is. A failure shows the reason and the download page in the same row.

## Finding installed copies

The setup (`FindOldMsi` in Pascal Script) and the app
(`src-tauri/src/util/install_detect.rs`, `detect`) use the same lookup:

1. **MSI:** read the value names of
   `HKLM\SOFTWARE\Classes\Installer\UpgradeCodes\A2E4D8C7F1B9A3D4A8B6E1F2C3D4E5F6`
   (per-machine, 64-bit view) and of
   `HKCU\Software\Microsoft\Installer\UpgradeCodes\A2E4D8C7F1B9A3D4A8B6E1F2C3D4E5F6`
   (per-user). Each value name is a packed ProductCode. Unpack it and read
   `DisplayVersion` and `InstallLocation` from `...\Uninstall\{ProductCode}`
   in the same hive.
2. **Setup:** read `DisplayVersion` and `InstallLocation` from the `_is1`
   key above.

Packed GUID: reverse the first three groups character by character, swap
the two hex digits of every byte in the last two groups, drop braces and
dashes, upper case. `src-tauri/tests/install_contract_test.rs` fails when
the AppId, the packed UpgradeCode in the `.iss` file and the Rust constants
drift apart.

## Update check

The app asks `https://api.github.com/repos/SouthCarpet/pdf-editor/releases/latest`
for the latest release, only when the update check is on (`true`, or no
stored answer, see "User data"). It checks at
app start (silent: a quiet **Update available** line in the header when a
newer version exists), when Settings opens and after a click on **Check now**
(Settings > About). The checks at app start and in Settings wait until the
user has answered the first-start line; **Check now** does not wait.
With the check off, no path sends a request. Only a stable tag `vX.Y.Z`
or `X.Y.Z` that is numerically newer than the running version counts;
pre-releases and drafts never count. A connection error and an unusable
GitHub answer show as their own status, never as "latest version". The
check downloads nothing.

## Update download and start

Only after a click on **Update to X.Y.Z** in Settings > Updates, and only with
the update check on (`src-tauri/src/services/update_install.rs`,
commands `download_update` and `install_update`):

1. The frontend asks about unsaved work first (the unsaved-changes dialog
   **Install the update?**: Save and continue, Continue without saving or
   Cancel), before the download and again before the start.
2. The app asks the releases API again. The tag must equal the tag of the
   check (`UpdateCheck.tag`); otherwise `release_changed`.
3. The release must hold the assets `pdf-editor-setup-X.Y.Z.exe` (exact
   name from the tag) and `SHA256SUMS.txt`; otherwise `no_setup`. The
   setup's listed `size` must be at most 512 MiB; otherwise `too_large`.
4. Every URL, also every redirect target (at most 5), must be `https://`
   on `api.github.com`, `github.com`, `objects.githubusercontent.com` or
   `release-assets.githubusercontent.com`; otherwise `blocked_host`.
5. `SHA256SUMS.txt` (at most 64 KiB) must hold a line for exactly that file
   name; otherwise `checksum_missing`.
6. The app opens the updates folder `%LOCALAPPDATA%\PDF Editor\updates\`
   and creates it when it is missing. A link at it or at
   `%LOCALAPPDATA%\PDF Editor` is refused (`disk_error`). The app pins the
   updates folder (an open folder handle with share mode read only,
   so no `FILE_SHARE_WRITE` and no `FILE_SHARE_DELETE`,
   `src-tauri/src/util/pinned_dir.rs`) and makes a new
   folder `pdf-editor-update-<random>\` in it (32 random hex digits,
   `DOWNLOAD_DIR_PREFIX`). A name that already exists, also as a link, is
   never used. It pins the new folder too and checks on that handle that it
   is a folder, not a reparse point, with the expected real path; otherwise
   `disk_error`. Both pins stay open through the download, the rename and
   the start, until the verified setup is dropped (a new download, or the
   app exits). While they are open, Windows refuses to rename or replace
   either folder (tested on NTFS). It also refuses a write open of the
   updates folder.
   The new download folder is the one exception: it has share mode read
   and write, because Windows refuses the final rename into a folder that
   is not shared for writing. That folder is empty only until the `.part`
   file exists, and NTFS sets no reparse point on a folder that holds a
   file (see `KNOWN_ISSUES.md`, "Limits of the link protection"). The setup
   streams to
   `pdf-editor-setup-X.Y.Z.exe.part` in that folder, created as a new file
   with `FILE_FLAG_OPEN_REPARSE_POINT` (it fails when anything has that
   name) and checked on its handle. More bytes than the listed size:
   `too_large`. Fewer bytes or a broken transfer: `download_failed`. A
   write error (for example a full disk): `disk_error`. A different
   SHA-256: `checksum_mismatch`. Each failure deletes the partial file
   through its handle and then the empty folder. A good file is renamed to
   `pdf-editor-setup-X.Y.Z.exe` through the `.part` handle
   (`SetFileInformationByHandle`, `FileRenameInfo`, `ReplaceIfExists`
   false, target: the pinned folder's real path plus the name). When
   anything, also a link or a folder, has that name, Windows refuses: the
   result is `disk_error` and only the `.part` file is deleted. The folder
   stays after the start; a later app start deletes it (see "Cleanup of old
   downloads").
7. `install_update` hashes that file again (`file_changed` when it
   differs), starts it with exactly these arguments, in this order:
   `/SILENT /SUPPRESSMSGBOXES /NORESTART` (`UPDATE_SETUP_ARGS`), and exits
   the app. The setup asks nothing, shows only its progress window and
   starts the app again (see "Per-user setup"). Version 1.1.0 passes no
   arguments, so its update to 1.2.0 shows the full wizard once. The app
   starts only the file that the download
   verified, never a path from the frontend. Limit: the setup file itself
   is not locked between this hash and the start (`KNOWN_ISSUES.md`,
   "Limits of the link protection").
   Threat model: the pins protect against links and wrong paths that exist
   before the app opens the folders, and against changes while it holds
   them, as far as the Windows sharing rules allow. Another program that
   runs under the same user account is outside this protection, because
   Windows does not separate programs of one user.

### Cleanup of old downloads

At each start, in the background (`src-tauri/src/services/update_cleanup.rs`),
the app deletes:

- in the updates folder and in `%TEMP%` (downloads of version 1.1.0): a
  folder `pdf-editor-update-*` that holds only `pdf-editor-setup-*.exe`,
  `pdf-editor-setup-*.exe.part` and `SHA256SUMS.txt`, or nothing, when the
  folder and every file in it are older than 7 days;
- in the updates folder only: a loose `pdf-editor-setup-*.exe` or
  `SHA256SUMS.txt` older than 7 days.

A link, a subfolder, any other file name and anything that Windows does not
open keep the item. The cleanup never follows a link. Problems go to the
log only.

The HTTP client stays in `release_check.rs` (`HttpDownload`), the only file
`scripts/test-privacy.ps1` allows to use `reqwest`. The client uses no
system proxy (`KNOWN_ISSUES.md`).
