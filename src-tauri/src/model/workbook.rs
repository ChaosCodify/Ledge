use std::sync::Mutex;
use super::sheet::SheetData;
use super::cell::{CellData, CellFormat};
use super::undo_redo::{Action, UndoRedoManager};

/// One edit to one cell, kept so the user can see a cell's own history.
#[derive(Debug, Clone, serde::Serialize, PartialEq)]
pub struct CellChange {
    pub sheet: usize,
    pub row: u32,
    pub col: u32,
    pub before: String,
    pub after: String,
    pub at_ms: i64,
}

/// How many cell changes one workbook remembers. Older ones fall off the front.
const MAX_CELL_CHANGES: usize = 5000;

#[derive(Debug)]
pub struct Workbook {
    pub sheets: Vec<SheetData>,
    pub active_sheet: usize,
    pub undo_redo: UndoRedoManager,
    pub current_file_path: Option<String>,
    /// Per-cell edit history for this session.
    pub cell_history: Vec<CellChange>,
}

impl Workbook {
    pub fn new() -> Self {
        let mut wb = Self {
            sheets: vec![SheetData::new("Sheet1".to_string())],
            active_sheet: 0,
            undo_redo: UndoRedoManager::new(),
            current_file_path: None,
            cell_history: Vec::new(),
        };
        wb.seed_demo_data();
        wb
    }

    /// A clean workbook with one empty sheet (used by File > New).
    pub fn blank() -> Self {
        Self {
            sheets: vec![SheetData::new("Sheet1".to_string())],
            active_sheet: 0,
            undo_redo: UndoRedoManager::new(),
            current_file_path: None,
            cell_history: Vec::new(),
        }
    }

    /// Note one value change. Identical values are not logged.
    pub fn record_change(&mut self, sheet: usize, row: u32, col: u32, before: &str, after: &str) {
        if before == after {
            return;
        }
        self.cell_history.push(CellChange {
            sheet,
            row,
            col,
            before: before.to_string(),
            after: after.to_string(),
            at_ms: chrono::Utc::now().timestamp_millis(),
        });
        if self.cell_history.len() > MAX_CELL_CHANGES {
            let drop_count = self.cell_history.len() - MAX_CELL_CHANGES;
            self.cell_history.drain(0..drop_count);
        }
    }

    /// Newest first, at most 100 entries, for one cell on one sheet.
    pub fn history_for(&self, sheet: usize, row: u32, col: u32) -> Vec<CellChange> {
        self.cell_history
            .iter()
            .rev()
            .filter(|change| change.sheet == sheet && change.row == row && change.col == col)
            .take(100)
            .cloned()
            .collect()
    }

    /// Seed the initial workbook with sample data (formulas + formatting) so
    /// the app opens with visible content. Replaced on the first real file open.
    pub fn seed_demo_data(&mut self) {
        let sheet = &mut self.sheets[0];

        let mut set = |row: u32, col: u32, val: &str, bold: bool, bg: Option<&str>| {
            let cell = CellData::new(val.to_string());
            let mut format = CellFormat::default();
            format.bold = bold;
            if let Some(color) = bg {
                format.bg_color = Some(color.to_string());
            }
            let mut cell = cell;
            cell.format = format;
            sheet.cells.insert((row, col), cell);
            if row > sheet.max_row { sheet.max_row = row; }
            if col > sheet.max_col { sheet.max_col = col; }
        };

        // Header row
        set(1, 1, "Product", true, Some("#2d4a66"));
        set(1, 2, "Q1", true, Some("#2d4a66"));
        set(1, 3, "Q2", true, Some("#2d4a66"));
        set(1, 4, "Q3", true, Some("#2d4a66"));
        set(1, 5, "Total", true, Some("#2d4a66"));

        // Data rows
        set(2, 1, "Widget", false, None);
        set(2, 2, "120", false, None);
        set(2, 3, "150", false, None);
        set(2, 4, "170", false, None);
        set(2, 5, "=SUM(B2:D2)", false, None);

        set(3, 1, "Gadget", false, None);
        set(3, 2, "80", false, None);
        set(3, 3, "95", false, None);
        set(3, 4, "110", false, None);
        set(3, 5, "=SUM(B3:D3)", false, None);

        set(4, 1, "Gizmo", false, None);
        set(4, 2, "45", false, None);
        set(4, 3, "60", false, None);
        set(4, 4, "75", false, None);
        set(4, 5, "=SUM(B4:D4)", false, None);

        // Totals row
        set(5, 1, "Total", true, Some("#3a3a4d"));
        set(5, 2, "=SUM(B2:B4)", true, Some("#3a3a4d"));
        set(5, 3, "=SUM(C2:C4)", true, Some("#3a3a4d"));
        set(5, 4, "=SUM(D2:D4)", true, Some("#3a3a4d"));
        set(5, 5, "=SUM(E2:E4)", true, Some("#3a3a4d"));
    }

    /// Move rows inside one block as a single undo step and note the moved
    /// values in the cell history.
    pub fn reorder_rows(
        &mut self,
        sheet_idx: usize,
        first_row: u32,
        last_row: u32,
        first_col: u32,
        last_col: u32,
        sources: &[Option<u32>],
    ) -> Result<(), String> {
        if sheet_idx >= self.sheets.len() {
            return Err("Sheet index out of bounds".to_string());
        }
        let before = self.sheets[sheet_idx].clone();
        self.sheets[sheet_idx].reorder_rows(first_row, last_row, first_col, last_col, sources)?;
        let after = self.sheets[sheet_idx].clone();
        for row in first_row..=last_row {
            for col in first_col..=last_col {
                let old = before.get_cell(row, col).map(|c| c.raw_value.as_str()).unwrap_or("");
                let new = after.get_cell(row, col).map(|c| c.raw_value.as_str()).unwrap_or("");
                self.record_change(sheet_idx, row, col, old, new);
            }
        }
        self.undo_redo.push(Action::Snapshot {
            sheet_idx,
            before: Box::new(before),
            after: Box::new(after),
        });
        Ok(())
    }

    pub fn get_active_sheet(&self) -> Option<&SheetData> {
        self.sheets.get(self.active_sheet)
    }

    pub fn get_active_sheet_mut(&mut self) -> Option<&mut SheetData> {
        self.sheets.get_mut(self.active_sheet)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formula::eval::FormulaEngine;

    #[test]
    fn demo_data_has_formulas_and_header() {
        let mut wb = Workbook::new();
        let engine = FormulaEngine::new();
        engine.evaluate_workbook(&mut wb);
        let sheet = &wb.sheets[0];
        assert_eq!(sheet.get_cell(1, 1).unwrap().raw_value, "Product");
        assert!(sheet.get_cell(1, 1).unwrap().format.bold);
        // E2 should be SUM(B2:D2) = 120 + 150 + 170 = 440
        assert_eq!(sheet.get_cell(2, 5).unwrap().evaluated_value, crate::model::cell::EvaluatedValue::Number(440.0));
        // B5 total = 120 + 80 + 45 = 245
        assert_eq!(sheet.get_cell(5, 2).unwrap().evaluated_value, crate::model::cell::EvaluatedValue::Number(245.0));
        assert_eq!(sheet.get_cell(5, 5).unwrap().evaluated_value, crate::model::cell::EvaluatedValue::Number(905.0));
    }

    #[test]
    fn reordering_rows_is_one_undo_step_and_logs_the_changes() {
        let mut wb = Workbook::blank();
        wb.sheets[0].set_cell_value(2, 1, "30".to_string());
        wb.sheets[0].set_cell_value(2, 2, "=A2*2".to_string());
        wb.sheets[0].set_cell_value(3, 1, "10".to_string());
        wb.sheets[0].set_cell_value(3, 2, "=A3*2".to_string());

        wb.reorder_rows(0, 2, 3, 1, 2, &[Some(3), Some(2)]).expect("reorder");
        assert_eq!(wb.sheets[0].get_cell(2, 1).unwrap().raw_value, "10");
        assert_eq!(wb.sheets[0].get_cell(3, 2).unwrap().raw_value, "=A3*2");
        assert!(!wb.history_for(0, 2, 1).is_empty(), "move is noted in cell history");

        // One undo puts the whole block back.
        match wb.undo_redo.pop_undo() {
            Some(Action::Snapshot {
                sheet_idx,
                before,
                after,
            }) => {
                assert_eq!(sheet_idx, 0);
                assert_eq!(before.get_cell(2, 1).unwrap().raw_value, "30");
                assert_eq!(before.get_cell(3, 2).unwrap().raw_value, "=A3*2");
                assert_eq!(after.get_cell(2, 1).unwrap().raw_value, "10");
            }
            other => panic!("expected one snapshot, got {:?}", other),
        }
        assert!(!wb.undo_redo.can_undo(), "the move was the only step");
    }

    #[test]
    fn cell_history_keeps_changes_newest_first() {
        let mut wb = Workbook::blank();
        wb.record_change(0, 2, 3, "", "10");
        wb.record_change(0, 2, 3, "10", "10"); // same value: not logged
        wb.record_change(0, 2, 3, "10", "20");
        wb.record_change(1, 2, 3, "", "99"); // another sheet: not here

        let history = wb.history_for(0, 2, 3);
        assert_eq!(history.len(), 2, "two real changes");
        assert_eq!(history[0].after, "20", "newest first");
        assert_eq!(history[1].before, "", "the first edit started empty");
    }
}

pub struct AppState {
    pub workbook: Mutex<Workbook>,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            workbook: Mutex::new(Workbook::new()),
        }
    }
}
