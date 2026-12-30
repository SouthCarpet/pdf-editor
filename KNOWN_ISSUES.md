# Known issues

Limits we know about and accept for now. Each entry says what happens, why,
and what to do instead.

## The text of another program in an error message is not translated

Every sentence of PDF Editor about an error is in your language. Behind it can
be the text of another program: Ghostscript, qpdf, MuPDF and Tesseract write
English, and Windows writes its own language. A message that starts with "A
fault in PDF Editor stopped this step" also ends with an English text. That
text is for a report of the fault.

**Instead.** Nothing to set. The first sentence says what failed.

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

## Some installed fonts are not in the font list

**What happens.** The font list of a text box leaves out some fonts of your PC
and says how many. Fonts with other weights or widths, such as Light, Black or
Condensed, have no row of their own when Windows counts them to a family with a
regular style.

**Why.** The app puts the used letters of a font into the PDF. It can do that
for TrueType outlines (`.ttf`, `.ttc` and some `.otf` files). It cannot do it
for fonts with PostScript outlines (most `.otf` files), for old bitmap fonts
(`.fon`), for a font whose licence flags forbid embedding or a subset, and for a
damaged file. For each family the list uses the style nearest to regular, bold,
italic and bold italic.

**Instead.** Choose another font, or install the TrueType version of the font.
A font that you install while the app runs is there when you open the list the
next time.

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

This is so for a form that you save and open in another program. PDF Editor
itself draws the text of each field with a font that has the letters: on paper,
in Compare and in pictures of pages from a temporary copy, and in the new file
of **Save to send** and **Sign with certificate**, which does not set
`NeedAppearances`.

## A signed form can miss a number format

**Sign with certificate** draws the fields of a form before it signs. A field
with a number format then shows its plain value, `1234.5` and not
`1 234,50 EUR`. The format is a script, and the app runs no scripts. **Print**
and **Save to send** show the plain value too, when the file has no drawing of
the field or says that its drawings are old.

**Instead.** Save the form in the program that made it, so that each field has
its look, and then sign it.

## Compress keeps a damaged page as far as it can be read

A page whose content is damaged in the middle shows only its first part, on the
screen and in every PDF program. Compress and the PDF/A export write the same
part and give no message. They stop when a page is missing or when nothing of
its content can be read.

**Instead.** Look at the pages of a damaged file before you compress it, and
keep the original.

## What a removed page can leave behind

Extract, Split and Organize take the content of a removed page out of the new
file. In these cases something of it can stay:

- The text is on a kept page or belongs to the whole document: the title of a
  bookmark that holds bookmarks to kept pages, the title and the author of the
  file, the name of a layer, or a script of the document.
- A form of the kind XFA has a second copy of all values. The app takes that
  copy out when a page goes. The fields on the pages stay.

When all pages share one list of pictures, the app reads what each kept page
draws, to know which pictures can go. When it cannot read a kept page, the run
stops, says which page it is, and writes nothing. When a page is damaged in the
middle, the pictures that it draws before the damage stay. No reader shows what
comes after the damage.

## Some blended items cover the page in a copy of Save to send

An item of another program that blends with the page from inside a transparency
group (`/Group`) can cover the text below it in a copy of **Save to send**, in
PDF Editor and in Firefox, when it uses more than one blend mode, has parts that
overlap in a mode other than Multiply, Screen or Exclusion, uses a soft mask or
sets the mode in a deeper form, or when its group is isolated or a knockout
group. A usual highlight is not one of these. Ghostscript and mutool show each
of these copies like the document.

## Sign with certificate is not tested with a smart card

**What happens.** **Sign with certificate** uses each certificate that Windows
links to a private key, also one on a card or a token. The tests use keys in the
memory of Windows. Nobody has signed with a real card yet, and nobody has seen
the PIN window of a card, a cancel in it, or the message for a card that is out.

**Why.** We have no card to test with. An old driver of a card that has no
support for the key interface of Windows (CNG) cannot sign in this app.

**Instead.** Try it with a copy of a document. The app saves a file only after
it has read the signature in it again. When a card does not work, send us the
code from the message.

## The copy of a signed PDF loses its signature

The app does not replace a file with a digital signature. Your edits
go to a copy, and the signature in that copy no longer matches it. The app
keeps the broken signature in the copy and says so beside the document tabs. Send the
signed original when the signature matters, or sign the copy again.

**What the check does not tell.** It compares the file with its signature. It
does not say who signed, whether the certificate can be trusted or whether
the signature has legal force.

**Limits of the check.** The app says that it cannot check the signature of
an encrypted file, one with a method that Windows does not know, and one that
no field of the form uses, because no reader shows it. A file that is
damaged can hold signature data that the app does not find; a save then
replaces that file as any other.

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

**What happens.** Converting Office files (DOCX, ODT, XLSX, PPTX, RTF) and HTML shows
"Office conversion needs LibreOffice" when LibreOffice is not installed.

**Why.** PDF Editor does not bundle LibreOffice (owner decision, plan 119):
it is about 350 MB and has its own updates. The first install of PDF Editor
installs LibreOffice when its choice stays ticked. An update of PDF Editor
and a silent install never do.

**Instead.** Click **Install** next to LibreOffice in Settings > Components,
or install it from
<https://www.libreoffice.org/download/download-libreoffice/>. The detection
rule is in `docs/install-contract.md`.

## OCR of the open document skips a scan that has some text

**What happens.** A scanned page with a typed line, such as a page number that
another program added, gets no offer to run OCR, and **Whole document** skips
it. The same is true for a scan that a program painted as a pattern. A page
with only a small picture, such as a logo, gets the offer.

**Why.** The app calls a page an image when it has a picture and no text. A
page with text could get the same words twice.

**Instead.** Run a Pipeline with the **OCR** step. It reads all pages of the file.
