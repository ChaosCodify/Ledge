//! Patch the sheet the user opened, cell by cell.
//!
//! `xlsx_writer` rebuilds a workbook from our model, so every rule and setting
//! inside the sheet XML is lost. `keep_blocks` copies the known blocks back.
//! This module is the other road, for a file we cannot rebuild safely: keep the
//! opened sheet XML byte for byte and replace only the cells whose value or
//! formula changed.
//!
//! What it keeps on its own: the style index of every cell (`s=`), so a bold
//! cell stays bold, and every block at all (colour rules, input checks, a saved
//! filter, protection, `extLst`).
//!
//! What it refuses, and hands back to the rebuild:
//!
//! * a shared or array formula, because other cells point at its text;
//! * a cell the file holds that the model does not, because the model may then
//!   be incomplete and a rewrite would drop data;
//! * a sheet where a row or a column moved, and a sheet where the user changed
//!   a cell format (the caller checks those two).
//!
//! New text is written as `inlineStr`, so `sharedStrings.xml` is never touched.
//! A new number or formula needs no style, so `styles.xml` is never touched.

use std::collections::{BTreeMap, HashMap};

use super::keep_blocks::{read_tag, top_level};

/// What a patch did, for the log and the status line.
#[derive(Default, Clone, Debug)]
pub struct Patched {
    pub cells: u32,
}

/// The plain text of every shared string, in index order.
pub fn shared_strings(parts: &BTreeMap<String, Vec<u8>>) -> Vec<String> {
    let Some(bytes) = parts.get("xl/sharedStrings.xml") else {
        return Vec::new();
    };
    let xml = String::from_utf8_lossy(bytes).to_string();
    top_level(&xml)
        .into_iter()
        .filter(|element| element.name == "si")
        .map(|element| {
            let inner = &xml[element.start..element.end];
            text_of_all(inner, "t")
                .into_iter()
                .map(|piece| unescape(&piece))
                .collect::<String>()
        })
        .collect()
}

/// Replace the changed cells of `original_sheet_xml`. `None` means "do not
/// patch this sheet": rebuild it and copy the blocks back instead.
pub fn patch_sheet(
    original_sheet_xml: &str,
    strings: &[String],
    sheet: &crate::model::sheet::SheetData,
) -> Option<(String, Patched)> {
    let mut patched = Patched::default();
    let (data_start, data_end) = sheet_data_span(original_sheet_xml)?;
    let data = &original_sheet_xml[data_start..data_end];

    // What the file holds now, by address.
    let mut file_cells: HashMap<(u32, u32), FileCell> = HashMap::new();
    for row in top_level(data) {
        if row.name != "row" {
            continue;
        }
        let row_start = data_start + row.start;
        let row_xml = &original_sheet_xml[row_start..data_start + row.end];
        for cell in top_level(row_xml).into_iter().filter(|cell| cell.name == "c") {
            let cell_xml = &row_xml[cell.start..cell.end];
            let Some(reference) = attribute(cell_xml, "r") else { continue };
            let Some((row_num, col_num)) = parse_reference(&reference) else { continue };
            file_cells.insert((row_num, col_num), FileCell::read(cell_xml, strings));
        }
    }

    // A shared or array formula, or a cell the model lost, means the patch is
    // not safe: the rebuild takes it from there.
    for found in file_cells.values() {
        if found.shared_formula {
            return None;
        }
        if !found.raw.is_empty() && sheet.get_cell(found.row, found.col).is_none() {
            return None;
        }
    }

    // Cells the model holds and the file does not.
    let mut additions: HashMap<u32, Vec<(u32, &crate::model::cell::CellData)>> = HashMap::new();
    for (&(row, col), cell) in &sheet.cells {
        if file_cells.contains_key(&(row, col)) || cell.raw_value.is_empty() {
            continue;
        }
        // A new cell gets no style number, so a format on it would be lost.
        if cell.format != crate::model::cell::CellFormat::default() {
            return None;
        }
        additions.entry(row).or_default().push((col, cell));
    }
    for list in additions.values_mut() {
        list.sort_by_key(|(col, _)| *col);
    }

    let mut out = String::with_capacity(original_sheet_xml.len() + 4096);
    out.push_str(&original_sheet_xml[..data_start + data_row_start(data)]);

    let mut written_rows: Vec<u32> = Vec::new();
    for row in top_level(data) {
        if row.name != "row" {
            continue;
        }
        let row_xml = &data[row.start..row.end];
        let Some(row_num) = attribute(row_xml, "r").and_then(|text| text.parse::<u32>().ok()) else {
            out.push_str(row_xml);
            continue;
        };
        push_missing_rows(&mut out, &additions, &mut written_rows, row_num, &mut patched);
        // This row exists in the file, so it must not be written again below.
        written_rows.push(row_num);
        let wanted: &[(u32, &crate::model::cell::CellData)] = additions.get(&row_num).map(|list| list.as_slice()).unwrap_or(&[]);
        out.push_str(&rewrite_row(row_xml, row_num, wanted, &file_cells, sheet, &mut patched));
    }
    // Rows the file did not have at all.
    push_missing_rows(&mut out, &additions, &mut written_rows, u32::MAX, &mut patched);
    out.push_str("</sheetData>");
    out.push_str(&original_sheet_xml[data_end..]);

    Some((out, patched))
}

/// One row that gains cells: its own cells in column order, with the new ones
/// between them.
fn rewrite_row(
    row_xml: &str,
    row_num: u32,
    wanted: &[(u32, &crate::model::cell::CellData)],
    file_cells: &HashMap<(u32, u32), FileCell>,
    sheet: &crate::model::sheet::SheetData,
    patched: &mut Patched,
) -> String {
    let Some(open_end) = read_tag(row_xml, 0).map(|(_, after, _)| after) else {
        return row_xml.to_string();
    };
    let Some(close_at) = row_xml.rfind("</row>") else {
        return row_xml.to_string();
    };

    let mut out = String::with_capacity(row_xml.len() + 128);
    out.push_str(&row_xml[..open_end]);
    let mut next = 0usize;
    for cell in top_level(row_xml).into_iter().filter(|cell| cell.name == "c") {
        let cell_xml = &row_xml[cell.start..cell.end];
        let col = attribute(cell_xml, "r")
            .and_then(|text| parse_reference(&text))
            .map(|(_, col)| col)
            .unwrap_or(0);
        while next < wanted.len() && wanted[next].0 < col {
            out.push_str(&new_cell(wanted[next].0, row_num, wanted[next].1));
            patched.cells += 1;
            next += 1;
        }
        out.push_str(&replace_cell(cell_xml, file_cells, sheet, patched));
    }
    while next < wanted.len() {
        out.push_str(&new_cell(wanted[next].0, row_num, wanted[next].1));
        patched.cells += 1;
        next += 1;
    }
    out.push_str(&row_xml[close_at..]);
    out
}

// ------------------------------------------------------------- cell reading

struct FileCell {
    row: u32,
    col: u32,
    /// The value as the model would hold it: `=SUM(A1:A2)`, `42`, `Total`.
    raw: String,
    /// True for `<f t="shared">`, `<f t="array">` and `<f ref=...>`.
    shared_formula: bool,
}

impl FileCell {
    fn read(xml: &str, strings: &[String]) -> Self {
        let (row, col) = attribute(xml, "r")
            .and_then(|reference| parse_reference(&reference))
            .unwrap_or((0, 0));

        let formula_at = xml.find("<f");
        let shared_formula = match formula_at {
            Some(at) => match read_tag(xml, at) {
                Some((_, after, _)) => {
                    let tag = &xml[at..after];
                    tag.contains("t=\"shared\"") || tag.contains("t=\"array\"") || tag.contains("ref=")
                }
                None => true,
            },
            None => false,
        };

        let kind = attribute(xml, "t").unwrap_or_default();
        let raw = match formula_at {
            Some(at) => {
                let end = xml[at..].find("</f>").map(|extra| at + extra).unwrap_or(xml.len());
                format!("={}", unescape(&xml[(at + 3).min(end)..end]))
            }
            None => read_value(xml, &kind, strings),
        };

        Self { row, col, raw, shared_formula }
    }
}

fn read_value(xml: &str, kind: &str, strings: &[String]) -> String {
    match kind {
        "s" => value_of(xml)
            .and_then(|text| text.trim().parse::<usize>().ok())
            .and_then(|index| strings.get(index).cloned())
            .unwrap_or_default(),
        "inlineStr" => text_of_all(xml, "t").first().map(|piece| unescape(piece)).unwrap_or_default(),
        "b" => {
            if value_of(xml).as_deref() == Some("1") {
                "TRUE".to_string()
            } else {
                "FALSE".to_string()
            }
        }
        "str" => value_of(xml).map(|text| unescape(&text)).unwrap_or_default(),
        "e" => value_of(xml).unwrap_or_default(),
        _ => value_of(xml).unwrap_or_default(),
    }
}

/// Replace one `<c>` element when the model holds a different value.
fn replace_cell(
    cell_xml: &str,
    file_cells: &HashMap<(u32, u32), FileCell>,
    sheet: &crate::model::sheet::SheetData,
    patched: &mut Patched,
) -> String {
    let Some(reference) = attribute(cell_xml, "r") else {
        return cell_xml.to_string();
    };
    let Some((row, col)) = parse_reference(&reference) else {
        return cell_xml.to_string();
    };
    let (Some(model_cell), Some(found)) = (sheet.get_cell(row, col), file_cells.get(&(row, col))) else {
        return cell_xml.to_string();
    };
    if found.raw == model_cell.raw_value {
        return cell_xml.to_string();
    }

    // Where the opening tag ends: a cell that closes itself keeps its `/` out.
    let Some((_, after, self_closing)) = read_tag(cell_xml, 0) else {
        return cell_xml.to_string();
    };
    let open_end = if self_closing { after - 2 } else { after };
    let open = strip_attribute(&cell_xml[..open_end], "t");
    let (kind, inner) = value_xml(model_cell);
    let open = match kind {
        Some(kind) => add_attribute(&open, "t", kind),
        None => open,
    };
    patched.cells += 1;
    format!("{}{}</c>", open, inner)
}

/// A cell the file did not hold. No style, so the default format applies.
fn new_cell(col: u32, row: u32, cell: &crate::model::cell::CellData) -> String {
    let (kind, inner) = value_xml(cell);
    let reference = format!("{}{}", index_to_col(col), row);
    match kind {
        Some(kind) => format!("<c r=\"{}\" t=\"{}\">{}</c>", reference, kind, inner),
        None => format!("<c r=\"{}\">{}</c>", reference, inner),
    }
}

/// The `t` attribute and the inner XML for a model cell.
fn value_xml(cell: &crate::model::cell::CellData) -> (Option<&'static str>, String) {
    use crate::model::cell::EvaluatedValue;
    let raw = &cell.raw_value;
    if let Some(formula) = raw.strip_prefix('=') {
        return (None, format!("<f>{}</f>", escape(formula)));
    }
    match &cell.evaluated_value {
        EvaluatedValue::Number(number) => (None, format!("<v>{}</v>", number)),
        EvaluatedValue::Boolean(flag) => (Some("b"), format!("<v>{}</v>", if *flag { 1 } else { 0 })),
        EvaluatedValue::Error(code) => (Some("e"), format!("<v>#{}</v>", escape(code))),
        _ => {
            if raw.is_empty() {
                (None, String::new())
            } else {
                (Some("inlineStr"), format!("<is><t xml:space=\"preserve\">{}</t></is>", escape(raw)))
            }
        }
    }
}

/// Write a row for every address below `before` whose row is not in the file.
fn push_missing_rows(
    out: &mut String,
    additions: &HashMap<u32, Vec<(u32, &crate::model::cell::CellData)>>,
    written: &mut Vec<u32>,
    before: u32,
    patched: &mut Patched,
) {
    let mut rows: Vec<u32> = additions
        .keys()
        .copied()
        .filter(|row| *row < before && !written.contains(row))
        .collect();
    rows.sort_unstable();
    for row in rows {
        written.push(row);
        out.push_str(&format!("<row r=\"{}\">", row));
        for (col, cell) in &additions[&row] {
            out.push_str(&new_cell(*col, row, cell));
            patched.cells += 1;
        }
        out.push_str("</row>");
    }
}

// ------------------------------------------------------------- xml helpers

pub(crate) fn attribute(xml: &str, name: &str) -> Option<String> {
    let needle = format!("{}=\"", name);
    let mut from = 0usize;
    loop {
        let at = xml[from..].find(&needle)? + from;
        let boundary = at == 0 || xml.as_bytes()[at - 1] == b' ';
        if boundary {
            let start = at + needle.len();
            let end = xml[start..].find('"')? + start;
            return Some(xml[start..end].to_string());
        }
        from = at + 1;
    }
}

fn strip_attribute(tag: &str, name: &str) -> String {
    let needle = format!("{}=\"", name);
    let mut from = 0usize;
    loop {
        let Some(found) = tag[from..].find(&needle) else { return tag.to_string() };
        let at = from + found;
        if at > 0 && tag.as_bytes()[at - 1] != b' ' {
            from = at + 1;
            continue;
        }
        let value_start = at + needle.len();
        let Some(len) = tag[value_start..].find('"') else { return tag.to_string() };
        let mut start = at;
        while start > 0 && tag.as_bytes()[start - 1] == b' ' {
            start -= 1;
        }
        return format!("{}{}", &tag[..start], &tag[value_start + len + 1..]);
    }
}

fn add_attribute(tag: &str, name: &str, value: &str) -> String {
    let end = tag.rfind('>').unwrap_or(tag.len());
    let at = if tag[..end].ends_with('/') { end - 1 } else { end };
    format!("{} {}=\"{}\"{}", &tag[..at], name, value, &tag[at..])
}

fn value_of(xml: &str) -> Option<String> {
    let start = xml.find("<v>")? + 3;
    let end = xml[start..].find("</v>")? + start;
    Some(xml[start..end].to_string())
}

/// Every `<t>` inside a span, without the tags.
fn text_of_all(xml: &str, name: &str) -> Vec<String> {
    let open = format!("<{}", name);
    let shut = format!("</{}>", name);
    let mut out = Vec::new();
    let mut from = 0usize;
    while let Some(found) = xml[from..].find(&open) {
        let at = from + found;
        let Some((_, after, self_closing)) = read_tag(xml, at) else { break };
        if self_closing {
            from = after;
            continue;
        }
        let Some(end) = xml[after..].find(&shut).map(|extra| after + extra) else { break };
        out.push(xml[after..end].to_string());
        from = end + shut.len();
    }
    out
}

/// The span of `<sheetData ...>...</sheetData>` inside the sheet.
fn sheet_data_span(xml: &str) -> Option<(usize, usize)> {
    let open = xml.find("<sheetData")?;
    let (_, after, self_closing) = read_tag(xml, open)?;
    if self_closing {
        return Some((open, after));
    }
    let close = xml[after..].find("</sheetData>").map(|extra| after + extra + "</sheetData>".len())?;
    Some((open, close))
}

/// The place where the rows start, inside the `<sheetData...>` span.
fn data_row_start(span: &str) -> usize {
    read_tag(span, 0).map(|(_, after, _)| after).unwrap_or(0)
}

fn parse_reference(reference: &str) -> Option<(u32, u32)> {
    let mut letters = String::new();
    let mut digits = String::new();
    for character in reference.chars() {
        if character.is_ascii_alphabetic() {
            letters.push(character.to_ascii_uppercase());
        } else if character.is_ascii_digit() {
            digits.push(character);
        }
    }
    if letters.is_empty() || digits.is_empty() {
        return None;
    }
    let mut col = 0u32;
    for character in letters.chars() {
        col = col * 26 + (character as u32 - 64);
    }
    Some((digits.parse().ok()?, col))
}

fn index_to_col(mut index: u32) -> String {
    let mut out = String::new();
    while index > 0 {
        let rest = ((index - 1) % 26) as u8;
        out.insert(0, (b'A' + rest) as char);
        index = (index - 1) / 26;
    }
    out
}

fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(character),
        }
    }
    out
}

fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        let tail = &rest[at..];
        let Some(end) = tail.find(';') else {
            out.push_str(tail);
            return out;
        };
        let entity = &tail[1..end];
        match entity {
            "amp" => out.push('&'),
            "lt" => out.push('<'),
            "gt" => out.push('>'),
            "quot" => out.push('"'),
            "apos" => out.push('\''),
            _ => {
                let code = entity
                    .strip_prefix("#x")
                    .and_then(|hex| u32::from_str_radix(hex, 16).ok())
                    .or_else(|| entity.strip_prefix('#').and_then(|num| num.parse::<u32>().ok()));
                if let Some(character) = code.and_then(char::from_u32) {
                    out.push(character);
                }
            }
        }
        rest = &tail[end + 1..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::sheet::SheetData;

    const SHEET: &str = "<?xml version=\"1.0\"?><worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><dimension ref=\"A1:B2\"/><sheetData><row r=\"1\" spans=\"1:2\"><c r=\"A1\" s=\"3\"><v>11</v></c><c r=\"B1\" t=\"s\" s=\"3\"><v>0</v></c></row><row r=\"2\"><c r=\"A2\"><v>22</v></c></row></sheetData><conditionalFormatting sqref=\"A1:A2\"><cfRule type=\"cellIs\" priority=\"1\"/></conditionalFormatting><pageMargins left=\"0.7\"/></worksheet>";

    fn sheet_with(cells: &[(u32, u32, &str)]) -> SheetData {
        let mut sheet = SheetData::new("Sheet1".to_string());
        for (row, col, raw) in cells {
            sheet.set_cell_value(*row, *col, raw.to_string());
        }
        sheet
    }

    #[test]
    fn a_changed_number_keeps_its_style_and_the_rules() {
        let strings = vec!["Total".to_string()];
        let sheet = sheet_with(&[(1, 1, "99"), (1, 2, "Total"), (2, 1, "22")]);
        let (out, patched) = patch_sheet(SHEET, &strings, &sheet).expect("patch");
        assert_eq!(patched.cells, 1, "only A1 changed");
        assert!(out.contains("<c r=\"A1\" s=\"3\"><v>99</v></c>"), "style kept: {}", out);
        assert!(out.contains("<conditionalFormatting"), "rules kept");
        assert!(out.contains("<pageMargins"), "the rest kept");
        assert!(out.contains("<v>0</v>"), "the shared-string cell is untouched");
    }

    #[test]
    fn a_formula_replaces_the_old_value() {
        let strings = vec!["Total".to_string()];
        let sheet = sheet_with(&[(1, 1, "=B1*2"), (1, 2, "Total"), (2, 1, "22")]);
        let (out, _) = patch_sheet(SHEET, &strings, &sheet).expect("patch");
        assert!(out.contains("<c r=\"A1\" s=\"3\"><f>B1*2</f></c>"), "formula in the same cell: {}", out);
    }

    #[test]
    fn a_new_text_cell_is_written_as_inline_text() {
        let strings = vec!["Total".to_string()];
        let sheet = sheet_with(&[(1, 1, "11"), (1, 2, "Total"), (2, 1, "22"), (2, 2, "new & better")]);
        let (out, patched) = patch_sheet(SHEET, &strings, &sheet).expect("patch");
        assert_eq!(patched.cells, 1);
        assert!(
            out.contains("<c r=\"B2\" t=\"inlineStr\"><is><t xml:space=\"preserve\">new &amp; better</t></is></c>"),
            "inline text: {}",
            out
        );
    }

    #[test]
    fn a_new_row_lands_in_number_order() {
        let strings = vec!["Total".to_string()];
        let sheet = sheet_with(&[(1, 1, "11"), (1, 2, "Total"), (2, 1, "22"), (5, 1, "55")]);
        let (out, _) = patch_sheet(SHEET, &strings, &sheet).expect("patch");
        let row_2 = out.find("<row r=\"2\">").expect("row 2");
        let row_5 = out.find("<row r=\"5\">").expect("row 5");
        assert!(row_2 < row_5, "row 5 added after row 2: {}", out);
        assert!(out.contains("<c r=\"A5\"><v>55</v></c>"), "the new row holds the cell: {}", out);
    }

    #[test]
    fn a_shared_formula_refuses_the_patch() {
        let sheet_xml = "<worksheet xmlns=\"x\"><sheetData><row r=\"1\"><c r=\"A1\"><f t=\"shared\" si=\"0\" ref=\"A1:A9\">B1*2</f><v>2</v></c></row></sheetData></worksheet>";
        let sheet = sheet_with(&[(1, 1, "=B1*2")]);
        assert!(patch_sheet(sheet_xml, &[], &sheet).is_none(), "a shared formula is not patched");
    }

    #[test]
    fn a_file_cell_missing_from_the_model_refuses_the_patch() {
        let strings = vec!["Total".to_string()];
        let sheet = sheet_with(&[(1, 1, "99")]);
        assert!(patch_sheet(SHEET, &strings, &sheet).is_none(), "the model lost B1, so rebuild");
    }

    #[test]
    fn an_escaped_text_cell_compares_equal() {
        let sheet_xml = "<worksheet xmlns=\"x\"><sheetData><row r=\"1\"><c r=\"A1\" t=\"inlineStr\"><is><t>a &amp; b</t></is></c></row></sheetData></worksheet>";
        let sheet = sheet_with(&[(1, 1, "a & b")]);
        let (out, patched) = patch_sheet(sheet_xml, &[], &sheet).expect("patch");
        assert_eq!(patched.cells, 0, "same text, nothing to write");
        assert_eq!(out, sheet_xml);
    }

    #[test]
    fn a_cleared_cell_loses_its_value_and_keeps_its_style() {
        let sheet_xml = "<worksheet xmlns=\"x\"><sheetData><row r=\"1\"><c r=\"A1\" s=\"3\"><v>11</v></c></row></sheetData></worksheet>";
        let mut sheet = sheet_with(&[(1, 1, "11")]);
        // A formatted cell stays in the model when its contents are cleared.
        let mut format = crate::model::cell::CellFormat::default();
        format.bold = true;
        sheet.set_cell_format(1, 1, format);
        sheet.set_cell_value(1, 1, String::new());
        // The model keeps the cell for its format, so the patch clears the value.
        let (out, patched) = patch_sheet(sheet_xml, &[], &sheet).expect("patch");
        assert_eq!(patched.cells, 1);
        assert!(out.contains("<c r=\"A1\" s=\"3\"></c>"), "value gone, style kept: {}", out);
    }
}
