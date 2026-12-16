#[cfg(all(not(target_arch = "wasm32"), not(feature = "no_calamine")))]
use calamine::{open_workbook_auto, Data, Reader};
use umya_spreadsheet::*;
use umya_spreadsheet::structs::{HorizontalAlignmentValues, VerticalAlignmentValues};
use crate::model::cell::{CellData, EvaluatedValue};
use crate::model::sheet::SheetData;
use crate::model::workbook::Workbook;

/// "FFRRGGBB" or "RRGGBB" -> "#RRGGBB" (None for auto/empty colors).
fn argb_to_hex(argb: &str) -> Option<String> {
    let value = argb.trim();
    if value.is_empty() || value.eq_ignore_ascii_case("none") || value == "00000000" {
        return None;
    }
    let hex = if value.len() == 8 {
        &value[2..]
    } else if value.len() == 6 {
        value
    } else {
        return None;
    };
    if hex.chars().all(|c| c == '0') {
        return None; // default black: let the theme decide the text color
    }
    Some(format!("#{}", hex.to_uppercase()))
}

pub fn load_workbook_from_xlsx(path: &str) -> Result<Workbook, String> {
    // The bytes path below is the same code the web build uses, so a file can
    // be opened on the desktop and in a browser by one reader.
    if let Ok(bytes) = std::fs::read(path) {
        if let Ok(wb) = load_workbook_from_bytes(&bytes, path) {
            if !wb.sheets.is_empty() {
                return Ok(wb);
            }
        }
    }

    read_any_file(path)
}

/// The fallback reader. The web crate leaves calamine out (the `no_calamine`
/// feature), because a browser has no files to fall back to.
#[cfg(all(not(target_arch = "wasm32"), not(feature = "no_calamine")))]
fn read_any_file(path: &str) -> Result<Workbook, String> {
    load_workbook_with_calamine(path)
}

#[cfg(any(target_arch = "wasm32", feature = "no_calamine"))]
fn read_any_file(_path: &str) -> Result<Workbook, String> {
    Err("That file is not an .xlsx that Ledge can read.".to_string())
}

/// Read an .xlsx from memory. Used by the web build, which has no files.
pub fn load_workbook_from_bytes(bytes: &[u8], label: &str) -> Result<Workbook, String> {
    // Attempt primary read via umya-spreadsheet to preserve formulas and formatting
    if let Ok(book) = reader::xlsx::read_reader(std::io::Cursor::new(bytes), true) {
        let mut workbook = Workbook::new();
        workbook.sheets.clear();
        workbook.current_file_path = Some(label.to_string());

        for sheet in book.get_sheet_collection() {
            let mut sheet_data = SheetData::new(sheet.get_name().to_string());

            for cell in sheet.get_cell_collection() {
                let row = *cell.get_coordinate().get_row_num();
                let col = *cell.get_coordinate().get_col_num();
                let raw_val = if !cell.get_formula().is_empty() {
                    format!("={}", cell.get_formula())
                } else {
                    cell.get_value().to_string()
                };

                let mut cell_data = CellData::new(raw_val);
                let style = cell.get_style();
                if let Some(f) = style.get_font() {
                    cell_data.format.bold = *f.get_bold();
                    cell_data.format.italic = *f.get_italic();
                    let underline = f.get_underline();
                    cell_data.format.underline = !underline.is_empty() && !underline.eq_ignore_ascii_case("none");
                    let size = *f.get_size();
                    if size > 0.0 && (size - 11.0).abs() > 0.01 {
                        cell_data.format.font_size = Some(size.round() as u16);
                    }
                    if let Some(color) = argb_to_hex(f.get_color().get_argb()) {
                        cell_data.format.font_color = Some(color);
                    }
                }
                if let Some(nf) = style.get_number_format() {
                    let code = nf.get_format_code().to_string();
                    if !code.is_empty() && !code.eq_ignore_ascii_case("General") {
                        cell_data.format.number_format = Some(code);
                    }
                }
                if let Some(align) = style.get_alignment() {
                    cell_data.format.align = match align.get_horizontal() {
                        HorizontalAlignmentValues::Left | HorizontalAlignmentValues::Justify => {
                            Some("left".to_string())
                        }
                        HorizontalAlignmentValues::Center | HorizontalAlignmentValues::CenterContinuous => {
                            Some("center".to_string())
                        }
                        HorizontalAlignmentValues::Right => Some("right".to_string()),
                        _ => None,
                    };
                    cell_data.format.vertical_align = match align.get_vertical() {
                        VerticalAlignmentValues::Top => Some("top".to_string()),
                        VerticalAlignmentValues::Center => Some("middle".to_string()),
                        VerticalAlignmentValues::Bottom => Some("bottom".to_string()),
                        _ => None,
                    };
                    cell_data.format.wrap_text = *align.get_wrap_text();

                    // Excel stores 1..90 as "turn up" and 91..180 as "turn down".
                    let rot = *align.get_text_rotation();
                    if rot > 0 && rot <= 180 {
                        let degrees = if rot <= 90 { rot as i32 } else { -(rot as i32 - 90) };
                        if degrees != 0 {
                            cell_data.format.text_rotation = Some(degrees);
                        }
                    }
                }

                // Keep the pre-computed value for non-formula cells (dates stay numeric).
                if cell_data.raw_value.starts_with('=') {
                    cell_data.evaluated_value = EvaluatedValue::Empty;
                }

                sheet_data.set_cell_value(row, col, cell_data.raw_value);
                sheet_data.set_cell_format(row, col, cell_data.format);
            }

            // Column widths are stored in character units; convert to pixels.
            for column in sheet.get_column_dimensions() {
                let width = *column.get_width();
                if width > 0.0 {
                    sheet_data.col_widths.insert(*column.get_col_num(), width * 7.0 + 5.0);
                }
            }
            // Row heights are stored in points (1 pt = 1/72 inch, 1 px = 1/96 inch).
            for row in sheet.get_row_dimensions() {
                let height = *row.get_height();
                if height > 0.0 {
                    sheet_data.row_heights.insert(*row.get_row_num(), height * 4.0 / 3.0);
                }
            }
            // Merged ranges are stored as text like "A1:C2".
            for range in sheet.get_merge_cells() {
                let text = range.get_range();
                if let Some((start, end)) = text.split_once(':') {
                    if let (Some(a), Some(b)) = (
                        crate::formula::lexer::parse_cell_coord(start),
                        crate::formula::lexer::parse_cell_coord(end),
                    ) {
                        sheet_data.merged.push((
                            a.row.min(b.row),
                            a.col.min(b.col),
                            a.row.max(b.row),
                            a.col.max(b.col),
                        ));
                    }
                }
            }

            // Frozen panes: the top-left cell of the scrolling pane tells the split.
            if let Some(view) = sheet.get_sheets_views().get_sheet_view_list().first() {
                if let Some(pane) = view.get_pane() {
                    let top_left = pane.get_top_left_cell();
                    let frozen_row = *top_left.get_row_num();
                    let frozen_col = *top_left.get_col_num();
                    if frozen_row > 1 {
                        sheet_data.freeze_row = frozen_row - 1;
                    }
                    if frozen_col > 1 {
                        sheet_data.freeze_col = frozen_col - 1;
                    }
                }
            }

            // Manual page breaks. Excel's id is the 0-based row the break sits
            // above, so id 9 means "break above row 10".
            for brk in sheet.get_row_breaks().get_break_list() {
                let id = *brk.get_id();
                if id > 0 && *brk.get_manual_page_break() {
                    sheet_data.row_breaks.push(id + 1);
                }
            }

            // Reading a file sets no user change. The flags drive a save that
            // patches the opened file, so a fresh read must start clean.
            sheet_data.structure_changed = false;
            sheet_data.format_changed = false;
            workbook.sheets.push(sheet_data);
        }

        if !workbook.sheets.is_empty() {
            // Colour rules live in the sheet XML and in `styles.xml`; read them
            // from the original bytes so they can be shown and written back.
            crate::io::color_rules::read_rules(bytes, &mut workbook.sheets);
            crate::io::filter::read_filter(bytes, &mut workbook.sheets);
            crate::io::validation::read_validations(bytes, &mut workbook.sheets);
            crate::io::comments::read_comments(bytes, &mut workbook.sheets);
            return Ok(workbook);
        }
    }

    Err("That file is not an .xlsx that Ledge can read.".to_string())
}

/// Fallback: read with calamine when umya cannot (older .xls and .ods files).
/// The web build has no calamine and no files, so this is desktop only.
#[cfg(all(not(target_arch = "wasm32"), not(feature = "no_calamine")))]
fn load_workbook_with_calamine(path: &str) -> Result<Workbook, String> {
    // The reader picks the format from the file itself: .xlsx, .xls, .xlsb or
    // .ods. This used to be fixed to the .xlsx reader, so the other three never
    // opened at all.
    let mut book =
        open_workbook_auto(path).map_err(|e| format!("Calamine read error: {}", e))?;
    let mut workbook = Workbook::new();
    workbook.sheets.clear();
    workbook.current_file_path = Some(path.to_string());

    let sheet_names = book.sheet_names().to_vec();
    for sheet_name in sheet_names {
        if let Ok(range) = book.worksheet_range(&sheet_name) {
            let mut sheet_data = SheetData::new(sheet_name);
            for (row_idx, row) in range.rows().enumerate() {
                for (col_idx, cell) in row.iter().enumerate() {
                    let raw_val = match cell {
                        Data::Int(i) => i.to_string(),
                        Data::Float(f) => f.to_string(),
                        Data::String(s) => s.clone(),
                        Data::Bool(b) => if *b { "TRUE".to_string() } else { "FALSE".to_string() },
                        Data::Error(e) => format!("#{:?}", e),
                        Data::Empty => String::new(),
                        Data::DateTime(dt) => dt.to_string(),
                        Data::DateTimeIso(s) => s.clone(),
                        Data::DurationIso(s) => s.clone(),
                    };

                    if !raw_val.is_empty() {
                        sheet_data.set_cell_value((row_idx + 1) as u32, (col_idx + 1) as u32, raw_val);
                    }
                }
            }
            // Reading a file sets no user change. The flags drive a save that
            // patches the opened file, so a fresh read must start clean.
            sheet_data.structure_changed = false;
            sheet_data.format_changed = false;
            workbook.sheets.push(sheet_data);
        }
    }

    if workbook.sheets.is_empty() {
        workbook.sheets.push(SheetData::new("Sheet1".to_string()));
    }

    Ok(workbook)
}

#[cfg(all(test, not(target_arch = "wasm32"), not(feature = "no_calamine")))]
mod tests {
    use super::*;
    use std::io::Write;

    /// Write a valid but minimal .ods, so the fallback reader is tested with a
    /// real file of another format. No Office install and no fixture file needed.
    fn write_ods(path: &std::path::Path) {
        let content = concat!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>",
            "<office:document-content ",
            "xmlns:office=\"urn:oasis:names:tc:opendocument:xmlns:office:1.0\" ",
            "xmlns:table=\"urn:oasis:names:tc:opendocument:xmlns:table:1.0\" ",
            "xmlns:text=\"urn:oasis:names:tc:opendocument:xmlns:text:1.0\" ",
            "office:version=\"1.2\"><office:body><office:spreadsheet>",
            "<table:table table:name=\"Sheet1\">",
            "<table:table-row>",
            "<table:table-cell office:value-type=\"string\"><text:p>Item</text:p></table:table-cell>",
            "<table:table-cell office:value-type=\"string\"><text:p>Cost</text:p></table:table-cell>",
            "</table:table-row>",
            "<table:table-row>",
            "<table:table-cell office:value-type=\"string\"><text:p>Coffee</text:p></table:table-cell>",
            "<table:table-cell office:value-type=\"float\" office:value=\"4.5\"><text:p>4.5</text:p></table:table-cell>",
            "</table:table-row>",
            "</table:table></office:spreadsheet></office:body></office:document-content>"
        );
        let manifest = concat!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>",
            "<manifest:manifest xmlns:manifest=\"urn:oasis:names:tc:opendocument:xmlns:manifest:1.0\" ",
            "manifest:version=\"1.2\">",
            "<manifest:file-entry manifest:full-path=\"/\" ",
            "manifest:media-type=\"application/vnd.oasis.opendocument.spreadsheet\"/>",
            "<manifest:file-entry manifest:full-path=\"content.xml\" manifest:media-type=\"text/xml\"/>",
            "</manifest:manifest>"
        );
        let file = std::fs::File::create(path).expect("temp file");
        let mut zip = zip::ZipWriter::new(file);
        let stored = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        zip.start_file("mimetype", stored).expect("mimetype");
        zip.write_all(b"application/vnd.oasis.opendocument.spreadsheet")
            .expect("mimetype body");
        let deflated = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        zip.start_file("content.xml", deflated).expect("content");
        zip.write_all(content.as_bytes()).expect("content body");
        zip.start_file("META-INF/manifest.xml", deflated).expect("manifest");
        zip.write_all(manifest.as_bytes()).expect("manifest body");
        zip.finish().expect("zip close");
    }

    #[test]
    fn an_ods_file_opens_by_its_values() {
        let path = std::env::temp_dir().join(format!("ledger-ods-test-{}.ods", std::process::id()));
        write_ods(&path);
        let opened = load_workbook_from_xlsx(path.to_string_lossy().as_ref()).expect("an .ods opens");
        let _ = std::fs::remove_file(&path);

        assert_eq!(opened.sheets[0].name, "Sheet1");
        assert_eq!(
            opened.sheets[0].get_cell(1, 1).expect("A1").raw_value,
            "Item",
            "text comes through"
        );
        assert_eq!(
            opened.sheets[0].get_cell(2, 2).expect("B2").raw_value,
            "4.5",
            "a number comes through"
        );
    }
}
