# PDF Editor

Localhost-only Windows desktop application for handling PDF files. 12 tools, offline by default, no paywalls, no LLM, no telemetry. The only network requests are the opt-in update check against GitHub releases and, after a click on **Update**, the download of the new setup (off by default, see [Update check](#update-check)).

Source code is available under AGPL-3.0-or-later.

## Features

- Merge, Split, Extract pages, Organize (rotate / delete / reorder / insert blank)
- Compress (3 presets + Custom) and Optimize (modular pipeline)
- Edit Tier 1+2+3 (forms / annotations / real inline text edit with proper Type0 CIDFont embedding)
- Draw your own text fields (single line or multiline) and checkboxes in Edit -> Forms. Name new fields. Move, resize and delete pending or marked saved fields with undo and redo. Save writes real AcroForm fields, ready to fill in this app or another PDF reader. Source fields and fields saved before the ownership marker keep their original layout.
- Fill scanned forms: detects one field per empty table cell or line, keeps typed values visible in every tool on the page in view and on the facing page of a book spread (page thumbnails do not show them), and saves them as FreeText annotations with an appearance stream (not flattened, not AcroForm values). Each save builds on the last saved copy, so earlier values stay. A click on a saved value edits it; the save replaces it, never adds a second value, and an emptied value is deleted. A document with native AcroForm fields on some pages still offers detection for the printed boxes that are not form fields. Typed AcroForm values count as unsaved work: the close guard asks, the toolbar Save writes them ([Tools reference](docs/user-guide/tools.md#edit))
- Crop (manual + auto-detect content + aspect lock + preset paper sizes)
- Compare (visual + text diff)
- Unlock (Type A & B + secondary brute-force Recovery: Dictionary + Brute)
- Convert PDF -> JPG / PNG / TIFF / TXT / HTML / DOCX / ODT / RTF / ePub / PDF/A
- Convert images + DOCX / ODT / XLSX / PPTX / HTML / RTF / ePub -> PDF (Office formats need an installed LibreOffice, see [Install](#install))
- OCR (Tesseract 5; bundles eng / slk / ces / deu; Slovak diacritics preserved via Type0 CIDFont). The OCR text layer embeds a full Latin editing alphabet (ASCII, Latin-1 Supplement, Latin Extended-A), not only the characters the scan contained, so you can edit the recognized text with any Slovak, Czech or German letter.
- Pipeline (chained operations via xyflow node editor) + Projects (collections)
- System font picker (all installed fonts, no Standard-14 fallback)
- Full configurability per tool: ColorPicker, B/I/U/S, alignment, sliders for DPI/quality/etc.

## Saving

- Every file that PDF Editor writes into a place that you chose (**Save**,
  **Save As**, an export, a tool output, the **Save** step of a pipeline,
  any file type) is first written completely, and then put at the target
  in one step:
  - A file that the app writes itself (a PDF from its own PDF code, a text
    file, a project export) goes to a temporary file
    `.<file name>.<8 hex digits>.tmp` in the target folder. The app writes
    it to the disk and renames it over the target.
  - A file that an external program writes (Ghostscript, qpdf, MuPDF,
    Tesseract, LibreOffice) goes into the app work folder first, also in
    a pipeline. The app then copies it to the same kind of temporary file
    in the target folder and renames it over the target.

  When a write fails, the earlier file stays as it was, and the app
  deletes the temporary file. When Windows refuses that delete, the
  temporary file stays next to the target, and you can delete it.
- **Save** writes the typed form values and the pending annotations one
  step at a time into work files, and replaces your file once, at the end.
  The document shows as saved only after that replace. When a step or the
  replace fails, your file and your unsaved work stay as they were.
- A failed save says why: the file is open in another program, the disk is
  full, or Windows refused access to the file or folder (the error details
  `file_locked`, `disk_full` and `access_denied`). A file that the app
  cannot read gives the same cause: the file of the tab when a save reads
  it again, a document that does not open, a file of Compare, the input of
  a tool. These places show the cause in the language of the app: the
  toolbar, Ctrl+S, the unsaved-changes dialog, the tool panels, the tool
  pages, the page of a document that did not open, Compare, a pipeline
  run (its message and the row of each file that failed), and the project
  export and import.
- The tools write their intermediate copies of your document into the work
  folder `%APPDATA%\PdfEditor\PdfEditor\data\work`, never next to your
  file. The app puts no copy of your document into `%TEMP%`. This holds
  for the toolbar Save, for every tool, for the page images of Print and
  for each step of a pipeline.
  - Each run deletes its own work files when it ends, also after a
    failure. Two results stay longer, because the app shows them after
    the run: the difference images of Compare, and the result of a
    pipeline that does not end with a **Save** step. The app deletes them
    at the first start that is more than 24 hours later.
  - When a work file cannot be deleted (another program holds it open),
    the save still counts as done. The app logs the file and shows a
    short note, because the file holds a copy of your document. It
    deletes the file at the first start at which no program holds it.
    This holds for a save and for every tool run.
  - At start, the app also deletes work files older than 24 hours (left
    after a crash).
  - The app never follows a link or a junction when it lists, reads,
    copies or deletes in the work folder. This includes its own list of
    the files to delete later (`.retry-delete`): a list that is a link is
    not read, not written and not deleted. A work folder that is itself a
    link is not used. The PDF code and the external programs open their
    work files by path, in a folder that the app made for the run and
    holds open.
- After a save from Organize, Edit -> Text or Scanned text, the open tab
  shows the saved file, and the next edit starts from it. The workspace
  tools that read the open document (Crop, Extract, Find fields, Run OCR,
  Compare, Print and the Convert link) also take the file that the tab
  shows.
  After a save over the file that the tab shows, the pages, the Crop and
  Extract page previews, text runs, form fields and OCR words are read
  again from the new file. Print makes its page images from the bytes
  that the file has at that moment: the image cache goes by the content
  of the file, not by its path, so Print never shows a page from before
  the save. Compare reads both documents again after any save in the app.
  Any save in the app after the start of a comparison, also of a document
  that is not compared, hides its result with the note "A document was
  saved after this comparison started. Run the comparison again."
- Limits:
  - A replaced file gets the permissions that its folder gives to a new
    file. Its own permissions and its alternate data streams (for example
    the mark "downloaded from the internet") are not kept.
  - An output of more than one file (Split, an export to one image per
    page, a conversion of many files) replaces its files one at a time.
    When one fails, the files before it are already replaced, and the
    files after it stay as they were. No file is half written.
  - An external program opens its input by path. When another program
    holds that file open, the tool can show "External tool failed" in
    place of the cause.
  - An external program can make scratch files of its own in `%TEMP%`
    while it runs (Ghostscript does). The app does not manage those
    files.
  - A dictionary run of password recovery with the built-in word list
    writes that public list to `%TEMP%\recovery-top-1k-<uuid>.txt`. The
    file holds no user data. The app does not delete it; you can.
  - Compare does not notice when another program, or a tool or pipeline
    run, changes a compared file. The earlier result then stays; run the
    comparison again.
  - When the viewer cannot read the file again after a save, it keeps the
    pages that it showed and shows no message.
  - The page images of Print stay in
    `%APPDATA%\PdfEditor\PdfEditor\data\thumbnails`, one file for each
    page, resolution and file content. The app does not delete them; the
    uninstaller does when you answer Yes.
  - Print reads the whole file for each page, so a very large file prints
    more slowly.
  - When the app stops during a save (a crash or a power cut), a temporary
    file `.<file name>.<8 hex digits>.tmp` can stay next to the target.
    The earlier file stays as it was. You can delete the temporary file.
- The unsaved-changes dialog says why it opened: **Close this document?**,
  **Close PDF Editor?** or **Install the update?**. It lists the documents
  with unsaved changes, one per line, and offers **Save and continue**,
  **Continue without saving** and **Cancel**.
- When there is unsaved work, **Update** asks with this dialog before the
  download, and again before the setup starts. With no unsaved work it
  does not ask. While there is unsaved work, the button shows "Unsaved
  changes are saved or closed first."

## Install

PDF Editor installs per user, without administrator rights, into
`%LOCALAPPDATA%\Programs\PDF Editor`.

1. Download `pdf-editor-setup-X.Y.Z.exe` and `SHA256SUMS.txt` from the
   GitHub release. See the Releases page for the current version.
2. The setup EXE is not signed (Windows SmartScreen can warn). Compare its
   SHA-256 with the line in `SHA256SUMS.txt`:

   ```powershell
   Get-FileHash -Algorithm SHA256 .\pdf-editor-setup-X.Y.Z.exe
   ```

3. Run the setup. If the old MSI version is installed, the setup stops and
   asks you to uninstall it first (Settings > Apps > Installed apps >
   PDF Editor; Windows asks for administrator rights). The MSI uninstall
   keeps your settings, projects, presets, logs and signatures.
4. LibreOffice is not bundled. Office conversion (DOCX, ODT, XLSX, PPTX,
   RTF, ePub) needs an installed LibreOffice. When it is missing, the setup
   asks whether to install it (default No; about 350 MB, needs internet and
   administrator rights). Yes runs `winget install --id
   TheDocumentFoundation.LibreOffice`, or opens
   <https://www.libreoffice.org/download/download-libreoffice/> when winget
   is not there. A failure only shows a warning. A silent setup never
   installs it.

Uninstall: Settings > Apps > Installed apps > PDF Editor > Uninstall. The
uninstaller asks two questions, both default No: remove the app data
(settings, database, projects, presets, OCR languages, thumbnails, logs,
WebView data) and remove the saved signatures. Only files that PDF Editor
names itself go; PDF files and every other file stay, and so do their
folders. One exception: the WebView2 profile folder `EBWebView` goes as a
whole except its PDF files, also files that another program put there.
Before it deletes anything, the uninstaller opens every data folder and
every folder above it up to `%APPDATA%` / `%LOCALAPPDATA%` and keeps them
open, so Windows refuses to rename or replace them, or to open them for
writing, while it works (tested on NTFS). It deletes each file through its
own handle and never follows a
link. When a data folder is a link (junction or symbolic link) to another
place, or Windows does not open it, the uninstaller deletes nothing in that
part and says so. A silent uninstall keeps all data. This protects against
links and wrong paths that exist before the uninstaller opens the folders,
and against changes while it holds them, as far as the Windows sharing
rules allow. Another program that runs under your own account is outside
this protection, because Windows does not separate programs of one user.

Build the setup yourself: [packaging/INSTALL.md](packaging/INSTALL.md).
Known limits (proxy, LibreOffice, link protection):
[KNOWN_ISSUES.md](KNOWN_ISSUES.md).
Data paths, registry keys and the payload list:
[docs/install-contract.md](docs/install-contract.md).

## Update check

Settings > About shows the release version and commit of the build and lists
the licences of the app, Fira Sans and the OCR parts. Settings > Updates holds
the **Check GitHub for new versions** option. It is off by default and is stored in
`settings.json` (`update_check_enabled`). When it is on, the app asks
`https://api.github.com/repos/SouthCarpet/pdf-editor/releases/latest` for the
latest release at app start (silent: a quiet **Update available** line in the
header when a newer version exists), when Settings opens and after **Check now**
(in About). When it is
off, no request leaves the machine. Only a stable `vX.Y.Z` release that is
newer than the running version counts. A connection error shows as its own
status, not as "latest version". The check downloads nothing.

When a newer release exists, Settings > Updates shows **Update to X.Y.Z**. A click asks
about unsaved work first (the **Install the update?** dialog, see
[Saving](#saving)), then downloads `pdf-editor-setup-X.Y.Z.exe` and
`SHA256SUMS.txt` from that release into a new folder
`%TEMP%\pdf-editor-update-<random>\`. The app keeps `%TEMP%` and that folder
open from the download to the start (or until it closes), so Windows
refuses to rename or replace them meanwhile (`%TEMP%` also refuses a write
open). The file is made new, never
through a link, and gets its final name only when nothing else has that
name. The app checks the SHA-256 sum, hashes the file again and starts the
setup with its wizard. PDF Editor then closes; the setup updates in place
and keeps your data. The download refuses a release whose tag changed after the check, a
host outside `api.github.com`, `github.com`, `objects.githubusercontent.com`
and `release-assets.githubusercontent.com` (also after a redirect), a file
larger than the release lists or than 512 MiB, an incomplete download and a
wrong hash. The app uses no system proxy (see
[KNOWN_ISSUES.md](KNOWN_ISSUES.md)). The protection of the download covers
links and wrong paths that exist before the app opens the folders, and
changes while it holds them, as far as the Windows sharing rules allow.
Another program that runs under your own account is outside it, because
Windows does not separate programs of one user.

## Design

The app uses Fira Sans and the Kaliber r4 design language.

The face is Fira Sans (SIL Open Font License 1.1, text in
`src/assets/fonts/fira-sans/OFL.txt`; the setup installs it to
`resources\licenses\FiraSans-OFL.txt`). Colours and type come from the shared
Kaliber r4 tokens. `src/styles/tokens.css` and `src/styles/kaliber.css` are byte
copies from the design tree: do not edit them by hand (see `docs/stack.md`).

The shell follows the Kaliber app shell: four header tabs (Tools, Projects,
Pipeline, Settings last), the sun and moon switch for Light and Dark in the
header (Settings > Appearance also has System), and a footer with **Help**.
**F1** opens the help panel (search, topics, all keyboard shortcuts and **Show
tour again**). **Ctrl+comma** opens Settings.

## Build

```
pnpm install
cargo fetch --manifest-path src-tauri/Cargo.toml
pwsh scripts/fetch-sidecars.ps1
pwsh scripts/stage-sidecars.ps1
pnpm gen:bindings
pwsh packaging/build-installer.ps1
```

Output: `packaging/output/pdf-editor-setup-<version>.exe` and
`packaging/output/SHA256SUMS.txt`. `pnpm tauri build` still builds the old
MSI (`src-tauri/target/release/bundle/msi/`), but no release ships it.

Release: a pushed tag `vX.Y.Z` starts `.github/workflows/release.yml`. It
builds the setup, runs the payload and release checks
(`packaging/check-release.mjs`) and attaches the setup and
`SHA256SUMS.txt` to a draft GitHub release. Steps and manual acceptance:
[docs/release-checklist.md](docs/release-checklist.md).

Tested on Windows 10/11 x64. MSVC toolchain required (Rust 1.85+).

The SQL migrations in `src-tauri/migrations/` must keep LF line endings: sqlx stores a hash of each file's bytes in the database, and a build from different bytes refuses an existing database ("was previously applied but has been modified"). `.gitattributes` pins `*.sql` to LF, and `tests/migration_checksums_test.rs` fails when a shipped migration changes. Change the schema with a new migration file.

## Documentation

- [Getting started](docs/user-guide/getting-started.md)
- [Tools reference](docs/user-guide/tools.md)
- [Troubleshooting](docs/user-guide/troubleshooting.md)
- [Install contract](docs/install-contract.md)
- [Release checklist](docs/release-checklist.md)
- [Known issues](KNOWN_ISSUES.md)
- [Changelog](CHANGELOG.md)
- [Stack](docs/stack.md)

## Licence

PDF Editor is licensed under the GNU Affero General Public License, version 3 or later ([full text](LICENSE)). Third-party programs, libraries and OCR models keep their own licences; see [Third-party notices](THIRD-PARTY-NOTICES.md).
