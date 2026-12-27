# Release checklist

How a PDF Editor release is made and accepted. The agents build and check.
The owner runs the setup and accepts the release. Nobody runs a setup on the
development machine: use a test Windows user or a virtual machine.

## 1. Build

1. Set the same `X.Y.Z` in `package.json`, `src-tauri/Cargo.toml` and
   `src-tauri/tauri.conf.json`. Update `CHANGELOG.md` and every
   version-bearing sentence (README, About text, install and checksum text).
2. Run `node scripts/check-i18n.mjs --release`. It fails and names every one
   of the ten interface languages that has no folder in `src/locales`. Do not
   release until it passes.
3. Push the tag `vX.Y.Z` (signed). The workflow `.github/workflows/release.yml`
   starts on every pushed `v*` tag and by hand (`workflow_dispatch`). It:
   - runs the payload and release check tests (`pnpm vitest run packaging`),
   - builds the setup with `packaging/build-installer.ps1` (no MSI),
   - runs `packaging/check-release.mjs`: the setup and `SHA256SUMS.txt`
     exist, the hash matches, the asset name is
     `pdf-editor-setup-X.Y.Z.exe`, the three manifests agree and the tag is
     `vX.Y.Z`,
   - on a tag run, attaches `pdf-editor-setup-X.Y.Z.exe` and
     `SHA256SUMS.txt` to a **draft** GitHub release (or replaces them on an
     existing draft release). `node packaging/check-release.mjs
     --release-action` reads `gh release view <tag> --json isDraft` first:
     a published release for the tag stops the job with exit code 1, so
     `--clobber` never replaces a published asset. Make a new version
     instead.
4. A manual run keeps the setup as the workflow artifact `setup` and
   creates no release.

### OCR language files (release `ocr-data-1`)

Settings > Components downloads its languages from the GitHub release
`ocr-data-1`. The owner makes this release once, before the first version that
has the section (1.2.0). No agent creates it. It stays as it is: the app holds the
hashes of its files. Other files need a new release (`ocr-data-2`) and a new
`src-tauri/resources/ocr-languages.json`.

1. Run `pwsh scripts/prepare-ocr-data.ps1 -OutDir <empty folder>`. It downloads
   the 12 files from one fixed commit of `tessdata_best`, checks them against
   the list of the app and writes `SHA256SUMS`.
2. Make the release as a **pre-release**, with the 12 files and `SHA256SUMS`:
   `gh release create ocr-data-1 --prerelease --latest=false --title "OCR language data 1" --notes "Language files for Settings > Components. This is not a version of PDF Editor." <folder>/*`.
   The tag has no `v`, so it starts no release workflow. It must be a
   pre-release: the update check asks for the latest release, and GitHub never
   gives a pre-release there.
3. Check that
   `https://api.github.com/repos/SouthCarpet/pdf-editor/releases/latest` still
   names the newest version of PDF Editor.

## 2. Manual acceptance (owner)

Use a test Windows user or a virtual machine. Keep the setup log:
`pdf-editor-setup-X.Y.Z.exe /LOG="%TEMP%\pdf-editor-setup.log"`.

1. **Checksum.** `Get-FileHash -Algorithm SHA256 .\pdf-editor-setup-X.Y.Z.exe`
   equals the line in `SHA256SUMS.txt`.
2. **Clean install.** No earlier PDF Editor. The setup installs into
   `%LOCALAPPDATA%\Programs\PDF Editor` without an administrator prompt.
   Untick LibreOffice for this check. Open a PDF, run OCR on a scan and
   convert a PDF to PNG.
3. **LibreOffice.** Without LibreOffice, the tasks page of a first install
   has a ticked LibreOffice choice. Unticked: the setup finishes and Office
   conversion shows the download link. Ticked: see checks 3 to 6 in
   section 5. An update and a silent setup never install it.
   In the installed app, open Settings > Components without LibreOffice and
   click **Install**. Windows asks for administrator rights, no console window
   shows, and the row then says Installed.
4. **OCR language.** In Settings > Components, install French. The row shows the
   percent and then Installed. Run OCR on a scan with `eng` and `fra`, with no
   restart. Start another download, cut the network, and look for the reason
   in the row.
5. **Old MSI.** With the old MSI installed, the setup stops with the
   uninstall message and changes nothing.
6. **Update from an older test build.** Install an older test setup,
   create settings, a project and a signature. Leave **Check GitHub for
   new versions** on in Settings > Updates. With the new release published, Updates
   shows **Update to X.Y.Z**. Leave a document with unsaved changes open and
   click it: the unsaved-changes dialog **Install the update?** comes first,
   and lists that document. Then the app downloads,
   checks and starts the setup and closes. The setup shows only its
   progress, updates in place and starts PDF Editor again; the data stay.
7. **Cancel.** Run the new setup by hand over the older version. The page
   before the install names both versions. Click Cancel and confirm. The
   installed version still starts and the data stay.
8. **Uninstall combinations.** Settings > Apps > Installed apps > PDF Editor
   > Uninstall. The uninstaller asks two questions, both default No:
   - No, No: all data stay.
   - Yes, No: settings, database, projects, presets, OCR languages,
     thumbnails, logs, downloaded update setups, `base-copies` (the app's
     own copies of documents) and WebView data go; signatures stay.
   - No, Yes: only the signatures go.
   - Yes, Yes: both go.
   In every case your PDF files and files PDF Editor did not create stay,
   except in the WebView2 profile `EBWebView`, which goes as a whole
   (its PDF files stay). A
   silent uninstall (`unins000.exe /VERYSILENT`) asks nothing and keeps all
   data. The file associations are gone after each uninstall.
9. **Publish.** Publish the draft release only after steps 1 to 8 and the
   checks in sections 3 to 5 pass,
   and not while the release workflow runs: the job reads the draft state
   once, just before it uploads.
   Only then does the update check of installed apps see it.

## 3. Forms and display checks (owner)

Use synthetic documents on the test user or virtual machine from section 2.
Complete these checks before publishing the draft release.

1. **Reader round trip.** Create and save a text field and a checkbox. Open
   the PDF in Edge, type into the text field, check the checkbox and save.
   Reopen it in PDF Editor and verify both values. Repeat in Acrobat Reader
   if it is installed.
2. **Display and keyboard.** Check light and dark themes at 960 x 600,
   1280 x 800 and 1440 x 900. Verify visible keyboard focus and the longest
   button labels of each language in the list. Check Settings at 200% text zoom:
   text and controls must not be clipped.
3. **Shortcuts in the real window.** With a Slovak keyboard layout check
   Ctrl+plus, Ctrl+minus and Ctrl+0 on the main block and on the number block,
   and Ctrl+2 on the main block.
   Check Ctrl+O and Ctrl+W: with an unsaved note Ctrl+W asks first, and with
   no open document it does nothing and the window stays. In Settings >
   Keyboard shortcuts give one tool a key with AltGr (refused) and one with
   Ctrl (it opens the tool). Restart the app: the key is still there.
4. **Fonts on your own PC.** A virtual machine has few fonts, so do this check
   on the PC that you use. In Edit > Annotations > Text box open the font list:
   it opens at once, five fonts are on top, each font shows in its own look, and
   one line says how many fonts are not shown. Scroll the whole list and look
   for a name that is wrong or cannot be read. Choose a font from a `.ttc` file
   (Cambria, MS Gothic) for one text box and a usual font for another one, type
   `Žltý kôň 123` in both and save a copy. Open the copy in Edge: both texts have
   the font that you chose.
5. **OCR in the open document.** Use a real scan of your own with at least two
   pages; it stays on your PC. Open it, add a note and go to page 2. Edit >
   Text says that the page is an image. Click **Run OCR on this page** and save
   under a new name. The tab stays open, the note is still there, search finds a
   word of page 2, and the text lies over the picture when you select it. Then
   run **More options** > **Whole document**: the card counts the pages, a
   **Save** during the run waits and the card says so, and the result says
   that it skipped page 2. Run it once more and click **Cancel OCR**: the file is as
   before, and Task Manager shows no `tesseract.exe` after a few seconds.
6. **New shapes on the page.** Open a PDF with text and one with a turned page.
   In Edit > Annotations add a highlight, a rectangle, a line and an ink
   drawing: each one shows on the page at once and is selected. Drag each one
   to a new place and change its size with a handle, then press Ctrl+Z and
   Ctrl+Y: each drag is one step. **Save** under a new name: each shape stays
   at its place on the page and shows one time. Close the tab and open the
   saved file again, also in Edge: each shape is there one time, at the new
   place.
7. **Shapes and a signature on paper.** Add a dashed rectangle, a line with an
   arrow, a note, a straight ink stroke and a picture signature, and **Save**.
   The page shows each one as before the save. Print the page from PDF Editor
   and from Adobe Acrobat Reader: all five are on both papers.
8. **Signature, stamp and watermark.** In **Edit -> Picture signature** draw a
   signature in the dark theme: the line is dark on white. Place it on the
   page. In **Edit -> Stamp and watermark** select **From a picture** and take a photo
   of a stamp on white paper: the photo is upright, and the text of the page
   shows through the stamp after **Remove white background**. Place it, and
   **Save**. Select **On all pages**, choose a stamp from a text and select **Put
   on the pages**. Each page has the watermark in its middle. **Undo** takes it
   back, **Redo** brings it again. Close the tab and open the saved file again,
   also in Edge: the signature and the stamp are there one time, and the
   watermark is on each page.

## 4. Save checks (owner)

Use two synthetic PDF files on the test user or virtual machine from
section 2: `<source>`, a PDF with a form field, and `<target>`, a copy of
it in the same folder. To hold `<target>` open, run in PowerShell
`$f = [System.IO.File]::Open("<target>", "Open", "Read", "None")`, and
`$f.Close()` to let it go. Note `Get-FileHash <target>` before each check.

1. **Locked Save target.** Open `<source>`; do not open `<target>`. Type
   a form value and add an annotation in `<source>`; both are unsaved now.
   Hold `<target>` open, click **Save** and choose `<target>`. The toast
   says **PDF not saved.** and "The file is open in another program. Close
   it there, then try again." The hash of `<target>` is unchanged, and the
   value and the annotation are still unsaved (the tab still shows the
   unsaved mark, and the close dialog lists the document). Let the file go,
   click **Save** and choose `<target>` again: it saves, and the hash of
   `<target>` changes.
2. **Locked shown file.** After the save of check 1 the tab shows
   `<target>`. Type another value; it is unsaved. Hold `<target>` open and
   click **Save**. The save must read `<target>` first and cannot. The
   toast says **PDF not saved.** and the same cause as in check 1. The hash
   of `<target>` is unchanged, and the new value is still unsaved. Let the
   file go and click **Save** again: it saves.
3. **Locked tool output.** Close the tab, and open `<source>` in a new
   tab. Hold `<target>` open. Run Compress and Optimize on `<source>` and
   choose `<target>` as the output. In the tab, change a text with
   Edit -> Text, save the edit and choose `<target>`. Each of the three
   shows the same cause as in check 1, and the hash of `<target>` is
   unchanged. Let the file go.
4. **Pipeline.** Make a pipeline with one **Save** step: its
   **Output folder** is the folder of `<target>`, and its
   **Name template** is the file name of `<target>`. Hold `<target>` open and run the
   pipeline on `<source>`. The run dialog shows the same cause as in
   check 1 in its message and in the row of the file. The hash of
   `<target>` is unchanged. Let the file go.
5. **Print after a save.** Print `<source>` with **Original only** and
   note the first page in the print preview. Change that page (for
   example add an annotation), save over the same file and print again
   the same way: the print preview shows the changed page.
6. **Work folder.** After the checks, `%APPDATA%\PdfEditor\PdfEditor\data\work`
   holds no work file of these runs, and `%TEMP%` holds no new folder
   whose name starts with `pdf-editor-diff-` and no new pipeline folder.

7. **Automatic save.** In Settings > Saving and opening set **Save
   automatically into the file** to 1 minute. Open `<source>`, add a note and
   wait two minutes: the hash of `<source>` is unchanged and the unsaved mark
   stays. Click **Save** and choose `<target>`. Add a second note and wait: in
   less than two minutes the unsaved mark goes away with no message. Open
   `<target>` in another PDF reader: it shows both notes, each one time. Close
   the reader. In PDF Editor press Ctrl+Z: the second note goes away. Press
   Ctrl+Y: it is there again. Click **Save** and look in the reader again:
   both notes are there one time.
8. **Automatic save, failure.** In the tab of check 7, hold `<target>` open,
   add a note and wait three minutes: one message says that the file is open
   in another program, and only one. The note is still unsaved. Let the file
   go: in less than two minutes the unsaved mark goes away.
9. **Automatic save, close.** In the same tab add a note, wait for the
   automatic save, add another note and press Ctrl+W: the question gives the
   time of the automatic save. Choose **Continue without saving**: `<target>`
   holds the first of the two notes and not the other one.
   `%APPDATA%\PdfEditor\PdfEditor\data\base-copies` holds no file.
10. **Automatic save, crash.** Open `<target>`, add a note, click **Save** and
    choose `<target>`. Add a second note and wait for the automatic save. Add
    a third note and wait 15 seconds. End PDF Editor in the Task Manager.
    Start it and open `<target>`: it offers to restore the work. Restore, then
    click **Save**: each of the three notes is in the file one time, and
    `base-copies` holds no file.
11. **Signed file.** Use a PDF with a real signature, `<signed>`, and write
    down its hash and its time. Open it: the footer says that nothing was
    changed after the last signature. Add a note, click **Save** and choose
    `<signed>`: a dialog says that the file is signed and stays as it is.
    Click **Choose another name** and give a new name, `<copy>`. The footer
    now says that the signature no longer matches. Add a second note and wait
    two minutes: the unsaved mark goes away with no message. The hash and the
    time of `<signed>` are as before. Open `<signed>` in Adobe Reader: its
    signature is as before.
12. **Automatic save, window close.** Close every tab. Open `<target>`, add a
    note, click **Save** and choose `<target>`. Add a second note and wait for
    the automatic save. Close the window with the X: no question comes, and
    `base-copies` holds no file.
13. **Save to send.** Open a PDF form with text fields. Fill it with Slovak
    letters (`Ľubomír Šťastný, Žiar nad Hronom, dĺžka`), tick a check box, put
    a stamp and a note on the page, and do not save. Choose **More tools >
    Save to send**. The list names the form fields, the stamp and the note
    with its text. Save the copy and send it to yourself. Open the copy from
    the mail in Adobe Reader: every letter is there and whole, no field can be
    filled in, and no stamp can be moved. The document in PDF Editor still has
    its unsaved items. Then use `<signed>` from check 11: the app makes no copy
    before you tick **Make a copy with no signature**, and the hash of
    `<signed>` is as before.
14. **Sign with certificate.** You need a certificate with a private key in
    Windows. A test certificate is enough; delete it after the check. Open a
    PDF, add a note, do not save, and choose **More tools > Sign with
    certificate**. The list shows your certificate and asks for no PIN. Choose
    it, click **Sign** and give a new name. The dialog says that the signed
    copy is saved, and **Show in Explorer** shows it. Open it in Adobe Reader:
    Reader shows one signature and says that the document was not changed after
    it. An unknown signer is right for a test certificate. Open the signed file
    in PDF Editor, sign it again with nothing unsaved, and look in Adobe
    Reader: both signatures say that nothing was changed. Then fill in a form
    with the letters `ľščťžýáíé`, sign it with **Sign with certificate** and
    open it in Adobe Reader: the signature shows, every letter of the fields
    shows, and Reader does not ask to save the file when you close it. Then use
    **Save to send** with **Sign the copy with a certificate** on a filled form: Reader
    shows the signature and every letter of the form.
    When you have a smart card, do it once with the card: count the PIN windows
    (one is expected), close the PIN window once (no file and no error), and
    pull the card out before you click **Sign** (a message about the card, and
    no file). With no card, the release notes must say that nobody tested the
    signature with a smart card.

## 5. Owner install checks for 1.2.0

No agent runs a setup, so nobody has seen the setup of 1.2.0 work before
these checks. The tests read the setup script only. Use a virtual machine
with a snapshot, or a test Windows user. Start every setup with
`/LOG="%TEMP%\pdf-editor-setup.log"` and keep the log of a check that fails.

A quick look at the settings file, in PowerShell:
`Format-Hex "$env:APPDATA\PdfEditor\PdfEditor\data\settings.json"`.

### First install (no PDF Editor, no LibreOffice)

1. **Tasks page.** Expected: the setup is in English and shows no language
   dialog. One page has these choices, all ticked: desktop shortcut, Start
   menu, OCR with Slovak, Czech, German and Polish, LibreOffice. WebView2
   shows only when it is missing. Below them is the list **Language of PDF
   Editor** with ten languages; the Windows language is chosen, or English
   (United Kingdom) when the list does not have it. No text is cut and
   nothing overlaps. Look at 100% and at 150% display scale, and with
   WebView2 missing (the longest page).
2. **Taskbar icon.** While the setup runs, look at the taskbar. Expected:
   the PDF Editor icon, sharp, on the setup button, on the wizard pages and
   during the copy. If the icon is still wrong, make a screenshot and note
   the display scale and whether the button is grouped with another one.
   The change in 1.2.0 (small icon frames as BMP) is the first of three
   candidates; the other two are the grouping of the temporary `.tmp`
   process and a missing AppUserModelID.
3. **LibreOffice, prompts.** Leave LibreOffice ticked and continue. Expected:
   no message box, no console window and no winget window. The setup shows
   "Installing LibreOffice. This can take several minutes...". Windows shows
   its own small progress window and asks for administrator rights. Count
   the administrator prompts: one is expected, a second one is possible for
   the Visual C++ Runtime. Do it once as an administrator user and once as a
   standard user.
4. **LibreOffice, result.** Expected: the log has
   `LibreOffice: winget exit code 0`, the last page has no LibreOffice note,
   and PDF Editor converts a DOCX to PDF.
5. **LibreOffice, refused.** On a fresh snapshot, answer No to the
   administrator prompt. Expected: the setup finishes. The last page says
   that LibreOffice was not installed, with a code and the download page.
   The text is complete and does not cover the box **Start PDF Editor**. PDF
   Editor starts.
6. **LibreOffice, no winget or no internet.** On a fresh snapshot, turn off
   the App execution alias of winget (Settings > Apps > Advanced app
   settings), or cut the network. Expected: the same as in check 5, with
   "Windows has no winget" or a code.
7. **WebView2 missing.** On a Windows 10 machine without WebView2. Expected:
   its choice is ticked; with it, PDF Editor starts after the setup. With it
   unticked, the last page names the WebView2 download page and has no box
   **Start PDF Editor**.
8. **Start.** Leave **Start PDF Editor** ticked and finish. Expected: one
   window of PDF Editor, not two.
9. **Settings file.** Choose a language that is not the default. Expected:
   right after the setup, before PDF Editor starts, `settings.json` holds
   `{"start_language":"<code>"}` and its first byte is `7B` (no byte order
   mark). PDF Editor then shows the first-start line, and no message about
   damaged settings. PDF Editor starts in that language when it has it, else
   in English (UK).
10. **Unticked choices.** On a fresh snapshot, untick the desktop shortcut,
    the Start menu entry, German and Polish. Expected: no shortcuts, and
    `resources\tessdata` in the program folder holds `eng`, `slk` and `ces`
    only. OCR in English works.
11. **Uninstall.** After check 1 and after check 10. Expected: no shortcut
    stays on the desktop or in the Start menu, and
    `%LOCALAPPDATA%\Programs\PDF Editor` is gone. LibreOffice stays.
12. **Kept settings.** Uninstall with No and No, note
    `Get-FileHash` of `settings.json`, and install again with another
    language. Do not start PDF Editor. Expected: the hash is the same.
13. **Silent first install.** On a fresh snapshot without LibreOffice, run
    the setup with `/SILENT`. Expected: only a progress window. The desktop
    shortcut and the Start menu entry are there. No LibreOffice install and
    no start of PDF Editor.
14. **Silent, no WebView2.** On a machine without WebView2, run it with
    `/SILENT`. Expected: the setup ends with no window and no installed
    file, and the exit code is not 0.

### Update from 1.1.0

15. **Full wizard once.** Install 1.1.0 without the desktop shortcut, change
    some settings, then update to 1.2.0 (from the app after the release is
    published, or by hand before that). Expected: the wizard opens. It has
    no tasks page. The page before the install names 1.1.0, 1.2.0 and the
    folder. The settings, projects and signatures stay. There is still no
    desktop shortcut, the Start menu entry is there, and all five OCR
    languages are there. The setup installs no LibreOffice and no WebView2.
    `settings.json` is not changed by the setup.
16. **First-start line.** The user of check 15 never answered the update
    question in 1.1.0. Expected: 1.2.0 shows the line. A user who turned the
    check on or off in 1.1.0 does not see it, and the choice stays.

### Update from 1.2.0 to a later version

17. **Silent update.** Install 1.2.0 with German and Polish unticked and
    without LibreOffice. Leave PDF Editor open, and run a test setup of a
    later version (1.2.1) in PowerShell with
    `/SILENT /SUPPRESSMSGBOXES /NORESTART`, the arguments that the app uses.
    Expected: one progress window, no page, no question, no console. PDF
    Editor closes. After the update exactly one window of PDF Editor opens,
    with the new version in Settings > About. German and Polish are still
    not installed, the shortcuts are as before, there is no LibreOffice
    install, and `settings.json` has the same hash.
18. **From the app.** At the first release after 1.2.0, do the same with
    **Update to X.Y.Z**. Expected: as in check 17.
19. **Reinstall and downgrade.** Run the same setup again, then the 1.2.0
    setup over 1.2.1. Expected: no tasks page; the page before the install
    says "Setup installs it again", then "Setup replaces it with the older
    version". Cancel changes nothing. With `/SILENT`, the older setup
    changes nothing and its exit code is not 0.

### Update line and cleanup

20. **First-start line.** Expected: it shows with a ticked box until you
    click OK, also after a restart, and never again after that. With the box
    unticked, Settings > Updates shows the check as off.
21. **Close question.** Use a test build with a version below the latest
    release, so that **Update available** shows. Click the X. Expected:
    **Remind me later** hides the line until the next start. **Skip this
    version** hides it after a restart too. **Don't show again** hides it
    for good; Settings > Updates still shows the update, and **Show the
    update notice again** brings the line back.
22. **Updates folder.** After an update from the app, look in
    `%LOCALAPPDATA%\PDF Editor\updates`. Expected: one folder
    `pdf-editor-update-<random>` with the setup. Close PDF Editor and set
    the folder and its file 8 days back:
    `Get-Item <folder>\*, <folder> | ForEach-Object { $_.LastWriteTime = (Get-Date).AddDays(-8) }`.
    Start PDF Editor. Expected: the folder is gone. A folder that is not
    changed this way stays, and so does an old one that holds another file.
