# ROADMAP

> The active build order, the open bug list and the extra-feature sign-off list
> live in `docs/BUILD-PLAN.md`. This file keeps the long-term goal and phases.

## North Star Goal

> I want to build an app that lets anyone work on spreadsheets fully offline and
> `.xlsx`-compatible, to solve **not being able to edit/read real spreadsheet files
> without a heavyweight, online, telemetry-heavy app** for privacy-focused and
> offline users.

## Network policy

Online is allowed, but it is never needed and never forced. A file opens, edits
and saves with the network off. No telemetry, no analytics, no silent polling and
no background traffic. A network feature runs only when the user asks, and says
what it will send first. Keep other people's bandwidth in mind.

## Mindset

- Solve a real problem, not chase features.
- Ship **SLC (Simple, Lovable, Complete)** before "everything."
- Every feature passes **Frequency × Feasibility × Impact** before building.
- Log first, debug second. The debug shell is the app's nervous system.
- No telemetry, no analytics, no phone-home — ever.

## v1 = SLC (Simple, Lovable, Complete)

The bar for shipping v1:

- [x] Local-first, no accounts, no network
- [x] Open + save `.xlsx` (with basic formatting preserved)
- [x] Edit raw values and formulas
- [x] The ~27 core functions work and recompute correctly
- [x] Undo / Redo
- [ ] Actually feels fast and responsive at 10k+ rows
- [ ] Keyboard navigation matches spreadsheet conventions
- [ ] Ship signed installers for Windows + Linux

## Build Phases

### Phase 1 — Mindset & Foundation ✔
- [x] Framework-agnostic logger + Toast/Shell debug UI
- [x] Tauri v2 scaffold, virtualized canvas grid
- [x] Cell selection + editing
- [x] `.xlsx` round-trip (umya-spreadsheet + calamine fallback)
- [x] Formula tokenizer/parser + dependency graph + 38 functions
- [x] Undo/redo stack

### Phase 2 — Core UX
- [x] Keyboard navigation (arrows, Tab, F2, Ctrl+arrow/Ctrl+Home/End)
- [x] Page Up / Page Down, scrollbars, Shift+Arrow range selection
- [x] Freeze panes (now saved in the file)
- [x] Column / row resize (now per sheet, saved in the file)
- [x] Sheet rename, delete and drag-reorder
- [x] Insert/delete rows and columns, merged cells, paste special
- [x] Delta updates and cached pixel math for speed
- [x] Number format display fidelity (dates, thousands, percents)
- [x] Copy/paste with formatted values
- [x] Drag-fill (autofill handle)
- [x] Format / clear / delete the whole selection, not only the active cell
- [x] Click a column or row header to select it (Ctrl+A = used range)

### Phase 3 — Full .xlsx Parity (the long tail)
Features ranked by Frequency × Feasibility × Impact. Do NOT build one-off
special cases — each must be broadly useful.

- [x] Find & Replace (Ctrl+F)
- [x] Colour rules (conditional formatting, Phase 16): cell rules, top and
      bottom N, two-colour scale and data bars; read and write, from the
      Format menu (2026-12-15)
- [x] Sort (Data menu): one key column A→Z / Z→A, or Sort… with up to five
      keys, colour on top or a custom list (Phase 18, 2026-12-15); a moved
      formula shifts its relative row references with its row
- [x] Filter (Data menu, Phase 18, 2026-12-15): ▼ on each header, tick
      values, text contains, greater or less than, top N; rows hide, Clear
      Filter brings them back, state saved in the file as `autoFilter`
- [x] Text to Columns (comma, tab, semicolon, space)
- [x] More functions: 29 added in Phase 5, plus `TEXT()` formatting
- [x] Cell comments / notes (2026-12-15): Insert > Comment on this cell…,
      amber corner dot, read and write classic comments; threaded comments
      stay raw
- [x] Data validation (Phase 17, 2026-12-15): lists from a range or typed
      values with a ▼ popup, whole/decimal/date/time/text-length/custom checks,
      hint and error alert; read and write `dataValidation`
- [x] Unhide one row or column inside the selection, and F4 flips `$` locks in
      a reference while editing (2026-12-15); Shift+click headers extend the
      selection and hidden rows/columns shift on insert/delete (2026-12-16)
- [x] Right-click a row or column header for Insert, Delete, Hide and Unhide
      rows or columns (2026-12-16)
- [x] Multiple sheets persisted + styled
- [x] Freeze header row quick-toggle

### Phase 4 — Landing + Distribution
- [ ] Real landing page (copy written when the app is done)
- [ ] GitHub CI builds signed `.msi` / `.AppImage` on tag push
- [ ] Releases page + changelog

## Fast Iteration (Frequency × Feasibility × Impact)

1. List candidate features.
2. Score each 1–3 on Frequency, Feasibility, Impact.
3. Build the highest (F × Feasibility × Impact) first.
4. Ship small, feedback quickly, repeat.

### Phase 5 — Beyond Excel (our own features)
Things a cloud spreadsheet will not let you do. Legal, and kept inside our
own file format story.

- [x] Embedded media: drop an image into a cell, or a `.webm` / `.mp4` that
      plays in a panel on double-click (2026-12-12)
- [x] HTML widget cells: a sandboxed panel on a cell that can run a canvas app
      (2026-12-12)
- [ ] Keep `.xlsx` valid: media rides along as a sidecar folder or a custom xlsx part,
      so Excel still opens the numbers and ignores the extras
- [x] Notes, self-check and linked data files travel next to the file
      (`report.ledger.json`), so the workbook itself stays a normal `.xlsx`
      (2026-12-12)
- [x] Media, widgets and JavaScript cells are recorded in the same sidecar file
      as paths and snippets, so the workbook keeps no extra parts

## Web version (first version done, 2026-12-12)

A hosted page that runs the same engine in the browser. Nothing leaves the machine.
Done: `web-core/` holds the same model, formulas and xlsx code and compiles to
WebAssembly (umya-spreadsheet does build for wasm32, with a getrandom stand-in);
the reader and writer take bytes as well as paths; `src/web/` holds the stand-ins
for `invoke`, the window, drag and drop and files; `npm run build:web` writes
`dist-web`; a manifest, a service worker and icons make it installable and
usable offline. Autosave goes to IndexedDB. Guide: `docs/WEB.md`.
Still open: version history and the diff in the browser, media from a saved
path, and shaving the 4 MB engine with `wasm-opt`.

## Phases 12–20 — the switch-over set (planned 2026-12-12)

Only what people use every week, so someone can leave Excel in one session.
Checklists, sizes and sign-off boxes live in `docs/PHASE-12.md`.

- [~] 12 — Nothing lost when you switch: keep charts, comments, tables and
      macros on save, plus a first run that needs no wizard. Built: the part
      merge, the three-way save question and the first-run sample. Open: the
      real-file test set and the Excel no-repair check on the owner's PC
- [x] 13 — Formulas that read other sheets (`Sheet2!A1`, quoted names, 3D
      ranges, rename follows, all error codes; `#NULL!` has no formula producer
      yet, see `docs/PHASE-12.md`) — done 2026-12-15
- [ ] 14 — The 120 functions people use, listed in `docs/FUNCTIONS.md`
- [ ] 15 — Charts: bar, column, line, pie
- [x] 16 — Colour rules (conditional formatting) — done 2026-12-15
- [ ] 17 — Dropdown lists and input checks
- [x] 18 — Sort and filter, done right (multi-key, rules, no lost references)
      — done 2026-12-15
- [ ] 19 — Report formatting: borders, styles, number formats
- [ ] 20 — Print, PDF and one HTML file per sheet

Everything else is on a "later" list in the same file and is added as it goes:
tables, pivot, Flash Fill, spill, named ranges, pictures, comments, protection,
grouping, formula help, more charts and more functions (up to about 250).

## Non-Goals (for now)
- Cloud sync, accounts and real-time sharing (they need a server)
- Live co-editing over a LAN or WLAN (owner decision, 2026-12-12). Share a file
  or the one-file HTML export instead
- Cloud AI as a core feature
- Live web data: GOOGLEFINANCE, IMPORTHTML / IMPORTXML, WEBSERVICE
- Running VBA. Keep the macro bytes; `=JS()` is our answer.
- Full chart parity. Bar, line and pie only.
- 100% calculation parity. Aim at the ~150 functions people use, and say so.
- Mobile (after desktop is stable)

Charts, pivot tables and the other review ideas are no longer out of scope: they
are candidates in `docs/BUILD-PLAN.md` with a sign-off box each.