# File format: what Ledge writes

## The workbook is a normal `.xlsx`

Ledge writes `.xlsx` with the same parts Excel does: `xl/workbook.xml`,
`xl/worksheets/*.xml`, `xl/styles.xml`, `xl/sharedStrings.xml` and the rest.
Excel, LibreOffice and Google Sheets open it with no repair prompt, and Ledge
opens their files.

What survives a round trip:

- Values, text, numbers, booleans and error codes.
- Formulas, as the text you typed (`=SUM(A1:A9)`).
- Number and date formats (`numFmt`).
- Fonts: bold, italic, underline, size and colour.
- Fill colour, alignment, wrap and text rotation.
- Borders, as a single-line box on the cell.
- Column widths, row heights, merged cells and frozen panes.
- Manual row page breaks (`rowBreaks` with `man="1"`).

What a save cannot write back yet, and says so first:

- Charts, drawings, pictures that came from Excel.
- Cell comments.
- Tables (list objects), pivot tables and their caches.
- Conditional formats and data validation.
- Macros (`.xlsm`).
- Defined names, including a print area.

The app names those parts on open, offers "Save a copy…" before an overwrite,
and copies the old file into its backups folder. Nothing is lost without a
copy of the original somewhere on the disk.

## The sidecar file: `report.ledger.json`

Some of Ledge's own extras have no place in the Excel format. They sit in one
small JSON file next to the workbook:

```
Budget.xlsx
Budget.ledger.json
```

Excel ignores that file. Copy both to keep the extras; copy the `.xlsx` alone and
the numbers, formulas and formats still arrive, without the notes.

What the sidecar holds:

| Key | What it is |
|-----|------------|
| `notes` | The text of the notes panel. |
| `checks` | Cells marked as expected: sheet, cell, expected text. |
| `sources` | Linked CSV or JSON files: path, cell, size, last refresh. |
| `media` | Pictures and videos on cells: sheet, cell, path, kind. |
| `widgets` | HTML widgets on cells: sheet, cell, path, title. |
| `scripts` | JavaScript snippets: sheet, cell, code, last run. |

Rules:

- The workbook is written first, then the sidecar. A failed sidecar write never
  breaks the workbook.
- Everything in the sidecar is a path, a piece of text or a small record. No
  file bytes are copied into it.
- If the sidecar is missing or damaged, the workbook still opens; the notes and
  the extras are simply empty.
- In the web build the same JSON goes to browser storage instead of a file.

## Other formats

| Format | Read | Write | Note |
|--------|------|-------|------|
| `.xlsx` | yes | yes | The main format. |
| `.xlsm` | yes | no | A save would drop the macros, so the app asks for an `.xlsx` name. |
| `.xls`, `.ods`, `.xlsb` | values only | no | Read through the fallback reader. No styles or formulas. |
| `.csv` | yes | yes | Comma only, UTF-8. A linked CSV refreshes from its path. |
| `.tsv` | as CSV | no | Tab files open through the same reader. |
| `.html` | no | yes | One self-contained page, ready to print or to send. |
| `.json` | as a data table | no | A list of objects, or a list of lists. |

## Versioning

The sidecar carries `"version": 1`. A newer app reads an older sidecar and
ignores keys it does not know; an older app keeps the keys it does not use when
it writes the file again.
