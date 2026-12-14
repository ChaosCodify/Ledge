use std::collections::HashMap;
use serde::{Deserialize, Serialize, Serializer};
use serde::ser::SerializeMap;
use super::cell::{CellData, CellFormat, EvaluatedValue};
use crate::formula::lexer::{index_to_col, parse_cell_coord, CellCoord};

/// Serialize the `(row, col)`-keyed cell map as JSON object keys like "`(1, 1)`"
/// (matching the frontend's key format) instead of un-stringable tuples.
pub fn serialize_cells<S>(cells: &HashMap<(u32, u32), CellData>, serializer: S) -> Result<S::Ok, S::Error>
where
    S: Serializer,
{
    let mut map = serializer.serialize_map(Some(cells.len()))?;
    let mut sorted: Vec<_> = cells.iter().collect();
    sorted.sort_by_key(|((r, c), _)| (*r, *c));
    for ((row, col), cell) in sorted {
        map.serialize_entry(&format!("({}, {})", row, col), cell)?;
    }
    map.end()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SheetData {
    pub name: String,
    #[serde(serialize_with = "serialize_cells")]
    pub cells: HashMap<(u32, u32), CellData>, // (row_1indexed, col_1indexed)
    pub row_heights: HashMap<u32, f64>,
    pub col_widths: HashMap<u32, f64>,
    pub max_row: u32,
    pub max_col: u32,
    /// Frozen rows and columns, saved with the sheet.
    pub freeze_row: u32,
    pub freeze_col: u32,
    /// Merged ranges as (top row, left col, bottom row, right col), 1-based.
    pub merged: Vec<(u32, u32, u32, u32)>,
    /// Rows that start a new printed page, 1-based. A break above row 10 is 10.
    #[serde(default)]
    pub row_breaks: Vec<u32>,
    /// True once a row or column moved. A saved colour rule or input check keeps
    /// its old cell range, so the save says so. Not sent to the grid.
    #[serde(default, skip_serializing)]
    pub structure_changed: bool,
    /// True once the user changes a cell format. A save that patches the file
    /// keeps the file's own styles, so it cannot write a new format; this flag
    /// sends that sheet back to the normal save. Not sent to the grid.
    #[serde(default, skip_serializing)]
    pub format_changed: bool,
}

impl SheetData {
    pub fn new(name: String) -> Self {
        Self {
            name,
            cells: HashMap::new(),
            row_heights: HashMap::new(),
            col_widths: HashMap::new(),
            max_row: 100,
            max_col: 26,
            freeze_row: 0,
            freeze_col: 0,
            merged: Vec::new(),
            row_breaks: Vec::new(),
            structure_changed: false,
            format_changed: false,
        }
    }

    pub fn get_cell(&self, row: u32, col: u32) -> Option<&CellData> {
        self.cells.get(&(row, col))
    }

    pub fn set_cell_value(&mut self, row: u32, col: u32, raw_value: String) {
        if raw_value.trim().is_empty() {
            // Clearing the contents keeps the cell when it still carries formatting,
            // the same way pressing Delete behaves in Excel.
            match self.cells.get_mut(&(row, col)) {
                Some(existing) if existing.format != CellFormat::default() => {
                    existing.raw_value = String::new();
                    existing.evaluated_value = EvaluatedValue::Empty;
                }
                Some(_) => {
                    self.cells.remove(&(row, col));
                }
                None => {}
            }
        } else {
            // Keep the existing formatting when the value changes.
            let old_format = self
                .cells
                .get(&(row, col))
                .map(|c| c.format.clone())
                .unwrap_or_default();
            let mut cell = CellData::new(raw_value);
            cell.format = old_format;
            self.cells.insert((row, col), cell);
        }

        if row > self.max_row {
            self.max_row = row;
        }
        if col > self.max_col {
            self.max_col = col;
        }
    }

    pub fn set_cell_format(&mut self, row: u32, col: u32, format: CellFormat) {
        let mut cell = self.cells.get(&(row, col)).cloned().unwrap_or_else(|| CellData::new(String::new()));
        cell.format = format;
        self.cells.insert((row, col), cell);
        self.format_changed = true;
    }

    /// A value typed by the user. A typed ISO date (`2026-12-11`) becomes a real
    /// date with a date format, the way Excel treats it. File data does not come
    /// through here, so nothing read from a file is changed.
    pub fn set_user_input(&mut self, row: u32, col: u32, raw_value: String) {
        match parse_iso_date(&raw_value) {
            Some(serial) => {
                let mut format = self
                    .cells
                    .get(&(row, col))
                    .map(|c| c.format.clone())
                    .unwrap_or_default();
                self.set_cell_value(row, col, format!("{}", serial));
                if format.number_format.is_none() {
                    format.number_format = Some("yyyy-mm-dd".to_string());
                    self.set_cell_format(row, col, format);
                }
            }
            None => self.set_cell_value(row, col, raw_value),
        }
    }

    // ---- Structural edits (insert / delete rows and columns) ----

    pub fn insert_rows(&mut self, at: u32, count: u32) {
        if count == 0 {
            return;
        }
        let at = at.max(1);
        let mut cells = HashMap::with_capacity(self.cells.len());
        for ((row, col), cell) in self.cells.drain() {
            let new_row = if row >= at { row + count } else { row };
            cells.insert((new_row, col), cell);
        }
        self.cells = cells;
        self.row_heights = shift_keys(&self.row_heights, at, count, true);
        self.merged = self
            .merged
            .iter()
            .map(|&(r1, c1, r2, c2)| {
                let nr1 = if r1 >= at { r1 + count } else { r1 };
                let nr2 = if r2 >= at { r2 + count } else { r2 };
                (nr1, c1, nr2, c2)
            })
            .collect();
        self.fix_formulas(ShiftAxis::Row, at, count, true);
        self.max_row = self.max_row.saturating_add(count);
        self.structure_changed = true;
    }

    pub fn delete_rows(&mut self, at: u32, count: u32) {
        if count == 0 {
            return;
        }
        let at = at.max(1);
        let end = at + count;
        let mut cells = HashMap::with_capacity(self.cells.len());
        for ((row, col), cell) in self.cells.drain() {
            if row >= at && row < end {
                continue;
            }
            let new_row = if row >= end { row - count } else { row };
            cells.insert((new_row, col), cell);
        }
        self.cells = cells;
        self.row_heights = shift_keys(&self.row_heights, at, count, false);
        self.merged = self
            .merged
            .iter()
            .filter_map(|&(r1, c1, r2, c2)| {
                if r2 < at {
                    Some((r1, c1, r2, c2))
                } else if r1 >= end {
                    Some((r1 - count, c1, r2 - count, c2))
                } else if r1 < at && r2 >= end {
                    Some((r1, c1, r2 - count, c2))
                } else {
                    None
                }
            })
            .collect();
        self.fix_formulas(ShiftAxis::Row, at, count, false);
        self.max_row = self.max_row.saturating_sub(count).max(at - 1).max(1);
        self.structure_changed = true;
    }

    pub fn insert_cols(&mut self, at: u32, count: u32) {
        if count == 0 {
            return;
        }
        let at = at.max(1);
        let mut cells = HashMap::with_capacity(self.cells.len());
        for ((row, col), cell) in self.cells.drain() {
            let new_col = if col >= at { col + count } else { col };
            cells.insert((row, new_col), cell);
        }
        self.cells = cells;
        self.col_widths = shift_keys(&self.col_widths, at, count, true);
        self.merged = self
            .merged
            .iter()
            .map(|&(r1, c1, r2, c2)| {
                let nc1 = if c1 >= at { c1 + count } else { c1 };
                let nc2 = if c2 >= at { c2 + count } else { c2 };
                (r1, nc1, r2, nc2)
            })
            .collect();
        self.fix_formulas(ShiftAxis::Col, at, count, true);
        self.max_col = self.max_col.saturating_add(count);
        self.structure_changed = true;
    }

    pub fn delete_cols(&mut self, at: u32, count: u32) {
        if count == 0 {
            return;
        }
        let at = at.max(1);
        let end = at + count;
        let mut cells = HashMap::with_capacity(self.cells.len());
        for ((row, col), cell) in self.cells.drain() {
            if col >= at && col < end {
                continue;
            }
            let new_col = if col >= end { col - count } else { col };
            cells.insert((row, new_col), cell);
        }
        self.cells = cells;
        self.col_widths = shift_keys(&self.col_widths, at, count, false);
        self.merged = self
            .merged
            .iter()
            .filter_map(|&(r1, c1, r2, c2)| {
                if c2 < at {
                    Some((r1, c1, r2, c2))
                } else if c1 >= end {
                    Some((r1, c1 - count, r2, c2 - count))
                } else if c1 < at && c2 >= end {
                    Some((r1, c1, r2, c2 - count))
                } else {
                    None
                }
            })
            .collect();
        self.fix_formulas(ShiftAxis::Col, at, count, false);
        self.max_col = self.max_col.saturating_sub(count).max(at - 1).max(1);
        self.structure_changed = true;
    }

    fn fix_formulas(&mut self, axis: ShiftAxis, at: u32, count: u32, insert: bool) {
        for cell in self.cells.values_mut() {
            if !cell.raw_value.starts_with('=') {
                continue;
            }
            match shift_formula(&cell.raw_value, axis, at, count, insert) {
                Some(shifted) => cell.raw_value = shifted,
                None => {
                    cell.raw_value = "=#REF!".to_string();
                    cell.evaluated_value = EvaluatedValue::Error("REF!".to_string());
                }
            }
        }
    }

    // ---- Merged cells ----

    pub fn merge_cells(&mut self, r1: u32, c1: u32, r2: u32, c2: u32) {
        let top = r1.min(r2);
        let bottom = r1.max(r2);
        let left = c1.min(c2);
        let right = c1.max(c2);
        if top == bottom && left == right {
            return;
        }
        // Drop any merge that overlaps the new one.
        self.merged.retain(|&(a, b, c, d)| c < top || a > bottom || d < left || b > right);
        self.merged.push((top, left, bottom, right));
        self.mark_layout_changed();
    }

    pub fn unmerge_at(&mut self, row: u32, col: u32) {
        self.merged
            .retain(|&(r1, c1, r2, c2)| !(row >= r1 && row <= r2 && col >= c1 && col <= c2));
        self.mark_layout_changed();
    }

    /// The sheet's own layout changed: a size, a merge, a freeze, a page break,
    /// a name. A save then rebuilds the sheet instead of patching the opened
    /// file, because the file's own XML no longer describes it.
    pub fn mark_layout_changed(&mut self) {
        self.structure_changed = true;
    }

    /// The top-left cell of the merge that contains this cell, if any.
    pub fn merge_anchor(&self, row: u32, col: u32) -> Option<(u32, u32)> {
        self.merged
            .iter()
            .find(|&&(r1, c1, r2, c2)| row >= r1 && row <= r2 && col >= c1 && col <= c2)
            .map(|&(r1, c1, _, _)| (r1, c1))
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum ShiftAxis {
    Row,
    Col,
}

fn shift_keys(map: &HashMap<u32, f64>, at: u32, count: u32, insert: bool) -> HashMap<u32, f64> {
    let mut out = HashMap::with_capacity(map.len());
    for (&key, &value) in map {
        if insert {
            out.insert(if key >= at { key + count } else { key }, value);
        } else if key < at {
            out.insert(key, value);
        } else if key >= at + count {
            out.insert(key - count, value);
        }
    }
    out
}

/// Move relative references in a formula after a row/column shift.
/// Returns None when a reference pointed into a deleted region.
pub fn shift_formula(raw: &str, axis: ShiftAxis, at: u32, count: u32, insert: bool) -> Option<String> {
    if !raw.starts_with('=') {
        return Some(raw.to_string());
    }
    let chars: Vec<char> = raw[1..].chars().collect();
    let mut out = String::from("=");
    let mut i = 0;

    while i < chars.len() {
        if chars[i] == '"' {
            out.push('"');
            i += 1;
            while i < chars.len() {
                let c = chars[i];
                out.push(c);
                i += 1;
                if c == '"' {
                    break;
                }
            }
            continue;
        }

        let start = i;
        let mut j = i;
        if j < chars.len() && chars[j] == '$' {
            j += 1;
        }
        let alpha_start = j;
        while j < chars.len() && chars[j].is_ascii_alphabetic() {
            j += 1;
        }
        let letters: String = chars[alpha_start..j].iter().collect();
        let mut k = j;
        if k < chars.len() && chars[k] == '$' {
            k += 1;
        }
        let digits_start = k;
        while k < chars.len() && chars[k].is_ascii_digit() {
            k += 1;
        }

        if !letters.is_empty() && k > digits_start {
            let token: String = chars[start..k].iter().collect();
            let is_function = k < chars.len() && chars[k] == '(';
            if !is_function {
                if let Some(coord) = parse_cell_coord(&token) {
                    match shift_coord(coord, axis, at, count, insert) {
                        Some(shifted) => {
                            out.push_str(&format!(
                                "{}{}{}{}",
                                if shifted.is_col_absolute { "$" } else { "" },
                                index_to_col(shifted.col),
                                if shifted.is_row_absolute { "$" } else { "" },
                                shifted.row
                            ));
                        }
                        None => return None,
                    }
                    i = k;
                    continue;
                }
            }
        }

        out.push(chars[i]);
        i += 1;
    }

    Some(out)
}

fn shift_coord(mut coord: CellCoord, axis: ShiftAxis, at: u32, count: u32, insert: bool) -> Option<CellCoord> {
    let value = match axis {
        ShiftAxis::Row => coord.row,
        ShiftAxis::Col => coord.col,
    };
    let shifted = if insert {
        if value >= at {
            value + count
        } else {
            value
        }
    } else if value >= at && value < at + count {
        return None;
    } else if value >= at + count {
        value - count
    } else {
        value
    };

    match axis {
        ShiftAxis::Row => coord.row = shifted,
        ShiftAxis::Col => coord.col = shifted,
    }
    Some(coord)
}

/// Read a typed ISO date (`2026-12-11` or `2026/12/11`) as a day serial.
/// Only a full four digit year and a real calendar day pass.
fn parse_iso_date(raw: &str) -> Option<f64> {
    let text = raw.trim();
    if text.len() < 8 || text.len() > 10 {
        return None;
    }
    let separator = if text.contains('-') {
        '-'
    } else if text.contains('/') {
        '/'
    } else {
        return None;
    };
    let parts: Vec<&str> = text.split(separator).collect();
    if parts.len() != 3 || parts[0].len() != 4 || parts[1].is_empty() || parts[2].is_empty() {
        return None;
    }
    let year: i32 = parts[0].parse().ok()?;
    let month: u32 = parts[1].parse().ok()?;
    let day: u32 = parts[2].parse().ok()?;
    if !(1900..=9999).contains(&year) {
        return None;
    }
    let date = chrono::NaiveDate::from_ymd_opt(year, month, day)?;
    let base = chrono::NaiveDate::from_ymd_opt(1899, 12, 30)?;
    Some((date - base).num_days() as f64)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bold_format() -> CellFormat {
        let mut format = CellFormat::default();
        format.bold = true;
        format
    }

    #[test]
    fn clearing_contents_keeps_formatting() {
        let mut sheet = SheetData::new("Sheet1".to_string());
        sheet.set_cell_value(2, 2, "42".to_string());
        sheet.set_cell_format(2, 2, bold_format());
        sheet.set_cell_value(2, 2, String::new());

        let cell = sheet.get_cell(2, 2).expect("formatted cell stays");
        assert_eq!(cell.raw_value, "");
        assert!(cell.format.bold);
    }

    #[test]
    fn changing_a_value_keeps_formatting() {
        let mut sheet = SheetData::new("Sheet1".to_string());
        sheet.set_cell_value(1, 1, "7".to_string());
        sheet.set_cell_format(1, 1, bold_format());
        sheet.set_cell_value(1, 1, "8".to_string());

        let cell = sheet.get_cell(1, 1).expect("cell exists");
        assert_eq!(cell.raw_value, "8");
        assert!(cell.format.bold);
        assert_eq!(cell.evaluated_value, EvaluatedValue::Number(8.0));
    }

    #[test]
    fn inserting_rows_moves_cells_and_formulas() {
        let mut sheet = SheetData::new("S".to_string());
        sheet.set_cell_value(2, 1, "5".to_string());
        sheet.set_cell_value(3, 1, "=A2*2".to_string());
        sheet.insert_rows(2, 1);

        assert!(sheet.get_cell(3, 1).is_some(), "value moved down a row");
        assert!(sheet.get_cell(2, 1).is_none());
        let formula = sheet.get_cell(4, 1).expect("formula moved too");
        assert_eq!(formula.raw_value, "=A3*2");
    }

    #[test]
    fn inserting_columns_moves_cells_and_keeps_locks() {
        let mut sheet = SheetData::new("S".to_string());
        sheet.set_cell_value(1, 3, "=A1+$B$1".to_string());
        sheet.insert_cols(2, 1);
        let formula = sheet.get_cell(1, 4).expect("moved right");
        assert_eq!(formula.raw_value, "=A1+$C$1");
        sheet.insert_cols(1, 1);
        let formula = sheet.get_cell(1, 5).expect("moved again");
        assert_eq!(formula.raw_value, "=B1+$D$1");
    }

    #[test]
    fn deleting_rows_drops_cells_and_marks_dead_refs() {
        let mut sheet = SheetData::new("S".to_string());
        sheet.set_cell_value(1, 1, "10".to_string());
        sheet.set_cell_value(2, 1, "20".to_string());
        sheet.set_cell_value(3, 1, "=A2".to_string());
        sheet.delete_rows(2, 1);

        let gone = sheet.get_cell(2, 1).expect("formula shifted up");
        assert_eq!(gone.raw_value, "=#REF!");
        assert!(sheet.get_cell(3, 1).is_none());
    }

    #[test]
    fn merge_and_unmerge() {
        let mut sheet = SheetData::new("S".to_string());
        sheet.merge_cells(2, 2, 1, 1);
        assert_eq!(sheet.merged, vec![(1, 1, 2, 2)]);
        assert_eq!(sheet.merge_anchor(2, 2), Some((1, 1)));
        assert_eq!(sheet.merge_anchor(3, 3), None);
        sheet.unmerge_at(1, 1);
        assert!(sheet.merged.is_empty());
    }

    #[test]
    fn clearing_a_plain_cell_removes_it() {
        let mut sheet = SheetData::new("Sheet1".to_string());
        sheet.set_cell_value(3, 3, "x".to_string());
        sheet.set_cell_value(3, 3, String::new());
        assert!(sheet.get_cell(3, 3).is_none());
    }

    #[test]
    fn a_typed_iso_date_becomes_a_date() {
        let mut sheet = SheetData::new("S".to_string());
        sheet.set_user_input(1, 1, "2026-12-11".to_string());
        let cell = sheet.get_cell(1, 1).expect("cell exists");
        assert_eq!(cell.raw_value, "46367");
        assert_eq!(cell.evaluated_value, EvaluatedValue::Number(46367.0));
        assert_eq!(cell.format.number_format.as_deref(), Some("yyyy-mm-dd"));
    }

    #[test]
    fn text_that_is_not_a_full_date_stays_text() {
        let mut sheet = SheetData::new("S".to_string());
        sheet.set_user_input(1, 1, "2026-12".to_string());
        assert_eq!(sheet.get_cell(1, 1).unwrap().evaluated_value, EvaluatedValue::Text("2026-12".to_string()));
        sheet.set_user_input(1, 2, "2026-02-30".to_string());
        assert_eq!(sheet.get_cell(1, 2).unwrap().evaluated_value, EvaluatedValue::Text("2026-02-30".to_string()));
    }
}
