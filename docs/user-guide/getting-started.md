# Getting Started

PDF Editor is a self-contained Windows desktop app. It needs Windows 10 or 11, 64-bit. It works on your documents only on your machine: no accounts and no cloud. It asks GitHub for a new version at start; you can turn that off on the first start or later in Settings.

## Install

1. Download `pdf-editor-setup-X.Y.Z.exe` and `SHA256SUMS.txt` from the GitHub release. The setup is not signed: compare `Get-FileHash -Algorithm SHA256 .\pdf-editor-setup-X.Y.Z.exe` with the line in `SHA256SUMS.txt`.
2. Run the setup. It installs for your Windows user only, into `%LOCALAPPDATA%\Programs\PDF Editor`, without administrator rights.
3. If the old MSI version is installed, the setup stops and asks you to uninstall it first (Settings > Apps > Installed apps > PDF Editor). Your settings, projects and signatures stay.
4. One page of the setup holds all choices, and every choice is ticked: a desktop shortcut, a Start menu entry, the languages for text recognition (Slovak, Czech, German, Polish; English is always installed), LibreOffice and the language of PDF Editor. The app starts in that language when it has it: English (UK), English (US) or Slovak. For another choice it starts in English (UK). LibreOffice shows only when it is missing. You need it only to convert Office files. It is about 350 MB from the internet, and Windows asks for administrator rights. Without it, Office conversion shows the download link. You can add an OCR language or LibreOffice later in Settings > Components.
5. The last page of the setup offers to start PDF Editor. Later, start it from the Start menu, from the desktop or by opening a `.pdf` file with "Open with" (file associations are set during install). The setup never makes PDF Editor your default PDF app.

Details: [packaging/INSTALL.md](../../packaging/INSTALL.md).

## Update

With **Check GitHub for new versions** on (Settings > Updates, on until you turn it off), the header shows a quiet **Update available** line when a newer release exists. Click it to open Settings, then click **Update to X.Y.Z** in Settings > Updates. The app asks about unsaved work, downloads and checks the setup, starts it and closes. The setup asks nothing, shows its progress, keeps your data and your earlier choices, and starts PDF Editor again. The step from 1.1.0 to 1.2.0 shows the full wizard once.

The X on the **Update available** line asks what to do: **Remind me later** (the default), **Skip this version** or **Don't show again**. The update stays in Settings > Updates in every case. **Show the update notice again** in Settings > Updates brings a hidden line back.

## Uninstall

Settings > Apps > Installed apps > PDF Editor > Uninstall. The uninstaller asks whether to remove your app data and, separately, your saved signatures. Both answers default to No. Your PDF files are never removed. With the app data go also the copies of documents that the app made for its automatic save.

## First run

One line below the header has a ticked box **Check for new versions on GitHub** and **OK**. Untick the box before you click OK if you do not want the check. The app asks GitHub nothing on its own until you answer. The line does not come back after that.

The app walks you through a short onboarding tour of Home, the tools and the settings. You can replay it at any time: press **F1** (or click the question mark in the top bar) and choose **Show tour again**.

The header has four tabs: Home, Projects, Pipeline and Settings (last). The sun and moon switch changes between Light and Dark; Settings > Appearance also has System. **Ctrl+comma** opens Settings. The help panel (**F1**) has a search field, short topics and the list of all keyboard shortcuts.

**Keyboard shortcuts.** **Ctrl+O** opens a PDF and **Ctrl+W** closes the tab. When the document has unsaved work, the app asks first. A round dot on a tab means that its document has unsaved work. After you close the last tab, the app shows Home. In Settings > Keyboard shortcuts you can change most keys: click **Change** and press the new key. **Esc** cancels. You can also give each tool a key of its own. A key that another command uses is refused, and the message names that command. The keys for the pages in Organize are in the same list; they work only in its grid ([Organize](tools.md#organize)).

## Home

Home has **Open PDF** and two groups of tools:

- **Work in a document**: Edit, Organise, Crop and Compare. They open in the workspace, with a tab for each document.
- **Work with files**: Merge, Split, Extract Pages, Compress, Optimise, Convert and Unlock. You choose the files on the page of the tool, and the result is a new file.

**Recent files** below the tools shows the last four files that you opened, with the name and the last folders. **Show more** adds rows, up to 24. Click a name to open the file. **Remove from list** takes the row away; the file on the disk stays. When a file is not found, the app says so and offers **Remove from list**. It keeps the row until you choose, because the file can be on a drive that is not connected now.

The tab **Home** is marked on Home and on the page of a tool. In the workspace the tab of the document is marked.

## Language

The button in the top bar shows the current language, for example **SK**. Click it, or press Enter or Space on it, and choose from the list. Settings > Appearance > **Language** has the same list. The app keeps your choice. Dates and numbers follow the language and country of the choice.

## Projects and Pipeline

- **Projects** lists your projects in a table with the name, the description and the date of the last change. Open a project to rename it, add or remove PDF files, attach pipeline presets, export it or import another one. **Delete** asks first and shows how many files and presets the project holds. The PDF files on disk are never deleted.
- **Pipeline** is the step graph. Add steps from the list on the left. The flow goes from left to right: drag from the dot on the right side of a step to the dot on the left side of the next one. Select a step to change its settings. **Run** opens a window where you choose files or a folder. Each file shows a mark and a word (Queued, Running, Done, Failed). A warning in the window names the steps that can remove parts of the PDF, such as the text layer or form fields. **Copy output path** copies the path of the first output file.

## Automatic save

After your first **Save** of a document, the app saves later changes into the same file on its own, every 5 minutes. In Settings > Saving and opening > **Save automatically into the file** you can choose another time from 1 minute to 4 hours, or **Off**.

- Before your first **Save** the app never writes into your file on its own.
- Undo and redo still work after an automatic save.
- The unsaved mark of the tab goes away when the file holds all your work. There is no other message when it works. When it fails, one message says why, and your work stays unsaved.
- When you close a document that has newer changes, the question names the time of the last automatic save. **Continue without saving** keeps the file as it was then.
- When a tool or another program replaces the file while you have unsaved work, the automatic save waits, and a line above the page asks what to do ([The file has a newer version](tools.md#the-file-has-a-newer-version)).
- The automatic save never breaks a digital signature. Your edits of a signed file go to a copy, and the automatic save goes on in that copy ([Signed files](tools.md#signed-files)).

After a crash, open the document again: the app offers to restore the work that was not saved. It keeps this work every 10 seconds, also when the automatic save is off.

## Where files go

- Output files default to the same folder as the input (or to your chosen "Save As" location).
- The list **Recent files** on Home stays when you close the app. It keeps the paths of the last 24 files, not the files.
- **Open last document at start** in Settings > Saving and opening opens the newest recent file when the app starts.

## Privacy

PDF Editor sends no document and no personal data. The only setting for the network is **Check GitHub for new versions** in Settings > Updates. It is on until you turn it off, and no automatic check runs before you answer the line of the first start. With it on, the app sends one request to the GitHub releases API at start, when you open Settings and when you click **Check now** (in About), and downloads a setup only after you click **Update**. With it off, the app makes none of these requests. Two downloads do not depend on this setting and start only after you click **Install** in Settings > Components: an OCR language from GitHub, and LibreOffice through `winget`. The setup downloads LibreOffice and WebView2 only when they are missing and their choices are ticked. These five are all network calls: the update check, the update download, an OCR language, LibreOffice and WebView2. The CSP is locked to `'self' ipc: http://ipc.localhost` and there is no telemetry, LLM, or analytics shipped in the binary. `scripts/test-privacy.ps1` checks that only one module of the app uses the HTTP client (`release_check.rs`).
