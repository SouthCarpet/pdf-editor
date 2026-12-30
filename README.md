# PDF Editor

Windows desktop application for handling PDF files, for Windows 10 and 11, 64-bit. 11 tools, no paywalls, no account, no LLM, no telemetry. Your documents never leave your computer. The app asks GitHub for a new version at start; you can turn this off on the first start or later in Settings. [Network calls](#network-calls) lists every request.

Source code is available under AGPL-3.0-or-later.

## Features

- Merge, Split, Extract pages
- Organize: all pages in one grid, also 1,000 of them. Move, turn, delete and copy pages, and add blank pages or pages of another PDF, with the mouse or the keyboard. The file changes only when you click **Apply changes** ([Tools reference](docs/user-guide/tools.md#organize))
- Compress (3 presets, or your own quality, resolution and colours) and Optimize (fonts, unused parts, OCR of scans, the metadata fields that you choose, form data, PDF/A, fast web view)
- Edit Tier 1+2+3 (forms / annotations / real inline text edit with proper Type0 CIDFont embedding)
- Fill forms: a click on a field on the page selects its row in the Forms panel, and a click on a row shows the field on the page. The list has each field once, a value with lines keeps its lines, and a signature field says in words if it is signed.
- Draw your own text fields (single line or multiline) and checkboxes in Edit -> Forms. Name new fields. Move, resize and delete pending or marked saved fields with undo and redo. Save writes real AcroForm fields, ready to fill in this app or another PDF reader. Source fields and fields saved before the ownership marker keep their original layout.
- Fill scanned forms: detects one field per empty table cell or line, keeps typed values visible in every tool on the page in view and on the facing page of a book spread (page thumbnails do not show them), and saves them as FreeText annotations with an appearance stream (not flattened, not AcroForm values). Each save builds on the last saved copy, so earlier values stay. A click on a saved value edits it; the save replaces it, never adds a second value, and an emptied value is deleted. A document with native AcroForm fields on some pages still offers detection for the printed boxes that are not form fields. Typed AcroForm values count as unsaved work: the close guard asks, the toolbar Save writes them ([Tools reference](docs/user-guide/tools.md#edit))
- Crop (a box that you draw or type, or the content of the page)
- Compare (visual + text diff)
- Unlock (Type A & B + secondary brute-force Recovery: Dictionary + Brute)
- Convert PDF -> JPG / PNG / TIFF / TXT / HTML / DOCX / ODT / RTF / ePub / PDF/A, all pages or only the pages that you choose
- Convert images (with a page size, an orientation and margins; a TIFF gives a page for each of its pages) + DOCX / ODT / XLSX / PPTX / HTML / RTF / ePub -> PDF (Office formats, HTML and RTF need an installed LibreOffice, see [Install](#install); ePub does not)
- OCR (Tesseract 5; eng is always installed, slk / ces / deu / pol are choices in the setup, and Settings > Components can add 12 languages by download and any other one from a `.traineddata` file; Slovak diacritics preserved via Type0 CIDFont). On a scanned page of an open document, Edit -> Text and the **OCR** button of the toolbar offer **Run OCR on this page**, and the result opens in the same tab. The OCR text layer embeds a full Latin editing alphabet (ASCII, Latin-1 Supplement, Latin Extended-A), not only the characters the scan contained, so you can edit the recognized text with any Slovak, Czech or German letter.
- Interface in English (UK), English (US) and Slovak. You change it in the top bar or in Settings. Dates and numbers follow the language. The reason inside some error messages is still English ([Known issues](KNOWN_ISSUES.md))
- Pipeline: tools that run one after another, a stamp on the pages among them, built from left to right and saved as presets + Projects (collections)
- Text boxes with the fonts of your PC. The list has every installed font that a PDF can hold, each in its own look, with your five most used fonts on top. Helvetica, Times and Courier need no installed font. The list says how many fonts it does not show and why ([Known issues](KNOWN_ISSUES.md))
- The same text controls in the panel and on the page: font, bold, italic, underline, strikethrough, a size from 4 to 400 points, a colour wheel with a HEX field, and alignment in both directions
- Picture signatures and stamps in Edit: draw a signature, make a stamp from a text or from a PNG, JPEG, BMP or WebP picture, and remove its white background. A stamp goes to one place, or as a watermark on all pages
- **Save to send**: a new PDF in which your items and the form are part of the page, with a list of what went into the page and what is not in the copy. Your document does not change
- **Sign with certificate**: a new PDF with your digital signature (PAdES B-B), made with a certificate that Windows knows. The key stays in Windows or on its card, and nothing goes to the network. Your document does not change ([Sign with certificate](docs/user-guide/tools.md#sign-with-certificate))
- Every option that a tool or a Pipeline step shows changes its result, and the two have the same options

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
- **Automatic save into the file** (Settings > Saving and opening > **Save
  automatically into the file**): Off, or every 1, 2, 5, 10, 15 or 30
  minutes, or every 1, 2 or 4 hours. The default is 5 minutes.
  - It starts for a document after you save it yourself for the first time
    since you opened it. Before that, the app never writes into your file on
    its own. The time counts from the first change after a save.
  - It writes the pending annotations, fields and typed form values into the
    file that you saved, with the same single replace at the end. Undo and
    redo still work after it, also for work that is already in the file. The
    file follows at the next automatic or manual save.
  - It shows no message and no dialog when it works; the unsaved mark goes
    away. When it fails, one message says why. Your work stays unsaved, and
    the app tries again after the next interval.
  - It waits while a tool panel holds a change that you did not apply: a text
    in Edit -> Text, moved pages, a changed crop, marked OCR words.
  - It never breaks a digital signature. It goes on in a copy that you saved
    after your edits, because their first save already broke the signature
    in that copy.
- A file with a digital signature stays as it is. **Save**, each tool, the
  Pipeline and Convert do not replace it: choose another name. The row of
  the document tabs says what the app found about its signatures ([Signed
  files](docs/user-guide/tools.md#signed-files)).
  - It never writes into a file that another program changed, moved or deleted
    since the last save.
- When a tool, a Pipeline or another program replaces the file of an open tab,
  the tab does not stay behind. With nothing unsaved it reads the file again.
  With unsaved work it keeps the older version and your work, and a line above
  the page offers **Save as a new file** and **Open the newer version**. A
  **Save** asks before it replaces the newer version
  ([The file has a newer version](docs/user-guide/tools.md#the-file-has-a-newer-version)).
  - From your first unsaved change to your next **Save**, the app keeps a copy
    of the file from before, in
    `%APPDATA%\PdfEditor\PdfEditor\data\base-copies`. Undo and the older
    version need it. The app
    deletes the copy at your next **Save**, when you close the tab and when
    you close the app. When the app does not close in the normal way (a crash,
    the Task Manager, a power cut or a Windows shutdown), the copy stays. The
    next start deletes it. If your work was not saved, it stays until you
    answer the recovery question.
  - A watermark keeps a copy of the file from before it in the same folder,
    one for each step of Undo. The app deletes it when the step is gone: after a
    **Save** that ends the steps, and when you close the tab or the app.
- **Recovery after a crash** is separate and always on: every 10 seconds the
  app keeps the unsaved work of each open document in its database, not in
  your file. When you open the document again, it offers to restore the work.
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
- After a save from Organize, Edit -> Text or Scanned text, after a watermark
  or its Undo and Redo, and after a run of OCR, the open tab shows the saved
  file, and the next edit starts from it. OCR of an open document holds the saves of that document until it ends
  or you cancel it: a **Save** or a print waits, and the OCR card says so. The workspace
  tools that read the open document (Crop, Extract, Find fields, Run OCR,
  Compare, Print and the Convert link) also take the file that the tab
  shows.
  After a save over the file that the tab shows, the pages, the Crop and
  Extract page previews, text runs, form fields and OCR words are read
  again from the new file. Print makes its page images from the bytes
  that the file has at that moment: the image cache goes by the content
  of the file, not by its path, so Print never shows a page from before
  the save. Compare reads both documents again after any save of an open
  tab. Any save of an open tab after the start of a comparison, also of a
  tab that is not compared, hides its result with the note "A document was
  saved after this comparison started. Run the comparison again."
- **Cancel** of a tool leaves none of its results in your folder. The app looks
  at the cancel between two files or parts, and once more before the results
  take their places.
- A page that you take out (Extract, Split, Organize, and their Pipeline steps)
  is gone from the new file, with its text, pictures, comments, attached files
  and form values. Version 1.1.0 only hid it. See **Removed pages** in
  [the user guide](docs/user-guide/tools.md#removed-pages).
- Limits:
  - A replaced file gets the permissions that its folder gives to a new
    file. Its own permissions and its alternate data streams (for example
    the mark "downloaded from the internet") are not kept.
  - An output of more than one file (Split, an export to one image per
    page, a Pipeline) writes each file complete beside its target first.
    Then the files take their places one after the other. When Windows
    refuses one of them, the files before it are already replaced, and the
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
  - Compare notices a change by another program, a tool or a pipeline only
    for a file that is open in a tab. For another file the earlier result
    stays; run the comparison again.
  - When two tabs save into the same file, the automatic save works only for
    the tab that saved last. The other tab shows one message, and its work
    stays unsaved.
  - A shape that version 1.1.0 or another program saved without its own look
    stays as it is in the file: the page shows it with no dashes and no line
    ends, and a note without an icon. The app gives a look only to the shapes
    that it writes now.
  - On a turned page the page view turns the icon of a note with the page. Print
    and the thumbnails keep it upright, as the PDF standard says for a note, so
    there it is next to its place on the page.
  - A shape that shows nothing is not in the saved file: a rectangle or an
    ellipse with no border and no fill, or a line with no length and no ends.
  - The page shows new shapes below new text boxes and stamps. In the file,
    the later item is on top, so a filled shape that you add after a text box
    can cover it after the save.
  - An automatic save cannot write a file that is encrypted, because the app
    cannot check it for a signature. Save such a file yourself.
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
  **Continue without saving** and **Cancel**. When the app saved a document
  automatically, its line also gives the time of that save: **Continue
  without saving** keeps the file as it was then.
- When there is unsaved work, **Update** asks with this dialog before the
  download, and again before the setup starts. With no unsaved work it
  does not ask. While there is unsaved work, the button shows "Unsaved
  changes are saved or closed first."

## Install

PDF Editor runs on Windows 10 and 11, 64-bit. It installs per user, without
administrator rights, into `%LOCALAPPDATA%\Programs\PDF Editor`. The setup
speaks English.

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
4. One page of the setup holds all choices. Every choice is ticked, and you
   can untick it:
   - a desktop shortcut and a Start menu entry,
   - the languages for text recognition (OCR): Slovak, Czech, German and
     Polish. English is always installed,
   - LibreOffice, when it is missing. Office conversion (DOCX, ODT, XLSX,
     PPTX, RTF) needs it, and PDF Editor does not bundle it. The setup
     installs it with `winget` (about 350 MB from the internet). Windows
     asks for administrator rights and shows its own small progress window,
   - the Microsoft Edge WebView2 Runtime, when it is missing. PDF Editor
     cannot start without it,
   - the language of PDF Editor, in a list. The setup stores your choice,
     and the app starts in it when it has that language: English (UK),
     English (US) or Slovak. For another choice it starts in English (UK).
5. The last page of the setup says when LibreOffice or WebView2 could not be
   installed, and where to get it. PDF Editor is installed in both cases.

When PDF Editor is already installed, the setup shows no page of choices. It
keeps your earlier choices, installs no LibreOffice and no WebView2, and does
not change your settings. The page before the install names the installed
version; to stop, click Cancel.

Uninstall: Settings > Apps > Installed apps > PDF Editor > Uninstall. The
uninstaller asks two questions, both default No: remove the app data
(settings, database, projects, presets, OCR languages, thumbnails, logs,
downloaded update setups, the app's own copies of documents for the
automatic save, WebView data) and remove the saved signatures.
Only files that PDF Editor names itself go; your PDF files and every other file stay, and so do their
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

## Network calls

PDF Editor has no telemetry and no account, and it sends no document. These
are the only network calls that the app and its setup may make:

1. **The update check** asks GitHub for the latest release. It is on until
   you turn it off.
2. **The update download** gets the new setup and `SHA256SUMS.txt` from
   GitHub, only after a click on **Update**.
3. **An OCR language download** from GitHub, only after a click on **Install**
   next to a language in Settings > Components. The switch of the update
   check has no effect on it. See [Components](#components).
4. **The LibreOffice download**, only when you leave its choice ticked in the
   setup, or after a click on **Install** in Settings > Components. `winget`
   of Windows does it.
5. **The WebView2 download**, only when WebView2 is missing and you leave its
   choice ticked in the setup.

The calls of the app run in its Rust part. The window itself can reach no
network address (Content Security Policy). A click on an official page in
Settings > Components opens your browser; the app itself loads nothing.

## Components

Settings > Components shows the parts that you can add, with their state:

- **OCR languages of Tesseract.** The list comes from the files that are
  there, so only a language that works shows as installed. **Install**
  downloads one of 12 languages: English, Slovak, Czech, German, French,
  Italian, Polish, Spanish, Portuguese, Hungarian, Ukrainian and Dutch (4 to
  15 MB each). The files come from `tessdata_best` of Tesseract. The app
  downloads them from the GitHub release `ocr-data-1` of this project,
  published together with version 1.2.0. The app knows the size
  and the SHA-256 of each file and refuses every other file. You can cancel
  a download, and a language works at once, with no restart. **Add language
  file** takes a `.traineddata` file from your disk.
- **LibreOffice**, for Office files. **Install** runs the same `winget`
  command as the setup. Windows asks for administrator rights.

OCR of an open document starts with the languages of your last run, then with
the language of the interface, then with English. When none of them is
installed, it starts with the first installed language. A new OCR step of a
Pipeline and OCR in Optimize start in the same way. When a saved pipeline names
a language that is gone, it stops before its first step and names the language.

## Update check

Settings > About shows the release version and commit of the build and lists
the licences of the app, Fira Sans and the OCR parts. Settings > Updates, right
after Appearance, shows the version again and holds
the **Check GitHub for new versions** option. It is on until you turn it off, and
your choice is stored in `settings.json` (`update_check_enabled`). When it is on,
the app asks
`https://api.github.com/repos/SouthCarpet/pdf-editor/releases/latest` for the
latest release at app start (silent: a quiet **Update available** line in the
header when a newer version exists), when Settings opens and after **Check now**
(in About). When it is off, this check sends no request.

The first start shows one line below the header: a ticked box **Check for new
versions on GitHub** and **OK**. Untick the box before you click OK to turn the
check off. The line stays until you answer it here or in Settings. Until
then no automatic check runs; only a click on **Check now** asks GitHub. A
choice that you saved in an earlier version stays, and you do not see the line.
 Only a stable `vX.Y.Z` release that is
newer than the running version counts. A connection error shows as its own
status, not as "latest version". The check downloads nothing.

The X on the **Update available** line asks what to do:

- **Remind me later** (the default, also when you close the question): the
  line comes back at the next start.
- **Skip this version**: the line comes back only for a newer version.
- **Don't show again**: the line does not come back. The check still runs, and
  Settings > Updates still shows the update. **Show the update notice again**
  in Settings > Updates brings the line back.

When a newer release exists, Settings > Updates shows **Update to X.Y.Z**. A click asks
about unsaved work first (the **Install the update?** dialog, see
[Saving](#saving)), then downloads `pdf-editor-setup-X.Y.Z.exe` and
`SHA256SUMS.txt` from that release into a new folder
`%LOCALAPPDATA%\PDF Editor\updates\pdf-editor-update-<random>\`. The app keeps
the `updates` folder and the new folder open from the download to the start (or
until it closes), so Windows refuses to rename or replace them meanwhile (the
`updates` folder also refuses a write open). The file is made new, never
through a link, and gets its final name only when nothing else has that
name. The app checks the SHA-256 sum, hashes the file again and starts the
setup. PDF Editor then closes. The setup asks nothing, shows only its progress,
keeps your data and starts PDF Editor again. The step from 1.1.0 to 1.2.0 is
different: version 1.1.0 starts the setup, so you see the full wizard once.

At each start the app deletes downloaded setups that are older than 7 days. It
looks in the `updates` folder and, for the download folders of version 1.1.0, in
`%TEMP%`. A folder that holds any other file stays, and so does a link.

The download refuses a release whose tag changed after the check, a
host outside `api.github.com`, `github.com`, `objects.githubusercontent.com`
and `release-assets.githubusercontent.com` (also after a redirect), a file
larger than the release lists or than 512 MiB, an incomplete download and a
wrong hash. The app uses no system proxy (see
[KNOWN_ISSUES.md](KNOWN_ISSUES.md)). The protection of the download covers
links and wrong paths that exist before the app opens the folders, and
changes while it holds them, as far as the Windows sharing rules allow.
Another program that runs under your own account is outside it, because
Windows does not separate programs of one user.

## Keyboard shortcuts

Settings > Keyboard shortcuts lists every shortcut. You can change the key of
Open a PDF (**Ctrl+O**), Save (**Ctrl+S**), Save as (**Ctrl+Shift+S**), Close
tab (**Ctrl+W**), Undo, Redo, Zoom in, Zoom out, Next page, Previous page,
Search and one command for each tool of Home. The tool commands have
no key until you give them one. Click **Change** and press the new key. **Esc**
cancels, **Tab** leaves the button. **Reset** gives one command its default key
again, **Reset all** does it for all of them after a question. The other rows
say **Fixed**.

- A key that another command uses is refused, and the message names that
  command. The app never swaps two keys on its own.
- Escape, Tab, Enter, Space, the arrow keys, F1, Ctrl+comma, Ctrl+A, Ctrl+C,
  Ctrl+V, Ctrl+X and every combination with Alt, AltGr or the Windows key stay
  as they are.
- **Tab** goes from control to control, also inside an open dialog. In an open
  list or menu the arrow keys move. After you filled a detected field, Tab goes
  to the next one. On a page with no other field it goes to the next control.
- Open, Save, Save as, Close tab and Search also work in a text field, so
  their key needs Ctrl or must be a function key.
- The app compares the character on the key of your keyboard layout. Ctrl+0
  and Ctrl+2 also work on the zero and two keys of a Slovak keyboard.
- **Ctrl+W** asks about unsaved work like the X of the tab. With no open
  document it does nothing.
- Your keys are stored on this device, in the app's web storage. A stored key
  that is damaged falls back to the default of that command only. When a later
  version gives a new command a key that you already use, your command keeps
  the key and the new one shows **No key**.

## Design

The app uses Fira Sans and the Kaliber r4 design language.

The face is Fira Sans (SIL Open Font License 1.1, text in
`src/assets/fonts/fira-sans/OFL.txt`; the setup installs it to
`resources\licenses\FiraSans-OFL.txt`). Colours and type come from the shared
Kaliber r4 tokens. `src/styles/tokens.css` and `src/styles/kaliber.css` are byte
copies from the design tree: do not edit them by hand (see `docs/stack.md`).

The shell follows the Kaliber app shell: four header tabs (Home, Projects,
Pipeline, Settings last), the sun and moon switch for Light and Dark in the
header (Settings > Appearance also has System), the list of the jobs of all
tools and **Help** next to it.
**F1** opens the help panel (search, topics, all keyboard shortcuts and **Show
tour again**). **Ctrl+comma** opens Settings. Both keys are fixed.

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
