# FEEDBACK — Feature Evaluation

Score every candidate feature 1–3 on each axis, then multiply to prioritize.

| # | Feature | Frequency (1-3) | Feasibility (1-3) | Impact (1-3) | Score (F×Fe×I) | Decision |
|---|---------|------------------|--------------------|--------------|---------------|----------|
| 1 | Find & Replace (Ctrl+F) | 3 | 3 | 3 | 27 | Done |
| 2 | Dropdown filter rows | 3 | 4 | 3 | 36 | Partly done: exact-value filter |
| 3 | Sort selected range | 2 | 4 | 3 | 24 | Later |
| 4 | Conditional formatting | 2 | 2 | 2 | 8 | Later |
| 5 | Add 10 more formulas | 3 | 4 | 3 | 36 | Build |
| 6 | Drag autofill | 4 | 3 | 4 | 48 | Done |
| 7 | `TEXT()` / date display | 3 | 3 | 3 | 27 | Done |
| 8 | Pivot tables | 1 | 1 | 2 | 2 | Later (review L2) |
| 9 | Format the whole selection | 3 | 3 | 3 | 27 | Done |
| 10 | Paste styles from Excel/Sheets | 3 | 3 | 3 | 27 | Done |
| 11 | Embedded video / webm cells | 2 | 2 | 3 | 12 | Park (Phase 5) |
| 12 | HTML widget cells (DOOM) | 1 | 1 | 3 | 3 | Park (Phase 5) |
| 13 | Keep unknown parts on save | 3 | 2 | 3 | 18 | Phase 12 (trust) |
| 14 | Cross-sheet references | 3 | 3 | 3 | 27 | Phase 13 |
| 15 | Charts: bar, line, pie | 3 | 2 | 3 | 18 | Phase 15 |
| 16 | Conditional formatting + dropdown lists | 3 | 2 | 3 | 18 | Phases 16–17 |
| 17 | Filter dropdown with rules | 3 | 3 | 2 | 18 | Phase 18 |

## Instructions

- Keep this table as the living backlog.
- Fill in your own entries as you go.
- Anything scoring ≥ ~20 moves into ROADMAP.md as a checkbox.
- Anything < 10 → drop or park.

## What changed since last release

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