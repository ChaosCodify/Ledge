# PHASES 12–20 — the switch-over set

The plan up to Phase 11 is in `docs/BUILD-PLAN.md`. This file holds what is left
to make someone leave Excel and stay. Only the things people use every week.
Everything else goes on the later list at the end and is added as it goes.

Put an `x` in a sign-off box and I build that phase. The order is the build
order.

## The bar for this set

A person with an Excel file must be able to switch in one session:

1. Open the file. Nothing is lost and Excel shows no repair prompt.
2. Work the way they work now: same keys, same formulas, same look.
3. Save and send it. It still opens in Excel.
4. Show the numbers to someone who has no app: send one HTML file or a PDF.
5. No account, no wizard, no update popup, no install chain.

If a phase does not help one of those five, it does not belong in this set.

## The phases

| Phase | Feature | Size | Sign-off |
|-------|---------|------|----------|
| 12 | Nothing lost when you switch | L | [ ] |
| 13 | Formulas that read other sheets | M | [ ] |
| 14 | The 120 functions people use | L | [ ] |
| 15 | Charts: bar, column, line, pie | L | [ ] |
| 16 | Colour rules that show the point | M | [ ] |
| 17 | Dropdown lists and input checks | M | [ ] |
| 18 | Sort and filter, done right | M | [ ] |
| 19 | Report formatting | M | [ ] |
| 20 | Print, PDF and one HTML file | M | [ ] |

About three months of work, at day-job speed. Each phase ships on its own and
can be stopped. Sizes: M is about a week, L two to three weeks.

**Budget:** the screen code is at 54.0 kB gzip of the 60 kB limit. Logic goes in
Rust; JavaScript only draws and listens. If a phase cannot fit, I ask before the
limit moves.

---

## Phase 12 — Nothing lost when you switch — size L

The trust phase. Without it, nobody should switch.

Done in `src-tauri/src/io/keep_parts.rs`, with six new tests:

- [x] Keep the original archive on open, in Rust.
- [x] After a save, copy back what we do not edit: charts, the drawings that hold
      them, their pictures, comments with their VML, tables, and a macro
      (`vbaProject.bin`) for `.xlsm` files. Pivot caches are still dropped: they
      need workbook-level references that we cannot rebuild safely yet.
- [x] Repair `[Content_Types].xml` and every `.rels`, so Excel opens the result
      with no repair prompt.
- [x] Match parts to sheets by name first. A renamed sheet keeps its place and
      its parts, with a note that a chart may need its data range picked again.
      Parts of a deleted sheet are dropped.
- [x] The same merge runs in the browser build (`web-core`), so a save from the
      PWA keeps charts, comments and tables, and its `file_health` reports the
      real parts.
- [x] The file-health warning says what is kept, not what will be lost.
- [x] First run: the app opens a small sample sheet and says "File > Open, or
      drop an `.xlsx` here". No wizard, no tour. Built 2026-12-12 in
      `src/main.ts` (`maybeShowSample`): the sample has real formulas, is not
      marked unsaved, never comes back, and the same code runs in the browser
      build.
- [~] Open speed on a weak Windows 10 PC: a 10k-row file ready to type in
      under one second; a 50k-row file under three seconds. Measured on this
      machine in a release build:

      | File | Write | Read | Size |
      |------|-------|------|------|
      | 10k rows x 10 cols (100,000 cells) | 483 ms | **355 ms** | 525 kB |
      | 50k rows x 10 cols (500,000 cells) | 2.68 s | **2.12 s** | 2.6 MB |

      The 50k read is inside the three-second target. The window is still not
      timed, and this machine is not the weak Windows 10 PC. Run it by hand:
      `cargo test --release -- --ignored --nocapture`.
- [ ] Test set with real Excel files: a chart file, a comments file, a table
      file, a macro file, one with a conditional format. Each: open, edit one
      cell, save, reopen, and check the parts are back. The synthetic versions
      of these pass in Rust; the real files are not tried yet.
- [ ] Excel opens each saved file with no repair prompt (owner's PC).

Risk: a wrong link between parts makes Excel ask to repair. Keep the merge
behind a setting until the test set passes, and keep the backup copy.

## Phase 13 — Formulas that read other sheets — size M

- [ ] `Sheet2!A1`, `'My Sheet'!B2`, `Sheet2!A1:B4`, `$Sheet2!$A$1`.
- [ ] A quoted name with a space, a `''` apostrophe, or a `!` inside quotes.
- [ ] 3D range: `SUM(Sheet1:Sheet3!A1)`.
- [ ] A reference is a key of (sheet, row, col) everywhere in the engine.
- [ ] Rename a sheet: the formulas follow the new name.
- [ ] A missing sheet gives `#REF!`.
- [ ] Every error code: `#VALUE!`, `#DIV/0!`, `#NAME?`, `#REF!`, `#NUM!`,
      `#N/A`, `#NULL!`, `#CIRC!`.
- [ ] Recompute across sheets in the right order, with no stale value.
- [ ] Tests: parse, evaluate, order, rename, save and reopen.

## Phase 14 — The 120 functions people use — size L

Not 450. The 120 that show up in real sheets, each with a test, listed in
`docs/FUNCTIONS.md` with its limits.

- [ ] Text: `UPPER`, `LOWER`, `PROPER`, `TRIM`, `LEFT`, `RIGHT`, `MID`, `LEN`,
      `SUBSTITUTE`, `TEXTJOIN`, `FIND`, `SEARCH`, `REPT`, `TEXT`.
- [ ] Maths: `SUM`, `SUMIF`, `SUMIFS`, `SUMPRODUCT`, `ROUND` family, `MOD`,
      `ABS`, `POWER`, `SQRT`, `SUBTOTAL`, `AGGREGATE`, `PRODUCT`.
- [ ] Statistics: `AVERAGE`, `AVERAGEIF(s)`, `COUNT` family, `MEDIAN`, `MODE`,
      `STDEV`, `LARGE`, `SMALL`, `RANK`, `PERCENTILE`, `MAXIFS`, `MINIFS`.
- [ ] Lookup: `VLOOKUP`, `HLOOKUP`, `INDEX`, `MATCH`, `XLOOKUP`, `IFERROR`,
      `IFNA`.
- [ ] Logic: `IF`, `IFS`, `AND`, `OR`, `NOT`, `SWITCH`, `LET`.
- [ ] Date and time: `TODAY`, `NOW`, `DATE`, `TIME`, `DAYS`, `DATEDIF`,
      `EOMONTH`, `EDATE`, `WEEKNUM`, `WORKDAY`, `NETWORKDAYS`, `YEARFRAC`.
- [ ] Money: `PMT`, `FV`, `PV`, `RATE`, `NPER`, `IPMT`, `PPMT`, `NPV`, `IRR`.
- [ ] "Why is my number wrong" helpers: `ISBLANK`, `ISNUMBER`, `ISTEXT`,
      `ISERROR`, `ISNA`, `TYPE`.
- [ ] Compatibility aliases, so an old file calculates: `CONCATENATE`,
      `STDEV`, `VARP`, `CEILING`, `FLOOR`.
- [ ] `docs/FUNCTIONS.md` says what is missing from Excel, in one short list.

## Phase 15 — Charts: bar, column, line, pie — size L

Four types, done well. No 3D, no scatter, no combo.

- [ ] Data range, title, axis labels, legend on or off, one colour set.
- [ ] Insert > Chart with the selection as the default range.
- [ ] Move by drag, resize from a corner, delete when picked.
- [ ] Redraw only when the data behind the chart changes.
- [ ] Saved in `report.ledger.json` first; real `chart*.xml` after Phase 12.
- [ ] Print and HTML export show the chart.
- [ ] Tests in Rust for ticks, scaling and pie angles.

## Phase 16 — Colour rules that show the point — size M

- [ ] Rules: greater than, less than, between, equal, text contains, blank,
      formula is true.
- [ ] Top and bottom N.
- [ ] Two-colour scale and data bars.
- [ ] Format > Colour rules: list, add, edit, remove, clear the sheet.
- [ ] Read and write `conditionalFormatting` in the sheet XML.
- [ ] Keep the user's own fill on top of the rule colour.
- [ ] Tests in Rust for rule match and priority.

## Phase 17 — Dropdown lists and input checks — size M

- [ ] A list from a range, or from typed values.
- [ ] A cell with a list shows a small arrow; the list opens in a themed popup
      and works with the keyboard.
- [ ] Whole number, decimal and date range checks.
- [ ] Input hint and error alert (stop, warning, information).
- [ ] Read and write `dataValidation`.
- [ ] A value that breaks a rule is marked, never blocked, so an import never
      looks broken.
- [ ] Tests in Rust for each rule type.

## Phase 18 — Sort and filter, done right — size M

- [ ] Sort with two or more keys, each with a direction.
- [ ] Sort by cell colour; custom lists.
- [ ] Filter dropdown on each header: value list with ticks, contains, greater
      and less than, top 10.
- [ ] Clear Filter brings every row back. Rows hide, they are not deleted.
- [ ] Sort moves formulas with their rows and rewrites the references that
      point into the range (the known Phase 4 bug).
- [ ] Filter state saved with the file.
- [ ] Tests in Rust for the rule engine and the reference rewrite.

## Phase 19 — Report formatting — size M

What a printed report needs.

- [ ] Border picker: each side, three weights, any colour.
- [ ] A short cell-style list: Good, Bad, Neutral, Title, Heading 1–3, Total.
- [ ] Font family, strikethrough, superscript, subscript.
- [ ] Indent and shrink to fit.
- [ ] Custom number format dialog with a live example.
- [ ] Read and write each of these.
- [ ] Tests in Rust for the format reader and writer.

## Phase 20 — Print, PDF and one HTML file — size M

The sharing answer. No server, no account, no live editing.

- [ ] Print area and print titles (repeating header row).
- [ ] Page setup: size, orientation, margins, scale, gridlines, headings.
- [ ] Header and footer with page numbers.
- [ ] Direct PDF export.
- [ ] One HTML file per sheet: values, formats, colours, borders, column widths
      merged cells, and charts as pictures. Opens in any browser, works offline,
      no script needed to read it.
- [ ] Export dialog: pick the sheet, or all sheets in one file, and the file name.
- [ ] CSV export with a delimiter and quote option; CSV import with a picker.
- [ ] Tests in Rust for the page break maths and the HTML writer.

### Sharing, decided

- **One HTML file is the share.** Send it by mail or chat. The other person
  opens it in a browser, on any machine, with no app.
- **PDF is the share for print.** Same reason.
- **Live co-editing over a LAN or WLAN is not planned** (owner, 2026-12-12).
  It needs a server, a port, discovery and conflict handling, and it is not what
  people are missing. The offline answer is already here: version history,
  workbook diff, and a backup copy on each save.
- **Two people, one shared folder:** works today, with one rule shown in the app
  when a file changed on disk since it was opened: "someone else saved this
  file". The choice is reload or save over. Do not promise more than that.

---

## Later — logged, not scheduled

Added as it goes, in this rough order:

1. Excel tables (banded rows, `Table1[Price]`).
2. Pivot table, basic (rows, columns, sum and count).
3. Flash Fill, and a better Text to Columns.
4. Array results that spill (`SORT`, `UNIQUE`, `FILTER`).
5. Named ranges.
6. Hyperlinks in a cell, and floating pictures.
7. Read and write Excel comments.
8. Sheet protection and read-only files.
9. Row and column grouping.
10. Formula help: insert function, autocomplete, trace precedents.
11. More charts: area, scatter, combo, sparklines.
12. More colour rules: icon sets, three-colour scale.
13. Several files open at once, as tabs.
14. Sheets-only extras: `QUERY`, and opt-in live web data.
15. The rest of the functions, up to about 250.

## Not planned, and why

| Item | Why |
|------|-----|
| Live co-editing on a LAN or WLAN | Needs a server, discovery and conflict handling. Share a file or an HTML export instead (owner decision, 2026-12-12) |
| Cloud sharing, share links, @mentions | Needs a server and an account. The offline answer is the HTML file |
| A VBA runtime | Runs code that can reach the disk. `=JS()` cells are our answer |
| 3D maps, SmartArt, add-ins, COM | Effort with no gain for the target user |
| A 1:1 copy of every Excel dialog | We want the work done, not the furniture |

## Definition of done, each phase

- `npm run build` and `npx tsc --noEmit` pass.
- `cargo test` passes in `src-tauri` and in `web-core`.
- New logic has a Rust test where it can have one.
- The phase's own list is walked once in the desktop app.
- `docs/ROADMAP.md`, `docs/FEEDBACK.md` and `docs/CHANGELOG.md` are updated.
- The budget line in `docs/BUILD-PLAN.md` is updated. JavaScript stays under the
  agreed cap; CSS under 8 kB.
- A `.xlsx` saved by the phase still opens in Excel with no repair prompt.
- The web build still opens, edits and saves with the network off.
