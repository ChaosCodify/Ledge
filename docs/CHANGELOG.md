# Changelog

All dates are local. Version numbers follow `major.minor.patch`; the app is at
0.3.0 because it is complete enough to use every day, not because every Excel
feature is in.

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
