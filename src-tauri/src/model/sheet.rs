use std::collections::HashMap;
use serde::{Deserialize, Serialize, Serializer};
use serde::ser::SerializeMap;
use super::cell::{CellData, CellFormat, EvaluatedValue};
use super::color_rule::{shift_ranges, ColorRule};
use super::filter::{shift_filter, FilterColumn};
use super::validation::DataValidation;
use super::comment::Comment;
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
    /// Colour rules (conditional formatting). Smaller priority wins.
    #[serde(default)]
    pub color_rules: Vec<ColorRule>,
    /// True once a colour rule changed. A save then rebuilds the sheet XML so
    /// the new rules go into the file. Not sent to the grid.
    #[serde(default, skip_serializing)]
    pub rules_changed: bool,
    /// Cell range of the filter ("A1:C10"), header row first. Empty = none.
    #[serde(default)]
    pub filter_range: String,
    /// Rules of the filter, one per filtered column.
    #[serde(default)]
    pub filter_columns: Vec<FilterColumn>,
    /// True once the filter changed. A save then writes the new `autoFilter`.
    #[serde(default, skip_serializing)]
    pub filter_changed: bool,
    /// Input checks (data validation) of the sheet.
    #[serde(default)]
    pub validations: Vec<DataValidation>,
    /// True once an input check changed. A save then writes the new
    /// `dataValidations` block. Not sent to the grid.
    #[serde(default, skip_serializing)]
    pub validations_changed: bool,
    /// Cell comments (notes) of the sheet.
    #[serde(default)]
    pub comments: Vec<Comment>,
    /// True once the user changed a comment. A save then writes the new
    /// comments part. Not sent to the grid.
    #[serde(default, skip_serializing)]
    pub comments_changed: bool,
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
            color_rules: Vec::new(),
            rules_changed: false,
            filter_range: String::new(),
            filter_columns: Vec::new(),
            filter_changed: false,
            validations: Vec::new(),
            validations_changed: false,
            comments: Vec::new(),
            comments_changed: false,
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
        self.shift_color_ranges(ShiftAxis::Row, at, count, true);
        self.shift_input_checks(ShiftAxis::Row, at, count, true);
        self.shift_comments(ShiftAxis::Row, at, count, true);
        shift_filter(self, ShiftAxis::Row, at, count, true);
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
        self.shift_color_ranges(ShiftAxis::Row, at, count, false);
        self.shift_input_checks(ShiftAxis::Row, at, count, false);
        self.shift_comments(ShiftAxis::Row, at, count, false);
        shift_filter(self, ShiftAxis::Row, at, count, false);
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
        self.shift_color_ranges(ShiftAxis::Col, at, count, true);
        self.shift_input_checks(ShiftAxis::Col, at, count, true);
        self.shift_comments(ShiftAxis::Col, at, count, true);
        shift_filter(self, ShiftAxis::Col, at, count, true);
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
        self.shift_color_ranges(ShiftAxis::Col, at, count, false);
        self.shift_input_checks(ShiftAxis::Col, at, count, false);
        self.shift_comments(ShiftAxis::Col, at, count, false);
        shift_filter(self, ShiftAxis::Col, at, count, false);
        self.max_col = self.max_col.saturating_sub(count).max(at - 1).max(1);
        self.structure_changed = true;
    }

    /// Move rows inside one block, as Sort and Remove Duplicates do.
    /// `sources[i]` is the 1-based row that goes to `first_row + i`, or `None`
    /// when that place is cleared. Cells move whole (value and format), and a
    /// formula that changes row shifts its relative row references by the
    /// distance it moved, the way Excel does.
    pub fn reorder_rows(
        &mut self,
        first_row: u32,
        last_row: u32,
        first_col: u32,
        last_col: u32,
        sources: &[Option<u32>],
    ) -> Result<(), String> {
        if first_row < 1 || first_col < 1 || last_row < first_row || last_col < first_col {
            return Err("Bad row block".to_string());
        }
        let rows = (last_row - first_row + 1) as usize;
        if sources.len() != rows {
            return Err("The row order does not match the block".to_string());
        }
        let mut seen = vec![false; rows];
        for source in sources.iter().flatten() {
            if *source < first_row || *source > last_row {
                return Err("A row in the order is outside the block".to_string());
            }
            let slot = (*source - first_row) as usize;
            if seen[slot] {
                return Err("A row appears twice in the order".to_string());
            }
            seen[slot] = true;
        }

        // Take the whole block out first, so a move never overwrites cells
        // that have not been copied yet.
        let cols = (last_col - first_col + 1) as usize;
        let mut block: Vec<Vec<Option<CellData>>> = Vec::with_capacity(rows);
        for row in first_row..=last_row {
            let mut line = Vec::with_capacity(cols);
            for col in first_col..=last_col {
                line.push(self.cells.get(&(row, col)).cloned());
            }
            block.push(line);
        }
        for row in first_row..=last_row {
            for col in first_col..=last_col {
                self.cells.remove(&(row, col));
            }
        }

        for (i, source) in sources.iter().enumerate() {
            let Some(source_row) = *source else {
                continue;
            };
            let to_row = first_row + i as u32;
            let d_row = to_row as i64 - source_row as i64;
            let line = &block[(source_row - first_row) as usize];
            for (j, cell) in line.iter().enumerate() {
                let Some(cell) = cell else {
                    continue;
                };
                let mut cell = cell.clone();
                if cell.raw_value.starts_with('=') && d_row != 0 {
                    match shift_formula_rows(&cell.raw_value, d_row) {
                        Some(shifted) => cell.raw_value = shifted,
                        None => cell.raw_value = "=#REF!".to_string(),
                    }
                }
                self.cells.insert((to_row, first_col + j as u32), cell);
            }
        }
        Ok(())
    }

    /// Row and column edits move the ranges of colour rules with them.
    fn shift_color_ranges(&mut self, axis: ShiftAxis, at: u32, count: u32, insert: bool) {
        if self.color_rules.is_empty() {
            return;
        }
        for rule in &mut self.color_rules {
            rule.ranges = shift_ranges(&rule.ranges, axis, at, count, insert);
        }
        self.color_rules.retain(|rule| !rule.ranges.trim().is_empty());
        self.rules_changed = true;
    }

    fn shift_input_checks(&mut self, axis: ShiftAxis, at: u32, count: u32, insert: bool) {
        if self.validations.is_empty() {
            return;
        }
        super::validation::shift_validations(self, axis, at, count, insert);
    }

    /// The comment on one cell, when it has one.
    pub fn comment_at(&self, row: u32, col: u32) -> Option<&Comment> {
        self.comments.iter().find(|c| c.row == row && c.col == col)
    }

    /// Add, change or remove the comment on one cell. Empty text removes it.
    pub fn set_comment(&mut self, row: u32, col: u32, text: &str, author: &str) {
        self.comments.retain(|c| !(c.row == row && c.col == col));
        let trimmed = text.trim();
        if !trimmed.is_empty() {
            self.comments.push(Comment {
                row,
                col,
                text: trimmed.to_string(),
                author: author.to_string(),
            });
            self.comments.sort_by_key(|c| (c.row, c.col));
        }
        self.comments_changed = true;
    }

    /// Inserting or deleting rows or columns moves comments with their cells.
    fn shift_comments(&mut self, axis: ShiftAxis, at: u32, count: u32, insert: bool) {
        if self.comments.is_empty() {
            return;
        }
        let is_row = match axis {
            ShiftAxis::Row => true,
            ShiftAxis::Col => false,
        };
        let end = at + count;
        let mut kept = Vec::with_capacity(self.comments.len());
        for mut comment in self.comments.drain(..) {
            let pos = if is_row { &mut comment.row } else { &mut comment.col };
            if insert {
                if *pos >= at {
                    *pos += count;
                }
                kept.push(comment);
            } else if *pos >= at && *pos < end {
                // Its row or column is gone: the comment goes with it.
            } else {
                if *pos >= end {
                    *pos -= count;
                }
                kept.push(comment);
            }
        }
        self.comments = kept;
        self.comments_changed = true;
    }

    fn fix_formulas(&mut self, axis: ShiftAxis, at: u32, count: u32, insert: bool) {
        let own_name = self.name.clone();
        for cell in self.cells.values_mut() {
            if !cell.raw_value.starts_with('=') {
                continue;
            }
            match shift_formula(&cell.raw_value, &own_name, axis, at, count, insert) {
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
/// `own_sheet` is the sheet that moved: a reference to this sheet (plain or
/// written as `Sheet1!A1`) moves with it, and a reference to another sheet
/// keeps its addresses. Returns None when a reference pointed into a deleted
/// region.
pub fn shift_formula(raw: &str, own_sheet: &str, axis: ShiftAxis, at: u32, count: u32, insert: bool) -> Option<String> {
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

        // An error value (`#REF!`, `#N/A`) is not a sheet name.
        if chars[i] == '#' {
            out.push('#');
            i += 1;
            while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '/') {
                out.push(chars[i]);
                i += 1;
            }
            if i < chars.len() && (chars[i] == '!' || chars[i] == '?') {
                out.push(chars[i]);
                i += 1;
            }
            continue;
        }

        // A sheet name in front of a reference: `Sheet1!A1`, `'My Sheet'!B2`,
        // `Sheet1:Sheet3!A1`. Only a plain reference to this same sheet moves;
        // every other sheet keeps its addresses exactly as written.
        if let Some((span, next)) = crate::formula::lexer::read_sheet_prefix(&chars, i) {
            let local = span.end.is_none() && span.start.eq_ignore_ascii_case(own_sheet);
            out.extend(chars[i..next].iter());
            i = next;
            if local {
                continue;
            }
            while i < chars.len() {
                let ch = chars[i];
                if ch.is_ascii_alphanumeric() || ch == '$' || ch == ':' || ch == '.' {
                    out.push(ch);
                    i += 1;
                } else {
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

/// Read `$?digits` for a whole-row reference. Returns (locked, row, next index).
fn read_row_number(chars: &[char], i: usize) -> Option<(bool, u32, usize)> {
    let mut j = i;
    let locked = j < chars.len() && chars[j] == '$';
    if locked {
        j += 1;
    }
    let start = j;
    while j < chars.len() && chars[j].is_ascii_digit() {
        j += 1;
    }
    if j == start {
        return None;
    }
    let row: u32 = chars[start..j].iter().collect::<String>().parse().ok()?;
    Some((locked, row, j))
}

/// Shift one whole-row reference (`2:5` or `$2:$5`). None when a relative row
/// would move above row 1.
fn shift_row_range(start: (bool, u32), end: (bool, u32), d_row: i64) -> Option<String> {
    let moved = |locked: bool, row: u32| -> Option<u32> {
        if locked {
            Some(row)
        } else {
            let next = row as i64 + d_row;
            if next < 1 {
                None
            } else {
                Some(next as u32)
            }
        }
    };
    let first = moved(start.0, start.1)?;
    let last = moved(end.0, end.1)?;
    Some(format!(
        "{}{}:{}{}",
        if start.0 { "$" } else { "" },
        first,
        if end.0 { "$" } else { "" },
        last
    ))
}

/// Read `$?letters` for a whole-column reference. Returns (locked, col, next).
fn read_col_letters(chars: &[char], i: usize) -> Option<(bool, u32, usize)> {
    let mut j = i;
    let locked = j < chars.len() && chars[j] == '$';
    if locked {
        j += 1;
    }
    let start = j;
    while j < chars.len() && chars[j].is_ascii_alphabetic() && j - start < 3 {
        j += 1;
    }
    if j == start {
        return None;
    }
    if j < chars.len()
        && (chars[j].is_ascii_alphanumeric() || chars[j] == '_' || chars[j] == '.')
    {
        return None;
    }
    let letters: String = chars[start..j].iter().collect();
    let col = crate::formula::lexer::col_to_index(&letters);
    if col == 0 {
        return None;
    }
    Some((locked, col, j))
}

/// Shift one whole-column reference (`A:C` or `$A:$C`). None when a relative
/// column would move left of column A.
fn shift_col_range(start: (bool, u32), end: (bool, u32), d_col: i64) -> Option<String> {
    let moved = |locked: bool, col: u32| -> Option<u32> {
        if locked {
            Some(col)
        } else {
            let next = col as i64 + d_col;
            if next < 1 {
                None
            } else {
                Some(next as u32)
            }
        }
    };
    let first = moved(start.0, start.1)?;
    let last = moved(end.0, end.1)?;
    Some(format!(
        "{}{}:{}{}",
        if start.0 { "$" } else { "" },
        index_to_col(first),
        if end.0 { "$" } else { "" },
        index_to_col(last)
    ))
}

/// Move relative references in a formula by `d_row` and `d_col`, the way Excel
/// does when a cell moves or a rule formula is copied. `$` locks stay, sheet
/// names stay as written on any sheet, and text in strings is left alone.
/// Returns None when a reference would move above row 1 or left of column A.
pub fn shift_formula_relative(raw: &str, d_row: i64, d_col: i64) -> Option<String> {
    if !raw.starts_with('=') {
        return Some(raw.to_string());
    }
    if d_row == 0 && d_col == 0 {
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

        // An error value (`#REF!`, `#N/A`) is not a cell reference.
        if chars[i] == '#' {
            out.push('#');
            i += 1;
            while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '/') {
                out.push(chars[i]);
                i += 1;
            }
            if i < chars.len() && (chars[i] == '!' || chars[i] == '?') {
                out.push(chars[i]);
                i += 1;
            }
            continue;
        }

        // A sheet name in front of a reference stays as written. The address
        // after it is read on a later loop turn and moves like any other.
        if let Some((_, next)) = crate::formula::lexer::read_sheet_prefix(&chars, i) {
            out.extend(chars[i..next].iter());
            i = next;
            continue;
        }

        // A reference starts its own token, not the tail of a name or a number.
        let prev_is_name = i > 0
            && (chars[i - 1].is_ascii_alphanumeric()
                || chars[i - 1] == '_'
                || chars[i - 1] == '.');
        if prev_is_name {
            out.push(chars[i]);
            i += 1;
            continue;
        }

        // A whole-row reference such as `2:5` or `$2:$5`.
        if chars[i].is_ascii_digit() || chars[i] == '$' {
            if let Some((lock1, row1, after1)) = read_row_number(&chars, i) {
                if after1 < chars.len() && chars[after1] == ':' {
                    if let Some((lock2, row2, after2)) = read_row_number(&chars, after1 + 1) {
                        let end_ok = after2 == chars.len()
                            || !(chars[after2].is_ascii_alphanumeric()
                                || chars[after2] == '_'
                                || chars[after2] == '.');
                        if end_ok {
                            match shift_row_range((lock1, row1), (lock2, row2), d_row) {
                                Some(shifted) => out.push_str(&shifted),
                                None => return None,
                            }
                            i = after2;
                            continue;
                        }
                    }
                }
            }
        }

        // A whole-column reference such as `A:C` or `$A:$C`.
        if d_col != 0 && (chars[i].is_ascii_alphabetic() || chars[i] == '$') {
            if let Some((lock1, col1, after1)) = read_col_letters(&chars, i) {
                if after1 < chars.len() && chars[after1] == ':' {
                    if let Some((lock2, col2, after2)) = read_col_letters(&chars, after1 + 1) {
                        let end_ok = after2 == chars.len()
                            || !(chars[after2].is_ascii_alphanumeric()
                                || chars[after2] == '_'
                                || chars[after2] == '.');
                        if end_ok {
                            match shift_col_range((lock1, col1), (lock2, col2), d_col) {
                                Some(shifted) => out.push_str(&shifted),
                                None => return None,
                            }
                            i = after2;
                            continue;
                        }
                    }
                }
            }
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
        let is_name_tail = k < chars.len()
            && (chars[k].is_ascii_alphanumeric()
                || chars[k] == '_'
                || chars[k] == '.'
                || chars[k] == '(');
        if !letters.is_empty() && k > digits_start && !is_name_tail {
            let token: String = chars[start..k].iter().collect();
            if let Some(mut coord) = parse_cell_coord(&token) {
                if coord.is_row_absolute && coord.is_col_absolute {
                    out.extend(chars[start..k].iter());
                } else {
                    if !coord.is_row_absolute {
                        let next_row = coord.row as i64 + d_row;
                        if next_row < 1 {
                            return None;
                        }
                        coord.row = next_row as u32;
                    }
                    if !coord.is_col_absolute {
                        let next_col = coord.col as i64 + d_col;
                        if next_col < 1 {
                            return None;
                        }
                        coord.col = next_col as u32;
                    }
                    out.push_str(&format!(
                        "{}{}{}{}",
                        if coord.is_col_absolute { "$" } else { "" },
                        index_to_col(coord.col),
                        if coord.is_row_absolute { "$" } else { "" },
                        coord.row
                    ));
                }
                i = k;
                continue;
            }
        }

        out.push(chars[i]);
        i += 1;
    }

    Some(out)
}

/// Move relative row references only; a thin wrapper kept for Sort and
/// Remove Duplicates.
pub fn shift_formula_rows(raw: &str, d_row: i64) -> Option<String> {
    shift_formula_relative(raw, d_row, 0)
}

/// Read a typed ISO date (`2026-12-11` or `2026/12/11`) as a day serial.
/// Only a full four digit year and a real calendar day pass.
pub(crate) fn parse_iso_date(raw: &str) -> Option<f64> {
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

    #[test]
    fn moving_rows_moves_own_sheet_refs_and_leaves_other_sheets_alone() {
        assert_eq!(
            shift_formula("=Sheet2!A1+A1", "Sheet1", ShiftAxis::Row, 1, 1, true),
            Some("=Sheet2!A1+A2".to_string())
        );
        assert_eq!(
            shift_formula("=Sheet1!A1+Sheet2!B2", "Sheet1", ShiftAxis::Row, 1, 1, true),
            Some("=Sheet1!A2+Sheet2!B2".to_string())
        );
        assert_eq!(
            shift_formula("='My Sheet'!A1+'Other Sheet'!B2", "My Sheet", ShiftAxis::Row, 1, 1, true),
            Some("='My Sheet'!A2+'Other Sheet'!B2".to_string())
        );
        assert_eq!(
            shift_formula("=SUM(Sheet1:Sheet3!A1)", "Sheet1", ShiftAxis::Row, 1, 1, true),
            Some("=SUM(Sheet1:Sheet3!A1)".to_string())
        );
        assert_eq!(
            shift_formula("=IFERROR(Sheet2!A1,#REF!)", "Sheet1", ShiftAxis::Row, 1, 1, true),
            Some("=IFERROR(Sheet2!A1,#REF!)".to_string())
        );
        // Deleting rows this sheet owns breaks a local reference, as before,
        // but a reference to another sheet keeps pointing at it.
        assert_eq!(
            shift_formula("=Sheet2!A5", "Sheet1", ShiftAxis::Row, 5, 1, false),
            Some("=Sheet2!A5".to_string())
        );
        assert_eq!(
            shift_formula("=Sheet1!A5", "Sheet1", ShiftAxis::Row, 5, 1, false),
            None
        );
    }

    #[test]
    fn moving_a_formula_down_moves_relative_rows_only() {
        assert_eq!(shift_formula_rows("=A2*2", 2), Some("=A4*2".to_string()));
        assert_eq!(shift_formula_rows("=A2", -1), Some("=A1".to_string()));
        // `$` locks stay; mixed locks move only the free part.
        assert_eq!(shift_formula_rows("=$A$2+A$2+$A2", 3), Some("=$A$2+A$2+$A5".to_string()));
        // Ranges and whole rows move both free ends.
        assert_eq!(shift_formula_rows("=SUM(A2:B3)", -1), Some("=SUM(A1:B2)".to_string()));
        assert_eq!(shift_formula_rows("=SUM(2:5)+SUM($2:5)", 1), Some("=SUM(3:6)+SUM($2:6)".to_string()));
        assert_eq!(shift_formula_rows("=SUM(A:A)+SUM(2:2)", 0), Some("=SUM(A:A)+SUM(2:2)".to_string()));
        // Sheet names, quoted names and 3D names stay as written.
        assert_eq!(
            shift_formula_rows("=Sheet2!A2+'My Sheet'!$B$2+Sheet1:Sheet3!C2", 2),
            Some("=Sheet2!A4+'My Sheet'!$B$2+Sheet1:Sheet3!C4".to_string())
        );
        // Text, function names, error values and a row 1 move.
        assert_eq!(shift_formula_rows("=\"A2\"&A2", 1), Some("=\"A2\"&A3".to_string()));
        assert_eq!(shift_formula_rows("=LOG10(A2)", 1), Some("=LOG10(A3)".to_string()));
        assert_eq!(shift_formula_rows("=IFERROR(A2,#REF!)", 1), Some("=IFERROR(A3,#REF!)".to_string()));
        assert_eq!(shift_formula_rows("=A2", -2), None);
        assert_eq!(shift_formula_rows("=SUM(A2:B2)", -2), None);
        assert_eq!(shift_formula_rows("=Q1Sales+A2", 1), Some("=Q1Sales+A3".to_string()));
        assert_eq!(shift_formula_rows("plain", 4), Some("plain".to_string()));
    }

    #[test]
    fn sorting_rows_moves_cells_formats_and_formulas() {
        let mut sheet = SheetData::new("S".to_string());
        sheet.set_cell_value(2, 1, "30".to_string());
        sheet.set_cell_value(2, 2, "=A2*2".to_string());
        sheet.set_cell_format(2, 2, bold_format());
        sheet.set_cell_value(3, 1, "10".to_string());
        sheet.set_cell_value(3, 2, "=A3*2".to_string());

        // Row 3 goes on top, row 2 goes below.
        sheet
            .reorder_rows(2, 3, 1, 2, &[Some(3), Some(2)])
            .expect("reorder");

        assert_eq!(sheet.get_cell(2, 1).unwrap().raw_value, "10");
        let formula = sheet.get_cell(3, 2).expect("formula moved down");
        assert_eq!(formula.raw_value, "=A3*2", "relative row follows the cell");
        assert!(formula.format.bold, "format moves with the cell");
        assert_eq!(sheet.get_cell(2, 2).unwrap().raw_value, "=A2*2");
        assert!(!sheet.get_cell(2, 2).unwrap().format.bold);
    }

    #[test]
    fn removing_rows_moves_kept_rows_up_and_clears_the_rest() {
        let mut sheet = SheetData::new("S".to_string());
        sheet.set_cell_value(2, 1, "a".to_string());
        sheet.set_cell_value(2, 2, "=A2&\"!\"".to_string());
        sheet.set_cell_value(3, 1, "a".to_string());
        sheet.set_cell_value(3, 2, "=A3&\"!\"".to_string());
        sheet.set_cell_value(4, 1, "b".to_string());
        sheet.set_cell_value(4, 2, "=A4&\"!\"".to_string());
        sheet.set_cell_format(4, 2, bold_format());

        // Row 3 is a duplicate and goes; row 4 moves up to row 3.
        sheet
            .reorder_rows(2, 4, 1, 2, &[Some(2), Some(4), None])
            .expect("dedupe");

        assert_eq!(sheet.get_cell(2, 1).unwrap().raw_value, "a");
        assert_eq!(sheet.get_cell(3, 1).unwrap().raw_value, "b");
        let formula = sheet.get_cell(3, 2).expect("kept formula moved up");
        assert_eq!(formula.raw_value, "=A3&\"!\"");
        assert!(formula.format.bold);
        assert!(sheet.get_cell(4, 1).is_none(), "dropped row is clear");
        assert!(sheet.get_cell(4, 2).is_none());
    }

    #[test]
    fn a_bad_row_order_is_refused() {
        let mut sheet = SheetData::new("S".to_string());
        assert!(sheet.reorder_rows(2, 3, 1, 2, &[Some(2)]).is_err(), "wrong length");
        assert!(sheet.reorder_rows(2, 3, 1, 2, &[Some(2), Some(2)]).is_err(), "row twice");
        assert!(sheet.reorder_rows(2, 3, 1, 2, &[Some(5), Some(2)]).is_err(), "outside");
        assert!(sheet.reorder_rows(3, 2, 1, 2, &[]).is_err(), "bad block");
    }

    #[test]
    fn a_formula_moved_above_row_one_becomes_ref_error() {
        let mut sheet = SheetData::new("S".to_string());
        sheet.set_cell_value(3, 1, "=A1".to_string());
        sheet.reorder_rows(2, 3, 1, 1, &[Some(3), None]).expect("reorder");
        assert_eq!(sheet.get_cell(2, 1).unwrap().raw_value, "=#REF!");
    }
}
