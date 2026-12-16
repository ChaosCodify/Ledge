// Filter rules and multi-key sort for a sheet.

use std::cmp::Ordering;
use serde::{Deserialize, Serialize};
use super::cell::{CellData, EvaluatedValue};
use super::color_rule::{format_range, parse_ranges, shift_ranges};
use super::sheet::{SheetData, ShiftAxis};

/// One filter rule on one column of the filter range.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct FilterColumn {
    /// Column offset from the first column of the filter range (0 = first).
    pub col: u32,
    /// "values", "contains", "greater", "less", "top10", or "other".
    pub kind: String,
    /// Text or number a rule compares with.
    pub value: String,
    /// Ticked values for a "values" rule.
    pub values: Vec<String>,
    /// N for "top10".
    pub rank: u32,
    /// Raw XML of a rule we keep as it is in the file.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub raw: String,
}

/// One key of a multi-key sort.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct SortKey {
    /// Column offset from the first column of the sorted block (0 = first).
    pub col: u32,
    /// "asc", "desc", "fill", "font", or "list".
    pub order: String,
    /// Colour for "fill" and "font"; that colour goes on top.
    pub color: String,
    /// Custom list for "list", in order.
    pub list: Vec<String>,
}

impl Default for SortKey {
    fn default() -> Self {
        Self {
            col: 0,
            order: "asc".to_string(),
            color: String::new(),
            list: Vec::new(),
        }
    }
}

/// Text of a cell as the filter sees it.
pub fn filter_text(cell: Option<&CellData>) -> String {
    cell.map(|c| c.evaluated_value.to_display_string()).unwrap_or_default()
}

fn cell_number(cell: Option<&CellData>) -> Option<f64> {
    match cell.map(|c| &c.evaluated_value) {
        Some(EvaluatedValue::Number(n)) => Some(*n),
        _ => {
            let text = filter_text(cell);
            let trimmed = text.trim();
            if trimmed.is_empty() {
                None
            } else {
                trimmed.parse::<f64>().ok()
            }
        }
    }
}

fn rule_is_active(rule: &FilterColumn) -> bool {
    match rule.kind.as_str() {
        "values" => !rule.values.is_empty(),
        "contains" => !rule.value.trim().is_empty(),
        "greater" | "less" => rule.value.trim().parse::<f64>().is_ok(),
        "top10" => rule.rank > 0,
        _ => false,
    }
}

fn passes(rule: &FilterColumn, text: &str, number: Option<f64>, threshold: Option<f64>) -> bool {
    match rule.kind.as_str() {
        "values" => rule
            .values
            .iter()
            .any(|v| v.eq_ignore_ascii_case(text) || (v.is_empty() && text.trim().is_empty())),
        "contains" => {
            let wanted = rule.value.trim().to_lowercase();
            !wanted.is_empty() && text.to_lowercase().contains(&wanted)
        }
        "greater" => match (number, rule.value.trim().parse::<f64>().ok()) {
            (Some(v), Some(limit)) => v > limit,
            _ => false,
        },
        "less" => match (number, rule.value.trim().parse::<f64>().ok()) {
            (Some(v), Some(limit)) => v < limit,
            _ => false,
        },
        "top10" => match (number, threshold) {
            (Some(v), Some(limit)) => v >= limit,
            _ => false,
        },
        _ => true,
    }
}

/// Rows hidden by the filter of a sheet. The first row of the range is the
/// header, so it is never hidden. Rows hide; they are not deleted.
pub fn hidden_rows(sheet: &SheetData) -> Vec<u32> {
    let Some(&(r1, c1, r2, c2)) = parse_ranges(&sheet.filter_range).first() else {
        return Vec::new();
    };
    if r2 <= r1 {
        return Vec::new();
    }
    let active: Vec<&FilterColumn> = sheet
        .filter_columns
        .iter()
        .filter(|rule| rule_is_active(rule) && c1 + rule.col <= c2)
        .collect();
    if active.is_empty() {
        return Vec::new();
    }
    let mut thresholds: Vec<Option<f64>> = Vec::with_capacity(active.len());
    for rule in &active {
        if rule.kind == "top10" {
            let col = c1 + rule.col;
            let mut numbers: Vec<f64> = Vec::new();
            for row in (r1 + 1)..=r2 {
                if let Some(n) = cell_number(sheet.get_cell(row, col)) {
                    numbers.push(n);
                }
            }
            numbers.sort_by(|a, b| b.partial_cmp(a).unwrap_or(Ordering::Equal));
            let rank = rule.rank.max(1) as usize;
            thresholds.push(numbers.get(rank - 1).copied().or_else(|| numbers.last().copied()));
        } else {
            thresholds.push(None);
        }
    }
    let mut hidden = Vec::new();
    for row in (r1 + 1)..=r2 {
        let mut show = true;
        for (index, rule) in active.iter().enumerate() {
            let cell = sheet.get_cell(row, c1 + rule.col);
            let text = filter_text(cell);
            let number = cell_number(cell);
            if !passes(rule, &text, number, thresholds[index]) {
                show = false;
                break;
            }
        }
        if !show {
            hidden.push(row);
        }
    }
    hidden
}

fn value_cmp(a: &str, b: &str) -> Ordering {
    match (a.trim().parse::<f64>(), b.trim().parse::<f64>()) {
        (Ok(x), Ok(y)) => x.partial_cmp(&y).unwrap_or(Ordering::Equal).then_with(|| a.cmp(b)),
        (Ok(_), Err(_)) => Ordering::Less,
        (Err(_), Ok(_)) => Ordering::Greater,
        _ => a.to_lowercase().cmp(&b.to_lowercase()).then_with(|| a.cmp(b)),
    }
}

/// The distinct values of one column inside the filter range, numbers first
/// and blanks last, for the tick list of the filter popup.
pub fn filter_values(sheet: &SheetData, col: u32) -> Vec<String> {
    let Some(&(r1, c1, r2, c2)) = parse_ranges(&sheet.filter_range).first() else {
        return Vec::new();
    };
    if col < c1 || col > c2 || r2 <= r1 {
        return Vec::new();
    }
    let mut seen: Vec<String> = Vec::new();
    for row in (r1 + 1)..=r2 {
        let text = filter_text(sheet.get_cell(row, col));
        if !seen.iter().any(|v| v == &text) {
            seen.push(text);
        }
        if seen.len() >= 2000 {
            break;
        }
    }
    seen.sort_by(|a, b| {
        if a.is_empty() != b.is_empty() {
            if a.is_empty() { Ordering::Greater } else { Ordering::Less }
        } else {
            value_cmp(a, b)
        }
    });
    seen
}

/// Check a filter sent by the grid and put its columns in order.
pub fn normalize_filter(
    range: &str,
    columns: Vec<FilterColumn>,
) -> Result<(String, Vec<FilterColumn>), String> {
    let rects = parse_ranges(range);
    if rects.len() != 1 {
        return Err("Select a data range first".to_string());
    }
    let (r1, c1, r2, c2) = rects[0];
    if r2 <= r1 {
        return Err("The filter needs a header row and at least one row below it".to_string());
    }
    let width = c2 - c1 + 1;
    let mut out: Vec<FilterColumn> = Vec::new();
    for mut rule in columns {
        if rule.col >= width {
            return Err("A filter column is outside the range".to_string());
        }
        rule.kind = rule.kind.trim().to_string();
        rule.value = rule.value.trim().to_string();
        match rule.kind.as_str() {
            "values" => {
                let mut clean: Vec<String> = Vec::new();
                for v in &rule.values {
                    if !clean.iter().any(|x| x == v) {
                        clean.push(v.clone());
                    }
                }
                rule.values = clean;
            }
            "contains" => {
                if rule.value.is_empty() {
                    return Err("Enter the text to look for".to_string());
                }
            }
            "greater" | "less" => {
                if rule.value.parse::<f64>().is_err() {
                    return Err("Enter a number to compare with".to_string());
                }
            }
            "top10" => {
                rule.rank = rule.rank.clamp(1, 10_000);
            }
            "other" => {
                if rule.raw.trim().is_empty() {
                    return Err("Unknown filter rule".to_string());
                }
            }
            _ => return Err("Unknown filter rule".to_string()),
        }
        if let Some(existing) = out.iter_mut().find(|r| r.col == rule.col) {
            *existing = rule;
        } else {
            out.push(rule);
        }
    }
    out.sort_by_key(|r| r.col);
    Ok((format_range(r1, c1, r2, c2), out))
}

fn shift_col(abs: u32, at: u32, count: u32, insert: bool) -> Option<u32> {
    if insert {
        Some(if abs >= at { abs + count } else { abs })
    } else {
        let end = at + count;
        if abs >= at && abs < end {
            None
        } else if abs >= end {
            Some(abs - count)
        } else {
            Some(abs)
        }
    }
}

/// Row and column edits move the filter range (and its columns) with them.
pub fn shift_filter(sheet: &mut SheetData, axis: ShiftAxis, at: u32, count: u32, insert: bool) {
    if sheet.filter_range.trim().is_empty() {
        return;
    }
    let Some(&(_, c1, _, _)) = parse_ranges(&sheet.filter_range).first() else {
        return;
    };
    let shifted = shift_ranges(&sheet.filter_range, axis, at, count, insert);
    let Some(&(nr1, nc1, nr2, nc2)) = parse_ranges(&shifted).first() else {
        sheet.filter_range.clear();
        sheet.filter_columns.clear();
        sheet.filter_changed = true;
        return;
    };
    let mut kept: Vec<FilterColumn> = Vec::new();
    for rule in &sheet.filter_columns {
        let abs = c1 + rule.col;
        let new_abs = match axis {
            ShiftAxis::Row => Some(abs),
            ShiftAxis::Col => shift_col(abs, at, count, insert),
        };
        if let Some(abs) = new_abs {
            if abs >= nc1 && abs <= nc2 {
                let mut moved = rule.clone();
                moved.col = abs - nc1;
                kept.push(moved);
            }
        }
    }
    kept.sort_by_key(|r| r.col);
    sheet.filter_range = format_range(nr1, nc1, nr2, nc2);
    sheet.filter_columns = kept;
    sheet.filter_changed = true;
}

// ---------------------------------------------------------------- sort

fn sort_kind(cell: Option<&CellData>) -> (u8, f64, String) {
    let Some(cell) = cell else {
        return (3, 0.0, String::new());
    };
    if cell.raw_value.is_empty() {
        return (3, 0.0, String::new());
    }
    match &cell.evaluated_value {
        EvaluatedValue::Number(n) => (0, *n, String::new()),
        EvaluatedValue::Text(t) => (1, 0.0, t.to_lowercase()),
        EvaluatedValue::Boolean(b) => (2, if *b { 1.0 } else { 0.0 }, String::new()),
        EvaluatedValue::Error(e) => (1, 0.0, format!("#{}", e).to_lowercase()),
        EvaluatedValue::Empty => (1, 0.0, cell.raw_value.to_lowercase()),
    }
}

fn compare_values(a: Option<&CellData>, b: Option<&CellData>, desc: bool) -> Ordering {
    let (ka, na, ta) = sort_kind(a);
    let (kb, nb, tb) = sort_kind(b);
    // Empty cells stay at the bottom, whichever way we sort.
    if ka == 3 && kb == 3 {
        return Ordering::Equal;
    }
    if ka == 3 {
        return Ordering::Greater;
    }
    if kb == 3 {
        return Ordering::Less;
    }
    let ord = if ka != kb {
        ka.cmp(&kb)
    } else if ka == 0 || ka == 2 {
        na.partial_cmp(&nb).unwrap_or(Ordering::Equal)
    } else {
        ta.cmp(&tb)
    };
    if desc { ord.reverse() } else { ord }
}

/// The row order a multi-key sort makes: a list of 1-based row numbers for
/// rows `start..=last_row` (the header row stays out). Keys are tried in
/// order; the first one that tells two rows apart decides.
pub fn sort_order(
    sheet: &SheetData,
    first_row: u32,
    last_row: u32,
    first_col: u32,
    last_col: u32,
    header: bool,
    keys: &[SortKey],
) -> Result<Vec<u32>, String> {
    let start = if header { first_row + 1 } else { first_row };
    if start >= last_row {
        return Err("Select two or more rows first".to_string());
    }
    if keys.is_empty() {
        return Err("Add at least one sort key".to_string());
    }
    let width = last_col.saturating_sub(first_col) + 1;
    for key in keys {
        if key.col >= width {
            return Err("A sort key column is outside the range".to_string());
        }
        if !matches!(key.order.as_str(), "asc" | "desc" | "fill" | "font" | "list") {
            return Err("Unknown sort order".to_string());
        }
    }
    let mut rows: Vec<u32> = (start..=last_row).collect();
    rows.sort_by(|&ra, &rb| {
        for key in keys {
            let col = first_col + key.col;
            let a = sheet.get_cell(ra, col);
            let b = sheet.get_cell(rb, col);
            let ord = match key.order.as_str() {
                "fill" | "font" => {
                    let rank = |cell: Option<&CellData>| -> u8 {
                        let color = cell.and_then(|c| {
                            if key.order == "fill" {
                                c.format.bg_color.as_deref()
                            } else {
                                c.format.font_color.as_deref()
                            }
                        });
                        if !key.color.is_empty()
                            && color.map(|v| v.eq_ignore_ascii_case(&key.color)).unwrap_or(false)
                        {
                            0
                        } else {
                            1
                        }
                    };
                    rank(a).cmp(&rank(b))
                }
                "list" => {
                    let rank = |cell: Option<&CellData>| -> usize {
                        let text = filter_text(cell);
                        key.list
                            .iter()
                            .position(|item| item.trim().eq_ignore_ascii_case(text.trim()))
                            .unwrap_or(key.list.len())
                    };
                    rank(a).cmp(&rank(b))
                }
                "desc" => compare_values(a, b, true),
                _ => compare_values(a, b, false),
            };
            if ord != Ordering::Equal {
                return ord;
            }
        }
        Ordering::Equal
    });
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sheet_with(rows: &[&[&str]]) -> SheetData {
        let mut sheet = SheetData::new("Sheet1".to_string());
        for (r, row) in rows.iter().enumerate() {
            for (c, value) in row.iter().enumerate() {
                sheet.set_cell_value((r + 1) as u32, (c + 1) as u32, value.to_string());
            }
        }
        sheet
    }

    fn rule(col: u32, kind: &str, value: &str) -> FilterColumn {
        FilterColumn {
            col,
            kind: kind.to_string(),
            value: value.to_string(),
            ..FilterColumn::default()
        }
    }

    #[test]
    fn value_ticks_hide_rows_that_are_not_ticked() {
        let mut sheet = sheet_with(&[
            &["Fruit", "Qty"],
            &["apple", "10"],
            &["pear", "20"],
            &["Apple", "30"],
            &["plum", "40"],
        ]);
        sheet.filter_range = "A1:B5".to_string();
        sheet.filter_columns = vec![FilterColumn {
            col: 0,
            kind: "values".to_string(),
            values: vec!["apple".to_string(), "plum".to_string()],
            ..FilterColumn::default()
        }];
        assert_eq!(hidden_rows(&sheet), vec![3]);
        // All values ticked is the same as no rule.
        sheet.filter_columns[0].values = vec![
            "apple".to_string(),
            "pear".to_string(),
            "Apple".to_string(),
            "plum".to_string(),
        ];
        assert!(hidden_rows(&sheet).is_empty());
    }

    #[test]
    fn contains_greater_less_and_top_n_rules() {
        let mut sheet = sheet_with(&[
            &["Name", "Qty"],
            &["Alpha", "10"],
            &["Beta", "40"],
            &["Gamma", "20"],
            &["Delta", "30"],
        ]);
        sheet.filter_range = "A1:B5".to_string();

        sheet.filter_columns = vec![rule(0, "contains", "ET")];
        assert_eq!(hidden_rows(&sheet), vec![2, 4, 5], "only Beta has ET");

        sheet.filter_columns = vec![rule(1, "greater", "20")];
        assert_eq!(hidden_rows(&sheet), vec![2, 4], "10 and 20 are not greater");

        sheet.filter_columns = vec![rule(1, "less", "25")];
        assert_eq!(hidden_rows(&sheet), vec![3, 5]);

        sheet.filter_columns = vec![FilterColumn {
            col: 1,
            kind: "top10".to_string(),
            rank: 2,
            ..FilterColumn::default()
        }];
        assert_eq!(hidden_rows(&sheet), vec![2, 4], "40 and 30 stay");

        // Two columns both apply.
        sheet.filter_columns = vec![
            rule(0, "contains", "a"),
            rule(1, "greater", "15"),
        ];
        assert_eq!(hidden_rows(&sheet), vec![2], "only Alpha 10 fails both rules");
    }

    #[test]
    fn a_clear_filter_and_out_of_range_columns_hide_nothing() {
        let mut sheet = sheet_with(&[&["Name", "Qty"], &["a", "1"], &["b", "2"]]);
        sheet.filter_range = "A1:B3".to_string();
        assert!(hidden_rows(&sheet).is_empty());
        sheet.filter_columns = vec![rule(5, "contains", "x")];
        assert!(hidden_rows(&sheet).is_empty());
    }

    #[test]
    fn values_for_the_popup_are_unique_numbers_first_blanks_last() {
        let sheet = sheet_with(&[
            &["Name", "Qty"],
            &["b", "10"],
            &["a", "2"],
            &["b", "10"],
            &["", ""],
            &["c", "30"],
        ]);
        let mut sheet = sheet;
        sheet.filter_range = "A1:B6".to_string();
        assert_eq!(
            filter_values(&sheet, 2),
            vec!["2".to_string(), "10".to_string(), "30".to_string(), "".to_string()]
        );
        assert_eq!(
            filter_values(&sheet, 1),
            vec!["a".to_string(), "b".to_string(), "c".to_string(), "".to_string()]
        );
        assert!(filter_values(&sheet, 3).is_empty());
    }

    #[test]
    fn sent_filters_are_checked() {
        assert!(normalize_filter("A1:B5", vec![rule(0, "greater", "ten")]).is_err());
        assert!(normalize_filter("A1:B5", vec![rule(0, "contains", "")]).is_err());
        assert!(normalize_filter("A1:A5", vec![rule(1, "contains", "x")]).is_err());
        assert!(normalize_filter("A1:B1", vec![]).is_err(), "needs a data row");
        let (range, columns) = normalize_filter(
            "a1:b5",
            vec![rule(1, "top10", ""), rule(0, "greater", " 5 ")],
        )
        .expect("valid");
        assert_eq!(range, "A1:B5");
        assert_eq!(columns[0].col, 0, "columns are put in order");
        assert_eq!(columns[0].value, "5");
        let (_, columns) = normalize_filter("A1:B5", vec![FilterColumn { col: 0, kind: "top10".to_string(), rank: 0, ..FilterColumn::default() }]).expect("top");
        assert_eq!(columns[0].rank, 1);
    }

    #[test]
    fn the_filter_range_moves_with_rows_and_columns() {
        let mut sheet = sheet_with(&[&["A", "B", "C"], &["1", "2", "3"], &["4", "5", "6"]]);
        sheet.filter_range = "A1:C3".to_string();
        sheet.filter_columns = vec![rule(2, "contains", "3"), rule(0, "contains", "1")];

        // A row above the filter shifts the whole range down.
        shift_filter(&mut sheet, ShiftAxis::Row, 1, 1, true);
        assert_eq!(sheet.filter_range, "A2:C4");
        assert_eq!(sheet.filter_columns.iter().map(|r| r.col).collect::<Vec<_>>(), vec![0, 2]);
        // A column inserted before column B moves the rule on the old C to D.
        shift_filter(&mut sheet, ShiftAxis::Col, 2, 1, true);
        assert_eq!(sheet.filter_range, "A2:D4");
        assert_eq!(sheet.filter_columns.iter().map(|r| r.col).collect::<Vec<_>>(), vec![0, 3]);
        // Deleting the first column removes the rule on it.
        shift_filter(&mut sheet, ShiftAxis::Col, 1, 1, false);
        assert_eq!(sheet.filter_range, "A2:C4");
        assert_eq!(sheet.filter_columns.len(), 1);
        assert_eq!(sheet.filter_columns[0].col, 2);
        assert!(sheet.filter_changed);
        // Deleting every data row drops the filter.
        sheet.filter_range = "A1:B3".to_string();
        shift_filter(&mut sheet, ShiftAxis::Row, 2, 2, false);
        assert_eq!(sheet.filter_range, "A1:B1");
        shift_filter(&mut sheet, ShiftAxis::Row, 1, 1, false);
        assert!(sheet.filter_range.is_empty());
        assert!(sheet.filter_columns.is_empty());
    }

    #[test]
    fn a_multi_key_sort_uses_each_key_in_turn() {
        let sheet = sheet_with(&[
            &["Dept", "Pay", "Name", "Mark"],
            &["b", "20", "x", "B"],
            &["a", "10", "y", "A"],
            &["a", "20", "z", "B"],
            &["b", "10", "w", "A"],
            &["a", "10", "v", "A"],
        ]);
        let keys = vec![
            SortKey::default(),
            SortKey { col: 1, order: "desc".to_string(), ..SortKey::default() },
        ];
        // Dept A to Z, then Pay Z to A. Rows are 1-based data rows: 2..6.
        let order = sort_order(&sheet, 1, 6, 1, 4, true, &keys).expect("sorted");
        assert_eq!(order, vec![4, 3, 6, 2, 5]);
        assert_eq!(order.len(), 5, "the header row stays out");

        // Colour sort: the chosen fill goes on top, the rest keep their order.
        let mut colored = sheet.clone();
        for row in 2..=6u32 {
            let mut cell = colored.get_cell(row, 1).unwrap().clone();
            cell.format.bg_color = Some(if row == 4 || row == 6 { "#FFC7CE".to_string() } else { "#FFFFFF".to_string() });
            colored.cells.insert((row, 1), cell);
        }
        let fill = SortKey { col: 0, order: "fill".to_string(), color: "#ffc7ce".to_string(), ..SortKey::default() };
        let order = sort_order(&colored, 1, 6, 1, 1, true, &[fill]).expect("sorted by fill");
        assert_eq!(order, vec![4, 6, 2, 3, 5]);

        // Custom list: Low, Mid, High.
        let listed = sheet_with(&[
            &["Size"],
            &["High"],
            &["Low"],
            &["Mid"],
            &["Other"],
            &["low"],
        ]);
        let list = SortKey {
            col: 0,
            order: "list".to_string(),
            list: vec!["Low".to_string(), "Mid".to_string(), "High".to_string()],
            ..SortKey::default()
        };
        let order = sort_order(&listed, 1, 6, 1, 1, true, &[list]).expect("sorted by list");
        assert_eq!(order, vec![3, 6, 4, 2, 5]);
    }

    #[test]
    fn bad_sort_input_is_refused() {
        let sheet = sheet_with(&[&["A"], &["1"], &["2"]]);
        assert!(sort_order(&sheet, 1, 3, 1, 1, true, &[]).is_err());
        let bad = SortKey { col: 5, ..SortKey::default() };
        assert!(sort_order(&sheet, 1, 3, 1, 1, true, &[bad]).is_err());
        let wrong = SortKey { col: 0, order: "sideways".to_string(), ..SortKey::default() };
        assert!(sort_order(&sheet, 1, 3, 1, 1, true, &[wrong]).is_err());
        // No header: the first row sorts too.
        let order = sort_order(&sheet, 1, 3, 1, 1, false, &[SortKey::default()]).expect("sorted");
        assert_eq!(order, vec![2, 3, 1]);
    }
}
