// Colour rules (conditional formatting): the data in the model, matching a
// cell against a rule, and the order of rules (smaller priority wins).

use serde::{Deserialize, Serialize};
use super::cell::{CellData, EvaluatedValue};
use super::sheet::{shift_formula_relative, SheetData, ShiftAxis};
use super::workbook::Workbook;
use crate::formula::eval::FormulaEngine;
use crate::formula::lexer::{index_to_col, parse_cell_coord};

/// One colour rule on a sheet. `ranges` is Excel's `sqref` text: one or more
/// cell ranges separated by spaces, like `A1:A10`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct ColorRule {
    pub ranges: String,
    /// "greater", "less", "between", "equal", "contains", "blank", "formula",
    /// "top", "bottom", "color_scale", "data_bar", or "other".
    pub kind: String,
    pub value: String,
    pub value2: String,
    /// N for top/bottom.
    pub rank: u32,
    /// Fill colour "#RRGGBB" (empty when the rule sets no fill).
    pub fill: String,
    /// Text colour "#RRGGBB" (empty when the rule sets no text colour).
    pub font: String,
    /// Colours of a two-colour scale and of a data bar.
    pub min_color: String,
    pub max_color: String,
    pub bar_color: String,
    /// Smaller number wins. 0 means "after the named ones".
    pub priority: u32,
    /// The `<cfRule>` text read from a file; written back as it was.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub raw_rule: String,
    /// The `<dxf>` entry a file rule points at; written back with it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub raw_dxf: String,
}

impl ColorRule {
    /// A new cell rule with a fill colour; the ranges and kind are filled in
    /// by the caller.
    pub fn new(ranges: &str, kind: &str, value: &str, fill: &str) -> Self {
        Self {
            ranges: ranges.to_string(),
            kind: kind.to_string(),
            value: value.to_string(),
            fill: fill.to_string(),
            priority: 1,
            ..Self::default()
        }
    }
}

/// The kinds a rule made in Ledge can have.
pub fn is_known_kind(kind: &str) -> bool {
    matches!(
        kind,
        "greater"
            | "less"
            | "between"
            | "equal"
            | "contains"
            | "blank"
            | "formula"
            | "top"
            | "bottom"
            | "color_scale"
            | "data_bar"
    )
}

/// Read `A1:B4` or `A1`, and several areas separated by spaces, into 1-based
/// inclusive rectangles. Text that is not a range is skipped.
pub fn parse_ranges(sqref: &str) -> Vec<(u32, u32, u32, u32)> {
    let mut out = Vec::new();
    for part in sqref.split_whitespace() {
        let (start, end) = match part.split_once(':') {
            Some((a, b)) => (a, b),
            None => (part, part),
        };
        let (Some(a), Some(b)) = (parse_cell_coord(start), parse_cell_coord(end)) else {
            continue;
        };
        out.push((
            a.row.min(b.row),
            a.col.min(b.col),
            a.row.max(b.row),
            a.col.max(b.col),
        ));
    }
    out
}

/// Write one rectangle as `A1:B4` (a single cell as `A1`).
pub fn format_range(r1: u32, c1: u32, r2: u32, c2: u32) -> String {
    let start = format!("{}{}", index_to_col(c1.min(c2)), r1.min(r2));
    let end = format!("{}{}", index_to_col(c1.max(c2)), r1.max(r2));
    if start == end {
        start
    } else {
        format!("{}:{}", start, end)
    }
}

fn shift_span(a: u32, b: u32, at: u32, count: u32, insert: bool) -> Option<(u32, u32)> {
    if insert {
        let na = if a >= at { a + count } else { a };
        let nb = if b >= at { b + count } else { b };
        Some((na, nb))
    } else {
        let end = at + count;
        if a >= at && b < end {
            return None; // the whole range was deleted
        }
        let na = if a >= end { a - count } else { a };
        let nb = if b >= end {
            b - count
        } else if b >= at {
            at - 1
        } else {
            b
        };
        let na = na.max(1);
        let nb = nb.max(1);
        if na <= nb {
            Some((na, nb))
        } else {
            None
        }
    }
}

/// Move every range in `sqref` when rows or columns are inserted or deleted.
/// A range that is deleted whole goes away. A range cut short is trimmed.
pub fn shift_ranges(sqref: &str, axis: ShiftAxis, at: u32, count: u32, insert: bool) -> String {
    let mut parts: Vec<String> = Vec::new();
    for (r1, c1, r2, c2) in parse_ranges(sqref) {
        let shifted = match axis {
            ShiftAxis::Row => shift_span(r1, r2, at, count, insert).map(|(a, b)| (a, c1, b, c2)),
            ShiftAxis::Col => shift_span(c1, c2, at, count, insert).map(|(a, b)| (r1, a, r2, b)),
        };
        if let Some((r1, c1, r2, c2)) = shifted {
            parts.push(format_range(r1, c1, r2, c2));
        }
    }
    parts.join(" ")
}

/// What one cell shows because of the rules on its sheet.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ConditionalStyle {
    pub row: u32,
    pub col: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fill: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font: Option<String>,
    /// Data bar length, 0 to 1.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bar: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bar_color: Option<String>,
}

/// Check the rules sent by the grid and put them in order: priority 1, 2, ...
/// A bad range or a missing value comes back as a message for the user.
pub fn normalize_rules(rules: Vec<ColorRule>) -> Result<Vec<ColorRule>, String> {
    let mut out = Vec::with_capacity(rules.len());
    for (index, mut rule) in rules.into_iter().enumerate() {
        let number = index + 1;
        let ranges = rule
            .ranges
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        if parse_ranges(&ranges).is_empty() {
            return Err(format!("Rule {}: enter a cell range like A1:A10", number));
        }
        let kind = rule.kind.trim().to_string();
        if !is_known_kind(&kind) && !(kind == "other" && !rule.raw_rule.trim().is_empty()) {
            return Err(format!("Rule {}: unknown rule kind", number));
        }
        let value = rule.value.trim().to_string();
        let value2 = rule.value2.trim().to_string();
        match kind.as_str() {
            "greater" | "less" => {
                if value.parse::<f64>().is_err() {
                    return Err(format!("Rule {}: enter a number to compare with", number));
                }
            }
            "between" => {
                if value.parse::<f64>().is_err() || value2.parse::<f64>().is_err() {
                    return Err(format!("Rule {}: enter two numbers for the range", number));
                }
            }
            "equal" | "contains" | "formula" => {
                if value.is_empty() {
                    return Err(format!("Rule {}: enter a value", number));
                }
            }
            "top" | "bottom" => {
                rule.rank = rule.rank.clamp(1, 10_000);
            }
            _ => {}
        }
        let color = |c: &str| -> String {
            let text = c.trim();
            if text.is_empty() {
                String::new()
            } else if text.starts_with('#') {
                text.to_uppercase()
            } else {
                format!("#{}", text.to_uppercase())
            }
        };
        rule.ranges = ranges;
        rule.kind = kind;
        rule.value = value;
        rule.value2 = value2;
        rule.fill = color(&rule.fill);
        rule.font = color(&rule.font);
        rule.min_color = color(&rule.min_color);
        rule.max_color = color(&rule.max_color);
        rule.bar_color = color(&rule.bar_color);
        rule.priority = number as u32;
        out.push(rule);
    }
    Ok(out)
}

fn parse_hex(color: &str) -> Option<(f64, f64, f64)> {
    let hex = color.trim().trim_start_matches('#');
    let hex = if hex.len() == 8 { &hex[2..] } else { hex };
    if hex.len() != 6 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let value = |at: usize| u8::from_str_radix(&hex[at..at + 2], 16).ok().map(|v| v as f64);
    Some((value(0)?, value(2)?, value(4)?))
}

/// The colour at `t` (0 to 1) between two colours.
pub fn mix_color(from: &str, to: &str, t: f64) -> String {
    let (r1, g1, b1) = parse_hex(from).unwrap_or((255.0, 255.0, 255.0));
    let (r2, g2, b2) = parse_hex(to).unwrap_or((255.0, 255.0, 255.0));
    let t = t.clamp(0.0, 1.0);
    let mix = |a: f64, b: f64| (a + (b - a) * t).round() as u8;
    format!("#{:02X}{:02X}{:02X}", mix(r1, r2), mix(g1, g2), mix(b1, b2))
}

fn cell_number(cell: Option<&CellData>) -> Option<f64> {
    match cell.map(|c| &c.evaluated_value) {
        Some(EvaluatedValue::Number(n)) => Some(*n),
        _ => None,
    }
}

fn cell_text(cell: Option<&CellData>) -> String {
    cell.map(|c| c.evaluated_value.to_display_string())
        .unwrap_or_default()
}

struct RuleInfo {
    rects: Vec<(u32, u32, u32, u32)>,
    min: Option<f64>,
    max: Option<f64>,
    threshold: Option<f64>,
}

impl RuleInfo {
    fn contains(&self, row: u32, col: u32) -> bool {
        self.rects
            .iter()
            .any(|&(r1, c1, r2, c2)| row >= r1 && row <= r2 && col >= c1 && col <= c2)
    }
}

/// Numbers in the cells of a rule's ranges, for top/bottom and for scales.
fn numbers_in_ranges(sheet: &SheetData, rects: &[(u32, u32, u32, u32)]) -> Vec<f64> {
    let mut numbers = Vec::new();
    for (&(row, col), cell) in &sheet.cells {
        if !rects
            .iter()
            .any(|&(r1, c1, r2, c2)| row >= r1 && row <= r2 && col >= c1 && col <= c2)
        {
            continue;
        }
        if let EvaluatedValue::Number(n) = cell.evaluated_value {
            numbers.push(n);
        }
    }
    numbers
}

fn matches_rule(
    rule: &ColorRule,
    info: &RuleInfo,
    sheet_idx: usize,
    workbook: &Workbook,
    engine: &FormulaEngine,
    cell: Option<&CellData>,
    row: u32,
    col: u32,
) -> bool {
    match rule.kind.as_str() {
        "greater" => {
            let (Some(v), Some(limit)) = (cell_number(cell), rule.value.trim().parse::<f64>().ok())
            else {
                return false;
            };
            v > limit
        }
        "less" => {
            let (Some(v), Some(limit)) = (cell_number(cell), rule.value.trim().parse::<f64>().ok())
            else {
                return false;
            };
            v < limit
        }
        "between" => {
            let (Some(v), Ok(a), Ok(b)) = (
                cell_number(cell),
                rule.value.trim().parse::<f64>(),
                rule.value2.trim().parse::<f64>(),
            ) else {
                return false;
            };
            v >= a.min(b) && v <= a.max(b)
        }
        "equal" => {
            let wanted = rule.value.trim();
            if let Ok(limit) = wanted.parse::<f64>() {
                cell_number(cell).map(|v| v == limit).unwrap_or(false)
            } else if wanted.is_empty() {
                false
            } else {
                cell_text(cell).eq_ignore_ascii_case(wanted)
            }
        }
        "contains" => {
            let wanted = rule.value.to_lowercase();
            !wanted.is_empty() && cell_text(cell).to_lowercase().contains(&wanted)
        }
        "blank" => match cell {
            None => true,
            Some(c) => {
                c.raw_value.trim().is_empty()
                    || matches!(c.evaluated_value, EvaluatedValue::Empty)
            }
        },
        "formula" => {
            let text = rule.value.trim();
            if text.is_empty() {
                return false;
            }
            let Some(&(anchor_row, anchor_col, _, _)) = info.rects.first() else {
                return false;
            };
            let mut formula = text.to_string();
            if !formula.starts_with('=') {
                formula.insert(0, '=');
            }
            let d_row = row as i64 - anchor_row as i64;
            let d_col = col as i64 - anchor_col as i64;
            let Some(shifted) = shift_formula_relative(&formula, d_row, d_col) else {
                return false;
            };
            match engine.evaluate_formula_text(workbook, sheet_idx, &shifted, row, col) {
                EvaluatedValue::Boolean(true) => true,
                EvaluatedValue::Number(n) => n != 0.0,
                _ => false,
            }
        }
        "top" | "bottom" => {
            let (Some(v), Some(limit)) = (cell_number(cell), info.threshold) else {
                return false;
            };
            if rule.kind == "top" {
                v >= limit
            } else {
                v <= limit
            }
        }
        _ => false,
    }
}

/// What the rules on one sheet show for cells in a rectangle. Only cells with
/// something to show are in the answer. Smaller priority numbers win; a data
/// bar draws over the fill of the winning colour rule.
pub fn styles_in_rect(
    workbook: &Workbook,
    sheet_idx: usize,
    first_row: u32,
    last_row: u32,
    first_col: u32,
    last_col: u32,
) -> Vec<ConditionalStyle> {
    let Some(sheet) = workbook.sheets.get(sheet_idx) else {
        return Vec::new();
    };
    if sheet.color_rules.is_empty() {
        return Vec::new();
    }

    let mut infos: Vec<RuleInfo> = Vec::with_capacity(sheet.color_rules.len());
    for rule in &sheet.color_rules {
        let rects = parse_ranges(&rule.ranges);
        let mut info = RuleInfo {
            rects,
            min: None,
            max: None,
            threshold: None,
        };
        match rule.kind.as_str() {
            "top" | "bottom" => {
                let mut numbers = numbers_in_ranges(sheet, &info.rects);
                let rank = rule.rank.max(1) as usize;
                if rule.kind == "top" {
                    numbers.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
                } else {
                    numbers.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                }
                info.threshold = numbers.get(rank - 1).copied();
            }
            "color_scale" | "data_bar" => {
                let numbers = numbers_in_ranges(sheet, &info.rects);
                if !numbers.is_empty() {
                    let min = numbers.iter().cloned().fold(f64::INFINITY, f64::min);
                    let max = numbers.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
                    info.min = Some(min);
                    info.max = Some(max);
                }
            }
            _ => {}
        }
        infos.push(info);
    }

    let mut order: Vec<usize> = (0..sheet.color_rules.len()).collect();
    order.sort_by_key(|&i| {
        let priority = sheet.color_rules[i].priority;
        (if priority == 0 { u32::MAX } else { priority }, i)
    });

    let engine = FormulaEngine::new();
    let mut out = Vec::new();
    for row in first_row..=last_row {
        for col in first_col..=last_col {
            let covered = infos.iter().any(|info| info.contains(row, col));
            if !covered {
                continue;
            }
            let cell = sheet.get_cell(row, col);
            let number = cell_number(cell);
            let mut fill: Option<String> = None;
            let mut font: Option<String> = None;
            let mut bar: Option<f32> = None;
            let mut bar_color: Option<String> = None;

            for &idx in &order {
                let rule = &sheet.color_rules[idx];
                let info = &infos[idx];
                if !info.contains(row, col) {
                    continue;
                }
                match rule.kind.as_str() {
                    "data_bar" => {
                        if bar.is_some() {
                            continue;
                        }
                        let Some(v) = number else { continue };
                        let (Some(min), Some(max)) = (info.min, info.max) else {
                            continue;
                        };
                        let fraction = if max == min {
                            1.0
                        } else {
                            ((v - min) / (max - min)).clamp(0.0, 1.0)
                        };
                        bar = Some(fraction as f32);
                        bar_color = Some(if rule.bar_color.is_empty() {
                            "#638EC6".to_string()
                        } else {
                            rule.bar_color.clone()
                        });
                    }
                    "color_scale" => {
                        if fill.is_some() {
                            continue;
                        }
                        let Some(v) = number else { continue };
                        let (Some(min), Some(max)) = (info.min, info.max) else {
                            continue;
                        };
                        let t = if max == min {
                            0.0
                        } else {
                            (v - min) / (max - min)
                        };
                        let from = if rule.min_color.is_empty() {
                            "#F8696B"
                        } else {
                            &rule.min_color
                        };
                        let to = if rule.max_color.is_empty() {
                            "#63BE7B"
                        } else {
                            &rule.max_color
                        };
                        fill = Some(mix_color(from, to, t));
                    }
                    kind if is_known_kind(kind) => {
                        if fill.is_some() && font.is_some() {
                            continue;
                        }
                        if matches_rule(rule, info, sheet_idx, workbook, &engine, cell, row, col)
                        {
                            if fill.is_none() && !rule.fill.is_empty() {
                                fill = Some(rule.fill.clone());
                            }
                            if font.is_none() && !rule.font.is_empty() {
                                font = Some(rule.font.clone());
                            }
                        }
                    }
                    _ => {}
                }
            }

            if fill.is_some() || font.is_some() || bar.is_some() {
                out.push(ConditionalStyle {
                    row,
                    col,
                    fill,
                    font,
                    bar,
                    bar_color,
                });
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formula::eval::FormulaEngine;

    fn workbook_with(rows: &[(&str, &[f64])]) -> Workbook {
        let mut wb = Workbook::blank();
        for (r, (_, values)) in rows.iter().enumerate() {
            for (c, v) in values.iter().enumerate() {
                wb.sheets[0].set_cell_value((r + 1) as u32, (c + 1) as u32, v.to_string());
            }
        }
        FormulaEngine::new().evaluate_workbook(&mut wb);
        wb
    }

    #[test]
    fn cell_rules_match_numbers_text_and_blanks() {
        let mut wb = workbook_with(&[("", &[5.0, 15.0]), ("", &[10.0, 20.0])]);
        wb.sheets[0].set_cell_value(3, 1, "apple pie".to_string());
        let rule = |kind: &str, value: &str, value2: &str| {
            let mut r = ColorRule::new("A1:B3", kind, value, "#FF0000");
            r.value2 = value2.to_string();
            r
        };
        let styles = |wb: &mut Workbook, rules: Vec<ColorRule>| {
            wb.sheets[0].color_rules = rules;
            styles_in_rect(wb, 0, 1, 3, 1, 2)
        };

        let got = styles(&mut wb, vec![rule("greater", "10", "")]);
        assert_eq!(got.iter().map(|s| (s.row, s.col)).collect::<Vec<_>>(), vec![(1, 2), (2, 2)]);
        assert_eq!(got[0].fill.as_deref(), Some("#FF0000"));

        let got = styles(&mut wb, vec![rule("less", "10", "")]);
        assert_eq!(got.iter().map(|s| (s.row, s.col)).collect::<Vec<_>>(), vec![(1, 1)]);

        let got = styles(&mut wb, vec![rule("between", "10", "15")]);
        assert_eq!(got.iter().map(|s| (s.row, s.col)).collect::<Vec<_>>(), vec![(1, 2), (2, 1)]);

        let got = styles(&mut wb, vec![rule("equal", "10", "")]);
        assert_eq!(got.len(), 1);
        assert_eq!((got[0].row, got[0].col), (2, 1));

        let got = styles(&mut wb, vec![rule("contains", "PIE", "")]);
        assert_eq!((got[0].row, got[0].col), (3, 1));

        let got = styles(&mut wb, vec![rule("blank", "", "")]);
        assert_eq!(got.iter().map(|s| (s.row, s.col)).collect::<Vec<_>>(), vec![(3, 2)]);

        // Text equality ignores case; numbers do not match text rules.
        wb.sheets[0].set_cell_value(3, 2, "Apple".to_string());
        let got = styles(&mut wb, vec![rule("equal", "apple", "")]);
        assert_eq!((got[0].row, got[0].col), (3, 2));
    }

    #[test]
    fn formula_rule_is_true_by_cell_and_moves_with_the_range() {
        let mut wb = workbook_with(&[("", &[1.0]), ("", &[3.0]), ("", &[5.0])]);
        let rule = ColorRule::new("A1:A3", "formula", "=A1>2", "#00FF00");
        wb.sheets[0].color_rules = vec![rule];
        let got = styles_in_rect(&wb, 0, 1, 3, 1, 1);
        assert_eq!(got.iter().map(|s| s.row).collect::<Vec<_>>(), vec![2, 3]);
    }

    #[test]
    fn top_and_bottom_n_take_the_n_largest_or_smallest() {
        let mut wb = workbook_with(&[("", &[10.0, 40.0, 30.0, 20.0])]);
        wb.sheets[0].color_rules = vec![{
            let mut r = ColorRule::new("A1:D1", "top", "", "#FF0000");
            r.rank = 2;
            r
        }];
        let got = styles_in_rect(&wb, 0, 1, 1, 1, 4);
        assert_eq!(got.iter().map(|s| s.col).collect::<Vec<_>>(), vec![2, 3]);

        wb.sheets[0].color_rules = vec![{
            let mut r = ColorRule::new("A1:D1", "bottom", "", "#FF0000");
            r.rank = 1;
            r
        }];
        let got = styles_in_rect(&wb, 0, 1, 1, 1, 4);
        assert_eq!(got.iter().map(|s| s.col).collect::<Vec<_>>(), vec![1]);
    }

    #[test]
    fn two_colour_scale_and_data_bar_use_the_numbers_in_the_range() {
        let mut wb = workbook_with(&[("", &[0.0, 5.0, 10.0])]);
        let mut scale = ColorRule::new("A1:C1", "color_scale", "", "");
        scale.min_color = "#000000".to_string();
        scale.max_color = "#FFFFFF".to_string();
        wb.sheets[0].color_rules = vec![scale];
        let got = styles_in_rect(&wb, 0, 1, 1, 1, 3);
        assert_eq!(got[0].fill.as_deref(), Some("#000000"));
        assert_eq!(got[1].fill.as_deref(), Some("#808080"));
        assert_eq!(got[2].fill.as_deref(), Some("#FFFFFF"));

        let mut bar = ColorRule::new("A1:C1", "data_bar", "", "");
        bar.bar_color = "#123456".to_string();
        wb.sheets[0].color_rules = vec![bar];
        let got = styles_in_rect(&wb, 0, 1, 1, 1, 3);
        assert!((got[0].bar.unwrap() - 0.0).abs() < 1e-6);
        assert!((got[1].bar.unwrap() - 0.5).abs() < 1e-6);
        assert!((got[2].bar.unwrap() - 1.0).abs() < 1e-6);
        assert_eq!(got[1].bar_color.as_deref(), Some("#123456"));
        assert!(got[1].fill.is_none(), "a data bar sets no fill");
    }

    #[test]
    fn the_smaller_priority_number_wins() {
        let mut wb = workbook_with(&[("", &[1.0, 10.0])]);
        let mut red = ColorRule::new("A1:B1", "greater", "0", "#FF0000");
        red.priority = 2;
        let mut green = ColorRule::new("A1:B1", "greater", "5", "#00FF00");
        green.priority = 1;
        wb.sheets[0].color_rules = vec![red, green];
        let got = styles_in_rect(&wb, 0, 1, 1, 1, 2);
        assert_eq!(got[0].fill.as_deref(), Some("#FF0000"), "only the red rule matches");
        assert_eq!(got[1].fill.as_deref(), Some("#00FF00"), "green has the smaller priority");
    }

    #[test]
    fn sent_rules_are_checked_and_numbered_in_order() {
        let mut formula = ColorRule::new("A1:A3", "formula", " =A1>2 ", "#00ff00");
        formula.priority = 9;
        let blank = ColorRule::new("B1:B3", "blank", "", "#ffff00");
        let clean = normalize_rules(vec![formula, blank]).expect("valid rules");
        assert_eq!(clean[0].priority, 1);
        assert_eq!(clean[0].value, "=A1>2");
        assert_eq!(clean[0].fill, "#00FF00");
        assert_eq!(clean[1].priority, 2);

        let bad = ColorRule::new("not a range", "greater", "5", "#FF0000");
        assert!(normalize_rules(vec![bad]).is_err());
        let no_number = ColorRule::new("A1", "greater", "five", "#FF0000");
        assert!(normalize_rules(vec![no_number]).is_err());
        let no_value = ColorRule::new("A1", "contains", "", "#FF0000");
        assert!(normalize_rules(vec![no_value]).is_err());
        let raw = ColorRule {
            ranges: "A1".to_string(),
            kind: "other".to_string(),
            raw_rule: "<cfRule type=\"iconSet\" priority=\"1\"/>".to_string(),
            ..ColorRule::default()
        };
        assert!(normalize_rules(vec![raw]).is_ok(), "a rule kept from a file passes");
    }

    #[test]
    fn ranges_parse_and_move_with_rows_and_columns() {
        assert_eq!(parse_ranges("A1:B4"), vec![(1, 1, 4, 2)]);
        assert_eq!(parse_ranges("A1 B2:C3"), vec![(1, 1, 1, 1), (2, 2, 3, 3)]);
        assert_eq!(format_range(2, 2, 4, 2), "B2:B4");
        assert_eq!(shift_ranges("A1:B4", ShiftAxis::Row, 2, 1, true), "A1:B5");
        assert_eq!(shift_ranges("A1:B4", ShiftAxis::Row, 3, 1, false), "A1:B3");
        assert_eq!(shift_ranges("A1:B4", ShiftAxis::Col, 2, 1, true), "A1:C4");
        assert_eq!(shift_ranges("B2:B4", ShiftAxis::Row, 1, 4, false), "", "deleted whole");
    }
}
