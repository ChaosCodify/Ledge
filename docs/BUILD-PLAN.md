# BUILD PLAN — Ledge

A local-first `.xlsx` spreadsheet. Goal: do the Excel work you did in 2000,
but modern, fast, and without a subscription.

Network policy (set by the owner, 2026-12-11): online is allowed, but never
needed and never forced. See "Local-first, online optional" below.

This file is the working plan. It has three parts:

1. What is already done.
2. The fixes and features left, in **11 phases**.
3. Extra features that **neither Excel nor Ledge has**. You sign these off first.

**How to sign off:** put an `x` in the `[ ]` box of a feature you want.
I build only signed features, in phase order.

---

## Status: done (Phase 0)

Foundation, from the first build:

- Tauri 2 desktop shell, Rust backend, canvas grid.
- Open / save real `.xlsx` files (umya-spreadsheet, calamine fallback).
- Formula engine: tokenizer, parser, dependency graph, 39 registered names.
- Undo / redo, multiple sheets, freeze panes, row/column resize.
- Logger, debug shell, settings dialog, themes.
- Themed popups: Open and Save use an in-app file browser (`src/core/FileDialog.ts`
  plus the `list_folder` command), and ask/tell boxes use the theme. The Windows
  title bar follows the theme through `setTheme`.

Done in the last review pass:

- Excel number/date format engine (read and write `numFmt`).
- Format, clear and delete the whole selection.
- Copy/paste with styles both ways (text + HTML clipboard).
- Find & Replace panel (Ctrl+F).
- Drag autofill with series and formula shifting.
- Header click selects a column or row. Ctrl+A selects the used range.
- Font size, font color, alignment, wrap and number format survive open/save.
- Clear contents keeps the cell format, like Excel.

**11 phases left.** Phases 7, 8 and 9 are new: they come from the 2026-12-11
review and hold the trust, print and local-history work.

---

## Phase 1 — Fix what is broken (editor core) — DONE

Small, high value. No new features. Size: M. All 20 items are in.

- [x] `File > New` starts a clean workbook (`new_workbook` command).
- [x] Switching sheet tabs reloads the sheet, so scroll limits are right.
- [x] Shift+Arrow and Shift+click extend the selection.
- [x] `Enter` moves down, `Shift+Enter` moves up, `Tab` moves right.
- [x] Ctrl+X cut works. Edit menu has Cut / Copy / Paste.
- [x] `"5" + 1` gives 6. Text that looks like a number counts as a number.
- [x] `<` and `>` compare text (no case), the way Excel does.
- [x] Errors show Excel codes: `#NAME?`, `#VALUE!`, `#DIV/0!`, `#CIRC!`.
- [x] Column widths and row heights are per sheet and saved in the file.
- [x] Freeze panes are saved and read back.
- [x] Sheet rename (double-click tab), delete (right-click), drag to reorder.
- [x] Formula bar: `Esc` cancels, blur commits to the cell it started on.
- [x] The undo-less `set_cell_format` command is removed. All edits undo.
- [x] Text spills into empty neighbour cells.
- [x] Page Up / Page Down keys, plus real scrollbars with drag.
- [x] Debug log dump is a setting, off by default.
- [x] Status bar shows Sum / Avg / Count for the selection.
- [x] Dashed preview while dragging the fill handle.
- [x] Window title shows `*file.xlsx — Ledge` and a close guard for unsaved work.

Still open on purpose: sheet reorder has no undo. Native file dialogs and
CSV/print stay in Phase 2.

## Phase 2 — Files and app shell — DONE

Native desktop behaviour. Size: M.

- [x] Native open/save dialogs (`tauri-plugin-dialog`). `prompt()` is gone.
- [x] Unsaved-change guard on close and on open.
- [x] Recent files on the File menu (last 8), click to open.
- [x] Autosave (3 s after the last edit) plus a recovery prompt at startup.
- [x] Title bar: file name, sheet name, `*` for unsaved.
- [x] CSV import (open a `.csv`) and CSV export. Comma only, UTF-8 with BOM.
- [x] Drag a file onto the window to open it.
- [x] Remember the last folder.
- [x] Backup copy of every file before it is opened or overwritten. Keeps 5.
- [x] HTML snapshot export (feature H, pulled forward). Print or PDF comes
      from the browser: open the HTML, then print. No extra code, no print bug.

Still open: window size and open-tab restore. Delimiter picker for CSV. Direct
PDF. Keeping unknown `.xlsx` parts (charts, comments) on save: we back the file
up instead, which stops data loss but does not keep the parts.

## Phase 3 — Grid behaviour parity — DONE (core)

Make the grid feel like the real thing. Size: L.

- [x] Insert and delete rows/columns. Formulas move with the data.
      A reference that loses its cell shows `#REF!`.
- [x] Merged cells: read from `.xlsx`, drawn as one block, saved back.
- [x] Per-sheet column widths and row heights, saved to the file (done in Phase 1).
- [x] Paste Special: values only, formats only, transposed.
- [x] Cut/copy outline (dashed, no animation, so idle CPU stays at zero).
- [x] Selection by dragging across a header.
- [x] Freeze Top Row in the View menu.
- [x] Ctrl+D fill down, Ctrl+R fill right. Formulas shift like Excel.
- [x] Alt+Enter puts a line break in a cell and the cell wraps.
- [x] Undo for every structural edit (whole-sheet snapshot).
- [x] Row and column hide: Sheet > Hide Rows, Hide Columns, and Show All Hidden
      Rows and Columns. Hidden rows and columns get size zero, so the grid, the
      headers, the scroll size and hit testing all skip them. View only: the
      hidden state is not written to the file.

Still open in this phase:

- [x] Unhide one row or column (2026-12-15): Sheet > Unhide Rows and Unhide
      Columns show the rows or columns hidden by hand inside the selection
      (select across them first). Rows hidden by a filter stay hidden until
      Clear Filter. Show All Hidden Rows and Columns still shows everything.
- [ ] Ctrl+click multi-range selection.
- [x] Fill lists: Mon..Sun, Monday..Sunday, Jan..Dec, January..December. Case
      follows the cell you dragged from.
- [ ] Fill options: custom lists, Ctrl-drag series.
- [x] F4 toggles `$` locks in the reference at the cursor while editing a cell
      or the formula bar (2026-12-15): A1 → $A$1 → A$1 → $A1 → A1; in a range
      such as A1:B2 it flips the end at the cursor.
- [x] Shift+click a row or column header extends the selection from the
      first row or column (fixed 2026-12-16).
- [x] Hand-hidden rows and columns move with the data on Insert/Delete Row
      and Column (fixed 2026-12-16); the hidden row no longer stays on the
      old row number.
- [x] Right-click a row or column header opens Insert / Delete / Hide /
      Unhide rows or columns (2026-12-16), with the labels and actions of the
      Sheet menu; a right-click inside a multi-row or column selection keeps
      the selection.
- [ ] F4 repeats the last action.
- [ ] Hyperlinks: type one, click to open, keep it on save (review L4).
- [ ] Borders and fill made easy, plus a short list of cell styles (review L5).
- [ ] Row and column grouping with plus / minus (review L6).

Known limit: undo of a structural edit keeps a full copy of the sheet. Fine for
normal sheets; a very large sheet costs memory for each step.

## Phase 4 — Data tools — PART DONE

The features people use daily. Size: L.

- [x] Sort: one key column (the active cell's column), A to Z and Z to A, with
      header detection. Numbers before text, empty cells last, one undo step.
- [x] Remove duplicate rows, compared on the whole selected row, one undo step.
- [x] Filter rows by the active cell's value in the active column: the other
      rows hide, the header row stays. Data > Clear Filter brings them back.
- [x] Multi-level sort (Phase 18, 2026-12-15): Data > Sort… with up to five
      keys in order, each A to Z, Z to A, fill colour on top, text colour on
      top or a custom list; the header row can be kept; one undo step. Sort A
      to Z / Z to A use the same Rust sort.
- [x] Filter with a dropdown per column (Phase 18, 2026-12-15): ▼ on each
      header; tick values (with Blanks), text contains, number greater or less
      than, top N. Rows hide, they are not deleted; Clear Filter brings them
      back. State is saved in the file as `autoFilter`; rules Ledge cannot
      draw are kept as raw XML.
- [x] Conditional formatting (colour rules, Phase 16): cell rules (greater,
      less, between, equal, text contains, blank, formula), top and bottom N,
      two-colour scale and data bars. Format > Colour rules lists, adds, edits,
      moves, removes and clears them. Read and write `conditionalFormatting`;
      rules Ledge cannot draw are kept as raw XML with their style.
- [x] Data validation (Phase 17, 2026-12-15): list from a range or typed
      values, whole number, decimal, date, time, text length, custom formula,
      any value; 8 conditions; input hint; error alert (stop, warning,
      information; never blocks); ▼ list popup; red corner mark on broken
      cells. Read and write `dataValidation`; rules Ledge cannot draw are kept
      as raw XML.
- [ ] Named ranges.
- [ ] Charts: bar, line, pie on canvas. (Excel has these; this is a gap.)
- [x] Cell comments / notes (2026-12-15): Insert > Comment on this cell…
      adds, edits or removes a note; amber corner dot; read and write classic
      `commentsN.xml` with VML note shapes; comments follow row/column moves;
      threaded comments stay raw (not shown or edited).
- [ ] Excel tables: banded rows, auto-growing range, `Table1[Price]` (review L1).
- [ ] Basic pivot table: rows, columns, sum / count / average (review L2).
- [ ] Filter views: saved filter and sort states per sheet (review L13).
- [ ] Subtotals and Go To Special (review L9).
- [ ] Flash Fill, simple version: split, join, case, number format (review L10).
- [ ] Checkbox cells and dropdown chips (review L11).
- [ ] Clean Data tool with a preview before apply: trim, numbers stored as text,
      dates, near duplicates (review L15).

Sort and Remove Duplicates: a formula that moves to another row shifts its
relative row references by the same distance (fixed 2026-12-15, Phase 18
item). `$` locks stay, sheet names stay as written, and whole-row references
such as `2:5` move too. A reference that would go above row 1 becomes
`#REF!`. Links in formulas outside the selected block are not changed.

## Phase 5 — Formulas — PART DONE

Close the calculation gap. Size: L.

- [x] Date typing: `2026-12-11` or `2026/12/11` becomes a real date with a date
      format. Only full, real dates convert; `2026-12` and `2026-02-30` stay text.
- [x] 29 new functions: `IFERROR`, `IFNA`, `NA`, `IFS`, `CHOOSE`, `TEXT`, `VALUE`,
      `SUMIFS`, `COUNTIFS`, `AVERAGEIF`, `FIND`, `SEARCH`, `REPLACE`, `TEXTJOIN`,
      `EXACT`, `HOUR`, `MINUTE`, `SECOND`, `WEEKDAY`, `EDATE`, `EOMONTH`,
      `NETWORKDAYS`, `ROW`, `COLUMN`, `ROWS`, `COLUMNS`, `RAND`, `RANDBETWEEN`,
      `LOOKUP`, `XLOOKUP`.
- [x] `ROW()` and `COLUMN()` answer from the formula cell; `ROW(A5)` reads one cell.
- [x] `TEXT()` formats numbers and dates: `0`, `0.00`, `#,##0`, `0%`,
      `$#,##0.00`, `yyyy-mm-dd`, `dd/mm/yyyy hh:mm`, `ddd d mmm yyyy`.
- [x] `VLOOKUP` and `HLOOKUP` now follow the Excel default: no 4th argument means
      the approximate match. `FALSE` gives the exact match.
- [x] Whole column and row ranges: `A:C`, `$B:$B`, `2:5`. They read the used
      part of the sheet, not a million rows.
- [x] Cross-sheet references: `Sheet2!A1`, `'My Sheet'!B2`, `Sheet1:Sheet3!A1`,
      missing sheet gives `#REF!`, rename rewrites the formulas (Phase 13).
- [ ] Array results spill into neighbour cells (`SORT`, `UNIQUE`, `FILTER`).
- [ ] Function set to about 150 names. First: `SUMPRODUCT`, `LET`, `FILTER`,
      `SORT`, `UNIQUE`, `SEQUENCE` (review L3).
- [ ] `QUERY()` over a range, Sheets style, local only (review L12).
- [ ] Goal Seek: one target cell, one input cell, a small solver (review L8).
- [ ] Formula tracer: pick a cell, see its inputs and its dependents on the grid.
- [ ] Function help popup while typing a formula.

## Phase 6 — Performance — DONE (main parts)

The "fast at 10k rows" promise. Size: M.

- [x] Delta API. Edits send a `SheetUpdate`: sheet info plus only the cells
      that changed (edited + recomputed). Open, tab switch and structural edits
      send `reset: true` with the full sheet.
- [x] Frontend applies the patch in place and skips the pixel-cache rebuild
      when the layout did not change.
- [x] Text measurement is cached. Wrapped text is measured once per
      text + width + font, not on every frame.
- [x] Visible range and hit testing use cached running totals and binary
      search, not a loop from row 1. Checked against the old loop formulas.
- [x] Big-sheet test in Rust: 10k cells + 200 formulas, one edit returns a tiny
      patch and finishes well under 100 ms.

Still open:

- [ ] Recompute only the dirty part of the dependency graph. Today every
      formula is recomputed on each edit. The result is still correct and the
      patch stays small, but a sheet with many thousands of formulas will
      spend time here.
- [ ] 50k row benchmark file. Needs a generated file and a real window, so it
      is not measured yet.

Measured in the delta API test: one edit in a 10,200 cell sheet with 200
formulas returns 2 cells (the edit and its dependent) and takes 5.7 ms.
That is a debug build; a release build is faster. The 50k row file is not
measured yet.

## Phase 7 — Trust and file safety — PART DONE

From the review: the first thing to fix, because a save that loses work breaks
trust faster than any missing feature. Size: L.

Done (2026-12-11):

- [x] Detect what a file holds that we cannot write back: charts, drawings,
      comments, macros, pivot caches, tables, conditional formats, data
      validation. Rust module `io/file_health.rs`, command `file_health`, read
      with the `zip` crate. Tested, including a test that our own saved files
      read clean.
- [x] File health note on open: the status bar says what the file has, and a
      toast names the parts. Nothing is hidden from the user.
- [x] Ask before a lossy save: **Save a copy…** (first choice), **Overwrite** or
      **Cancel**. The question names the parts, e.g. "2 charts and a macro".
- [x] Never overwrite a `.xlsm` or `.xls` in place: Save asks for an `.xlsx`
      name instead, so the macro file keeps its macros.
- [x] The old file is still copied into the backups folder before any save
      (Phase 2), and the log records what was lost after an overwrite.

Done 2026-12-14:

- [x] Keep unknown `.xlsx` parts on save. Two roads, both in Rust:
      `src-tauri/src/io/keep_parts.rs` copies the parts (charts, comments,
      tables, pivot tables and their caches, threaded comments, a macro) and
      `src-tauri/src/io/keep_blocks.rs` copies the blocks inside the sheet XML
      (colour rules, input checks, hyperlinks, sheet protection, a saved
      filter, ignored errors, a tab colour, `extLst`) at the schema place the
      spec puts them. `src-tauri/src/io/sheet_patch.rs` is the other road: when
      only cell values or formulas changed, the opened sheet is patched in
      place and every byte we do not touch stays, so its styles, its rules and
      its shared strings are untouched. It refuses a shared formula, a file
      cell that the model lost, a moved row or column, and a changed cell
      format, and the rebuild takes those.
- [x] `.xlsm` safe save: the macro bytes ride along in a saved `.xlsm`.

Still open:

- [ ] The real-file test set: 12 files made in Excel, opened and saved in
      Ledge, then opened in Excel with no repair box. The list is in
      `docs/PHASE-12B-INPLACE.md` section 4. Until that runs, "Excel opens it
      clean" is unproven.
- [ ] Share-safe export: strip author metadata, hidden sheets, comments and
      version info, and say what was removed.
- [ ] Round-trip test file set, run before every release.

Known limit: today the protection is detection plus a copy of the original, not
preservation inside the saved file. The user always keeps the old file; the new
file does not carry the parts yet.

## Phase 8 — Look and printing — NEW

View comfort and paper output. Size: M.

- [x] Zoom 50–200% with Ctrl+wheel (moved from Phase 3). Done 2026-12-11:
      Ctrl+wheel zooms at the pointer, Ctrl++ / Ctrl+- / Ctrl+0, View menu and
      status-bar buttons. `viewport.zoom` scales row heights, column widths and
      text; headers stay put. Zoom is per session, not saved with the file yet.
- [x] Minimize / maximize / close at the right edge of the title bar
      (Windows order, flush with the edge).
- [x] Cell text rotation: Format menu has Turn up 45°, Turn down 45°, Vertical
      (90°) and Flat. The angle is saved in the file (`alignment textRotation`)
      and comes back when the file opens. Done 2026-12-11.
- [ ] Shrink-to-fit: the drawing library (umya-spreadsheet 2.3.3) has no
      `shrinkToFit` field, so the setting would be lost on save. Needs a manual
      edit of `styles.xml` after the save, or a different writer.
- [ ] Sparklines in a cell (review L7).
- [ ] Print setup: page size, fit to width, margins, page breaks (review L14).
      Done 2026-12-11: margins 10 mm, A4 or Letter, portrait or landscape (both
      in Settings), and the table always fits the page width.
      Also done: Settings > "Repeat the first row on each printed page" puts row 1
      in the table head, so the browser repeats it on page 2 and later.
      Manual row page breaks: done. Sheet > "Page break above this row" (run it
      again to remove one) and "Clear page breaks". They save in the file as
      Excel's own `rowBreaks`, so Excel prints the same pages. Print honours
      them.
      Still open: print area. umya-spreadsheet keeps defined names to itself
      (`DefinedName::set_name` is crate-private), so we cannot write
      `_xlnm.Print_Area` yet. Needs the same XML post-edit as shrink-to-fit.
- [x] Direct print and PDF: File > Print (Ctrl+P) prints the selection, or the
      whole used range when one cell is selected. The system print dialog also
      offers "Save as PDF". The app hides itself and prints a clean table.
      (`src/grid/Print.ts`, styles under `@media print`)
- [x] Window size restore: the size and the maximized state are kept in
      `localStorage` (`ledger.window`) and put back on start. Size only, not
      position, so a window cannot land on a screen that is gone. Done 2026-12-11.
- [x] Reopen the last file on start: the path is kept in settings, and the
      setting "Open the last file on start" turns it off. A missing file gives a
      status line and a blank sheet, never a blocking dialog. Done 2026-12-11.
- [ ] Reopen the sheets in tabs (several files at once).

## Phase 9 — Local history and helpers — NEW

Things Excel and Sheets only do with a cloud account. We do them offline.
Size: M.

- [x] Command palette: Ctrl+K, type a command (extras C). Done 2026-12-11:
      the list is built from the menus, so it never drifts; Enter runs, arrows
      move, Esc closes. (`src/core/CommandPalette.ts`)
- [x] Local version history: a snapshot per save, pick from a list (extras D).
      Done 2026-12-11. `src-tauri/src/io/versions.rs` keeps 20 copies per
      workbook under app data `versions/<name>-<path hash>/`, newest first. The
      file dialog lists the copies (date, time, size; newest first; click or
      ArrowUp/ArrowDown/Home/End), Restore and Save a copy. (2026-12-15: the
      slider became a list.)
      Restore copies the current file to backups first, then reopens it.
      Tests: 4 in `versions.rs` (snapshot, restore, prune, same name apart).
- [x] Per-cell history: right-click a cell, see every change (extras K).
      Done 2026-12-11 as the first half. Right-click opens Cut, Copy, Paste,
      Clear contents, Cell history… The box lists time and old → new, newest
      first. `Workbook::record_change` keeps 5,000 changes per session and shows
      up to 100 for one cell. Test in `workbook.rs`.
      Limits: session only (not saved in the file), value changes only
      (formatting and row/column edits are not logged), no jump-to-cell links.
- [x] Workbook diff: two files, changed cells only (extras E). Done 2026-12-11.
      File > Compare two files… picks a first and a second file, then shows one
      line per changed cell: sheet, address, old → new. Sheets that exist on one
      side only are marked; the list stops at 2,000 cells. Values and formulas
      only, so formatting changes are not listed. `src-tauri/src/io/diff.rs`
      (4 tests), `src/core/WorkbookDiff.ts` draws the box.
      This test found and fixed a save bug: the writer put a second "=" into
      every formula, so formulas broke on the next open. The round-trip test in
      `io/mod.rs` now checks the formula text.

## Phase 10 — Extras (signed features only) — DONE

Media cells (A), widget cells (B), `=JS()` cells (F), sheet self-check (G),
local data tables (I), scratch canvas (J). See the sign-off table below.
Size: depends on what you pick.

Done 2026-12-12 (part one):

- [x] Sheet self-check (G): Data > Self-check… lists every marked cell with its
      expected text, the text it holds now, and pass or fail. "Mark active
      cell" adds one; right-click > "Mark as expected value" adds one with no
      dialog. Delete removes the selected line. Text compare ignores case and
      extra spaces. Works for cells on any sheet. Nothing is written into the
      workbook.
- [x] Scratch canvas (J), notes half: View > Notes panel… opens a side panel
      for notes and snippets. "Insert the selection" drops the selected cells
      into the notes as a small text table (20 rows by 8 columns at most).
- [x] Both travel with the file. They sit in `report.ledger.json` next to
      `report.xlsx`, so Excel still opens the workbook and sees nothing extra.
      The file is written on save and after each change. Before the workbook has
      a name, the same text waits in `localStorage`, so the web build works
      unchanged. Rust needed no new command: `read_text_file` and
      `write_text_file` were enough.
- [x] Local data tables (I): Data > Link a data file… reads a CSV, TSV or JSON
      file from this computer and writes its rows into the sheet from the active
      cell. Data > Data tables… lists every link with its cell, size and time,
      and "Refresh all" reads the files again and writes the rows back. A
      shorter file clears the cells it no longer fills. The delimiter is found
      from the first line (comma, semicolon or tab), quotes may hold the
      delimiter and line breaks, and a JSON list of objects uses its keys as the
      header row. Limits: 20,000 rows and 200 columns per file, values only, no
      link to the file while the sheet is closed.
- [x] Media cells (A): Insert > Picture in this cell… draws the picture inside
      its cell, scaled to fit, with no DOM node per cell. Insert > Video in this
      cell… shows a play mark; double-click the cell to play it in one panel.
      Files are read as a data URL by the new `read_file_data_url` command
      (limit 20 MB for a picture, 120 MB for a video). One extra per cell.
- [x] Widget cells (B): Insert > Widget in this cell… picks an `.html` file;
      double-click the cell to run it in a panel. It runs in an iframe with
      `sandbox="allow-scripts"` and a CSP that blocks the network, so a widget
      cannot reach the page or the internet. Escape closes it.
- [x] `=JS()` cells (F): Insert > JavaScript cell… (or right-click) opens a
      dialog for the active cell. Run sends the snippet to a fresh Web Worker,
      which is stopped after 800 ms; "Put the result in the cell" writes the
      value into the cell as normal text or number. The snippet is kept in the
      sidecar file, so it comes back with the workbook. An expression works as
      it stands; other code runs as a function body, so `return 42;` works too.
- Still open on J: pictures and pasted snippets in the panel.
- Known limits: media does not draw on a merged block, a widget and a video
  share one cell (the last one wins), and the toolbar has no media button yet.

## Phase 11 — Ship it — PART DONE

- [x] GitHub Actions: `.github/workflows/release.yml` builds the `.msi` and the
      `.AppImage` on a `v*` tag, as a draft release. **Unsigned** until the two
      signing secrets are added; the workflow says where they go.
- [x] Version scheme and changelog: `docs/CHANGELOG.md`, version 0.3.0 in
      `package.json`, `src-tauri/Cargo.toml`, `web-core/Cargo.toml` and
      `tauri.conf.json`.
- [x] File-format note: `docs/FILE-FORMAT.md` (what the `.xlsx` holds, what the
      `report.ledger.json` sidecar holds, what a save drops).
- [x] Portable use: documented in `README.md`. The build leaves a plain
      `ledger.exe` that runs from a USB stick on the WebView2 that Windows
      already has.
- [ ] Landing page (write the copy fresh when the app is done).
- [ ] Installer smoke test on a clean Windows machine.
- [ ] Signed builds: needs the owner's certificate and the two repository
      secrets. Nothing to code.

## Web version (PWA) — DONE (first version)

- [x] `web-core/` crate: the same model, formulas and `.xlsx` reader/writer,
      compiled to `wasm32-unknown-unknown`. One `ledger_call` entry point takes
      a JSON command and answers with JSON. No file system, no network.
- [x] The xlsx reader and writer now work on bytes as well as paths, so the
      desktop and the browser share one code path. The desktop still falls back
      to calamine for `.xls` and `.ods`.
- [x] `src/web/`: stand-ins for `invoke`, the window, drag and drop, file pick,
      save and data URLs, plus browser storage (localStorage for small text,
      IndexedDB for the autosave copy).
- [x] `vite.config.web.ts` and `tools/build-web.mjs`: `npm run build:web`
      builds the engine, the page and the install files into `dist-web`.
- [x] Install and offline: `public/manifest.webmanifest`, `public/sw.js`,
      icons at 192 and 512, service worker precache of the shell and the engine.
- [x] `docs/WEB.md`: how to build, serve, install, and what the web build
      cannot do.
- [x] CI: `.github/workflows/pages.yml` publishes the web build to GitHub Pages,
      and the release workflow keeps `dist-web` as an artifact.

Known limits of the web build: no version history, no workbook diff, no backups
folder (the browser keeps one autosave copy). Media and widgets need a file
picked in the same session. The engine is about 4 MB, cached after the first
visit.

---

## Phases 12–20 — the switch-over set (new, 2026-12-12)

Only what people use every week, so someone can leave Excel in one session and
stay. Checklists, sizes and tests are in `docs/PHASE-12.md`. Put an `x` next to
a phase to start it; the order below is the build order.

| Phase | Feature | Size |
|-------|---------|------|
| 12 | Nothing lost when you switch: keep charts, comments, tables, macros; first run with no wizard | L |
| 13 | Formulas that read other sheets: `Sheet2!A1`, 3D ranges, all error codes | M |
| 14 | The 120 functions people use (`docs/FUNCTIONS.md`) | L |
| 15 | Charts: bar, column, line, pie | L |
| 16 | Colour rules (conditional formatting) | M |
| 17 | Dropdown lists and input checks | M |
| 18 | Sort and filter, done right: multi-key, rules, no lost references | M |
| 19 | Report formatting: borders, styles, number formats | M |
| 20 | Print, PDF and one HTML file per sheet | M |

The bar: open with nothing lost, work the same way, save and send, show the
numbers to someone with no app. If a feature does not help one of those four,
it is not in this set.

About three months of work, at day-job speed. Each phase ships alone and can be
stopped.

Everything else is on a "later" list in `docs/PHASE-12.md` and is added as it
goes: tables, pivot, Flash Fill, spill, named ranges, pictures, hyperlinks,
comments, protection, grouping, formula help, more charts, and more functions up
to about 250.

Phase 12 is the open Phase 7 item ("keep unknown `.xlsx` parts on save"); this
is where it gets built.

The cost of the rest of that item is written down in `docs/PHASE-12B-INPLACE.md`:
two ways to keep colour rules, input checks, pivot tables and the eight other
parts a save drops today, with day estimates, the test set and the risks. Plan
only; nothing is built until the owner signs a line in that file.

**Sharing, decided 2026-12-12:** one self-contained HTML file per sheet, or a
PDF. No live co-editing over a LAN or WLAN (it needs a server, discovery and
conflict handling, and it is not what people are missing). Two people on one
shared folder get a "someone else saved this file" prompt, nothing more.

**Budget:** JavaScript is at 63.6 kB gzip of the 64 kB cap (after Phase 17;
the owner raised the cap from 60 kB on 2026-12-15; desktop build, plus a
1.2 kB lazy chunk; both builds minified with terser).
Phases 15–20 add
screen work. The rule holds: logic in Rust, JavaScript only draws and listens.
If a phase cannot fit, the owner is asked before the cap changes.

---

## Extra features neither product has (sign-off list)

Excel does not have these. All work offline. No account, no network.

**Status: all A–K approved by the owner on 2026-12-11.** Build order inside
Phase 10 is still open. Bit H (HTML export) is already done. Suggested first:
C is in Phase 9, so start Phase 10 with G (self-check), then A (media).

| # | Feature | What it does | Why it is good | Phase | Sign-off |
|---|---------|--------------|----------------|-------|----------|
| A | Media cells | Drop a `.webm`, `.mp4` or image into a cell region. Play it inside the grid. | Notes, receipts, screen clips live next to the numbers. | 10 | [x] |
| B | Widget cells | A sandboxed panel in a cell that runs a small web app. Example: DOOM on a canvas. | A sheet can hold a simulator, a timer, a puzzle. | 10 | [x] |
| C | Command palette | Ctrl+K, type any command ("freeze", "date format"). | Fast, keyboard only, no menu hunting. | 10 | [x] |
| D | Local version history | Every save becomes a snapshot in a hidden folder. Pick a copy from a list to go back. | No cloud, no account. Undo works across days. | 10 | [x] |
| E | Workbook diff | Pick two files. See changed cells only, side by side. | Auditing two versions takes seconds, not an afternoon. | 10 | [x] |
| F | `=JS()` cells | A cell runs a short JavaScript snippet in a sandbox, offline. | Real logic in a cell without VBA or a macro file. | 10 | [x] |
| G | Sheet self-check | Mark cells as expected values, press "Run checks". | A budget file can prove its own totals. Good for handovers. | 10 | [x] |
| H | HTML snapshot export | One `.html` file with the sheet, formulas and styles. Opens in any browser. | Send a report that needs no app and no subscription. | 10 | [x] |
| I | Local data tables | Attach a CSV, JSON or SQLite file as a table. Refresh with one click. | Live data without Power Query. | 10 | [x] |
| J | Scratch canvas | A side panel for notes, images and snippets, saved with the file. | Working notes stay with the sheet instead of a second app. | 10 | [x] |
| K | Per-cell history | Right-click a cell: see every change, with time. | Answers "why is this number 42?" | 10 | [x] |

Notes on two of them:

- **A and B** need one design choice: where the media lives. Two options:
  a sidecar folder (`report.xlsx.assets/`), or a custom part inside the `.xlsx`.
  Sidecar is simpler and keeps Excel happy. I would start with sidecar.
- **F and B** both run code. Both run in a sandbox with no network, no file
  access, and a time limit. That keeps a shared file safe to open.

---

## Candidate features from the 2026-12-11 review

An outside review looked at the plan and sorted it into what fits, what does not,
and where to win. Every item below now sits inside a phase above, marked
"review L#"; this table stays as the record of the review and its sign-off boxes.

### Fits the build (feasible, worth it)

| # | Feature | Note | Sign-off |
|---|---------|------|----------|
| L1 | Real Excel tables: banded rows, auto-growing range, `Table1[Price]` | read and write the table part; structured refs need parser work | [ ] |
| L2 | Basic pivot table: rows, columns, sum / count / average | big, but pure logic, so it can be tested in Rust | [ ] |
| L3 | Bigger function set, target about 150 names | next: `SUMPRODUCT`, `LET`, `FILTER`, `SORT`, `UNIQUE`, `SEQUENCE` | [ ] |
| L4 | Hyperlinks: open, edit, keep on save | cheap and common | [ ] |
| L5 | Borders and fill UI, cell styles | a short list of styles, not a full style editor | [ ] |
| L6 | Row and column grouping (outline) with plus / minus | view first, then saved in the file | [ ] |
| L7 | Sparklines in a cell | canvas only | [ ] |
| L8 | Goal Seek: one target cell, one input cell | small numeric solver | [ ] |
| L9 | Subtotals and Go To Special | Data menu | [ ] |
| L10 | Flash Fill, simple version | split, join, case, number format, learned from examples | [ ] |
| L11 | Checkbox cells and dropdown chips | stored as TRUE / FALSE plus a format flag | [ ] |
| L12 | `QUERY()` over a range, Sheets style | local only, a small SQL-like subset | [ ] |
| L13 | Filter views: saved filter and sort states per sheet | today no filter state is saved at all | [ ] |
| L14 | Print setup: page size, scale, page breaks | pairs with the HTML / print export | [ ] |
| L15 | Clean Data tool with a preview before apply | trim, numbers stored as text, dates, near duplicates | [ ] |

### Local-first, online optional (policy, 2026-12-11)

The owner does not mind online features, and does not mind other people adding
them. What must stay true:

- Online is never default. A network feature is off, or asks first, every time.
- Online is never needed. Every file opens, edits and saves with the network off.
- Online is never forced. No sign-in for local work, and no paywall around the
  local product. A network path is an extra, not the product.
- It warns. Before the first byte goes out, a plain message says what will be
  sent and where, and names the cells.
- Bandwidth care. One request when the user asks. No polling, no auto-refresh,
  no background uploads or downloads. Cache what came back.
- No telemetry, no analytics, no crash pings, no usage counters. Ever.
- Updates are one manual "Check for updates" item, not a silent poll.
- It fails cleanly offline, with a plain message.

So a helper model on `localhost` is free of worry. A cloud call is fine as a
button the user presses, with the warning.

### Opt-in only (allowed as extensions, never as defaults)

| Item | How it can exist |
|------|------------------|
| Real-time sharing, cloud sync, share links, @mentions | as an optional plugin or a user-run server, off unless installed and set up. Feature E (workbook diff) is our offline answer |
| Live data: GOOGLEFINANCE, IMPORTHTML / IMPORTXML / IMPORTRANGE, WEBSERVICE | as opt-in functions, off by default, each with a first-use warning that names the cells that will leave |
| Cloud AI (Copilot, Gemini) | as a button the user presses on a selection, with a warning. Prefer a local model on `localhost` |
| Running VBA | keep the macro bytes. A macro engine can only arrive as a plugin the user installs, off by default, with a warning. The app itself will not ship one |
| Power Pivot / DAX, 3D Maps, SmartArt, slicers, timelines, COM add-ins | not planned: effort and fit. Not banned |

**Plugin rule.** A plugin is user-installed, off by default, declares any network
use in one line, cannot start on its own, only reads files it was given, and the
app stays whole with no plugin at all.

### Not planned (effort, not policy)

| Item | Why |
|------|-----|
| Full chart parity (3D, waterfall, combo, every style) | do three chart types well and stop |
| 100% calculation parity (~450 functions and quirks) | aim at the 150 people really use, and say so |
| Every Excel dialog and ribbon tab | we want the work done, not the furniture |

### What to win on, instead of breadth

1. Lossless round-trip: keep unknown parts on save, plus a file health note on
   open ("this file has 2 charts; Ledge keeps them but cannot edit them").
2. Real speed numbers on weak hardware: 50k and 500k rows, open, scroll and save.
3. Local version history, per-cell history and workbook diff (D, K, E).
4. Local data tables plus `QUERY()` (I, L12): a small local data tool.
5. Formula tracer and an "explain this formula" step-through.
6. Sheet self-check (G): "total must equal X".
7. Clean Data tool with a preview (L15).
8. Share-safe export: strip author metadata, hidden sheets, comments, version info.
9. Command palette (C).
10. Portable single exe, runs from a USB stick, no installer.

Media cells (A) and widget cells (B) stay last: they bend Excel compatibility,
need the sandbox, and do not serve the "steady and quick on old PCs" promise.

### Order change for the near term

1. Keep unknown `.xlsx` parts on save. Today a save can drop charts and macros.
2. ~~Cross-sheet references (`Sheet2!A1`).~~ Done 2026-12-15 (Phase 13).
3. Walk through the Tauri window, item by item, by hand.
4. ~~Fix the Sort and Remove Duplicates formula-reference bug.~~ Done 2026-12-15.
5. Then the earlier order: ~~conditional formatting~~ (done 2026-12-15),
   ~~filter dropdown~~ (done 2026-12-15), validation, comments, charts.
6. Put the cheap extras (command palette, version history, tracer) between the
   big items, so each release feels like progress.

Budget warning: charts, conditional formatting and dropdown filters together will
use most of the remaining JavaScript headroom. Put logic in Rust; keep JavaScript
for drawing and input. Colour rules and the filter/sort UI (2026-12-15) brought
the desktop build to 59.5 kB gzip (plus 1.2 kB lazy chunk), 0.5 kB under the cap.
Both builds now use terser for minify, which saved about 1.2 kB gzip on the main
bundle. Cell comments (2026-12-15) brought it to 63.93 kB. After the unhide/F4
step and removing duplicate log lines: 63.92 kB (+1.2 kB lazy chunk), 5.86 kB
CSS, 0.08 kB JS left. After the 2026-12-16 fixes (Shift+click headers, hidden
rows/columns move on insert/delete) and a few more removed error logs: 63.94 kB
(+1.23 kB lazy chunk), 5.86 kB CSS, 0.06 kB JS left. The right-click header
menu (2026-12-16) fits at the same 63.94 kB because dialog close wiring moved
to one shared helper (`src/core/ui.ts`), with shared text helpers and a few
shortened messages. The next big screen feature will not fit without moving
code to Rust or trimming old screen code; ask the owner before changing the
cap.

## Resource budget (new rule, 2026-12-11)

Target changed 2026-12-11: a **weak Windows 10 PC**. Example: 2 cores,
4 GB RAM, 1366x768 screen, WebView2 already installed. It must feel smooth
there. That is a realistic floor; a 1998 PC or 64 MB is not.

Why: the app runs inside a system webview (WebView2 on Windows, WebKitGTK on
Linux). The webview sets the floor. We keep our own part tiny, so the webview
is the only heavy thing. A fully native renderer would remove that floor, but
that is a second app, not a phase.

What we control, and the rules from now on:

- Entire frontend stays under **64 KB gzip JavaScript** and **8 KB gzip CSS**.
  Measured after the 2026-12-16 right-click header menu: 63.94 KB JS (+1.23 KB
  lazy chunk), 5.86 KB CSS, so 0.06 KB of JavaScript is left. The web build is
  61.43 KB JS, 5.83 KB CSS plus a 4617 kB engine. Check this every phase. New
  work goes in Rust when it can.
- The UI must not block on file work. Edits stay under one frame of work.
- Startup target: window with a usable grid in under 1 second on that PC, and
  idle CPU near zero (no timers except the autosave one).
- No UI framework, no web fonts, no icon packs, no animation libraries.
- No DOM node per cell. The grid is one canvas.
- No polling timers, no background work when idle.
- Debug shell and other tools load only when opened.
- Phase 6 gate: open the 50k-row test file in a 1 GHz / 512 MB virtual machine,
  with 1024x768 screen. It must open, scroll and save. Record times here.
  Not measured yet: needs a generated file and a running window.
- On Windows, WebView2 uses a shared runtime, so install size stays small.
  Keep that in mind before adding any Rust dependency.

## Themes (done 2026-12-11)

Users can add their own look with one JSON file: chrome colours, grid colours,
and tiled pictures on the header, toolbar, status bar and sheet background.

- Format and rules: `docs/THEMES.md`. Example: `docs/examples/paper-and-ink.json`.
- Settings… has a theme list plus Import theme…, Export theme… and Themes folder.
- Theme files live in the app data folder under `themes/` (Rust commands
  `list_themes`, `save_theme`, `delete_theme`, `themes_path`, `read_text_file`).
- Pictures must be data URLs inside the JSON. A web link is ignored, because a
  theme may not start a network call.
- The sun / moon button still switches between the two built-in themes.
- Bad files are skipped and logged; the app falls back to Soft light.
- Limit: scrollbars belong to the canvas, so they take the canvas colours, not a
  picture.

## Format compatibility

Rule: never lose data on save. If we cannot keep a part of a file, say so
before the save, or keep the original bytes for that part.

| Format | Open | Save | Notes |
|--------|------|------|-------|
| `.xlsx` | yes | yes | Full: values, formulas, formats, sizes, freeze. |
| `.xlsm` | yes | risky | Macros are dropped on save today. Do not save over a macro file until fixed. |
| `.xls` | read only | no | Values only (calamine). No styles. |
| `.ods` | read only | no | Values only (calamine). |
| `.xlsb` | read only | no | Values only (calamine). |
| `.csv` | yes (import) | yes (export) | Numbers stay plain, dates show as dates. |
| `.tsv` | no | no | Same code path later. |
| HTML table | paste | yes (export) | Feature H. Self-contained, print-ready. |
| Clipboard | yes | yes | Text and HTML, keeps styles both ways. |
| Documents with charts, comments, tables | read | partial | the known loss on save; item 1 of the near-term order fixes the trust gap. |

Open risk: we rebuild the workbook from our own model on save. Charts, comments,
conditional formats and drawings from an Excel file are lost. Phase 2 added a
backup copy before every open and every overwrite, so nothing is gone for good.
Still to do: keep the unknown parts, or warn before the save.
Known limit: open a `.xlsm` and save it, and the macros are gone. The backup
is the only safety net. Do not use Ledge on macro files until this is fixed.

## Order of work

Near term, from the 2026-12-11 review: keep unknown file parts on save (Phase 7),
then cross-sheet references (Phase 5, done 2026-12-15), then a full hand walk of
the Tauri window, then the Sort formula-reference bug (done 2026-12-15). After
that: conditional formatting, filter dropdown, validation, comments and charts
(Phase 4), with the cheap extras from Phase 9 in between.

Long term: Phases 1, 2 and 6 gave a usable app; Phases 3 and 4 give the Excel feel;
Phase 5 gives the formulas; Phase 7 makes saving safe; Phase 8 makes it comfortable
to read and print; Phase 9 adds the offline history tools; Phase 10 only after you
sign the extras; Phase 11 last.

All eleven phases are now started. What is left is the last two Phase 11 items
(landing page, installer test on a clean machine) and the open items inside the
earlier phases, each marked in its own list.

## Definition of done, each phase

- Frontend build passes (`npm run build`).
- Rust checks and tests pass (`cargo check`, `cargo test` in `src-tauri`).
- New logic has a unit test where it can have one.
- A short manual check list in the phase item is walked once.
- `docs/ROADMAP.md` and `docs/FEEDBACK.md` updated.
