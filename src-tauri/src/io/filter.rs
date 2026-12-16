//! The sheet filter (`<autoFilter>`) in the `.xlsx` file.
//!
//! Excel keeps the filter range and its rules in the sheet XML:
//! `<autoFilter ref="A1:C10">` with one `<filterColumn>` per filtered column
//! (`<filters>` value ticks, `<customFilters>` compare rules, `<top10>`).
//! We read them from the opened bytes, run them in the model, and write them
//! back into a fresh save. A rule we do not run (a colour filter, an icon
//! filter) is kept as raw XML and written back unchanged.

use super::color_rules::{escape_xml, start_tag, tags_named, unescape_xml};
use super::keep_blocks;
use crate::model::filter::FilterColumn;
use crate::model::sheet::SheetData;

fn named_block(block: &str, name: &str) -> Option<String> {
    keep_blocks::top_level(block)
        .into_iter()
        .find(|element| element.name == name)
        .map(|element| block[element.start..element.end].to_string())
}

/// `*text*` around escaped wildcards -> `text`. None for any other wildcard
/// pattern (those stay raw).
fn wildcard_inner(val: &str) -> Option<String> {
    if val.len() < 3 || !val.starts_with('*') || !val.ends_with('*') {
        return None;
    }
    let mut out = String::new();
    let mut chars = val[1..val.len() - 1].chars();
    while let Some(c) = chars.next() {
        match c {
            '~' => match chars.next() {
                Some(next) => out.push(next),
                None => out.push('~'),
            },
            '*' | '?' => return None,
            other => out.push(other),
        }
    }
    Some(out)
}

fn parse_column(col_block: &str, col: u32) -> FilterColumn {
    let mut rule = FilterColumn {
        col,
        ..FilterColumn::default()
    };
    let as_other = |rule: &mut FilterColumn| {
        rule.kind = "other".to_string();
        rule.raw = col_block.to_string();
    };

    if let Some(top) = named_block(col_block, "top10") {
        let tag = start_tag(&top);
        let top_flag = super::keep_parts::attr(tag, "top").map(|v| v != "0").unwrap_or(true);
        let percent = super::keep_parts::attr(tag, "percent") == Some("1");
        if top_flag && !percent {
            rule.kind = "top10".to_string();
            rule.rank = super::keep_parts::attr(tag, "val")
                .and_then(|v| v.parse::<u32>().ok())
                .unwrap_or(10)
                .max(1);
        } else {
            as_other(&mut rule);
        }
        return rule;
    }

    if let Some(filters) = named_block(col_block, "filters") {
        let tag = start_tag(&filters);
        let mut values: Vec<String> = Vec::new();
        if super::keep_parts::attr(tag, "blank") == Some("1") {
            values.push(String::new());
        }
        for found in tags_named(&filters, "filter") {
            if let Some(val) = super::keep_parts::attr(found, "val") {
                let text = unescape_xml(val);
                if !values.iter().any(|v| v == &text) {
                    values.push(text);
                }
            }
        }
        rule.kind = "values".to_string();
        rule.values = values;
        return rule;
    }

    if let Some(custom) = named_block(col_block, "customFilters") {
        let found = tags_named(&custom, "customFilter");
        if found.len() == 1 {
            let operator = super::keep_parts::attr(found[0], "operator").unwrap_or("");
            let val = unescape_xml(super::keep_parts::attr(found[0], "val").unwrap_or(""));
            match operator {
                "greaterThan" => {
                    rule.kind = "greater".to_string();
                    rule.value = val;
                    return rule;
                }
                "lessThan" => {
                    rule.kind = "less".to_string();
                    rule.value = val;
                    return rule;
                }
                "equal" => {
                    if let Some(text) = wildcard_inner(&val) {
                        rule.kind = "contains".to_string();
                        rule.value = text;
                        return rule;
                    }
                    if !val.contains('*') && !val.contains('?') && !val.contains('~') {
                        rule.kind = "values".to_string();
                        rule.values = vec![val];
                        return rule;
                    }
                }
                _ => {}
            }
        }
        as_other(&mut rule);
        return rule;
    }

    as_other(&mut rule);
    rule
}

/// Read the filter range and filter rules from one sheet XML.
pub fn parse_auto_filter(xml: &str) -> (String, Vec<FilterColumn>) {
    let mut range = String::new();
    let mut columns: Vec<FilterColumn> = Vec::new();
    for element in keep_blocks::top_level(xml) {
        if element.name != "autoFilter" {
            continue;
        }
        let block = &xml[element.start..element.end];
        let tag = start_tag(block);
        range = unescape_xml(super::keep_parts::attr(tag, "ref").unwrap_or(""))
            .trim()
            .to_string();
        for child in keep_blocks::top_level(block) {
            if child.name != "filterColumn" {
                continue;
            }
            let col_block = &block[child.start..child.end];
            let Some(col) = super::keep_parts::attr(start_tag(col_block), "colId")
                .and_then(|v| v.parse::<u32>().ok())
            else {
                continue;
            };
            columns.push(parse_column(col_block, col));
        }
        break;
    }
    columns.sort_by_key(|rule| rule.col);
    (range, columns)
}

/// Read the filter of every sheet from the opened workbook bytes.
pub fn read_filter(bytes: &[u8], sheets: &mut [SheetData]) {
    let Ok(map) = super::keep_parts::read_zip(bytes) else {
        return;
    };
    let parts = super::keep_parts::sheet_parts(&map);
    for sheet in sheets.iter_mut() {
        let Some((_, path)) = parts.iter().find(|(name, _)| name == &sheet.name) else {
            continue;
        };
        let xml = super::keep_parts::text_of(&map, path);
        let (range, columns) = parse_auto_filter(&xml);
        sheet.filter_range = range;
        sheet.filter_columns = columns;
        sheet.filter_changed = false;
    }
}

fn column_xml(rule: &FilterColumn) -> String {
    if !rule.raw.trim().is_empty() {
        return rule.raw.clone();
    }
    let body = match rule.kind.as_str() {
        "values" => {
            let blank = rule.values.iter().any(|v| v.is_empty());
            let mut inner = String::new();
            for value in &rule.values {
                if value.is_empty() {
                    continue;
                }
                inner.push_str(&format!("<filter val=\"{}\"/>", escape_xml(value)));
            }
            if inner.is_empty() && !blank {
                return String::new();
            }
            format!(
                "<filters blank=\"{}\">{}</filters>",
                if blank { 1 } else { 0 },
                inner
            )
        }
        "contains" => {
            let text = rule.value.trim();
            let escaped = text
                .replace('~', "~~")
                .replace('*', "~*")
                .replace('?', "~?");
            format!(
                "<customFilters><customFilter operator=\"equal\" val=\"*{}*\"/></customFilters>",
                escape_xml(&escaped)
            )
        }
        "greater" => format!(
            "<customFilters><customFilter operator=\"greaterThan\" val=\"{}\"/></customFilters>",
            escape_xml(rule.value.trim())
        ),
        "less" => format!(
            "<customFilters><customFilter operator=\"lessThan\" val=\"{}\"/></customFilters>",
            escape_xml(rule.value.trim())
        ),
        "top10" => format!("<top10 val=\"{}\" top=\"1\"/>", rule.rank.max(1)),
        _ => return String::new(),
    };
    format!("<filterColumn colId=\"{}\">{}</filterColumn>", rule.col, body)
}

/// The `<autoFilter>` block for a sheet, or None when it has no filter.
pub fn auto_filter_xml(sheet: &SheetData) -> Option<String> {
    let range = sheet.filter_range.trim();
    if range.is_empty() {
        return None;
    }
    let mut inner = String::new();
    for rule in &sheet.filter_columns {
        inner.push_str(&column_xml(rule));
    }
    if inner.is_empty() {
        Some(format!("<autoFilter ref=\"{}\"/>", escape_xml(range)))
    } else {
        Some(format!(
            "<autoFilter ref=\"{}\">{}</autoFilter>",
            escape_xml(range),
            inner
        ))
    }
}

/// Write the model's filter into a freshly saved `.xlsx` for every sheet whose
/// filter changed.
pub fn write_filter(plain: Vec<u8>, sheets: &[SheetData]) -> Result<Vec<u8>, String> {
    if !sheets.iter().any(|sheet| sheet.filter_changed) {
        return Ok(plain);
    }
    let mut map = super::keep_parts::read_zip(&plain)?;
    let parts = super::keep_parts::sheet_parts(&map);
    for sheet in sheets {
        if !sheet.filter_changed {
            continue;
        }
        let Some((_, path)) = parts.iter().find(|(name, _)| name == &sheet.name) else {
            continue;
        };
        let xml = super::keep_parts::text_of(&map, path);
        let next = match auto_filter_xml(sheet) {
            Some(block) => keep_blocks::put_named_blocks(&xml, "autoFilter", &[block]),
            None => xml,
        };
        map.insert(path.clone(), next.into_bytes());
    }
    super::keep_parts::write_zip(&map)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formula::eval::FormulaEngine;
    use crate::io::{xlsx_reader, xlsx_writer};
    use crate::model::workbook::Workbook;

    #[test]
    fn a_saved_filter_comes_back_with_its_rules() {
        let mut wb = Workbook::blank();
        let rows = [
            ("Fruit", "Qty"),
            ("apple", "10"),
            ("pear", "20"),
            ("plum", "30"),
            ("apple", "40"),
        ];
        for (r, (name, qty)) in rows.iter().enumerate() {
            wb.sheets[0].set_cell_value((r + 1) as u32, 1, name.to_string());
            wb.sheets[0].set_cell_value((r + 1) as u32, 2, qty.to_string());
        }
        FormulaEngine::new().evaluate_workbook(&mut wb);
        wb.sheets[0].filter_range = "A1:B5".to_string();
        wb.sheets[0].filter_columns = vec![
            FilterColumn {
                col: 0,
                kind: "values".to_string(),
                values: vec!["apple".to_string(), "plum".to_string()],
                ..FilterColumn::default()
            },
            FilterColumn {
                col: 1,
                kind: "greater".to_string(),
                value: "15".to_string(),
                ..FilterColumn::default()
            },
        ];
        wb.sheets[0].filter_changed = true;
        assert_eq!(crate::model::filter::hidden_rows(&wb.sheets[0]), vec![2, 3], "10 is too small, pear is not ticked");

        let bytes = xlsx_writer::save_workbook_to_bytes(&wb).expect("save");
        let map = crate::io::keep_parts::read_zip(&bytes).expect("zip");
        let sheet_xml = crate::io::keep_parts::text_of(&map, "xl/worksheets/sheet1.xml");
        assert!(sheet_xml.contains("<autoFilter ref=\"A1:B5\">"), "written: {}", sheet_xml);
        assert!(sheet_xml.contains("<filterColumn colId=\"0\"><filters blank=\"0\"><filter val=\"apple\"/><filter val=\"plum\"/></filters></filterColumn>"));
        assert!(sheet_xml.contains("<filterColumn colId=\"1\"><customFilters><customFilter operator=\"greaterThan\" val=\"15\"/></customFilters></filterColumn>"));
        let filter_at = sheet_xml.find("<autoFilter").unwrap();
        let data_at = sheet_xml.find("</sheetData>").unwrap();
        assert!(filter_at > data_at, "schema order: after sheetData");

        let loaded = xlsx_reader::load_workbook_from_bytes(&bytes, "test.xlsx").expect("open");
        assert_eq!(loaded.sheets[0].filter_range, "A1:B5");
        assert_eq!(loaded.sheets[0].filter_columns, wb.sheets[0].filter_columns);
        let mut loaded = loaded;
        FormulaEngine::new().evaluate_workbook(&mut loaded);
        assert_eq!(crate::model::filter::hidden_rows(&loaded.sheets[0]), vec![2, 3], "only apple 40 passes now");
    }

    #[test]
    fn contains_top_n_and_blank_rules_round_trip() {
        let mut wb = Workbook::blank();
        wb.sheets[0].set_cell_value(1, 1, "Name".to_string());
        wb.sheets[0].set_cell_value(2, 1, "Alpha".to_string());
        wb.sheets[0].filter_range = "A1:A2".to_string();
        wb.sheets[0].filter_columns = vec![
            FilterColumn {
                col: 0,
                kind: "contains".to_string(),
                value: "a*b?c".to_string(),
                ..FilterColumn::default()
            },
        ];
        wb.sheets[0].filter_changed = true;
        let bytes = xlsx_writer::save_workbook_to_bytes(&wb).expect("save");
        let map = crate::io::keep_parts::read_zip(&bytes).expect("zip");
        let sheet_xml = crate::io::keep_parts::text_of(&map, "xl/worksheets/sheet1.xml");
        assert!(sheet_xml.contains("val=\"*a~*b~?c*\""), "wildcards escaped: {}", sheet_xml);
        let loaded = xlsx_reader::load_workbook_from_bytes(&bytes, "t.xlsx").expect("open");
        assert_eq!(loaded.sheets[0].filter_columns[0].kind, "contains");
        assert_eq!(loaded.sheets[0].filter_columns[0].value, "a*b?c");

        wb.sheets[0].filter_columns = vec![FilterColumn {
            col: 0,
            kind: "top10".to_string(),
            rank: 3,
            ..FilterColumn::default()
        }];
        let bytes = xlsx_writer::save_workbook_to_bytes(&wb).expect("save");
        let loaded = xlsx_reader::load_workbook_from_bytes(&bytes, "t.xlsx").expect("open");
        assert_eq!(loaded.sheets[0].filter_columns[0].kind, "top10");
        assert_eq!(loaded.sheets[0].filter_columns[0].rank, 3);

        wb.sheets[0].filter_columns = vec![FilterColumn {
            col: 0,
            kind: "values".to_string(),
            values: vec![String::new(), "Alpha".to_string()],
            ..FilterColumn::default()
        }];
        let bytes = xlsx_writer::save_workbook_to_bytes(&wb).expect("save");
        let loaded = xlsx_reader::load_workbook_from_bytes(&bytes, "t.xlsx").expect("open");
        assert_eq!(loaded.sheets[0].filter_columns[0].values, vec!["".to_string(), "Alpha".to_string()]);
    }

    #[test]
    fn a_cleared_filter_keeps_the_range_but_not_the_rules() {
        let mut wb = Workbook::blank();
        wb.sheets[0].set_cell_value(1, 1, "A".to_string());
        wb.sheets[0].set_cell_value(2, 1, "1".to_string());
        wb.sheets[0].filter_range = "A1:A2".to_string();
        wb.sheets[0].filter_columns = vec![FilterColumn {
            col: 0,
            kind: "contains".to_string(),
            value: "x".to_string(),
            ..FilterColumn::default()
        }];
        wb.sheets[0].filter_changed = true;
        wb.sheets[0].filter_columns.clear();
        let bytes = xlsx_writer::save_workbook_to_bytes(&wb).expect("save");
        let map = crate::io::keep_parts::read_zip(&bytes).expect("zip");
        let sheet_xml = crate::io::keep_parts::text_of(&map, "xl/worksheets/sheet1.xml");
        assert!(sheet_xml.contains("<autoFilter ref=\"A1:A2\"/>"), "empty filter: {}", sheet_xml);
        assert!(!sheet_xml.contains("<filterColumn"));
    }

    #[test]
    fn unknown_filter_rules_from_excel_are_kept_raw() {
        let xml = "<worksheet xmlns=\"x\"><sheetData/><autoFilter ref=\"A1:C4\"><filterColumn colId=\"0\"><filters blank=\"1\"><filter val=\"apple\"/><filter val=\"\"/></filters></filterColumn><filterColumn colId=\"1\"><customFilters><customFilter operator=\"lessThan\" val=\"5\"/></customFilters></filterColumn><filterColumn colId=\"2\"><colorFilter dxfId=\"2\" cellColor=\"1\"/></filterColumn></autoFilter></worksheet>";
        let (range, columns) = parse_auto_filter(xml);
        assert_eq!(range, "A1:C4");
        assert_eq!(columns.len(), 3);
        assert_eq!(columns[0].kind, "values");
        assert_eq!(columns[0].values, vec!["".to_string(), "apple".to_string()]);
        assert_eq!(columns[1].kind, "less");
        assert_eq!(columns[1].value, "5");
        assert_eq!(columns[2].kind, "other");
        assert!(columns[2].raw.contains("<colorFilter"));
    }

    #[test]
    fn a_wildcard_equal_rule_reads_as_contains_and_a_plain_one_as_a_value() {
        let xml = "<worksheet xmlns=\"x\"><autoFilter ref=\"A1:B4\"><filterColumn colId=\"0\"><customFilters><customFilter operator=\"equal\" val=\"*pear*\"/></customFilters></filterColumn><filterColumn colId=\"1\"><customFilters><customFilter operator=\"equal\" val=\"7\"/></customFilters></filterColumn></autoFilter></worksheet>";
        let (_, columns) = parse_auto_filter(xml);
        assert_eq!(columns[0].kind, "contains");
        assert_eq!(columns[0].value, "pear");
        assert_eq!(columns[1].kind, "values");
        assert_eq!(columns[1].values, vec!["7".to_string()]);
    }
}
