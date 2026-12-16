# Your check list (things only you can do)

I test the code, the builds and the browser version. Two things need your
computer: the Ledge desktop window, and Excel. Tick a box when it passes.
If something fails, write what file and what you saw.

Use copies of your files, not your only copy.

## First: get the new desktop app

The desktop app you tested on 2026-12-16 was an old build: its log still had
the removed "Set cell" lines, and it did not have F4. Build it again before
you test the desktop window:

```
npm run tauri build
```

Then open the new `src-tauri/target/release/ledge.exe` (or run
`npm run tauri dev`). The Ledge desktop app is the Ledge program window on
your computer. The browser version is not the same thing.

## Part 1 — Try the desktop app (about 15 minutes)

- [ ] Open the NEW Ledge desktop app.
- [ ] Open a spreadsheet file (a copy).
- [ ] Type a number in a cell, press Enter, and save with Ctrl+S.
- [ ] File > Save a copy…: type a new file name in the File name box.
      Good: the letters go in the box, and the cells behind do not change.
- [ ] Close Ledge. Open the file in Excel.
      Good: Excel opens it with no problem message.
- [ ] File > Version history…
      Good: a list of saved copies shows date, time and size. Click a row,
      use the up and down arrow keys, then click Save a copy… and open the
      copy. Then click Restore on an older copy and confirm. The file goes
      back to that copy.
- [ ] Settings: click the "Buy me a coffee" line.
      Good: a web page opens in your browser. Ledge stays open.
- [ ] Data > Filter…: click the small arrow (▼) on a column heading. Tick or
      clear values. Rows hide. Data > Clear Filter brings them back. Save,
      close, and open the file again in Ledge.
      Good: the filter is still there.
- [ ] Data > Sort…: sort by two columns.
      Good: the rows are in the right order.
- [ ] Format > Colour rules: add one rule, save, and open the file again.
      Good: the rule is still listed and the cells are still coloured.
- [ ] Data > Input checks (lists and limits)…: add a rule on a few cells (for
      example a list "Yes,No" with a hint). Save. Pick one of those cells.
      Good: the cell shows a small ▼, the hint shows under it, and clicking ▼
      or pressing Alt+Down opens the list. Type a value that breaks the rule.
      Good: the value stays, a red corner marks the cell, and the error alert
      shows at the top right. Then remove all rules and save; the marks go.
- [ ] Open a file that has input checks (for example file 2 or 3 from Part 2),
      change one number, save, and open it in Excel.
      Good: Excel opens it with no problem message and the checks still work.

## Part 2 — The 12 Excel files (about 1 hour, needs Excel)

This check shows that Ledge does not damage files made in Excel.

1. In Excel, make 12 small files (list below). Keep them in one folder.
2. Copy the whole folder. Use the copies for the test.
3. For each file: open the copy in Ledge. Change one number. Save. Close.
4. Open the copy in Excel.
   Good: Excel opens it with no message about a problem, and the special
   part is still there (colour rule, list, chart, and so on).

If Ledge asks "Save and lose parts?" (for example, "This file has 4 data
validations"): that means the file has a part Ledge cannot write back.
Ledge now saves input checks (dropdown lists and number limits), charts,
pivot tables and comments, so you should not see this box for files 2 and 3
any more. If you do see it, click **Save a copy…** to keep your edit and leave
the original as it was, and tell me the exact words and the file number.

Tick each file that passes:

- [ ] 1. Budget with 3 colour rules (colour by value)
- [ ] 2. Stock list with a dropdown list that reads a group of cells
- [ ] 3. Timesheet with a typed dropdown list (A,B,C) and a number limit
- [ ] 4. Sales file with a bar chart
- [ ] 5. Sales file with a pivot table over 5,000 rows
- [ ] 6. Sheet with 3 comments (Excel 365 reply style)
- [ ] 7. Protected sheet with 2 cells you can still edit
- [ ] 8. File with a filter turned on and saved
- [ ] 9. File with web links and hidden green-triangle warnings
- [ ] 10. Macro file (.xlsm). The macro must still be in the file. Ledge
       does not run it.
- [ ] 11. Big file with 50,000 rows (also check that it opens fast)
- [ ] 12. File with a coloured tab and a newer Excel feature

## Part 3 — Tell me the result

- Tell me "works" or "broken" for each box.
- For a broken box, say the file number and what you saw.
- Then I fix what is broken, or report what is still open.

The full technical record of Part 2 is in `docs/PHASE-12B-INPLACE.md`
(section 4).

## Part 4 — New: cell comments (5 minutes)

- [ ] 1. Click a cell. Open Insert > Comment on this cell…. Type a note. Click
       Save. A small amber dot shows in the corner of the cell.
- [ ] 2. Open Insert > Comment on this cell… again. The note is there. Change
       the text and click Save.
- [ ] 3. Open the dialog again and click Delete. The dot goes away.
- [ ] 4. Save the file. Open it in Excel. The note is still on the cell. Excel
       calls these "Notes".
- [ ] 5. Open a file made in Excel with classic notes (not the Excel 365
       reply style). Ledge shows the amber dot; open Insert > Comment… on the
       cell to read the note. Change a number, save, open in Excel: the note
       is still there.

## Part 5 — New: unhide rows and columns, and F4 (5 minutes)

Use the new desktop app (see "First" above). The browser version works too.

F4:

- [ ] Click a cell and press F2. Type =A1+B2. Move the caret to just after A1
      (press Left three times). Press F4 four times.
      Good: you see =$A$1+B2, then =A$1+B2, then =$A1+B2, then =A1+B2.
      Press Escape.
- [ ] Press F2 again. Type =SUM(A1:B2). Move the caret to just before ).
      Press F4 four times.
      Good: you see =SUM(A1:$B$2), then =SUM(A1:B$2), then =SUM(A1:$B2),
      then =SUM(A1:B2). Press Escape.
- [ ] Press F2. Type =A1. Press F4 once (= $A$1). Press Enter. Press Ctrl+Z.
      Good: the cell goes back to what it was before.

Unhide rows:

- [ ] Hide rows 2 to 4. Click where row 2 was.
      Good: you land on row 5.
- [ ] Click row 1, hold Shift and click row 5. Sheet > Unhide Rows.
      Good: the status bar says "Showed 3 rows", and clicking row 2 works.
- [ ] Hide rows 2–3 and row 5. Click row 1, hold Shift and click row 4.
      Sheet > Unhide Rows.
      Good: the status bar says "Showed 2 rows", and row 5 stays hidden.
- [ ] Data > Filter…, make a filter that hides some rows (for example put the
      cursor in a table, Data > Filter…, click the small ▼ on a column heading,
      choose "Text contains", type a word, click OK). Hide one row by hand.
      Click row 1, hold Shift and click the last row you want to include, then
      Sheet > Unhide Rows.
      Good: only the row you hid by hand comes back. Data > Clear Filter
      brings the filter rows back.

Insert/delete with a hidden row:

- [ ] Hide row 3. Click A1. Sheet > Insert Row(s) Above.
      Good: row 1 to 2 are the old rows 1 to 2, row 3 is now visible, and
      row 4 is the hidden row. Row numbers read 1, 2, 3, 5, 6.
- [ ] Click A1. Sheet > Delete Row(s).
      Good: the hidden row is row 3 again.
- [ ] Hide column C. Click A1. Sheet > Insert Column(s) Left.
      Good: the hidden column is now column D (column headings read A, B, C,
      E, F).
