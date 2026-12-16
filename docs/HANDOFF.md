# Ledge — project brief for a new collaborator

This file is a self-contained picture of the project: what it is, what works,
what the rules are, what is left, and how to pick the next feature. It is meant
for another AI or a new developer who will help choose and build features.

Last updated: 2026-12-16.

---

## 1. What Ledge is

A desktop spreadsheet that opens and saves real `.xlsx` files, works fully
offline, and has no account, no cloud, no telemetry, no subscription.

One-line pitch: **the Excel work you actually do, on a weak old Windows PC,
without Excel.**

Owner's words on the target machine: "those shitty Win 10 PCs that barely run 11.
I want it to run like butter on those."

### Non-negotiables

- Local first. Online is allowed, but never needed and never forced: every file
  opens, edits and saves with the network off. No telemetry, no analytics, no
  silent polling, no background downloads. A network feature runs only when the
  user asks, and says what it will send first.
- Files stay `.xlsx`, so a normal Excel user can open the result.
- Legal: no copied Excel code, no Excel assets. Behaviour parity, own code.
- Runs well on: 2 cores, 4 GB RAM, 1366x768, WebView2 already installed.
- Never lose data on save. If a part of a file cannot be kept, say so, or keep
  the original bytes, or make a backup first.

### Who it is for

People with old hardware, and privacy-minded people who do not want an online
suite account for a shopping list or a budget.

---

## 2. Stack, and how to run it

- Shell: **Tauri 2** (Rust backend + system webview). Windows first, Linux later.
- Frontend: **TypeScript + Vite, no framework**. One `<canvas>` for the grid.
- Spreadsheet I/O: `umya-spreadsheet` to read/write, `calamine` as a reader fallback.
- UI chrome is plain HTML and CSS in `index.html` and `src/styles.css`.

Commands (run from the project root folder):

```
npm install                # first time
npm run build              # tsc + vite build (also prints the bundle size)
npm run tauri dev          # runs the real app (Rust + window)
cd src-tauri && cargo test --quiet    # Rust unit tests (56 today)
cd web-core && cargo test --quiet     # the same engine for the browser build (42)
cd src-tauri && cargo check           # Rust type check
```

Notes:
- There is no git repository in this folder. No commits are made.
- The browser page at `http://localhost:1420/` shows the chrome only. All data
  comes from the Rust side, so cells stay empty/erroring there. Use the window.
- The shell on this machine is Git Bash on Windows.

### File map (the parts that matter)

```
index.html                 menus, toolbar, formula bar, canvas, status bar
src/main.ts                app controller: commands, menus, editor, selection
src/styles.css             theme variables and all chrome styling
src/logo.svg               app mark
src/grid/Viewport.ts       pixel <-> row/col math, cached totals, freeze, hidden rows
src/grid/GridRenderer.ts   the whole canvas draw: cells, grid, headers, selection
src/grid/Selection.ts      active cell, ranges, index <-> letter helpers
src/grid/Editor.ts         in-cell editor overlay
src/grid/Autofill.ts       fill handle series (numbers, text, dates, day/month lists)
src/core/settings.ts       settings store (localStorage) + Settings dialog
src/core/FileDialog.ts     own themed Open/Save browser, ask and tell popups
src/core/ui.ts             shared dialog close wiring (Escape/backdrop) and text helpers
src/core/DebugShell.ts     toasts + debug shell
src-tauri/src/commands.rs  every Tauri command, plus CSV parse helpers
src-tauri/src/model/       workbook, sheet, cell, undo/redo (snapshot actions)
src-tauri/src/formula/     lexer, parser, eval, registry, function modules
src-tauri/src/io/          xlsx reader/writer, recovery, backup copies
docs/BUILD-PLAN.md         the phased plan and the sign-off list (main doc)
docs/ROADMAP.md            long-term goal, v1 bar, non-goals
docs/FEEDBACK.md           dated change log
tools/make_icon.py         draws app-icon.png, then `npx tauri icon app-icon.png`
```

### Architecture rules already in force

- **The grid is one canvas.** No DOM node per cell. Do not add one.
- **Delta updates.** Edits answer with `SheetUpdate`: sheet meta, changed
  `cells`, `removed`, and `reset: true` for structural changes. A small edit
  must not resend the sheet.
- **Undo = whole-sheet snapshot** for structural edits; cell edits use small
  actions. Undo of a structural edit is memory-heavy on huge sheets (known limit).
- **All frontend text measuring and wrapping is cached.** Keep it that way.
- **No idle timers.** The only timer is the autosave debounce.
- Theme comes from CSS variables on `<html data-theme="light|dark">`, plus a
  matching canvas palette in `src/grid/palette.ts`. Soft light is the default.

### Budget (measured every phase)

- Frontend: **≤ 64 KB gzip JS**, **≤ 8 KB gzip CSS** (the owner raised the JS
  cap from 60 KB on 2026-12-15 for Phase 17).
- Current: **63.94 KB gzip JS (+1.23 KB lazy chunk), 5.86 KB gzip CSS** (only
  0.06 KB of JS headroom; measured after the 2026-12-16 right-click header
  menu, after moving dialog close wiring into `src/core/ui.ts` and trimming
  logs/messages; both builds minified with terser). The browser build is
  61.43 KB gzip JS, 5.83 KB gzip CSS plus a 4617 kB WebAssembly engine.
- No UI framework, no icon packs, no web fonts, no animation libraries.
- Keep Rust dependencies few: WebView2 is the heavy part; keep our own part tiny.

---

## 3. What works today (verified by build/tests; UI checked where noted)

**Files**
- Open and save `.xlsx` (values, formulas, formats, sizes, freeze panes, merges).
- Read `.xls`, `.xlsm`, `.ods`, `.xlsb` values through `calamine` (read only).
- CSV import and export. HTML snapshot export (opens in any browser; print to PDF).
- Autosave + recovery prompt, backup copy of the old file before overwrite,
  recent files (last 8), last folder remembered, drag a file onto the window.
- Themed in-app file browser for Open/Save, themed ask/tell popups.
- Window title shows `*file.xlsx — sheet — Ledge`; unsaved-work guard on close.

**Grid**
- Canvas grid, scrollbars, Page Up/Down, Ctrl+Home/End, Ctrl+arrow jumps.
- Select ranges with mouse, Shift+arrow, Shift+click, header click; Ctrl+A = used range.
- Insert/delete rows and columns with formula adjustment (`#REF!` when a ref dies).
- Merged cells read, drawn and saved. Freeze panes, freeze top row.
- Paste Special: values, formats, transposed. Copy with styles both ways.
- Fill handle: numbers, text+number, dates, day and month lists, formulas shift.
- Ctrl+D fill down, Ctrl+R fill right. Alt+Enter line break with wrap on.
- Hide/unhide rows and columns (view only, not saved in the file). Sheet >
  Unhide Rows / Unhide Columns shows the rows or columns hidden by hand inside
  the selection; select across them first. Shift+click on a row or column
  header extends the selection; hand-hidden rows and columns move with the
  data on insert/delete (2026-12-16). Right-click on a row or column header
  opens Insert / Delete / Hide / Unhide for that row or column (2026-12-16).
- F4 flips the `$` locks on the reference at the cursor while editing a cell
  or the formula bar (A1 → $A$1 → A$1 → $A1 → A1). F4 repeat-last-action is
  not built.
- Find & Replace panel (Ctrl+F).

**Formats and formulas**
- Excel number/date format engine: read and write `numFmt`.
- 69 registered functions, plus `ROW()` and `COLUMN()` handled directly (71 names).
  Covers the classic set (SUM, IF, VLOOKUP, INDEX/MATCH, date and text basics),
  plus SUMIFS, COUNTIFS, AVERAGEIF, IFS, IFERROR, TEXT, TEXTJOIN, XLOOKUP,
  NETWORKDAYS, EDATE/EOMONTH, HOUR/MINUTE/SECOND, XOR lookup family, RAND.
- Whole column and row ranges: `A:C`, `$B:$B`, `2:5` (bounded to used cells).
- Typing `2026-12-11` becomes a real date with a date format.
- Date serials use the 1899-12-30 base, like Excel.

**Data tools**
- Sort by the active column, A→Z / Z→A, or Data > Sort… with up to five keys
  in order (A to Z, Z to A, fill or text colour on top, custom list), header
  detection, one undo step.
- Remove duplicate rows, one undo step.
- Text to Columns on comma, tab, semicolon or space.
- Filter (Phase 18): ▼ on each header; tick values, text contains, greater or
  less than, top N; Clear Filter shows every row again; state saved in the
  file as `autoFilter`.

**App shell**
- First run shows a small sample sheet with live formulas, a sum and one status
  line ("This is a sample. File > Open, or drop an `.xlsx` here"). It is not
  marked unsaved and it shows once.
- Soft light theme (light grey sheet, low glare) and dark theme; sun/moon
  button;
  choice saved; the Windows title bar follows the theme.
- Theme files: one JSON file per theme with chrome colours, grid colours and
  tiled pictures (header, toolbar, status bar, sheet background). Settings has a
  list, Import, Export and Themes folder. Format guide: `docs/THEMES.md`.
- Own themed popups: file browser, ask and tell boxes.
- Settings: row height, column width, font size, grid lines, formula bar, theme,
  debug log dump. Own mark: cream "L" of cells on a teal tile, used as favicon
  and as every app icon.

**Speed**
- One edit in a 10,200-cell sheet with 200 formulas returns a 2-cell patch and
  takes 5.7 ms in a debug build (unit test `delta`).

---

## 4. Honest gaps and risks

Read this before you promise anything.

1. **Not every UI path has been clicked by a human or a driver.** Build and unit
   tests pass, and several screens were checked in a browser tab, but the Tauri
   window has only been launched, not walked item by item. Treat UI behaviour as
   "should work" until someone checks it.
2. **A save keeps every part of the opened file** (2026-12-14). Charts,
   drawings, pictures, comments, tables, pivot tables with their caches, Excel
   365 threaded comments and a macro in a `.xlsm` are copied back as whole
   parts. Colour rules, input checks, hyperlinks, sheet protection, a saved
   filter, ignored errors, a tab colour and `extLst` blocks are copied back
   inside the sheet XML, at the place the schema puts them. When only cell
   values changed, the opened sheet is patched in place instead, so its own
   styles and shared strings stay. `file_health::lossy()` is now `false`: a save
   drops nothing it counts.
   **Not proven yet:** the real-file test set (12 files made in Excel, list in
   `docs/PHASE-12B-INPLACE.md`). Until it runs on the owner's PC, treat "Excel
   opens it with no repair prompt" as unverified.
3. **Sort and Remove Duplicates** move text and format, and a moved formula
   shifts its relative row references by the distance it moved (fixed
   2026-12-15). A formula outside the selected block keeps its addresses.
4. **Filter** (Phase 18, 2026-12-15) has a ▼ on each header with value ticks,
   contains, greater/less than and top N, and its state is saved in the file as
   `autoFilter`. Filter views (several saved filters per sheet) are not built.
   Rows or columns hidden by hand are still not saved in the file.
5. **No charts or pivot tables can be made or edited yet.** Cell comments
   (notes) can be made and edited (2026-12-15): Insert > Comment on this
   cell… adds, edits or removes a note; a cell with a note gets an amber corner
   dot. Classic Excel comments are read and written (new notes use the author
   "Ledge"; existing authors are kept). Comments move with rows and columns.
   Excel 365 threaded comments stay raw on save: they are not read, shown or
   edited. Colour rules can be made and edited (Phase 16, 2026-12-15); rules
   read from a file show on the grid, and rules Ledge cannot draw are kept as
   raw XML with their style. Input checks can be made and edited (Phase 17,
   2026-12-15): lists, number/date/time/text-length/custom checks, hint and
   error alert; a broken value gets a red corner mark and is never blocked.
   Cross-sheet lists and `x14` checks stay as raw XML. A save keeps the other
   parts a file already holds; the app cannot create them. These are the
   biggest Excel gaps.
6. **No array spill** (`SORT`, `UNIQUE`, `FILTER` returning arrays).
7. **Every formula recomputes on every edit.** Correct, but a sheet with
   thousands of formulas will spend time there. Dirty-only recompute is open.
8. **The 50k-row benchmark is measured in the engine only.** Read is 355 ms for
   10k rows and 2.12 s for 50k rows in a release build. The window open time is
   not measured, and the development machine is not the weak Windows 10 PC.
9. Installer workflows exist (`.github/workflows`) but nobody has run them, so
   there is no signed build and no release page yet.

---

## 5. What is left (the feature menu)

This is the list to negotiate over. Full detail and checkboxes live in
`docs/BUILD-PLAN.md`.

### Excel parity gaps (highest everyday value first)

| Area | Item | Notes |
|---|---|---|
| Data | Conditional formatting (cell rules, colour scale, data bars) | **done** (Phase 16, 2026-12-15) |
| Data | Filter with a dropdown per column, text/number rules, saved state | **done** (Phase 18, 2026-12-15) |
| Data | Multi-level sort (two or more keys, per-column direction) | **done** (Phase 18, 2026-12-15) |
| Data | Data validation (list, number range, date) | **done** (Phase 17, 2026-12-15) |
| Data | Named ranges | use in formulas and in the name box |
| Data | Cell comments / notes | **done** (2026-12-15): read + write classic notes, amber dot; threaded notes stay raw |
| Data | Charts: bar, line, pie on canvas | the biggest single gap |
| Formulas | Cross-sheet references `Sheet2!A1` | needs workbook-level eval |
| Formulas | Array spill (`SORT`, `UNIQUE`, `FILTER`, `XLOOKUP` returning arrays) | changes the cell model |
| Formulas | Formula tracer (inputs and dependents highlighted) | debugging aid |
| Formulas | Function help popup while typing | cheap, friendly |
| Grid | Zoom 50–200% (Ctrl+wheel) | touches every size calculation |
| Grid | Text rotation, shrink-to-fit | format fields + canvas draw |
| Grid | Ctrl+click multi-range selection | selection model change |
| Grid | Unhide one row/column, custom fill lists, Ctrl-drag series | small gaps |
| Grid | F4: repeat last action, toggle `$` in a reference | toggle `$` **done** (2026-12-15); repeat last action open |
| Files | Keep unknown `.xlsx` parts (charts, comments) on save | data-loss fix |
| Files | `.xlsm` safe save, more export formats | data-loss fix |
| Files | Print / PDF direct, window size and open-tab restore | polish |

### Performance and hardening

- Dirty-only dependency recompute (DAG), then re-measure.
- 50k-row generated benchmark on a weak VM; record open/scroll/save times.
- Memory audit for snapshot undo on big sheets.

### From the 2026-12-11 review (not signed off yet)

A full table lives in `docs/BUILD-PLAN.md` under "Candidate features from the
2026-12-11 review". In short, these fit: Excel tables, basic pivot table, a
bigger function set (about 150 names), hyperlinks, borders and cell styles,
row/column grouping, sparklines, Goal Seek, subtotals and Go To Special,
simple Flash Fill, checkbox cells and dropdown chips, `QUERY()` over a range,
filter views, print setup, and a Clean Data tool with a preview.

Online is allowed only as an opt-in: off by default, off unless installed, with a
first-use warning that names the cells that will leave, cached, never polled.
That covers real-time sharing (an optional plugin or a user-run server), live web
data (`GOOGLEFINANCE`, `IMPORTHTML`, `WEBSERVICE`), a cloud AI button, and even a
VBA macro engine as a plugin. Nothing of that ships on by default, and the app
stays whole without it. Power Pivot, DAX and full chart parity are simply not
planned: effort, not policy.

What to win on: honest lossless save, real speed numbers on weak hardware,
local version history and diff, local data plus `QUERY()`, formula tracer,
sheet self-check, Clean Data, share-safe export, command palette, portable exe.

Near-term order after the review: keep unknown `.xlsx` parts on save (**done**),
then cross-sheet references, then a hand walk of the whole window, then the Sort
formula-reference bug. Conditional formatting and friends come after. The full
order with checkboxes is now in `docs/PHASE-12.md` (Phases 12-20).

The plan now has 11 phases. New ones from the review: Phase 7 trust and file
safety, Phase 8 look and printing, Phase 9 local history and helpers. The
extras list moved to Phase 10 and shipping to Phase 11. Every review item sits
inside a phase and is marked \"review L#\".

### Our own features (already signed off by the owner, Phase 10)

A. Media cells (webm/mp4/image plays inside the grid).
B. Widget cells (a sandboxed panel in a cell, e.g. DOOM on a canvas).
C. Command palette (Ctrl+K).
D. Local version history (snapshots per save, pick from a list).
E. Workbook diff (two files, changed cells only).
F. `=JS()` cells (short JS snippet in a cell, sandboxed offline).
G. Sheet self-check (mark expected values, run checks).
H. HTML snapshot export — **done**.
I. Local data tables (attach CSV/JSON/SQLite, refresh in one click).
J. Scratch canvas (notes/images panel saved with the file).
K. Per-cell history (right-click a cell, see its changes).

Sandbox rule for B and F: no network, no file access, time limit. Media (A) will
probably live in a sidecar folder `report.xlsx.assets/` so Excel still opens the
numbers.

### Shipping (Phase 11)

- GitHub Actions: signed `.msi` and `.AppImage` on tag.
- Version scheme, changelog, release notes.
- Landing page, installer smoke test on a clean Windows machine.
- A note on what we add beyond Excel and how Excel still opens the file.

---

## 6. How to choose the next feature

The owner's rule, from ROADMAP.md: **Frequency × Feasibility × Impact**.
Score each 1–3, build the highest score first, ship small, then repeat.
Also: "Ship SLC (Simple, Lovable, Complete) before everything."

Before agreeing to build something, answer these five questions:

1. **Does it keep files Excel-compatible?** If not, is it stored separately?
2. **Does it fit the budget?** JS gzip, CSS gzip, one canvas, no framework.
3. **Does it work offline and touch no network?**
4. **Can it be tested without a human eye?** If it is pure logic, yes (Rust unit
   test). If it is canvas drawing or native UI, say plainly that it is untested.
5. **What is the smallest complete version?** Ship that.

Suggested order, if the goal is "a normal person stops missing Excel":

1. Keep unknown `.xlsx` parts on save — **done** (Phase 12).
2. The first run, the three-way save question and the 50k-row speed numbers —
   **done** (Phase 12).
3. Cross-sheet references — **done** (Phase 13).
4. A hand walk of the Tauri window, item by item. **Still open; needs the owner's
   PC.**
5. Fix the Sort / Remove Duplicates formula-reference bug — **done**
   (2026-12-15).
6. Conditional formatting (colour makes a sheet readable at a glance, Phase 16)
   — **done** (2026-12-15).
7. Filter dropdown with saved state — **done** (Phase 18, 2026-12-15).
8. Data validation (stops bad data, cheap to add, Phase 17) — **done**
   (2026-12-15).
9. Cell comments (handover notes) — **done** (2026-12-15): read and write
   classic notes, amber dot in the cell; threaded notes stay raw.
10. Charts (bar/line/pie) — big, but the most visible gap (Phase 15).
11. Named ranges, then zoom, then formula help.

Then the fun own-features (C, D, K are the cheapest with visible payoff), and
last the code-running ones (B, F, I) because they need the sandbox first.

---

## 7. Definition of done (every change)

- `npm run build` passes and the gzip numbers are quoted in the report.
- `cargo test` passes; new logic has a unit test where it can have one.
- The budget is not exceeded; no new dependency without a reason.
- `docs/BUILD-PLAN.md`, `docs/ROADMAP.md` and `docs/FEEDBACK.md` are updated.
- The report says what was checked, what failed, and what was **not** checked.
  Never claim a UI behaviour that was not seen.
