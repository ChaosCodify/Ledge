pub mod xlsx_reader;
pub mod xlsx_writer;
pub mod file_health;
pub mod keep_blocks;
pub mod color_rules;
pub mod filter;
pub mod validation;
pub mod comments;
pub mod keep_parts;
pub mod sheet_patch;
pub mod versions;
pub mod diff;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::cell::CellFormat;

    #[test]
    fn xlsx_round_trip_keeps_formats() {
        let mut wb = crate::model::workbook::Workbook::new();
        wb.sheets[0].cells.clear();
        wb.sheets[0].set_cell_value(1, 1, "45000".to_string());
        let mut format = CellFormat::default();
        format.number_format = Some("yyyy-mm-dd".to_string());
        format.bold = true;
        format.align = Some("center".to_string());
        format.text_rotation = Some(-45);
        wb.sheets[0].set_cell_format(1, 1, format);
        wb.sheets[0].col_widths.insert(2, 160.0);
        wb.sheets[0].row_heights.insert(3, 40.0);
        wb.sheets[0].freeze_row = 1;
        wb.sheets[0].freeze_col = 1;
        wb.sheets[0].merged.push((2, 1, 3, 2));
        wb.sheets[0].row_breaks.push(10);
        wb.sheets[0].set_cell_value(2, 1, "=A1*2".to_string());

        let path = std::env::temp_dir().join("ledger-format-roundtrip.xlsx");
        let path_str = path.to_string_lossy().to_string();
        xlsx_writer::save_workbook_to_xlsx(&wb, &path_str).expect("save");
        let loaded = xlsx_reader::load_workbook_from_xlsx(&path_str).expect("load");
        let cell = loaded.sheets[0].get_cell(1, 1).expect("cell");

        let formula = loaded.sheets[0].get_cell(2, 1).expect("formula cell");
        assert_eq!(formula.raw_value, "=A1*2", "formula text kept as typed");

        assert_eq!(cell.format.number_format.as_deref(), Some("yyyy-mm-dd"));
        assert!(cell.format.bold, "bold kept");
        assert_eq!(cell.format.align.as_deref(), Some("center"));
        assert_eq!(cell.format.text_rotation, Some(-45), "text rotation kept");

        let sheet = &loaded.sheets[0];
        let width = *sheet.col_widths.get(&2).expect("column width kept");
        assert!((width - 160.0).abs() < 2.0, "width ~160, got {width}");
        let height = *sheet.row_heights.get(&3).expect("row height kept");
        assert!((height - 40.0).abs() < 2.0, "height ~40, got {height}");
        assert_eq!(sheet.freeze_row, 1, "frozen row kept");
        assert_eq!(sheet.freeze_col, 1, "frozen column kept");
        assert!(sheet.merged.contains(&(2, 1, 3, 2)), "merged range kept: {:?}", sheet.merged);
        assert_eq!(sheet.row_breaks, vec![10], "page break above row 10 kept");

        let _ = std::fs::remove_file(&path);
    }
}
