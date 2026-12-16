# Your check list for Ledge

I test the code, the builds and the browser version. Two things need your
computer: the Ledge desktop window, and Excel. Tick a box when a step passes.
If a step fails, write the box number, what you clicked, and what you saw.

Use copies of your files, not your only copy.

## Words I use in this list

- **Left-click**: press the left mouse button once and let go. Most clicks are
  left-clicks. When I say "click", I mean left-click.
- **Right-click**: press the right mouse button once and let go. A small menu
  opens near the mouse. Excel uses right-click the same way.
- **Row header**: the grey strip on the left side of the grid. It has the
  numbers 1, 2, 3, and so on.
- **Column header**: the grey strip at the top of the grid. It has the letters
  A, B, C, and so on.
- **Status bar**: the thin grey strip at the very bottom of the Ledge window.
  Short messages show on its left side, for example "Hid 1 row".
- **Formula bar**: the long white box above the grid. It shows the text of the
  cell you clicked.
- **Caret**: the small blinking line in text. It shows where the next letter
  goes.
- **Shift+click**: hold the Shift key down, click with the left button, then
  let go of Shift.
- **Ctrl+S**: hold Ctrl down, press S, then let go of both keys.
- **F2** and **F4**: keys on the top row of the keyboard. Press F2 once to type
  inside the cell you clicked.

## First: get the new Ledge desktop window

The desktop app is the Ledge program window on your computer. A web page in
the browser is not the same thing.

The right-click menu for row and column headers is new on 2026-12-16. Build
the desktop app again so you can test it:

1. Close any open Ledge window: click the X at the top right of the Ledge
   window.
2. Press the Windows key on the keyboard (left of the space bar). Type `cmd`
   and press Enter. A black window opens.
3. Type this line exactly, then press Enter:

```
cd /d "J:\Project Prompts\Not Excel"
```

4. Type this line exactly, then press Enter:

```
npm run tauri -- build --no-bundle
```

Wait about 1 to 2 minutes. Good: the last line says
`Built application at: ...ledge.exe`. If it says `Access is denied` or
`failed to remove file`, a Ledge window is still open. Close it and run step 4
again.
5. Open File Explorer. Go to the folder
`J:\Project Prompts\Not Excel\src-tauri\target\release`. Double-click
`ledge.exe`. A new Ledge window opens.
6. Do not use an old shortcut to open Ledge. Open the file in step 5.

## Part 1 — Try the desktop window (about 15 minutes)

In this part, "the File menu" means the word **File** at the top left of the
Ledge window. Click the word File once, then click the line you need in the
list that drops down.

- [ ] **1. Open a file.** Click File, then click `Open…`. A file box opens.
      Click a folder name in the big list two times to go into it, or type
      the folder path in the long box at the top and press Enter. Click your
      file name once. Click the `Open` button at the bottom right. Good: the
      cells of your file show in the grid.
- [ ] **2. Type and save.** Click a cell with a number. Type `123`. Press
      Enter. Press Ctrl+S. Good: the window title no longer starts with `*`.
- [ ] **3. Save as a new file.** Click File, then click `Save as .xlsx…`. A
      file box opens. Click the `File name` box near the bottom. Type a new
      name. Click `Save` at the bottom right. Good: the letters go in the box,
      and the cells behind the box do not change.
- [ ] **4. Open in Excel.** Close Ledge: click the X at the top right. Open
      the new file in Excel. Good: Excel opens it with no question about a
      problem.
- [ ] **5. Version history.** Open the file in Ledge again (step 1). Save it
      once (Ctrl+S). Click File, then click `Version history…`. A box opens
      with a list of saved copies: each line has a date, a time and a size.
      Click the second line in the list, press the down arrow key once, then
      click `Save a copy…` at the bottom right. A file box opens: type a new
      name and click `Save`. Open that copy in Ledge. Good: it opens. Then
      open `Version history…` again, click an older copy in the list, click
      `Restore`, and click `Restore` again if Ledge asks. Good: the file goes
      back to that copy.
- [ ] **6. Support link.** Click File, then click `Settings…`. A box opens.
      Scroll down if you need to. Click the line `Free, offline, no ads. Buy
      me a coffee`. Good: a web page opens in your browser, and the Ledge
      window stays open. Close the browser tab to go back.
- [ ] **7. Filter.** Click one cell in your table (for example cell A4).
      Click `Data` at the top, then click `Filter… (arrows on the header
      row)`. Small black triangles (▼) show at the right edge of the heading
      cells. Click one triangle. A small box opens with the column letter in
      its title. Click the first drop-down list in that box and click `Text
      contains`. Type a word from your column in the box under it. Click
      `OK`. Good: rows that do not have that word hide, and the status bar
      says `Filter: N rows hidden`. Click `Data`, then `Clear Filter`. Good:
      the hidden rows come back. Save (Ctrl+S), close Ledge, open the file in
      Ledge again. Good: the filter triangles are still there.
- [ ] **8. Sort.** Select the cells you want to sort: click the top-left cell
      of the table, hold Shift, click the bottom-right cell of the table, let
      go of Shift. Click `Data`, then click `Sort… (several keys)`. A box
      opens. In the first line, pick a column in the first drop-down list and
      pick `A to Z` in the second list. Click `Add key` and pick a second
      column in the new line. Click the `Sort` button at the bottom right.
      Good: the rows are in the right order.
- [ ] **9. Colour rules.** Click one cell in your table. Click `Format`, then
      click `Colour rules…`. A box opens. Click `Add rule…`. In the box `Apply
      to`, leave the cell range as it is. In the list `Rule type`, click `Cell
      value is greater than`. In the `Compare with` box, type `10`. Click the
      tick box next to `Fill` if it has no tick, then click the colour box
      next to `Fill` and pick a colour. Click `Add this rule`. Click `Save
      rules` at the bottom right. Good: cells greater than 10 are coloured. Save, close
      Ledge, open the file in Ledge again, and open `Colour rules…` again.
      Good: the rule is still listed and the cells are still coloured.
- [ ] **10. Input checks.** Click one cell in your table. Click `Data`, then
      click `Input checks (lists and limits)…`. A box opens. Click `Add
      rule…`. In `Apply to`, type the cells you want (for example `A4:A10`).
      In the list `Allow`, click `List (dropdown)`. In the `Source` box, type
      `Yes,No`. In `Hint message`, type `Pick Yes or No`. Click `Add this
      check`. Click `Save rules`. Click one of the cells in your range. Good:
      the cell shows a small ▼ on its right side and the hint under it. Click
      that ▼, or press Alt+Down. Good: a list with `Yes` and `No` opens. Click
      `No`. Now click another cell in your range, type `Maybe`, and press
      Enter. Good: `Maybe` stays, a red corner mark shows on the cell, and an
      alert shows at the top right. Open `Data` > `Input checks (lists and
      limits)…` again, click `Remove` next to your rule, then click `Save
      rules`. Good: the ▼ marks, the hints and the red marks go away.
- [ ] **11. Input checks in Excel.** Open a file that already has input checks
      (for example file 2 or file 3 in Part 2). Change one number. Save with
      Ctrl+S. Close Ledge. Open the file in Excel. Good: Excel opens it with
      no problem message, and the list or limit still works in Excel.

## Part 2 — The 12 Excel files (about 1 hour, needs Excel)

This check shows that Ledge does not damage files made in Excel.

1. Open Excel. Make 12 small files, one for each line below. Keep all 12 in
   one folder.
2. Copy the whole folder: click the folder once, press Ctrl+C, press Ctrl+V.
   Use only the copies for the test.
3. Do this for each copy:
   - Open the copy in Ledge: File > Open…. Click the file name, click `Open`.
   - Click a cell that has a number. Type a different number. Press Enter.
   - Press Ctrl+S. Wait for the status bar to say `Saved`.
   - Close Ledge: click the X at the top right.
   - Open the same copy in Excel.
   - Good: Excel opens it with no message about a problem, and the special
     part is still there (colour rule, list, chart, and so on).
   - Tick the box below.

A problem message looks like "We found a problem with some content in
'file.xlsx'" or "Excel cannot open the file". If you see one, write the exact
words and the file number.

If Ledge shows a box that says "Save and lose parts?" or names parts it cannot
write, click `Save as .xlsx…` to keep your edit in a new file and tell me the
exact words and the file number. Ledge now saves input checks, charts, pivot
tables and comments, so you should not see this box for files 2 and 3.

- [ ] 1. Budget with 3 colour rules (colour by value)
- [ ] 2. Stock list with a dropdown list that reads a group of cells
       (for example `=Sheet1!$A$2:$A$5` in the Source box of an input check)
- [ ] 3. Timesheet with a typed dropdown list (A,B,C) and a number limit
- [ ] 4. Sales file with a bar chart
- [ ] 5. Sales file with a pivot table over 5,000 rows
- [ ] 6. Sheet with 3 comments (Excel 365 reply style)
- [ ] 7. Protected sheet with 2 cells you can still edit
- [ ] 8. File with a filter turned on and saved
- [ ] 9. File with web links and hidden green-triangle warnings
- [ ] 10. Macro file (.xlsm). The macro must still be in the file. Ledge does
       not run it.
- [ ] 11. Big file with 50,000 rows (also check that it opens fast)
- [ ] 12. File with a coloured tab and a newer Excel feature

## Part 3 — Tell me the result

- For each box: tell me "works" or "broken".
- For a broken box: give the box number or the file number, what you clicked,
  and what you saw. Copy the words on the screen into your message if you can.
  A picture of the screen is also fine.
- The full technical notes for Part 2 are in `docs/PHASE-12B-INPLACE.md`
  (section 4).

## Part 4 — Cell comments (5 minutes)

1. Click a cell in the grid.
2. Click `Insert` at the top, then click `Comment on this cell…`.
3. A box opens with `Comment on cell` and the cell name at the top. Click in
   the big text box and type `Hello`. Click `Save`.

- [ ] 1. Good: a small amber (orange) dot shows in the top-right corner of the
      cell, and the status bar says `Comment saved`.
- [ ] 2. Click the same cell. Click `Insert`, then `Comment on this cell…`
      again. Good: the text `Hello` is still in the box. Change it to `Bye`
      and click `Save`.
- [ ] 3. Open `Insert` > `Comment on this cell…` again. Click `Delete`. Good:
      the dot goes away and the status bar says `Comment removed`.
- [ ] 4. Type a note again and click `Save`. Press Ctrl+S. Close Ledge. Open
      the file in Excel. Good: Excel shows the note on the cell (Excel calls
      it a "Note").
- [ ] 5. Open a file made in Excel with a classic note (not the Excel 365
      reply style). Good: Ledge shows the amber dot. Click the cell, open
      `Insert` > `Comment on this cell…`. Good: the note text shows. Change a
      number in the file, press Ctrl+S, open the file in Excel. Good: the
      note is still there.

## Part 5 — Rows, columns and F4 (about 10 minutes)

This part tests the new right-click menu and the 2026-12-16 fixes. Use the
new desktop app from "First" above.

### A. Hide and show rows with right-click

1. Find a row you can hide (for example row 5). Right-click the grey number
   **5** in the left strip (the row header).
   Good: a small menu opens with 4 lines: `Insert Row(s) Above`, `Delete
   Row(s)`, `Hide Rows`, `Unhide Rows`.
2. Click `Hide Rows`.
   Good: the row disappears. The row numbers on the left jump from 4 to 6.
   The status bar says `Hid 1 row (Sheet > Unhide Rows brings them back)`.
3. Show the row again: click the grey row number **4**. Hold Shift. Click the
   grey row number **6** (the number now under the gap). Let go of Shift.
   Right-click the grey row number **6**. Click `Unhide Rows`.
   Good: the row comes back. The status bar says `Showed 1 row`.

- [ ] A1. Right-click on a row number shows the 4-line menu.
- [ ] A2. `Hide Rows` hides the row and says `Hid 1 row...`.
- [ ] A3. Click row 4, Shift+click row 6, right-click row 6, `Unhide Rows`
      brings the row back and says `Showed 1 row`.

4. Click row number **4**. Hold Shift. Click row number **6**. Let go of
   Shift. Right-click the grey row number **5** (inside the blue selected
   rows). Click `Hide Rows`.
   Good: the status bar says `Hid 3 rows`, not `Hid 1 row`. All 3 rows hide.
5. Show them again: click row number **3**. Hold Shift. Click the first
   visible row number under the gap (row **7**). Let go of Shift. Right-click
   that row number. Click `Unhide Rows`.
   Good: the status bar says `Showed 3 rows`, and all 3 rows are back.

- [ ] A4. Right-click inside a 3-row selection and `Hide Rows` hides all 3
      rows (`Hid 3 rows`).
- [ ] A5. Select across the hidden rows and `Unhide Rows` brings all 3 back
      (`Showed 3 rows`).

### B. Hide and show columns with right-click

6. Right-click the grey letter **C** at the top (the column header).
   Good: a small menu opens with 4 lines: `Insert Column(s) Left`, `Delete
   Column(s)`, `Hide Columns`, `Unhide Columns`.
7. Click `Hide Columns`.
   Good: column C disappears. The letters read A, B, D, E. The status bar says
   `Hid 1 column (Sheet > Unhide Columns brings them back)`.
8. Show it again: click the letter **B**. Hold Shift. Click the letter **D**
   (the letter now right after B). Let go of Shift. Right-click that same
   letter D. Click `Unhide Columns`.
   Good: column C comes back and the status bar says `Showed 1 column`.

- [ ] B1. Right-click on a column letter shows the 4-line menu.
- [ ] B2. `Hide Columns` hides the column and says `Hid 1 column...`.
- [ ] B3. `Unhide Columns` brings it back (`Showed 1 column`).

### C. Insert and delete with right-click

9. Right-click the grey row number **3**. Click `Insert Row(s) Above`.
   Good: the status bar says `Sheet updated`, and a new empty row sits at
   row 3.
10. Right-click the row number of that new empty row again. Click `Delete
    Row(s)`. Good: the empty row goes away.
11. Right-click the grey letter **C** at the top. Click `Insert Column(s)
    Left`. Good: a new empty column sits at C. Right-click the same letter
    again. Click `Delete Column(s)`. Good: the empty column goes away.

- [ ] C1. Row right-click `Insert Row(s) Above` adds a new row.
- [ ] C2. Row right-click `Delete Row(s)` deletes it.
- [ ] C3. Column right-click `Insert Column(s) Left` adds a new column.
- [ ] C4. Column right-click `Delete Column(s)` deletes it.

### D. Insert/delete with a hidden row (the bug you found)

12. Hide row 3: right-click row number **3**, click `Hide Rows`.
13. Click cell **A1** (the top-left cell in the grid).
14. Click `Sheet` at the top, then click `Insert Row(s) Above`.
    Good: rows 1 to 2 are the old rows 1 to 2. Row 3 is now visible. The
    hidden row is now row 4. The row numbers you can see read 1, 2, 3, 5, 6.
15. Click cell **A1** again. Click `Sheet`, then click `Delete Row(s)`.
    Good: the hidden row is row 3 again.
16. Hide column C: click the grey letter **C**, click `Sheet`, then click
    `Hide Columns`. Click cell **A1**. Click `Sheet`, then click `Insert
    Column(s) Left`.
    Good: the letters now read A, B, C, E, F. The hidden column is now D.

- [ ] D1. Hide row 3, click A1, Sheet > Insert Row(s) Above: the hidden row
      is now row 4 and visible row numbers read 1, 2, 3, 5, 6.
- [ ] D2. Click A1, Sheet > Delete Row(s): the hidden row is row 3 again.
- [ ] D3. Hide column C, click A1, Sheet > Insert Column(s) Left: the hidden
      column is now D (letters read A, B, C, E, F).

### E. Filter rows stay hidden when you unhide rows by hand (the old test)

17. Click one cell inside your table (for example A4). Click `Data`, then
    click `Filter… (arrows on the header row)`.
18. Click the small black triangle (▼) on one column heading. In the box,
    click the first drop-down list and click `Text contains`. Type a word
    from your data. Click `OK`.
    Good: rows hide and the status bar says `Filter: N rows hidden`.
19. Hide one more row by hand: click its row number, click `Sheet`, then
    click `Hide Rows`.
20. Click row number **1**. Hold Shift. Click the row number of the last row
    you want to include. Let go of Shift. Click `Sheet`, then click `Unhide
    Rows`.
    Good: only the row you hid by hand comes back. The rows hidden by the
    filter stay hidden. The status bar says `Showed 1 row`.
21. Click `Data`, then click `Clear Filter`.
    Good: the filter rows come back.

- [ ] E1. A filter hides some rows (`Filter: N rows hidden`).
- [ ] E2. Hide one row by hand, select rows, Sheet > Unhide Rows: only the
      hand-hidden row comes back (`Showed 1 row`).
- [ ] E3. `Data` > `Clear Filter` brings the filter rows back.

### F. F4 `$` locks

22. Click an empty cell. Press F2. Type exactly `=A1+B2`. The caret is now
    after the last `2`. Press the Left arrow key 3 times. The caret is now
    just after `A1` (between `1` and `+`). Press F4 four times. After each
    press, look at the formula bar.
    Good: it shows `=$A$1+B2`, then `=A$1+B2`, then `=$A1+B2`, then `=A1+B2`
    again. Press Escape to cancel the edit.
23. Press F2 again. Type exactly `=SUM(A1:B2)`. Press the Left arrow key
    once. The caret is now just before `)`. Press F4 four times.
    Good: it shows `=SUM(A1:$B$2)`, then `=SUM(A1:B$2)`, then
    `=SUM(A1:$B2)`, then `=SUM(A1:B2)` again. Press Escape.
24. Press F2. Type exactly `=A1`. Press F4 once.
    Good: it shows `=$A$1`. Press Enter. Press Ctrl+Z.
    Good: the cell goes back to what it was before step 22.

The caret must be right after the last letter or number of the reference.
If the caret is inside the reference or before it, or you selected text, F4
does nothing. That is normal.

- [ ] F1. F4 around `A1` in `=A1+B2` gives all 4 forms.
- [ ] F2. F4 around `B2` in `=SUM(A1:B2)` gives all 4 forms.
- [ ] F3. `=A1`, F4 once, Enter, Ctrl+Z undoes the edit.

## Part 6 — Tell me the result

- Write "works" or "broken" for each box (like "A1 works" or "D1 broken").
- For a broken box: write the box name, what you clicked, and what you saw.
  Copy the words from the status bar (bottom left of the Ledge window) too.
- Then I fix what is broken, or report what is still open.
