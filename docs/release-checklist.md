# Release checklist

How a PDF Editor release is made and accepted. The agents build and check.
The owner runs the setup and accepts the release. Nobody runs a setup on the
development machine: use a test Windows user or a virtual machine.

## 1. Build

1. Set the same `X.Y.Z` in `package.json`, `src-tauri/Cargo.toml` and
   `src-tauri/tauri.conf.json`. Update `CHANGELOG.md` and every
   version-bearing sentence (README, About text, install and checksum text).
2. Push the tag `vX.Y.Z` (signed). The workflow `.github/workflows/release.yml`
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
3. A manual run keeps the setup as the workflow artifact `setup` and
   creates no release.

## 2. Manual acceptance (owner)

Use a test Windows user or a virtual machine. Keep the setup log:
`pdf-editor-setup-X.Y.Z.exe /LOG="%TEMP%\pdf-editor-setup.log"`.

1. **Checksum.** `Get-FileHash -Algorithm SHA256 .\pdf-editor-setup-X.Y.Z.exe`
   equals the line in `SHA256SUMS.txt`.
2. **Clean install.** No earlier PDF Editor. The setup installs into
   `%LOCALAPPDATA%\Programs\PDF Editor` without an administrator prompt.
   Open a PDF, run OCR on a scan and convert a PDF to PNG.
3. **LibreOffice prompt.** Without LibreOffice, the setup asks "PDF Editor
   converts Office files with LibreOffice. It is not installed. Install it
   now?" with No as the default. No: the setup finishes and Office
   conversion shows the download link. Yes with `winget`: winget installs
   LibreOffice (an administrator prompt is normal), the log shows
   `LibreOffice: winget exit code`. Yes without `winget`: the browser opens
   the LibreOffice download page. A failure only shows a warning. A silent
   setup (`/VERYSILENT`) never asks.
4. **Old MSI.** With the old MSI installed, the setup stops with the
   uninstall message and changes nothing.
5. **Update from an older test build.** Install an older test setup,
   create settings, a project and a signature. Turn on **Check GitHub for
   new versions** in Settings > Updates. With the new release published, Updates
   shows **Update to X.Y.Z**. Leave a document with unsaved changes open and
   click it: the unsaved-changes dialog **Install the update?** comes first,
   and lists that document. Then the app downloads,
   checks and starts the setup and closes. The setup updates in place; the
   data stay; the setup offers to start PDF Editor.
6. **Cancel.** Start the update again and click Cancel in the setup
   wizard. The installed version still starts and the data stay.
7. **Uninstall combinations.** Settings > Apps > Installed apps > PDF Editor
   > Uninstall. The uninstaller asks two questions, both default No:
   - No, No: all data stay.
   - Yes, No: settings, database, projects, presets, OCR languages,
     thumbnails, logs and WebView data go; signatures stay.
   - No, Yes: only the signatures go.
   - Yes, Yes: both go.
   In every case PDF files and files PDF Editor did not create stay,
   except in the WebView2 profile `EBWebView`, which goes as a whole
   (its PDF files stay). A
   silent uninstall (`unins000.exe /VERYSILENT`) asks nothing and keeps all
   data. The file associations are gone after each uninstall.
8. **Publish.** Publish the draft release only after steps 1 to 7 and the
   checks in sections 3 and 4 pass,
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
   English and Slovak button labels. Check Settings at 200% text zoom:
   text and controls must not be clipped.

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