//! Input checks (data validation) in the `.xlsx` file.
//!
//! Rules live in the sheet XML as `<dataValidations><dataValidation ...>`.
//! A rule read from a file keeps its own XML text in `raw`, so attributes we do
//! not name survive a save; a rule made in Ledge is written from the model.
//! The block goes at its schema place: after `conditionalFormatting`, before
//! `hyperlinks` and `pageMargins`.

use super::color_rules::{escape_xml, unescape_xml};
use super::keep_blocks::{put_named_blocks, top_level};
use super::keep_parts::{attr, read_zip, sheet_parts, text_of, write_zip};
use crate::model::sheet::SheetData;
use crate::model::validation::{is_known_kind, DataValidation};

const DV_NAME: &str = "dataValidations";

fn start_tag(xml: &str) -> &str {
    match xml.find('>') {
        Some(at) => &xml[..at + 1],
        None => xml,
    }
}

fn inner_text(xml: &str) -> String {
    let start = xml.find('>').map(|at| at + 1).unwrap_or(0);
    let end = xml.rfind("</").unwrap_or(xml.len());
    if start >= end {
        return String::new();
    }
    unescape_xml(&xml[start..end])
}

fn flag(tag: &str, name: &str) -> bool {
    matches!(attr(tag, name), Some("1") | Some("true") | Some("TRUE"))
}

fn parse_rule(raw: &str) -> DataValidation {
    let tag = start_tag(raw);
    let kind = match attr(tag, "type") {
        None | Some("none") => "",
        Some("whole") => "whole",
        Some("decimal") => "decimal",
        Some("list") => "list",
        Some("date") => "date",
        Some("time") => "time",
        Some("textLength") => "textLength",
        Some("custom") => "custom",
        _ => "other",
    };
    let mut rule = DataValidation {
        kind: kind.to_string(),
        operator: unescape_xml(attr(tag, "operator").unwrap_or("between")),
        ranges: unescape_xml(attr(tag, "sqref").unwrap_or("")),
        allow_blank: flag(tag, "allowBlank"),
        hide_dropdown: flag(tag, "showDropDown"),
        show_input: flag(tag, "showInputMessage"),
        show_error: flag(tag, "showErrorMessage"),
        error_style: unescape_xml(attr(tag, "errorStyle").unwrap_or("stop")).to_lowercase(),
        prompt_title: unescape_xml(attr(tag, "promptTitle").unwrap_or("")),
        prompt: unescape_xml(attr(tag, "prompt").unwrap_or("")),
        error_title: unescape_xml(attr(tag, "errorTitle").unwrap_or("")),
        error: unescape_xml(attr(tag, "error").unwrap_or("")),
        raw: raw.to_string(),
        ..DataValidation::default()
    };
    for element in top_level(raw) {
        if element.name == "formula1" {
            rule.formula1 = inner_text(&raw[element.start..element.end]);
        } else if element.name == "formula2" {
            rule.formula2 = inner_text(&raw[element.start..element.end]);
        }
    }
    rule
}

/// Every input check of one sheet, in file order.
pub fn parse_sheet_validations(sheet_xml: &str) -> Vec<DataValidation> {
    let mut out = Vec::new();
    for block in top_level(sheet_xml) {
        if block.name != DV_NAME {
            continue;
        }
        let block_xml = &sheet_xml[block.start..block.end];
        for inner in top_level(block_xml) {
            if inner.name != "dataValidation" {
                continue;
            }
            let rule = parse_rule(&block_xml[inner.start..inner.end]);
            if !rule.ranges.is_empty() {
                out.push(rule);
            }
        }
    }
    out
}

/// Read the input checks of every sheet from the opened workbook bytes.
pub fn read_validations(bytes: &[u8], sheets: &mut [SheetData]) {
    let Ok(map) = read_zip(bytes) else {
        return;
    };
    let parts = sheet_parts(&map);
    for sheet in sheets.iter_mut() {
        let Some((_, path)) = parts.iter().find(|(name, _)| name == &sheet.name) else {
            continue;
        };
        let xml = text_of(&map, path);
        sheet.validations = parse_sheet_validations(&xml);
        sheet.validations_changed = false;
    }
}

// ---------------------------------------------------------------- writing

fn is_between(operator: &str) -> bool {
    operator == "between" || operator == "notBetween"
}

/// Put the current ranges into a raw element's `sqref` attribute.
fn with_sqref(raw: &str, ranges: &str) -> String {
    let Some(close) = raw.find('>') else {
        return raw.to_string();
    };
    let (tag, rest) = raw.split_at(close);
    let needle = "sqref=\"";
    if let Some(at) = tag.find(needle) {
        let start = at + needle.len();
        if let Some(end) = tag[start..].find('"') {
            return format!(
                "{}{}{}{}",
                &tag[..start],
                escape_xml(ranges),
                &tag[start + end..],
                rest
            );
        }
    }
    let insert_at = if tag.ends_with('/') { tag.len() - 1 } else { tag.len() };
    format!(
        "{} sqref=\"{}\"{}{}",
        &tag[..insert_at],
        escape_xml(ranges),
        &tag[insert_at..],
        rest
    )
}

fn formula_child(tag: &str, text: &str) -> String {
    let clean = text.trim().trim_start_matches('=');
    if clean.is_empty() {
        String::new()
    } else {
        format!("<{0}>{1}</{0}>", tag, escape_xml(clean))
    }
}

fn generated_rule(rule: &DataValidation) -> String {
    let kind = rule.kind.as_str();
    let mut attrs = String::new();
    if !kind.is_empty() && is_known_kind(kind) {
        attrs.push_str(&format!(" type=\"{}\"", escape_xml(kind)));
    }
    if !rule.operator.is_empty() && !kind.is_empty() && kind != "list" && kind != "custom" {
        attrs.push_str(&format!(" operator=\"{}\"", escape_xml(&rule.operator)));
    }
    if rule.allow_blank {
        attrs.push_str(" allowBlank=\"1\"");
    }
    if rule.hide_dropdown && kind == "list" {
        attrs.push_str(" showDropDown=\"1\"");
    }
    if rule.show_input {
        attrs.push_str(" showInputMessage=\"1\"");
    }
    if rule.show_error {
        attrs.push_str(" showErrorMessage=\"1\"");
    }
    if !rule.error_style.is_empty() && rule.error_style != "stop" {
        attrs.push_str(&format!(" errorStyle=\"{}\"", escape_xml(&rule.error_style)));
    }
    for (name, text) in [
        ("promptTitle", &rule.prompt_title),
        ("prompt", &rule.prompt),
        ("errorTitle", &rule.error_title),
        ("error", &rule.error),
    ] {
        if !text.trim().is_empty() {
            attrs.push_str(&format!(" {}=\"{}\"", name, escape_xml(text.trim())));
        }
    }
    attrs.push_str(&format!(" sqref=\"{}\"", escape_xml(rule.ranges.trim())));

    let mut children = String::new();
    match kind {
        "list" | "custom" => children.push_str(&formula_child("formula1", &rule.formula1)),
        "whole" | "decimal" | "date" | "time" | "textLength" => {
            children.push_str(&formula_child("formula1", &rule.formula1));
            if is_between(&rule.operator) {
                children.push_str(&formula_child("formula2", &rule.formula2));
            }
        }
        _ => {}
    }
    if children.is_empty() {
        format!("<dataValidation{}/>", attrs)
    } else {
        format!("<dataValidation{}>{}</dataValidation>", attrs, children)
    }
}

fn rule_xml(rule: &DataValidation) -> Option<String> {
    if rule.ranges.trim().is_empty() {
        return None;
    }
    if !rule.raw.trim().is_empty() && rule.kind == "other" {
        return Some(with_sqref(rule.raw.trim(), rule.ranges.trim()));
    }
    if !rule.raw.trim().is_empty() {
        return Some(with_sqref(rule.raw.trim(), rule.ranges.trim()));
    }
    if rule.kind == "none" {
        return Some(generated_rule(rule));
    }
    Some(generated_rule(rule))
}

fn remove_block(xml: &str, name: &str) -> String {
    let elements = top_level(xml);
    let mut out = String::with_capacity(xml.len());
    let mut cursor = 0usize;
    for element in &elements {
        if element.name == name {
            out.push_str(&xml[cursor..element.start]);
            cursor = element.end;
        }
    }
    out.push_str(&xml[cursor..]);
    out
}

/// Write the model's input checks into a freshly saved `.xlsx`.
pub fn write_validations(plain: Vec<u8>, sheets: &[SheetData]) -> Result<Vec<u8>, String> {
    if sheets.iter().all(|sheet| sheet.validations.is_empty() && !sheet.validations_changed) {
        return Ok(plain);
    }
    let mut map = read_zip(&plain)?;
    let parts = sheet_parts(&map);
    let mut changed = false;
    for sheet in sheets {
        if sheet.validations.is_empty() && !sheet.validations_changed {
            continue;
        }
        let Some((_, path)) = parts.iter().find(|(name, _)| name == &sheet.name) else {
            continue;
        };
        let xml = text_of(&map, path);
        let next = if sheet.validations.is_empty() {
            remove_block(&xml, DV_NAME)
        } else {
            let rules: Vec<String> = sheet.validations.iter().filter_map(rule_xml).collect();
            if rules.is_empty() {
                remove_block(&xml, DV_NAME)
            } else {
                let block = format!(
                    "<{} count=\"{}\">{}</{}>",
                    DV_NAME,
                    rules.len(),
                    rules.concat(),
                    DV_NAME
                );
                put_named_blocks(&xml, DV_NAME, &[block])
            }
        };
        if next != xml {
            map.insert(path.clone(), next.into_bytes());
            changed = true;
        }
    }
    if !changed {
        return Ok(plain);
    }
    write_zip(&map)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::io::{xlsx_reader, xlsx_writer};
    use crate::model::validation::{broken_cells, normalize_validations};
    use crate::model::workbook::Workbook;

    fn list_rule(ranges: &str, source: &str) -> DataValidation {
        DataValidation {
            ranges: ranges.to_string(),
            kind: "list".to_string(),
            formula1: source.to_string(),
            show_input: true,
            show_error: true,
            prompt_title: "Pick one".to_string(),
            prompt: "Choose a value".to_string(),
            error_title: "Not allowed".to_string(),
            error: "Pick one from the list.".to_string(),
            error_style: "warning".to_string(),
            ..DataValidation::default()
        }
    }

    #[test]
    fn every_kind_survives_a_save_and_open() {
        let mut wb = Workbook::blank();
        wb.sheets[0].set_cell_value(1, 1, "5".to_string());
        wb.sheets[0].set_cell_value(1, 2, "Yes".to_string());
        let mut whole = DataValidation {
            ranges: "A1:A5".to_string(),
            kind: "whole".to_string(),
            operator: "between".to_string(),
            formula1: "1".to_string(),
            formula2: "10".to_string(),
            allow_blank: true,
            ..DataValidation::default()
        };
        let mut decimal = DataValidation {
            ranges: "C1:C5".to_string(),
            kind: "decimal".to_string(),
            operator: "greaterThan".to_string(),
            formula1: "0.5".to_string(),
            ..DataValidation::default()
        };
        let mut date = DataValidation {
            ranges: "D1:D5".to_string(),
            kind: "date".to_string(),
            operator: "between".to_string(),
            formula1: "2026-01-01".to_string(),
            formula2: "2026-12-31".to_string(),
            ..DataValidation::default()
        };
        let mut time = DataValidation {
            ranges: "E1:E5".to_string(),
            kind: "time".to_string(),
            operator: "lessThanOrEqual".to_string(),
            formula1: "17:00".to_string(),
            ..DataValidation::default()
        };
        let mut length = DataValidation {
            ranges: "F1:F5".to_string(),
            kind: "textLength".to_string(),
            operator: "lessThan".to_string(),
            formula1: "20".to_string(),
            ..DataValidation::default()
        };
        let mut custom = DataValidation {
            ranges: "G1:G5".to_string(),
            kind: "custom".to_string(),
            formula1: "G1>0".to_string(),
            ..DataValidation::default()
        };
        let mut any = DataValidation {
            ranges: "H1:H5".to_string(),
            kind: "".to_string(),
            ..DataValidation::default()
        };
        whole.show_error = true;
        decimal.show_error = true;
        date.show_error = true;
        time.show_error = true;
        length.show_error = true;
        custom.show_error = true;
        any.show_error = true;
        wb.sheets[0].validations = normalize_validations(vec![
            whole,
            decimal,
            list_rule("B1:B5", "\"Yes,No\""),
            date,
            time,
            length,
            custom,
            any,
        ])
        .expect("clean");
        let bytes = xlsx_writer::save_workbook_to_bytes(&wb).expect("save");
        let map = read_zip(&bytes).expect("zip");
        let sheet = text_of(&map, "xl/worksheets/sheet1.xml");
        assert!(sheet.contains("<dataValidations count=\"8\">"), "block: {}", sheet);
        assert!(sheet.find("<dataValidations").unwrap() > sheet.find("</sheetData>").unwrap());
        assert!(sheet.contains("showDropDown=") == false, "arrow stays for lists");
        assert!(sheet.contains("errorStyle=\"warning\""));

        let mut loaded = xlsx_reader::load_workbook_from_bytes(&bytes, "test.xlsx").expect("open");
        let rules = &loaded.sheets[0].validations;
        assert_eq!(rules.len(), 8, "all rules came back");
        assert_eq!(rules[0].kind, "whole");
        assert_eq!(rules[0].operator, "between");
        assert_eq!(rules[0].formula2, "10");
        assert!(rules[0].allow_blank);
        assert_eq!(rules[1].kind, "decimal");
        assert_eq!(rules[1].operator, "greaterThan");
        assert_eq!(rules[1].formula1, "0.5");
        assert_eq!(rules[2].kind, "list");
        assert_eq!(rules[2].formula1, "\"Yes,No\"");
        assert_eq!(rules[2].prompt_title, "Pick one");
        assert_eq!(rules[2].error, "Pick one from the list.");
        assert_eq!(rules[2].error_style, "warning");
        assert!(!rules[2].hide_dropdown);
        assert_eq!(rules[3].kind, "date");
        assert_eq!(rules[3].formula1, "46023");
        assert_eq!(rules[4].kind, "time");
        assert_eq!(rules[5].kind, "textLength");
        assert_eq!(rules[6].kind, "custom");
        assert_eq!(rules[6].formula1, "G1>0");
        assert_eq!(rules[7].kind, "");
        // The loaded rule still marks the same value.
        loaded.sheets[0].set_cell_value(2, 2, "Maybe".to_string());
        assert!(broken_cells(&loaded, 0).contains(&(2, 2)));
    }

    #[test]
    fn an_unknown_rule_keeps_its_own_xml() {
        let mut wb = Workbook::blank();
        wb.sheets[0].set_cell_value(1, 1, "x".to_string());
        wb.sheets[0].validations = vec![
            DataValidation {
                ranges: "A1:A5".to_string(),
                kind: "list".to_string(),
                formula1: "\"a,b\"".to_string(),
                raw: "<dataValidation type=\"list\" imeMode=\"fullAlpha\" allowBlank=\"1\" sqref=\"A1:A5\"><formula1>\"a,b\"</formula1></dataValidation>".to_string(),
                ..DataValidation::default()
            },
            DataValidation {
                ranges: "B1:B5".to_string(),
                kind: "other".to_string(),
                raw: "<dataValidation type=\"futureKind\" sqref=\"B1:B5\"><formula1>1</formula1></dataValidation>".to_string(),
                ..DataValidation::default()
            },
        ];
        let bytes = xlsx_writer::save_workbook_to_bytes(&wb).expect("save");
        let map = read_zip(&bytes).expect("zip");
        let sheet = text_of(&map, "xl/worksheets/sheet1.xml");
        assert!(sheet.contains("imeMode=\"fullAlpha\""), "unknown attr kept: {}", sheet);
        assert!(sheet.contains("type=\"futureKind\""));
        let loaded = xlsx_reader::load_workbook_from_bytes(&bytes, "test.xlsx").expect("open");
        assert_eq!(loaded.sheets[0].validations.len(), 2);
        assert_eq!(loaded.sheets[0].validations[1].kind, "other");
        assert!(loaded.sheets[0].validations[1].raw.contains("futureKind"));
    }

    #[test]
    fn removing_every_check_removes_the_block_from_the_saved_file() {
        let mut wb = Workbook::blank();
        wb.sheets[0].set_cell_value(1, 2, "Yes".to_string());
        wb.sheets[0].validations = vec![list_rule("B1:B5", "\"Yes,No\"")];
        let first = xlsx_writer::save_workbook_to_bytes(&wb).expect("save");
        let mut loaded = xlsx_reader::load_workbook_from_bytes(&first, "test.xlsx").expect("open");
        assert_eq!(loaded.sheets[0].validations.len(), 1);
        // Clear the rules in Ledge and save over the same file.
        loaded.sheets[0].validations.clear();
        loaded.sheets[0].validations_changed = true;
        let plain = xlsx_writer::save_workbook_to_bytes(&loaded).expect("save");
        let (merged, _) = super::super::keep_parts::merge_with_sheets(
            &plain,
            &first,
            false,
            &[],
            &loaded.sheets,
        )
        .expect("merge");
        let map = read_zip(&merged).expect("zip");
        let sheet = text_of(&map, "xl/worksheets/sheet1.xml");
        assert!(!sheet.contains("dataValidation"), "no old check came back: {}", sheet);
    }

    #[test]
    fn a_raw_sqref_follows_its_ranges() {
        let raw = "<dataValidation type=\"list\" sqref=\"A1:A5\" showInputMessage=\"1\"><formula1>\"a,b\"</formula1></dataValidation>";
        let out = with_sqref(raw, "B2:B9");
        assert!(out.contains("sqref=\"B2:B9\""), "{}", out);
        assert!(out.contains("showInputMessage=\"1\""));
        assert!(out.contains("<formula1>\"a,b\"</formula1>"));
        let added = with_sqref("<dataValidation type=\"whole\"/>", "C1");
        assert!(added.contains("sqref=\"C1\""), "{}", added);
    }
}
