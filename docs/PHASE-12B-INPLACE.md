# Phase 12B — a save that keeps every part: the cost

> Status 2026-12-14: **built.** The owner said "do it all", so both roads are in:
> the block carry (Option A), the whole-part carry for pivot tables and threaded
> comments, and the in-place cell patch (Option B) as the first road a save
> tries. Tests: `cargo test` in `src-tauri` (77 pass, 2 ignored) and in
> `web-core` (62 pass, 2 ignored).
>
> Still open: **section 4, the 12 files made in Excel.** Until they run on the
> owner's PC, "Excel opens the saved file with no repair box" is unverified.
> The day estimates below are kept as the record of the plan. They are guesses.
>
> What the build does not do: it cannot make or edit a colour rule, an input
> check or a pivot table. It keeps the ones a file already holds.

## 1. What a save drops today

`src-tauri/src/io/file_health.rs` counts four types and `lossy()` names them:

| Part | Where it lives | Why it goes |
|---|---|---|
| Colour rules (conditional formatting) | inside `xl/worksheets/sheetN.xml` | `xlsx_writer.rs` builds a new sheet XML from our model, and the model has no such field |
| Input checks (data validation) | inside the sheet XML | same |
| Pivot tables | `xl/pivotTables/`, `xl/pivotCache/` | `keep_parts.rs` does not carry them |
| Threaded comments (Excel 365) | `xl/threadedComments/`, `xl/persons/` | `keep_parts.rs` does not carry them |

Reading `xlsx_writer.rs` (164 lines) and `model/sheet.rs` shows **eight more
parts** that the rebuild also drops, and that the file-health note does **not**
name yet:

1. `sheetProtection` (a protected sheet)
2. `autoFilter` (a filter left switched on in the file)
3. `hyperlinks` (a link typed in a cell)
4. `extLst` (newer Excel features)
5. `ignoredErrors` (the green triangles Excel hides)
6. `sheetPr` (tab colour, outline settings)
7. `sheetFormatPr` default row height
8. custom `cols` formats (`numFmt` on a whole column)

The model holds only: name, cells, row heights, column widths, max row/col,
freeze, merged, row breaks. Nothing else.

So the real count is **12 part types lost**, not 4.

## 2. Two ways to fix it

### Option A — carry the blocks (rebuild, then put blocks back)

Keep the current rebuild. Then copy the dropped blocks back into the saved
sheet XML **at the schema place they belong**, and copy the missing zip parts.

The order is fixed by the OOXML schema (checked against ECMA-376 and the
`datypic.com` schema listing):

```
sheetPr, dimension, sheetViews, sheetFormatPr, cols, sheetData, sheetCalcPr,
sheetProtection, protectedRanges, scenarios, autoFilter, sortState,
dataConsolidate, customSheetViews, mergeCells, phoneticPr,
conditionalFormatting, dataValidations, hyperlinks, printOptions, pageMargins,
pageSetup, headerFooter, rowBreaks, colBreaks, customProperties, cellWatches,
ignoredErrors, smartTags, drawing, legacyDrawing, legacyDrawingHF, picture,
oleObjects, controls, webPublishItems, tableParts, extLst
```

A wrong place makes Excel show "We found a problem with some content". This is
a known failure of other writers (exceljs issue 3120).

### Option B — edit the original file in place

Never rebuild the sheet XML. Keep the opened archive. Replace only the `<f>`
and `<v>` of the cells that changed, append new `xf` records to the **original**
`styles.xml`, write new text as `inlineStr`, drop `calcChain.xml`, fix
`dimension`. Every byte we do not touch stays byte for byte.

This keeps all 12 parts, plus any part we have not thought of, because we never
write them.

## 3. Work items and cost

Estimates are days of work by me. **Guessed, not measured.**

| # | Item | Option A | Option B |
|---|---|---|---|
| 1 | Rule table of the schema order + insert helper (reuse `keep_parts` helpers) | 1 | 1 |
| 2 | Carry `conditionalFormatting` blocks, shift `sqref` on row/col insert | 2–3 | 1 |
| 3 | Carry `dataValidations`, shift `sqref` | 1–2 | 1 |
| 4 | Carry pivot parts + rels + content types | 1–2 | 0 |
| 5 | Carry threaded comments + `persons` parts | 1 | 0 |
| 6 | Carry the other 8 parts listed above | 2–3 | 0.5 |
| 7 | Cell patcher: find cell, keep `s=`/`t=`/`cm=`/`vm=`, replace `<f>`/`<v>` | 0 | 4–6 |
| 8 | Append `xf` to the original styles on a format change | 0 | 2–3 |
| 9 | Structural edits (insert/delete rows, sort, merge) in the patcher | 0 | 4–6 |
| 10 | Fall back to the rebuild when a patch cannot be done, and say so | 0.5 | 1 |
| 11 | Test set (section 4) + unit tests | 2–3 | 3–4 |
| 12 | File health: name all 12 types, and re-check after a save | 1 | 1 |
| **Total** | | **11–16 days** | **17–23 days** |

Option B as a **fallback only** for files that hold parts we cannot model:
item 7 + 8 + 11 + 10 only, about **9–13 days**, and the rebuild stays the fast
path for our own files.

**Zero kB of JavaScript.** All of this is Rust. The 64 kB frontend budget does
not move.

## 4. The test set

There are **no `.xlsx` test files in this folder today** (checked). They must
be made. Two kinds:

**Made by code** (no Excel needed, runs in CI):
`keep_parts.rs` already builds valid zip skeletons in tests. Add a test per
part type. Names: `a_file_with_colour_rules_keeps_them`,
`a_file_with_input_checks_keeps_them`, `a_file_with_a_pivot_keeps_it`,
`a_file_with_threaded_comments_keeps_them`,
`a_file_with_a_protected_sheet_keeps_it`,
`a_file_with_a_hyperlink_keeps_it`, `a_file_with_a_tab_colour_keeps_it`,
`an_edit_keeps_the_rules_of_its_sheet`, `a_plain_file_is_still_byte_equal`.

**Made in Excel, by the owner** (needs your PC, 12 files, about one hour):

1. budget with 3 colour rules (greater than, between, formula)
2. stock list with a dropdown list from a range
3. timesheet with a dropdown typed as `"A,B,C"` and a number range check
4. sales file with a bar chart
5. sales file with a pivot table over 5,000 rows
6. shared sheet with 3 threaded comments
7. protected sheet with 2 unlocked cells
8. file with a filter switched on and saved
9. file with hyperlinks and green-triangle ignores
10. `.xlsm` with a macro
11. 50k-row file, for speed
12. a file with a tab colour and an `extLst` entry

The check for every one: open in Ledge, change one number, save, open **in
Excel**. Pass: no repair box, the parts are still there. Fail: the repair box,
or a missing rule.

## 5. Risks

1. **A corrupt save.** Kind B touches XML by hand. One wrong byte and the file
   will not open. The old file is copied to `backups/` first, and that is the
   only safety net today.
2. **Shape-shifting references.** A colour rule says `sqref="A1:A20"`. Insert
   a row and the range must move, or the rule colours the wrong cells. This is
   the quiet failure, and the worst one.
3. **Styles.** Kind B keeps the original `styles.xml`. Rules point at style
   ids inside the *original* file. Any mismatch shows wrong colours, not an
   error.
4. **The estimate.** 17–23 days is my guess. A hand-built XML editor has a long
   tail: namespaces, `xml:space`, 500 MB of entities, one cell that Excel
   writes in a way the spec does not describe.
5. **No human eye.** Until the 12 files are opened in Excel on your PC, every
   "kept" claim is unproven.

## 6. What I recommend

**Option A now, item 7 (fallback) after the walk-through.** Reason: A closes 8
of the 12 gaps in about two weeks, with the rebuild still doing the work, so
the risk stays small. B removes the whole class of loss, but it is a second
writer with a long tail, and it should come after a hand walk of the window.

**Order:** item 1 → 2 → 3 → 11 → 4 → 5 → 6, then stop and count.

## 7. What you sign

Mark one line:

- [x] Option A (11–16 days, low risk, 8 of 12 gaps closed)
- [x] Option A + fallback patch (20–29 days)
- [x] Option B (17–23 days, high risk, all 12 gaps closed)
- [ ] None now: keep the warning and build features (Phases 13–20)
