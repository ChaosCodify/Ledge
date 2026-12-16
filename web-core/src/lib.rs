// Ledge's engine for the browser.
//
// This crate reuses the desktop model, formula engine and xlsx reader/writer
// unchanged. It has no file system and no network: the page sends one JSON
// request and gets one JSON answer back.
//
// The page calls `ledger_call` with a UTF-8 JSON string. The answer is a
// 4-byte little-endian length, then the UTF-8 JSON. Free it with `ledger_free`.

#[path = "../../src-tauri/src/model/mod.rs"]
pub mod model;
#[path = "../../src-tauri/src/formula/mod.rs"]
pub mod formula;
#[path = "../../src-tauri/src/io/xlsx_reader.rs"]
pub mod xlsx_reader;
#[path = "../../src-tauri/src/io/xlsx_writer.rs"]
pub mod xlsx_writer;
// The same two files the desktop app uses: what a file holds, and the parts a
// save copies back (charts, comments, tables, a macro).
#[path = "../../src-tauri/src/io/file_health.rs"]
pub mod file_health;
#[path = "../../src-tauri/src/io/keep_blocks.rs"]
pub mod keep_blocks;
#[path = "../../src-tauri/src/io/keep_parts.rs"]
pub mod keep_parts;
#[path = "../../src-tauri/src/io/sheet_patch.rs"]
pub mod sheet_patch;
#[path = "../../src-tauri/src/io/color_rules.rs"]
pub mod color_rules;
#[path = "../../src-tauri/src/io/filter.rs"]
pub mod filter;
#[path = "../../src-tauri/src/io/validation.rs"]
pub mod validation;
#[path = "../../src-tauri/src/io/comments.rs"]
pub mod comments;

/// The shared modules say `crate::io::...`. Keep those names working here.
pub mod io {
    pub use crate::{
        color_rules, comments, file_health, filter, keep_blocks, keep_parts, sheet_patch, validation,
        xlsx_reader, xlsx_writer,
    };
}

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

use formula::eval::FormulaEngine;
use formula::sheet_names::rename_sheet_in_formula;
use model::cell::CellData;
use model::sheet::SheetData;
use model::undo_redo::Action;
use model::workbook::Workbook;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Serialize)]
struct WorkbookSummary {
    sheet_names: Vec<String>,
    active_sheet: usize,
    file_path: Option<String>,
}

#[derive(Serialize, Clone)]
struct CellPatch {
    row: u32,
    col: u32,
    cell: CellData,
}

#[derive(Serialize)]
struct SheetUpdate {
    name: String,
    max_row: u32,
    max_col: u32,
    row_heights: HashMap<u32, f64>,
    col_widths: HashMap<u32, f64>,
    freeze_row: u32,
    freeze_col: u32,
    merged: Vec<(u32, u32, u32, u32)>,
    row_breaks: Vec<u32>,
    color_rules: Vec<model::color_rule::ColorRule>,
    filter_range: String,
    filter_columns: Vec<model::filter::FilterColumn>,
    validations: Vec<model::validation::DataValidation>,
    comments: Vec<model::comment::Comment>,
    hidden_rows: Vec<u32>,
    reset: bool,
    cells: Vec<CellPatch>,
    removed: Vec<(u32, u32)>,
}

#[derive(Deserialize)]
struct CellEdit {
    row: u32,
    col: u32,
    #[serde(default)]
    raw_value: Option<String>,
    #[serde(default)]
    format: Option<model::cell::CellFormat>,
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
        hidden_rows: model::filter::hidden_rows(sheet),
        reset,
        cells: Vec::new(),
        removed: Vec::new(),
    }
}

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

fn summarize(wb: &Workbook) -> WorkbookSummary {
    WorkbookSummary {
        sheet_names: wb.sheets.iter().map(|s| s.name.clone()).collect(),
        active_sheet: wb.active_sheet,
        file_path: wb.current_file_path.clone(),
    }
}

fn apply_structural<F>(wb: &mut Workbook, sheet_idx: usize, edit: F) -> Result<(), String>
where
    F: FnOnce(&mut SheetData),
{
    let before = {
        let sheet = wb
            .sheets
            .get_mut(sheet_idx)
            .ok_or_else(|| "Sheet index out of bounds".to_string())?;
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
/// on screen, which is the sheet whose `SheetUpdate` the page receives.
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

// ---- base64, for xlsx bytes on their way through JSON ----

fn b64_encode(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((bytes.len() + 2) / 3 * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((n >> 6) & 63) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(n & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}

fn b64_decode(text: &str) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    let mut buffer = 0u32;
    let mut bits = 0u32;
    for ch in text.bytes() {
        let value = match ch {
            b'A'..=b'Z' => ch - b'A',
            b'a'..=b'z' => ch - b'a' + 26,
            b'0'..=b'9' => ch - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => break,
            b'\n' | b'\r' | b' ' => continue,
            _ => return Err("The file bytes are not valid base64".to_string()),
        } as u32;
        buffer = (buffer << 6) | value;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buffer >> bits) as u8);
            buffer &= (1 << bits) - 1;
        }
    }
    Ok(out)
}

// ---- CSV import, the same rules as the desktop ----

fn parse_csv(text: &str) -> Vec<Vec<String>> {
    let clean = text.trim_start_matches('\u{feff}');
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = clean.chars().peekable();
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
                row.push(std::mem::take(&mut field));
            }
            '\r' => {}
            '\n' => {
                row.push(std::mem::take(&mut field));
                rows.push(std::mem::take(&mut row));
            }
            _ => field.push(ch),
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push(row);
    }
    rows
}

// ---- the workbook in memory ----

static WORKBOOK: Mutex<Option<Workbook>> = Mutex::new(None);

fn with_wb<T>(run: impl FnOnce(&mut Workbook) -> Result<T, String>) -> Result<T, String> {
    let mut guard = WORKBOOK.lock().map_err(|e| e.to_string())?;
    if guard.is_none() {
        *guard = Some(Workbook::blank());
    }
    let wb = guard.as_mut().ok_or_else(|| "No workbook".to_string())?;
    run(wb)
}

fn num(args: &Value, key: &str) -> Result<u32, String> {
    args.get(key)
        .and_then(|v| v.as_u64())
        .map(|v| v as u32)
        .ok_or_else(|| format!("Missing {}", key))
}

fn text(args: &Value, key: &str) -> String {
    args.get(key)
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string()
}

fn to_value<T: Serialize>(value: &T) -> Result<Value, String> {
    serde_json::to_value(value).map_err(|e| e.to_string())
}

// ---- one entry point for every command ----

fn dispatch(cmd: &str, args: &Value) -> Result<Value, String> {
    match cmd {
        "get_workbook_info" => with_wb(|wb| to_value(&summarize(wb))),

        "get_sheet_data" => {
            let idx = num(args, "sheetIdx")? as usize;
            with_wb(|wb| {
                let sheet = wb
                    .sheets
                    .get(idx)
                    .ok_or_else(|| "Sheet index out of bounds".to_string())?;
                to_value(sheet)
            })
        }

        "new_workbook" => with_wb(|wb| {
            *wb = Workbook::blank();
            // A new workbook has no old file, so the next save must not copy its
            // parts into it.
            keep_parts::forget();
            to_value(&summarize(wb))
        }),

        "file_health" => match keep_parts::original() {
            Some(bytes) => to_value(&file_health::inspect_bytes(&bytes)?),
            None => to_value(&file_health::FileHealth::default()),
        },

        "open_xlsx_bytes" => {
            let bytes = b64_decode(&text(args, "base64"))?;
            let label = text(args, "label");
            let mut loaded = xlsx_reader::load_workbook_from_bytes(&bytes, &label)?;
            FormulaEngine::new().evaluate_workbook(&mut loaded);
            loaded.current_file_path = Some(label);
            let summary = summarize(&loaded);
            // Keep the opened file, so a save can copy back the parts we do not
            // edit. A file we cannot read never reaches this line.
            keep_parts::remember(bytes);
            with_wb(|wb| {
                *wb = loaded;
                to_value(&summary)
            })
        }

        "save_xlsx_bytes" => {
            // Autosave passes keep: false: it only needs the cells back.
            let keep = args.get("keep").and_then(|v| v.as_bool()).unwrap_or(true);
            let xlsm = args.get("xlsm").and_then(|v| v.as_bool()).unwrap_or(false);
            with_wb(|wb| {
                let plain = xlsx_writer::save_workbook_to_bytes(wb)?;
                let mut kept_text = String::new();
                let mut notes: Vec<String> = Vec::new();
                let bytes = if !keep {
                    plain
                } else {
                    let moved: Vec<String> = wb
                        .sheets
                        .iter()
                        .filter(|sheet| sheet.structure_changed)
                        .map(|sheet| sheet.name.clone())
                        .collect();
                    match keep_parts::original() {
                        Some(original) => match keep_parts::merge_with_sheets(&plain, &original, xlsm, &moved, &wb.sheets) {
                            Ok((merged, kept)) => {
                                kept_text = kept.describe();
                                notes = kept.notes.clone();
                                merged
                            }
                            Err(error) => {
                                notes.push(format!("the extra parts were not copied ({})", error));
                                plain
                            }
                        },
                        None => {
                            // A new workbook has no old file to merge with, but
                            // its comments still need their own parts.
                            if wb.sheets.iter().any(|sheet| !sheet.comments.is_empty()) {
                                match keep_parts::merge_with_sheets(&plain, &plain, xlsm, &moved, &wb.sheets) {
                                    Ok((merged, kept)) => {
                                        kept_text = kept.describe();
                                        notes = kept.notes.clone();
                                        merged
                                    }
                                    Err(error) => {
                                        notes.push(format!("the extra parts were not copied ({})", error));
                                        plain
                                    }
                                }
                            } else {
                                plain
                            }
                        }
                    }
                };
                if keep {
                    keep_parts::remember(bytes.clone());
                }
                Ok(json!({ "base64": b64_encode(&bytes), "kept": kept_text, "notes": notes }))
            })
        }

        "edit_cells" => {
            let idx = num(args, "sheetIdx")? as usize;
            let edits: Vec<CellEdit> = serde_json::from_value(args.get("edits").cloned().unwrap_or(json!([])))
                .map_err(|e| format!("Bad edits: {}", e))?;
            with_wb(|wb| {
                if idx >= wb.sheets.len() {
                    return Err("Sheet index out of bounds".to_string());
                }
                let mut changes: Vec<(u32, u32, Option<CellData>, Option<CellData>)> = Vec::new();
                for edit in edits {
                    let old_cell = wb.sheets[idx].get_cell(edit.row, edit.col).cloned();
                    if let Some(raw) = edit.raw_value {
                        wb.sheets[idx].set_user_input(edit.row, edit.col, raw);
                    }
                    if let Some(format) = edit.format {
                        wb.sheets[idx].set_cell_format(edit.row, edit.col, format);
                    }
                    let new_cell = wb.sheets[idx].get_cell(edit.row, edit.col).cloned();
                    if old_cell != new_cell {
                        let before = old_cell.as_ref().map(|c| c.raw_value.clone()).unwrap_or_default();
                        let after = new_cell.as_ref().map(|c| c.raw_value.clone()).unwrap_or_default();
                        wb.record_change(idx, edit.row, edit.col, &before, &after);
                        changes.push((edit.row, edit.col, old_cell, new_cell));
                    }
                }
                let mut coords: Vec<(u32, u32)> = Vec::new();
                if !changes.is_empty() {
                    coords.extend(changes.iter().map(|(row, col, _, _)| (*row, *col)));
                    wb.undo_redo.push(Action::SetRange {
                        sheet_idx: idx,
                        changes,
                    });
                    coords.extend(recalc(wb, idx));
                }
                to_value(&patch_update(&wb.sheets[idx], coords))
            })
        }

        "reorder_rows" => {
            let idx = num(args, "sheetIdx")? as usize;
            let first_row = num(args, "firstRow")?;
            let last_row = num(args, "lastRow")?;
            let first_col = num(args, "firstCol")?;
            let last_col = num(args, "lastCol")?;
            let sources: Vec<Option<u32>> = args
                .get("sources")
                .and_then(|v| v.as_array())
                .map(|list| list.iter().map(|v| v.as_u64().map(|n| n as u32)).collect())
                .unwrap_or_default();
            with_wb(|wb| {
                wb.reorder_rows(idx, first_row, last_row, first_col, last_col, &sources)?;
                let update = finish_structural(wb, idx)?;
                to_value(&update)
            })
        }

        "set_color_rules" => {
            let idx = num(args, "sheetIdx")? as usize;
            let rules: Vec<model::color_rule::ColorRule> =
                serde_json::from_value(args.get("rules").cloned().unwrap_or(json!([])))
                    .map_err(|e| format!("Bad rules: {}", e))?;
            with_wb(|wb| {
                if idx >= wb.sheets.len() {
                    return Err("Sheet index out of bounds".to_string());
                }
                let clean = model::color_rule::normalize_rules(rules)?;
                let before = wb.sheets[idx].clone();
                wb.sheets[idx].color_rules = clean;
                wb.sheets[idx].rules_changed = true;
                let after = wb.sheets[idx].clone();
                wb.undo_redo.push(Action::Snapshot {
                    sheet_idx: idx,
                    before: Box::new(before),
                    after: Box::new(after),
                });
                to_value(&base_update(&wb.sheets[idx], false))
            })
        }

        "set_validations" => {
            let idx = num(args, "sheetIdx")? as usize;
            let validations: Vec<model::validation::DataValidation> =
                serde_json::from_value(args.get("validations").cloned().unwrap_or(json!([])))
                    .map_err(|e| format!("Bad input checks: {}", e))?;
            with_wb(|wb| {
                if idx >= wb.sheets.len() {
                    return Err("Sheet index out of bounds".to_string());
                }
                let clean = model::validation::normalize_validations(validations)?;
                let before = wb.sheets[idx].clone();
                wb.sheets[idx].validations = clean;
                wb.sheets[idx].validations_changed = true;
                let after = wb.sheets[idx].clone();
                wb.undo_redo.push(Action::Snapshot {
                    sheet_idx: idx,
                    before: Box::new(before),
                    after: Box::new(after),
                });
                to_value(&base_update(&wb.sheets[idx], false))
            })
        }

        "set_comment" => {
            let idx = num(args, "sheetIdx")? as usize;
            let row = num(args, "row")?;
            let col = num(args, "col")?;
            let text = text(args, "text");
            with_wb(|wb| {
                if idx >= wb.sheets.len() {
                    return Err("Sheet index out of bounds".to_string());
                }
                let before = wb.sheets[idx].clone();
                let author = before
                    .comment_at(row, col)
                    .map(|c| c.author.clone())
                    .filter(|a| !a.trim().is_empty())
                    .unwrap_or_else(|| "Ledge".to_string());
                wb.sheets[idx].set_comment(row, col, &text, &author);
                let after = wb.sheets[idx].clone();
                wb.undo_redo.push(Action::Snapshot {
                    sheet_idx: idx,
                    before: Box::new(before),
                    after: Box::new(after),
                });
                to_value(&base_update(&wb.sheets[idx], false))
            })
        }

        "validation_marks" => {
            let idx = num(args, "sheetIdx")? as usize;
            let first_row = num(args, "firstRow")?;
            let last_row = num(args, "lastRow")?;
            let first_col = num(args, "firstCol")?;
            let last_col = num(args, "lastCol")?;
            with_wb(|wb| {
                to_value(&model::validation::broken_cells_in_rect(
                    wb, idx, first_row, last_row, first_col, last_col,
                ))
            })
        }

        "validation_info" => {
            let idx = num(args, "sheetIdx")? as usize;
            let row = num(args, "row")?;
            let col = num(args, "col")?;
            with_wb(|wb| to_value(&model::validation::info_at(wb, idx, row, col)))
        }

        "validation_list" => {
            let idx = num(args, "sheetIdx")? as usize;
            let row = num(args, "row")?;
            let col = num(args, "col")?;
            with_wb(|wb| to_value(&model::validation::list_at(wb, idx, row, col)))
        }

        "conditional_styles" => {
            let idx = num(args, "sheetIdx")? as usize;
            let first_row = num(args, "firstRow")?;
            let last_row = num(args, "lastRow")?;
            let first_col = num(args, "firstCol")?;
            let last_col = num(args, "lastCol")?;
            with_wb(|wb| {
                to_value(&model::color_rule::styles_in_rect(
                    wb,
                    idx,
                    first_row,
                    last_row,
                    first_col,
                    last_col,
                ))
            })
        }

        "set_filter" => {
            let idx = num(args, "sheetIdx")? as usize;
            let range = text(args, "range");
            let columns: Vec<model::filter::FilterColumn> =
                serde_json::from_value(args.get("columns").cloned().unwrap_or(json!([])))
                    .map_err(|e| format!("Bad filter: {}", e))?;
            with_wb(|wb| {
                if idx >= wb.sheets.len() {
                    return Err("Sheet index out of bounds".to_string());
                }
                let (clean_range, clean_columns) = model::filter::normalize_filter(&range, columns)?;
                let before = wb.sheets[idx].clone();
                wb.sheets[idx].filter_range = clean_range;
                wb.sheets[idx].filter_columns = clean_columns;
                wb.sheets[idx].filter_changed = true;
                let after = wb.sheets[idx].clone();
                wb.undo_redo.push(Action::Snapshot {
                    sheet_idx: idx,
                    before: Box::new(before),
                    after: Box::new(after),
                });
                to_value(&base_update(&wb.sheets[idx], false))
            })
        }

        "clear_filter" => {
            let idx = num(args, "sheetIdx")? as usize;
            with_wb(|wb| {
                if idx >= wb.sheets.len() {
                    return Err("Sheet index out of bounds".to_string());
                }
                if !wb.sheets[idx].filter_columns.is_empty() {
                    let before = wb.sheets[idx].clone();
                    wb.sheets[idx].filter_columns.clear();
                    wb.sheets[idx].filter_changed = true;
                    let after = wb.sheets[idx].clone();
                    wb.undo_redo.push(Action::Snapshot {
                        sheet_idx: idx,
                        before: Box::new(before),
                        after: Box::new(after),
                    });
                }
                to_value(&base_update(&wb.sheets[idx], false))
            })
        }

        "filter_values" => {
            let idx = num(args, "sheetIdx")? as usize;
            let col = num(args, "col")?;
            with_wb(|wb| {
                let sheet = wb
                    .sheets
                    .get(idx)
                    .ok_or_else(|| "Sheet index out of bounds".to_string())?;
                to_value(&model::filter::filter_values(sheet, col))
            })
        }

        "filter_hidden" => {
            let idx = num(args, "sheetIdx")? as usize;
            with_wb(|wb| {
                let sheet = wb
                    .sheets
                    .get(idx)
                    .ok_or_else(|| "Sheet index out of bounds".to_string())?;
                to_value(&model::filter::hidden_rows(sheet))
            })
        }

        "sort_range" => {
            let idx = num(args, "sheetIdx")? as usize;
            let first_row = num(args, "firstRow")?;
            let last_row = num(args, "lastRow")?;
            let first_col = num(args, "firstCol")?;
            let last_col = num(args, "lastCol")?;
            let header = args.get("header").and_then(|v| v.as_bool()).unwrap_or(true);
            let keys: Vec<model::filter::SortKey> =
                serde_json::from_value(args.get("keys").cloned().unwrap_or(json!([])))
                    .map_err(|e| format!("Bad sort keys: {}", e))?;
            with_wb(|wb| {
                let order = {
                    let sheet = wb
                        .sheets
                        .get(idx)
                        .ok_or_else(|| "Sheet index out of bounds".to_string())?;
                    model::filter::sort_order(sheet, first_row, last_row, first_col, last_col, header, &keys)?
                };
                let start = if header { first_row + 1 } else { first_row };
                let sources: Vec<Option<u32>> = order.into_iter().map(Some).collect();
                wb.reorder_rows(idx, start, last_row, first_col, last_col, &sources)?;
                let update = finish_structural(wb, idx)?;
                to_value(&update)
            })
        }

        "set_cell_value" => {
            let idx = num(args, "sheetIdx")? as usize;
            let row = num(args, "row")?;
            let col = num(args, "col")?;
            let raw = text(args, "rawValue");
            with_wb(|wb| {
                if idx >= wb.sheets.len() {
                    return Err("Sheet index out of bounds".to_string());
                }
                let old_cell = wb.sheets[idx].get_cell(row, col).cloned();
                let before = old_cell.as_ref().map(|c| c.raw_value.clone()).unwrap_or_default();
                wb.sheets[idx].set_user_input(row, col, raw);
                let new_cell = wb.sheets[idx].get_cell(row, col).cloned();
                let after = new_cell.as_ref().map(|c| c.raw_value.clone()).unwrap_or_default();
                wb.record_change(idx, row, col, &before, &after);
                wb.undo_redo.push(Action::SetCell {
                    sheet_idx: idx,
                    row,
                    col,
                    old_cell,
                    new_cell,
                });
                let mut coords = vec![(row, col)];
                coords.extend(recalc(wb, idx));
                to_value(&patch_update(&wb.sheets[idx], coords))
            })
        }

        "undo" | "redo" => {
            let undo = cmd == "undo";
            with_wb(|wb| {
                let popped = if undo {
                    wb.undo_redo.pop_undo()
                } else {
                    wb.undo_redo.pop_redo()
                };
                let action = match popped {
                    Some(action) => action,
                    None => {
                        let active = wb.active_sheet;
                        return to_value(&base_update(&wb.sheets[active], false));
                    }
                };
                match action {
                    Action::SetCell {
                        sheet_idx,
                        row,
                        col,
                        old_cell,
                        new_cell,
                    } => {
                        let cell = if undo { old_cell } else { new_cell };
                        restore_cell(&mut wb.sheets[sheet_idx], row, col, cell);
                        let mut coords = vec![(row, col)];
                        coords.extend(recalc(wb, sheet_idx));
                        to_value(&patch_update(&wb.sheets[sheet_idx], coords))
                    }
                    Action::SetRange {
                        sheet_idx,
                        changes,
                    } => {
                        let mut coords: Vec<(u32, u32)> =
                            changes.iter().map(|(r, c, _, _)| (*r, *c)).collect();
                        for (row, col, old_cell, new_cell) in changes {
                            let cell = if undo { old_cell } else { new_cell };
                            restore_cell(&mut wb.sheets[sheet_idx], row, col, cell);
                        }
                        coords.extend(recalc(wb, sheet_idx));
                        to_value(&patch_update(&wb.sheets[sheet_idx], coords))
                    }
                    Action::Snapshot {
                        sheet_idx,
                        before,
                        after,
                    } => {
                        wb.sheets[sheet_idx] = if undo {
                            (*before).clone()
                        } else {
                            (*after).clone()
                        };
                        wb.sheets[sheet_idx].rules_changed = true;
                        wb.sheets[sheet_idx].filter_changed = true;
                        wb.sheets[sheet_idx].validations_changed = true;
                        wb.sheets[sheet_idx].comments_changed = true;
                        recalc(wb, sheet_idx);
                        to_value(&full_update(&wb.sheets[sheet_idx]))
                    }
                }
            })
        }

        "insert_rows" | "delete_rows" | "insert_cols" | "delete_cols" => {
            let idx = num(args, "sheetIdx")? as usize;
            let at = num(args, "at")?;
            let count = num(args, "count")?;
            with_wb(|wb| {
                let sheet = wb
                    .sheets
                    .get_mut(idx)
                    .ok_or_else(|| "Sheet index out of bounds".to_string())?;
                let snapshot = sheet.clone();
                match cmd {
                    "insert_rows" => sheet.insert_rows(at, count),
                    "delete_rows" => sheet.delete_rows(at, count),
                    "insert_cols" => sheet.insert_cols(at, count),
                    _ => sheet.delete_cols(at, count),
                }
                let after = wb.sheets[idx].clone();
                wb.undo_redo.push(Action::Snapshot {
                    sheet_idx: idx,
                    before: Box::new(snapshot),
                    after: Box::new(after),
                });
                let update = finish_structural(wb, idx)?;
                to_value(&update)
            })
        }

        "merge_cells" => {
            let idx = num(args, "sheetIdx")? as usize;
            let (r1, c1, r2, c2) = (
                num(args, "r1")?,
                num(args, "c1")?,
                num(args, "r2")?,
                num(args, "c2")?,
            );
            with_wb(|wb| {
                apply_structural(wb, idx, |sheet| sheet.merge_cells(r1, c1, r2, c2))?;
                let update = finish_structural(wb, idx)?;
                to_value(&update)
            })
        }

        "unmerge_cells" => {
            let idx = num(args, "sheetIdx")? as usize;
            let row = num(args, "row")?;
            let col = num(args, "col")?;
            with_wb(|wb| {
                apply_structural(wb, idx, |sheet| sheet.unmerge_at(row, col))?;
                let update = finish_structural(wb, idx)?;
                to_value(&update)
            })
        }

        "set_freeze_panes" => {
            let idx = num(args, "sheetIdx")? as usize;
            let rows = num(args, "rows")?;
            let cols = num(args, "cols")?;
            with_wb(|wb| {
                let sheet = wb
                    .sheets
                    .get_mut(idx)
                    .ok_or_else(|| "Sheet index out of bounds".to_string())?;
                sheet.freeze_row = rows;
                sheet.freeze_col = cols;
                to_value(&base_update(sheet, false))
            })
        }

        "set_page_breaks" => {
            let idx = num(args, "sheetIdx")? as usize;
            let mut rows: Vec<u32> = args
                .get("rows")
                .and_then(|v| v.as_array())
                .map(|list| list.iter().filter_map(|v| v.as_u64()).map(|v| v as u32).collect())
                .unwrap_or_default();
            rows.retain(|row| *row > 1);
            rows.sort_unstable();
            rows.dedup();
            with_wb(|wb| {
                let sheet = wb
                    .sheets
                    .get_mut(idx)
                    .ok_or_else(|| "Sheet index out of bounds".to_string())?;
                sheet.row_breaks = rows;
                to_value(&base_update(sheet, false))
            })
        }

        "set_col_width" => {
            let idx = num(args, "sheetIdx")? as usize;
            let col = num(args, "col")?;
            let width = args.get("width").and_then(|v| v.as_f64()).unwrap_or(84.0);
            with_wb(|wb| {
                let sheet = wb
                    .sheets
                    .get_mut(idx)
                    .ok_or_else(|| "Sheet index out of bounds".to_string())?;
                sheet.col_widths.insert(col, width);
                to_value(&base_update(sheet, false))
            })
        }

        "set_row_height" => {
            let idx = num(args, "sheetIdx")? as usize;
            let row = num(args, "row")?;
            let height = args.get("height").and_then(|v| v.as_f64()).unwrap_or(24.0);
            with_wb(|wb| {
                let sheet = wb
                    .sheets
                    .get_mut(idx)
                    .ok_or_else(|| "Sheet index out of bounds".to_string())?;
                sheet.row_heights.insert(row, height);
                to_value(&base_update(sheet, false))
            })
        }

        "switch_active_sheet" => {
            let idx = num(args, "sheetIdx")? as usize;
            with_wb(|wb| {
                if idx >= wb.sheets.len() {
                    return Err("Sheet index out of bounds".to_string());
                }
                wb.active_sheet = idx;
                FormulaEngine::new().evaluate_workbook(wb);
                to_value(&full_update(&wb.sheets[idx]))
            })
        }

        "create_new_sheet" => {
            let name = text(args, "name");
            with_wb(|wb| {
                let mut name = if name.trim().is_empty() {
                    format!("Sheet{}", wb.sheets.len() + 1)
                } else {
                    name.trim().to_string()
                };
                let mut n = 2;
                while wb.sheets.iter().any(|s| s.name == name) {
                    name = format!("{}{}", name.trim_end_matches(|c: char| c.is_ascii_digit()), n);
                    n += 1;
                }
                wb.sheets.push(SheetData::new(name));
                wb.active_sheet = wb.sheets.len() - 1;
                // A formula that pointed at a sheet with this name now finds it.
                FormulaEngine::new().evaluate_workbook(wb);
                to_value(&summarize(wb))
            })
        }

        "rename_sheet" => {
            let idx = num(args, "sheetIdx")? as usize;
            let name = text(args, "name");
            with_wb(|wb| {
                if idx >= wb.sheets.len() {
                    return Err("Sheet index out of bounds".to_string());
                }
                let trimmed = name.trim().to_string();
                if trimmed.is_empty() {
                    return Err("Sheet name cannot be empty".to_string());
                }
                if wb.sheets.iter().enumerate().any(|(i, s)| i != idx && s.name.eq_ignore_ascii_case(&trimmed)) {
                    return Err("A sheet with that name already exists".to_string());
                }
                // Every formula that points at this sheet follows the new name.
                let old = wb.sheets[idx].name.clone();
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
                    wb.sheets[idx].name = trimmed;
                    FormulaEngine::new().evaluate_workbook(wb);
                }
                to_value(&summarize(wb))
            })
        }

        "delete_sheet" => {
            let idx = num(args, "sheetIdx")? as usize;
            with_wb(|wb| {
                if wb.sheets.len() <= 1 {
                    return Err("The workbook needs at least one sheet".to_string());
                }
                if idx >= wb.sheets.len() {
                    return Err("Sheet index out of bounds".to_string());
                }
                wb.sheets.remove(idx);
                if wb.active_sheet >= wb.sheets.len() {
                    wb.active_sheet = wb.sheets.len() - 1;
                }
                // Formulas that read the deleted sheet become #REF!.
                FormulaEngine::new().evaluate_workbook(wb);
                to_value(&summarize(wb))
            })
        }

        "move_sheet" => {
            let from = num(args, "from")? as usize;
            let to = num(args, "to")? as usize;
            with_wb(|wb| {
                if from >= wb.sheets.len() || to >= wb.sheets.len() {
                    return Err("Sheet index out of bounds".to_string());
                }
                if from != to {
                    let sheet = wb.sheets.remove(from);
                    wb.sheets.insert(to, sheet);
                    wb.active_sheet = to;
                    // A 3D range reads sheets in tab order, so its value may change.
                    FormulaEngine::new().evaluate_workbook(wb);
                }
                to_value(&summarize(wb))
            })
        }

        "import_csv_text" => {
            let idx = num(args, "sheetIdx")? as usize;
            let rows = parse_csv(&text(args, "text"));
            with_wb(|wb| {
                let sheet = wb
                    .sheets
                    .get_mut(idx)
                    .ok_or_else(|| "Sheet index out of bounds".to_string())?;
                for (r, row) in rows.iter().enumerate() {
                    for (c, value) in row.iter().enumerate() {
                        if !value.is_empty() {
                            sheet.set_cell_value((r + 1) as u32, (c + 1) as u32, value.clone());
                        }
                    }
                }
                FormulaEngine::new().evaluate_workbook(wb);
                let sheet = &wb.sheets[idx];
                to_value(&full_update(sheet))
            })
        }

        "cell_history" => {
            let idx = num(args, "sheetIdx")? as usize;
            let row = num(args, "row")?;
            let col = num(args, "col")?;
            with_wb(|wb| to_value(&wb.history_for(idx, row, col)))
        }

        "" => Err("The browser build has no command for this action".to_string()),

        other => Err(format!("Not in the browser build yet: {}", other)),
    }
}

// ---- memory helpers for JavaScript ----

#[no_mangle]
pub extern "C" fn ledger_alloc(len: usize) -> *mut u8 {
    let mut buffer = Vec::<u8>::with_capacity(len);
    let ptr = buffer.as_mut_ptr();
    std::mem::forget(buffer);
    ptr
}

#[no_mangle]
pub extern "C" fn ledger_free(ptr: *mut u8, len: usize) {
    if ptr.is_null() {
        return;
    }
    unsafe {
        drop(Vec::from_raw_parts(ptr, len, len));
    }
}

/// One command in, one answer out: 4-byte length, then UTF-8 JSON.
#[no_mangle]
pub extern "C" fn ledger_call(ptr: *const u8, len: usize) -> *mut u8 {
    let input = unsafe { std::slice::from_raw_parts(ptr, len) };
    let text = String::from_utf8_lossy(input).to_string();
    let request: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    let cmd = request.get("cmd").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let args = request.get("args").cloned().unwrap_or(Value::Null);

    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| dispatch(&cmd, &args)));
    let answer = match result {
        Ok(Ok(data)) => json!({ "ok": true, "data": data }),
        Ok(Err(error)) => json!({ "ok": false, "error": error }),
        Err(_) => json!({ "ok": false, "error": "The engine stopped on an internal error." }),
    };

    let bytes = answer.to_string().into_bytes();
    let mut buffer = Vec::with_capacity(bytes.len() + 4);
    buffer.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
    buffer.extend_from_slice(&bytes);
    let boxed = buffer.into_boxed_slice();
    let out = boxed.as_ptr() as *mut u8;
    std::mem::forget(boxed);
    out
}

#[cfg(test)]
mod tests {
    use super::{b64_decode, b64_encode, dispatch, parse_csv};
    use std::collections::BTreeMap;
    use std::io::{Read, Write};

    fn read_zip(bytes: &[u8]) -> BTreeMap<String, Vec<u8>> {
        let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).expect("zip");
        let mut map = BTreeMap::new();
        for index in 0..archive.len() {
            let mut entry = archive.by_index(index).expect("entry");
            if entry.is_dir() {
                continue;
            }
            let name = entry.name().to_string();
            let mut data = Vec::new();
            entry.read_to_end(&mut data).expect("read");
            map.insert(name, data);
        }
        map
    }

    fn write_zip(map: &BTreeMap<String, Vec<u8>>) -> Vec<u8> {
        let mut cursor = std::io::Cursor::new(Vec::new());
        {
            let mut writer = zip::ZipWriter::new(&mut cursor);
            let options = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            for (name, data) in map {
                writer.start_file(name.as_str(), options).expect("start");
                writer.write_all(data).expect("write");
            }
            writer.finish().expect("finish");
        }
        cursor.into_inner()
    }

    /// A real saved file with one chart, linked the way Excel links it.
    fn with_a_chart(bytes: &[u8]) -> Vec<u8> {
        let mut map = read_zip(bytes);
        map.insert(
            "xl/charts/chart1.xml".to_string(),
            br#"<?xml version="1.0"?><c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart"/>"#.to_vec(),
        );
        map.insert(
            "xl/drawings/drawing1.xml".to_string(),
            br#"<?xml version="1.0"?><xdr:wsDr xmlns:xdr="http://schemas.openxmlformats.org/drawingml/2006/spreadsheetDrawing"/>"#.to_vec(),
        );
        map.insert(
            "xl/drawings/_rels/drawing1.xml.rels".to_string(),
            br#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/chart" Target="../charts/chart1.xml"/></Relationships>"#.to_vec(),
        );
        map.insert(
            "xl/worksheets/_rels/sheet1.xml.rels".to_string(),
            br#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/drawing" Target="../drawings/drawing1.xml"/></Relationships>"#.to_vec(),
        );
        let sheet = String::from_utf8_lossy(&map["xl/worksheets/sheet1.xml"]).to_string();
        let sheet = if sheet.contains("xmlns:r=") {
            sheet
        } else {
            sheet.replacen(
                "<worksheet ",
                "<worksheet xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" ",
                1,
            )
        };
        let sheet = sheet.replacen("</worksheet>", "<drawing r:id=\"rId1\"/></worksheet>", 1);
        map.insert("xl/worksheets/sheet1.xml".to_string(), sheet.into_bytes());
        let ct = String::from_utf8_lossy(&map["[Content_Types].xml"]).to_string();
        let ct = ct.replacen(
            "</Types>",
            "<Override PartName=\"/xl/charts/chart1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.drawingml.chart+xml\"/><Override PartName=\"/xl/drawings/drawing1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.drawing+xml\"/></Types>",
            1,
        );
        map.insert("[Content_Types].xml".to_string(), ct.into_bytes());
        write_zip(&map)
    }

    #[test]
    fn a_browser_save_keeps_the_chart_and_a_new_workbook_does_not() {
        let mut wb = crate::model::workbook::Workbook::new();
        wb.sheets[0].set_cell_value(1, 1, "1".to_string());
        let plain = crate::xlsx_writer::save_workbook_to_bytes(&wb).expect("save");
        let file = with_a_chart(&plain);

        let opened = dispatch(
            "open_xlsx_bytes",
            &serde_json::json!({ "base64": b64_encode(&file), "label": "chart.xlsx" }),
        )
        .expect("open");
        assert_eq!(opened["sheet_names"][0], "Sheet1");

        // The scan finds the chart, so the status line can name it.
        let health = dispatch("file_health", &serde_json::Value::Null).expect("health");
        assert_eq!(health["charts"], 1, "health: {}", health);

        dispatch("set_cell_value", &serde_json::json!({ "sheetIdx": 0, "row": 1, "col": 2, "rawValue": "9" }))
            .expect("edit");
        let saved = dispatch("save_xlsx_bytes", &serde_json::json!({})).expect("save");
        assert_eq!(saved["kept"], "1 chart, 1 sheet kept whole", "kept: {}", saved);

        let bytes = b64_decode(saved["base64"].as_str().expect("base64")).expect("bytes");
        let out = read_zip(&bytes);
        assert!(out.contains_key("xl/charts/chart1.xml"), "the chart is in the download");
        let sheet = String::from_utf8_lossy(&out["xl/worksheets/sheet1.xml"]).to_string();
        assert!(sheet.contains("<drawing r:id="), "the sheet points at the drawing: {}", sheet);
        let reopened = crate::xlsx_reader::load_workbook_from_bytes(&bytes, "reopen").expect("reopen");
        assert_eq!(reopened.sheets[0].get_cell(1, 2).expect("cell").raw_value, "9");

        // A new workbook must not take the old file's parts.
        dispatch("new_workbook", &serde_json::Value::Null).expect("new");
        let fresh = dispatch("save_xlsx_bytes", &serde_json::json!({})).expect("save new");
        assert_eq!(fresh["kept"], "", "nothing to keep: {}", fresh);
        let fresh_bytes = b64_decode(fresh["base64"].as_str().expect("base64")).expect("bytes");
        assert!(!read_zip(&fresh_bytes).contains_key("xl/charts/chart1.xml"));

        // A new workbook has no old file to merge with, but its comments still
        // need their own parts in the saved file.
        dispatch("new_workbook", &serde_json::Value::Null).expect("new");
        dispatch("set_comment", &serde_json::json!({ "sheetIdx": 0, "row": 2, "col": 3, "text": "Check & go" })).expect("comment");
        let saved = dispatch("save_xlsx_bytes", &serde_json::json!({})).expect("save");
        let bytes = b64_decode(saved["base64"].as_str().expect("base64")).expect("bytes");
        let out = read_zip(&bytes);
        assert!(out.contains_key("xl/comments1.xml"), "keys: {:?}", out.keys().collect::<Vec<_>>());
        assert!(out.contains_key("xl/drawings/vmlDrawing1.vml"), "vml part is in the download");
        let sheet = String::from_utf8_lossy(&out["xl/worksheets/sheet1.xml"]).to_string();
        assert!(sheet.contains("<legacyDrawing r:id=\""), "sheet points at the note shapes: {}", sheet);
        let reopened = crate::xlsx_reader::load_workbook_from_bytes(&bytes, "reopen").expect("reopen");
        assert_eq!(reopened.sheets[0].comments.len(), 1);
        assert_eq!(reopened.sheets[0].comments[0].text, "Check & go");
        assert_eq!(reopened.sheets[0].comments[0].author, "Ledge");

        // Removing the comment removes its parts on the next save.
        dispatch("set_comment", &serde_json::json!({ "sheetIdx": 0, "row": 2, "col": 3, "text": "" })).expect("remove");
        let again = dispatch("save_xlsx_bytes", &serde_json::json!({})).expect("save remove");
        let bytes2 = b64_decode(again["base64"].as_str().expect("base64")).expect("bytes");
        let out2 = read_zip(&bytes2);
        assert!(!out2.contains_key("xl/comments1.xml"), "keys: {:?}", out2.keys().collect::<Vec<_>>());
        let sheet2 = String::from_utf8_lossy(&out2["xl/worksheets/sheet1.xml"]).to_string();
        assert!(!sheet2.contains("<legacyDrawing"), "sheet: {}", sheet2);
    }

    #[test]
    fn base64_round_trip() {
        assert_eq!(b64_encode(b"hello"), "aGVsbG8=");
        assert_eq!(b64_decode("aGVsbG8=").unwrap(), b"hello");
        assert_eq!(b64_decode("YQ==").unwrap(), b"a");
        assert!(b64_decode("!!!").is_err());
    }

    #[test]
    fn csv_handles_quotes_and_commas() {
        let rows = parse_csv("Name,Price\n\"Smith, J\",12.5\n");
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[1][0], "Smith, J");
    }
}
