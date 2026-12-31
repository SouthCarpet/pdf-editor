# Changelog

## Unreleased

For Windows 10 and 11, 64-bit. The update from 1.1.0 shows the full setup
wizard once, because version 1.1.0 starts it. Later updates run on their own.

### A removed page is gone from the file (plan 177 A6)

**Please read this if you sent a PDF after you took pages out of it.** In
version 1.1.0 and earlier, Extract, Split and Organize (also their Pipeline
steps) hid a removed page but left its content in the new file. Nobody saw the
page in a PDF reader, but its text, its pictures and the values of its form
fields were still in the file, and a person with the right program could read
them. If such a page was private, make the file again with this version from
the original, and send the new one.

- A removed page now leaves nothing in the new file: not its text, pictures,
  comments, attached files, form values, tags or article parts.
- A bookmark or a link to a removed page goes or leads nowhere. It never leads
  to another page. The other bookmarks, links and page labels still work.
- A form field with a box on a kept page keeps its value and that box.
- Pages that 1.1.0 left behind in a file go at the next change of its pages in
  Organize, Extract or Split.
- A part of a Split holds only what its pages need. A part of one page from a
  file of 200 pages with pictures was as large as the whole file.
- When the app cannot read what a kept page shows, it cannot know which
  pictures belong to the removed pages only. Then it stops, names the page and
  writes nothing.

### Organize uses the page area (plan 177 A6)

- One grid shows each page once, with its number and one selection. In 1.1.0
  the same pages were in the strip, in the page view and in a narrow panel.
  The strip and the page view come back when you leave Organize, at the page
  on which you worked.
- A card says the new place of its page, and the old one when it differs. A
  deleted page stays visible until you apply the changes, and you can put it
  back.
- The tools for the selected pages are above the grid, with words. New: move
  the pages to a place by its number.
- **Apply changes** is always in view and says how many changes wait. It is off
  when nothing changed, or when no page would be left.
- Dragging a page works again. In 1.1.0 the window kept the drag for files
  from Windows. The grid scrolls at its edge under a held page.
- Everything works with the keyboard, and the list of shortcuts has the keys.
- A document with 1,000 pages opens and scrolls: only the pages in view and a
  few rows around them are drawn.
- The waiting changes stay when you switch to another tab. In 1.1.0 they were
  lost there, and the app did not ask about them when you closed the document.
- A turn is added to the turn that the page already has, as the screen shows.
  In 1.1.0 a page that was turned in the file got a wrong turn. The Rotate step
  of a Pipeline does the same now: 90 turns the page by 90 degrees more.
- **Insert from PDF** says when the file needs a password, and changes nothing.

### Setup and updates (plan 177 A2)

- The setup asks everything on one page, and every choice is ticked: the
  desktop shortcut, the Start menu entry, the OCR languages Slovak, Czech,
  German and Polish (English is always installed), LibreOffice and WebView2
  when they are missing, and the language of PDF Editor. No message box
  comes during or after the install. The old MSI still stops the setup with
  a message.
- The setup installs LibreOffice with `winget` in the background, with no
  console window. Windows shows its own small progress window and asks for
  administrator rights. A failure is named on the last page.
- The setup speaks English only. It no longer has Slovak texts.
- An update, a reinstall and a downgrade show no page of choices. They keep
  the earlier choices and install no LibreOffice and no WebView2.
- A first install stores the chosen language in `settings.json`
  (`start_language`), only when that file does not exist. PDF Editor reads
  it on the first start (see **Interface languages**).
- **Update** in Settings starts the setup silently: it asks nothing, shows
  its progress and starts PDF Editor again.
- Updates download into `%LOCALAPPDATA%\PDF Editor\updates`, no longer into
  `%TEMP%`. At each start the app deletes downloaded setups that are older
  than 7 days, also the ones that 1.1.0 left in `%TEMP%`. The uninstaller
  deletes the folder when you remove the app data.
- The update check is on until you turn it off. The first start shows one
  line where you can turn it off, and no automatic check runs before you
  answer. A choice that you saved in 1.1.0 stays.
- The **Update available** line has an X: **Remind me later**, **Skip this
  version** or **Don't show again**. Settings can show the line again.
- The icon of the app and the setup stores its small sizes as BMP, to give
  the setup the right icon in the taskbar.

### Interface languages (plan 177 A3)

- The app can hold ten interface languages. It has three today: English
  (UK), English (US) and Slovak.
- The **EN / SK** switch in the top bar is now a list of languages. Settings
  has the same list.
- On the first start the app takes the language that you chose in the setup,
  then the language of your system, then English (UK). A language that the
  app does not have yet opens in English (UK).
- A choice from 1.1.0 stays. An earlier **English** becomes English (US) when
  your system uses it, else English (UK).
- English (UK) uses British spelling. English (US) keeps the American words.
- Dates and numbers follow the language and country of your choice. Slovak
  shows a decimal comma.
- Tool options, pipeline steps and their progress, Edit -> Annotate, Edit ->
  Text, file dialogs and the session question show in your language.

### OCR languages and Components (plan 177 A3)

- Settings has a new section **Components**. It replaces **OCR languages**.
- The OCR lists show only the languages whose files are there. A language
  that you did not install no longer shows in Settings, in the scan dialog
  and in the OCR options.
- **Install** downloads one of 12 OCR languages from GitHub: English, Slovak,
  Czech, German, French, Italian, Polish, Spanish, Portuguese, Hungarian,
  Ukrainian and Dutch. The app checks the size and the SHA-256, shows the
  progress and can cancel. The language works with no restart.
- OCR now uses the languages that you add yourself. 1.1.0 showed them in the
  list, but Tesseract did not find them.
- **Add language file** refuses a file whose name is no language code, and an
  empty file. A copy that stops leaves no language.
- LibreOffice has a row with its state and an **Install** button. It runs the
  same `winget` command as the setup.
- OCR says which language is missing before the first page. Without English it
  starts with the first installed language and says so.
- When you replace the file of a language, OCR reads the pages again. In 1.1.0
  it gave the earlier text.
- When Tesseract cannot load the file of a language, OCR stops and names the
  language. In 1.1.0 it read the pages without that language and said nothing.

### Saving (plan 177 A3)

- The saves of one document run one after another. In 1.1.0 a second **Save**
  before the first one ended could write the same note twice.
- The app can save into your file on its own. Settings > Saving and opening
  has **Save automatically into the file**: Off, or every 1, 2, 5, 10, 15
  or 30 minutes, or every 1, 2 or 4 hours. The default is 5 minutes. It starts for a
  document after your first **Save** since you opened it.
- Undo and redo still work after an automatic save, and the unsaved mark goes
  away. A good automatic save shows no message; a failed one shows one
  message with the cause, and your work stays unsaved.
- An automatic save waits while a tool panel holds a change that you did not
  apply. It never breaks a digital signature.
- A save never writes over a file that another program changed, moved or
  deleted after your last save. **Save** then asks for a path. This check
  starts with the first **Save**.
- The question about unsaved changes names the time of the last automatic
  save.
- From the first automatic save to your next **Save** the app keeps a copy of
  the earlier file in `%APPDATA%\PdfEditor\PdfEditor\data\base-copies`. It
  deletes the copy at your next **Save**, when you close the tab and when you
  close the app. After a crash or an end of the app by Windows, the next start
  deletes it, or it stays until you answer the recovery question. The
  uninstaller deletes the folder when you remove the app data.
- The recovery offer after a crash also restores work on a file that the app
  saved automatically, and puts no item into it twice. When that file was
  changed or is missing, the offer says so and restores nothing. It no longer
  comes back when you switch between tabs.

### Signed files (plan 177 A5)

- The app no longer replaces a file with a digital signature. This holds for
  **Save**, the automatic save, each tool, Pipeline and Convert. In 1.1.0 a
  save broke the signature after a short warning. Now the app asks for another
  name, and it asks before a tool starts its work.
- The row of the document tabs says what the app found: nothing changed
  after the last signature, something was added after signing, the file was
  changed, or the app cannot check the signature. The app does not say who
  signed and does not judge the certificate.
- Your edits go to a copy, and the next saves and the automatic save go into
  that copy. The warning "Saving changes invalidates digital signatures" is
  gone, also for a PDF with an empty signature field.

### Save to send (plan 177 A5)

- **More tools > Save to send** makes a new PDF of the open document in which
  your items and the form are part of the page. It has the unsaved items too.
  The document, its unsaved items and its Undo stay as they are.
- A list shows what is in the finished copy: the items that are now part of the
  page, the texts of comments and the hidden items that are not in it, the links
  and layers that stay, and what to check before you send.
- **Leave the notes out of the copy** leaves out the icons of the notes too.
- The app writes the text of a form field into the page itself, with every
  letter of the ten interface languages. When no font on the PC has a letter,
  it makes no copy and names the field.
- For a signed file the app makes no copy before you confirm that the copy has
  no signature. The signed file does not change.
- The copy never replaces a file that is open in PDF Editor.
- **Sign the copy with a certificate** signs the finished copy as the last
  step. When the signature fails, no copy is saved.

### Sign with certificate (plan 177 A5)

- **More tools > Sign with certificate** makes a new PDF of the open document
  with your digital signature (PAdES B-B). The document stays as it is.
- The list shows the certificates that Windows links to a private key, with the
  name, the issuer and the last day. A certificate that cannot sign has its
  reason beside it. The list asks for no PIN.
- The key stays in Windows or on its card, and the app sees no PIN. It signs
  with RSA and ECDSA P-256 keys.
- With nothing unsaved, an older signature in the file stays right. Unsaved
  items break it in the new file, and the app asks first.
- The app asks before it signs with a certificate that is out of date or that
  starts later.
- A signed form keeps its fields. The app draws the text of each field into the
  new file before it signs, so Adobe Reader shows the signature and every
  letter. When no font on the PC has a letter, it stops before the PIN and names
  the field. A form with an older signature that needs this drawing is refused,
  and the message names Save to send.
- The app reads the signed file again before it saves it. A cancel or an error
  leaves no file.
- The signature does not show on the page and has no time stamp of a server.
  Nobody tested it with a smart card yet ([Known issues](KNOWN_ISSUES.md)).

### A newer file keeps its content (plan 177 A6)

- **Lost work in 1.1.0:** when a tool, a Pipeline or another program replaced
  the file of an open tab, the tab went on with the old content. **Save as**
  with the same name, or a tool of the tab, then wrote the old content over the
  newer file and did not ask.
- Now a tab with nothing unsaved reads the file again. The app looks when its
  window gets the focus, when a job ends, when you go to the tab and before
  each save.
- A tab with unsaved work keeps its content. A line above the page says that
  the file has a newer version, with **Save as a new file** and **Open the
  newer version**. Your unsaved work starts from the version that you saw, so
  nothing moves to a wrong place.
- A **Save** to the name of the newer file asks. The first button saves a new
  file. An automatic save waits and says why.
- When the file is gone, or its disk is missing, the line says that.
- For this the app copies the file at your first unsaved change into
  `%APPDATA%\PdfEditor\PdfEditor\data\base-copies`, no longer at the first
  automatic save. It deletes the copy at your next **Save** and when you close
  the tab.

### Pipeline (plan 177 A6)

- The flow goes from left to right: the input of a step is at its left side and
  the output at its right. A new step stands to the right of the last one, not
  over it, and comes into view.
- A preset of 1.1.0 opens with the places that you gave its steps. **Arrange
  left to right** puts them in a line when you want that.
- The page fits the window and never scrolls. The presets and **Run** are above
  the canvas, not over the steps. The text of a step has 12 px or more at each
  zoom.
- A warning is a sentence: from which step to which, and what can get lost. The
  panel on the right lists all of them, the mark on the line has the same
  sentence as its name, and the run window repeats it. A selected connection has
  a **Remove connection** button.
- A new step gets a line from the selected step, or from the only step that has
  no line out. So you can build a flow with the keyboard alone.
- A flow with parts that no line joins does not run, and a message names one step
  of each part. In 1.1.0 the parts worked on the same files and their steps
  could mix. A saved preset with two parts still opens.
- The step **Watermark** is not in the list of steps any more. It never worked.
  A preset that has it opens, says that the step does not run, and keeps its
  text. The run stops before the first file.
- The new step **Stamp** puts a saved stamp on all pages, the first or the last
  one: at one of nine places, with your width and opacity. When the stamp is
  gone or its picture is damaged, the run stops before the first file.
- The run says when a file has a digital signature that does not match its
  result. The signed file stays as it is.
- Page numbers start from 1 in each step. Crop and Insert blank counted from 0.
  A preset of 1.1.0 keeps its pages: only the number that you see is another one.
- The lists of the page steps and the numbers of the crop box can be typed. In
  1.1.0 the field lost a comma at once. A list that the app cannot read says so.
- A new OCR step, and OCR in Optimize, start with the languages of your last
  OCR, as OCR of an open document does. A preset keeps its own languages.
- The line under a step with an empty field has no empty brackets and no loose
  sign. A Reorder step with no order said "order []"; now it says "0 pages".
- **Delete** removes the selected step or connection. Before, only Backspace
  did. The names of the canvas buttons are in your language.

### Results that lose no data (plan 177 A6)

- **Changed pages in 1.1.0:** Merge and **Insert blank page** could make a page
  lose its fonts, its size, its crop or its turn. This happened with a PDF that
  keeps these values for a group of pages. Merge could also lose a part of the
  first file, for example the text of a page. Both now keep each page as it was.
- **Lost pages in 1.1.0:** Compress, the PDF/A step of Optimize, the PDF/A
  export and the same steps of a Pipeline said "done" for a damaged PDF and
  wrote a file with fewer pages or with empty pages. A file with an unknown
  password became one empty page. Now the app compares each such result with
  its input. When pages are missing, or a page lost its content, it says so,
  writes no file and changes none.
- Each other tool that writes a new PDF counts the pages of its input first:
  each option of Optimize, each format of Export, OCR, Rotate, Stamp, Save to
  send and Convert to PDF. In 1.1.0 some of them left out a page that is
  missing from a damaged file and said "done".
- Export gives every page of a PDF that holds a wrong number for its pages. In
  1.1.0 a text of such a file stopped after that number of pages.
- A PDF with more than 512 bytes after its end opens. A mail program or a web
  server can add such bytes. 1.1.0 said that the file is corrupted.
- A PDF whose last save was cut says that it is corrupted. 1.1.0 could open it
  as the version before that save and said nothing.
- **Lost results in 1.1.0:** a Pipeline gave its results the names of internal
  files (`crop_2_0.pdf`), and two results with one name left one file. Three
  files and the template `result` gave one PDF, and the run said "done". Now a
  result keeps the name of its input, two results of one run get ` (2)` and
  ` (3)`, and a result never replaces a file that the run reads. The run says
  how many files it wrote, counted on the disk.
- The name template of the **Save** step also takes `{ext}`, which the editor
  already named. A picture is never named `.pdf`.
- When a file of a list stops a run, its own row says why. Before, the first
  file had the error.
- An output folder with no drive no longer lands in the folder of the program.
  The run stops and names the folder.
- A PDF that opens only with a password gives the same answer in every tool:
  the tool stops before any work and names Unlock. In 1.1.0 some tools said
  "done" for it: Merge left its pages out, Rotate, Extract and Split wrote a
  file with no pages, and Compress wrote one empty page.
- The tool pages Merge, Split, Extract Pages, Optimize, Convert (Export) and
  Convert (Import), now one page, work again. In 1.1.0 they sent some values under names
  that the app core does not know, so each run ended with an error, and
  **Cancel** reached no run.
- A progress bar shows only a share that the app counts: the files of a
  Merge, the parts of a Split, the pictures of a Convert to PDF and the
  steps of a Pipeline. A tool that waits for another program (Compress,
  Optimize, Unlock, Convert from PDF, Office files) shows no bar. The bar of
  a Pipeline over a folder no longer goes back for each file.
- A percent sign in the name of a file (`100% done.pdf`) no longer disturbs
  these steps.

### Jobs of the tools (plan 177 A6)

- A run of a tool belongs to the app and not to its page. When you leave the
  page, the run still shows its share and its end, and **Cancel** is there
  when you come back. In 1.1.0 the page forgot its run and offered to start it
  again.
- A file tool starts with the file of the open document. When the document has
  unsaved edits, the row says **Without your unsaved changes** and offers
  **Save first**. Before, each tool started empty.
- **Jobs** in the top bar shows the runs of all tools on every screen, with the
  number of those that still work. To close it stops nothing. A dot on the
  button says that a run ended since you last looked.
- A run shows its percent as a number, when the tool counts its share. A run
  that is done has **Open result** for one PDF and **Show in folder**. When the
  file is gone, the app says so. **Cancel** is now in the row of the run.
- The page of a tool shows only the runs of this tool, the newest one first,
  with the name of the file in place of its whole path.
- Compress and Unlock say "Running" while they work, and each has **Cancel**.
  Before, they said "Waiting" until the end.
- After **Cancel** the run says "Cancelling" until the tool answers. "Cancelled"
  means that no result is in your folder, and a file that was there before is as
  it was. "Done" means that each result is there. In 1.1.0 Merge, Split, Extract
  and Unlock did not stop.
- A cancelled Pipeline run over a list of files leaves no result, also not from
  an earlier **Save** step. A run on a folder keeps the files that it finished.

### Tabs, buttons and small repairs (plan 177 A6)

- The tab of a document with an unsaved change has a round dot. The active tab
  has bold text and a fill, and no square mark. Neither changes the place of a
  tab, and with many tabs the active one comes into view.
- A disabled button is now weaker than an enabled one in both themes. Before,
  Undo and Save of the document toolbar looked the same in both states.
- After you close the last tab, the app goes to Home. Before, it went to
  Projects.
- The message for a PDF with a password names the file.
- **Restore** of the last session says what is wrong when its file is gone.
- When you close Help, the keyboard focus goes back to its button.

### Help and the signature text (plan 177 A6)

- The footer is gone. **Help** is a question mark in the top bar of every
  screen, and **F1** opens it as before. The help panel still names the key of
  Settings.
- What the app found about a signature is now a short text at the right end of
  the row of document tabs. A click opens the full sentence. The text moves
  nothing when it comes: the tabs give way.

### Home and the file tools (plan 177 A6)

- The tab **Tools** is now **Home**. Home has two groups: **Work in a
  document** (Edit, Organise, Crop, Compare) and **Work with files** (Merge,
  Split, Extract Pages, Compress, Optimise, Convert, Unlock).
- The section **Projects** of that page is gone. Projects and Pipeline have
  their tabs in the header.
- The tab of a document is marked only in the workspace. Before, it stayed
  marked on every page.
- **Recent files** shows four rows with the name and the short folder, and
  **Show more** adds 12 rows at a time, up to 24. Before, it showed 20 names
  with no folder. Each row has **Remove from list**; the file on the disk
  stays.
- A recent file opens in the same way as with **Open PDF**. Before, a file that
  was gone opened a document page with only an error. Now one message says
  what is wrong, and for a file that is not found it offers **Remove from
  list**. The app removes no row on its own.
- One file has one row, also when its path was written with other capitals.
- When one file does not open, the message names the file and the cause.
- Merge, Split, Extract Pages, Compress, Optimise, Convert, Unlock and
  **Recent files** show their files in the same row: the start and the end of
  the name, the last folders, and the whole path on hover.
- Merge has an order that you can change. Each row has a number, **Move up**,
  **Move down** and a grip for the pointer. Before, the order was the one in
  which you added the files. The files for a new PDF in Convert have it too.
- A file that you drop on the page of a tool, of a project or of the password
  recovery goes into its list. Before, it opened in a tab.
- A file of a wrong type, and the files that a tool for one file cannot take,
  get a message.
- **Convert** is one tool with two directions: **PDF to another format** and
  **Another format to PDF**. Before, these were two tools with almost the same
  name. A change of the direction keeps the files and the options of both, and
  a file for the other direction gets a message that names it. A saved
  Pipeline opens as before; its two steps are now called **Convert from PDF**
  and **Convert to PDF**.
- The estimate of Optimise says in words why it failed, and how it was made.

### Options that work (plan 177 A6)

- In 1.1.0 many options did nothing: the page or the Pipeline step showed them
  and the run did not read them. Every option that you see now changes the
  result. A tool page and the Pipeline step of the same name have the same
  options and give the same result.
- These options are gone, because they never did anything. Compress: the
  separate resolutions, black and white, the filter, the method of the
  reduction and "Remove EXIF". Export: transparency, black and white, the
  compression of a TIFF, the options of a text, of HTML and of the Office
  formats, the PDF/A engine and "Embed all fonts". Optimize: the least percent
  of a font, the level of the compression, the PDF/A engine and the resolution
  of the OCR. Crop step: the ratio, the paper size, the margins and the unit.
  Compare: the colour, the view and all options of a text comparison. OCR step:
  Deskew and Despeckle.
- **Remove unused resources** in Optimize now works. In 1.1.0 it took nothing
  out.
- PDF/A comes from Ghostscript only, as PDF/A-1b, 2b or 3b. The list named a
  version 2u, which was never made.
- An OCR step with **PDF + .txt** now gives both files. In 1.1.0 it gave only
  the PDF. A second OCR run with another page layout reads the page again.
- **Compress, Custom** works: the quality from 1 to 100, one resolution for
  colour and grey pictures, and the colours Keep or Grey. In 1.1.0 it did the
  same as Recommended. A saved Compress step with Custom now follows its quality,
  its colour resolution and its grey, so its result changes.
- The presets **High** and **Maximum** now write their pictures with a lower
  quality than Recommended. In 1.1.0 all three had the same quality, and some
  photos made a larger file with High than with Recommended.
  Recommended gives the result that it gave before.
- **Export** has a choice of pages for every format, and the names of the
  pictures have the number of the page in the document (`Contract-5.png`).
  Pictures have a resolution and Colour or Grey, a JPG has a quality, and a PDF/A
  has a version. A saved export step now follows its pages, its resolution, its
  colours, its quality and its version, so its result can change.
- The export to **TIFF, DOCX, ODT, RTF and EPUB** works. In 1.1.0 each of them
  ended with an error.
- The export to **TXT** has the right letters for a form field that has no look
  of its own.
- **Extract**, **Split** and the page steps of a Pipeline stop when the document
  does not have a page that you typed. In 1.1.0 they wrote a file with fewer
  pages and said that all was done.
- A file with a percent sign in its name exports its pictures.
- **Import of pictures** has a page size, an orientation and margins. The page
  showed "A4" and "10 mm" before and made a page as large as the picture; that
  size is now the default, and it is what the page says. A saved import step runs
  as before.
- A TIFF with more pages gives a page for each of them. 1.1.0 took the first
  page only and said nothing about the others.
- A TIFF page whose bits stand in the opposite order gives a message with the
  number of the page. 1.1.0 made a wrong picture of it.
- An ePub becomes a PDF without LibreOffice, with its chapters in their order.
  In 1.1.0 it went to LibreOffice, which cannot read an ePub. A book that a
  shop locked gives a message.
- A photo that a phone turned stands upright in the PDF.
- **Optimize, Remove metadata** has a box for each field. A field that you keep
  stays. A removed one is nowhere in the file, also not in an old revision or in
  the XMP.
- **Optimize, Remove form fields and what is written in them** takes the fields
  out, with everything that is written in them: the values, the boxes on the
  pages, the signatures and the scripts that work with a field. In 1.1.0 it
  took out only the list of the fields. The boxes and the values stayed in the
  file, so a person with the right program could read them. A saved Optimize
  step with this option now removes the fields too. Comments, links and the
  other items stay.
- A run with nothing to do no longer says "done". **Optimize** starts when at
  least one option is on. A Pipeline stops before its first file when an
  Optimize step has no option, or when a Split, Extract Pages, Rotate, Delete
  pages or Reorder step has an empty list, and it names the step. A saved
  preset with such a step still opens.
- **Optimize, OCR** works, with the languages of this PC. In 1.1.0 it wrote a
  line into the log and did nothing. A saved Optimize step now follows its fields
  and its OCR.
- Optimize with PDF/A and Remove metadata gives a valid PDF/A.
- **Compare, Text** works. It ended with an error for each PDF. It lists the
  changed words under the number of their page, and it says when a document has no
  text to compare.
- **Compare** has a Cancel button.
- The **Crop** step of a Pipeline has "Apply to": all pages, the odd ones, the
  even ones, or a list.
- **Crop** finds the content of a page at the right height. The box was upside
  down before, and wrong on a page with a turn.
- `{date}` in the name of a Save step is the date of your PC.
- A Pipeline that you saved in 1.1.0 opens as before. It keeps the values that
  do something.

### The Forms panel (plan 177 A6)

- A click on a form field on the page selects its row in the panel and puts the
  cursor there. A click on a row shows the field on the page and marks it. In
  1.1.0 the list and the page did not know of each other.
- The list has each field once. A saved own field has one row with its value and
  **Edit layout**, not two. A new own field says that it is not saved yet.
- A text of more lines has a box with more lines and keeps its line breaks, in
  the panel and in **Save to send**. In 1.1.0 the breaks were lost when you
  opened the form.
- A signature field says in words if it is empty or signed, and what the check
  of the file says. It has no text box any more. A time stamp is called "Time
  stamp", not the name that a program made up.
- The names and values of fields have the right letters, also when another
  program wrote them in an older or a wrong encoding. The name in the file does
  not change.
- A field that shows in more places of the document names all its pages, and a
  typed value shows in each of them.
- **Escape** closes an open menu first. In 1.1.0 it also ended the placement of
  a new field under the menu.

### Smaller repairs in the document window (plan 177 A6)

- **Tab** from the page goes to the first control of the window. In 1.1.0 it did
  nothing when no detected field was selected, so the keyboard could not leave
  the page.
- A page that is wider than the window can be scrolled to its left edge.
- The buttons of the Forms panel stay inside the panel in Slovak too.
- The card of OCR does not cover the bar of Organize.
- In **More tools** there is a space between "Keyboard shortcuts" and its key.
- **Save to send** and **Sign with certificate** keep their buttons in view in a
  small window, also with a long error.
- Compare shows an error only for the two files that it compared. An error could
  come after you had chosen another file, and it showed under the new pair.
- A result of a tool that is gone from its folder gives one message, the same one
  for **Open result** and **Show in folder**.
- **Show in folder** says that the file is gone after a save, in **Save to send**
  and in **Sign with certificate** too. Before, the button did nothing there.
- The fields of a form stand in the order of their numbers: "row 2" before
  "row 10".
- In Book view a new own field can also go on the other page of the pair. Before,
  the click there ended the placement and nothing was placed.
- The OCR window keeps its buttons in view in a small window.
- A screen reader finds one main part in the page, not two.
- "Show in Explorer" is now **Show in folder** everywhere. A document that does
  not open has the button **Back to Home**.
- The page keeps its picture after a save until the new one is drawn. In a file
  of large scans it was white for some seconds. The page is also drawn before
  the small pictures beside it.

### Form fields on paper and in pictures (plan 177 A6)

- Print, Compare, the automatic Crop, OCR and the export to pictures and HTML
  show the text of a form field that has no drawing in the file, with all its
  letters. In 1.1.0 letters such as `ľ`, `č` and `ř` were cut, or the field
  was empty. The app draws into a temporary copy, and your file stays as it is.
- When the form says that its drawings are old, the pages show the values and
  not the old drawings.
- A check box or a radio button with no drawing in the file gets a plain check
  mark or a plain dot on paper, in **Save to send** and in a signed copy.
- **Stop** in the Print window now stops at once, also in the middle of a page.
- **Flatten annotations** in Optimize and in a Pipeline uses the steps of
  **Save to send**. In 1.1.0 an item with no drawing stayed loose, and a form
  that asks for new drawings stopped Optimize with an error.
- **Include form fields** under that option now works. When it is off, the
  fields can still be filled in. When it is on, their values are part of the
  page. In 1.1.0 it did nothing. The size estimate follows it too.

### Error messages (plan 177 A6)

- Every sentence of the app about an error is now in your language. In 1.1.0
  many messages were an English sentence after "Invalid argument" or "Internal
  error", such as "need at least 2 files" or "bbox required when auto_detect =
  false". A message now says what happened and what you can do.
- Behind such a sentence can be the text of another program, such as
  Ghostscript or Windows, as that program wrote it.
- A damaged PDF is called damaged in every tool. Some tools said "Internal
  error".
- When an external program runs too long or does not start, the message says so
  and names the program.

### Rust packages (plan 177 A6)

- Eight packages with a known fault have a newer version, among them the ones
  that read JSON and web addresses. No function of the app changes.
- The database package keeps one known fault. It needs a crafted file beside
  the database of the app, in your own data folder.

### Keyboard shortcuts and version (plan 177 A3)

- Settings has a new section **Keyboard shortcuts**. You can change the key of
  Open a PDF, Save, Save as, Close tab, Undo, Redo, Zoom in, Zoom out, Next
  page, Previous page, Search and of one command for each tool. A key that
  another command uses is refused. Reset one command or all of them.
- New keys: **Ctrl+O** opens a PDF, **Ctrl+W** closes the tab and asks about
  unsaved work like its X.
- The help panel, the shortcut overlay and the texts that name a key show your
  keys.
- AltGr and Alt combinations, and characters that are still being composed, no
  longer run a shortcut.
- **Tab** goes from a control to the next control, also inside an open dialog
  or colour panel. In an open list or menu the arrow keys move. After you filled
  a detected field, Tab goes to the next one. In 1.1.0 some controls,
  such as the page choices of **Extract Pages**, lost Tab to the form fields.
- **Ctrl+0** and **Ctrl+2** also work on the zero and two keys of a Slovak
  keyboard. Ctrl+A, Ctrl+C, Ctrl+V and Ctrl+X stay with the text fields: no
  command can take them.
- Settings shows the version of the app beside the update check. The update
  section moved up, right after Appearance.

### Fonts, sizes and colours of a text box (plan 177 A4)

- The font list opens at once. The app reads the installed fonts in the
  background after the start. In 1.1.0 it read them when you opened the list
  for the first time, and read all of them again for each text box in each save.
- The list shows the five fonts that you use most on top. At first start these
  are Arial, Times New Roman, Calibri, Segoe UI and Courier New. The full list
  with a search is below. Each font shows in its own look.
- The list offers only fonts that a PDF can hold. One line below it says how
  many installed fonts are not shown. 1.1.0 also offered fonts that it could
  not put into a PDF.
- A font file that holds many fonts (`.ttc`, such as Cambria or MS Gothic) now
  gives the letters of the font that you chose. 1.1.0 always used the first
  font of the file.
- A text box with a font that is no longer on the PC keeps its font. The note
  under the controls and the message of a save name the font, and your work
  stays unsaved until you choose another font.
- A note names the characters that the chosen font does not have, before you
  save.
- The size has minus and plus side by side, a field for any size from 4 to 400
  points (also `10,5` or `10.5`) and a list of usual sizes. The text changes
  when you press Enter or leave the field, not while you type.
- The colour has a wheel, a brightness slider, a HEX field and your last
  colours. The wheel also works with the arrow keys. All colour buttons of the
  annotation tools have it. Fill and background keep their opacity.
- The alignment buttons are icons: left, centre, right, and top, middle,
  bottom. The panel now also has the second group. **Justify** is gone from
  the controls, because the saved file always showed such text aligned left.
- Bold and italic are off, with the reason in the tooltip, when the font has no
  such style.
- The controls on the page are the same as in the panel. They stay inside the
  visible part of the page, also for a text box at its edge.
- A new text box starts with black text. It took the last colour of the
  highlighter.
- One drag over the wheel or a slider is one step of Undo. A quick series of
  size steps is one step too. A choice of the value that the item already has
  is no step of Undo.
- One Escape closes one thing: the open list, then the controls of the text
  box. With the search open, Escape closes a dialog, a list or a menu first,
  and the search keeps its text.

### New shapes on the page (plan 177 A4)

- A new highlight, note, rectangle, ellipse, line or ink drawing shows on the
  page at once, also on the facing page of a book spread. In 1.1.0 it showed
  only after your own save. It looks the same before and after the save.
- The page, Print and other PDF programs show a shape as you made it. 1.1.0 left
  the look to each program, so the page of the app showed no dashes, no dots,
  no line ends and no note icons, and a straight ink stroke did not show.
- A dotted border or line has round dots, as big as the line is wide and with
  even spaces. 1.1.0 made small flat ticks, which a wide border showed as thin
  stripes. Items that you saved before keep their look.
- The opacity of a fill no longer makes the border pale. The middle of a border
  is on the edge of the rectangle, so half of the pen is outside of it.
- Every annotation has the Print flag of PDF now, also a stamp and a picture
  signature. Programs that obey the flag did not print them before.
- When you replace a saved stamp, its old picture no longer stays in the file.
- A new shape is selected at once, and a click selects it again. Drag it to
  move it, or drag a handle to change its size: four sides for a rectangle, an
  ellipse, a highlight and an ink drawing, the two ends for a line. A note can
  be moved only. The shape stays on the page, and one drag is one step of Undo.
  Delete removes the selected shape, and Escape clears the selection.
- A new annotation lands in the middle of the page at each zoom and on a page
  with a crop box. 1.1.0 used the size of the page picture, so at a high zoom
  it could land outside the page.
- Texts, fields and search marks lie exactly on the page. They were one pixel
  up and left of it.

### OCR in the open document (plan 177 A4)

- Edit -> Text and the **OCR** button of the toolbar now say when the page is an image, and
  **Run OCR on this page** is right there. 1.1.0 looked at the average of the
  whole document, so it said nothing on a scanned page inside a text document.
- The result opens in the same tab. You choose the file before the run (the
  default name is `<name>.ocr.pdf`). 1.1.0 closed your tab and opened a new
  one. Your pending items, typed form values and Undo stay.
- **More options** has the choice of this page or the whole document. The whole
  document means its scanned pages only. OCR skips the pages that have text
  and tells you how many, so a second run reads no page twice.
- The OCR options are a dialog like the others of the app: the keyboard stays
  in it, and **Escape**, the X, **Cancel** and a click outside close it. In
  1.1.0 Tab could leave that dialog, and Escape did not close it.
- A card shows the pages that are done, and **Cancel OCR** stops the run. A
  **Save** or a print during the run waits, and the card says so. After a
  cancel or an error no file is created or changed. An error names the page.
- OCR starts with the languages of your last run, then with the language of
  the interface, then with English, then with the first installed language.
- The words are at their place on a page with a crop box. They were moved by
  the distance of the crop box from the corner of the page.
- OCR of a PDF that needs its password now says so.
- The OCR step of a Pipeline works as before: it reads all pages.

### Picture signatures and stamps (plan 177 A5)

- **Edit -> Signature** is now **Picture signature**: a picture on the page, not
  a certificate signature. The drawing area is white in each theme, and the pen
  starts dark. 1.1.0 took the colour of the pen from the theme, so in the dark
  theme you drew a light stroke that a white page did not show. You can change
  the colour of the pen.
- A new panel, **Edit -> Stamp and watermark**. **From text** makes a stamp from
  a ready text (**Approved**, **Paid**, **Copy**, **Confidential**, in the language of the
  app) or from your own, with a second line, the date of today, a frame and a
  colour. A long text gets smaller. **From a picture** makes a stamp from a file.
- The picture that waits for your click has its own size from the start. 1.1.0
  showed it first in the size and on the place of the picture before it.
- The list of saved pictures shows them on white in each theme.
- **From a picture** and **Upload image** open one dialog. It takes PNG, JPEG, BMP
  and WebP of up to 40 MB and 100 million pixels, and turns a photo upright.
  **Remove white background** makes white paper transparent, with a **Tolerance**
  slider and a preview. 1.1.0 took PNG only and changed nothing in it.
- **On all pages** in the same panel puts a stamp on the pages as a watermark, in
  the middle of what you see, also on a turned page and on a page with a crop
  box. You choose the opacity (25 % at first), **Diagonal**, and the pages. The
  watermark lies over the content of the page. 100 pages hold one copy of the
  picture. The result is saved as the result of Organize: you choose the file
  (`<name>.watermark.pdf` by default), and your pending items stay.
- **Undo** takes a watermark back, and **Redo** brings it again. Each one saves
  the file once more. When another save changed the file after the watermark,
  Undo says so and changes nothing.
- The three English stamps of 1.1.0 (APPROVED, CONFIDENTIAL, COPY) are gone from
  the list. A stamp that you placed on a page stays there.
- Saved signatures from 1.1.0 stay, with their names. Signatures and stamps have
  one library, and each panel lists its own.
- The same picture is stored once. A full disk or a stopped write leaves the
  library as it was. A damaged list of the library shows an error, and the app
  writes nothing over it.
- The app does not delete a picture that an unsaved item of an open document
  uses. It names the document. When the picture is gone all the same, a save
  says which stamp has no picture and changes no file. The error of 1.1.0 did
  not name the stamp.

### Changed

- Safe save (plan 177 A1): every write into a place that you chose (Save,
  Save As, an export, a tool output, the Save step of a pipeline, any file
  type) is written completely first and then replaces or creates the
  target in one step. The app's own writers use a temporary file next to
  the target and a rename. Every output of an external program
  (Ghostscript, qpdf, MuPDF, Tesseract, LibreOffice) is written into the
  app work folder first, also in Optimize and in each step of a pipeline,
  and the result is copied over the target the same way. A failed write
  leaves the earlier file as it was.
- The app puts no copy of your document into `%TEMP%`. Optimize, its size
  estimate, Compress, Unlock, Crop, Split, OCR, Find fields, Compare,
  the conversions, the page images of Print and the pipeline stages use
  `data\work`. Optimize, the page images of OCR, Find fields and the
  stages of a pipeline wrote into `%TEMP%`. A pipeline with no Save step
  kept its result in `%TEMP%\pdf-editor-pipeline-<number>`, and Compare
  kept its images in `%TEMP%\pdf-editor-diff-<job>`; nothing deleted
  those two folders.
- Save writes the typed form values and the pending annotations into work
  files and replaces your file once. The document shows as saved only
  after that replace; a failed step keeps your file and your unsaved work.
- Organize, Edit -> Text and Scanned text save through the work folder,
  and the open tab then shows the saved file. After a save over the file
  that the tab shows, the text runs and the Crop and Extract page previews
  are read again from the new file.
- After a save as, Crop, Extract, Find fields, Run OCR, Compare, Print
  **Original only** and the Convert link take the file that the tab shows.
  They took the file that the tab was opened with.
- Print makes its page images from the bytes that the file has at that
  moment. The image cache goes by the content of the file, not by its
  path, so Print does not show a page from before a save.
- Compare reads both documents again after any save of an open tab. Any save
  of an open tab after the start of a comparison, also of a tab that is
  not compared, hides its result with the note "A document was saved after
  this comparison started. Run the comparison again." A result shows only
  for the two documents that it compared.
- Crop auto-detect writes its test copy into the app work folder and
  deletes it. It left a `<file name>.autodetect-probe.tmp` file next to
  your PDF.
- A failed save shows its cause: "The file is open in another program.
  Close it there, then try again.", "The disk is full. Make space on the
  disk, or save to a different disk." or "Windows refused access to this
  file or folder. It is read-only, or you do not have permission. To
  save, choose a different folder." A file that the app cannot read gives
  the same cause: the file of the tab when a save reads it again, a
  document that does not open, a file of Compare, the input of a tool.
  The cause shows in the language of the app in the toolbar, Ctrl+S, the
  unsaved-changes dialog, the tool panels, the tool pages, the page of a
  document that did not open, Compare, a pipeline run (its message and
  the row of each file that failed) and the project export and import.
  The Forms and annotation panels showed "Field detection failed" for a
  failed save. A pipeline run showed a general message, and the row of a
  failed file showed the internal error text.
- A work file that cannot be deleted (another program holds it open) no
  longer turns a done save into a failure. The app logs it, notes it in
  `data\work\.retry-delete`, shows a short note and deletes the file at
  the first start at which no program holds it. This holds for a save and
  for every tool run, also for a work file of an external program.
- Two more steps after the replace no longer turn a done save into a
  failure: a delete call for the work files that gives no answer, and the
  removal of the cache row of a Scanned text edit. The file is saved, the
  tab shows it as saved, and the app logs the step.
- The work folder is opened through a pinned handle. The app never
  follows a link or a junction when it lists, reads, copies or deletes in
  it. This includes its own list `.retry-delete`: a list that is a link
  is not read, not written and not deleted.

### Known limits

- A replaced file gets the permissions that its folder gives to a new
  file; its own permissions and alternate data streams are not kept.
- An output of more than one file replaces its files one at a time. When
  one fails, the files before it are already replaced.
- An external program opens its input by path. When another program
  holds that file open, the tool can show "External tool failed" in
  place of the cause.
- An external program can make scratch files of its own in `%TEMP%`
  while it runs (Ghostscript does). The app does not manage those files.
- A dictionary run of password recovery with the built-in word list writes
  that public list to `%TEMP%\recovery-top-1k-<uuid>.txt`. The file holds
  no user data, and the app does not delete it.
- Compare does not notice when another program, or a tool or pipeline run,
  changes a compared file. The earlier result then stays.
- The difference images of Compare and the result of a pipeline that
  does not end with a Save step stay in `data\work` until the first
  start that is more than 24 hours later.
- The page images of Print stay in `data\thumbnails`, one file for each
  page, resolution and file content. The app does not delete them; the
  uninstaller does when you answer Yes.
- Print reads the whole file for each page, so a very large file prints
  more slowly.
- When the viewer cannot read the file again after a save, it keeps the
  pages that it showed and shows no message.
- A crash during a save can leave a `.<file name>.<8 hex digits>.tmp` file
  next to the target. The same file stays when Windows refuses its delete
  after a failed write.

## 1.1.0 - 2026-10-26

The app uses Fira Sans and the Kaliber r4 design language.

### Added

- Thumbnail image carry into the workspace page (about 200 ms), with
  instant reduced-motion and unsupported-browser paths.
- Keyboard focus and arrow-key resizing on own-field edge handles.

- Full AGPL-3.0 licence text and third-party component notices.
- Move, resize and delete saved own fields in Forms, with undo and redo.
  Only fields carrying the new ownership marker offer layout editing.

- Draw, name, move, resize and delete pending text fields and checkboxes in Forms. Save writes real AcroForm fields; undo, redo and read-only previews are included.

- Own field model: text boxes use 140 x 22 pt, checkboxes use 14 x 14 pt,
  and drawn boxes have a 12 pt minimum on each side. Boxes stay on the page.
  Pending own fields support undo and redo, the shared save path, the close
  guard and autosave. A move made during save stays pending and replaces
  the written field on the next save. Empty own fields do not enter prefill
  history.
- Per-user Windows setup (Inno Setup 6): `packaging/pdf-editor.iss` and
  `packaging/build-installer.ps1`. Installs into
  `%LOCALAPPDATA%\Programs\PDF Editor` without administrator rights,
  handles update, reinstall and downgrade (downgrade default No), checks
  WebView2 and writes the per-user file associations. Unsigned EXE with a
  `SHA256SUMS.txt` line.
- The setup detects an old MSI install and stops with a message to
  uninstall it first. Data stay.
- Payload and version check (`packaging/check-payload.mjs`,
  `packaging/payload.json`): the build stops on a missing or empty sidecar,
  DLL, tessdata or OCR model file, and when `package.json`,
  `src-tauri/Cargo.toml` and `src-tauri/tauri.conf.json` disagree on the
  version.
- Shared install detection (`src-tauri/src/util/install_detect.rs`) for
  the old MSI and the setup, with the same lookup as the setup.
- Opt-in update check against GitHub releases, stored as
  `update_check_enabled` in `settings.json` (off by default). With it on,
  the app checks at start (silent, a quiet **Update available** line in the
  header), when Settings opens and on **Check now** (Settings > About). A
  connection error shows apart from "latest version".
- About shows the release version.
- `docs/install-contract.md`: MSI identity, file associations, every data
  store with its path, the runtime payload.
- **Update to X.Y.Z** in Settings > Updates (after a click only, with the update consent
  on): asks about unsaved work, downloads `pdf-editor-setup-X.Y.Z.exe` and
  `SHA256SUMS.txt` from the checked release (GitHub hosts only, also after
  redirects; size from the release metadata, 512 MiB cap), checks the
  SHA-256 sum, hashes the file again before the start, starts the setup
  with its wizard and closes the app. A changed tag, a wrong hash, an
  incomplete download, a full disk and a changed file stop it with a
  reason. Each download goes to a new folder
  `%TEMP%\pdf-editor-update-<random>\`. The app keeps `%TEMP%` and that
  folder open (pinned) from the download to the start, so they cannot be
  renamed or swapped for a link meanwhile (the pins refuse a write open
  too; only the new download folder allows write sharing, for the final
  rename). The `.part` file is created new
  and never through a link, and the rename through its handle never
  replaces anything at the final name. This protects against links and
  wrong paths, not against another program that runs under your own
  account, and it is tested on NTFS only (KNOWN_ISSUES, "Limits of the
  link protection").
- The uninstaller asks two questions, both default No: remove the app data
  (settings, database, projects, presets, OCR languages, thumbnails, logs,
  WebView data) and remove the saved signatures. Only files the app names
  go (fixed names and name patterns); PDF files and every other file stay,
  and so do their folders. Exception: the WebView2 profile `EBWebView` goes
  as a whole except PDF files. Every data folder and the folders above it
  stay open (pinned) while the uninstaller works, and each file is deleted
  through its own handle, so a folder swapped for a link meanwhile is
  never followed (the pins share read only, so Windows refuses a second
  open with write access, which closes the in-place junction swap). A data
  folder that is a link (or has a link above it) is
  never followed: the uninstaller deletes nothing in that part and shows a
  message (exit code 3). A read-only app file is deleted. A silent
  uninstall keeps all data (`pdf-editor.exe --remove-user-data`,
  `src-tauri/src/util/uninstall_data.rs`, `src-tauri/src/util/pinned_dir.rs`).
  As for the update download, this protects against links and wrong paths,
  not against another program that runs under your own account, and it is
  tested on NTFS only (KNOWN_ISSUES, "Limits of the link protection").
- LibreOffice detection through the registry (app and setup share the
  rule). Without LibreOffice, Office conversion shows a message with the
  official download page; an interactive setup offers to install it with
  winget (default No) or opens the download page. A failure never stops
  the install.
- Release workflow: builds the per-user setup instead of the MSI, checks
  the setup, `SHA256SUMS.txt`, the asset name and the version against the
  tag (`packaging/check-release.mjs`), and attaches both files to a draft
  GitHub release on tag `vX.Y.Z`. A published release for the tag stops
  the job (`check-release.mjs --release-action`); assets are replaced only
  on a draft.
- `docs/release-checklist.md` (manual acceptance steps) and
  `KNOWN_ISSUES.md`.
- Own form fields, save side: the annotation type `form_field` (text or
  checkbox) is saved as a real AcroForm field with a unique name. A
  replaced or deleted own field is also removed from `/AcroForm /Fields`.
  A rect smaller than 4 x 4 pt fails the save with "own field rect must be
  finite and at least 4 x 4 pt".

- Before saving annotations or form values in a PDF with signature fields,
  show a warning that saving invalidates digital signatures. The warning
  also covers empty signature fields and does not stop the save.

### Changed

- Workspace tool bar, tool panels, form controls and Konva selection layers
  now use Kaliber roles. Controls use flat surfaces without press scales.

- Workspace pages now sit on a well-coloured canvas with a flat sheet and a
  hairline border. The thumbnail rail uses quiet surfaces and visible keyboard focus.

- The dark theme background and surfaces are darker, from the shared Kaliber tokens.

- Password recovery uses Kaliber choices, inputs, estimate and result marks, and a flat form layout. The legal warning uses the shared keyboard-accessible dialog.
- Kaliber r4, step two: the shell and Settings. The header has four tabs
  (Tools, Projects, Pipeline, Settings last) and a sun and moon switch for
  Light and Dark. The footer has a Help link. F1 opens a help panel with
  search, topics, all keyboard shortcuts and "Show tour again". Ctrl+comma
  opens Settings. A found update shows as a quiet "Update available" line in
  the header, not as a dot. Settings has Appearance (theme as Light, Dark,
  System; language), Saving and opening, OCR languages, Updates and About
  (last). About lists the licences of the app, Fira Sans and the OCR parts.
  The buttons, fields, dialogs, menus, toasts and the unsaved-changes dialog
  use the Kaliber controls. The theme has one saved copy only (`kaliber-theme`);
  the old `theme` field in the app store is gone.
- Rust code stays under cognitive complexity 12. `src-tauri/.clippy.toml`
  sets `cognitive-complexity-threshold = 12`. Long functions in the
  pipeline executor, OCR, optimize, export and sidecar code are split into
  helpers. Behaviour is the same.
- The app now uses the Kaliber r4 design language, step one: the face is
  Fira Sans, the colours come from the shared Kaliber tokens (accent hue 235,
  light and dark), and the theme choice is saved under `kaliber-theme`
  (a choice saved under the old `theme` key moves over once). Screen changes
  are listed below. The licence of Fira Sans (SIL OFL
  1.1) is installed to `resources\licenses\FiraSans-OFL.txt`.
  Warning text uses a new role that meets 4.5:1, and the type sizes, the page
  text size and the corner radii keep their previous values.
- Kaliber r4, step two (Home and tool pages): the tools on Home are a plain
  list of link rows, not a grid of cards, and the **Tools** heading leads the
  page. Tool pages use the Kaliber controls (select with a permanent label,
  slider with its value, check box, radio) in place of own styles. The job
  list shows each state as a mark and a word (Waiting, Running, Done, Failed,
  Cancelled), and a running job has a progress bar instead of a spinner. The
  Compress result and the Unlock messages are now translated (English and
  Slovak).
- Kaliber r4, step two (Projects and Pipeline): the project list is a ruled
  table (name, description, update date) with the count under the title in the
  right plural form (Slovak: 1 projekt, 2 projekty, 5 projektov). The project
  page has the project name as its lead, and files and attached pipeline
  presets are ruled tables with the action in its own column. Deleting a
  project or a pipeline preset asks in a dialog that names it and gives the
  item counts, not a native confirm. The Run pipeline window is a modal dialog
  with a progress bar, a mark and a word for each file, and node names in the
  preflight warnings instead of node ids. The graph canvas, nodes and warning
  edges take their colours from the Kaliber tokens, with no shadow. The text of
  the project page, the Run pipeline window and the Watermark and Save steps is
  translated (English and Slovak). The button that copies the first output path
  is now called **Copy output path** (it was **Open output folder**).
- Replace the removed scanned timesheet with a synthetic image-only fixture,
  `timesheet-scan.pdf`, generated by `scripts/generate-timesheet-fixture.js`.

- The update check compares GitHub releases, not the local git commit. The
  "Update" banner and the local-source updater button are gone; download
  and install of an update run from Settings > Updates (see Added).
- About is the last section of Settings.
- `scripts/test-privacy.ps1` allows `reqwest` only in
  `src-tauri/src/services/release_check.rs`.
- App styles now read Kaliber roles directly; the old token aliases are removed.
  Field fills, warning text, native select arrows, type sizes and radii keep
  their previous values.

### Removed

- The "Strict privacy mode (block all network calls)" switch and its
  `privacy_strict` / `privacyStrict` keys: it never blocked a request. The
  update consent is the only network control. A stored
  `privacy_strict: true` turns the update consent off once; then the key
  is dropped.
- The MSI build and MSI smoke test in the release workflow.

### Known issues

- The update check and download do not use a system proxy
  (`KNOWN_ISSUES.md`).

### Fixed

- Restore the gap between the workspace page and the top of its well.
- Restore unchecked switch edges in both themes and keep settings labels
  beside their switches.
- Render the clicked page before taking carry snapshots, so PDF animation
  frames cannot block the page change. Skip the carry after a 200 ms wait.
- Split autosave validation and page overlay decisions to meet the
  complexity limit without changing their behaviour.
- Keep Save as the close dialog's single solid action; outline Discard
  with the danger colour.
- Use muted, regular-weight workspace toolbar labels. Selected and hover
  states keep WCAG AA text contrast.
- Use a 1 px danger edge without a shadow for file-opening alerts.

- Own-field preview labels now use the foreground paired with the accent-soft
  fill in both themes, including saved fields opened for layout editing.
- Saved signature deletion now uses the shared confirmation dialog with the
  signature name. Drawing uses the shared dialog focus and keyboard pattern.

- FreeText annotations select a free page font name and keep existing font
  bindings. Their default and normal appearances use the same new name.

- Last-resort text replacement keeps images and existing fonts, including
  indirect resources and font dictionaries. It now selects a free font
  resource name instead of replacing an existing `/F1` binding.

- Saving values on pages with indirect resources preserves existing images
  and font resources.

- Annotations on a page with an indirect /Annots list were dropped when saving or deleting an annotation.
- Troubleshooting guide: the database is `app.db` (not `state.db`), and the
  data and log folders are under `%APPDATA%\PdfEditor\PdfEditor\data`.
- Marks drawn on the PDF page (detected fields, filled values, own fields and
  their handles, search and OCR marks) use the light colours in the dark theme
  too, because the page is paper in both themes. App chrome keeps the theme.
- Focused and facing page frames both use the light paper border in dark
  book mode.
- FreeText annotations carry the PDF Print flag, so saved text is included
  in print renders.
- Facing pages draw pending own fields once when the page also has typed values.
- The page strip shows every page. Its list now fits the panel, so the last pages can be reached.
