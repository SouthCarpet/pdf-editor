# Troubleshooting

## "... took too long, so PDF Editor stopped it"
The message names the program: qpdf, Ghostscript, MuPDF, Tesseract or LibreOffice. Each has a time limit, for example 120 seconds. The PDF is very large or damaged. Split it first, or run Optimize before the tool that failed.

## "... did not start"
Windows did not start one of the programs of PDF Editor. The end of the message is the text of Windows. Security software can hold the file back, or the file is gone. Install PDF Editor again.

## "A fault in PDF Editor stopped this step"
The app has a fault that you did not cause. The end of the message is an English text for a report of the fault. No file was changed.

## "Some pages of this PDF cannot be read"
The PDF is damaged: a page is missing from the file, or the content of a page is cut or unreadable. The tool, the export or the step of a Pipeline would lose that page, so the app wrote no file and changed none. Get a new copy of the PDF, or open it in the program that made it and save it again. A file that is cut at its end, or that is no PDF, says "PDF is corrupted or unsupported" and gives no file either. The same message comes when only the last save of the file was cut: the app never shows the older content as if it were the file of today. Bytes that a mail program or a web server put after the end of a PDF do no harm, and the app opens such a file.

## "PDF Editor cannot read what page ... shows"
You removed pages with Extract, Split or Organize, and a page that you keep has content that the app cannot read. The app then cannot know which pictures belong only to the removed pages, so it writes no file. Your file did not change. Open it in the program that made it, save it again, and try again. You can also leave out the page that the message names.

## "Choose at least one option" or "The step ... has no ..."
The run has nothing to do, so the app writes no file. In Optimize, tick an option. In a Pipeline, the message names the step: **Optimise** needs an option, **Split** a range of pages, and **Extract Pages**, **Rotate**, **Delete pages** and **Reorder** a list of pages. Select the step, fill it in and run again. A preset of 1.1.0 can have such a step: that version gave the files back as they were and said "done".

## "PDF Editor cannot read page ... of ..."
A page of this TIFF is damaged, or it has a format that the app does not know. The app wrote no PDF, because that page would be missing. Open the TIFF in the program that made it, save it again and try again. You can also save the pages as PNG pictures and convert those.

## "PDF Editor cannot read ... The file is damaged or has another format"
The app wrote no PDF from this file. An ePub gets this message also when only one of its chapters is cut or damaged: the PDF would have an empty page there, or a text that stops in the middle. Get a new copy of the file, or open it in the program that made it and save it again.

## "... is locked by the shop that sold it"
The shop put a lock (DRM) on this ePub, and only the app of the shop can open it. PDF Editor writes no PDF.

## "These steps are in parts of the flow that are not connected"
No line joins all steps of the Pipeline, so it does not run. The message names one step of each part. Drag from the dot on the right side of a step to the dot on the left side of the step that follows it, or remove the steps that you do not need. A preset of 1.1.0 can have two parts: that version ran them together on the same files.

## OCR loses diacritics
Make sure the OCR language matches the document language. The setup always installs English. Slovak, Czech, German and Polish are choices in the setup, ticked by default. The app shows only the languages whose files are there. To add one, open Settings > Components and click **Install** next to the language. For a language that is not in the list, click **Add language file** and select its `.traineddata` file. Then run OCR again.

## Edit -> Text does not offer OCR on a scanned page
PDF Editor offers OCR when the page has a picture and no text at all. A scan with a typed line on it, such as a page number or a stamp from another program, has text. Use the **OCR** step of a Pipeline for such a file: it reads all pages. A page that already has a text layer of PDF Editor is not offered again: change its words with **OCR** in the toolbar.

## "OCR failed" or "Nothing to read"
The card names the page that failed and the reason. No file was created or changed, so you can run OCR again. "Nothing to read" means that the document has no scanned page without a text layer.

## "These OCR languages are not installed"
The OCR run, or a step of a saved pipeline, names a language whose file is not there. The app changes nothing by itself. Add the language in Settings > Components, or choose another one. "No OCR language is installed" means that no language file is there at all, or that the files are empty.

## "The file of an OCR language is damaged"
Tesseract found the file of the language, but could not load it. The message names the language, and the run writes no file. Before 1.2.0 the app read the pages with the other languages and said nothing, so letters such as `č` or `ľ` were wrong. Install the language again in Settings > Components, or add another file with **Add language file**.

## An OCR language does not download
The row of the language in Settings > Components says why:
- **The file is not on GitHub yet.** The project has not published this file. Try again later.
- **The download did not finish.** The connection to GitHub stopped or was refused. The app does not use a proxy (see [KNOWN_ISSUES.md](../../KNOWN_ISSUES.md)).
- **GitHub sent another file than PDF Editor expects.** The size or the SHA-256 sum is wrong. The app deleted the file.
- **The file was not saved.** The disk is full, or another program holds the language file.

In each case you can download the file from <https://github.com/tesseract-ocr/tessdata_best> in your browser and add it with **Add language file**.

## "This PDF opens only with a password"
The PDF has a user-open password (Type B). Every tool, a Pipeline and the workspace stop with this message and write no file. Type the password in the Unlock tool, then use the unlocked copy. For permission-locked (Type A) PDFs the Unlock tool removes the lock without a password. For unknown passwords, switch to Recovery and pick Dictionary or Brute force mode. The Recovery mode control supports the arrow keys. Estimates use a half-filled square; a found password uses a filled square. The Legal warning dialog supports Escape to cancel.

## Compare reports false positives
This is about the visual comparison. The edges of letters can differ a little when the two files come from different programs. Set a higher **Tolerance** and compare again.

## The library of signatures and stamps does not open

The list of the library (`index.json` in `%APPDATA%\com.pdfeditor.app\signatures`)
is damaged. PDF Editor shows an error and writes nothing over the file, so no
picture is lost. Close PDF Editor and move `index.json` to another folder. The
pictures (`*.png`) stay in the folder, and you can add each one again with
**Upload image** or **From a picture**. Move them to another folder first.

## A save says that a stamp has no picture

The picture of a stamp or a signature that you placed is not in the library any
more, or its file is damaged. The save changes no file. Delete that item from
the page, or place it again, and save.

## "This file is signed and stays as it is"

The file that you chose for a save has a digital signature, so the app does
not replace it. Click **Choose another name** and save under a new name. The
signed file does not change. **Cancel** saves nothing, and your work stays in
the app.

The same rule holds for a file that you do not have open: a tool, the
Pipeline and Convert do not replace a signed file. When you do want another
file at that place, move or delete the signed file in Windows Explorer first.

## Save to send names a field and its letters

A form field has a letter that no font on this PC can draw into the page. The
app makes no copy, because the letter would be missing in it. Look at the field
that the message names, write the letter in another way, and try again. A font
that you install for that writing system also helps: install it, start PDF
Editor again and try again. Arabic, Hebrew, Indic and Thai text in a form field
stops the copy too when the field has no drawing of its own in the file.

## "The finished copy did not match the document"

**Save to send** reads its copy again. It deletes the copy when an item is
missing in it, when a form field or an annotation is left, or when the number of
pages, links or layers changed. Your document did not change. Open the document,
use **Save as** to write a new file, and try again with that file.

## Sign with certificate shows no certificate

The list has only certificates that Windows links to a private key.

- **The certificate is on a card or a token.** Connect it, wait until Windows
  knows it, and click **Read the list again**. Some cards need the program of
  their maker first.
- **The certificate is in a `.pfx` or `.p12` file.** Open the file in Windows
  Explorer and import it for the current user. PDF Editor does not open such
  a file itself.
- **You have a `.cer` or `.crt` file only.** Such a file has no private key, so
  it cannot sign.

## A certificate is in the list and you cannot choose it

The line under its name has the reason:

- **The key is of another kind.** PDF Editor signs with RSA keys and with ECDSA
  P-256 keys. It does not sign with RSA-PSS certificates or with other curves,
  such as P-384.
- **The data is not in the exact form.** The issuer made the certificate with an
  encoding that a signature must not repeat. Ask the issuer for a new one.
- **The key is not for signatures.** The certificate itself says what its key
  is for, such as encryption only. Use another certificate.

## "The key of this certificate is not there"

Windows knows the certificate, but its card or token is not connected, or
somebody deleted the key. Connect the card and try again. When the certificate
came from a file, import that file again. No file was saved.

When Windows gives another reason, the message ends with the text and the code
of Windows. Look for that code in the help of your card.

## The app cannot add a signature to a PDF

- **The PDF has a password or a limit on changes.** Use **Unlock** and open the
  new file.
- **An older signature is broken, the app cannot check it, or the author allows
  no change.** Use **Save to send** and tick **Sign the copy with a
  certificate**. The copy has only your signature.
- **A signature is in the file, and the app must draw the form fields again.**
  Adobe Reader shows no signature in a form that it must draw itself, so the app
  draws the fields before it signs. Here that would break the older signature.
  Use **Save to send** and tick **Sign the copy with a certificate**.
- **No font on the PC has a letter of a form field.** The message names the
  field. Change its text or install a font that has the letter. No file was
  saved.
- **The app cannot add a signature to the PDF as it is.** The file has a
  structure that a signature cannot follow, such as data before its start.
  **Save to send** writes a new file and can sign that.

## Another program does not trust my signature

A signature shows that the file did not change. If a program also trusts the
certificate depends on the list of issuers in that program. Adobe Reader says
that the signer is unknown when it does not know the issuer. PDF Editor cannot
change that.

## The app says "Signature not checked"

The file is encrypted or damaged, or its signature uses a method that Windows
does not know. The app does not know whether the file was changed. It treats
the file as signed: your edits go to a copy.

## "... was not saved automatically"

The automatic save into the file did not work. Your work is still in the app
and unsaved, and your file is as it was. The message gives the cause:

- **The file is open in another program, the disk is full, or Windows refused
  access.** See the section on a file that is open in another program. The app
  tries again after the next interval and does not repeat the message.
- **The file was changed by another program, or it is no longer there.** The
  app does not write over a version that it does not know, and does not make a
  deleted file again. The line above the page says the same and has the buttons
  ([The file has a newer version](tools.md#the-file-has-a-newer-version)). Two
  tabs that save into the same file also give this message.
- **The app's copy of this document is damaged or missing.** Click **Save As**:
  the new file starts from your saved file and gets the changes made since.
- **The file has a digital signature.** Click **Save** and choose another name.
  This comes after **Undo** of a watermark put the signed content back into
  your copy.

## An automatic save does not come

The app saves a document automatically only after you saved it once yourself
since you opened it. It also waits while a tool panel holds a change that you
did not apply (a text in Edit -> Text, moved pages, a changed crop, marked OCR
words) and while the question about unsaved changes is open.

## "The app cannot restore this work"

After a crash the app offers to restore unsaved work. The work belongs to one
version of a file. When another program changed that file, or the file is
missing, the app cannot put the work in the right place. **Close** keeps the
stored work: put the file back, then open the document again. **Discard**
deletes it.

## "Office conversion needs LibreOffice"
PDF Editor does not bundle LibreOffice. Click **Install** next to LibreOffice in Settings > Components, or install it from <https://www.libreoffice.org/download/download-libreoffice/> (or `winget install --id TheDocumentFoundation.LibreOffice -e`), then try again. The app finds LibreOffice through the registry: the default value of `SOFTWARE\LibreOffice\UNO\InstallPath` (HKLM, its 32-bit `WOW6432Node` copy, or HKCU) must name a folder with `soffice.exe`. A developer build also accepts a portable tree at `<app folder>\resources\libreoffice\App\libreoffice\program\soffice.exe`. The export to PDF/A needs no LibreOffice, because Ghostscript makes it.

## App crashes silently on launch
Check `%APPDATA%\PdfEditor\PdfEditor\data\logs\` (Settings -> Open logs folder) for the daily `pdf-editor.<date>.log` files and the `<timestamp>.<kind>.txt` crash files. Most launch crashes are missing Microsoft Visual C++ Redistributable; reinstall it from the Microsoft download site.

## A Pipeline runs for a long time
OCR, Compress and Office files need minutes for a large document. The run window shows the step that works now. **Cancel** stops it, also in the middle of a step.

## A recent file does not open
The message names the file and its path. The file was moved, renamed or deleted, or its drive is not connected. Connect the drive and click the file again, or choose **Remove from list**. The app removes no row on its own. A file that needs a password stays in the list too: open it in **Unlock** first.

## Recent files don't appear
The SQLite database lives at `%APPDATA%\PdfEditor\PdfEditor\data\app.db`. If it gets corrupted, delete the file and restart, the app will recreate it (you'll lose recent files but no PDF content).

## Find fields marks a label cell, or misses a cell
Find fields keeps a cell that holds printed text only when the text leaves an empty part of at least about 10 mm and half of the cell. A label with a wide empty part after it ("Signature: ......") stays a field; a cell filled by its label ("Name:", a column header) does not. Very small cells (under about 5 mm wide or 2 mm high) are never fields. Typed values in a saved copy do not count as printed text.

## A cell shows as filled, but I can still click it
A cell with a saved value shows as filled. A click on it opens the saved value for editing; the page hides the old value while you edit. The next save replaces the old value. To keep the old value, delete the edit before you save.

## "The font ... is not on this PC, or a PDF cannot hold it"
A text box uses a font that the app cannot put into the PDF. It was removed from the PC after you chose it, its file is damaged, or it is one of the fonts that the list no longer offers ([Known issues](../../KNOWN_ISSUES.md)). The app never changes a font without telling you, so it saves nothing: your file and your unsaved work stay as they were. Click the text box, choose another font, and save again. Or install the font again and save.

## "The installed fonts could not be read"
You can use Helvetica, Times and Courier: they need no font of the PC. Click **Try again** in the font list to read the fonts again.

## The end of a long value is missing
A value longer than its cell is clipped at the cell edge, on the page and in the saved file, so it does not cover the next cell. Make the font smaller in the value controls, or drag the right edge of the value box wider.

## A typed value does not show in the page thumbnails
The thumbnails show the saved file only. A value that is not saved yet shows on the page in view and on the facing page of a book spread, not in the thumbnails. Save to see it in the thumbnails.

## A radio choice does not show on the page before I save
A typed AcroForm text, choice or checkbox value shows at its form field on the page. A radio group has one choice for several buttons, so the page does not show it before the save. The Forms panel shows the choice.

## A form field has no box for a value
A signature field has none: it is there for a digital signature. The app signs a PDF with **More tools > Sign with certificate** and does not fill an empty signature field of the form. A field that the form protects says **read-only**, and its box is off. A row **not saved yet** is a new own field: save the document first.

## The line breaks of a form value are gone
A field for one line cannot hold a line break, so the app shows and writes a space there. For your own field, choose **Multiline** before the first save. A field of another program keeps its kind: change it in the program that made the form.

## I cleared a saved value but the cell still looks used
Save after you clear the text. The save deletes the saved value. If the cell still shows as filled, the clear is still unsaved: the toolbar Save button is active.


## A new field has no value input

A new own field has a row that says **not saved yet**. Save the document with
the toolbar Save or Ctrl+S first. The row then has a box for the value. If the
row still says **not saved yet**, check the save result. Escape cancels placement; it does not delete an existing box.

## Update check says "Cannot reach GitHub"
The update check (Settings > Updates, on until you turn it off) could not connect: no internet, a proxy, or a firewall. This is not "latest version". Try again later with **Check now**. "GitHub did not send a usable release" means GitHub answered, but not with a stable `vX.Y.Z` release (for example HTTP 403 when the hourly GitHub API limit is used up).

Behind a corporate proxy the check and the download always fail: the app does not use the Windows proxy settings (see [KNOWN_ISSUES.md](../../KNOWN_ISSUES.md)). Download the setup and `SHA256SUMS.txt` in a browser instead.

## Update stops before the setup starts
**Update** refuses and says why when the latest release changed after the check (click **Check now** again), the release has no `pdf-editor-setup-X.Y.Z.exe` or no `SHA256SUMS.txt` line for it, the SHA-256 sum differs, the download is incomplete or larger than the release lists, a redirect leaves the GitHub hosts, the disk is full, or the file changed before the start. A refused file is deleted; nothing is started. Each download uses a new folder `%LOCALAPPDATA%\PDF Editor\updates\pdf-editor-update-<random>\`. The app deletes it at the first start after 7 days.

## PDF Editor does not start again after an update
The setup starts PDF Editor again at the end of an update. When it does not, start PDF Editor from the Start menu. To see why, close PDF Editor and run the setup from the newest folder in `%LOCALAPPDATA%\PDF Editor\updates` with a double click: it then shows its pages and its messages.

## The setup did not install LibreOffice or WebView2
The last page of the setup says why and names the page to download it from. PDF Editor is installed in both cases. Without LibreOffice only the conversion of Office files does not work. Without WebView2 PDF Editor cannot start: install the Microsoft Edge WebView2 Runtime, then start PDF Editor. An update never installs either of them. Settings > Components can install LibreOffice later. When that fails, the row says why: Windows has no `winget`, `winget` did not start, or it ended with a code. The same row names the page to download LibreOffice from.

## The file is open in another program
A save says "The file is open in another program. Close it there, then try again." Another program (a PDF reader, a sync tool, an antivirus scan) holds the target file open. Windows does not let PDF Editor replace it. Close the file in that program and save again, or save to a different name. The earlier file stays as it was, and so does your unsaved work: PDF Editor writes the new file completely first (in its work folder, or as a temporary file `.<file name>.<8 hex digits>.tmp` next to the target) and replaces the target only at the end. When the save fails, it deletes the temporary file; when Windows refuses that delete, the temporary file stays, and you can delete it.

The same message shows when PDF Editor cannot read a file that another program holds open: the file of the tab when a save reads it again, a document that does not open, a file of Compare, the input of a tool. The toolbar, Ctrl+S, the unsaved-changes dialog, the tool panels, the tool pages, the page of a document that did not open, Compare, a pipeline run (its message and the row of each file that failed) and the project export and import show this message. One limit: an external program (Ghostscript, qpdf, MuPDF, Tesseract, LibreOffice) opens its input by path, and the tool can then show "External tool failed" in place of this message.

Two related messages:
- "The disk is full. Make space on the disk, or save to a different disk."
- "Windows refused access to this file or folder. It is read-only, or you do not have permission. To save, choose a different folder."

The tools keep their intermediate copies of your document in `%APPDATA%\PdfEditor\PdfEditor\data\work`, and the app puts no copy of your document into `%TEMP%`. One work file of a tool goes there: a dictionary run of password recovery with the built-in word list writes that public list to `%TEMP%\recovery-top-1k-<uuid>.txt`. It holds no user data and stays there; you can delete it. Each run deletes its own files in the work folder. When another program holds a work file open, the save still counts as done; the file stays, the log names it, and a short note says "A temporary copy of the document stays in the app work folder. The app deletes it at the first start at which no program holds it." The note shows after a save and after every tool run. While a program still holds the file at a start, the file stays until a later start. Files older than 24 hours (left after a crash) are deleted at a start too; the difference images of Compare and the result of a pipeline that does not end with a **Save** step go this way. The cleanup works only in this folder and never follows a link or a junction. You can delete files in this folder by hand while PDF Editor is closed.

## A file `.<name>.<8 hex digits>.tmp` stays next to a PDF
PDF Editor stopped during a save (a crash or a power cut), or Windows refused the delete of the temporary file after a failed save. The earlier file stays as it was. The `.tmp` file is the new file, maybe not complete; delete it.

## A file `<name>.pdf.autodetect-probe.tmp` stays next to a PDF
Crop **Auto-detect** of version 1.1.0 and earlier left this test copy next to the PDF. You can delete it. The current version writes the test copy into the app work folder and deletes it.

## A saved file lost its own permissions or its "downloaded from the internet" mark
A save puts a new file in place of the earlier file. The new file gets the permissions that its folder gives to a new file. The permissions that you set on the earlier file, and its alternate data streams (for example the mark "downloaded from the internet"), are not kept. Set the permissions again after the save, or save into a folder that gives the permissions you need.

## Uninstall left files behind
The uninstaller removes your data only after a Yes, and never removes your PDF files or files PDF Editor did not create, so their folders stay. The app's own copies of documents in `%APPDATA%\PdfEditor\PdfEditor\data\base-copies` go with the app data. One exception: the WebView2 profile folder `EBWebView` goes as a whole except its PDF files. The tool work folder `%APPDATA%\PdfEditor\PdfEditor\data\work` always stays; delete it by hand if you want. When a data folder is a link (junction or symbolic link) to another place, or Windows does not open it, it deletes nothing in that part and says so. A link that another program makes while the uninstaller works is never followed and stays. A silent uninstall keeps all data. The data folders are listed in [docs/install-contract.md](../install-contract.md).

## Setup says the old MSI version is installed
Uninstall PDF Editor in Settings -> Apps -> Installed apps (Windows asks for administrator rights), then run the setup again. The MSI uninstall keeps your data in `%APPDATA%\PdfEditor\PdfEditor\data` and `%APPDATA%\com.pdfeditor.app`.
