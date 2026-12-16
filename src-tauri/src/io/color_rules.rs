//! Colour rules (conditional formatting) in the `.xlsx` file.
//!
//! Rules live in the sheet XML as `<conditionalFormatting sqref="...">` with
//! `<cfRule>` children. A cell rule points at a `<dxf>` entry in `styles.xml`
//! for its colours. We read both from the opened bytes, keep the raw text of
//! every rule that came from a file, and write the rules back into the sheet
//! XML and `styles.xml` of a fresh save.

use super::keep_blocks;
use crate::model::color_rule::{parse_ranges, ColorRule};
use crate::model::sheet::SheetData;

const CF_NAME: &str = "conditionalFormatting";

// ---------------------------------------------------------------- text helpers

pub(crate) fn escape_xml(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub(crate) fn unescape_xml(text: &str) -> String {
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

/// `FFRRGGBB` or `RRGGBB` -> `#RRGGBB`. Empty for theme or auto colours.
fn rgb_to_hex(rgb: &str) -> String {
    let text = rgb.trim().trim_start_matches('#');
    let hex = if text.len() == 8 { &text[2..] } else { text };
    if hex.len() == 6 && hex.chars().all(|c| c.is_ascii_hexdigit()) {
        format!("#{}", hex.to_uppercase())
    } else {
        String::new()
    }
}

/// `#RRGGBB` -> `FFRRGGBB` for the xlsx palette.
fn to_argb(color: &str) -> String {
    let hex = color.trim().trim_start_matches('#').to_uppercase();
    match hex.len() {
        8 => hex,
        6 => format!("FF{}", hex),
        _ => "FF000000".to_string(),
    }
}

/// The start tag (`<cfRule ...>`) of a block of XML.
pub(crate) fn start_tag(xml: &str) -> &str {
    match xml.find('>') {
        Some(at) => &xml[..at + 1],
        None => xml,
    }
}

/// The text between the first `>` and the last `</`.
fn inner_text(xml: &str) -> String {
    let start = xml.find('>').map(|at| at + 1).unwrap_or(0);
    let end = xml.rfind("</").unwrap_or(xml.len());
    if start >= end {
        return String::new();
    }
    unescape_xml(&xml[start..end])
}

/// Every `<name ...>` or `<name .../>` tag in the text.
pub(crate) fn tags_named<'a>(xml: &'a str, name: &str) -> Vec<&'a str> {
    let mut out = Vec::new();
    let needle = format!("<{}", name);
    let mut from = 0usize;
    while let Some(found) = xml[from..].find(&needle) {
        let start = from + found;
        let after = start + needle.len();
        let boundary = xml[after..]
            .chars()
            .next()
            .map(|c| c == ' ' || c == '/' || c == '>' || c == '\t' || c == '\n')
            .unwrap_or(false);
        if boundary {
            if let Some((_, end, _)) = keep_blocks::read_tag(xml, start) {
                out.push(&xml[start..end]);
                from = end;
                continue;
            }
        }
        from = start + 1;
    }
    out
}

// ---------------------------------------------------------------- reading

/// The `<dxf>` entries of `styles.xml`, each as its own XML text.
fn read_dxfs(styles_xml: &str) -> Vec<String> {
    let mut out = Vec::new();
    for element in keep_blocks::top_level(styles_xml) {
        if element.name != "dxfs" {
            continue;
        }
        let block = &styles_xml[element.start..element.end];
        for inner in keep_blocks::top_level(block) {
            if inner.name == "dxf" {
                out.push(block[inner.start..inner.end].to_string());
            }
        }
    }
    out
}

fn first_rgb(xml: &str, tag: &str) -> String {
    for found in tags_named(xml, tag) {
        if let Some(rgb) = super::keep_parts::attr(found, "rgb") {
            let hex = rgb_to_hex(rgb);
            if !hex.is_empty() {
                return hex;
            }
        }
    }
    String::new()
}

/// Fill and text colours inside one `<dxf>` entry.
fn dxf_colors(dxf: &str) -> (String, String) {
    let mut fill = first_rgb(dxf, "bgColor");
    if fill.is_empty() {
        fill = first_rgb(dxf, "fgColor");
    }
    let font = first_rgb(dxf, "color");
    (fill, font)
}

fn parse_rule(raw_rule: &str, sqref: &str, dxfs: &[String]) -> ColorRule {
    let tag = start_tag(raw_rule);
    let rtype = super::keep_parts::attr(tag, "type").unwrap_or("").to_string();
    let operator = super::keep_parts::attr(tag, "operator").unwrap_or("").to_string();
    let priority = super::keep_parts::attr(tag, "priority")
        .and_then(|v| v.parse::<u32>().ok())
        .unwrap_or(0);
    let dxf_id = super::keep_parts::attr(tag, "dxfId").and_then(|v| v.parse::<usize>().ok());

    let mut rule = ColorRule {
        ranges: sqref.to_string(),
        priority,
        raw_rule: raw_rule.to_string(),
        ..ColorRule::default()
    };
    if let Some(id) = dxf_id {
        if let Some(dxf) = dxfs.get(id) {
            rule.raw_dxf = dxf.clone();
            let (fill, font) = dxf_colors(dxf);
            rule.fill = fill;
            rule.font = font;
        }
    }

    let children = keep_blocks::top_level(raw_rule);
    let mut formulas: Vec<String> = Vec::new();
    let block_named = |name: &str| -> Option<String> {
        children
            .iter()
            .find(|element| element.name == name)
            .map(|element| raw_rule[element.start..element.end].to_string())
    };
    for element in &children {
        if element.name == "formula" {
            formulas.push(inner_text(&raw_rule[element.start..element.end]));
        }
    }

    match rtype.as_str() {
        "cellIs" => {
            let kind = match operator.as_str() {
                "greaterThan" => "greater",
                "lessThan" => "less",
                "between" => "between",
                "equal" => "equal",
                _ => "other",
            };
            rule.kind = kind.to_string();
            if kind != "other" {
                rule.value = formulas.first().cloned().unwrap_or_default();
                if kind == "between" {
                    rule.value2 = formulas.get(1).cloned().unwrap_or_default();
                }
            }
        }
        "containsText" if operator == "containsText" => {
            rule.kind = "contains".to_string();
            rule.value = unescape_xml(super::keep_parts::attr(tag, "text").unwrap_or(""));
        }
        "containsBlanks" => {
            rule.kind = "blank".to_string();
        }
        "expression" => {
            rule.kind = "formula".to_string();
            let body = formulas.first().cloned().unwrap_or_default();
            // Excel stores the formula without `=`; show it as typed.
            rule.value = if body.starts_with('=') {
                body
            } else {
                format!("={}", body)
            };
        }
        "top10" => {
            let bottom = super::keep_parts::attr(tag, "bottom") == Some("1");
            rule.kind = if bottom { "bottom" } else { "top" }.to_string();
            rule.rank = super::keep_parts::attr(tag, "rank")
                .and_then(|v| v.parse::<u32>().ok())
                .unwrap_or(10);
        }
        "colorScale" => {
            if let Some(scale) = block_named("colorScale") {
                let colors: Vec<String> = tags_named(&scale, "color")
                    .iter()
                    .filter_map(|found| super::keep_parts::attr(found, "rgb"))
                    .map(rgb_to_hex)
                    .filter(|hex| !hex.is_empty())
                    .collect();
                if colors.len() == 2 {
                    rule.kind = "color_scale".to_string();
                    rule.min_color = colors[0].clone();
                    rule.max_color = colors[1].clone();
                } else {
                    rule.kind = "other".to_string();
                }
            } else {
                rule.kind = "other".to_string();
            }
        }
        "dataBar" => {
            if let Some(bar) = block_named("dataBar") {
                rule.kind = "data_bar".to_string();
                rule.bar_color = tags_named(&bar, "color")
                    .iter()
                    .filter_map(|found| super::keep_parts::attr(found, "rgb"))
                    .map(rgb_to_hex)
                    .find(|hex| !hex.is_empty())
                    .unwrap_or_else(|| "#638EC6".to_string());
            } else {
                rule.kind = "other".to_string();
            }
        }
        _ => {
            rule.kind = "other".to_string();
        }
    }
    rule
}

fn parse_sheet_rules(sheet_xml: &str, dxfs: &[String]) -> Vec<ColorRule> {
    let mut rules = Vec::new();
    for element in keep_blocks::top_level(sheet_xml) {
        if element.name != CF_NAME {
            continue;
        }
        let block = &sheet_xml[element.start..element.end];
        let tag = start_tag(block);
        let sqref = unescape_xml(super::keep_parts::attr(tag, "sqref").unwrap_or(""));
        if sqref.is_empty() {
            continue;
        }
        for inner in keep_blocks::top_level(block) {
            if inner.name != "cfRule" {
                continue;
            }
            let raw_rule = &block[inner.start..inner.end];
            rules.push(parse_rule(raw_rule, &sqref, dxfs));
        }
    }
    rules
}

/// Read the colour rules of every sheet from the opened workbook bytes.
pub fn read_rules(bytes: &[u8], sheets: &mut [SheetData]) {
    let Ok(map) = super::keep_parts::read_zip(bytes) else {
        return;
    };
    let styles = super::keep_parts::text_of(&map, "xl/styles.xml");
    let dxfs = read_dxfs(&styles);
    let parts = super::keep_parts::sheet_parts(&map);
    for sheet in sheets.iter_mut() {
        let Some((_, path)) = parts.iter().find(|(name, _)| name == &sheet.name) else {
            continue;
        };
        let xml = super::keep_parts::text_of(&map, path);
        sheet.color_rules = parse_sheet_rules(&xml, &dxfs);
        sheet.rules_changed = false;
    }
}

// ---------------------------------------------------------------- writing

fn first_cell_of(ranges: &str) -> String {
    match parse_ranges(ranges).first() {
        Some(&(r1, c1, _, _)) => format!("{}{}", crate::formula::lexer::index_to_col(c1), r1),
        None => "A1".to_string(),
    }
}

/// Point a raw `<cfRule>` at a new `dxfId`, adding the attribute if needed.
fn with_dxf_id(raw_rule: &str, id: u32) -> String {
    let Some(close) = raw_rule.find('>') else {
        return raw_rule.to_string();
    };
    let (tag, rest) = raw_rule.split_at(close);
    if let Some(at) = tag.find("dxfId=\"") {
        let value_start = at + "dxfId=\"".len();
        if let Some(end) = tag[value_start..].find('"') {
            let mut out = String::new();
            out.push_str(&tag[..value_start]);
            out.push_str(&id.to_string());
            out.push_str(&tag[value_start + end..]);
            out.push_str(rest);
            return out;
        }
    }
    let insert_at = if tag.ends_with('/') { tag.len() - 1 } else { tag.len() };
    format!("{} dxfId=\"{}\"{}", &tag[..insert_at], id, &tag[insert_at..]) + rest
}

fn dxf_xml(rule: &ColorRule) -> Option<String> {
    let mut inner = String::new();
    if !rule.fill.is_empty() {
        inner.push_str(&format!(
            "<fill><patternFill><bgColor rgb=\"{}\"/></patternFill></fill>",
            to_argb(&rule.fill)
        ));
    }
    if !rule.font.is_empty() {
        inner.push_str(&format!(
            "<font><color rgb=\"{}\"/></font>",
            to_argb(&rule.font)
        ));
    }
    if inner.is_empty() {
        None
    } else {
        Some(format!("<dxf>{}</dxf>", inner))
    }
}

fn generated_rule(rule: &ColorRule, dxf_id: Option<u32>) -> String {
    let priority = if rule.priority == 0 { 1 } else { rule.priority };
    let dxf_attr = dxf_id
        .map(|id| format!(" dxfId=\"{}\"", id))
        .unwrap_or_default();
    let value = rule.value.trim();
    match rule.kind.as_str() {
        "greater" | "less" | "between" | "equal" => {
            let operator = match rule.kind.as_str() {
                "greater" => "greaterThan",
                "less" => "lessThan",
                "between" => "between",
                _ => "equal",
            };
            let mut formulas = format!("<formula>{}</formula>", escape_xml(value));
            if rule.kind == "between" {
                formulas.push_str(&format!(
                    "<formula>{}</formula>",
                    escape_xml(rule.value2.trim())
                ));
            }
            format!(
                "<cfRule type=\"cellIs\"{} priority=\"{}\" operator=\"{}\">{}</cfRule>",
                dxf_attr, priority, operator, formulas
            )
        }
        "contains" => {
            let anchor = first_cell_of(&rule.ranges);
            let quoted = value.replace('"', "\"\"");
            let formula = format!("NOT(ISERROR(SEARCH(\"{}\",{})))", quoted, anchor);
            format!(
                "<cfRule type=\"containsText\"{} priority=\"{}\" operator=\"containsText\" text=\"{}\"><formula>{}</formula></cfRule>",
                dxf_attr,
                priority,
                escape_xml(value),
                escape_xml(&formula)
            )
        }
        "blank" => {
            let anchor = first_cell_of(&rule.ranges);
            let formula = format!("LEN(TRIM({}))=0", anchor);
            format!(
                "<cfRule type=\"containsBlanks\"{} priority=\"{}\"><formula>{}</formula></cfRule>",
                dxf_attr,
                priority,
                escape_xml(&formula)
            )
        }
        "formula" => {
            let body = value.strip_prefix('=').unwrap_or(value);
            format!(
                "<cfRule type=\"expression\"{} priority=\"{}\"><formula>{}</formula></cfRule>",
                dxf_attr,
                priority,
                escape_xml(body)
            )
        }
        "top" | "bottom" => {
            let rank = if rule.rank == 0 { 10 } else { rule.rank };
            let bottom = if rule.kind == "bottom" { 1 } else { 0 };
            format!(
                "<cfRule type=\"top10\"{} priority=\"{}\" rank=\"{}\" bottom=\"{}\"/>",
                dxf_attr, priority, rank, bottom
            )
        }
        "color_scale" => {
            let min = if rule.min_color.is_empty() { "#F8696B" } else { &rule.min_color };
            let max = if rule.max_color.is_empty() { "#63BE7B" } else { &rule.max_color };
            format!(
                "<cfRule type=\"colorScale\" priority=\"{}\"><colorScale><cfvo type=\"min\"/><cfvo type=\"max\"/><color rgb=\"{}\"/><color rgb=\"{}\"/></colorScale></cfRule>",
                priority,
                to_argb(min),
                to_argb(max)
            )
        }
        "data_bar" => {
            let color = if rule.bar_color.is_empty() { "#638EC6" } else { &rule.bar_color };
            format!(
                "<cfRule type=\"dataBar\" priority=\"{}\"><dataBar><cfvo type=\"min\"/><cfvo type=\"max\"/><color rgb=\"{}\"/></dataBar></cfRule>",
                priority,
                to_argb(color)
            )
        }
        _ => String::new(),
    }
}

/// Rule XML plus the dxf entry it points at, added to `dxfs`.
fn emit_rule(rule: &ColorRule, dxfs: &mut Vec<String>) -> String {
    if !rule.raw_rule.is_empty() {
        if rule.raw_dxf.is_empty() {
            return rule.raw_rule.clone();
        }
        let id = dxfs.len() as u32;
        dxfs.push(rule.raw_dxf.clone());
        return with_dxf_id(&rule.raw_rule, id);
    }
    if rule.kind == "color_scale" || rule.kind == "data_bar" {
        return generated_rule(rule, None);
    }
    let dxf_id = dxf_xml(rule).map(|dxf| {
        let id = dxfs.len() as u32;
        dxfs.push(dxf);
        id
    });
    generated_rule(rule, dxf_id)
}

/// Replace (or add) the colour-rule blocks of one sheet XML, at the schema
/// place: after `sheetData` and `mergeCells`, before `dataValidations`.
fn put_blocks(xml: &str, blocks: &[String]) -> String {
    keep_blocks::put_named_blocks(xml, CF_NAME, blocks)
}

/// Replace (or add) the `<dxfs>` block of `styles.xml`.
fn put_dxfs(styles: &str, entries: &[String]) -> String {
    let block = format!("<dxfs count=\"{}\">{}</dxfs>", entries.len(), entries.concat());
    let elements = keep_blocks::top_level(styles);
    if let Some(found) = elements.iter().find(|element| element.name == "dxfs") {
        return format!("{}{}{}", &styles[..found.start], block, &styles[found.end..]);
    }
    let mut insert_at = styles.len();
    for element in &elements {
        if element.name == "tableStyles" || element.name == "colors" || element.name == "extLst" {
            insert_at = insert_at.min(element.start);
        }
    }
    if insert_at == styles.len() {
        insert_at = styles.rfind("</styleSheet>").unwrap_or(styles.len());
    }
    format!("{}{}{}", &styles[..insert_at], block, &styles[insert_at..])
}

fn sheet_block(rule: &ColorRule, dxfs: &mut Vec<String>) -> Option<String> {
    let sqref = rule.ranges.trim();
    if sqref.is_empty() {
        return None;
    }
    let rule_xml = emit_rule(rule, dxfs);
    if rule_xml.is_empty() {
        return None;
    }
    Some(format!(
        "<{} sqref=\"{}\">{}</{}>",
        CF_NAME,
        escape_xml(sqref),
        rule_xml,
        CF_NAME
    ))
}

/// Write the model's colour rules into a freshly saved `.xlsx`.
pub fn write_rules(plain: Vec<u8>, sheets: &[SheetData]) -> Result<Vec<u8>, String> {
    if sheets.iter().all(|sheet| sheet.color_rules.is_empty()) {
        return Ok(plain);
    }
    let mut map = super::keep_parts::read_zip(&plain)?;
    let parts = super::keep_parts::sheet_parts(&map);
    let mut dxfs: Vec<String> = Vec::new();
    for sheet in sheets {
        if sheet.color_rules.is_empty() {
            continue;
        }
        let Some((_, path)) = parts.iter().find(|(name, _)| name == &sheet.name) else {
            continue;
        };
        let xml = super::keep_parts::text_of(&map, path);
        let blocks: Vec<String> = sheet
            .color_rules
            .iter()
            .filter_map(|rule| sheet_block(rule, &mut dxfs))
            .collect();
        if blocks.is_empty() {
            continue;
        }
        let next = put_blocks(&xml, &blocks);
        map.insert(path.clone(), next.into_bytes());
    }
    if !dxfs.is_empty() && map.contains_key("xl/styles.xml") {
        let styles = super::keep_parts::text_of(&map, "xl/styles.xml");
        let next = put_dxfs(&styles, &dxfs);
        map.insert("xl/styles.xml".to_string(), next.into_bytes());
    }
    super::keep_parts::write_zip(&map)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::io::{xlsx_reader, xlsx_writer};
    use crate::model::workbook::Workbook;

    fn saved_and_opened(wb: &Workbook) -> Workbook {
        let bytes = xlsx_writer::save_workbook_to_bytes(wb).expect("save");
        xlsx_reader::load_workbook_from_bytes(&bytes, "test.xlsx").expect("open")
    }

    #[test]
    fn rules_of_every_kind_survive_a_save_and_open() {
        let mut wb = Workbook::blank();
        for row in 1..=3u32 {
            wb.sheets[0].set_cell_value(row, 1, format!("{}", row * 10));
        }
        wb.sheets[0].set_cell_value(1, 2, "apple".to_string());
        wb.sheets[0].set_cell_value(2, 2, "pear".to_string());
        wb.sheets[0].color_rules = vec![
            ColorRule {
                kind: "greater".to_string(),
                value: "15".to_string(),
                fill: "#FFC7CE".to_string(),
                font: "#9C0006".to_string(),
                priority: 1,
                ..ColorRule::new("A1:A3", "", "", "")
            },
            ColorRule {
                kind: "between".to_string(),
                value: "5".to_string(),
                value2: "15".to_string(),
                fill: "#FFEB9C".to_string(),
                priority: 2,
                ..ColorRule::new("A1:A3", "", "", "")
            },
            ColorRule {
                kind: "contains".to_string(),
                value: "app".to_string(),
                fill: "#C6EFCE".to_string(),
                priority: 3,
                ..ColorRule::new("B1:B3", "", "", "")
            },
            ColorRule {
                kind: "formula".to_string(),
                value: "=A1>20".to_string(),
                fill: "#DDEEFF".to_string(),
                priority: 4,
                ..ColorRule::new("A1:A3", "", "", "")
            },
            ColorRule {
                kind: "top".to_string(),
                rank: 1,
                fill: "#EEEEEE".to_string(),
                priority: 5,
                ..ColorRule::new("A1:A3", "", "", "")
            },
            ColorRule {
                kind: "color_scale".to_string(),
                min_color: "#000000".to_string(),
                max_color: "#FFFFFF".to_string(),
                priority: 6,
                ..ColorRule::new("A1:A3", "", "", "")
            },
            ColorRule {
                kind: "data_bar".to_string(),
                bar_color: "#638EC6".to_string(),
                priority: 7,
                ..ColorRule::new("A1:A3", "", "", "")
            },
        ];

        let loaded = saved_and_opened(&wb);
        let rules = &loaded.sheets[0].color_rules;
        assert_eq!(rules.len(), 7, "all rules came back: {:?}", rules.iter().map(|r| &r.kind).collect::<Vec<_>>());
        assert_eq!(rules[0].kind, "greater");
        assert_eq!(rules[0].value, "15");
        assert_eq!(rules[0].fill, "#FFC7CE");
        assert_eq!(rules[0].font, "#9C0006");
        assert_eq!(rules[1].kind, "between");
        assert_eq!(rules[1].value2, "15");
        assert_eq!(rules[2].kind, "contains");
        assert_eq!(rules[2].value, "app");
        assert_eq!(rules[3].kind, "formula");
        assert_eq!(rules[3].value, "=A1>20");
        assert_eq!(rules[4].kind, "top");
        assert_eq!(rules[4].rank, 1);
        assert_eq!(rules[5].kind, "color_scale");
        assert_eq!(rules[5].max_color, "#FFFFFF");
        assert_eq!(rules[6].kind, "data_bar");
        assert_eq!(rules[6].bar_color, "#638EC6");

        // The matching itself works on the loaded workbook too.
        let styles = crate::model::color_rule::styles_in_rect(&loaded, 0, 1, 3, 1, 2);
        assert!(!styles.is_empty(), "rules show on cells after reopen");
    }

    #[test]
    fn an_unknown_excel_rule_is_kept_with_its_style() {
        let mut wb = Workbook::blank();
        wb.sheets[0].set_cell_value(1, 1, "1".to_string());
        wb.sheets[0].color_rules = vec![ColorRule {
            ranges: "A1:A5".to_string(),
            kind: "other".to_string(),
            priority: 1,
            raw_rule: "<cfRule type=\"iconSet\" priority=\"1\" dxfId=\"0\"><iconSet iconSet=\"3TrafficLights1\"/></cfRule>".to_string(),
            raw_dxf: "<dxf><font><color rgb=\"FF00FF00\"/></font></dxf>".to_string(),
            ..ColorRule::default()
        }];
        let bytes = xlsx_writer::save_workbook_to_bytes(&wb).expect("save");
        let map = super::super::keep_parts::read_zip(&bytes).expect("zip");
        let sheet = super::super::keep_parts::text_of(&map, "xl/worksheets/sheet1.xml");
        assert!(sheet.contains("iconSet"), "rule kept: {}", sheet);
        assert!(sheet.contains("dxfId=\"0\""), "points at its dxf: {}", sheet);
        let styles = super::super::keep_parts::text_of(&map, "xl/styles.xml");
        assert!(styles.contains("FF00FF00"), "dxf kept: {}", styles);

        let loaded = xlsx_reader::load_workbook_from_bytes(&bytes, "test.xlsx").expect("open");
        assert_eq!(loaded.sheets[0].color_rules.len(), 1);
        assert_eq!(loaded.sheets[0].color_rules[0].kind, "other");
        assert!(loaded.sheets[0].color_rules[0].raw_rule.contains("iconSet"));
    }

    #[test]
    fn a_sheet_with_rules_puts_them_before_data_validations() {
        let xml = "<worksheet xmlns=\"x\"><sheetData><row r=\"1\"><c r=\"A1\"><v>1</v></c></row></sheetData><dataValidations count=\"1\"><dataValidation sqref=\"A1\"/></dataValidations><pageMargins left=\"0.7\"/></worksheet>";
        let rule = ColorRule {
            kind: "greater".to_string(),
            value: "0".to_string(),
            fill: "#FFC7CE".to_string(),
            priority: 1,
            ..ColorRule::new("A1:A3", "", "", "")
        };
        let mut dxfs = Vec::new();
        let block = sheet_block(&rule, &mut dxfs).expect("block");
        let out = put_blocks(xml, &[block]);
        let cf = out.find("<conditionalFormatting").expect("rules written");
        let checks = out.find("<dataValidations").expect("checks");
        let data = out.find("</sheetData>").expect("data");
        assert!(cf > data && cf < checks, "schema order: {}", out);
        assert!(out.contains("<cfRule type=\"cellIs\" dxfId=\"0\" priority=\"1\" operator=\"greaterThan\"><formula>0</formula></cfRule>"));
        assert_eq!(dxfs.len(), 1);
        assert!(dxfs[0].contains("bgColor rgb=\"FFFFC7CE\""), "dxf: {}", dxfs[0]);

        // Writing again replaces the block instead of adding a second one.
        let again = put_blocks(&out, &["<conditionalFormatting sqref=\"B1\"><cfRule type=\"expression\" priority=\"1\"/></conditionalFormatting>".to_string()]);
        assert_eq!(again.matches("<conditionalFormatting").count(), 1);
        assert!(again.contains("sqref=\"B1\""));
    }

    #[test]
    fn a_rule_read_from_xml_shows_its_dxf_colour() {
        let dxfs = vec!["<dxf><fill><patternFill><bgColor rgb=\"FFFFC7CE\"/></patternFill></fill></dxf>".to_string()];
        let xml = "<worksheet xmlns=\"x\"><sheetData/><conditionalFormatting sqref=\"A1:A9\"><cfRule type=\"cellIs\" dxfId=\"0\" priority=\"1\" operator=\"greaterThan\"><formula>5</formula></cfRule><cfRule type=\"iconSet\" priority=\"2\"><iconSet/></cfRule></conditionalFormatting></worksheet>";
        let rules = parse_sheet_rules(xml, &dxfs);
        assert_eq!(rules.len(), 2);
        assert_eq!(rules[0].kind, "greater");
        assert_eq!(rules[0].fill, "#FFC7CE");
        assert_eq!(rules[0].value, "5");
        assert_eq!(rules[0].ranges, "A1:A9");
        assert_eq!(rules[1].kind, "other", "icon set is kept, not drawn");
        assert!(rules[1].raw_rule.contains("iconSet"));
    }
}
