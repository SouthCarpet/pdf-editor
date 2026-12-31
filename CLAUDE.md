# PDF Editor — Claude Code Context

Local PDF manipulation desktop app for Windows 10 and 11, 64-bit. Documents never leave the PC; the allowed network calls are listed under "App-only rules". Rust core + React frontend in a Tauri 2 shell, five sidecar binaries for the heavy operations. LibreOffice is not bundled.

## Stack
- Desktop: Tauri 2 (`tauri = "=2.11"`) + WebView2, React 19 + Vite 6 + TanStack Router/Query + Zustand + i18next + Tailwind 4 + Radix
- PDF: pdfjs-dist 5 viewer, lopdf 0.44 in-process core, sidecars (qpdf 12.x, ghostscript 10.x, mupdf-tools, pdfcrack, tesseract) via `SidecarManager`, LibreOffice for Office conversion: not bundled, the setup installs it as a ticked task or the Install button in Settings > Components does
- Persistence: sqlx 0.8 + SQLite (WAL). FFI: serde + specta + tauri-specta, generates `src/bindings.ts`
- Build: cargo (Rust 1.85, MSVC), pnpm 11.0.3, tauri-cli 2.x, WiX 3.14 for the MSI
- License: AGPL-3.0 (driven by Ghostscript + MuPDF)

## Run / test / build
```powershell
pnpm install
.\scripts\fetch-sidecars.ps1
.\scripts\stage-sidecars.ps1
pnpm gen:bindings

pnpm tauri dev                                    # full desktop app
pnpm dev                                          # frontend only
pnpm test                                         # vitest
pnpm lint                                         # eslint, max-warnings=0
cargo test --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml
pnpm tauri build                                  # MSI in src-tauri/target/release/bundle/msi/
```
Prerequisites: Node 20+, pnpm 11, Rust 1.85 MSVC toolchain, Visual Studio 2026 BuildTools (v143).

## App-only rules
- UI texts live in `src/locales/<code>/`, never in the code. en-GB is the source with every key; en-US holds only the keys whose text differs; every other folder has the key set of en-GB with the plural forms of its language. `src/lib/languages.ts` names the ten codes, which equal `START_LANGUAGES` in Rust. `pnpm check:i18n` enforces this; `node scripts/check-i18n.mjs --release` also needs all ten folders. It reads the syntax tree and refuses a hard-coded text in `src/`; a text that stays (a stored value, a key cap, an example) has an entry with its reason in `scripts/i18n-baseline.json`.
- A sentence of the app about a failure is a `Reason` (`src-tauri/src/error/reason.rs`): a key with values, and its text in `errors.json`. A `detail` holds only the text of another program, a value, or a fault that no user can cause; `error/texts_class_tests.rs` has the closed list of the places that build one. The front end shows an error only through `saveErrorText` or `commandErrorText`.
- A PDF opens through one door: `openPaths` of `useOpenFiles` (`src/components/opening/`). It says what is wrong with a file that is gone, locked or damaged, so a new place that opens a file uses it. A page takes files through `FileDropzone` (a tool through `ToolFile` or `ToolFiles`), which also gets each drop on the window while it is on the screen. The window has `dragDropEnabled`, so the drag events of HTML never come: a list that moves with the pointer uses pointer events (`src/components/files/useRowDrag.ts`). A list of files has rows of `FileRow`, and a row is known by its id, never by its path. A file tool starts with the file of the open document (`openFile` in `useFileList.ts`): the file on the disk, never the base copy, and `UnsavedNote` says when edits are not in it.
- **Show in folder** goes through `useShowInFolder` (`src/components/opening/`), which says when the file is gone. The `<main>` of the page is in `Layout`, and `mainRegion.test.ts` refuses another one.
- A tool runs its command as a job: `useToolJob` on a page, `runJob` of `src/lib/jobs.ts` elsewhere. The job belongs to the app: `Layout` starts the one listener of `job:progress`, the store (`jobsStore.ts`) holds the state and the result, and a page keeps nothing about its run. A job that ended never changes again, and a cancel is only a wish until the command answers. `JobRow` is the one row of a job, on the page of its tool and in `JobOverview` in the top bar.
- A modal window uses `Dialog` or `AlertDialog` of `src/components/ui`, which keep the focus inside and give it back. `src/components/__tests__/dialogFocusReturn.test.tsx` refuses `aria-modal` and `k-modal-root` in any other folder.
- Keyboard shortcuts live in one table (`SHORTCUT_TABLE` in `src/components/workspace/shortcuts.ts`). A key handler asks `commandForEvent` of `src/lib/shortcutRegistry.ts` and names no key; a text that names a key reads it from there. The user's changed keys are in `appStore.shortcuts`. `src/lib/__tests__/shortcutRegistry.test.ts` lists every key handler with its reason.
- Every save of an open document runs in its save queue (`src/lib/saveQueue.ts`) and replaces the file once, atomically, in Rust (`commands.saveDocument`). Read `src/lib/documentSave.ts` and `src/lib/timedSave.ts` whole before you change a save. After an automatic save the pending items stay, and every read and write starts from the base copy (`workingSource`), never from the saved file: that file already holds the items. OCR of an open document (`src/lib/documentOcr.ts`) holds this queue for minutes: a save that the user asks for goes through `runWhenFree`, so the OCR card can say that it waits.
- The file of an open tab can change under it. `savedStamp` in `documentStore.ts` is the file that the tab knows, and `src/lib/fileNews.ts` compares it: on focus and at a job end for each open document (`useFileChecks` in `Layout`), in the loader of the viewer (`fileToShow`) and before each save step. A new writer of an open file sets the stamp through `setSavedPath`, else its own save counts as a foreign change. A new target for a save goes through `pickTarget` or `mayReplace` of `src/lib/pickTarget.ts`, which ask before a newer file is replaced. `src/lib/__tests__/replacedFile.disk.test.ts` checks the content of the files.
- A file with a digital signature stays as it is. `StagedFile::commit` in `src-tauri/src/util/atomic_write.rs` asks `signature_check::is_kept` right before the rename, so the rule holds for each writer: a new writer replaces a user file through that module and never with a rename or a copy of its own. The one file that a save still replaces is the working copy of the tab, whose signature the edits already broke: the caller proves it with the stamp of its last save. A save dialog for a PDF opens through `src/lib/pickTarget.ts`, which asks for another name before a tool starts its work.
- A page goes out of a document through one function: `Whole::keep_pages` (`src-tauri/src/services/kept_pages.rs`). Extract, Split, Organize and the Pipeline steps use it. It copies what the kept pages use, so nothing of a removed page stays in the file: no text, picture, bookmark, link, tag, field or comment. A function that writes the list of the pages in another way starts from `in_one_list` (`services/pdf_editor.rs`), because a page can take its fonts, its size and its turn from a node above it; `commands/inherited_page_tests.rs` has one row for each writer. Never call `delete_pages` of lopdf: it cuts the page out of the list and leaves its content in the file. `commands/removed_page_tests.rs` unpacks each result and looks for the words of the removed page. A kept page keeps only the pictures that its content names, so `kept_pages/unpack.rs` reads each filter as MuPDF and Ghostscript do, also in a damaged content. When it cannot, the run stops with `KeptPageUnreadable` and writes nothing. A new form of a filter gets a row in `commands/removed_page_content_tests.rs`. A form, a pattern, a drawn font, a mask or a look takes a name that its own list does not have from a list around it, so `kept_pages/parts.rs` counts it there; never ask "has it a list". A new way to a content gets a row in `removed_page_content_tests/lists_tests.rs`. `Whole::without_form` takes the form out in the same way, with its scripts, tags and signature data (`commands/form_data_tests.rs`).
- A job that makes a file starts with `AppState::begin_job` and puts its results in place with `WorkFolder::commit_results`. The job looks at its cancel between two files or parts (`RunningJob::steps`) and once more before the first result goes to its place. "Cancelled" means that no result is at its target; "Done" means that all are there. `commands/job_cancel_tests.rs` reads the commands from `src/bindings.ts`: a new job needs an entry there.
- What the signatures of a file say has four answers (`services/signature_check.rs`): unchanged, added after, changed, cannot check. A signature that the code cannot check is "cannot check", never one of the other three. Only a signature that a field in `/AcroForm /Fields` uses says which part of the file is covered (`services/signature_check/fields.rs`), because anybody can add a loose one; the guard keeps the file for each signature. No text says "valid" or "trusted", and none says who signed.
- A certificate signature (`commands/certificates.rs`, `services/pades/`) is the last write: the new file is complete and read again in memory (`prove`) before it goes to its target in one step, and nothing changes it after that. A private key is reached only in `services/pades/key.rs`: one call opens it, and one call signs, because each call can ask the user for a PIN. The list of certificates opens no key. A signed form has a look in each field and no `/NeedAppearances`, because Adobe Reader shows no signature in a form that asks for new looks: `services/flatten/looks.rs` writes the looks for the signature and for "Save to send", and `prove` refuses a file with the flag. The app never writes into a Windows certificate store. A test uses a store in memory (`services/pades/shelf_tests.rs`); the one test that opens the real store is ignored and prints a count only. No text says "valid" or "trusted".
- A text of a PDF (a field name, a value, a title) is read by `services/pdf_text.rs`, never by `decode_text_string` of lopdf: that one loses line breaks and reads three encodings wrong. In the front end one form field is one id in `src/stores/openFormStore.ts`: the row and each box on the pages use it, never the name, because two fields can share a name and one field can have boxes on two pages.
- "Save to send" (`commands/flatten.rs`): `mutool bake` only draws. The app writes the look of each text field first (`services/field_look.rs`), because mutool draws letters outside Latin-1 too low. Then it reads the copy again: the list in the dialog comes from the files, never from what the code meant to write. A look whose transparency group hides its blend mode gets the mode around it (`services/flatten/blend.rs`), because pdf.js draws a group alone; a look for which that changes a colour stays (KNOWN_ISSUES). A new kind of loss gets a line in `FlattenReport`.
- A picture of a page starts from a `DrawnFile` (`services/drawn_file.rs`), and the wrapper of mutool takes nothing else. `DrawnFile::of` gives the user's file, or one work copy for the run in which each field has the look that "Save to send" writes. A letter that no font has shows as `?` there; a file that somebody gets has each letter or is not made. The cache of the pictures has its key from the user's file: a change of the drawing changes `LOOKS` in `cache_key`.
- The content of the saved file is the proof of a save. `src/lib/__tests__/timedSave.disk.test.tsx` runs the real Rust write path: build it first with `cargo build --example save_steps --manifest-path src-tauri/Cargo.toml` (`cargo test` builds it too). The tests look for it in `CARGO_TARGET_DIR` when that is set, else in `src-tauri/target` (`src/test/buildFolder.ts`). Without that program these tests are skipped; `PDF_EDITOR_REQUIRE_SAVE_STEPS=1` makes that a failure, as in CI.
- A tool that saves its result and can be undone uses `src/lib/toolUndo.ts`: one copy per step in `base-copies`, swapped with the file in the save queue. Today only the watermark (`src/lib/watermark.ts`) does. Undo refuses when another save changed the file after the step.
- Signatures and stamps share one library (`commands/signatures.rs`): the index names every picture, both go through `write_replace`, and an entry with no `kind` is a signature. A picture file of the user is untrusted: `services/stamp_picture.rs` limits it before the decode and holds the only copy of the white background rule.
- Network: only these five calls are allowed: (1) the GitHub update check, (2) the update download (setup and `SHA256SUMS.txt`) after a click on **Update**, (3) an OCR language download (release `ocr-data-1`, published together with version 1.2.0) after a click in Settings > Components, (4) the LibreOffice download from the setup task or after a click on Install in Settings > Components (both run `winget`), (5) the WebView2 download from the setup task. No cloud service, account or telemetry. A new call needs an owner decision.
- The calls stay in Rust or in the setup. The webview stays local: CSP `connect-src` restricted to `'self' ipc: http://ipc.localhost`. `scripts/test-privacy.ps1` lets only `services/release_check.rs` use the HTTP client.
- A PDF that opens only with a password gives `password_required` before any work: `services/pdf_guard.rs` answers for each reader (`load_guarded`), and the wrappers of the external programs ask it. `commands/locked_file_tests.rs` reads the commands from `src/bindings.ts`: a new command needs an entry in one of its lists, and a command that reads a PDF also a call there. lopdf sees a lock only behind a reference; `pdf_guard/lock.rs` reads the one that stands in the trailer itself, so no code loads a PDF past the guard. `pdf_guard/tail.rs` cuts bytes after the end of the file for the reader only, and refuses the start of a later version there; what appends to a file starts from all its bytes. qpdf gets a copy with no tail (`copy_without_tail`).
- A tool that makes a PDF counts the pages of its input with `page_ids` or `page_total`, never with `get_pages` of lopdf, which leaves out a page that is missing from a damaged file. An external program can end with success and lose a page: `check_whole` compares its result. `commands/damaged_file_tests.rs` runs each command over damaged files.
- A picture for a new PDF is read by `services/image_to_pdf.rs`, and a TIFF by `services/tiff_pages.rs`: the crate `image` reads only its first page. An ePub goes to mutool (`services/epub.rs` looks first for a lock, for a file that is no book and for a chapter that is cut or damaged, because mutool answers with success for all three; it asks only for the first tag and its closing tag, because mutool also shows chapters that are no right XML).
- A step of the Pipeline returns `RunFile` (`pipeline/run_file.rs`), which keeps the name of the input: `after` for the same document, `part` for a part, `page` for a picture of a page. A step that writes into a folder of the user goes through `NodeCtx::save`, so no two results of a run get one path and the run counts the file.
- The Stamp step (`pipeline/stamp_step.rs`) draws with `stamp_pages` of the workspace and holds the id of the stamp, never a path. `StampPictures::read` finds each id in the library and copies the picture before the first file of the run; a step that needs another thing of the user does the same, so a missing thing stops the run before it writes. A reason why a flow cannot run also gets its sentence in `useRunStops.ts`, which stops the run buttons. Three examples: a step with an empty list (`nothing_to_do`), a missing stamp, and a flow whose lines do not join all steps (`Pipeline::parts` in Rust, `src/pipeline/flowLines.ts` in the editor).
- A number of a page that the user reads or types starts from 1. Some values count from 0 (`page_index` of Crop, `after_page_index` of Insert blank): `PageNumberField` of `src/components/tools/options/TypedField.tsx` is the one place that changes one into the other. A field for a list or a box uses `TypedField`, which keeps the text as it is typed. `pageNumbers.test.tsx` has one entry for each kind of step.
- An option of a tool changes the result, or it does not exist. The page and the Pipeline step of a tool have one option struct in Rust and call one function. `commands/option_effect_tests.rs` reads the fields of the commands and of the steps from `src/bindings.ts`: a new field needs an entry with the test that proves its effect on the file, and no step reads a field as `_`. A saved preset opens through `src/pipeline/savedSteps.ts`, which gives an old step the values of today.
- Tauri capabilities in `src-tauri/capabilities/*.json` are the security boundary; missing permission is a silent no-op, not an error.
- All sidecar shell-outs go through `SidecarManager` (`src-tauri/src/sidecars/manager.rs`), never `Command::new` directly.
- Fonts of the PC: `services/fonts.rs` has the one list, for the picker, the saves and OCR. It offers only what `font_embed.rs` can embed. Every reader of a font file passes the `face_index` of the list, never 0: a `.ttc` file holds many fonts, and the wrong index writes other letters with no error.
- `src/bindings.ts` is generated by `pnpm gen:bindings`, never hand-edited. CI gates on `git diff --exit-code src/bindings.ts`.
- Rust toolchain is MSVC, pinned in `rust-toolchain.toml`. Do not switch to GNU (mingw export-ordinal overflow).
- `mupdf` and `tesseract` Rust crates are commented out in `Cargo.toml` on purpose; use the mutool/Tesseract sidecars via their wrappers instead.

## Vault and skills
Local knowledge vault: `.vault/` (engine specs, debug notes, PDF-spec quirks, plans). Registry name: `pdf-editor`. Debug notes: `.vault/process/debug/debug_<NNN>_<YYYY-MM-DD>.md`. Cross-vault search: `py A:/projects-vault/scripts/multi_vault.py find <kw> --limit 10 --json`.

Shared vault-ops skills stay in this repo: `/seed-vault`, `/health`, `/next-doc`, `/update-spec`, `/validate-spec`, `/pipeline-docs`. App-specific skills (`gen-test`, `learn-engine`, `uacsaf`, `handoff`) also stay in this repo: `.claude/skills/`. This app's two agents live at the ecosystem root: `A:/projects-vault/.claude/agents/`.


<!-- multi-vault-block:v1 -->
### Multi-vault adapter (skills)

The central registry at `A:/projects-vault/vault/ops/registry.yaml` is the
single source of truth for which vaults exist on this machine. Any skill
that needs to enumerate or operate across vaults should call the central
adapter rather than re-parse the registry:

```powershell
py A:/projects-vault/scripts/multi_vault.py list --include-self --json
py A:/projects-vault/scripts/multi_vault.py paths --no-self
py A:/projects-vault/scripts/multi_vault.py current --json
py A:/projects-vault/scripts/multi_vault.py find <kw> --limit 10 --json
py A:/projects-vault/scripts/multi_vault.py for-each --cwd-mode project -- <cmd>
py A:/projects-vault/scripts/multi_vault.py doctor
```

The adapter auto-detects the caller's project from `$cwd`. No env var
required for the common case.

**Calling convention for upgraded skills:**

| Invocation                        | Scope                                         |
|-----------------------------------|-----------------------------------------------|
| `/<skill>`                        | THIS project's vault only (original behavior) |
| `/<skill> --all`                  | Every enabled vault in the registry           |
| `/<skill> --vault <name>`         | One named sibling vault                       |

No separate tag is required. Default behavior stays single-vault so
existing callers are unaffected. See
`A:/projects-vault/scripts/README.md` for the full list.

### Documentation follows every change

For every change that alters behaviour, output, limits, host integration or
version-dependent facts, update README and every affected document in the
same task. Briefs name the documents. The additive-surface inventory has one
bullet for each new field, key or rule. An independent verifier checks
documentation currency with quoted facts and section attribution. Before a
version bump, scan all version-bearing sentences, including About, Stav,
install and checksum text. Rule:
`A:/projects-vault/vault/knowledge/rules/rule_docs_follow_every_change.md`.

### Owner decisions go through a choice page

When Michal must decide more than one thing, or choose between visual
proposals, build a local choice page and read his answer from the file the
page sends back. Do not ask a list of questions in chat. Rule:
`A:/projects-vault/vault/knowledge/rules/rule_owner_choice_pages.md`.

```powershell
py A:/projects-vault/scripts/choice_page.py serve <spec.json> --out-dir <dir> --port 0
```

The skill `choice-page` in this project (`.claude/skills/choice-page/SKILL.md`)
holds the steps. Every choice card carries a "Čo to je" block (what it does,
who uses it, what state it is in) above "Prečo sa pýtam". The tool is a plain
CLI plus a browser, so a Codex, Grok or Gemini session uses it the same way as
a Claude session: add `--open` when the session runs outside T3. One simple
question may stay in chat.
<!-- /multi-vault-block:v1 -->
