# Tools Reference

One-paragraph summary per tool. Detailed option semantics live in the per-tool option panels (open the tool, hover any control for its tooltip).

## Files of a tool
Merge, Split, Extract Pages, Compress, Optimise, Convert and Unlock show their files in the same list. A row has the name, the last folders and **Remove from list**, which leaves the file on the disk. Hold the pointer over a name to see the whole path.

- When a document is open, the tool starts with its file: the one of the tab that you looked at last, also when you come from Home. **Remove from list** takes it out, and the document stays open. Convert starts with it only in the direction **PDF to another format**.
- The tool reads the file on the disk. When the open document has edits that are not in it, the row says **Without your unsaved changes**, and **Save first** saves the document as **Save** does. The row then shows the saved file.
- Choose files with **Open**, or drop them anywhere on the window while the page of the tool is open. Dropped files go into the list of the tool. On other pages a dropped PDF opens in a tab.
- A tool that takes one file takes the first one of a drop and says so. The next file replaces it.
- A file of a wrong type does not get into the list, and a message names it.
- A run keeps the files and the order that it started with. You can change the list for the next run.

## Progress
The list under a tool shows the runs of this tool since you started the app, the newest one first. Each run has the name of its file and a word: Waiting, Running, Cancelling, Done, Failed or Cancelled. A bar with a percent shows only a share that the app counts: the files of a Merge, the parts of a Split, the pictures of a Convert to PDF, and the steps of a Pipeline in its own window. Compress, Optimize, Unlock, Convert from PDF and Office files wait for another program, which says nothing about its share, so they show no bar.

- A run goes on when you leave the page of its tool. Its state is there when you come back, and **Cancel** too.
- **Cancel** says "Cancelling" until the tool answers. **Cancelled** means that no result is in your folder, and a file that was there before is as it was. When the results already took their places, the run says **Done**, because all of them are there.
- When a run is done, **Open result** opens its PDF in a tab, and **Show in folder** shows the file in Windows File Explorer. A run with many files says how many, and a Word file or a picture has only **Show in folder**. When you moved or deleted the file, the app says so.
- The button with the list in the top bar opens **Jobs since the app started** on every screen: the runs of all tools, with the same buttons. The number on it counts the runs that still work, and a dot says that a run ended since you last looked. To close the list stops nothing.
- One tool does one run at a time. Another tool can run at the same time.
- The app keeps this list only until you close it. It asks nothing about a run that still works when you close the window.

## Signed files
When you open a PDF with a digital signature, a short text at the right end of the row of document tabs says what the app found. Click it to read the full sentence, which also says where your edits go:

- **Signed, no change.** Nothing was changed after the last signature. The file is as it was signed.
- **Signed, something was added.** Something was added after signing, and the signed part is unchanged. This can be a time stamp, a filled form or a note.
- **Signed, changed.** The file was changed after signing, and its signature no longer matches it.
- **Signature not checked.** PDF Editor cannot check the signature. The file is encrypted or damaged, the signature uses a method that Windows does not know, or no field of the form uses the signature.

The app does not say who signed and does not judge the certificate. It checks on your PC and asks no service.

No tool replaces a signed file. You can edit it, and **Save** asks for a new name. When you choose a name that a signed file has, the app says so before the tool starts its work, and you choose another one. The signature in your copy no longer matches the copy; the app does not remove it. The next saves go into your copy. After an **Undo** that puts the signed content back into the copy, the next save asks for a new name again.

An empty signature field is no signature, and it changes nothing.

To add a signature of your own, use [Sign with certificate](#sign-with-certificate).

**Save to send** can make a copy of a signed file, but only after you tick **Make a copy with no signature**. The signed file does not change.

## The file has a newer version
A tool, a Pipeline or another program can replace the file of an open tab. The app looks when its window gets the focus, when a job ends, when you go to the tab and before each save. The size and the time of the file decide.

- **Nothing unsaved:** the tab reads the file again and shows the newer version. The steps of Undo end there.
- **Unsaved work:** the tab keeps the version that you see, with your work, and a line above the page says that the file has a newer version. **Save as a new file** writes the older version with your work under another name. **Open the newer version** asks first, because your unsaved work is then lost.
- **The file is gone:** the line says that the file is not in its place. The disk can be missing. When the disk is back, the line goes away.

**Save** never replaces a newer version without a question. The question has **Save as a new file** as its first button, then **Replace the newer version** and **Cancel**. The automatic save writes nothing until you decide.

## Print
Print draws each page as a picture and sends the pictures to your printer. **With fills** prints also what you did not save yet. **Original only** prints the file.

A filled form prints with its text. When a field has no drawing of its own in the file, the app draws its text, its check mark or its dot, as **Save to send** does. It draws into a temporary copy, and your file does not change. A letter that no font of your PC has prints as a question mark. **Save to send** stops at such a letter and names the field, so use it to find the field. Compare, the automatic Crop, OCR and the export to pictures and HTML draw the pages in the same way.

**Stop** ends the print before the print window of Windows opens.

## Save to send
Use it when your document is ready and you want to send it: a filled form, or pages with your stamps, notes and signatures. Open the document and choose **More tools > Save to send**. It makes a new PDF in which your items and the form are part of the page. Nobody can fill in the form of the copy or drag a stamp away with an ordinary PDF reader. The copy is still a PDF, and a PDF editor can change it.

The copy has everything that you see, also what you did not save yet. Your document, its unsaved items and its Undo stay as they are. The copy cannot replace a file that is open in PDF Editor.

The app makes the copy first, reads it again, and then shows a list of what it found:

- **Check before you send**: a field that is too small for its text, a hidden layer that a recipient can show, a redaction mark (it does not remove the text under it), and items that did not print before and print now.
- **Not in the copy**: the text of notes and comments, items that the document hides, files that were attached to a page, empty signature fields and digital signatures. A note stays as an icon only. Tick **Leave the notes out of the copy** to leave out the icon too.
- **Now part of the page**: the number of highlights, stamps, form fields and other items.
- **Unchanged in the copy**: links and layers.

The app writes the text of the form fields into the page with the fonts of your PC. When no font has a letter, it stops and names the field ([Troubleshooting](troubleshooting.md)). A PDF with a password or with a limit on changes gives no copy: use **Unlock** first. **Cancel** stops the run and leaves no file.

Tick **Sign the copy with a certificate** to sign the finished copy. The signature is the last step, and nothing changes the copy after it. The list of certificates is the one of [Sign with certificate](#sign-with-certificate). When the signature fails, no copy is saved, also none without a signature.

## Sign with certificate
Use it to add your digital signature to a PDF. Open the document and choose **More tools > Sign with certificate**. The app makes a new PDF with the signature. Your document, its unsaved items and its Undo stay as they are, and the new file cannot replace a file that is open in PDF Editor.

A digital signature shows that nobody changed the file after you signed it. It does not show on the page. Adobe Reader and other programs show it in their list of signatures. For a picture of your signature on the page, use **Edit > Picture signature** first.

**The certificate.** The list has the certificates that Windows links to a private key, with the name, the issuer and the last day of each one. These are texts from the certificate. The app does not check who made it, and it does not ask if somebody revoked it. The list opens no key and asks for no PIN. A certificate that cannot sign here stays in the list with the reason ([Troubleshooting](troubleshooting.md#a-certificate-is-in-the-list-and-you-cannot-choose-it)). When you connect a card while the list is open, click **Read the list again**.

**The date.** A certificate that is over, or that starts later, can sign. The app says so and asks you first, because a program that checks the signature can warn about the date.

**The PIN.** You choose the name of the new file, and then Windows or your card can ask for a PIN in a window of its own. The app does not see the PIN and does not read the key. When you close that window, nothing is saved. When you click **Cancel** in PDF Editor, the window of Windows can stay open for a moment, but no file appears.

**What is signed:**

- With nothing unsaved, the new file is your file, byte for byte, with the signature after it. An older signature in it stays right, so two people can sign one after the other. A filled form is the one exception, see below.
- Unsaved items and typed form values go into the new file before the signature. When the document is already signed, they break the older signature in the new file. The app asks you first, and the signed file does not change.
- A filled form keeps its fields. Many forms ask the reading program to draw the text of the fields, and Adobe Reader shows no signature in such a form. So the app first draws the text of each field into the new file with the fonts of your PC, and then it signs. When no font has a letter, the app stops before it asks for the PIN and names the field. A check box or a radio button with no drawing in the file gets a plain check mark or a plain dot. One limit: a field with a number format shows its plain value ([Known issues](../../KNOWN_ISSUES.md)).
- When such a form already has a signature that is right, the app does not sign it, because the drawing would break that signature. Use **Save to send** with **Sign the copy with a certificate**.

The form fields of the new file can still be filled in, and that is a change after the signature. To send a form that nobody can fill in, use **Save to send** with **Sign the copy with a certificate**.

The app reads the signed file again before it saves it, and it saves nothing when the signature does not match. Do not edit the new file: a later change breaks the signature. The signature has the time of your PC and no time stamp of a server.

The app cannot sign a PDF with a password or a limit on changes (use **Unlock** first), and a PDF whose author signed it and allows no change. When an older signature is broken, or the app cannot check it, use **Save to send**: its copy has only your signature.

## Merge
Combines multiple PDFs into one, in the order of the list. The pages stay as they are, with no new encoding. Merge needs at least two files, and the list can hold one file twice.

To change the order, use the arrows **Move up** and **Move down** of a row, or drag the row by the grip at its start. With the keyboard, the focus stays on the row that moves, and a screen reader says its new place, for example "Contract.pdf, 2 of 5".

The pages of a merged file look as they did before. In 1.1.0 a page could lose its fonts, its size or its turn, when the PDF kept these values for a group of pages.

## Split
Splits one PDF into N outputs by page ranges (`1-5, 6-10` produces two files) or by chunk size (every 10 pages). The parts take their places in the output folder together, when all of them are ready, so a cancelled Split leaves no part. When Windows refuses one of them, the parts before it are already saved, and the others stay as they were. No file is half written. A part holds only what its pages need, so it is smaller than the whole file.

## Extract pages
Produces a new PDF with the pages that you list: `1-3, 5`. Export, Split, the page tools and the steps of a Pipeline read a list of pages in the same way. A page that the document does not have stops the run before any work.

## Removed pages
Extract, Split and Organize, and their steps in a Pipeline, take a removed page out of the new file completely:

- Its text, pictures, comments, attached files, form values and tags are gone. Something that a kept page also uses stays, such as a font.
- A bookmark or a link to it goes or leads nowhere. A bookmark that holds other bookmarks stays as a heading.
- A form field with a box on a kept page keeps its value.
- Files that are attached to the document itself, and its title and author, stay. They belong to no page.
- When the app cannot read what a kept page shows, it stops, names the page and writes nothing. See [Troubleshooting](troubleshooting.md#pdf-editor-cannot-read-what-page--shows).

Version 1.1.0 and earlier only hid the page: its content was still in the file. If you sent such a file and the page was private, make the file again from the original.

## Organize
Changes the order of the pages, turns them, deletes them, makes copies, and adds blank pages or pages of another PDF. Organize uses the whole page area: one grid shows each page once, with its number. The page thumbnails and the page view come back when you leave Organize, at the page on which you worked.

**A card says what will happen to its page.** The number is the place in the new file. When the page had another place, the card says it too: **3, was 7**. A turned page is drawn turned, on top of a turn that the page already had. A deleted page stays in its place, pale and with the word **Deleted**, until you apply the changes. Select it and click **Put back** to keep it.

**Select, then act.** Click a page to select it. **Ctrl+click** adds a page or takes it out, and **Shift+click** selects all pages up to it. The tools above the grid work on the selected pages:

- **Rotate left**, **Rotate right** and **Rotate 180 degrees**.
- **One place earlier**, **One place later**, or a number at **Move to place**. This is the quick way over many pages.
- **Duplicate** and **Delete**. For deleted pages the button is **Put back**.
- **Insert blank page** and **Insert from PDF** put the new pages after the last selected page, or at the end. For a PDF you say which of its pages you want.
- **Reverse order** turns the order of all pages around.

You can also drag a page, or all selected pages, to another place. A line shows where they land. Near the upper or lower edge the grid scrolls.

**With the keyboard**, go to the grid with **Tab**:

| Key | What it does |
|---|---|
| Arrow keys, Page Up, Page Down, Home, End | Go to another page |
| Space | Select the page, or take it out of the selection |
| Shift+arrow | Select more pages |
| Ctrl+A | Select all pages |
| Ctrl+arrow | Move the selected pages |
| Delete | Delete the selected pages, or put them back |

**Your file does not change until you click Apply changes.** The line below the grid is always in view and says how many changes wait. A change is one page that is moved, turned, deleted, added or copied; a page with two of these counts once, and a page that is back where it was does not count. Undo and Redo work for each step. The changes stay when you switch to another tool or another tab. The toolbar **Save** and the automatic save do not write them, and the app asks before you close a document in which they wait. A PDF needs at least one page, so **Apply changes** is off when all pages are deleted.

**Apply changes** asks where to save the result (the default name is `<name>.organized.pdf`). Each step writes its file into the app work folder `%APPDATA%\PdfEditor\PdfEditor\data\work`, never into your folder. When the run ends, also after a failure, these files are deleted; a file that another program holds open stays, a short note says so, and the app deletes it at the first start at which no program holds it. The result replaces the target file only after it is written completely (see [Saving](../../README.md#saving)). When the save fails, or when the app cannot read the file (another program holds it open), the line below the grid says why, and your changes stay. After the save, the tab shows the saved file, and the next Organize run starts from it.

## Compress
Makes a PDF smaller. The tool page and the Compress step of a Pipeline have the same options and give the same result:

| Preset | Pictures |
|---|---|
| Recommended | 150 dpi |
| High | 96 dpi |
| Maximum | 72 dpi |
| Custom | your quality (1 to 100) and resolution (36 to 300 dpi) |

**Custom** also has **Colours**: Keep, or Grey. Grey makes the pictures, the drawings and the text grey. The resolution counts for colour and grey pictures. A picture with fewer dots stays as it is and is never made larger. A black and white scan stays black and white, so its letters stay sharp.

When the new file is not smaller than the old one, the page says so and the file is saved anyway.

Each output is written completely in the app work folder first, and then replaces a file of the same name (see [Saving](../../README.md#saving)). A Ghostscript error leaves the target as it was.

**A damaged PDF gives no new file.** Before the app keeps a result of Ghostscript, it compares it with the input: the new file must open and have the same number of pages, and no page may have lost its content. When a page cannot be read, the tool stops, says so and writes nothing; your file and an earlier result stay as they were. The same check runs for each option of Optimize, in the PDF/A export and in each step of a Pipeline that uses Ghostscript. Every other tool that writes a new PDF or exports pages counts the pages of its input before the work, and stops when a page is missing from the file ([Troubleshooting](troubleshooting.md#some-pages-of-this-pdf-cannot-be-read)).

## Optimize
Does each step that you tick, in this order. The button is off until you tick one:

| Option | What it does |
|---|---|
| Flatten annotations | See below. |
| Recognise text in scans (OCR) | See below. |
| Subset embedded fonts | Keeps only the letters that the text uses. |
| Remove metadata | See below. |
| Remove form fields and what is written in them | See below. |
| Remove unused resources | Takes out fonts and pictures that a page names and does not use. |
| Generate object streams | Packs the small parts of the file together. |
| Convert to PDF/A | Makes PDF/A-1b, 2b or 3b with Ghostscript. |
| Linearise | Lets a browser show the first page before the whole file is there. |

Each step writes into the app work folder, never into `%TEMP%`, and the result replaces the target only after it is written completely. The size estimate does the same steps as the run, without OCR, uses the same work folder and deletes its files. The Optimize step of a Pipeline has the same options and does the same.

**Recognise text in scans (OCR)** reads each page that is a picture, with Tesseract and the languages that you choose. Pages with text stay as they are. It is the same OCR as in [OCR](#ocr), with 300 dpi.

**Remove metadata** takes out the fields that you tick: title, author, subject, keywords, the program of the document, the program of the PDF, and the dates of creation and change. A field that you keep stays in the document information. Fields that PDF Editor does not know go too, and so does the second copy of the metadata (XMP) of the document and of its pages and pictures. Data inside a picture itself, such as the place in a photo, stays. A PDF/A must have some metadata, so Ghostscript writes its own name and the dates of today into it, and the title "Untitled" when the file has no title.

**Remove form fields and what is written in them** takes out every form field: its box on the page, its value, its look, its signature, the copy of the form as XML (XFA), the scripts that read or write a field, and the actions of links and pages that send, clear or hide fields. The other actions of such a link stay. Nothing of a value stays in the new file. Your comments, links and highlights stay, and so do the text and the pictures of the pages. The small preview pictures of pages with fields go, because they can show a value. To keep the values as plain text of the page, tick **Flatten annotations** with **Include form fields** as well. An attached file stays as it is, also when it holds data of the form.

**Flatten annotations** makes your notes, stamps and drawings part of the page, with the same steps as [Save to send](#save-to-send). Links stay links. Hidden items and items with no drawing do not stay as loose items: an item that the app can draw is drawn, and the others go. Form fields stay fields that can be filled in. Tick **Include form fields** to draw their values into the page as well; then nobody can fill in the new file. A signature field with no signature stays when the fields stay. The step stops when a letter of a field has no font on your PC, and the message names the field.

## Edit
Four sub-tools, all in the Workspace:
- **Forms**: fill out / flatten AcroForm fields. Typed AcroForm values stay when you switch to another sub-tool and back. The first **Save filled copy** asks for a path. A later save writes over that saved copy without asking, starts from it, and sends every value that differs from it. After a save the workspace shows the saved copy with its values. A value you change while a save is still writing stays unsaved, and the next save writes it.
  - A click on a field on the page selects its row in the panel, scrolls the list to it and puts the cursor in it. A click on a row shows the field on the page and marks it with a frame. This works in single page and Book view, on a turned page and at each zoom. While you place a new own field, the click places it and selects nothing. In Book view this works on both pages.
  - The list has each field once, with the pages on which it shows. The fields of a page stand in the order of their names, and "row 2" comes before "row 10". Two fields can have the same name: the marked box on the page shows which one you change.
  - A field for more lines has a box with more lines. Press **Enter** for a new line. A field for one line takes no line break: a pasted break becomes a space or goes away.
  - A signature field has no text box. It says **Empty, not signed** or **Signed**, and what the check of the file found: nothing was changed after the last signature, something was added or changed, or the app cannot check it. The app does not say who signed. A time stamp of a program has the name **Time stamp**.
  - A scanned form has no AcroForm fields. **Find fields** detects the empty cells and lines of the page: one field per visible table cell. A cell whose printed label leaves no room to write (for example "Name:" or a column header) is not a field. A cell with a label and a wide empty part stays a field.
  - A document can mix native form fields and printed boxes (a scan appended to a form). **Find fields** is then offered below the native field list and works on the page in view. A detected box is left out when native form widgets cover at least half of it, so one cell never gets two fields. A small widget inside a large cell, such as a checkbox in a corner, does not hide the cell. Once boxes are found, the button under them is named **Save form values and detected fields** and writes both kinds of value.
  - Values you type stay on the page in every tool and sub-tool until you save them. This holds on the page in view and, in book mode, on the facing page of the spread. The page thumbnails do not show unsaved values. A typed AcroForm value shows at its form field on the page; a radio group shows its choice in the panel only.
  - Typed AcroForm values are unsaved work. The close dialog asks before they are lost. **Save and continue** in that dialog, or the toolbar Save, writes them (together with the detected-field values, form values first). **Continue without saving** drops them. The recovery copy keeps them for a restart after a crash. After your first Save, the automatic save writes them into the saved file too.
  - A click on a filled cell edits its value. A cell never gets a second value: a click on a cell with a saved value opens that value for editing, and the next save replaces the saved value instead of adding one on top. A value you change while a save is still writing stays unsaved, and the next save writes it.
  - Delete the text of a saved value and save: the saved value is deleted and the cell reads as unfilled when you open the file again. A new fill with no text is not written.
  - A value longer than its cell is clipped at the cell edge, on the page and in the saved file. It never covers the neighbouring cells. Make the font smaller or the value box wider to show all of it.
  - A value dragged partly off the page moves back onto the page and keeps its size. A value resized past the page edge is cut at the edge, on any of the four sides and on a rotated page.
  - **Save filled copy** (detected fields) writes each value as a FreeText annotation with an appearance stream (`/AP`). The values are not flattened and are not AcroForm values; any PDF reader shows them. After a save the workspace shows the saved copy, and cells that hold a saved value show as filled. A later save starts from that saved copy, so all values stay. The saved copy is replaced only after the new file is written completely. When the save fails, the panel says why (for example, the file is open in another program).
- **Annotations**: text notes, highlights, shapes, free-draw. A new one is in the list of the panel and shows on the page at once, in the middle of the page. It looks as it does after your own save, in Print and in other PDF programs: with its dashes, its line ends and the icon of a note. An automatic save writes it into the file too, and it then stays in the list, so you can still undo it.
  - **Change a new shape on the page**: a new highlight, note, rectangle, ellipse, line or ink drawing is selected when you add it. Click a shape to select it. Click the border of a rectangle or an ellipse that has no fill; a click in its empty middle goes to what is below it.
    - Drag the selected shape to move it. It stays on the page.
    - Drag a square handle on one side to make a rectangle, an ellipse, a highlight or an ink drawing larger or smaller. The pen of an ink drawing keeps its width. A line has a handle at each end. A note has one size, so you can only move it.
    - Press Delete to remove the selected shape, or Escape to clear the selection. In a text field these keys edit the text and do not touch the shape.
    - One drag is one step of Ctrl+Z.
    - A rectangle or an ellipse with no border and no fill shows nothing, so it is not saved.
    - You can change a shape until your own save. The shapes that are already in a file cannot be moved here.
  - **Font of a text box**: the list opens with the current font and your five most used fonts. Below them are all fonts of your PC that a PDF can hold, each in its own look. Type a part of the name to search. The arrow keys, Home, End and Enter work too. The line below the list says how many fonts are not shown ([Known issues](../../KNOWN_ISSUES.md)).
  - **Bold** and **Italic** are off when the font has no such style; the tooltip says why.
  - **Size**: use minus and plus, choose a size from the list, or type a size from 4 to 400 points and press Enter. A comma and a point both work. A smaller or bigger number goes to 4 or 400. A text that is no number brings the last size back.
  - **Colour**: drag on the wheel, or focus it and use the arrow keys: left and right change the hue, up and down the saturation, and Shift makes bigger steps. The slider sets the brightness. The HEX field takes `#1a2b3c`, `1A2B3C` and `#abc`. Fill and background also have an opacity and **No fill**. A choice of the colour that the item has already makes no step of Undo.
  - **Alignment**: left, centre or right, and top, middle or bottom of the box.
  - A click on a pending text box opens the same controls on the page. **Confirm**, Enter in the text field or Escape closes them. One Escape closes one thing: an open list first, then the controls.
  - A note under the controls names the characters that the font does not have. The PDF does not show them correctly, so choose another font.
- **Text**: real inline text editing of existing content. Replaces text with proper Type0 CIDFont embedding (preserves Slovak/Czech/German/etc. diacritics with no Standard-14 fallback).
  - **Apply (preserve styling)** and **Use redaction replacement** ask where to save the result (the default name is `<name>.edited.pdf`). The edit is written into a file in the app work folder first, then that file replaces the target. The work file is deleted in every case; a file that another program holds open stays, a short note says so, and the app deletes it at the first start at which no program holds it. After the save, the tab shows the saved file, and the next edit starts from it, so two edits in a row both stay, also when you save over the same file. When the save fails, or when the app cannot read the file, the panel says why.
- **Picture signature**: draw a signature, upload a picture, or select a saved signature. It is a picture on the page, not a certificate signature. The drawing area is white in each theme, and the pen starts dark. Select the colour button to change the pen. The app keeps the same picture once. Deleting a saved signature opens a dialog with its name. Select **Delete** to remove it or **Cancel** to keep it. The app does not delete a picture that an unsaved item of an open document uses. It names the document.
- **Stamp and watermark**: make a stamp, or select a saved one, and click the page. The panel lists the saved stamps; **Picture signature** lists the signatures.
  - **From text**: select a ready text (**Approved**, **Paid**, **Copy**, **Confidential**, in the language of the app) or type your own. A second line, the **Date of today**, a **Frame** and the colour are your choice. A long text gets smaller; no part of it is cut. The form keeps the last values while the app runs, so the stamp of the next day is one click, with the new date.
  - **From a picture**: choose a PNG, JPEG, BMP or WebP file. The dialog below opens.
  - **On all pages** makes a watermark. Select a stamp in the list, set the **Opacity** and **Diagonal**, and leave **Pages** empty for all pages or type a list such as `1,3,5-7`. **Put on the pages** asks where to save the result (the default name is `<name>.watermark.pdf`), and the tab then shows the saved file. The watermark is a part of the page, in the middle of what you see and over the content. It has 80 % of the page width, or less when it would leave the page. Your pending items stay pending.
  - **Undo** takes the watermark back, and **Redo** brings it again. Each one saves the file. A later **Save** that writes other work ends this, as it ends every step of Undo. When a program holds the file open, the app says so, and you can press **Undo** again. When another tool saved the file after the watermark, Undo is not possible, and the app says so.
- **Signature or stamp from a picture**: the dialog is the same for both. It takes a file of up to 40 MB and 100 million pixels. The content of the file counts, not the ending of its name. A photo is turned upright. The longer side of the stored picture has at most 1600 pixels. The app saves its own copy, and your file stays as it is.
  - **Remove white background** makes white and near-white parts transparent. The preview shows them as squares. Move **Tolerance** to the right when a shadow of the paper stays, and to the left when a pale line disappears. The other colours do not change.
  - The choice is off when most of the border of the picture is not white, or when the picture is already transparent. The dialog says which one it is.

The page sits on a flat sheet above the canvas. The tool bar and side panels
use quieter controls. Select a page thumbnail to carry its image into the
page view. The carry takes about 200 ms after the page renders. With reduced
motion, or when view transitions are unavailable, the page changes without
animation. Thumbnails keep visible keyboard focus.

### Draw your own form fields

In **Edit -> Forms**, select **Text field** or **Checkbox**. Click the page
to place a default box (text: 140 x 22 pt; checkbox: 14 x 14 pt), or drag
to draw one. A drawn box is at least 12 x 12 pt. Checkboxes stay square.
The box stays inside the page. Placement ends after one field. Press Escape
to cancel placement.

Click a pending box or its row in the list of the fields to select it. The row
says **not saved yet** until you save. The list can also take you to a field on
another page. For a new field, change its name and,
for text, **Multiline** and **Font size** (0 means automatic). Drag the box
to move it, or drag an edge handle to resize it. Arrow keys move it 1 pt;
Shift+arrow moves it 10 pt. Tab to an edge handle to resize with arrow keys
(1 pt, or 10 pt with Shift). The focused handle has a visible outline.
Delete removes the selected box when focus is
outside a text input. **Delete field** also removes it. Ctrl+Z and Ctrl+Y
undo and redo creation, edits, moves, resizes and deletion.

On save, dots in a name become underscores. Control characters and outer
spaces are removed. The name is cut to 128 characters, then a suffix such
as `_2` is added if needed to make it unique. An empty name becomes `Field`.

Use the toolbar **Save** or Ctrl+S to write real AcroForm fields. The close
guard, the recovery copy and the automatic save include pending fields. After
an automatic save the box stays pending, so you can still move it, undo it or
delete it. A pending box stays visible in
other tools and on the facing page of a book spread as a read-only preview.
After saving, its row in the list has a value. Fill it there, or open
the saved PDF in another form reader. Pending fields do not accept values.

To change a saved own field, select **Edit layout** in its row. It becomes a
pending box, and the row keeps its value and says **new place not saved yet**.
Move or resize it with
the same controls, or select **Delete field**. Ctrl+Z and Ctrl+Y undo and
redo these changes, including the selection. The row of a deleted field stays
until the save and says so. Save replaces or removes the
saved field. Source fields and older own fields without the ownership
marker have no layout action. Their values remain available in Forms.
Layout edits keep the saved field's name, filled value and text settings.
The name, multiline and font-size controls apply to new pending fields.
Pending own fields and saved fields opened for layout editing use the same
tinted preview with readable labels in light and dark themes. Typed form
values also use a tinted preview until saved. These preview colours do not
change the PDF content.

## Crop
Draw the box on the page, type its numbers, or let the app find the content of the page. Crop one page or all pages. Crop works on the file that the tab shows (after a save, the saved file). Auto-detect writes its test copy and its test page image into the app work folder and deletes them; it writes nothing next to your PDF and nothing into `%TEMP%`. A test file that another program holds open stays, a short note says so, and the app deletes it at the first start at which no program holds it.

The Crop step of a Pipeline takes the numbers of the box, or finds the content of a sample page (the first page is 1). **Apply to** says which pages it crops: all, the odd ones, the even ones, or a list. **Auto-detect threshold** says how light a dot can be and still count as content.

## Compare
Two documents side by side.

- **Visual** compares the pictures of the pages and says how much of each page is different.
- **Text** compares the words, page by page, in the order of the page, and lists the words that only one document has. A document with no text, such as a scan, gives a note and no result: run OCR on it first. A page that is a picture is named.

**Cancel** stops a comparison. The page images and the difference images are made in the app work folder; the app deletes them at the first start that is more than 24 hours later. After any save of an open tab, both panes read their files again. Any save of an open tab after the start of a comparison, also of a tab that is not compared, hides its result with the note "A document was saved after this comparison started. Run the comparison again." The same happens when a tool, a Pipeline or another program replaces a file that is open in a tab. Compare does not notice this for a file that is not open in a tab: the earlier result then stays, so run the comparison again. When the app cannot read a compared file (another program holds it open), the panel says why.

## Unlock
A PDF that opens only with a password is locked for every other tool too. Each tool, and a Pipeline before its first step, stops with a message that names Unlock, and writes no file. In a list of files the row of the locked file says so. A Pipeline that starts with **Unlock** takes such a file. When you open it in the workspace, the app shows the same message and opens no tab.

Removes the user/owner password from a PDF you have rights to open. Type A (owner-only permission lock) is automatic; Type B (user open password) accepts the password you type. The unlocked copy is written by qpdf in the app work folder first, and then replaces the target, so a qpdf error leaves the target as it was. Secondary Recovery mode runs Dictionary or Brute force attacks via pdfcrack.

## Convert
One tool with two directions. Choose the direction at the top of the page:

- **PDF to another format** takes one PDF.
- **Another format to PDF** takes one or more files and makes one PDF, in the order of the list. You can change the order as in Merge.

A change of the direction keeps the files and the options of the other direction while the page is open. A file that belongs to the other direction does not get into the list, and the message names the right one. **Convert** in the toolbar of an open document starts **PDF to another format** with that document. In the list of runs and in a Pipeline the directions are called **Convert from PDF** and **Convert to PDF**.

### PDF to another format
Tier A (text): TXT, HTML. Tier B (office): DOCX, ODT, RTF, ePub. Pictures: JPG, PNG, TIFF. The converter writes into the app work folder; each output file then replaces the file of the same name in the output folder, one at a time.

| Option | For | What it does |
|---|---|---|
| Pages | every format | All pages, or the pages that you type: `1-3, 5`. The numbers are the ones that you see, from 1. `3-1` is the same as `1-3`. |
| Resolution | JPG, PNG, TIFF | 72 to 600 dpi |
| Colours | JPG, PNG, TIFF | Colour or Grey |
| Quality | JPG | 1 to 100 |
| Version | PDF/A | PDF/A-1b, 2b or 3b, made by Ghostscript |

A page that the document does not have, an empty list and a wrong text stop the run before any work, with a message beside the field. The name of a picture has the number of its page in the document: `Contract-5.png`. A TIFF is one file with a page for each page.

A DOCX, ODT or RTF comes from LibreOffice, which reads the PDF as a text document. An EPUB holds the text of the pages; pictures and columns can be lost.

### Another format to PDF
Images (JPG/PNG/TIFF/BMP), office (DOCX/ODT/XLSX/PPTX/RTF/ePub), HTML.

When all the files are pictures, each one gets a page:

| Option | What it does |
|---|---|
| Page size | Size of the picture, A4, Letter, Legal, or your own width and height in millimetres |
| Orientation | Follows each picture, portrait, or landscape |
| Margins | The space around the picture in millimetres |

A TIFF with more pages gives a page for each of them, in their order. A small preview inside a TIFF is not a page. A picture keeps its proportions, is never cut, and stands in the middle. A photo that a phone turned stands upright. The step of a Pipeline has the same options.

LibreOffice converts the Office files, HTML and RTF and keeps their pages. An ePub needs no LibreOffice: PDF Editor puts its chapters, one after another, on A4 pages. A book that a shop locked (DRM) gives no PDF, and the message says so. A book with a chapter that is cut or damaged gives no PDF either, because its text would be missing.

LibreOffice writes into the app work folder, and the PDF then replaces the target.

## OCR
Tesseract 5 sidecar. Languages of the setup: English (always installed), Slovak, Czech, German and Polish (each a choice in the setup). Settings > Components adds more. OCR offers only the languages whose files are there; when English is not there, it starts with the first one and says so. Output modes: a PDF with a text layer, the same PDF with a `.txt` file, or only the `.txt` file. Slovak diacritics preserved through Type0 CIDFont injection. The app keeps the text of each page that OCR read, and a second run with the same settings uses it. When you replace the file of a language, the pages are read again. OCR makes its page images in the app work folder, never in `%TEMP%`, and deletes them when the run ends.

**In an open document.** When the page on screen is an image, **Edit -> Text** and **OCR** in the toolbar say "This page is an image. Run OCR to edit its text." A page is an image when it has at least one picture and no text that you can select.

1. Choose the language of the text. The list starts with the languages of your last run, then with the language of the interface.
2. Click **Run OCR on this page**. **More options** opens a dialog with the pages (this page or the whole document), the engine, more languages, the resolution and the page layout. **Run OCR** in the dialog is off until the app knows whether the page is a scan. When the page is no scan, the dialog says so and only **Whole document** can run. **Escape**, the X, **Cancel** or a click outside close the dialog.
3. Choose where to save the result. The default name is `<name>.ocr.pdf`. Your file changes only when you choose the same file.

A card in the lower right part of the page shows the progress and **Cancel OCR**. It then shows the result or the error, and a long text scrolls inside it. When the run ends, the same tab shows the saved file: search finds the words and **Edit -> Text** lists them. Your pending items, typed form values and Undo stay, and the next **Save** writes them. A **Save** or a print during the run waits until OCR ends, and the card says so. Cancel OCR to go on at once. An automatic save waits too. While OCR runs you cannot change a text in **Edit -> Text** or in **OCR**, because the run writes a new file. When you cancel, when a page fails or when you close the tab, no file is created or changed.

**Whole document** reads only the pages that are images. The result says how many pages it skipped. A second run reads none of them again. The OCR step of a Pipeline reads all pages.

**Scanned text** edits the words of an OCR layer that this app made. **Erase selected words** and **Replace selected words** ask where to save the result (the default name is `<name>.ocr-edited.pdf`). The edit is written into a file in the app work folder first, then that file replaces the target, and the work file is deleted (a file that another program holds open stays, with a short note, until the first start at which no program holds it). When the save fails, or when the app cannot read the file, the panel says why. The original file stays unchanged unless you save over it. After the save, the tab shows the saved file, the word list is read again from it, and the next edit starts from it.

## Pipeline
Runs more tools one after another, on one file, on a list of files or on every PDF in a folder.

**Build the flow from left to right.** Add a step from the list on the left. It stands to the right of the selected step, or of the last one, and gets a line from it. To connect two steps yourself, drag from the dot on the right side of the first one to the dot on the left side of the next one. Select a step to change its settings on the right.

- **Whole flow**, at the lower left of the canvas, shows all steps. The text of a step never gets smaller than 12 px, so with many steps you move the canvas with the mouse. In a wide window a small map shows where you are.
- With the keyboard, **Tab** goes to the steps and the connections, **Enter** selects one, the arrow keys move a step and **Delete** removes it. A new step gets its line without the mouse: select the step that it follows, then add it from the list. You connect two steps that are already there with the mouse only.
- When a step can remove something that the step before it keeps, the panel on the right says so in one sentence while nothing is selected. Click the sentence to go to that connection. The same sentence is on the warning mark on the line and in the window that starts the run.
- Select a connection to read its warning or to remove it with **Remove connection**.
- Page numbers start from 1 in each step. A list of pages is `1-3, 5`, a list of turns is `1:90, 3:180`. When the app cannot read a list, the field says so and the run stops before it changes a page.
- A step with nothing to do stops the run before the first file: an **Optimise** step with no option, or a **Split**, **Extract Pages**, **Rotate**, **Delete pages** or **Reorder** step with an empty list. The panel on the right says what is missing when you select the step.
- A new **OCR** step starts with the languages of your last OCR, as OCR of an open document does. Your choice in a step is also the start of the next one. A preset keeps its own languages.
- A new step gets its line from the selected step. With no step selected, it gets the line from the only step that has no line out. A step that has a line out gives no second one, **Save** gives none, and **Open file** takes none.
- Connect all steps into one flow. A flow with two parts and no line between them does not run, and a step with no line counts as a part. A message above the canvas names one step of each part. Connect the parts, or remove the steps that you do not need. In 1.1.0 such parts worked on the same files, and their steps could mix.
- **Save preset** and **Load preset** are above the canvas. A preset keeps the places of its steps, also when an older version built it from top to bottom. **Arrange left to right**, on the right when no step is selected, puts the steps in a line. The preset changes only when you save it.
- A preset of 1.1.0 can have the step **Watermark**. That step never worked, and the list of steps does not have it any more. The preset still opens with all its steps, but the flow does not run until you remove **Watermark** and connect the steps that stood beside it. The step **Stamp** does its work.

**The step Stamp** puts one of your saved stamps on the pages. You make and delete stamps in **Edit > Stamp and watermark**; the step has the same list.

- Choose the stamp, one of nine places on the page, the width in percent of the page width, the opacity and the pages: all, the first or the last. The place is the one that you see, also on a turned page. Two **Stamp** steps give two stamps.
- A preset holds which stamp it is, not its picture. When you give the stamp another name, the step shows the new name. When the stamp is deleted, or its picture is damaged, the run stops before the first file and says so.
- The stamp is a part of the page. A file with a digital signature stays as it is. Its result goes to another file, and the run says that the signature does not match that result.

Each step writes into the run's own folder in the app work folder, never into `%TEMP%`, and the run deletes that folder when it ends. The **Save** step and a **Convert** step copy the result to the output folder, and each file replaces its target only after it is complete. The result of a run that does not end with a **Save** step stays in the app work folder; the app deletes it at the first start that is more than 24 hours later. When a file fails, the run dialog says why in its message and in the row of that file (for example, the file is open in another program).

**Names of the results.** A result has the name of the file that you chose, through every step: `report.pdf` stays `report.pdf` after Rotate, OCR or Compress. A step that makes more files adds a number:

| Step | Name of the result of `report.pdf` |
|---|---|
| Split | `report_01.pdf`, `report_02.pdf` |
| Merge | the name of the first file |
| Convert to PNG or JPG | `report-1.png`, `report-2.png`, one for each page |
| Every other step | `report`, with the extension of the new content |

The **Save** step has a name template. `{stem}` is the name above without its extension, `{i}` is the place of the file in the list (from 0; a run on a folder is one run for each file, so it is always 0), `{date}` is the date, `{tool}` is the word `pipeline` and `{ext}` is the extension. A picture or a text never gets the extension `.pdf`, also when the template ends with `.pdf`.

- Two results of one run never replace each other. When they have the same name, the second one gets ` (2)` and the third one ` (3)`: `report.pdf`, `report (2).pdf`.
- A result never replaces a file that the run reads. When the output folder is the folder of the inputs, `report.pdf` gives `report (2).pdf`.
- A file that was there before the run is replaced, as in the other tools. A signed file stays, and the run says so.
- A name that Windows does not take gets the nearest one that it does: `CON` becomes `CON_`, a colon becomes `_`, and a very long name gets shorter.
- The output folder needs its drive (`C:\Documents`). The app makes the folder when it is not there, and it names the folder when it cannot use it.

At the end the window says how many files the run wrote. The app counts them on the disk. After an error the finished files stay. After **Cancel** a run over a list of files leaves no file, and a run on a folder keeps the files that it finished before.

When one file of a list fails, the run stops. A file that opens only with a password stops it before the first step. The row of that file says why, and the other rows say that the run stopped. A run on a folder goes on with the next file.

## Projects
Group related PDFs + saved pipelines. "Run all" iterates each pipeline against the project's files. Export/import as `.pdf-project` for sharing.
