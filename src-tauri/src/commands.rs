use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager, State};
use serde::{Deserialize, Serialize};
use crate::model::cell::{CellData, CellFormat};
use crate::model::color_rule::{normalize_rules, styles_in_rect, ColorRule, ConditionalStyle};
use crate::model::filter::{self, FilterColumn, SortKey};
use crate::model::validation::{self, broken_cells_in_rect, normalize_validations, DataValidation, ValidationInfo};
use crate::model::comment::Comment;
use crate::model::sheet::SheetData;
use crate::model::workbook::{AppState, Workbook};
use crate::model::undo_redo::Action;
use crate::formula::eval::FormulaEngine;
use crate::io::xlsx_reader::load_workbook_from_xlsx;
use crate::io::file_health::{inspect, FileHealth};
use crate::io::versions::{self, VersionInfo};
use crate::io::xlsx_writer::{save_workbook_to_bytes, save_workbook_to_xlsx};
use crate::io::keep_parts;
use crate::formula::sheet_names::rename_sheet_in_formula;

#[derive(Serialize)]
pub struct WorkbookSummary {
    pub sheet_names: Vec<String>,
    pub active_sheet: usize,
    pub file_path: Option<String>,
}

/// One changed cell sent to the frontend.
#[derive(Serialize, Clone)]
pub struct CellPatch {
    pub row: u32,
    pub col: u32,
    pub cell: CellData,
}

/// A small update for the grid: sheet info plus only the cells that changed.
/// `reset` means "replace everything" (open a file, undo a structural edit).
#[derive(Serialize)]
pub struct SheetUpdate {
    pub name: String,
    pub max_row: u32,
    pub max_col: u32,
    pub row_heights: HashMap<u32, f64>,
    pub col_widths: HashMap<u32, f64>,
    pub freeze_row: u32,
    pub freeze_col: u32,
    pub merged: Vec<(u32, u32, u32, u32)>,
    /// Rows that start a new printed page, 1-based.
    pub row_breaks: Vec<u32>,
    /// Colour rules of the sheet, in priority order.
    pub color_rules: Vec<ColorRule>,
    /// Filter range, its rules, and the rows the filter hides now.
    pub filter_range: String,
    pub filter_columns: Vec<FilterColumn>,
    /// Input checks (data validation) of the sheet.
    pub validations: Vec<DataValidation>,
    /// Cell comments (notes) of the sheet.
    pub comments: Vec<Comment>,
    pub hidden_rows: Vec<u32>,
    pub reset: bool,
    pub cells: Vec<CellPatch>,
    pub removed: Vec<(u32, u32)>,
}

fn base_update(sheet: &SheetData, reset: bool) -> SheetUpdate {
    SheetUpdate {
        name: sheet.name.clone(),
        max_row: sheet.max_row,
        max_col: sheet.max_col,
        row_heights: sheet.row_heights.clone(),
        col_widths: sheet.col_widths.clone(),
        freeze_row: sheet.freeze_row,
        freeze_col: sheet.freeze_col,
        merged: sheet.merged.clone(),
        row_breaks: sheet.row_breaks.clone(),
        color_rules: sheet.color_rules.clone(),
        filter_range: sheet.filter_range.clone(),
        filter_columns: sheet.filter_columns.clone(),
        validations: sheet.validations.clone(),
        comments: sheet.comments.clone(),
        hidden_rows: filter::hidden_rows(sheet),
        reset,
        cells: Vec::new(),
        removed: Vec::new(),
    }
}

/// Every cell in the sheet. Used for open, tab switch and structural edits.
fn full_update(sheet: &SheetData) -> SheetUpdate {
    let mut update = base_update(sheet, true);
    update.cells = sheet
        .cells
        .iter()
        .map(|(&(row, col), cell)| CellPatch {
            row,
            col,
            cell: cell.clone(),
        })
        .collect();
    update
}

/// Only the listed cells. A cell that no longer exists goes in `removed`.
fn patch_update(sheet: &SheetData, coords: Vec<(u32, u32)>) -> SheetUpdate {
    let mut update = base_update(sheet, false);
    let mut seen: HashSet<(u32, u32)> = HashSet::new();
    for (row, col) in coords {
        if !seen.insert((row, col)) {
            continue;
        }
        match sheet.get_cell(row, col) {
            Some(cell) => update.cells.push(CellPatch {
                row,
                col,
                cell: cell.clone(),
            }),
            None => update.removed.push((row, col)),
        }
    }
    update
}

fn restore_cell(sheet: &mut SheetData, row: u32, col: u32, cell: Option<CellData>) {
    match cell {
        Some(cell) => {
            sheet.set_cell_value(row, col, cell.raw_value);
            sheet.set_cell_format(row, col, cell.format);
        }
        None => {
            sheet.cells.remove(&(row, col));
        }
    }
}

#[tauri::command]
pub fn get_workbook_info(state: State<'_, AppState>) -> Result<WorkbookSummary, String> {
    let wb = state.workbook.lock().map_err(|e| e.to_string())?;
    Ok(WorkbookSummary {
        sheet_names: wb.sheets.iter().map(|s| s.name.clone()).collect(),
        active_sheet: wb.active_sheet,
        file_path: wb.current_file_path.clone(),
    })
}

#[tauri::command]
pub fn get_sheet_data(sheet_idx: usize, state: State<'_, AppState>) -> Result<SheetData, String> {
    let wb = state.workbook.lock().map_err(|e| e.to_string())?;
    wb.sheets.get(sheet_idx).cloned().ok_or_else(|| "Sheet index out of bounds".to_string())
}

#[tauri::command]
pub fn set_cell_value(sheet_idx: usize, row: u32, col: u32, raw_value: String, state: State<'_, AppState>) -> Result<SheetUpdate, String> {
    let mut wb = state.workbook.lock().map_err(|e| e.to_string())?;

    if sheet_idx >= wb.sheets.len() {
        return Err("Sheet index out of bounds".to_string());
    }

    let old_cell = wb.sheets[sheet_idx].get_cell(row, col).cloned();
    let before = old_cell.as_ref().map(|c| c.raw_value.clone()).unwrap_or_default();
    wb.sheets[sheet_idx].set_user_input(row, col, raw_value);
    let new_cell = wb.sheets[sheet_idx].get_cell(row, col).cloned();
    let after = new_cell.as_ref().map(|c| c.raw_value.clone()).unwrap_or_default();
    wb.record_change(sheet_idx, row, col, &before, &after);

    wb.undo_redo.push(Action::SetCell {
        sheet_idx,
        row,
        col,
        old_cell,
        new_cell,
    });

    let mut coords = vec![(row, col)];
    coords.extend(recalc(&mut wb, sheet_idx));

    Ok(patch_update(&wb.sheets[sheet_idx], coords))
}

/// One cell change for a bulk edit (paste, clear, format a range, fill, replace).
#[derive(Deserialize)]
pub struct CellEdit {
    pub row: u32,
    pub col: u32,
    #[serde(default)]
    pub raw_value: Option<String>,
    #[serde(default)]
    pub format: Option<CellFormat>,
}

/// Apply many cell changes as one undoable step.
#[tauri::command]
pub fn edit_cells(sheet_idx: usize, edits: Vec<CellEdit>, state: State<'_, AppState>) -> Result<SheetUpdate, String> {
    let mut wb = state.workbook.lock().map_err(|e| e.to_string())?;
    if sheet_idx >= wb.sheets.len() {
        return Err("Sheet index out of bounds".to_string());
    }

    let mut changes: Vec<(u32, u32, Option<CellData>, Option<CellData>)> = Vec::new();
    for edit in edits {
        let old_cell = wb.sheets[sheet_idx].get_cell(edit.row, edit.col).cloned();
        if let Some(raw) = edit.raw_value {
            wb.sheets[sheet_idx].set_user_input(edit.row, edit.col, raw);
        }
        if let Some(format) = edit.format {
            wb.sheets[sheet_idx].set_cell_format(edit.row, edit.col, format);
        }
        let new_cell = wb.sheets[sheet_idx].get_cell(edit.row, edit.col).cloned();
        if old_cell != new_cell {
            let before = old_cell.as_ref().map(|c| c.raw_value.clone()).unwrap_or_default();
            let after = new_cell.as_ref().map(|c| c.raw_value.clone()).unwrap_or_default();
            wb.record_change(sheet_idx, edit.row, edit.col, &before, &after);
            changes.push((edit.row, edit.col, old_cell, new_cell));
        }
    }

    let mut coords: Vec<(u32, u32)> = Vec::new();
    if !changes.is_empty() {
        coords.extend(changes.iter().map(|(row, col, _, _)| (*row, *col)));
        wb.undo_redo.push(Action::SetRange { sheet_idx, changes });
        coords.extend(recalc(&mut wb, sheet_idx));
    }

    Ok(patch_update(&wb.sheets[sheet_idx], coords))
}

/// Run a structural sheet edit and record it as one undoable snapshot.
fn apply_structural<F>(wb: &mut Workbook, sheet_idx: usize, edit: F) -> Result<(), String>
where
    F: FnOnce(&mut SheetData),
{
    let before = {
        let sheet = wb.sheets.get_mut(sheet_idx).ok_or_else(|| "Sheet index out of bounds".to_string())?;
        let snapshot = sheet.clone();
        edit(sheet);
        snapshot
    };
    let after = wb.sheets[sheet_idx].clone();
    wb.undo_redo.push(Action::Snapshot {
        sheet_idx,
        before: Box::new(before),
        after: Box::new(after),
    });
    Ok(())
}

/// Recompute the whole workbook after an edit. Formulas may read other
/// sheets, so every sheet is checked. Returns the changed cells of the sheet
/// on screen, which is the sheet whose `SheetUpdate` the frontend receives.
fn recalc(wb: &mut Workbook, sheet_idx: usize) -> Vec<(u32, u32)> {
    let engine = FormulaEngine::new();
    engine
        .evaluate_workbook(wb)
        .into_iter()
        .filter(|(sheet, _, _)| *sheet == sheet_idx)
        .map(|(_, row, col)| (row, col))
        .collect()
}

fn finish_structural(wb: &mut Workbook, sheet_idx: usize) -> Result<SheetUpdate, String> {
    recalc(wb, sheet_idx);
    Ok(full_update(&wb.sheets[sheet_idx]))
}

#[tauri::command]
pub fn insert_rows(sheet_idx: usize, at: u32, count: u32, state: State<'_, AppState>) -> Result<SheetUpdate, String> {
    let mut wb = state.workbook.lock().map_err(|e| e.to_string())?;
    apply_structural(&mut wb, sheet_idx, |sheet| sheet.insert_rows(at, count))?;
    finish_structural(&mut wb, sheet_idx)
}

#[tauri::command]
pub fn delete_rows(sheet_idx: usize, at: u32, count: u32, state: State<'_, AppState>) -> Result<SheetUpdate, String> {
    let mut wb = state.workbook.lock().map_err(|e| e.to_string())?;
    apply_structural(&mut wb, sheet_idx, |sheet| sheet.delete_rows(at, count))?;
    finish_structural(&mut wb, sheet_idx)
}

#[tauri::command]
pub fn insert_cols(sheet_idx: usize, at: u32, count: u32, state: State<'_, AppState>) -> Result<SheetUpdate, String> {
    let mut wb = state.workbook.lock().map_err(|e| e.to_string())?;
    apply_structural(&mut wb, sheet_idx, |sheet| sheet.insert_cols(at, count))?;
    finish_structural(&mut wb, sheet_idx)
}

#[tauri::command]
pub fn delete_cols(sheet_idx: usize, at: u32, count: u32, state: State<'_, AppState>) -> Result<SheetUpdate, String> {
    let mut wb = state.workbook.lock().map_err(|e| e.to_string())?;
    apply_structural(&mut wb, sheet_idx, |sheet| sheet.delete_cols(at, count))?;
    finish_structural(&mut wb, sheet_idx)
}

/// Sort and Remove Duplicates: move rows inside one block. `sources[i]` is the
/// 1-based row that goes to `first_row + i`, or `None` when that place is
/// cleared. A formula that moves shifts its relative row references.
#[tauri::command]
pub fn reorder_rows(
    sheet_idx: usize,
    first_row: u32,
    last_row: u32,
    first_col: u32,
    last_col: u32,
    sources: Vec<Option<u32>>,
    state: State<'_, AppState>,
) -> Result<SheetUpdate, String> {
    let mut wb = state.workbook.lock().map_err(|e| e.to_string())?;
    wb.reorder_rows(sheet_idx, first_row, last_row, first_col, last_col, &sources)?;
    finish_structural(&mut wb, sheet_idx)
}

/// Replace the colour rules of a sheet as one undoable step. Priority follows
/// the order of the list: rule 1 wins over rule 2.
#[tauri::command]
pub fn set_color_rules(sheet_idx: usize, rules: Vec<ColorRule>, state: State<'_, AppState>) -> Result<SheetUpdate, String> {
    let mut wb = state.workbook.lock().map_err(|e| e.to_string())?;
    if sheet_idx >= wb.sheets.len() {
        return Err("Sheet index out of bounds".to_string());
    }
    let clean = normalize_rules(rules)?;
    let before = wb.sheets[sheet_idx].clone();
    wb.sheets[sheet_idx].color_rules = clean;
    wb.sheets[sheet_idx].rules_changed = true;
    let after = wb.sheets[sheet_idx].clone();
    wb.undo_redo.push(Action::Snapshot {
        sheet_idx,
        before: Box::new(before),
        after: Box::new(after),
    });
    Ok(base_update(&wb.sheets[sheet_idx], false))
}

/// Set the filter range and its rules as one undoable step. Rows hide; they
/// are not deleted.
#[tauri::command]
pub fn set_filter(
    sheet_idx: usize,
    range: String,
    columns: Vec<FilterColumn>,
    state: State<'_, AppState>,
) -> Result<SheetUpdate, String> {
    let mut wb = state.workbook.lock().map_err(|e| e.to_string())?;
    if sheet_idx >= wb.sheets.len() {
        return Err("Sheet index out of bounds".to_string());
    }
    let (clean_range, clean_columns) = filter::normalize_filter(&range, columns)?;
    let before = wb.sheets[sheet_idx].clone();
    wb.sheets[sheet_idx].filter_range = clean_range;
    wb.sheets[sheet_idx].filter_columns = clean_columns;
    wb.sheets[sheet_idx].filter_changed = true;
    let after = wb.sheets[sheet_idx].clone();
    wb.undo_redo.push(Action::Snapshot {
        sheet_idx,
        before: Box::new(before),
        after: Box::new(after),
    });
    Ok(base_update(&wb.sheets[sheet_idx], false))
}

/// Clear the filter rules of a sheet. The range stays, so the header arrows
/// stay and every row shows again.
#[tauri::command]
pub fn clear_filter(sheet_idx: usize, state: State<'_, AppState>) -> Result<SheetUpdate, String> {
    let mut wb = state.workbook.lock().map_err(|e| e.to_string())?;
    if sheet_idx >= wb.sheets.len() {
        return Err("Sheet index out of bounds".to_string());
    }
    if wb.sheets[sheet_idx].filter_columns.is_empty() {
        return Ok(base_update(&wb.sheets[sheet_idx], false));
    }
    let before = wb.sheets[sheet_idx].clone();
    wb.sheets[sheet_idx].filter_columns.clear();
    wb.sheets[sheet_idx].filter_changed = true;
    let after = wb.sheets[sheet_idx].clone();
    wb.undo_redo.push(Action::Snapshot {
        sheet_idx,
        before: Box::new(before),
        after: Box::new(after),
    });
    Ok(base_update(&wb.sheets[sheet_idx], false))
}

/// Replace the input checks of a sheet as one undoable step.
#[tauri::command]
pub fn set_validations(sheet_idx: usize, validations: Vec<DataValidation>, state: State<'_, AppState>) -> Result<SheetUpdate, String> {
    let mut wb = state.workbook.lock().map_err(|e| e.to_string())?;
    if sheet_idx >= wb.sheets.len() {
        return Err("Sheet index out of bounds".to_string());
    }
    let clean = normalize_validations(validations)?;
    let before = wb.sheets[sheet_idx].clone();
    wb.sheets[sheet_idx].validations = clean;
    wb.sheets[sheet_idx].validations_changed = true;
    let after = wb.sheets[sheet_idx].clone();
    wb.undo_redo.push(Action::Snapshot {
        sheet_idx,
        before: Box::new(before),
        after: Box::new(after),
    });
    Ok(base_update(&wb.sheets[sheet_idx], false))
}

/// Add, change or remove the comment on one cell as one undoable step.
#[tauri::command]
pub fn set_comment(sheet_idx: usize, row: u32, col: u32, text: String, state: State<'_, AppState>) -> Result<SheetUpdate, String> {
    let mut wb = state.workbook.lock().map_err(|e| e.to_string())?;
    if sheet_idx >= wb.sheets.len() {
        return Err("Sheet index out of bounds".to_string());
    }
    let before = wb.sheets[sheet_idx].clone();
    let author = before
        .comment_at(row, col)
        .map(|c| c.author.clone())
        .filter(|a| !a.trim().is_empty())
        .unwrap_or_else(|| "Ledge".to_string());
    wb.sheets[sheet_idx].set_comment(row, col, &text, &author);
    let after = wb.sheets[sheet_idx].clone();
    wb.undo_redo.push(Action::Snapshot {
        sheet_idx,
        before: Box::new(before),
        after: Box::new(after),
    });
    Ok(base_update(&wb.sheets[sheet_idx], false))
}

/// Cells in a rectangle that break an input check, for the red marks.
#[tauri::command]
pub fn validation_marks(
    sheet_idx: usize,
    first_row: u32,
    last_row: u32,
    first_col: u32,
    last_col: u32,
    state: State<'_, AppState>,
) -> Result<Vec<(u32, u32)>, String> {
    let wb = state.workbook.lock().map_err(|e| e.to_string())?;
    Ok(broken_cells_in_rect(&wb, sheet_idx, first_row, last_row, first_col, last_col))
}

/// The list arrow and messages for one cell.
#[tauri::command]
pub fn validation_info(sheet_idx: usize, row: u32, col: u32, state: State<'_, AppState>) -> Result<ValidationInfo, String> {
    let wb = state.workbook.lock().map_err(|e| e.to_string())?;
    Ok(validation::info_at(&wb, sheet_idx, row, col))
}

/// The values of the list check that covers a cell, for the dropdown.
#[tauri::command]
pub fn validation_list(sheet_idx: usize, row: u32, col: u32, state: State<'_, AppState>) -> Result<Vec<String>, String> {
    let wb = state.workbook.lock().map_err(|e| e.to_string())?;
    Ok(validation::list_at(&wb, sheet_idx, row, col))
}

/// The distinct values of one column inside the filter range, for the popup.
#[tauri::command]
pub fn filter_values(sheet_idx: usize, col: u32, state: State<'_, AppState>) -> Result<Vec<String>, String> {
    let wb = state.workbook.lock().map_err(|e| e.to_string())?;
    let sheet = wb
        .sheets
        .get(sheet_idx)
        .ok_or_else(|| "Sheet index out of bounds".to_string())?;
    Ok(filter::filter_values(sheet, col))
}

/// Rows the filter hides on a sheet, for the grid after a tab switch.
#[tauri::command]
pub fn filter_hidden(sheet_idx: usize, state: State<'_, AppState>) -> Result<Vec<u32>, String> {
    let wb = state.workbook.lock().map_err(|e| e.to_string())?;
    let sheet = wb
        .sheets
        .get(sheet_idx)
        .ok_or_else(|| "Sheet index out of bounds".to_string())?;
    Ok(filter::hidden_rows(sheet))
}

/// Multi-key sort: the first key that tells two rows apart decides. Keys can
/// be a value (A to Z, Z to A), a fill or text colour on top, or a custom list.
/// One undo step; moved formulas shift their references.
#[tauri::command]
pub fn sort_range(
    sheet_idx: usize,
    first_row: u32,
    last_row: u32,
    first_col: u32,
    last_col: u32,
    header: bool,
    keys: Vec<SortKey>,
    state: State<'_, AppState>,
) -> Result<SheetUpdate, String> {
    let mut wb = state.workbook.lock().map_err(|e| e.to_string())?;
    let order = {
        let sheet = wb
            .sheets
            .get(sheet_idx)
            .ok_or_else(|| "Sheet index out of bounds".to_string())?;
        filter::sort_order(sheet, first_row, last_row, first_col, last_col, header, &keys)?
    };
    let start = if header { first_row + 1 } else { first_row };
    let sources: Vec<Option<u32>> = order.into_iter().map(Some).collect();
    wb.reorder_rows(sheet_idx, start, last_row, first_col, last_col, &sources)?;
    finish_structural(&mut wb, sheet_idx)
}

/// What the colour rules show for the cells in a rectangle: the grid asks for
/// the cells on screen after a rule, a value or a format changes.
#[tauri::command]
pub fn conditional_styles(
    sheet_idx: usize,
    first_row: u32,
    last_row: u32,
    first_col: u32,
    last_col: u32,
    state: State<'_, AppState>,
) -> Result<Vec<ConditionalStyle>, String> {
    let wb = state.workbook.lock().map_err(|e| e.to_string())?;
    Ok(styles_in_rect(&wb, sheet_idx, first_row, last_row, first_col, last_col))
}

#[tauri::command]
pub fn merge_cells(sheet_idx: usize, r1: u32, c1: u32, r2: u32, c2: u32, state: State<'_, AppState>) -> Result<SheetUpdate, String> {
    let mut wb = state.workbook.lock().map_err(|e| e.to_string())?;
    apply_structural(&mut wb, sheet_idx, |sheet| sheet.merge_cells(r1, c1, r2, c2))?;
    finish_structural(&mut wb, sheet_idx)
}

#[tauri::command]
pub fn unmerge_cells(sheet_idx: usize, row: u32, col: u32, state: State<'_, AppState>) -> Result<SheetUpdate, String> {
    let mut wb = state.workbook.lock().map_err(|e| e.to_string())?;
    apply_structural(&mut wb, sheet_idx, |sheet| sheet.unmerge_at(row, col))?;
    finish_structural(&mut wb, sheet_idx)
}

fn summarize(wb: &Workbook) -> WorkbookSummary {
    WorkbookSummary {
        sheet_names: wb.sheets.iter().map(|s| s.name.clone()).collect(),
        active_sheet: wb.active_sheet,
        file_path: wb.current_file_path.clone(),
    }
}

/// Start a clean workbook (one empty sheet, no file path).
#[tauri::command]
pub fn new_workbook(state: State<'_, AppState>) -> Result<WorkbookSummary, String> {
    let mut wb = state.workbook.lock().map_err(|e| e.to_string())?;
    *wb = Workbook::blank();
    // A new workbook has no old file, so the next save must not copy its parts.
    keep_parts::forget();
    Ok(summarize(&wb))
}

/// What a save did with the parts we do not edit, for the status line.
#[derive(Serialize, Default)]
pub struct SaveReport {
    /// Kept parts, in plain words, e.g. "2 charts, 1 table".
    pub kept: String,
    /// What the save still had to drop.
    pub notes: Vec<String>,
}

/// Rename a sheet. The name must be unique and not empty.
#[tauri::command]
pub fn rename_sheet(sheet_idx: usize, name: String, state: State<'_, AppState>) -> Result<WorkbookSummary, String> {
    let mut wb = state.workbook.lock().map_err(|e| e.to_string())?;
    if sheet_idx >= wb.sheets.len() {
        return Err("Sheet index out of bounds".to_string());
    }
    let trimmed = name.trim().to_string();
    if trimmed.is_empty() {
        return Err("Sheet name cannot be empty".to_string());
    }
    if wb.sheets.iter().enumerate().any(|(i, s)| i != sheet_idx && s.name.eq_ignore_ascii_case(&trimmed)) {
        return Err("A sheet with that name already exists".to_string());
    }
    // Every formula that points at this sheet follows the new name.
    let old = wb.sheets[sheet_idx].name.clone();
    if old != trimmed {
        for sheet in &mut wb.sheets {
            for cell in sheet.cells.values_mut() {
                if cell.raw_value.starts_with('=') {
                    let updated = rename_sheet_in_formula(&cell.raw_value, &old, &trimmed);
                    if updated != cell.raw_value {
                        cell.raw_value = updated;
                    }
                }
            }
        }
        wb.sheets[sheet_idx].name = trimmed;
        wb.sheets[sheet_idx].mark_layout_changed();
        FormulaEngine::new().evaluate_workbook(&mut wb);
    }
    Ok(summarize(&wb))
}

/// Delete a sheet. The workbook always keeps at least one sheet.
#[tauri::command]
pub fn delete_sheet(sheet_idx: usize, state: State<'_, AppState>) -> Result<WorkbookSummary, String> {
    let mut wb = state.workbook.lock().map_err(|e| e.to_string())?;
    if wb.sheets.len() <= 1 {
        return Err("The workbook needs at least one sheet".to_string());
    }
    if sheet_idx >= wb.sheets.len() {
        return Err("Sheet index out of bounds".to_string());
    }
    wb.sheets.remove(sheet_idx);
    if wb.active_sheet >= wb.sheets.len() {
        wb.active_sheet = wb.sheets.len() - 1;
    }
    // Formulas that read the deleted sheet become #REF!.
    FormulaEngine::new().evaluate_workbook(&mut wb);
    Ok(summarize(&wb))
}

/// Move a sheet to a new tab position.
#[tauri::command]
pub fn move_sheet(from: usize, to: usize, state: State<'_, AppState>) -> Result<WorkbookSummary, String> {
    let mut wb = state.workbook.lock().map_err(|e| e.to_string())?;
    if from >= wb.sheets.len() || to >= wb.sheets.len() {
        return Err("Sheet index out of bounds".to_string());
    }
    if from != to {
        let sheet = wb.sheets.remove(from);
        wb.sheets.insert(to, sheet);
        wb.active_sheet = to;
        // A 3D range reads sheets in tab order, so its value may change.
        FormulaEngine::new().evaluate_workbook(&mut wb);
    }
    Ok(summarize(&wb))
}

/// Save one column width (pixels) with the sheet.
#[tauri::command]
pub fn set_col_width(sheet_idx: usize, col: u32, width: f64, state: State<'_, AppState>) -> Result<SheetUpdate, String> {
    let mut wb = state.workbook.lock().map_err(|e| e.to_string())?;
    let sheet = wb.sheets.get_mut(sheet_idx).ok_or_else(|| "Sheet index out of bounds".to_string())?;
    sheet.col_widths.insert(col, width);
    sheet.mark_layout_changed();
    Ok(base_update(sheet, false))
}

/// Save one row height (pixels) with the sheet.
#[tauri::command]
pub fn set_row_height(sheet_idx: usize, row: u32, height: f64, state: State<'_, AppState>) -> Result<SheetUpdate, String> {
    let mut wb = state.workbook.lock().map_err(|e| e.to_string())?;
    let sheet = wb.sheets.get_mut(sheet_idx).ok_or_else(|| "Sheet index out of bounds".to_string())?;
    sheet.row_heights.insert(row, height);
    sheet.mark_layout_changed();
    Ok(base_update(sheet, false))
}

/// Every value change kept for one cell, newest first.
#[tauri::command]
pub fn cell_history(sheet_idx: usize, row: u32, col: u32, state: State<'_, AppState>) -> Result<Vec<crate::model::workbook::CellChange>, String> {
    let wb = state.workbook.lock().map_err(|e| e.to_string())?;
    Ok(wb.history_for(sheet_idx, row, col))
}

/// Set the manual page breaks for a sheet. Rows are 1-based.
#[tauri::command]
pub fn set_page_breaks(sheet_idx: usize, rows: Vec<u32>, state: State<'_, AppState>) -> Result<SheetUpdate, String> {
    let mut wb = state.workbook.lock().map_err(|e| e.to_string())?;
    let sheet = wb.sheets.get_mut(sheet_idx).ok_or_else(|| "Sheet index out of bounds".to_string())?;
    let mut clean: Vec<u32> = rows.into_iter().filter(|row| *row > 1).collect();
    clean.sort_unstable();
    clean.dedup();
    sheet.row_breaks = clean;
    sheet.mark_layout_changed();
    Ok(base_update(sheet, false))
}

/// Save the frozen pane split with the sheet.
#[tauri::command]
pub fn set_freeze_panes(sheet_idx: usize, rows: u32, cols: u32, state: State<'_, AppState>) -> Result<SheetUpdate, String> {
    let mut wb = state.workbook.lock().map_err(|e| e.to_string())?;
    let sheet = wb.sheets.get_mut(sheet_idx).ok_or_else(|| "Sheet index out of bounds".to_string())?;
    sheet.freeze_row = rows;
    sheet.freeze_col = cols;
    sheet.mark_layout_changed();
    Ok(base_update(sheet, false))
}

#[tauri::command]
pub fn undo(state: State<'_, AppState>) -> Result<SheetUpdate, String> {
    let mut wb = state.workbook.lock().map_err(|e| e.to_string())?;
    if let Some(action) = wb.undo_redo.pop_undo() {
        match action {
            Action::SetCell { sheet_idx, row, col, old_cell, .. } => {
                restore_cell(&mut wb.sheets[sheet_idx], row, col, old_cell);
                let mut coords = vec![(row, col)];
                coords.extend(recalc(&mut wb, sheet_idx));
                return Ok(patch_update(&wb.sheets[sheet_idx], coords));
            }
            Action::SetRange { sheet_idx, changes } => {
                let mut coords: Vec<(u32, u32)> = changes.iter().map(|(r, c, _, _)| (*r, *c)).collect();
                for (row, col, old_cell, _) in changes {
                    restore_cell(&mut wb.sheets[sheet_idx], row, col, old_cell);
                }
                coords.extend(recalc(&mut wb, sheet_idx));
                return Ok(patch_update(&wb.sheets[sheet_idx], coords));
            }
            Action::Snapshot { sheet_idx, before, .. } => {
                wb.sheets[sheet_idx] = (*before).clone();
                wb.sheets[sheet_idx].rules_changed = true;
                wb.sheets[sheet_idx].filter_changed = true;
                wb.sheets[sheet_idx].validations_changed = true;
                wb.sheets[sheet_idx].comments_changed = true;
                recalc(&mut wb, sheet_idx);
                return Ok(full_update(&wb.sheets[sheet_idx]));
            }
        }
    }
    let active = wb.active_sheet;
    Ok(base_update(&wb.sheets[active], false))
}

#[tauri::command]
pub fn redo(state: State<'_, AppState>) -> Result<SheetUpdate, String> {
    let mut wb = state.workbook.lock().map_err(|e| e.to_string())?;
    if let Some(action) = wb.undo_redo.pop_redo() {
        match action {
            Action::SetCell { sheet_idx, row, col, new_cell, .. } => {
                restore_cell(&mut wb.sheets[sheet_idx], row, col, new_cell);
                let mut coords = vec![(row, col)];
                coords.extend(recalc(&mut wb, sheet_idx));
                return Ok(patch_update(&wb.sheets[sheet_idx], coords));
            }
            Action::SetRange { sheet_idx, changes } => {
                let mut coords: Vec<(u32, u32)> = changes.iter().map(|(r, c, _, _)| (*r, *c)).collect();
                for (row, col, _, new_cell) in changes {
                    restore_cell(&mut wb.sheets[sheet_idx], row, col, new_cell);
                }
                coords.extend(recalc(&mut wb, sheet_idx));
                return Ok(patch_update(&wb.sheets[sheet_idx], coords));
            }
            Action::Snapshot { sheet_idx, after, .. } => {
                wb.sheets[sheet_idx] = (*after).clone();
                wb.sheets[sheet_idx].rules_changed = true;
                wb.sheets[sheet_idx].filter_changed = true;
                wb.sheets[sheet_idx].validations_changed = true;
                wb.sheets[sheet_idx].comments_changed = true;
                recalc(&mut wb, sheet_idx);
                return Ok(full_update(&wb.sheets[sheet_idx]));
            }
        }
    }
    let active = wb.active_sheet;
    Ok(base_update(&wb.sheets[active], false))
}

fn backups_dir(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("Could not resolve app data dir: {}", e))?
        .join("backups");
    std::fs::create_dir_all(&dir).map_err(|e| format!("Could not create backups dir: {}", e))?;
    Ok(dir)
}

/// Folder for local version history, next to the backups folder.
fn versions_root(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?
        .join("versions");
    std::fs::create_dir_all(&dir).map_err(|e| format!("Could not create versions dir: {}", e))?;
    Ok(dir)
}

/// Keep a copy of the file as it is now. Call after a successful save.
#[tauri::command]
pub fn version_snapshot(app: AppHandle, file_path: String) -> Result<VersionInfo, String> {
    let root = versions_root(&app)?;
    versions::snapshot(&root, &file_path, 20)
}

/// Every kept version of one workbook, newest first.
#[tauri::command]
pub fn version_list(app: AppHandle, file_path: String) -> Vec<VersionInfo> {
    match versions_root(&app) {
        Ok(root) => versions::list(&root, &file_path),
        Err(_) => Vec::new(),
    }
}

/// Put a version back on disk. The current file is copied to backups first.
#[tauri::command]
pub fn version_restore(app: AppHandle, file_path: String, id: String) -> Result<(), String> {
    let root = versions_root(&app)?;
    let _ = backup_file(&app, &file_path);
    versions::restore(&root, &file_path, &id)
}

/// Write one version to another path, without touching the open file.
#[tauri::command]
pub fn version_copy_out(app: AppHandle, file_path: String, id: String, target: String) -> Result<(), String> {
    let root = versions_root(&app)?;
    versions::copy_out(&root, &file_path, &id, &target)
}

/// Copy a file into the backups folder before we touch it. Keeps the newest 5.
fn backup_file(app: &AppHandle, source: &str) -> Option<String> {
    let path = Path::new(source);
    if !path.is_file() {
        return None;
    }
    let dir = backups_dir(app).ok()?;
    let stem = path.file_stem()?.to_string_lossy().to_string();
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
    let target = dir.join(format!("{}-{}.xlsx", stem, stamp));
    std::fs::copy(path, &target).ok()?;

    let prefix = format!("{}-", stem);
    let mut mine: Vec<PathBuf> = std::fs::read_dir(&dir)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .filter(|p| {
            p.file_name()
                .map(|n| n.to_string_lossy().starts_with(&prefix))
                .unwrap_or(false)
        })
        .collect();
    mine.sort();
    while mine.len() > 5 {
        let old = mine.remove(0);
        let _ = std::fs::remove_file(old);
    }

    Some(target.to_string_lossy().to_string())
}

fn recovery_file(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("Could not resolve app data dir: {}", e))?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("Could not create app data dir: {}", e))?;
    Ok(dir.join("recovery.xlsx"))
}

#[derive(Serialize)]
pub struct RecoveryInfo {
    pub exists: bool,
    pub path: String,
    pub modified_ms: u64,
}

/// Write the open workbook to a recovery file (used by autosave).
#[tauri::command]
pub fn save_recovery(app: AppHandle, state: State<'_, AppState>) -> Result<String, String> {
    let path = recovery_file(&app)?;
    let wb = state.workbook.lock().map_err(|e| e.to_string())?;
    save_workbook_to_xlsx(&wb, &path.to_string_lossy())?;
    Ok(path.to_string_lossy().to_string())
}

#[tauri::command]
pub fn recovery_info(app: AppHandle) -> Result<RecoveryInfo, String> {
    let path = recovery_file(&app)?;
    let exists = path.is_file();
    let modified_ms = std::fs::metadata(&path)
        .ok()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    Ok(RecoveryInfo {
        exists,
        path: path.to_string_lossy().to_string(),
        modified_ms,
    })
}

/// Open the autosaved recovery file as the current workbook (no file path).
#[tauri::command]
pub fn load_recovery(app: AppHandle, state: State<'_, AppState>) -> Result<WorkbookSummary, String> {
    let path = recovery_file(&app)?;
    if !path.is_file() {
        return Err("No recovery file found".to_string());
    }
    let mut loaded = load_workbook_from_xlsx(&path.to_string_lossy())?;
    loaded.current_file_path = None;
    FormulaEngine::new().evaluate_workbook(&mut loaded);
    let summary = summarize(&loaded);
    let mut wb = state.workbook.lock().map_err(|e| e.to_string())?;
    *wb = loaded;
    Ok(summary)
}

#[tauri::command]
pub fn clear_recovery(app: AppHandle) -> Result<(), String> {
    let path = recovery_file(&app)?;
    if path.is_file() {
        std::fs::remove_file(&path).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Write text (HTML or CSV export) to a file the user picked.
#[tauri::command]
pub fn write_text_file(path: String, contents: String) -> Result<(), String> {
    if let Some(parent) = Path::new(&path).parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
    }
    std::fs::write(&path, contents).map_err(|e| e.to_string())
}

/// Base64 for a data URL. Our own copy keeps the dependency list short.
fn base64_encode(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((bytes.len() + 2) / 3 * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 { TABLE[((n >> 6) & 63) as usize] as char } else { '=' });
        out.push(if chunk.len() > 2 { TABLE[(n & 63) as usize] as char } else { '=' });
    }
    out
}

/// MIME type from the file name, so the webview knows how to read the bytes.
fn mime_for(path: &str) -> &'static str {
    let ext = Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        "svg" => "image/svg+xml",
        "mp4" | "m4v" => "video/mp4",
        "webm" => "video/webm",
        "ogv" | "ogg" => "video/ogg",
        "mov" => "video/quicktime",
        _ => "application/octet-stream",
    }
}

/// A picture or a video as a data URL, for a media cell (extra A).
#[tauri::command]
pub fn read_file_data_url(path: String, max_bytes: u64) -> Result<String, String> {
    let meta = std::fs::metadata(&path).map_err(|e| format!("Cannot read {}: {}", path, e))?;
    if meta.len() > max_bytes {
        return Err(format!(
            "That file is {:.1} MB. The limit is {:.0} MB.",
            meta.len() as f64 / (1024.0 * 1024.0),
            max_bytes as f64 / (1024.0 * 1024.0)
        ));
    }
    let bytes = std::fs::read(&path).map_err(|e| format!("Cannot read {}: {}", path, e))?;
    Ok(format!("data:{};base64,{}", mime_for(&path), base64_encode(&bytes)))
}

/// Open a file with the system default app (used for the HTML export).
#[tauri::command]
pub fn open_path_external(path: String) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    let mut cmd = {
        let mut c = std::process::Command::new("cmd");
        c.args(["/C", "start", "", &path]);
        c
    };
    #[cfg(target_os = "macos")]
    let mut cmd = {
        let mut c = std::process::Command::new("open");
        c.arg(&path);
        c
    };
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut cmd = {
        let mut c = std::process::Command::new("xdg-open");
        c.arg(&path);
        c
    };
    cmd.spawn().map(|_| ()).map_err(|e| e.to_string())
}

/// Parse RFC 4180 style CSV text into rows of fields.
fn parse_csv(text: &str) -> Vec<Vec<String>> {
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();

    while let Some(ch) = chars.next() {
        if quoted {
            if ch == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    field.push('"');
                } else {
                    quoted = false;
                }
            } else {
                field.push(ch);
            }
            continue;
        }
        match ch {
            '"' if field.is_empty() => quoted = true,
            ',' => {
                row.push(field.clone());
                field.clear();
            }
            '\n' => {
                row.push(field.clone());
                field.clear();
                rows.push(std::mem::take(&mut row));
            }
            '\r' => {}
            _ => field.push(ch),
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push(row);
    }
    rows
}

/// Load a CSV file into a sheet (replaces the sheet contents).
#[tauri::command]
pub fn import_csv_file(file_path: String, sheet_idx: usize, state: State<'_, AppState>) -> Result<SheetUpdate, String> {
    let bytes = std::fs::read(&file_path).map_err(|e| format!("Could not read file: {}", e))?;
    let text = String::from_utf8_lossy(&bytes);
    let rows = parse_csv(text.trim_start_matches('\u{feff}'));

    let mut wb = state.workbook.lock().map_err(|e| e.to_string())?;
    if sheet_idx >= wb.sheets.len() {
        return Err("Sheet index out of bounds".to_string());
    }
    {
        let sheet = &mut wb.sheets[sheet_idx];
        sheet.cells.clear();
        sheet.max_row = 100;
        sheet.max_col = 26;
        for (r, row) in rows.iter().enumerate() {
            for (c, field) in row.iter().enumerate() {
                if !field.is_empty() {
                    sheet.set_cell_value((r + 1) as u32, (c + 1) as u32, field.clone());
                }
            }
        }
    }
    FormulaEngine::new().evaluate_workbook(&mut wb);
    Ok(full_update(&wb.sheets[sheet_idx]))
}

#[tauri::command]
pub fn open_xlsx_file(file_path: String, app: AppHandle, state: State<'_, AppState>) -> Result<WorkbookSummary, String> {
    // Keep a copy before the workbook is replaced, so nothing is ever lost.
    let _ = backup_file(&app, &file_path);

    // Keep the original file in memory, so a save can copy back the parts we do
    // not edit: charts, comments, tables and a macro.
    let bytes = std::fs::read(&file_path).map_err(|e| format!("Could not read file: {}", e))?;
    // The whole reader, so an .xls, .xlsb or .ods also opens (values, formulas
    // and formats that those formats hold).
    let mut loaded_wb = crate::io::xlsx_reader::load_workbook_from_xlsx(&file_path)?;
    if is_ooxml(&file_path) {
        keep_parts::remember(bytes);
    } else {
        // An .xls, .xlsb or .ods is not our zip: its parts must not be copied
        // into the new .xlsx, or the saved file would be broken.
        keep_parts::forget();
    }
    let engine = FormulaEngine::new();
    engine.evaluate_workbook(&mut loaded_wb);

    let summary = WorkbookSummary {
        sheet_names: loaded_wb.sheets.iter().map(|s| s.name.clone()).collect(),
        active_sheet: 0,
        file_path: Some(file_path),
    };

    let mut wb = state.workbook.lock().map_err(|e| e.to_string())?;
    *wb = loaded_wb;

    Ok(summary)
}

#[tauri::command]
pub fn save_xlsx_file(file_path: String, app: AppHandle, state: State<'_, AppState>) -> Result<SaveReport, String> {
    let mut wb = state.workbook.lock().map_err(|e| e.to_string())?;
    // Back up the old file before we write over it.
    let _ = backup_file(&app, &file_path);

    let plain = save_workbook_to_bytes(&wb)?;
    let mut report = SaveReport::default();
    let bytes = match keep_parts::original() {
        Some(original) => {
            let is_xlsm = file_path.to_ascii_lowercase().ends_with(".xlsm");
            // A sheet whose rows or columns moved may have a kept rule on a
            // range that no longer means the same cells.
            let moved: Vec<String> = wb
                .sheets
                .iter()
                .filter(|sheet| sheet.structure_changed)
                .map(|sheet| sheet.name.clone())
                .collect();
            match keep_parts::merge_with_sheets(&plain, &original, is_xlsm, &moved, &wb.sheets) {
                Ok((merged, kept)) => {
                    report.kept = kept.describe();
                    report.notes = kept.notes.clone();
                    merged
                }
                Err(err) => {
                    // Better a plain file than no file. The backup holds the old
                    // one, and the user is told what the save could not copy.
                    report.notes.push(format!("the extra parts were not copied ({})", err));
                    plain
                }
            }
        }
        None => {
            // A new workbook has no old file to merge with, but its comments
            // still need their own parts in the saved file.
            if wb.sheets.iter().any(|sheet| !sheet.comments.is_empty()) {
                let is_xlsm = file_path.to_ascii_lowercase().ends_with(".xlsm");
                match keep_parts::merge_with_sheets(&plain, &plain, is_xlsm, &[], &wb.sheets) {
                    Ok((merged, kept)) => {
                        report.kept = kept.describe();
                        report.notes = kept.notes.clone();
                        merged
                    }
                    Err(err) => {
                        report.notes.push(format!("the extra parts were not copied ({})", err));
                        plain
                    }
                }
            } else {
                plain
            }
        }
    };

    std::fs::write(&file_path, bytes.clone()).map_err(|e| e.to_string())?;
    // The saved file is now the truth for the next save.
    keep_parts::remember(bytes);
    wb.current_file_path = Some(file_path);
    Ok(report)
}

#[tauri::command]
pub fn switch_active_sheet(sheet_idx: usize, state: State<'_, AppState>) -> Result<SheetUpdate, String> {
    let mut wb = state.workbook.lock().map_err(|e| e.to_string())?;
    if sheet_idx >= wb.sheets.len() {
        return Err("Sheet index out of bounds".to_string());
    }
    wb.active_sheet = sheet_idx;
    Ok(full_update(&wb.sheets[sheet_idx]))
}

#[tauri::command]
pub fn create_new_sheet(name: String, state: State<'_, AppState>) -> Result<WorkbookSummary, String> {
    let mut wb = state.workbook.lock().map_err(|e| e.to_string())?;
    let sheet_name = if name.trim().is_empty() {
        format!("Sheet{}", wb.sheets.len() + 1)
    } else {
        name
    };
    wb.sheets.push(SheetData::new(sheet_name));
    wb.active_sheet = wb.sheets.len() - 1;
    // A formula that pointed at a sheet with this name now finds it.
    FormulaEngine::new().evaluate_workbook(&mut wb);

    Ok(WorkbookSummary {
        sheet_names: wb.sheets.iter().map(|s| s.name.clone()).collect(),
        active_sheet: wb.active_sheet,
        file_path: wb.current_file_path.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::{base64_encode, base_update, full_update, mime_for, parse_csv, patch_update};

    #[test]
    fn base64_and_mime_make_a_data_url() {
        assert_eq!(base64_encode(b"hello"), "aGVsbG8=");
        assert_eq!(base64_encode(b"a"), "YQ==");
        assert_eq!(base64_encode(b"ab"), "YWI=");
        assert_eq!(base64_encode(b""), "");
        assert_eq!(mime_for("C:/pics/a.PNG"), "image/png");
        assert_eq!(mime_for("clip.webm"), "video/webm");
        assert_eq!(mime_for("notes.txt"), "application/octet-stream");
    }

    #[test]
    fn data_url_reads_a_small_picture() {
        let path = std::env::temp_dir().join("ledger-data-url-test.png");
        std::fs::write(&path, [0x89u8, 0x50, 0x4e, 0x47]).unwrap();
        let name = path.to_string_lossy().to_string();
        let url = super::read_file_data_url(name.clone(), 1024).unwrap();
        assert!(url.starts_with("data:image/png;base64,"), "got {}", url);
        // One byte over the limit is refused, with a plain message.
        let refused = super::read_file_data_url(name, 2).unwrap_err();
        assert!(refused.contains("limit"), "got {}", refused);
        let _ = std::fs::remove_file(&path);
    }
    use crate::model::sheet::SheetData;

    #[test]
    fn patch_update_sends_only_changed_cells() {
        let mut sheet = SheetData::new("S".to_string());
        sheet.set_cell_value(1, 1, "1".to_string());
        sheet.set_cell_value(2, 2, "2".to_string());
        let update = patch_update(&sheet, vec![(1, 1), (2, 2), (1, 1)]);
        assert_eq!(update.cells.len(), 2, "duplicates are dropped");
        assert!(!update.reset);
        assert_eq!(update.name, "S");
    }

    #[test]
    fn one_edit_in_a_big_sheet_stays_small_and_fast() {
        use crate::formula::eval::FormulaEngine;

        let mut sheet = SheetData::new("Big".to_string());
        for row in 1..=500u32 {
            for col in 1..=20u32 {
                sheet.set_cell_value(row, col, format!("{}", row * col));
            }
        }
        for row in 1..=200u32 {
            sheet.set_cell_value(row, 21, format!("=A{}*2", row));
        }

        // Write the formulas once, so the timed edit has settled values.
        let engine = FormulaEngine::new();
        engine.evaluate_sheet(&mut sheet);

        sheet.set_cell_value(1, 1, "999".to_string());
        let started = std::time::Instant::now();
        let recomputed = engine.evaluate_sheet(&mut sheet);
        let elapsed = started.elapsed();

        let mut coords = vec![(1u32, 1u32)];
        coords.extend(recomputed.iter().cloned());
        let update = patch_update(&sheet, coords);

        assert_eq!(update.cells.len(), 2, "one edit plus its dependent");
        assert_eq!(recomputed, vec![(1, 21)]);
        println!("big sheet edit: {:?}", elapsed);
        assert!(elapsed.as_millis() < 100, "one edit took {:?}", elapsed);
    }

    #[test]
    fn full_update_carries_every_cell_and_resets() {
        let mut sheet = SheetData::new("T".to_string());
        sheet.set_cell_value(3, 3, "x".to_string());
        let update = full_update(&sheet);
        assert!(update.reset);
        assert_eq!(update.cells.len(), 1);
        assert_eq!(update.cells[0].row, 3);
        assert!(base_update(&sheet, false).cells.is_empty());
    }

    #[test]
    fn csv_handles_quotes_and_commas() {
        let rows = parse_csv("a,b\r\n\"x,1\",\"he said \"\"hi\"\"\"\r\n");
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0], vec!["a".to_string(), "b".to_string()]);
        assert_eq!(rows[1], vec!["x,1".to_string(), "he said \"hi\"".to_string()]);
    }

    #[test]
    fn csv_keeps_newlines_inside_quotes() {
        let rows = parse_csv("\"line1\nline2\",2\n");
        assert_eq!(rows[0][0], "line1\nline2");
        assert_eq!(rows[0][1], "2");
    }

    #[test]
    fn csv_empty_and_plain_rows() {
        let rows = parse_csv("1,,3\n");
        assert_eq!(rows[0], vec!["1".to_string(), "".to_string(), "3".to_string()]);
        assert_eq!(parse_csv("").len(), 0);
    }
}

/// One row in the app's own file dialog: a folder or a spreadsheet file.
#[derive(Serialize)]
pub struct FolderEntry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
}

/// What the app's own file dialog needs to draw one folder.
#[derive(Serialize)]
pub struct FolderListing {
    pub path: String,
    pub parent: Option<String>,
    pub home: String,
    pub roots: Vec<FolderEntry>,
    pub entries: Vec<FolderEntry>,
}

fn home_folder() -> String {
    std::env::var("USERPROFILE")
        .or_else(|_| std::env::var("HOME"))
        .unwrap_or_else(|_| "C:\\".to_string())
}

/// True for an .xlsx/.xlsm zip, whose parts a save can keep.
fn is_ooxml(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.ends_with(".xlsx") || lower.ends_with(".xlsm")
}

/// True for the file types Ledge can open or save.
fn is_spreadsheet(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    [".xlsx", ".xlsm", ".xls", ".xlsb", ".ods", ".csv", ".html", ".json"]
        .iter()
        .any(|ext| lower.ends_with(ext))
}

/// Folders, drives and spreadsheet files in one folder.
/// The app's own dialog uses this, so the popups can follow the Ledge theme.
#[tauri::command]
pub fn list_folder(path: Option<String>) -> Result<FolderListing, String> {
    let home = home_folder();
    let start = match path {
        Some(p) if !p.trim().is_empty() => PathBuf::from(p),
        _ => PathBuf::from(&home),
    };
    let dir = if start.is_dir() { start } else { PathBuf::from(&home) };

    let read = std::fs::read_dir(&dir).map_err(|e| format!("Cannot read {}: {}", dir.display(), e))?;
    let mut entries = Vec::new();
    for item in read.flatten() {
        let name = item.file_name().to_string_lossy().to_string();
        if name.starts_with('.') {
            continue;
        }
        let is_dir = item.file_type().map(|kind| kind.is_dir()).unwrap_or(false);
        if !is_dir && !is_spreadsheet(&name) {
            continue;
        }
        entries.push(FolderEntry {
            name,
            path: item.path().to_string_lossy().to_string(),
            is_dir,
        });
    }
    entries.sort_by(|a, b| match (a.is_dir, b.is_dir) {
        (true, false) => std::cmp::Ordering::Less,
        (false, true) => std::cmp::Ordering::Greater,
        _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
    });

    // Drive letters C..Z that exist. A and B are skipped: a floppy drive check
    // can block for seconds on old hardware.
    let mut roots = Vec::new();
    for letter in b'C'..=b'Z' {
        let root = format!("{}:\\", letter as char);
        if Path::new(&root).exists() {
            roots.push(FolderEntry {
                name: root.clone(),
                path: root,
                is_dir: true,
            });
        }
    }

    Ok(FolderListing {
        path: dir.to_string_lossy().to_string(),
        parent: dir
            .parent()
            .map(|p| p.to_string_lossy().to_string())
            .filter(|p| !p.is_empty()),
        home,
        roots,
        entries,
    })
}

/// Compare two .xlsx files and return the cells whose text differs.
#[tauri::command]
pub fn diff_workbooks(left: String, right: String) -> Result<crate::io::diff::DiffReport, String> {
    crate::io::diff::diff_files(&left, &right)
}

/// What a workbook holds that a save would drop: charts, comments, macros and so on.
#[tauri::command]
pub fn file_health(path: String) -> Result<FileHealth, String> {
    inspect(Path::new(&path))
}

/// One theme file on disk.
#[derive(Serialize)]
pub struct ThemeFile {
    pub file: String,
    pub json: String,
}

fn themes_folder(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("No app data dir: {}", e))?
        .join("themes");
    std::fs::create_dir_all(&dir).map_err(|e| format!("Cannot create theme folder: {}", e))?;
    Ok(dir)
}

/// Only plain file names: no folders, no drives, no `..` games.
fn theme_stem(name: &str) -> Result<String, String> {
    let stem = name.trim().trim_end_matches(".json").to_string();
    if stem.is_empty() {
        return Err("The theme needs a name".to_string());
    }
    let clean: String = stem
        .chars()
        .map(|ch| if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' || ch == ' ' { ch } else { '-' })
        .collect();
    let clean = clean.trim().to_string();
    if clean.is_empty() {
        return Err("The theme name has no usable letters".to_string());
    }
    Ok(clean)
}

/// Every theme file the user has added, with its text.
#[tauri::command]
pub fn list_themes(app: AppHandle) -> Result<Vec<ThemeFile>, String> {
    let dir = themes_folder(&app)?;
    let mut themes = Vec::new();
    let read = std::fs::read_dir(&dir).map_err(|e| format!("Cannot read theme folder: {}", e))?;
    for item in read.flatten() {
        let path = item.path();
        if path.extension().and_then(|ext| ext.to_str()).map(|ext| !ext.eq_ignore_ascii_case("json")).unwrap_or(true) {
            continue;
        }
        let file = item.file_name().to_string_lossy().to_string();
        if let Ok(json) = std::fs::read_to_string(&path) {
            themes.push(ThemeFile { file, json });
        }
    }
    themes.sort_by(|a, b| a.file.to_lowercase().cmp(&b.file.to_lowercase()));
    Ok(themes)
}

/// Write a theme file into the app's theme folder and return its path.
#[tauri::command]
pub fn save_theme(app: AppHandle, name: String, json: String) -> Result<String, String> {
    let dir = themes_folder(&app)?;
    let stem = theme_stem(&name)?;
    let path = dir.join(format!("{}.json", stem));
    std::fs::write(&path, json).map_err(|e| format!("Cannot write the theme: {}", e))?;
    Ok(path.to_string_lossy().to_string())
}

/// Remove a theme file by its file name.
#[tauri::command]
pub fn delete_theme(app: AppHandle, file: String) -> Result<(), String> {
    let dir = themes_folder(&app)?;
    if file.contains('/') || file.contains('\\') || file.contains("..") {
        return Err("Bad theme file name".to_string());
    }
    std::fs::remove_file(dir.join(file)).map_err(|e| format!("Cannot remove the theme: {}", e))
}

/// The folder that holds theme files, for the "Open themes folder" button.
#[tauri::command]
pub fn themes_path(app: AppHandle) -> Result<String, String> {
    Ok(themes_folder(&app)?.to_string_lossy().to_string())
}

/// Read a text file the user picked, for importing a theme.
#[tauri::command]
pub fn read_text_file(path: String) -> Result<String, String> {
    std::fs::read_to_string(&path).map_err(|e| format!("Cannot read {}: {}", path, e))
}

/// Write the debug log text to a file in the app data dir and return its path.
#[tauri::command]
pub fn save_debug_log(content: String, app: AppHandle) -> Result<String, String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("Could not resolve app data dir: {}", e))?;
    let logs_dir = dir.join("logs");
    std::fs::create_dir_all(&logs_dir).map_err(|e| format!("Could not create logs dir: {}", e))?;

    let ts = chrono::Local::now().format("%Y%m%d-%H%M%S").to_string();
    let path = logs_dir.join(format!("debug-{}.log", ts));
    std::fs::write(&path, content).map_err(|e| format!("Could not write log file: {}", e))?;
    Ok(path.to_string_lossy().to_string())
}
