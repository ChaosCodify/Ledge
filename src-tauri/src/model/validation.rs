//! Input checks (data validation): the rules in the model, what each rule
//! allows, and which cells of a sheet hold a value that breaks a rule.
//!
//! A rule never blocks a value. It only marks the cell and names a message.
//! That way an imported or pasted value never looks broken.

use serde::{Deserialize, Serialize};
use super::cell::{CellData, EvaluatedValue};
use super::color_rule::{parse_ranges, shift_ranges};
use super::sheet::{parse_iso_date, shift_formula, SheetData, ShiftAxis};
use super::workbook::Workbook;
use crate::formula::eval::FormulaEngine;

/// One input check on a sheet. `ranges` is Excel's `sqref` text: one or more
/// cell ranges separated by spaces, like `A1:A10 B2`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct DataValidation {
    pub ranges: String,
    /// "", "whole", "decimal", "list", "date", "time", "textLength", "custom",
    /// or "other" for a rule we keep as raw XML.
    pub kind: String,
    /// "between", "notBetween", "equal", "notEqual", "greaterThan", "lessThan",
    /// "greaterThanOrEqual" or "lessThanOrEqual". Empty for list, custom and
    /// any-value rules.
    pub operator: String,
    /// First limit, list source or custom formula. Stored as Excel writes it,
    /// with no leading `=`. A typed list is `"A,B,C"` with the quotes.
    pub formula1: String,
    /// Second limit, for "between" and "notBetween".
    pub formula2: String,
    pub allow_blank: bool,
    /// True when the in-cell dropdown arrow is hidden (Excel's `showDropDown`).
    pub hide_dropdown: bool,
    pub show_input: bool,
    pub show_error: bool,
    /// "stop", "warning" or "information".
    pub error_style: String,
    pub prompt_title: String,
    pub prompt: String,
    pub error_title: String,
    pub error: String,
    /// The `<dataValidation ...>` text read from an opened file. Written back
    /// with its `sqref` swapped for `ranges`, so attributes we do not name stay.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub raw: String,
}

pub fn is_known_kind(kind: &str) -> bool {
    matches!(
        kind,
        "" | "whole" | "decimal" | "list" | "date" | "time" | "textLength" | "custom"
    )
}

pub fn is_known_operator(op: &str) -> bool {
    matches!(
        op,
        "between"
            | "notBetween"
            | "equal"
            | "notEqual"
            | "greaterThan"
            | "lessThan"
            | "greaterThanOrEqual"
            | "lessThanOrEqual"
    )
}

/// "hh:mm" or "hh:mm:ss" as a part of one day (0 to 1).
pub fn parse_time(text: &str) -> Option<f64> {
    let parts: Vec<&str> = text.trim().split(':').collect();
    if parts.len() < 2 || parts.len() > 3 {
        return None;
    }
    let hours: f64 = parts[0].parse().ok()?;
    let minutes: f64 = parts[1].parse().ok()?;
    let seconds: f64 = if parts.len() == 3 { parts[2].parse().ok()? } else { 0.0 };
    if !(0.0..24.0).contains(&hours) || !(0.0..60.0).contains(&minutes) || !(0.0..60.0).contains(&seconds) {
        return None;
    }
    Some((hours * 3600.0 + minutes * 60.0 + seconds) / 86400.0)
}

fn is_between(op: &str) -> bool {
    op == "between" || op == "notBetween"
}

/// A date or time limit typed as text becomes Excel's day serial or day part.
fn limit_text(kind: &str, text: &str) -> String {
    let clean = text.trim().trim_start_matches('=');
    if kind == "date" {
        if let Some(serial) = parse_iso_date(clean) {
            return format!("{}", serial);
        }
    }
    if kind == "time" {
        if let Some(part) = parse_time(clean) {
            return format!("{}", part);
        }
    }
    clean.to_string()
}

/// Check the rules sent by the dialog: ranges, kind, operator and limits.
pub fn normalize_validations(rules: Vec<DataValidation>) -> Result<Vec<DataValidation>, String> {
    let mut out = Vec::with_capacity(rules.len());
    for (index, mut rule) in rules.into_iter().enumerate() {
        let number = index + 1;
        let ranges = rule.ranges.split_whitespace().collect::<Vec<_>>().join(" ");
        if parse_ranges(&ranges).is_empty() {
            return Err(format!("Rule {}: enter a cell range like A1:A10", number));
        }
        rule.ranges = ranges;
        let kind = rule.kind.trim().to_string();
        rule.kind = if kind == "none" { String::new() } else { kind };
        if !is_known_kind(&rule.kind) && !(rule.kind == "other" && !rule.raw.trim().is_empty()) {
            return Err(format!("Rule {}: unknown rule kind", number));
        }
        if rule.kind == "other" {
            rule.operator = rule.operator.trim().to_string();
            out.push(rule);
            continue;
        }
        let mut formula1 = rule.formula1.trim().to_string();
        if !formula1.starts_with('"') {
            formula1 = limit_text(&rule.kind, &formula1);
        }
        let mut formula2 = rule.formula2.trim().to_string();
        if !formula2.is_empty() {
            formula2 = limit_text(&rule.kind, &formula2);
        }
        let mut operator = rule.operator.trim().to_string();
        if rule.kind == "" || rule.kind == "list" || rule.kind == "custom" {
            operator.clear();
            formula2.clear();
        } else {
            if operator.is_empty() {
                operator = "between".to_string();
            }
            if !is_known_operator(&operator) {
                return Err(format!("Rule {}: unknown condition", number));
            }
            if operator == "between" && formula2.is_empty() {
                operator = "equal".to_string();
            }
        }
        match rule.kind.as_str() {
            "list" => {
                if formula1.is_empty() {
                    return Err(format!("Rule {}: enter the list source, like A1:A5 or \"Yes,No\"", number));
                }
            }
            "custom" => {
                if formula1.is_empty() {
                    return Err(format!("Rule {}: enter a formula, like =A1>10", number));
                }
            }
            "whole" | "decimal" | "date" | "time" | "textLength" => {
                if formula1.is_empty() {
                    return Err(format!("Rule {}: enter a value for the limit", number));
                }
                if is_between(&operator) && formula2.is_empty() {
                    return Err(format!("Rule {}: enter the second limit", number));
                }
            }
            _ => {}
        }
        let style = rule.error_style.trim().to_lowercase();
        rule.error_style = match style.as_str() {
            "warning" | "information" => style,
            _ => "stop".to_string(),
        };
        for text in [
            &mut rule.prompt_title,
            &mut rule.prompt,
            &mut rule.error_title,
            &mut rule.error,
        ] {
            *text = text.trim().to_string();
        }
        rule.operator = operator;
        rule.formula1 = formula1;
        rule.formula2 = formula2;
        out.push(rule);
    }
    Ok(out)
}

/// Remove a leading `=` and the `$` locks from a cell reference.
fn plain_ref(text: &str) -> String {
    text.trim().trim_start_matches('=').replace('$', "")
}

/// The items of a list rule, or None when its source cannot be read.
fn list_options(workbook: &Workbook, sheet_idx: usize, rule: &DataValidation) -> Option<Vec<String>> {
    let source = rule.formula1.trim().trim_start_matches('=');
    if source.is_empty() {
        return None;
    }
    if source.starts_with('"') {
        let inner = source.strip_prefix('"')?.strip_suffix('"').unwrap_or(source.trim_start_matches('"'));
        let items: Vec<String> = inner
            .split(',')
            .map(|item| item.replace("\"\"", "\"").trim().to_string())
            .filter(|item| !item.is_empty())
            .collect();
        return Some(items);
    }
    // A range, maybe on another sheet: Sheet2!A1:A5 or 'My Sheet'!A1:A5.
    let (target_idx, reference) = match source.rsplit_once('!') {
        Some((sheet_text, range)) => {
            let wanted = sheet_text.trim().trim_matches('\'').replace("''", "'");
            let idx = workbook
                .sheets
                .iter()
                .position(|s| s.name.eq_ignore_ascii_case(&wanted))?;
            (idx, range)
        }
        None => (sheet_idx, source),
    };
    let sheet = workbook.sheets.get(target_idx)?;
    let rects = parse_ranges(&plain_ref(reference));
    if rects.is_empty() {
        return None;
    }
    let mut found: Vec<(u32, u32, String)> = Vec::new();
    for (&(row, col), cell) in &sheet.cells {
        if !rects
            .iter()
            .any(|&(r1, c1, r2, c2)| row >= r1 && row <= r2 && col >= c1 && col <= c2)
        {
            continue;
        }
        if cell.raw_value.trim().is_empty() {
            continue;
        }
        found.push((row, col, cell.evaluated_value.to_display_string()));
    }
    found.sort_by_key(|(row, col, _)| (*row, *col));
    let mut items: Vec<String> = Vec::new();
    for (_, _, value) in found {
        if !items.contains(&value) {
            items.push(value);
        }
    }
    Some(items)
}

/// A number from a limit: a typed number, or a cell or formula on this sheet.
fn limit_number(workbook: &Workbook, sheet_idx: usize, text: &str, row: u32, col: u32) -> Option<f64> {
    let clean = text.trim();
    if clean.is_empty() {
        return None;
    }
    if let Ok(n) = clean.trim_start_matches('=').parse::<f64>() {
        return Some(n);
    }
    let engine = FormulaEngine::new();
    let formula = if clean.starts_with('=') {
        clean.to_string()
    } else {
        format!("={}", clean)
    };
    match engine.evaluate_formula_text(workbook, sheet_idx, &formula, row, col) {
        EvaluatedValue::Number(n) => Some(n),
        _ => None,
    }
}

fn compare(left: f64, operator: &str, a: f64, b: Option<f64>) -> bool {
    let other = b.unwrap_or(a);
    match operator {
        "between" => left >= a.min(other) && left <= a.max(other),
        "notBetween" => left < a.min(other) || left > a.max(other),
        "equal" => left == a,
        "notEqual" => left != a,
        "greaterThan" => left > a,
        "lessThan" => left < a,
        "greaterThanOrEqual" => left >= a,
        "lessThanOrEqual" => left <= a,
        _ => true,
    }
}

fn cell_display(cell: &CellData) -> String {
    cell.evaluated_value.to_display_string()
}

fn cell_number(cell: &CellData, kind: &str) -> Option<f64> {
    match &cell.evaluated_value {
        EvaluatedValue::Number(n) => Some(*n),
        EvaluatedValue::Text(text) => {
            let plain = text.trim();
            if let Ok(n) = plain.parse::<f64>() {
                return Some(n);
            }
            if kind == "date" {
                return parse_iso_date(plain);
            }
            if kind == "time" {
                return parse_time(plain);
            }
            None
        }
        _ => None,
    }
}

/// True when the value is allowed, false when it breaks the rule, None when
/// this rule cannot be checked (unknown kind, unreadable list source).
fn value_allowed(
    workbook: &Workbook,
    sheet_idx: usize,
    rule: &DataValidation,
    cell: &CellData,
    row: u32,
    col: u32,
    anchor: (u32, u32),
) -> Option<bool> {
    if cell.raw_value.trim().is_empty() || matches!(cell.evaluated_value, EvaluatedValue::Empty) {
        return Some(true);
    }
    match rule.kind.as_str() {
        "" => Some(true),
        "list" => {
            let options = list_options(workbook, sheet_idx, rule)?;
            let shown = cell_display(cell);
            let ok = options.iter().any(|item| {
                item.eq_ignore_ascii_case(&shown)
                    || item.eq_ignore_ascii_case(shown.trim())
                    || match (item.parse::<f64>(), shown.trim().parse::<f64>()) {
                        (Ok(a), Ok(b)) => a == b,
                        _ => false,
                    }
            });
            Some(ok)
        }
        "whole" | "decimal" | "date" | "time" | "textLength" => {
            let operator = if rule.operator.is_empty() { "between" } else { rule.operator.as_str() };
            let left = if rule.kind == "textLength" {
                cell_display(cell).chars().count() as f64
            } else {
                cell_number(cell, &rule.kind)?
            };
            let a = limit_number(workbook, sheet_idx, &rule.formula1, row, col)?;
            let b = if is_between(operator) {
                Some(limit_number(workbook, sheet_idx, &rule.formula2, row, col)?)
            } else {
                None
            };
            if rule.kind == "whole" && left.fract().abs() > 0.0 {
                return Some(false);
            }
            Some(compare(left, operator, a, b))
        }
        "custom" => {
            let mut formula = rule.formula1.trim().to_string();
            if formula.is_empty() {
                return None;
            }
            if !formula.starts_with('=') {
                formula.insert(0, '=');
            }
            let shifted = super::sheet::shift_formula_relative(
                &formula,
                row as i64 - anchor.0 as i64,
                col as i64 - anchor.1 as i64,
            )?;
            let engine = FormulaEngine::new();
            let answer = engine.evaluate_formula_text(workbook, sheet_idx, &shifted, row, col);
            Some(match answer {
                EvaluatedValue::Boolean(true) => true,
                EvaluatedValue::Number(n) => n != 0.0,
                _ => false,
            })
        }
        _ => None,
    }
}

/// Every rule that covers this cell, with the top-left of its first range.
fn rules_at<'a>(rule: &'a DataValidation, row: u32, col: u32) -> Option<(u32, u32)> {
    let rects = parse_ranges(&rule.ranges);
    if !rects.iter().any(|&(r1, c1, r2, c2)| row >= r1 && row <= r2 && col >= c1 && col <= c2) {
        return None;
    }
    rects.first().map(|&(r1, c1, _, _)| (r1, c1))
}

/// Cells in the rectangle that hold a value that breaks a rule, sorted.
pub fn broken_cells_in_rect(
    workbook: &Workbook,
    sheet_idx: usize,
    first_row: u32,
    last_row: u32,
    first_col: u32,
    last_col: u32,
) -> Vec<(u32, u32)> {
    let Some(sheet) = workbook.sheets.get(sheet_idx) else {
        return Vec::new();
    };
    if sheet.validations.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for (&(row, col), cell) in &sheet.cells {
        if row < first_row || row > last_row || col < first_col || col > last_col {
            continue;
        }
        if cell.raw_value.trim().is_empty() {
            continue;
        }
        let broken = sheet.validations.iter().any(|rule| {
            let Some(anchor) = rules_at(rule, row, col) else { return false };
            value_allowed(workbook, sheet_idx, rule, cell, row, col, anchor) == Some(false)
        });
        if broken {
            out.push((row, col));
        }
    }
    out.sort_unstable();
    out
}

/// All broken cells of a sheet, sorted.
pub fn broken_cells(workbook: &Workbook, sheet_idx: usize) -> Vec<(u32, u32)> {
    let Some(sheet) = workbook.sheets.get(sheet_idx) else {
        return Vec::new();
    };
    broken_cells_in_rect(workbook, sheet_idx, 1, u32::MAX, 1, u32::MAX)
        .into_iter()
        .filter(|_| !sheet.validations.is_empty())
        .collect()
}

/// What the grid needs for the active cell: the list arrow and the messages.
#[derive(Debug, Clone, Serialize, Default)]
pub struct ValidationInfo {
    pub has_list: bool,
    pub broken: bool,
    pub show_error: bool,
    pub error_style: String,
    pub error_title: String,
    pub error: String,
    pub show_input: bool,
    pub prompt_title: String,
    pub prompt: String,
}

pub fn info_at(workbook: &Workbook, sheet_idx: usize, row: u32, col: u32) -> ValidationInfo {
    let mut info = ValidationInfo::default();
    let Some(sheet) = workbook.sheets.get(sheet_idx) else {
        return info;
    };
    let cell = sheet.get_cell(row, col);
    for rule in &sheet.validations {
        let Some(anchor) = rules_at(rule, row, col) else { continue };
        if rule.kind == "list" && !rule.hide_dropdown {
            info.has_list = true;
        }
        if info.prompt.is_empty() && info.prompt_title.is_empty() && rule.show_input && !(rule.prompt.is_empty() && rule.prompt_title.is_empty()) {
            info.show_input = true;
            info.prompt_title = rule.prompt_title.clone();
            info.prompt = rule.prompt.clone();
        }
        if !info.broken {
            if let Some(cell) = cell {
                if value_allowed(workbook, sheet_idx, rule, cell, row, col, anchor) == Some(false) {
                    info.broken = true;
                    info.show_error = rule.show_error;
                    info.error_style = if rule.error_style.is_empty() {
                        "stop".to_string()
                    } else {
                        rule.error_style.clone()
                    };
                    info.error_title = rule.error_title.clone();
                    info.error = if rule.error.is_empty() {
                        "This value breaks the rule for this cell.".to_string()
                    } else {
                        rule.error.clone()
                    };
                }
            }
        }
    }
    info
}

/// The items of the list rule that covers this cell, for the dropdown popup.
pub fn list_at(workbook: &Workbook, sheet_idx: usize, row: u32, col: u32) -> Vec<String> {
    let Some(sheet) = workbook.sheets.get(sheet_idx) else {
        return Vec::new();
    };
    for rule in &sheet.validations {
        if rule.kind != "list" || rules_at(rule, row, col).is_none() {
            continue;
        }
        if let Some(items) = list_options(workbook, sheet_idx, rule) {
            return items;
        }
    }
    Vec::new()
}

/// Move the ranges and formula references of a sheet's input checks when rows
/// or columns are inserted or deleted. Returns true when anything changed.
pub fn shift_validations(sheet: &mut SheetData, axis: ShiftAxis, at: u32, count: u32, insert: bool) {
    if sheet.validations.is_empty() {
        return;
    }
    let own_name = sheet.name.clone();
    for rule in &mut sheet.validations {
        rule.ranges = shift_ranges(&rule.ranges, axis, at, count, insert);
        for text in [&mut rule.formula1, &mut rule.formula2] {
            let trimmed = text.trim();
            if trimmed.is_empty() || trimmed.starts_with('"') || trimmed.parse::<f64>().is_ok() {
                continue;
            }
            let has_eq = trimmed.starts_with('=');
            let formula = if has_eq {
                trimmed.to_string()
            } else {
                format!("={}", trimmed)
            };
            if let Some(shifted) = shift_formula(&formula, &own_name, axis, at, count, insert) {
                *text = if has_eq {
                    shifted
                } else {
                    shifted.trim_start_matches('=').to_string()
                };
            }
        }
    }
    sheet.validations.retain(|rule| !rule.ranges.trim().is_empty());
    sheet.validations_changed = true;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::workbook::Workbook;

    fn setup() -> Workbook {
        let mut wb = Workbook::blank();
        let sheet = &mut wb.sheets[0];
        for row in 1..=4u32 {
            sheet.set_cell_value(row, 1, format!("{}", row * 10));
        }
        sheet.set_cell_value(1, 2, "Yes".to_string());
        sheet.set_cell_value(2, 2, "Maybe".to_string());
        sheet.set_cell_value(3, 2, "No".to_string());
        sheet.set_cell_value(4, 2, "Yes".to_string());
        sheet.set_cell_value(1, 3, "short".to_string());
        sheet.set_cell_value(2, 3, "a much longer piece of text".to_string());
        wb
    }

    fn rule(kind: &str, ranges: &str) -> DataValidation {
        DataValidation {
            kind: kind.to_string(),
            ranges: ranges.to_string(),
            operator: "between".to_string(),
            error_style: "stop".to_string(),
            ..DataValidation::default()
        }
    }

    #[test]
    fn whole_number_between_marks_only_the_bad_cells() {
        let mut wb = setup();
        let mut r = rule("whole", "A1:A4");
        r.formula1 = "15".to_string();
        r.formula2 = "35".to_string();
        wb.sheets[0].validations = normalize_validations(vec![r]).expect("clean");
        assert_eq!(broken_cells(&wb, 0), vec![(1, 1), (4, 1)]);
    }

    #[test]
    fn decimal_greater_than_and_not_equal_work() {
        let mut wb = setup();
        let mut r = rule("decimal", "A1:A4");
        r.operator = "greaterThan".to_string();
        r.formula1 = "20".to_string();
        wb.sheets[0].validations = vec![r.clone()];
        assert_eq!(broken_cells(&wb, 0), vec![(1, 1), (2, 1)]);
        r.operator = "notEqual".to_string();
        r.formula1 = "30".to_string();
        wb.sheets[0].validations = vec![r];
        let marks = broken_cells(&wb, 0);
        assert_eq!(marks, vec![(3, 1)], "only 30 is the value that is not allowed");
    }

    #[test]
    fn whole_number_rejects_a_fraction() {
        let mut wb = setup();
        wb.sheets[0].set_cell_value(2, 1, "12.5".to_string());
        let mut r = rule("whole", "A1:A4");
        r.operator = "between".to_string();
        r.formula1 = "1".to_string();
        r.formula2 = "100".to_string();
        wb.sheets[0].validations = vec![r];
        assert_eq!(broken_cells(&wb, 0), vec![(2, 1)]);
    }

    #[test]
    fn typed_list_and_range_list_match_cells() {
        let mut wb = setup();
        let mut list = rule("list", "B1:B4");
        list.formula1 = "\"Yes,No\"".to_string();
        wb.sheets[0].validations = vec![list];
        assert_eq!(broken_cells(&wb, 0), vec![(2, 2)]);
        assert_eq!(list_at(&wb, 0, 1, 2), vec!["Yes".to_string(), "No".to_string()]);
        // A list whose source is a range on the sheet.
        let mut from_range = rule("list", "B1:B4");
        from_range.formula1 = "$C$1:$C$2".to_string();
        wb.sheets[0].set_cell_value(1, 3, "Yes".to_string());
        wb.sheets[0].set_cell_value(2, 3, "No".to_string());
        wb.sheets[0].validations = vec![from_range];
        assert_eq!(broken_cells(&wb, 0), vec![(2, 2)]);
        assert_eq!(list_at(&wb, 0, 1, 2), vec!["Yes".to_string(), "No".to_string()]);
    }

    #[test]
    fn date_and_time_ranges_use_serials() {
        let mut wb = setup();
        wb.sheets[0].set_cell_value(1, 4, "45700".to_string());
        wb.sheets[0].set_cell_value(2, 4, "45500".to_string());
        let mut r = rule("date", "D1:D2");
        r.formula1 = "2025-01-01".to_string();
        r.formula2 = "2025-12-31".to_string();
        let clean = normalize_validations(vec![r]).expect("clean");
        assert_eq!(clean[0].formula1, "45658", "ISO date becomes a serial");
        wb.sheets[0].validations = clean;
        assert_eq!(broken_cells(&wb, 0), vec![(2, 4)]);
        // Time: 09:00 to 17:00; a cell at 0.5 (noon) passes, 0.1 fails.
        let mut t = rule("time", "D1:D2");
        t.formula1 = "09:00".to_string();
        t.formula2 = "17:00".to_string();
        wb.sheets[0].set_cell_value(1, 4, "0.5".to_string());
        wb.sheets[0].set_cell_value(2, 4, "0.1".to_string());
        wb.sheets[0].validations = normalize_validations(vec![t]).expect("clean");
        assert_eq!(broken_cells(&wb, 0), vec![(2, 4)]);
    }

    #[test]
    fn text_length_rule_counts_characters() {
        let mut wb = setup();
        let mut r = rule("textLength", "C1:C2");
        r.operator = "lessThanOrEqual".to_string();
        r.formula1 = "5".to_string();
        wb.sheets[0].validations = vec![r];
        assert_eq!(broken_cells(&wb, 0), vec![(2, 3)]);
    }

    #[test]
    fn a_custom_formula_is_checked_relative_to_the_range() {
        let mut wb = setup();
        let mut r = rule("custom", "A1:A4");
        r.formula1 = "A1<=30".to_string();
        wb.sheets[0].validations = normalize_validations(vec![r]).expect("clean");
        assert_eq!(broken_cells(&wb, 0), vec![(4, 1)]);
    }

    #[test]
    fn blank_cells_are_never_marked() {
        let mut wb = setup();
        let mut r = rule("whole", "A1:A6");
        r.formula1 = "1".to_string();
        r.formula2 = "20".to_string();
        wb.sheets[0].validations = vec![r];
        assert!(!broken_cells(&wb, 0).contains(&(5, 1)));
        assert!(!broken_cells(&wb, 0).contains(&(6, 1)));
    }

    #[test]
    fn normalize_cleans_ranges_and_rejects_bad_rules() {
        let mut r = rule("whole", " A1 : A5 ");
        r.formula1 = "1".to_string();
        r.formula2 = "5".to_string();
        let clean = normalize_validations(vec![r]).expect("clean");
        assert_eq!(clean[0].ranges, "A1 : A5");
        let mut bad = rule("whole", "nonsense");
        bad.formula1 = "1".to_string();
        assert!(normalize_validations(vec![bad]).is_err());
        let unknown = rule("magic", "A1");
        assert!(normalize_validations(vec![unknown]).is_err());
        let mut no_list = rule("list", "A1");
        no_list.formula1 = "".to_string();
        assert!(normalize_validations(vec![no_list]).is_err());
        let mut bad_op = rule("decimal", "A1");
        bad_op.formula1 = "1".to_string();
        bad_op.operator = "around".to_string();
        assert!(normalize_validations(vec![bad_op]).is_err());
    }

    #[test]
    fn insert_rows_moves_ranges_and_formulas() {
        let mut wb = setup();
        let mut r = rule("list", "A2:A4");
        r.formula1 = "C1:C3".to_string();
        let mut custom = rule("custom", "A1:A4");
        custom.formula1 = "A2<=30".to_string();
        wb.sheets[0].validations = vec![r, custom];
        wb.sheets[0].insert_rows(2, 1);
        let rules = &wb.sheets[0].validations;
        assert_eq!(rules[0].ranges, "A3:A5");
        assert_eq!(rules[0].formula1, "C1:C4", "the list source grows with the insert");
        assert_eq!(rules[1].formula1, "A3<=30", "a relative ref below the insert moves");
    }

    #[test]
    fn info_at_names_the_prompt_and_the_error() {
        let mut wb = setup();
        let mut r = rule("list", "B1:B4");
        r.formula1 = "\"Yes,No\"".to_string();
        r.show_input = true;
        r.prompt_title = "Pick one".to_string();
        r.prompt = "Choose Yes or No".to_string();
        r.show_error = true;
        r.error_title = "Not in the list".to_string();
        r.error = "Pick Yes or No.".to_string();
        wb.sheets[0].validations = vec![r];
        let good = info_at(&wb, 0, 1, 2);
        assert!(good.has_list);
        assert_eq!(good.prompt_title, "Pick one");
        assert!(!good.broken);
        let bad = info_at(&wb, 0, 2, 2);
        assert!(bad.broken);
        assert!(bad.show_error);
        assert_eq!(bad.error, "Pick Yes or No.");
        assert_eq!(bad.error_style, "stop");
    }
}
