# Ledge — what to add next (handoff)

Short list for the next session. The full brief is in `docs/HANDOFF.md`; the
checkboxes and sign-off list are in `docs/BUILD-PLAN.md`; phases 12–20 are in
`docs/PHASE-12.md`.

Last updated: 2026-12-16. App version: 0.3.0 (beta).

Done since the last handoff: **cross-sheet references (Phase 13)**, the
**Sort / Remove Duplicates formula fix (Phase 18 item)**, **colour rules
(Phase 16)**, **filter and sort, done right (Phase 18)**, **input checks
and dropdown lists (Phase 17)**, **cell comments / notes**, and **unhide one
row or column + F4 `$` lock toggle** — see
`docs/CHANGELOG.md` and the checklists in `docs/PHASE-12.md`. One limit: `#NULL!` is read and kept, but no formula
makes it yet (no intersection operator).

## Just added (verify first)

- **Right-click on row and column headers (2026-12-16).** A right-click on a
  row or column header opens Insert / Delete / Hide / Unhide rows or columns
  (same labels and actions as the Sheet menu). A right-click inside a
  multi-row or multi-column selection keeps the selection. The right mouse
  button no longer acts as a left click on the grid. Dialog close wiring moved
  to one shared helper `src/core/ui.ts` (plus shared `esc` and `baseName`), so
  the menu fits the cap. **Web build checked on 2026-12-16** in headless
  Chromium (49 checks, including every tested dialog closing on Escape and
  backdrop click). **Desktop window: not checked by hand**; the desktop file
  picker was not driven. Sizes: desktop 63.94 KB gzip JS (+1.23 KB lazy chunk),
  5.86 KB gzip CSS; browser 61.43 KB gzip JS, 5.83 KB gzip CSS, engine 4617 kB
  — inside the 64 KB / 8 KB budget (0.06 KB JS headroom).
- **Unhide one row or column, and F4 `$` locks (2026-12-15; fixes 2026-12-16).**
  Sheet > Unhide Rows / Unhide Columns shows the rows or columns hidden by hand
  inside the selection (select across them first); rows hidden by a filter stay
  hidden until Clear Filter, and Show All still shows everything. While editing
  a cell or the formula bar, F4 flips the `$` locks on the reference at the
  cursor: A1 → $A$1 → A$1 → $A1 → A1 (in a range, the end at the cursor). F4
  repeat last action is not built. Fixes on 2026-12-16: Shift+click on a row or
  column header extends the selection from the first row or column; hand-hidden
  rows and columns move with the data on Insert/Delete Row and Column (hide row
  3, insert a row above row 1: row 4 is hidden). Debug/info/user log lines that
  repeated the status bar, plus a few rare error-log calls, were removed to make
  room. **Web build checked on 2026-12-16** in headless Chromium (31 checks).
  **Desktop window: not checked by hand.** The owner's F4 test ran an old desktop
  build (its log still had the removed "Set cell" lines). The desktop exe was rebuilt on 2026-12-16
  after the Ledge window was closed (`npm run tauri -- build --no-bundle`), but
  the desktop window still needs a hand check. Sizes: desktop 63.94 KB gzip JS
  (+1.23 KB lazy chunk),
  5.86 KB gzip CSS; browser 61.43 KB gzip JS, 5.83 KB gzip CSS, engine 4617 kB —
  inside the 64 KB / 8 KB budget (only 0.06 KB JS headroom).

- **Cell comments / notes (2026-12-15).** Insert > Comment on this cell… adds,
  edits or removes a note on the active cell; a cell with a comment shows a
  small amber dot in its top-right corner. Classic Excel comments
  (`xl/commentsN.xml` + VML note shapes) are read and written; new notes use
  the author "Ledge"; existing authors are kept on edit. Comments move with
  rows and columns on insert/delete. Excel 365 threaded comments stay raw on
  save (not read, shown or edited). **Web build checked on 2026-12-15** in
  headless Chromium (21 checks: dialog, typing, save, reopen, edit, Escape,
  Cancel, delete, undo; screenshots viewed). **Desktop window and Excel round
  trip: not checked by hand.** Sizes: desktop 63.93 KB gzip JS (+1.23 KB lazy
  chunk), 5.86 KB gzip CSS; browser 61.42 KB gzip JS, 5.83 KB gzip CSS,
  engine 4617 kB — inside the 64 KB / 8 KB budget (only 0.07 KB JS headroom).

- **Input checks and dropdown lists (Phase 17).** Data > Input checks (lists and
  limits)… lists, adds, edits and removes the sheet's rules: list from a range
  or typed values, whole number, decimal, date, time, text length, custom
  formula, any value; hint and error alert (stop, warning, information). A list
  cell shows a ▼; click it or press Alt+Down; broken values get a red corner
  mark and the alert as a toast, never blocked. `dataValidation` is read and
  written; unknown rules, cross-sheet lists and `x14` checks stay as raw XML
  (not listed or marked). **Web build checked on 2026-12-15** in headless
  Chromium (dialog/list popup 47 checks; app flow 24 checks; screenshots
  viewed). **Desktop window and Excel round trip: not checked by hand.**
  Sizes: desktop 63.59 KB gzip JS (+1.23 KB lazy chunk), 5.81 KB gzip CSS;
  browser 61.12 KB gzip JS, 5.78 KB gzip CSS, engine 4589 kB — inside the
  64 KB / 8 KB budget (owner raised the JS cap from 60 KB for Phase 17).
  Fix on 2026-12-15: typing in the File name box of the Ledge file popup no
  longer edits a cell behind it (grid keys off while a text box has focus;
  Ledge popups stop non-Escape keys from the grid). Checked in headless
  Chromium with a stub folder call (32 checks); desktop window: not opened.

- **Version history is a list.** File > Version history… shows each saved copy
  with date, time and size, newest first. Click a row or use the arrow keys,
  then Restore or Save a copy…. **Desktop window: not opened yet** (the web
  build has no version history). The dialog was checked in headless Chromium
  on 2026-12-15 (23 checks, screenshot viewed). Sizes: desktop 59.75 KB gzip JS
  (+1.23 KB lazy chunk), 5.70 KB gzip CSS; browser 57.49 KB gzip JS, 5.67 KB
  gzip CSS — inside the 60 KB / 8 KB budget.

- **The "Save and lose parts?" box was out of date.** It still named input
  checks, pivot tables and Excel 365 comments, though Phase 12B keeps them.
  The window now asks only when the engine's `lossy` flag is true (false
  today), and the open note names those parts as kept. Sizes after this fix:
  desktop 59.75 KB gzip JS (+1.23 KB lazy chunk), 5.70 KB CSS; browser
  57.49 KB JS, 5.67 KB CSS. **Desktop window: not checked by hand.**

- **Filter and sort, done right (Phase 18).** Data > Filter… (▼ on each header:
  value ticks, text contains, greater or less than, top N; Clear Filter) and
  Data > Sort… (several keys, colour on top, custom list). The filter state is
  saved as `autoFilter`. **Web build checked on 2026-12-15** in headless
  Chromium (details in `docs/CHANGELOG.md`). **Desktop window and saving a
  filtered file to `.xlsx` from the UI: not checked yet.**
- **A quiet support link in Settings.** One line under the settings rows:
  "Free, offline, no ads. Buy me a coffee" → `https://ko-fi.com/chaoscodify`.
  Files: `src/core/settings.ts` (the link uses the existing
  `open_path_external` command; the web build shim opens a new tab) and
  `src/styles.css` (`.settings-support`).
  `npm run build` passes. **Web build checked on 2026-12-15:** in headless
  Chromium the link calls `window.open('https://ko-fi.com/chaoscodify',
  '_blank', 'noopener')`, opens a new tab, and the Ledge page stays put.
  **Desktop window: not clicked yet.** Check it by hand before release.
  Keep it one line; do not add popups, banners or more asks.

## Add next, in this order


1. **First real test pass on the owner's PC.** Hand-walk the Tauri window item
   by item, and run the 12-file Excel test set in
   `docs/PHASE-12B-INPLACE.md` to confirm Excel opens saved files with no
   repair prompt. This is still open and needs a human at the machine.
2. **Charts: bar, column, line, pie (Phase 15).** Drawn on the canvas; the
   workbook stays a normal `.xlsx`.
3. **Simple pivot table.** The README calls charts and pivot tables "the big
   two". Keep a safe save: pivot caches that came from Excel already survive.
4. **Small high-value items after the above:** named ranges, formula help
   popup while typing, F4 repeat last action. Done 2026-12-15: zoom 50–200%
   (Ctrl+wheel), F4 `$` toggle in a reference, unhide one row or column,
   Shift+click header selection, hidden rows/columns move on insert/delete.
5. **Browser build gaps:** version history and diff in the browser, media from
   a saved path, and small engine size with `wasm-opt`.
6. **Shipping:** run the existing GitHub workflows on a tag, add signing
   secrets, and confirm the `.msi`, `.exe` and Linux packages install.

## Rules (do not break)

- Budget: **≤ 64 KB gzip JS, ≤ 8 KB gzip CSS.** The owner raised the JS cap
  from 60 KB on 2026-12-15 for Phase 17. Last known (2026-12-16, after the
  fixes and log trim): 63.94 KB JS (+1.23 KB lazy chunk), 5.86 KB CSS in the
  desktop build; 61.43 KB JS, 5.83 KB CSS, 4617 kB engine in the browser
  build. Both builds minify with terser. Quote both numbers in the report.
  The desktop JS is only 0.06 KB under the cap: trim before the next JS
  change.
- One canvas for the grid. No framework, no icon pack, no web font.
- Offline first: no telemetry, no background network, no silent polling.
- Keep files Excel-compatible. A save must not drop parts it cannot write.
- Update `docs/CHANGELOG.md`, `docs/BUILD-PLAN.md`, `docs/ROADMAP.md` and
  `docs/FEEDBACK.md` when a feature lands.
- Run `npm run build` and `cd src-tauri && cargo test --quiet` (plus
  `cd web-core && cargo test --quiet` for engine changes). Say plainly what was
  not checked by hand.
