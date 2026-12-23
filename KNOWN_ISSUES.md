# Known issues

Limits we know about and accept for now. Each entry says what happens, why,
and what to do instead.

## Some labels are English in every language

When the app is in Slovak, these places still show English text: the settings
of some tools and pipeline steps (Annotate, Compare, Compress, Convert, Crop,
Merge, Organize, Watermark), the names of pipeline steps, parts of Edit ->
Annotate and Edit -> Text, and the question about your last session. The text
is in the code and not yet in the language files.

**Instead.** The controls work as in English (UK). Nothing to set.

## Own fields support text and checkboxes

Own fields can be single-line text, multiline text or checkboxes. Choice,
radio and signature fields are not available as own fields. A pending box
defines the field only. Save it first, then fill its value in the Forms
list or another PDF reader. The field name is a label, not a filled value.

## Dynamic XFA forms need an XFA reader

Own fields use AcroForm. The app does not edit XFA layouts or XFA values,
and its page viewer does not enable XFA rendering. Saving an own field keeps
the existing XFA packet, but does not add that field to the XFA layout.
Check the saved copy in the XFA reader you intend to use.

## Indirect form font resources can lack `/Helv`

An indirect `/AcroForm /DR` dictionary, or an indirect `/DR /Font`, is kept
unchanged. The own-field writer does not add a missing `/Helv` font to these
dictionaries. Check the saved fields in the reader you will use.

## Older own fields have no ownership marker

Only fields saved with the `/PdfEditorOwn true` marker offer layout editing
in Forms. Fields saved before this change have no marker and are treated
as source fields. Their values can still be filled, but they cannot be
moved, resized or deleted in this app. Draw a new field to replace their
layout in a separate copy if needed.

## Slovak text in own fields varies between PDF readers

The saved value `Čučoriedka ľťžš` is read exactly by pdf.js. In the V2
cross-reader check, mutool drew no value, and Ghostscript drew garbled bytes
(for example, `þÿ u o r i e d k a ...`). A valid saved value does not guarantee
that another reader will draw it correctly.

Our fill path writes `/V` as UTF-16, removes the text appearance `/AP`, and
sets `NeedAppearances`. The field's default font is Helvetica with
WinAnsiEncoding, which cannot cover all Slovak letters. Readers must build
the appearance themselves, and their results differ. Check filled text in
the reader you will use before you share or print the PDF.

## Saving a signed PDF invalidates its digital signature

Saving changes to a digitally signed PDF invalidates its signature. Before
saving annotations or form values, the app shows a non-blocking warning if
the form reader finds a signature field. Empty signature fields also trigger
the warning; the app does not validate signatures. Keep the signed original.
Save changes to a separate copy, and sign that copy again if a valid
signature is needed.

## Update check and download fail behind a corporate proxy

**What happens.** With the update check on (Settings > Updates), the
release check shows "Cannot reach GitHub" on a network that allows the
internet only through an HTTP proxy. **Update** fails the same way.

**Why.** The HTTP client in `src-tauri/src/services/release_check.rs` is
built without system proxy support (`reqwest` with `default-features =
false`, rustls only). It connects to GitHub directly and does not read the
Windows proxy settings or `HTTPS_PROXY`. Owner decision (plan 119): no code
change for now.

**Instead.** Download `pdf-editor-setup-X.Y.Z.exe` and `SHA256SUMS.txt`
from the GitHub release page in a browser, compare the SHA-256 sum
(`Get-FileHash .\pdf-editor-setup-X.Y.Z.exe -Algorithm SHA256`) and run
the setup. Your data stay.

## A downloaded update setup stays for a week

**What happens.** Each **Update** makes a new folder
`%LOCALAPPDATA%\PDF Editor\updates\pdf-editor-update-<random>\` with the
setup (more than 100 MiB). The folder stays after the update. The app
deletes it at the first start at which the folder and every file in it are
older than 7 days. The same cleanup removes the old
`%TEMP%\pdf-editor-update-<random>\` folders of version 1.1.0. A folder
stays when it holds any other file or a subfolder, when it is a link, or
when another program holds its files open.

**Why.** The setup runs from that folder, so the app cannot delete it
during the update. The app deletes only what it can recognize as its own
download, and never follows a link
(`src-tauri/src/services/update_cleanup.rs`). While PDF Editor runs, you
cannot delete the folder of the last download by hand either: the app keeps
it open, so that no other program can rename it or swap it for a link.

**Instead.** Nothing to do for normal use. To free the space sooner, close
PDF Editor and delete the `pdf-editor-update-*` folders in
`%LOCALAPPDATA%\PDF Editor\updates`.

## Limits of the link protection

**What happens.** The uninstall cleanup and the update download open each
folder they use and keep it open, and check every folder and file on its
open handle (`src-tauri/src/util/pinned_dir.rs`). Tests prove on NTFS that
Windows then refuses to rename such a folder or a folder above it, and
refuses to open it for writing (so nobody can set a link in place). This
protects against links and wrong paths that exist before the app opens the
folders, and against changes while it holds them, as far as the Windows
sharing rules allow. Some limits stay:

- Another program that runs under your own account is outside this
  protection, because Windows does not separate programs of one user.
- The new update download folder allows write sharing, because Windows
  refuses the final rename into a folder that is not shared for writing.
  It is empty only until the `.part` file exists, and NTFS sets no link on
  a folder that holds a file. In that short moment a program of the same
  user could still set a link. This is a known limit.

- `%APPDATA%`, `%LOCALAPPDATA%` and `%TEMP%` themselves are used as Windows
  gives them. When one of them is a link, the app works in its target.
- The rename refusal is tested on NTFS only. On other file systems every
  handle still has its real path checked when it opens.
- Between the second SHA-256 check and the start of the setup, the setup
  file itself is not locked. A program that runs as the same user could
  change it in that moment.
- The WebView2 profile `EBWebView` is deleted as a whole except PDF files,
  also files that another program put there.

**Why.** A program that runs as the same user has the same rights as PDF
Editor. The app can stop a link from redirecting its own deletes and
writes, but it cannot stop such a program from changing files directly.

**Instead.** Nothing to do for normal use.

## Uninstall keeps data in linked or cloud folders

**What happens.** When a data folder, or a folder between it and
`%APPDATA%` / `%LOCALAPPDATA%`, is a junction, a symbolic link or a mount
point, the uninstaller deletes nothing in that part and shows a message
(exit code 3). A link inside a data folder, also a OneDrive placeholder
(files on demand), stays, and so does its folder. Paths longer than 260
characters are no problem.

**Why.** A link can point outside the app's folders. The uninstaller
never follows one: it keeps every folder of the part open while it works,
so no folder can be swapped for a link meanwhile, and it deletes each file
through its own handle. A link that appears after the folder was listed
stays too. So a link cannot make it delete files outside the app's
folders. Inside `EBWebView` it deletes every file except PDF files (see
"Limits of the link protection").

**Instead.** Delete the data by hand. The paths are in
`docs/install-contract.md`, "User data".

## Office conversion needs LibreOffice

**What happens.** Converting Office files (DOCX, ODT, RTF, ePub) shows
"Office conversion needs LibreOffice" when LibreOffice is not installed.
PDF/A export then uses Ghostscript.

**Why.** PDF Editor does not bundle LibreOffice (owner decision, plan 119):
it is about 350 MB and has its own updates. The first install of PDF Editor
installs LibreOffice when its choice stays ticked. An update of PDF Editor
and a silent install never do.

**Instead.** Install LibreOffice from
<https://www.libreoffice.org/download/download-libreoffice/>. The detection
rule is in `docs/install-contract.md`.

## An OCR language that you did not install still shows in the lists

**What happens.** The setup installs English for text recognition (OCR) and,
when their choices stay ticked, Slovak, Czech, German and Polish. The app
shows all five in its lists. A run with a language that is not installed
fails with an error of Tesseract.

**Why.** The lists of the app are fixed. They do not look at the installed
files yet.

**Instead.** Choose an installed language. To add one of the four, uninstall
PDF Editor, answer No to both questions so that your data stay, and run the
setup again with that language ticked. An update or a reinstall over the
installed version does not show the choices.
