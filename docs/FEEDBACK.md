# FEEDBACK — Feature Evaluation

Score every candidate feature 1–3 on each axis, then multiply to prioritize.

| # | Feature | Frequency (1-3) | Feasibility (1-3) | Impact (1-3) | Score (F×Fe×I) | Decision |
|---|---------|------------------|--------------------|--------------|---------------|----------|
| 1 | Find & Replace (Ctrl+F) | 3 | 3 | 3 | 27 | Done |
| 2 | Dropdown filter rows | 3 | 4 | 3 | 36 | Done (Phase 18) |
| 3 | Sort selected range | 2 | 4 | 3 | 24 | Done (Phase 18: multi-key, colour, custom list) |
| 4 | Conditional formatting | 2 | 2 | 2 | 8 | Done (Phase 16) |
| 5 | Add 10 more formulas | 3 | 4 | 3 | 36 | Build |
| 6 | Drag autofill | 4 | 3 | 4 | 48 | Done |
| 7 | `TEXT()` / date display | 3 | 3 | 3 | 27 | Done |
| 8 | Pivot tables | 1 | 1 | 2 | 2 | Later (review L2) |
| 9 | Format the whole selection | 3 | 3 | 3 | 27 | Done |
| 10 | Paste styles from Excel/Sheets | 3 | 3 | 3 | 27 | Done |
| 11 | Embedded video / webm cells | 2 | 2 | 3 | 12 | Park (Phase 5) |
| 12 | HTML widget cells (DOOM) | 1 | 1 | 3 | 3 | Park (Phase 5) |
| 13 | Keep unknown parts on save | 3 | 2 | 3 | 18 | Phase 12 (trust) |
| 14 | Cross-sheet references | 3 | 3 | 3 | 27 | Done (Phase 13) |
| 15 | Charts: bar, line, pie | 3 | 2 | 3 | 18 | Phase 15 |
| 16 | Conditional formatting + dropdown lists | 3 | 2 | 3 | 18 | Colour rules done (Phase 16); dropdown lists and input checks done (Phase 17) |
| 17 | Filter dropdown with rules | 3 | 3 | 2 | 18 | Done (Phase 18) |
| 18 | Cell comments / notes | 3 | 3 | 2 | 18 | Done (2026-12-15) |
| 19 | Unhide one row/column, F4 `$` toggle | 3 | 3 | 2 | 18 | Done (2026-12-15) |
| 20 | Right-click menu on row and column headers | 3 | 3 | 2 | 18 | Done (2026-12-16) |

## Instructions

- Keep this table as the living backlog.
- Fill in your own entries as you go.
- Anything scoring ≥ ~20 moves into ROADMAP.md as a checkbox.
- Anything < 10 → drop or park.

## What changed since last release

Date: 2026-12-16 (right-click menu on row and column headers)

- Right-click a row header or a column header: a small menu opens with
  Insert Row(s) Above / Delete Row(s) / Hide Rows / Unhide Rows, or Insert
  Column(s) Left / Delete Column(s) / Hide Columns / Unhide Columns. The
  labels and actions come from the Sheet menu.
- The right mouse button no longer acts as a left click on the grid. Before,
  a right-click on a header collapsed a multi-row or multi-column selection to
  one row or column before the menu opened.
- To stay under the 64 KB cap, the dialog close wiring moved into one shared
  helper `src/core/ui.ts` (also shared `esc` and `baseName`), a few messages
  got shorter, and one log line was removed.
- Sizes: desktop 63.94 KB gzip JS (+1.23 KB lazy chunk), 5.86 KB gzip CSS;
  browser 61.43 KB gzip JS, 5.83 KB gzip CSS, engine 4617 kB. Inside the
  64 KB / 8 KB budget (0.06 KB JS headroom).
- Checked in headless Chromium on 2026-12-16: 49 checks passed (header menus,
  Hide/Insert/Delete/Unhide with hidden rows and columns, right-click keeping
  a multi-row/column selection, cell menu and corner, dialogs closing on
  Escape, Enter, Ctrl+Enter and backdrop click). Not checked by hand: the
  desktop window and the desktop file picker.

Date: 2026-12-16 (fixes to unhide/F4, after the owner's test)

- Shift+click on a row or column header now extends the selection from the
  first row or column. Before this, "click row 1, Shift+click row 4, Unhide
  Rows" selected only row 4.
- Hand-hidden rows and columns now move with the data on Insert/Delete Row and
  Insert/Delete Column. Hide row 3 and insert a row above row 1: the hidden
  row is now row 4, not row 3 (before, the row numbers looked unchanged and
  no new row seemed to appear).
- The F4 test on the owner's desktop app ran an old build (its log still had
  the removed "Set cell" lines). Close the open `ledge.exe` and run
  `npm run tauri build` to get the new desktop app; the desktop window still
  needs a hand check.
- Budget after the fixes and a few more removed error-log calls: desktop
  63.94 KB gzip JS (+1.23 KB lazy chunk), 5.86 KB gzip CSS; browser 61.43 KB
  gzip JS, 5.83 KB gzip CSS, engine 4617 kB. Inside the 64 KB / 8 KB budget
  (0.06 KB JS headroom).
- Checked in headless Chromium on 2026-12-16: 31 checks passed (F4 with the
  caret inside `=A1+B2` and before `)` in `=SUM(A1:B2)`, commit + Ctrl+Z;
  Shift+click headers; hide rows 2–3 and 5, select rows 1–4, Unhide says
  "Showed 2 rows" and row 5 stays hidden; filter + hand-hidden row + Unhide
  shows only the hand-hidden row, Clear Filter restores the filter rows;
  hidden row moves 3 → 4 on insert above row 1 and back on delete; hidden
  column moves C → D on insert left).

Date: 2026-12-15 (unhide rows/columns and F4 `$` locks)

- Sheet > Unhide Rows / Unhide Columns shows the rows or columns hidden by
  hand inside the selection; select across them first. Rows hidden by a filter
  stay hidden until Clear Filter, and Show All still shows everything. Both
  Hide commands now point to the new command in the status line.
- While editing a cell or the formula bar, F4 flips the `$` locks on the
  reference at the cursor: A1 → $A$1 → A$1 → $A1 → A1. In a range it flips the
  end at the cursor. F4 repeat-last-action is not built yet.
- Duplicate debug/info/user log lines were removed from the screen code so the
  new work fits the cap. The status bar and dialogs still show the messages.
- Budget: desktop 63.92 KB gzip JS (+1.23 KB lazy chunk), 5.86 KB gzip CSS;
  browser 61.40 KB gzip JS, 5.83 KB gzip CSS, engine 4617 kB. Inside the
  64 KB / 8 KB budget.
- Not checked by hand: the Tauri window. Rust tests (141 app, 126 browser
  engine) and both builds pass. Web app checked in headless Chromium (27
  checks: F4 in the formula bar and cell editor, range end; hide, click
  through hidden rows/columns, unhide, nothing-hidden message; screenshot of
  the Sheet menu viewed).

Date: 2026-12-15 (cell comments / notes)

- Insert > Comment on this cell… adds, edits or removes a note on the active
  cell. A cell with a comment has a small amber dot in its top-right corner.
  Save, Delete, Cancel and Escape work; Ctrl+Enter saves; one Undo step
  restores or removes a comment change.
- Classic Excel comments are read and written (`xl/commentsN.xml` + VML note
  shapes, `legacyDrawing`, relationships, content types). New notes use the
  author "Ledge"; existing authors are kept on edit. Comments move with
  inserted or deleted rows and columns. Threaded comments (Excel 365 reply
  style) are kept as raw parts on save but are not shown or edited.
- Budget: desktop 63.93 KB gzip JS (+1.23 KB lazy chunk), 5.86 KB gzip CSS;
  browser 61.42 KB gzip JS, 5.83 KB gzip CSS, engine 4617 kB. Inside the
  64 KB / 8 KB budget.
- Not checked by hand: the Tauri window and an Excel open/save round trip of
  Ledge-written comments. Rust tests (141 app, 126 browser engine) and both
  builds pass. Web app checked in headless Chromium (21 checks: dialog, typing,
  save, reopen, edit, Escape/Cancel, delete, undo; screenshots viewed).

Date: 2026-12-15 (input checks and dropdown lists, Phase 17)

- Data > Input checks (lists and limits)… lists, adds, edits and removes the
  sheet's rules: list from a range or typed values, whole number, decimal,
  date, time, text length, custom formula, any value; ignore blank cells; hint;
  error alert with stop/warning/information style.
- A cell with a list check shows a ▼; click it or press Alt+Down; Up, Down,
  Enter and Escape work; picking an item sets the value and formulas recalc.
- A value that breaks a check gets a red corner mark and the rule's alert as a
  toast and status line. Values are never blocked.
- `dataValidation` is read and written; unknown rule kinds keep their own XML;
  cross-sheet lists and `x14` checks stay as raw XML (not listed or marked).
- Budget: the owner raised the JS cap to 64 KB for this phase. Desktop 63.59 KB
  gzip JS (+1.23 KB lazy chunk), 5.81 KB gzip CSS; browser 61.12 KB gzip JS,
  5.78 KB gzip CSS, engine 4589 kB. Inside the 64 KB / 8 KB budget.
- Fix: typing in the File name box of the Ledge file popup no longer starts a
  cell edit behind it; grid keys are off while a text box has focus, and the
  Ledge popups keep non-Escape keys from the grid.
- Not checked by hand: the Tauri window, an Excel open/save round trip, and a
  cross-sheet list in a real file. Rust tests (135 app, 120 browser engine) and
  both builds pass. The dialog and list popup were checked in headless Chromium
  (47 checks) and the web app on the sample sheet (24 checks: save a rule, hint,
  arrow, list pick, Alt+Down, error toast, red mark, rule listed again, clear).

Date: 2026-12-15 (version history list)

- File > Version history… lists the saved copies, newest first: date and time
  and file size on each row. Click a row or use ArrowUp, ArrowDown, Home and
  End to pick a copy; Restore and Save a copy… use the picked copy. Escape or
  a click outside closes the box. Desktop only (the browser build has no
  saved copies).

Date: 2026-12-15 (filter and sort, done right, Phase 18)

- Data > Filter… puts a ▼ on each column header of the data block. The popup
  under the ▼ ticks values (with Blanks), or filters by Text contains, Number
  is greater than / less than, Top N values or Show all rows. Rows hide; they
  are not deleted. Data > Clear Filter brings every row back and keeps the
  arrows.
- Several columns filter together (a row must pass every rule). The filter
  state is saved in the file as `autoFilter`; rules Ledge cannot draw are kept
  as raw XML.
- Data > Sort… sorts by up to five keys in order: A to Z, Z to A, fill colour
  on top, text colour on top, or a custom list. The first row can be kept as a
  header. Sort A to Z / Z to A use the same Rust sort. One undo step; moved
  formulas shift their row references.
- Inserting or deleting rows or columns moves the filter range and column
  rules; a rule on a deleted column is dropped.
- Build: the minifier changed from esbuild to terser (dev dependency only) to
  stay under the 60 KB gzip cap. Desktop 59.5 KB gzip JS (+1.2 KB lazy chunk),
  5.71 KB gzip CSS; browser 57.2 KB gzip JS, 5.68 KB gzip CSS.
- Not checked by hand: the Tauri window, saving a filtered sheet and opening
  it again, sorting by colour on real coloured cells, and arrows on a frozen
  header row. Rust tests (119 in the app, 104 in the browser engine) and both
  builds pass. In the headless browser page an A1:B5 table was built: the
  filter popup and its rules (values, contains, greater, less, top 1), Clear
  Filter restoring the rows, two-key and custom-list sort, Sort Z to A from
  the menu, and the colour rules dialog (open, edit, save, clear) all worked
  with no console errors.

Date: 2026-12-15 (colour rules — conditional formatting, Phase 16)

- Format > Colour rules… opens a dialog that lists the sheet's rules and adds,
  edits, moves up or down, removes, or removes all of them. Rule 1 wins over
  rule 2.
- Cell rules: greater than, less than, between, equal to, text contains,
  blank, and formula is true. Each can set a fill colour, a text colour, or
  both. Top and bottom N, a two-colour scale and data bars are included.
- The user's own fill stays on top of the rule colour; the rule's text colour
  applies only when the cell has no text colour of its own.
- `conditionalFormatting` is read and written in the sheet XML, with the rule
  colours in `styles.xml` `<dxfs>`. Rules Ledge cannot draw (icon sets,
  three-colour scales, others) are kept as raw XML with their style and
  written back unchanged. Inserting or deleting rows or columns moves rule
  ranges; each rule change is one undo step.
- Not checked by hand: the Tauri window, the desktop save/open path, the
  Remove all button and range moves on insert/delete rows in the browser page.
  Rust tests (106 in the app, 91 in the browser engine) and both builds pass.
  In the headless browser page a rule "A1:A5, cell value greater than 5" was
  added from the Format menu: the canvas painted the matching cells pink, the
  dialog listed the rule again, Undo cleared the colour and Redo brought it
  back, with no console errors.

Date: 2026-12-15 (Sort and Remove Duplicates keep formulas right)

- Sort and Remove Duplicates now rewrite formulas that move to another row:
  relative row references shift by the distance the cell moved (`=B2*2` in
  row 2 becomes `=B4*2` in row 4), `$` locks stay, sheet names stay as written,
  and whole-row references such as `2:5` move too. A reference above row 1
  becomes `#REF!`.
- Remove Duplicates clears the rows left at the bottom, value and format
  together. Sort and Remove Duplicates are each one undo step.
- Not checked by hand: the Tauri window, and Remove Duplicates in the browser
  page. Rust tests (95 in the app, 80 in the browser engine) and both builds
  pass. In the headless browser page a 2-row table was sorted A to Z from the
  Data menu: the rows swapped, the moved formulas followed their rows, and
  one Undo put both rows back. No console errors.

Date: 2026-12-15 (Phase 13: formulas that read other sheets)

- Formulas can read other sheets: `=Sheet2!A1`, `='My Sheet'!B2`,
  `=Sheet2!A1:B4`, `=$Sheet2!$A$1`, whole columns and 3D ranges
  (`=SUM(Sheet1:Sheet3!A1)`). Sheet names are matched without case.
- Quoted names work with a space, a doubled apostrophe or a `!` inside.
- Renaming a sheet rewrites every formula that pointed at it, on every sheet,
  and quotes the new name as Excel does.
- A missing sheet gives `#REF!`; `IFERROR` and `IFNA` can catch it. All eight
  error codes are read and kept as error values (`#NULL!` is only read, not
  produced in a formula yet).
- One calculation order covers the whole workbook, so an edit on one sheet
  never leaves a stale value on another. Cross-sheet circles show `#CIRC!` and
  the rest of the workbook still updates.
- Copy, fill, insert rows and delete rows keep sheet references right: a
  reference to another sheet keeps its addresses; a reference to the same
  sheet moves with its rows.
- Not checked by hand: the Tauri window, and the value drawn on the grid.
  Rust tests (89 in the app, 74 in the browser engine) and both builds pass.
  In the browser build a new sheet was added and `=Sheet1!E2*2` was put in a
  cell through the editor; the formula bar shows it and it stays after a tab
  switch. The cell's drawn value and the desktop window were not checked.

Date: 2026-12-12 (Phase 12: the save question, the first run, the speed numbers)

- Closing, File > New and opening over an old workbook now ask Save / Do not
  save / Cancel. Before, the question could only throw the work away. If the
  save is cancelled or fails, the close or the new workbook waits.
- The browser build asks as well (the tab's own close question), and its
  title-bar X says the tab owns the close.
- First run shows a small sample sheet with live formulas and one status line:
  "This is a sample. File > Open, or drop an .xlsx here." No wizard, no tour. It
  shows once and is never marked unsaved.
- Speed in a release build: 10k rows (100,000 cells) read in 355 ms; 50k rows
  (500,000 cells, 2.6 MB) read in 2.12 s. Write was 483 ms and 2.68 s. The
  window open time is still not measured, and this was not the weak PC.
- File > Open… now opens every format Ledge can read: .xlsx, .xlsm, .xls,
  .xlsb, .ods and .csv. This needed a real fix: the fallback reader was fixed to
  the .xlsx format, so .xls, .xlsb and .ods never opened. A new Rust test writes
  a real .ods file and opens it (57 tests pass). .xls and .xlsb use the same
  reader and are not tried with a real file yet.
- The browser build reads only .xlsx, .xlsm and .csv: the fallback reader needs
  files on disk, so .ods, .xls and .xlsb cannot open there.
- The file types sit under one File > Save row now, which opens a short list of
  its own (Save .xlsx, Save as .xlsx…, Export as HTML…, Export as CSV…). Nothing
  was removed. Checked in the browser build: the list opens under the Save row,
  a click on the Save row keeps the File menu open, and Export as CSV ran and
  wrote the file.
- The menus now have their own bar under the Ledge mark. They used to share the
  title row, which left them cramped next to the window buttons. Checked in the
  browser build: the bar is 30 px, full width, and a dropdown opens at its lower
  edge.
- Still open in Phase 12: the test set of real Excel files, the Excel "no
  repair prompt" check, and the window open time, all on the owner's PC.

Date: 2026-12-12 (Phase 12, first half: keep the parts on save)

- A save keeps charts, drawings, pictures, comments, tables and a macro for
  `.xlsm` files. New `src-tauri/src/io/keep_parts.rs` holds the original archive
  and merges the parts back, with content types and relationships repaired.
- The save question now covers only what is still dropped: conditional formats,
  data validation and pivot tables.
- Found and fixed a real bug: renaming the first sheet never reached the file.
  It came from the writer only naming sheets 2 and up.
- Speed: 100,000 cells read in 673 ms in a release build (2.56 s debug). That
  is the engine only; the window is not timed yet, and 50k rows is not tried.
- Still open in Phase 12: the first-run sample sheet, a test set of real Excel
  files, and the Excel "no repair prompt" check on the owner's PC.

Date: 2026-12-12 (planned Phases 12–20, the switch-over set)

- Owner's call: only the useful features people actually use Excel for. Nine
  phases in `docs/PHASE-12.md`. The rest is a "later" list in the same file,
  added as it goes.
- The bar: a person leaves Excel in one session. Open with nothing lost, work
  the same way, save and send, show the numbers to someone with no app.
- Sharing is decided: one self-contained HTML file per sheet, or a PDF. No
  live co-editing over a LAN or WLAN. Two people on one shared folder get a
  "someone else saved this file" prompt, no more.
- Target: 120 functions in Phase 14, listed in `docs/FUNCTIONS.md`, not 450.
- None of it is built yet.

Date: 2026-12-12 (full feature pass in the web build)

Tested with scripted input in the browser build: same frontend, same Rust
engine as the desktop app.

- Passed: cell entry and the editor, Enter / Tab movement, `=SUM` and a formula
  that reads another cell, selection by click, Shift+Arrow, Ctrl+A and header
  clicks, undo and redo, the dirty title, bold, fill colour and clear fill,
  alignment, font size, number format, border, text rotation, clear formatting,
  insert and delete rows and columns, merge and unmerge, freeze and unfreeze,
  hide and show, page breaks, zoom, sort A to Z, remove duplicates, filter and
  clear filter, text to columns, self-check (one pass row), the data tables
  dialog, add and rename a sheet, tab switch, theme switch, find and replace
  (found a cell and replaced its text), command palette (69 commands, filter,
  Escape), notes panel, context menu and cell history, JavaScript cell
  (2+2 gives 4 and the cell took it; an endless loop stopped after 800 ms),
  settings dialog, print (table built, print called), save (browser download,
  title cleaned), service worker and manifest, and a start with the server
  stopped: the app opened, edited and calculated with no network.
- Sort, remove duplicates and filter need a selected range and say so ("Select
  two or more rows first"). Not a defect; worth a note in the manual.
- Not testable here: clipboard copy / cut / paste (the browser refuses
  clipboard access to a page without focus), the native open and save dialogs,
  the file health warning, backups, version history, the workbook diff, CSV and
  HTML export, recent files, drag and drop, the window buttons, media and widget
  files, the print dialog, and the installer. These need the desktop app, a real
  file picker or a clean machine.

Date: 2026-12-12 (bug: a colour on an empty cell failed)

- Setting a fill or a text colour on an empty cell sent a format with only that
  field. The cell format in Rust required every field, so the edit was refused
  and the app logged "Failed to edit cells". Text, borders and number formats on
  an empty cell failed the same way.
- Fixed in `model/cell.rs`: the whole format struct now takes defaults for the
  fields it does not name. One new test covers it, on the desktop and in the web
  build.
- Also fixed a web-build caching trap: the engine had a fixed file name, so the
  service worker kept serving an old `core.wasm` after an update. The engine URL
  now carries the app version (`core.wasm?v=0.3.0`), and the worker leaves it to
  the normal fetch cache.

Date: 2026-12-12 (Phase 11: ship files, changelog, and the web version)

- Version 0.3.0. `docs/CHANGELOG.md` says what the first real version holds.
- `docs/FILE-FORMAT.md`: the `.xlsx` is a normal Excel file; Ledge's extras
  (notes, checks, links, media, widgets, snippets) sit in `report.ledger.json`
  next to it, so Excel still opens the numbers.
- Publishing: `release.yml` builds Windows and Linux installers on a `v*` tag
  (unsigned until the signing secrets are added), `pages.yml` publishes the web
  build. Neither has been run.
- Portable use: the release build leaves a plain `ledger.exe` for a USB stick.
- **Web version, first cut.** `npm run build:web` builds `dist-web`: the same
  frontend with the same Rust engine compiled to WebAssembly. It installs from
  the browser (manifest, service worker, icons) and opens with the network off.
  A workbook opened in the browser is edited by the same code as on the desktop.
- Files in the browser: the picker returns a made-up path, the file stays in
  memory, Save uses the browser's "Save as" window or a download, and the
  autosave copy lives in IndexedDB.
- Not there yet in the browser: version history, the diff, backups, media from
  an older path. The engine file is about 4 MB and is cached after the first
  visit.
- Rust: the xlsx reader and writer now take bytes as well as paths, so both
  builds share one path. New tests cover the wasm crate's base64 and CSV.
- Budget: desktop 53.1 kB gzip JS; web 51.1 kB gzip JS plus a 4 MB engine.

Date: 2026-12-12 (Phase 10, part three: media, widgets, JavaScript cells)

- Insert > Picture in this cell… puts a picture inside a cell. It is drawn on
  the grid and scaled to fit, so a big sheet still has one canvas, not one
  element per cell.
- Insert > Video in this cell… puts a play mark on the cell. Double-click the
  cell to play the video in a panel.
- Insert > Widget in this cell… picks an HTML file. Double-click the cell to run
  it in a panel. The panel is cut off from the app and from the network: a
  sandbox flag, no page access, and a content rule that blocks every request.
  A widget can draw, animate and run code; it cannot open a socket.
- Insert > JavaScript cell… (also on the right-click menu) runs a snippet for
  the active cell in a worker. The worker is thrown away after 800 ms, so a
  loop cannot freeze the sheet. "Put the result in the cell" stores the value;
  the snippet itself is kept in `report.ledger.json`, so it comes back with the
  file.
- "Remove the extra on this cell" clears the picture, video, widget or snippet
  on the active cell.
- New Rust command `read_file_data_url` reads a picture or video as a data URL
  (our own base64, no new dependency). Two tests cover it.
- Limits: 20 MB for a picture and 120 MB for a video. A media cell that is
  merged shows nothing. A widget cannot load a script or an image from the
  internet, by design.
- Budget after this work: 53.1 KB gzip JS, 5.2 KB gzip CSS (limit 60 and 8).

Date: 2026-12-12 (Phase 10, part two: local data tables)

- Data > Link a data file… reads a CSV, TSV or JSON file from this computer and
  writes its rows into the sheet from the active cell.
- Data > Data tables… lists each link: file name, cell, size, last refresh.
  "Refresh all" reads the files again and writes the rows back. A shorter file
  clears the cells it no longer fills. Remove drops the link and keeps the
  values.
- The delimiter comes from the first line (comma, semicolon or tab). Quotes may
  hold the delimiter and line breaks. A JSON list of objects uses its keys as
  the header row; a list of lists is used as it stands.
- Links are kept in `report.ledger.json` next to the workbook, with the notes and
  the self-checks. Nothing is sent anywhere and nothing polls the disk.
- Limits: 20,000 rows and 200 columns per file. Values only, so a refresh
  replaces what it wrote before; formulas you add beside the block stay.
- Budget after this work: 49.7 KB gzip JS, 5.0 KB gzip CSS (limit 60 and 8).

Date: 2026-12-12 (Phase 10, part one: self-check and notes)

- Data > Self-check… lists the cells you marked, with the value they should
  keep and the value they have now: pass or fail. "Mark active cell" records
  one; right-click > "Mark as expected value" does it without a dialog.
  Delete removes the selected line. Text compare ignores case and extra spaces.
- View > Notes panel… opens a side panel for notes. "Insert the selection"
  turns the selected cells into a small text table inside the notes.
- Both are kept in `report.ledger.json` next to `report.xlsx`. Excel ignores
  that file, so the workbook stays a normal `.xlsx`. It is written on save and
  after each change. A workbook with no name yet keeps the same text in browser
  storage, so the web build works the same way.
- Limits: a check compares text, not format. Renaming a sheet leaves its checks
  on the old name, so those lines then fail against an empty cell.
- Budget after this work: 47.4 KB gzip JS, 4.9 KB gzip CSS (limit 60 and 8).

Date: 2026-12-11 (Phase 9 workbook diff)

- File > Compare two files…: pick the first file, then the second. A box lists
  only the cells that differ: sheet, cell name, old → new, with "(empty)" for a
  blank side.
- Sheets on one side only are marked ("only in the first file"). The list stops
  after 2,000 cells and says so.
- Values and formulas only. Formatting, widths and page setup are not compared.
- The first file does not open; both are read from disk in the background.
- Bug found by this work and fixed: saving put a second "=" into every formula,
  so a saved file opened with broken formulas. Formulas now keep their text.

Date: 2026-12-11 (Phase 9 per-cell history)

- Right-click a cell: Cut, Copy, Paste, Clear contents, Cell history…
  The menu stays on screen near an edge and closes on click-away or Esc.
- Cell history lists each value change newest first: time, old → new, with
  "(empty)" for a blank side. Up to 100 changes per cell, 5,000 per session.
- Limits: this session only, value changes only. Formatting, row/column edits
  and undo are not logged. Nothing is written to the file.

Date: 2026-12-11 (Phase 9 local version history)

- Every save keeps a copy of the file on this machine. 20 per workbook, newest
  kept. Nothing leaves the computer.
- File > Version history…: a slider walks from Newest to Older, with the time and
  size. Restore puts that copy back (the current file goes to backups first and
  the sheet reloads). Save a copy… writes it to a path you pick.
- Copies sit in the app data folder under `versions/`, one folder per workbook,
  named by the file name plus a hash of its full path. Two files with the same
  name never mix.
- Per-cell history and the two-file diff are also done (entries above).

Date: 2026-12-11 (Phase 8 page breaks, reopen last file)

- Manual row page breaks: Sheet > "Page break above this row" toggles one,
  "Clear page breaks" removes all. Saved in the file as Excel `rowBreaks` with
  `man="1"`, so Excel and LibreOffice print the same pages. The Rust round-trip
  test covers row 10.
- Print puts `break-before: page` on those rows. A printed selection ignores
  breaks.
- The app opens the last file on start (setting on by default). A moved or
  deleted file gives a status line and a blank sheet instead of a dialog.
- Still open: print area, because the xlsx library hides defined names.

Date: 2026-12-11 (Phase 8 window size, repeated print header)

- The app remembers its window size and maximized state. On start it puts them
  back. Size only, never position.
- Settings > "Repeat the first row on each printed page" makes row 1 a table
  head, so page 2 and later show it again. Off by default, like Excel.
  A printed selection never repeats the row.

Date: 2026-12-11 (Phase 8 print setup)

- Settings gains Print paper (A4 or Letter) and Print sideways (landscape).
  File > Print uses them: the page style is set just before the dialog opens,
  so the same printer prints both ways.
- Settings live in `localStorage`, so the web build can reuse them unchanged.

Date: 2026-12-11 (Phase 8 text rotation)

- Format > Turn up 45°, Turn down 45°, Vertical (90°), Flat. Applies to the
  whole selection and shows in the palette. Text is clipped to its cell, as in
  Excel; tall rows come from the user, there is no auto-fit yet.
- The angle saves to the file as Excel's `textRotation` and loads back. A Rust
  round-trip test covers -45°. HTML export and print rotate the cell content too.
- Shrink-to-fit is still open: umya-spreadsheet 2.3.3 cannot store it.

Date: 2026-12-11 (Phase 8 print)

- File > Print (Ctrl+P) prints to paper or to a PDF through the system dialog.
  It prints the selection when one is drawn, else the whole used range.
  The sheet becomes a plain table: the app hides, margins are 10 mm, and the
  table fills the page width with the real column ratios.
- Known limits: no page size or orientation choice yet, no repeated header row
  on page 2, and merged cells print unmerged.

Date: 2026-12-11 (Phase 8 zoom, window buttons)

- Zoom 50–200%: Ctrl+wheel zooms at the pointer, Ctrl++ / Ctrl+- / Ctrl+0,
  View menu items, and a status-bar control (click the number for 100%).
  Row heights, column widths, cell text and the cell editor all scale. Row and
  column headers keep their size, like Excel. Column/row drags store sizes in
  file pixels, so a zoomed drag saves the same width as an unzoomed one.
  The zoom level is remembered on this computer (`localStorage`, key
  `ledger.zoom`); it is not written into the workbook.
- Minimize, maximize and close now sit flush at the right edge of the title bar,
  in Windows order, instead of right after the last menu. Each is 46 px wide.

Date: 2026-12-11 (theme toggle moved)

- The sun / moon button left the title bar and sits at the right end of the
  format toolbar. It stays there when the toolbar scrolls on a narrow window
- The colour wave still starts at the button, so it now spreads out of the
  right edge of the screen

Date: 2026-12-11 (command palette, Phase 9 extra C)

- Ctrl+K opens a palette of every menu command, read straight from the menus
- Type to filter, Up/Down to move, Enter to run, Esc to close
- Menu actions now run through one method, so the palette and the menus share
  the same path (`handleMenuAction`)
- View menu has "Command palette Ctrl+K" for the mouse

Date: 2026-12-11 (no unstyled first paint)

- The stylesheet is linked in the page head instead of being loaded by the
  script, so the chrome is dressed before the first paint
- The window gets a cream background colour, so no white flash before the
  webview draws
- `html` carries the theme background too, for the gap before CSS applies

Date: 2026-12-11 (Phase 7, part one: detect and warn)

- New `file_health` command scans a workbook zip for parts a save would drop
- On open, the status bar and a toast say what the file holds
- Save over such a file asks first: Save a copy… / Overwrite / Cancel
- `.xlsm` and `.xls` are never overwritten in place; Save asks for an .xlsx name
- New dependency: `zip` (read only). Tests: 34 pass

Date: 2026-12-11 (plan phases updated)

- BUILD-PLAN has 11 phases now. Phase 7 is trust and file safety, Phase 8 is
  look and printing, Phase 9 is local history and helpers: all from the review
- Every review item sits inside a phase, marked "review L#"
- Extras moved to Phase 10, shipping to Phase 11

Date: 2026-12-11 (one title bar)

- The window has no system frame now, so the logo and the menus are the title bar
  (that removes the second "Ledge" line at the top)
- Minimize, maximize and close buttons sit at the right of that bar
- Double-click the bar to maximize; thin edges resize the window
- Permissions added: minimize, toggle-maximize, start-resize-dragging

Date: 2026-12-11 (close bug)

- The window held itself open before asking about unsaved work, so the question
  could never be shown and closing hung
- It now blocks the close at once, then asks, then closes on agreement
- New File > Close item, a second way to close that does not depend on Windows
- Added the core:window:allow-close permission

Date: 2026-12-11 (theme files)

- Themes are JSON files now: chrome colours, grid colours, tiled pictures
- Settings has a theme list plus Import theme…, Export theme…, Themes folder
- New commands: list_themes, save_theme, delete_theme, themes_path, read_text_file
- Guide: docs/THEMES.md. Example: docs/examples/paper-and-ink.json
- Helper: tools/tile_to_theme.py turns a small picture into a theme image
- Plan rewritten: online things are opt-in only, with a warning, never default

Date: 2026-12-11 (review added to the plan)

- New "Candidate features from the 2026-12-11 review" section in BUILD-PLAN:
  the fits, the never-list, the differentiators and a near-term order
- Policy written down: local first, online allowed but never needed or forced,
  no telemetry, no background traffic, updates only when asked
- HANDOFF.md updated with the same policy and order

Date: 2026-12-11 (text that reads on any fill)

- A filled cell with no text colour of its own now picks a light cream or a
  near-black ink from the fill's brightness, so dark headers stay readable
- A text colour you set is kept as it is, even white on white
- Same rule in the grid, merged cells, HTML export and the clipboard
- Error text on a dark fill uses a light red

Date: 2026-12-11 (theme wave)

- The theme button now sends a wave out of itself: a soft circle plus a ring
- The theme flips while the wave covers the grid, then the wave fades away
- Skipped when Windows asks for reduced motion

Date: 2026-12-11 (handoff brief)

- New `docs/HANDOFF.md`: what Ledge is, what works, gaps, the feature menu,
  the budget, and how to pick the next feature

Date: 2026-12-11 (themed popups and title bar)

- Open and Save use the app's own file browser, drawn in the Ledge theme
  (path field, up, home, drive chips, folder and file list, file name)
- Ask and Tell boxes (unsaved changes, delete sheet, HTML written) use the theme
- The Windows title bar follows the theme: Light or Dark, set with the window
- New Rust command `list_folder` feeds the file browser

Date: 2026-12-11 (logo)

- New mark: a cream capital L drawn from five cells on a teal tile
- Header, favicon, and every app icon (.ico, .icns, Windows, iOS, Android)
- The icon source is app-icon.png, made by tools/make_icon.py

Date: 2026-12-11 (theme toggle)

- Light theme is now the default, and it is a soft cream theme, not white
- Sun / moon button in the header switches between soft light and dark
- The choice is saved in the settings

Date: 2026-12-11 (Phase 4 and 5, part two)

- Whole column and row ranges in formulas: `A:C`, `$B:$B`, `2:5`
- Filter rows by the active cell value; Clear Filter shows them again
- Sheet > Hide Rows and Show All Rows (view only)

Date: 2026-12-11 (Phase 4 and 5, part one)

- Data menu: sort A to Z / Z to A by the active column, with header detection
- Remove duplicate rows, one undo step
- Text to columns: comma, tab, semicolon or space
- 29 new functions, `ROW`/`COLUMN` from the formula cell, `TEXT()` formatting
- Typed dates (`2026-12-11`) become real dates with a date format
- `VLOOKUP` follows the Excel default (approximate match without the 4th argument)

Date: 2026-12-11 (Phase 6)

- Delta updates: an edit sends only the cells that changed
- Pixel caches with binary-search hit testing for big sheets
- Cached text measurement for wrapped cells
- Big-sheet test: 10k cells, 200 formulas

Date: 2026-12-11 (Phase 3)

- Insert/delete rows and columns, with formula fixup and undo
- Merged cells: read, draw, save
- Paste Special: values, formats, transposed
- Copy outline, header drag selection, Freeze Top Row
- Ctrl+D / Ctrl+R fills, Alt+Enter line breaks inside a cell

Date: 2026-12-11 (Phase 2)

- Native open/save dialogs, recent files, drag-a-file-to-open, last folder remembered
- Autosave with a recovery prompt at startup, plus backups before open/save
- CSV import and export; HTML snapshot export (opens in any browser, print to PDF)
- Title bar shows file, sheet and unsaved state

Date: 2026-12-11 (Phase 1)

- Fixed 20 editor bugs: New, tab switch, Shift+select, Enter, cut, text+number,
  text compare, Excel error codes, formula bar, status stats, title, close guard
- Column widths, row heights and freeze panes now live in the file
- Sheet rename, delete and drag-reorder
- Scrollbars, Page Up/Down, text overflow, fill preview
- Debug log dump is now a setting, off by default

Date: 2026-12-11

- Excel-format engine for numbers and dates (read/write `numFmt` from `.xlsx`)
- Formatting, clearing and Delete now apply to the whole selection
- Copy/paste keeps styles both ways (TSV + HTML clipboard)
- Find & Replace panel (Ctrl+F), drag autofill, header click selection
- Font color, size, alignment, wrap and number format now survive open/save

Date: 2026-08-07

- Added logger + debug shell
- Fixed double-character bug on cell entry
- Seeded demo workbook data
- Wrote docs + push script