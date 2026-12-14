// Workbook diff: open two .xlsx files and list the cells that differ.
//
// Only the text of each cell counts: the raw value or the formula. Formatting
// changes (bold, colour, width) are not listed, so the report stays short and
// easy to read. Sheets that exist on one side only are marked as such.

use std::collections::BTreeMap;

use crate::io::xlsx_reader::load_workbook_from_xlsx;
use crate::model::sheet::SheetData;

/// Stop after this many cell changes. A huge report is no help to anyone.
pub const MAX_CELLS: usize = 2000;

#[derive(Debug, Clone, serde::Serialize, PartialEq)]
pub struct CellDiff {
    pub row: u32,
    pub col: u32,
    /// Cell name, e.g. "B7".
    pub address: String,
    /// Text on the left side. Empty when the cell is new on the right.
    pub before: String,
    /// Text on the right side. Empty when the cell was removed.
    pub after: String,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct SheetDiff {
    pub name: String,
    /// "same", "changed", "only-left" or "only-right".
    pub status: String,
    pub cells: Vec<CellDiff>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct DiffReport {
    pub left: String,
    pub right: String,
    pub sheets: Vec<SheetDiff>,
    /// Number of cells that differ, across all sheets.
    pub changed_cells: usize,
    /// Sheets only in the first file, or only in the second.
    pub left_only: usize,
    pub right_only: usize,
    /// True when the list stopped at `MAX_CELLS`.
    pub truncated: bool,
}

/// Column number to letters: 1 -> "A", 27 -> "AA".
pub fn column_letter(mut col: u32) -> String {
    let mut out = String::new();
    while col > 0 {
        let rem = (col - 1) % 26;
        out.insert(0, (b'A' + rem as u8) as char);
        col = (col - 1) / 26;
    }
    out
}

/// Cell text by position, in row then column order. Empty cells are dropped.
fn cells_of(sheet: &SheetData) -> BTreeMap<(u32, u32), String> {
    sheet
        .cells
        .iter()
        .filter(|(_, cell)| !cell.raw_value.is_empty())
        .map(|(&(row, col), cell)| ((row, col), cell.raw_value.clone()))
        .collect()
}

fn compare_sheets(name: &str, left: Option<&SheetData>, right: Option<&SheetData>, budget: &mut usize) -> SheetDiff {
    let empty = BTreeMap::new();
    let left_cells = left.map(cells_of).unwrap_or_default();
    let right_cells = right.map(cells_of).unwrap_or(empty);

    let mut keys: Vec<(u32, u32)> = left_cells.keys().chain(right_cells.keys()).copied().collect();
    keys.sort_unstable();
    keys.dedup();

    let mut cells = Vec::new();
    for (row, col) in keys {
        let before = left_cells.get(&(row, col)).cloned().unwrap_or_default();
        let after = right_cells.get(&(row, col)).cloned().unwrap_or_default();
        if before == after {
            continue;
        }
        if *budget == 0 {
            break;
        }
        *budget -= 1;
        cells.push(CellDiff {
            row,
            col,
            address: format!("{}{}", column_letter(col), row),
            before,
            after,
        });
    }

    let status = match (left, right) {
        (None, Some(_)) => "only-right",
        (Some(_), None) => "only-left",
        _ if cells.is_empty() => "same",
        _ => "changed",
    };

    SheetDiff {
        name: name.to_string(),
        status: status.to_string(),
        cells,
    }
}

fn find_sheet<'a>(book: &'a crate::model::workbook::Workbook, name: &str) -> Option<&'a SheetData> {
    book.sheets.iter().find(|s| s.name.eq_ignore_ascii_case(name))
}

/// Read both files and return every cell whose text differs.
pub fn diff_files(left: &str, right: &str) -> Result<DiffReport, String> {
    let left_book = load_workbook_from_xlsx(left).map_err(|e| format!("Could not open the first file: {}", e))?;
    let right_book = load_workbook_from_xlsx(right).map_err(|e| format!("Could not open the second file: {}", e))?;

    let mut names: Vec<String> = left_book.sheets.iter().map(|s| s.name.clone()).collect();
    for sheet in &right_book.sheets {
        if !names.iter().any(|name| name.eq_ignore_ascii_case(&sheet.name)) {
            names.push(sheet.name.clone());
        }
    }

    let mut budget = MAX_CELLS;
    let mut sheets = Vec::new();
    for name in &names {
        sheets.push(compare_sheets(
            name,
            find_sheet(&left_book, name),
            find_sheet(&right_book, name),
            &mut budget,
        ));
    }

    let changed_cells = sheets.iter().map(|s| s.cells.len()).sum();
    let left_only = sheets.iter().filter(|s| s.status == "only-left").count();
    let right_only = sheets.iter().filter(|s| s.status == "only-right").count();

    Ok(DiffReport {
        left: left.to_string(),
        right: right.to_string(),
        sheets,
        changed_cells,
        left_only,
        right_only,
        truncated: budget == 0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::io::xlsx_writer::save_workbook_to_xlsx;
    use crate::model::workbook::Workbook;

    fn temp_path(tag: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("ledger-diff-{}-{}.xlsx", tag, std::process::id()))
    }

    fn book_with(rows: &[(u32, u32, &str)]) -> Workbook {
        let mut wb = Workbook::new();
        wb.sheets[0].cells.clear();
        for (row, col, text) in rows {
            wb.sheets[0].set_cell_value(*row, *col, text.to_string());
        }
        wb
    }

    #[test]
    fn column_letters() {
        assert_eq!(column_letter(1), "A");
        assert_eq!(column_letter(26), "Z");
        assert_eq!(column_letter(27), "AA");
        assert_eq!(column_letter(703), "AAA");
    }

    #[test]
    fn lists_only_the_cells_that_differ() {
        let left = book_with(&[(1, 1, "Name"), (1, 2, "Total"), (2, 1, "Ada"), (2, 2, "=B1"), (3, 1, "Gone")]);
        let right = book_with(&[(1, 1, "Name"), (1, 2, "Total"), (2, 1, "Ada Lovelace"), (2, 2, "=B1*2"), (4, 1, "New")]);

        let left_path = temp_path("left");
        let right_path = temp_path("right");
        let left_str = left_path.to_string_lossy().to_string();
        let right_str = right_path.to_string_lossy().to_string();
        save_workbook_to_xlsx(&left, &left_str).expect("save left");
        save_workbook_to_xlsx(&right, &right_str).expect("save right");

        let report = diff_files(&left_str, &right_str).expect("diff");
        let sheet = &report.sheets[0];
        assert_eq!(sheet.status, "changed");
        assert_eq!(report.changed_cells, 4, "A2, B2, A3, A4");

        let by_address = |address: &str| sheet.cells.iter().find(|c| c.address == address).cloned();
        assert_eq!(by_address("A2").expect("A2").after, "Ada Lovelace");
        assert_eq!(by_address("B2").expect("B2").before, "=B1");
        assert_eq!(by_address("A3").expect("A3").after, "", "cell removed");
        assert_eq!(by_address("A4").expect("A4").before, "", "cell added");

        let _ = std::fs::remove_file(&left_path);
        let _ = std::fs::remove_file(&right_path);
    }

    #[test]
    fn same_file_has_no_changes() {
        let wb = book_with(&[(1, 1, "x"), (2, 2, "y")]);
        let path = temp_path("same");
        let path_str = path.to_string_lossy().to_string();
        save_workbook_to_xlsx(&wb, &path_str).expect("save");

        let report = diff_files(&path_str, &path_str).expect("diff");
        assert_eq!(report.changed_cells, 0);
        assert_eq!(report.sheets[0].status, "same");

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn a_sheet_on_one_side_only_is_marked() {
        let mut left = book_with(&[(1, 1, "a")]);
        left.sheets.push(SheetData::new("Extra".to_string()));
        let right = book_with(&[(1, 1, "a")]);

        let left_path = temp_path("sheet-left");
        let right_path = temp_path("sheet-right");
        let left_str = left_path.to_string_lossy().to_string();
        let right_str = right_path.to_string_lossy().to_string();
        save_workbook_to_xlsx(&left, &left_str).expect("save left");
        save_workbook_to_xlsx(&right, &right_str).expect("save right");

        let report = diff_files(&left_str, &right_str).expect("diff");
        let extra = report.sheets.iter().find(|s| s.name == "Extra").expect("Extra sheet");
        assert_eq!(extra.status, "only-left");
        assert_eq!(report.left_only, 1);
        assert_eq!(report.right_only, 0);

        let _ = std::fs::remove_file(&left_path);
        let _ = std::fs::remove_file(&right_path);
    }
}
