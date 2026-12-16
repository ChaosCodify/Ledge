# Changelog

All dates are local. Version numbers follow `major.minor.patch`; the app is at
0.3.0 because it is complete enough to use every day, not because every Excel
feature is in.

## Unreleased — right-click menu on row and column headers (2026-12-16)

- **Right-click on a row or column header** opens a small menu with the Sheet
  menu commands: Insert Row(s) Above, Delete Row(s), Hide Rows, Unhide Rows;
  and Insert Column(s) Left, Delete Column(s), Hide Columns, Unhide Columns.
  The labels and actions come from the Sheet menu, so they stay in step. If
  you right-click inside a selection of rows or columns, the selection stays
  (select rows 4–7, right-click row 6, Hide Rows: all four rows hide).
  Right-click on a cell still opens the cell menu (Cut, Copy, Paste, ...).
- **Fix:** the right mouse button no longer acts as a left click on the grid.
  Before, a right-click on a header collapsed a multi-row or multi-column
  selection to one row or column before the menu opened.
- **Smaller build:** dialog close wiring (Escape / Enter / click on the dark
  backdrop) moved into one shared helper `src/core/ui.ts`, with shared text
  helpers (`esc`, `baseName`), a few long messages shortened and one log line
  removed, so the header menu fits.
- **Sizes:** desktop build 63.94 KB gzip JS (plus 1.23 KB lazy chunk), 5.86 KB
  gzip CSS. Browser build 61.43 KB gzip JS, 5.83 KB gzip CSS, engine 4617 kB.
  Inside the 64 KB / 8 KB budget (0.06 KB JS headroom).
- **Not checked by hand:** the Tauri desktop window, and the desktop file
  picker dialog (Choose File / Save), which uses the shared close helper; the
  browser build uses the browser's own picker. Rust tests pass (141 app, 126
  browser engine; no Rust changed). Both builds pass. Headless Chromium on
  2026-12-16 with the web app on the sample sheet passed 49 checks: row and
  column header right-click menus and their Hide / Insert / Delete / Unhide
  actions with a hidden row or column in place; a right-click inside a 3-row
  or 3-column selection keeps it; cell right-click and the corner still work;
  Colour rules, Input checks, Sort, Data tables, Self-check, Version history
  message, JavaScript cell and Delete sheet confirm close on Escape (Enter
  and Ctrl+Enter work too), and Colour rules closes on a backdrop click. No
  console errors.

## Unreleased — unhide one row or column, and F4 `$` locks

- **Sheet > Unhide Rows / Unhide Columns** shows the rows or columns hidden by
  hand inside the selection. Select across the hidden ones first, then run the
  command; the status bar says how many came back. Rows hidden by a filter
  stay hidden until Clear Filter, and Sheet > Show All Hidden Rows and Columns
  still shows everything. Hide Rows and Hide Columns now point to the new
  command in their status line.
- **F4 flips the `$` locks** on the reference at the cursor while you edit a
  cell or the formula bar: A1 → $A$1 → A$1 → $A1 → A1. In a range such as
  A1:B2 it flips the end at the cursor one at a time. F4 outside editing
  (repeat the last action) is not built yet.
- **Fixes (2026-12-16):** Shift+click on a row or column header now extends
  the selection from the first row or column, so "select rows 1–4, then Unhide
  Rows" works with the mouse. Hand-hidden rows and columns now move with the
  data when rows or columns are inserted or deleted: hide row 3, insert a row
  above row 1, and row 4 is hidden (the hidden row no longer stays on row 3).
  Deleting the new row moves it back to row 3; the same holds for columns.
- **Smaller build:** log calls that repeated the status line or wrote only
  debug or info notes were removed from the screen code, plus a few rare
  error-log calls in catch paths so the two fixes fit. The status bar,
  dialogs and warnings still show the same messages.
- **Sizes:** desktop build 63.94 KB gzip JS (plus 1.23 KB lazy chunk), 5.86 KB
  gzip CSS. Browser build 61.43 KB gzip JS, 5.83 KB gzip CSS, engine 4617 kB.
  Inside the 64 KB / 8 KB budget (0.06 KB JS headroom).
- **Not checked by hand:** the Tauri desktop window. The F4 test sent on
  2026-12-16 ran an old desktop build: its log still had the removed "Set
  cell" lines. Close the open `ledge.exe` and run `npm run tauri build` to get
  the new desktop app (the build could not replace the open file on
  2026-12-16). Rust tests pass (141 app, 126 browser engine; no Rust changed).
  Both builds pass. Headless Chromium on 2026-12-16 with the web app on the
  sample sheet passed 31 checks: F4 in the cell editor with the caret inside `=A1+B2` and before `)`
  in `=SUM(A1:B2)` (four presses each), commit then Ctrl+Z; Shift+click row
  headers selects rows 2–3; hide rows 2–3 and row 5, select rows 1–4, Unhide
  Rows says "Showed 2 rows" and row 5 stays hidden; filter hides 2 rows, hide
  row 8 by hand, Unhide Rows says "Showed 1 row" and the filter rows stay
  hidden, Clear Filter brings them back; hide row 3, Insert Row(s) Above moves
  the hidden row to 4, Delete Row(s) moves it back, hide column C and Insert
  Column(s) Left moves the hidden column to D. No console errors.

## Unreleased — cell comments (notes)

- **Insert > Comment on this cell…** adds, changes or removes a note on the
  active cell. A cell with a comment gets a small amber dot in its top-right
  corner. The dialog names the cell, Save writes the note, Delete removes it,
  Ctrl+Enter saves, and Escape or Cancel closes without a change. A comment
  change is one Undo step.
- **Read and write** classic Excel comments (notes): `xl/commentsN.xml`, the
  VML note shapes (`xl/drawings/vmlDrawingN.vml`), the sheet relationships,
  `<legacyDrawing>` and the content types. Existing author names are kept on
  edit; new notes use the author "Ledge". Comments move with rows and columns
  on insert and delete, and disappear when their row or column is deleted.
  Deleting the last note of a sheet removes its comment parts. Comments on a
  new workbook or a new sheet are written too; comments Ledge did not touch
  are still kept as whole parts.
- **Limit:** Excel 365 threaded comments (the reply style) are not read, shown
  or edited. A save keeps their parts as they were, beside any classic notes.
- **Sizes:** desktop build 63.93 KB gzip JS (plus 1.23 KB lazy chunk), 5.86 KB
  gzip CSS. Browser build 61.42 KB gzip JS, 5.83 KB gzip CSS, engine 4617 kB.
  Inside the 64 KB / 8 KB budget.
- **Not checked by hand:** the Tauri desktop window, and a real Excel
  open/save round trip of comments written by Ledge (including no repair
  prompt). Rust tests pass (141 app, 126 browser engine, including 6 comment
  tests and a browser save test). Both builds pass. Headless Chromium on
  2026-12-15 with the web app on the sample sheet passed 21 checks: dialog
  opens for the cell with focus in the text box, typing does not edit the cell
  behind, Save shows the dot and status, reopen shows the text, Escape and
  Cancel close without a change, edit saves, Delete removes the comment, Undo
  brings it back. Screenshots of the dot, the dialog and the dialog values
  were viewed. No console errors.

## Unreleased — typing in the File name box no longer edits cells

- **Typing in the File name box now goes in the box, not in a cell behind the
  dialog.** The grid key listener ignored focus in text boxes, so letters typed
  in the Ledge file popup (Save, Open, Save a copy, Import) started a cell edit
  behind it. The grid now takes no keys while a text box, drop-down list or
  editable area has focus. The Ledge popups (file, yes/no, choice, message)
  also keep every key except Escape away from the grid behind them, so Delete,
  arrows and typing on a popup button do not touch cells either. Typing in the
  grid after the box loses focus still edits the cell as before.
- **Sizes:** desktop build 63.59 KB gzip JS (plus 1.23 KB lazy chunk), 5.81 KB
  gzip CSS. Browser build 61.12 KB gzip JS, 5.78 KB gzip CSS, engine 4589 kB.
  Inside the 64 KB / 8 KB budget.
- **Not checked by hand:** the Tauri desktop window (the File name box is the
  desktop popup). The popup code was checked in headless Chromium on
  2026-12-15 with a stubbed folder call (32 checks): letters land in File name
  and keep focus, Enter saves with the typed name, Escape closes, Enter in the
  folder path box loads that folder, Delete on a dialog button does not reach
  the grid, and in the web app a focused text box takes keys without changing
  the sheet while grid typing still edits a cell. No console errors. Rust tests
  unchanged (135 app, 120 browser engine); both builds pass.

## Unreleased — input checks and dropdown lists (Phase 17)

- **Data > Input checks (lists and limits)…** lists the sheet's rules and adds,
  edits or removes them: a list from a range or typed values (`Yes,No`), whole
  number, decimal, date, time, text length, custom formula, or any value; all
  eight conditions (between, not between, equal, not equal, greater, less,
  greater or equal, less or equal). Each rule has: ignore blank cells, show or
  hide the ▼ arrow, an input hint (title and text), an error alert (title and
  text) with a stop, warning or information style.
- **On the grid:** a value that breaks a check gets a red corner mark and is
  **never blocked**. The active cell gets the ▼ when it has a list check, and
  the input hint shows under the cell. Click the ▼, press Alt+Down, or press
  Enter on the arrow to open the themed list popup; Up, Down, Enter and Escape
  work, and picking an item sets the cell value (formulas recalculate). A
  breaking value shows the rule's error alert as a toast and in the status bar,
  and the value is kept.
- **Read and write** `dataValidation` in the sheet XML (in the same place Excel
  puts it). Loaded rules keep their own XML until edited; rules Ledge cannot
  draw (unknown kinds, cross-sheet lists, Excel 365 `x14` checks) stay in the
  file as raw XML and are not marked on the grid. Cross-sheet lists and `x14`
  checks are not checked or listed in the dialog. Inserting or deleting rows or
  columns moves check ranges and formulas; each change is one undo step.
  Removing every check removes the `dataValidations` block from the saved file.
- **Budget:** the owner raised the JS cap from 60 KB to 64 KB on 2026-12-15 for
  this phase. **Sizes:** desktop build 63.50 KB gzip JS (plus 1.23 KB lazy
  chunk), 5.81 KB gzip CSS. Browser build 61.04 KB gzip JS, 5.78 KB gzip CSS,
  engine 4589 kB. Inside the 64 KB / 8 KB budget.
- **Not checked by hand:** the Tauri desktop window, a real Excel file opened,
  saved in Ledge and opened again in Excel (no repair prompt), and a cross-sheet
  list in a real file. Rust tests pass (135 app, 120 browser engine, 2 ignored
  each), and both builds pass. In headless Chromium on 2026-12-15: the dialog
  and list popup (47 checks; one test-only blur case where focus left the box)
  and the web app on the sample sheet (24 checks): menu opens the dialog, a list
  rule on C5:C7 is saved, the status line says `Saved 1 input check`, the hint
  and arrow show, the popup lists 1/2/3 and picking 1 sets the cell, Alt+Down
  opens the list, Escape closes it, a breaking value shows `Bad qty: Pick 1, 2 or
  3` and is kept, the red corner mark shows, the saved rule is listed again,
  and clearing removes the hint. Screenshots of the dialog, hint, arrow, list
  popup, red mark and toast were viewed. No console errors.

## Unreleased — the save warning tells the truth

- **The "Save and lose parts?" box no longer shows for parts Ledge keeps.**
  After Phase 12B every part the file-health scan counts is copied back on
  save, but the window still named input checks, pivot tables and Excel 365
  comments as lost and asked before an overwrite. It now asks only when the
  engine reports a loss (`file_health.lossy`, false today), and the open note
  lists those parts as kept.
- **Sizes:** desktop build 59.75 KB gzip JS (plus 1.23 KB lazy chunk), 5.70 KB
  gzip CSS. Browser build 57.49 KB gzip JS, 5.67 KB gzip CSS.
- **Not checked by hand:** the desktop window. `npm run build`,
  `npm run build:web` and the Rust tests pass (119 app, 104 browser engine);
  no new tests were added for this small fix.
- `docs/TO-ADD.md` had a repeated block from an earlier edit; the file is
  whole again. Its size numbers are updated.

## Unreleased — version history: pick from a list

- **File > Version history…** lists the saved copies, newest first. Each row
  shows the date and time and the file size; the newest row is marked
  **Newest**. Click a row, or press ArrowUp, ArrowDown, Home or End, to pick a
  copy, then click **Restore** or **Save a copy…**. Escape or a click outside
  closes the box. The old slider is gone.
- Keys pressed inside the box do not move the cell selection behind it.
- **Sizes:** desktop build 59.68 KB gzip JS (plus 1.23 KB lazy chunk), 5.70 KB
  gzip CSS. Browser build 57.42 KB gzip JS, 5.67 KB gzip CSS, engine 4515 kB.
- **Not checked by hand:** the desktop Tauri window. The dialog was checked in
  headless Chromium on 2026-12-15 (23 checks, no console errors): five copies
  listed newest first with date and size ("2 KB", "1.5 MB", "20 bytes"),
  keyboard picking, click picking, Restore and Save a copy pass the picked
  copy, Escape and a backdrop click close the box, a one-copy list works. A
  screenshot was viewed and the layout is correct. Rust tests (119 app, 104
  browser engine) and both builds pass.

## Unreleased — filter and sort, done right (Phase 18)

- **Data > Filter…** puts a small ▼ on each column header of the data block
  (the block grows from the selection until a blank row or column). Click the
  ▼ on a header to open the filter popup: tick the values to keep (with
  `(Blanks)` for empty cells), or switch to **Text contains**, **Number is
  greater than**, **Number is less than**, **Top N values** or **Show all
  rows**. Rows hide; they are not deleted. **Data > Clear Filter** brings every
  row back and keeps the arrows on the header.
- **Several columns filter together**: a row shows only when it passes every
  column rule. The filter state (range and rules) is saved in the file as
  `autoFilter`; filters Ledge cannot draw (for example date filters) stay as
  raw rules and hide nothing.
- **Data > Sort… (several keys)** sorts the selected block by up to five keys
  in order: A to Z, Z to A, **fill colour on top**, **text colour on top**, or
  a **custom list** typed as text ("Low, Medium, High"). The first row can be
  kept as a header. **Sort A to Z / Z to A** use the same Rust sort. Empty
  cells stay last in either direction; one undo step; moved formulas shift
  their row references.
- **Inserting or deleting rows or columns** moves the filter range and its
  column rules; a rule on a deleted column is dropped; deleting every data row
  removes the filter.
- **Build:** the minifier for both builds changed from esbuild to **terser**
  (a dev dependency only; no runtime code) so the screen code stays under the
  60 KB gzip cap.
- **Sizes:** desktop build 59.5 KB gzip JS (plus 1.2 KB lazy chunk), 5.71 KB
  gzip CSS. Browser build 57.2 KB gzip JS, 5.68 KB gzip CSS, 4.5 MB engine.
  Inside the 60 KB / 8 KB budget.
- **Not checked by hand:** the Tauri window, saving a filtered sheet to an
  `.xlsx` file and opening it again, sorting by a fill or text colour on real
  coloured cells, and the filter arrows on a frozen header row. Rust tests
  (119 app, 104 browser engine) and both builds pass. In the headless browser
  page an A1:B5 table was built: the ▼ opened the filter popup, values / text
  contains ("TA", any case) / greater than 25 / less than 25 / top 1 hid the
  right rows, a row-header click skipped the hidden rows, Clear Filter brought
  the rows back with data intact, the sort dialog sorted by two keys and by a
  custom list, Sort Z to A from the menu used the new sort, and the colour
  rules dialog was opened, edited, saved and cleared again (also re-checked
  after its markup rebuild). No console errors.

## Unreleased — colour rules (conditional formatting)

- **Format > Colour rules…** lists the sheet's rules and lets you add, edit,
  move a rule up or down, remove one, or remove all of them. Rule 1 wins over
  rule 2.
- **Cell rules:** cell value greater than, less than, between, or equal to;
  text contains; cell is blank; formula is true (written for the first cell of
  the range and shifted to each cell). Each rule can set a fill colour, a text
  colour, or both.
- **Top and bottom N values**, a **two-colour scale**, and **data bars**.
- **Your own fill stays on top** of the rule colour. The rule's text colour
  is used only when the cell has no text colour of its own.
- **Read and write `conditionalFormatting`.** Rules of an opened file show on
  the grid. A rule Ledge cannot draw (icon sets, three-colour scales, and so
  on) is kept as raw XML with its `<dxf>` style and written back unchanged.
  Rules go into the sheet XML and their `<dxf>` entries into `styles.xml`, at
  the schema place. Inserting or deleting rows or columns moves rule ranges;
  a range deleted whole is dropped. Each rule change is one undo step.
- **Sizes:** desktop build 57.8 KB gzip JS (plus 1.2 KB lazy chunk), 5.53 KB
  gzip CSS. Browser build 55.7 KB gzip JS, 5.50 KB gzip CSS. Inside the
  60 KB / 8 KB budget.
- **Not checked by hand:** the Tauri window, the desktop save/open path, the
  Remove all button and range moves on insert/delete rows in the browser page.
  Rust tests (106 app, 91 browser engine) and both builds pass. In the
  headless browser page a rule "A1:A5, cell value greater than 5" was added
  through Format > Colour rules: the canvas painted the matching cells pink,
  the rule was listed after reopening the dialog, Undo cleared the colour and
  Redo brought it back, with no console errors.

## Unreleased — sorted rows keep their formulas right

- **Sort and Remove Duplicates move formulas with their rows.** When a
  formula cell moves to another row, its relative row references move by the
  same distance, as Excel does: `=B2*2` in row 2 becomes `=B4*2` in row 4.
  `$` locks stay, sheet names stay as written (on any sheet), and whole-row
  references such as `2:5` move too. A reference that would go above row 1
  becomes `#REF!`.
- **Remove Duplicates clears the rows left at the bottom,** value and format
  together. Sort and Remove Duplicates are each one undo step.
- **Sizes:** desktop build 54.5 KB gzip JS (plus 1.2 KB lazy chunk), 5.25 KB
  gzip CSS. Browser build 52.4 KB gzip JS, 5.22 KB gzip CSS. Inside the
  60 KB / 8 KB budget.
- **Not checked by hand:** the Tauri window, and Remove Duplicates in the
  browser page. Rust tests (95 app, 80 browser engine) and both builds pass.
  In the headless browser page a 2-row table was sorted A to Z from the Data
  menu: the rows swapped, `=B2*2` and `=B3*2` moved with their rows, and one
  Undo put both rows back. No console errors.

## Unreleased — formulas that read other sheets

- **Formulas can read other sheets.** `=Sheet2!A1`, `='My Sheet'!B2`,
  `=Sheet2!A1:B4`, `=$Sheet2!$A$1`, whole columns (`=SUM(Sheet2!A:A)`) and
  3D ranges (`=SUM(Sheet1:Sheet3!A1)`). Sheet names are matched without
  case, the way Excel matches them.
- **Quoted sheet names work.** A space, a doubled apostrophe or a `!` inside
  the name: `'My Sheet'!B2`, `'It''s'!A1`, `'A!B'!C3`. Names Excel needs to
  quote are written with quotes when a sheet is renamed.
- **Rename a sheet and the formulas follow.** Every formula on every sheet
  that pointed at the old name now uses the new one. The browser build
  reloads the open sheet so the formula bar shows the new text at once.
- **A missing sheet gives `#REF!`.** `IFERROR` and `IFNA` can catch it, as in
  Excel. `#REF!`, `#VALUE!`, `#DIV/0!`, `#NAME?`, `#NUM!`, `#N/A`, `#NULL!` and
  `#CIRC!` are all read from formulas and files and kept as error values.
  `#NULL!` has no producer in a formula yet: Excel makes it with the
  intersection operator (a space between two ranges), which Ledge does not
  have.
- **One calculation order for the whole workbook.** An edit on one sheet
  recalculates formulas on every sheet in dependency order, so a value on
  another sheet is never stale. Circular references across sheets show
  `#CIRC!`; cells outside the circle still get fresh values.
- **Copy, fill, insert and delete rows keep sheet references right.** Fill
  moves `=Sheet2!A1` to `=Sheet2!A2` and keeps the sheet name. Inserting or
  deleting rows on one sheet moves references to that same sheet and leaves
  references to other sheets alone.
- **Sizes:** desktop build 54.5 KB gzip JS (plus 1.2 KB lazy chunk), 5.25 KB
  gzip CSS. Browser build 52.4 KB gzip JS, 5.22 KB gzip CSS. Inside the
  60 KB / 8 KB budget.
- **Not checked by hand:** the Tauri window, and the value drawn on the grid.
  Rust tests (89 app, 74 browser engine) and both builds pass. In the browser
  build a sheet was added and `=Sheet1!E2*2` was put into a cell; the formula
  bar shows it and it stays after a tab switch. The number drawn in the cell
  was not looked at, and the desktop window was not run.

## Unreleased — AGPL-3.0

- **The licence is the GNU Affero General Public License, version 3.** It is a
  copyleft licence: a changed copy, or a changed copy run as a service for other
  people, must offer its source under the same terms. `LICENSE` holds the
  official text, unmodified. `package.json` and both `Cargo.toml` files say
  `AGPL-3.0-or-later`.
- The download page, the release notes and this file say AGPL, not MIT. Nobody
  has taken a copy yet, so nothing has to be undone.

## Unreleased — a build script for Linux and macOS

- **`scripts/build.sh` builds the app on Linux and macOS.** It checks the tools
  and the system libraries first, names the one that is missing, and prints the
  command that installs it. On Linux it builds an **AppImage** and a `.deb`; on
  macOS a `.app` and a `.dmg`. `--test` runs the Rust tests first, `--web` also
  makes the browser zip, `--check` only reports what is on the computer. Windows
  keeps `npm run tauri build`.

## Unreleased — a calmer theme change

- **The theme change no longer hides the app.** The old one grew a filled circle
  of the new colour out of the button and covered the window for 400 ms, under a
  moving ring. Nothing is drawn over the sheet now: the chrome colours fade from
  the old ones to the new ones in 0.3 s.
- The sheet itself does not change. Light and dark both paint the cells the same
  pale grey (`#e0e0e0`), so the grid, the numbers and the fills stay exactly as
  they were. Only the bars, the tabs, the menus and the status line change
  colour, and they fade instead of jumping.
- The fade is one class on `<html>` for 0.34 s, then removed, so buttons keep
  their quick hover effect the rest of the time. Nothing is left running when
  the app is idle.
- People who ask their system for less motion still get the instant switch. The
  stylesheet turns the transition off; the code path is the same.

## Unreleased — the beta release

- **The app is called Ledge.** The old name, "Ledger", belongs to a hardware
  wallet company and to two accounting tools, so search finds the wrong thing.
  The logo, colours and files are unchanged. Windows settings still live under
  `com.nexus.ledge`.
- **Every download says it is made with AI help.** The landing page, the zip's
  `README.txt` and `README.md` say that most of the code and text came from an
  AI coding tool, that a person set the goals and tested the result, and that
  AI makes mistakes. The AGPL keeps the same rules for anyone who changes the
  code: a changed copy, or a changed copy run as a service, must share its
  source.
- **Every download says beta.** The welcome line, the landing page, the zip's
  `README.txt` and this file say it can lose or break a file.
- **The web zip opens on Windows, macOS and Linux.** `Start Ledge.cmd` is still
  the Windows way in. `start-ledge.sh` is the new one for macOS and Linux: it
  uses python3, node or php, and it runs each one once before it trusts it,
  because some systems ship a stub that only prints "install me". It opens the
  browser after the server answers, not before. A phone or tablet uses the
  hosted copy instead, because those devices cannot run the script.
- **There is a hosted copy.** https://ledge-web-lg3wt5.freebuff.site runs the
  same build, free, on Cloudflare. `host/worker.js` only hands out the files.
  The host adds its own page-view counter, so the app on that address is not
  free of network requests; a copy on your own computer is.

## Unreleased — Phase 12, "nothing lost when you switch"

- **A save keeps every part of the file you opened.** Colour rules, input
  checks, hyperlinks, sheet protection, a saved filter, ignored errors, a tab
  colour, `extLst` blocks, pivot tables with their caches, and Excel 365
  threaded comments now come back in the saved file. Charts, comments, tables,
  drawings and a macro were already kept. The parts inside the sheet XML go
  back at the place the Excel format puts them, because the wrong place makes
  Excel show a repair box.
- **The first road a save tries is a patch, not a rebuild.** When only cell
  values or formulas changed, Ledge keeps the opened sheet byte for byte and
  writes only the new values into it. The file's own styles, shared strings and
  rules are then untouched. A new text cell is written as `inlineStr`, so the
  shared string table never moves. The patch steps aside for a shared or array
  formula, a changed column width or row height, a merge, a freeze, a page
  break, a sheet rename, an inserted or deleted row or column, and a changed
  cell format; the normal save then copies the rules back instead.
- The file-health note no longer asks about a lossy save: a save drops nothing
  that the scan finds. The status line still names what the file holds.
- **The web version comes as one download.** `npm run pack:web` builds it and
  writes `release/Ledge-Web-0.3.0.zip`. The site files sit at the top of the
  zip, so any static host takes it. A new file, `Start Ledge.cmd`, serves the
  folder from `127.0.0.1` and opens the browser, because browsers block the
  engine on `file://`. A `favicon.ico` gives the browser tab the Ledge icon.
  The release workflow attaches the zip to the draft release.
- **The launcher serves a folder, and keeps serving.** A copy of the site in a
  subfolder answered 404 before, because only `/` found `index.html`. Now
  `/ledger/` shows `/ledger/index.html`, and `/ledger` redirects to the slash
  form. One redirect used to stop the server for good, because `return` ends a
  PowerShell script; it is `continue` now. The folder check also compares the
  full path, so a sibling folder with the same start cannot be served.
- **A rebuilt site cannot keep an old engine.** The service worker caches the
  engine by its URL. That URL carried only the version, so two builds of 0.3.0
  shared it. The URL now also carries a short hash of the engine file
  (`core.wasm?v=0.3.0-7336190b`).
- An error in a background call now says what failed. Before, the window showed
  only "Unhandled rejection", which names no cause. The reason is in the toast
  and stays in the status bar. A sheet click, the `+` button, File > New, Open
  and Save also catch their own errors now, so a failed call reports itself
  instead of escaping as an unhandled rejection.

- Dark mode keeps a pale sheet instead of a dark grid. The cells, grid lines
  and text stay light grey with dark ink, like Excel; only the window frame is
  dark. The light theme also moved from warm cream to a light neutral grey, to
  rest the eyes on a bright screen. The inline cell editor uses the same paper
  colours. A theme file can set `sheetBg` and the `sheet-bg` / `sheet-text`
  chrome colours.
- Unsaved work is now asked about with three answers: **Save**, **Do not save**,
  **Cancel**. This covers closing the window, **File > New** over an old
  workbook, and opening or dropping another file over an open one. Before, the
  question could only throw the work away. If the save is cancelled or fails,
  the close or the new workbook waits.
- The browser build asks too: a tab with unsaved work now asks the browser to
  confirm the close. The page cannot close its own tab, so the title-bar X says
  to use the tab's X instead.
- **File > Open…** takes any file Ledge can read, not only `.xlsx`:
  `.xlsx`, `.xlsm`, `.xls`, `.xlsb`, `.ods` and `.csv`. The menu label no longer
  names one format.
- Fixed: `.xls`, `.xlsb` and `.ods` files did not open. The fallback reader was
  fixed to the `.xlsx` format, so it refused every other kind of file. It now
  picks the reader from the file. A new test writes a real `.ods` and opens it.
- A file of another format is read for its values and formulas. The status line
  says "values only. Save asks for a new .xlsx name", and nothing of the old
  file is copied into the new one, so the saved file cannot be broken.
- The file types moved under one **File > Save** row, which opens its own short
  list: Save .xlsx, Save as .xlsx…, and then the other types, Export as HTML…
  and Export as CSV… . Nothing was removed; the File menu is just shorter.
- The menus (File, Edit, Format, Insert, Sheet, Data, View) have their own bar
  under the Ledge mark, instead of sharing the title row. They get the full
  width, and the dropdowns open just under that bar.
- First run shows a small sample sheet instead of an empty grid: a few items,
  live formulas and a sum, with one line in the status bar: "This is a sample.
  File > Open, or drop an .xlsx here." The sample is not marked as unsaved, so
  closing it asks nothing. It shows once, and the browser build shows it too.
- Speed, measured in a release build on the development machine: 100,000 cells
  (10k rows) read in 355 ms and 500,000 cells (50k rows, 2.6 MB) read in 2.12 s.
  The window itself is not timed yet.

- A save now keeps the parts Ledge does not edit: charts, the drawings that
  hold them, their pictures, cell comments with their VML shapes, Excel tables,
  and a VBA project for `.xlsm` files. The original archive is kept in memory
  when a file opens, and the parts are merged back after the new file is
  written, with the content types and relationships repaired.
- The file-health note now says what is **kept** ("keeps 2 charts on save") and
  warns only about what a save still drops: conditional formats, data validation
  and pivot tables.
- The browser build (PWA) does the same merge: `keep_parts.rs` and
  `file_health.rs` now compile into `core.wasm`, so a save from the browser
  keeps charts, comments and tables, and the status line reports the real parts
  instead of zero.
- Fixed: a new workbook could pick up the charts of the last file opened.
  `new_workbook` now forgets the old archive.
- Fixed: a renamed sheet lost its parts. The match now falls back to the sheet's
  place when its old name is gone, and the save says so.
- Fixed: an inserted `r:id` could have no `r` prefix, and a new content type was
  written after the overrides. Both are schema errors that make Excel ask to
  repair the file.
- Fixed: the attribute reader could read `sheetId` when asked for `Id`.
- Fixed: the status line claimed the macro was kept on save. A macro needs a
  `.xlsm` name, which the app does not save yet, so the save question names it
  as lost.
- A save now reports what it kept (`SaveReport`) and names a merge that failed.
- A plain workbook saves byte for byte, with no second zip: faster, and the
  bytes cannot drift. Pictures and the macro are stored, not deflated again.
- Excel 365 comments live in their own parts and are still dropped; the file
  health now names them instead of counting them as kept.
- Fixed: renaming the first sheet never reached the saved file. The writer set
  the name of every later sheet but not sheet 1.
- Tests: six new Rust tests cover a chart with its drawing, comments with a
  table, a macro in an `.xlsm` and in an `.xlsx`, a plain file, a renamed sheet,
  and the real open, edit, save, reopen order.

## 0.3.0 — 2026-12-12

The first version meant for other people.

### The sheet

- Opens and saves real `.xlsx` files: values, formulas, formats, number formats,
  column widths, row heights, merged cells, frozen panes and page breaks.
- 69 functions, typed dates, whole-column ranges, cross-sheet work by copy and
  paste, autofill with series, sort, remove duplicates, text to columns.
- Formatting: bold, italic, underline, colour, fill, alignment, wrap, text
  rotation, number formats, borders.
- Insert and delete rows and columns, merge and unmerge, hide and show.
- Undo and redo for every edit, including structural ones.

### Files and safety

- Native open and save through the app's own themed file browser.
- A backup copy of the old file before every open and every overwrite.
- A file health note on open: charts, comments, macros and similar parts that a
  save cannot write back are named before you overwrite anything.
- Autosave every 3 seconds, with a recovery offer at start.
- Local version history: 20 copies per workbook, a slider to go back.
- Workbook diff: two files, changed cells only.
- Per-cell history: right-click a cell, see every change this session.

### Printing

- File > Print (Ctrl+P) prints the selection or the used range, A4 or Letter,
  portrait or landscape, optional repeated first row, manual row page breaks.
- HTML snapshot export for a report that opens anywhere.

### Extras no cloud sheet gives you offline

- Notes panel, kept with the workbook.
- Self-check: mark cells as expected, see pass or fail later.
- Local data tables: link a CSV or JSON file, refresh with one click.
- Command palette (Ctrl+K).
- Media cells: a picture drawn in the cell; a video plays from the cell.
- Widget cells: an HTML file runs in a sandbox with no network.
- JavaScript cells: a snippet runs in a worker, and the result goes in the cell.
- Themes as JSON files, with pictures if you want them.

### The web version (PWA)

- `npm run build:web` builds an installable, offline-first web app.
- The same Rust engine, compiled to WebAssembly.
- Opens and saves `.xlsx` in the browser, keeps an autosave copy in the browser.

### Fixed

- Saving added a second `=` to every formula, so a saved file opened with
  broken formulas. The round-trip test now checks the formula text.
- The window held itself open before asking about unsaved work, so close hung.
- The first paint could show the app without its styles.

### Known limits

- A save drops charts, comments, tables, macros and conditional formats from a
  file the app did not create. It warns first and keeps a backup.
- Filtering compares one exact value; the filter state is not saved.
- Sort moves formulas as text, so a formula that points into the sorted block
  keeps its old address.
- The web build has no version history, diff or media from disk. See
  `docs/WEB.md`.
