use umya_spreadsheet::*;
use umya_spreadsheet::structs::{HorizontalAlignmentValues, VerticalAlignmentValues};
use crate::model::cell::EvaluatedValue;
use crate::model::workbook::Workbook;
use crate::formula::lexer::index_to_col;

/// "#RRGGBB" / "RRGGBB" / "AARRGGBB" -> "FFRRGGBB" for the xlsx palette.
fn to_argb(color: &str) -> String {
    let hex = color.trim().trim_start_matches('#').to_uppercase();
    match hex.len() {
        8 => hex,
        6 => format!("FF{}", hex),
        _ => "FF000000".to_string(),
    }
}

pub fn save_workbook_to_xlsx(workbook: &Workbook, path: &str) -> Result<(), String> {
    let bytes = save_workbook_to_bytes(workbook)?;
    std::fs::write(path, bytes).map_err(|e| e.to_string())
}

/// The same workbook as .xlsx bytes. Used by the web build, which has no files.
pub fn save_workbook_to_bytes(workbook: &Workbook) -> Result<Vec<u8>, String> {
    let mut book = new_file();

    for (sheet_idx, sheet_data) in workbook.sheets.iter().enumerate() {
        let sheet = if sheet_idx == 0 {
            book.get_sheet_mut(&0).unwrap()
        } else {
            book.new_sheet(&sheet_data.name).unwrap()
        };
        // The first sheet starts with umya's own name, so a rename of the first
        // sheet never reached the file until this line existed.
        if sheet.get_name() != sheet_data.name {
            sheet.set_name(&sheet_data.name);
        }

        for (&(row, col), cell) in &sheet_data.cells {
            let col_str = index_to_col(col);
            let cell_ref = format!("{}{}", col_str, row);

            let umya_cell = sheet.get_cell_mut(cell_ref);
            if cell.raw_value.starts_with('=') {
                // The file format stores the formula without the leading "=".
                // Keeping it would add one more "=" on every save.
                umya_cell.set_formula(cell.raw_value.strip_prefix('=').unwrap_or(&cell.raw_value));
            } else {
                match &cell.evaluated_value {
                    EvaluatedValue::Number(n) => { umya_cell.set_value_number(*n); }
                    EvaluatedValue::Text(s) => { umya_cell.set_value_string(s); }
                    EvaluatedValue::Boolean(b) => { umya_cell.set_value_bool(*b); }
                    _ => { umya_cell.set_value_string(&cell.raw_value); }
                }
            }

            // Styling
            let style = umya_cell.get_style_mut();
            if cell.format.bold {
                style.get_font_mut().set_bold(true);
            }
            if cell.format.italic {
                style.get_font_mut().set_italic(true);
            }
            if cell.format.underline {
                style.get_font_mut().set_underline(structs::Font::UNDERLINE_SINGLE);
            }
            if let Some(size) = cell.format.font_size {
                style.get_font_mut().set_size(size as f64);
            }
            if let Some(ref color) = cell.format.font_color {
                style.get_font_mut().get_color_mut().set_argb(to_argb(color));
            }
            if let Some(ref color) = cell.format.bg_color {
                let argb = to_argb(color);
                style.get_fill_mut().get_pattern_fill_mut().get_background_color_mut().set_argb(argb);
            }
            if let Some(ref align) = cell.format.align {
                let value = match align.as_str() {
                    "left" => HorizontalAlignmentValues::Left,
                    "center" => HorizontalAlignmentValues::Center,
                    "right" => HorizontalAlignmentValues::Right,
                    _ => HorizontalAlignmentValues::General,
                };
                style.get_alignment_mut().set_horizontal(value);
            }
            if let Some(ref vertical) = cell.format.vertical_align {
                let value = match vertical.as_str() {
                    "top" => VerticalAlignmentValues::Top,
                    "middle" => VerticalAlignmentValues::Center,
                    "bottom" => VerticalAlignmentValues::Bottom,
                    _ => VerticalAlignmentValues::Bottom,
                };
                style.get_alignment_mut().set_vertical(value);
            }
            if cell.format.wrap_text {
                style.get_alignment_mut().set_wrap_text(true);
            }
            if let Some(rotation) = cell.format.text_rotation {
                let clamped = rotation.clamp(-90, 90);
                if clamped != 0 {
                    // Our -90..90 becomes Excel's 0..180 (91..180 mean "turn down").
                    let value = if clamped > 0 { clamped as u32 } else { (90 - clamped) as u32 };
                    style.get_alignment_mut().set_text_rotation(value);
                }
            }
            if let Some(ref code) = cell.format.number_format {
                let trimmed = code.trim();
                if !trimmed.is_empty() && !trimmed.eq_ignore_ascii_case("General") {
                    style.get_number_format_mut().set_format_code(trimmed.to_string());
                }
            }
        }

        // Column widths and row heights.
        for (&col, &px) in &sheet_data.col_widths {
            let chars = ((px - 5.0) / 7.0).max(1.0);
            sheet.get_column_dimension_mut(&index_to_col(col)).set_width(chars);
        }
        for (&row, &px) in &sheet_data.row_heights {
            sheet.get_row_dimension_mut(&row).set_height(px * 0.75);
        }

        // Manual page breaks, kept in the file so Excel prints the same pages.
        for &row in &sheet_data.row_breaks {
            if row < 2 {
                continue;
            }
            let mut brk = structs::Break::default();
            brk.set_id(row - 1);
            brk.set_max(16383);
            brk.set_manual_page_break(true);
            sheet.get_row_breaks_mut().add_break_list(brk);
        }

        // Merged cells.
        for &(r1, c1, r2, c2) in &sheet_data.merged {
            let range = format!("{}{}:{}{}", index_to_col(c1), r1, index_to_col(c2), r2);
            sheet.add_merge_cells(range);
        }

        // Frozen panes.
        if sheet_data.freeze_row > 0 || sheet_data.freeze_col > 0 {
            let mut coordinate = structs::Coordinate::default();
            coordinate.set_row_num(sheet_data.freeze_row + 1);
            coordinate.set_col_num(sheet_data.freeze_col + 1);

            let mut pane = structs::Pane::default();
            pane.set_top_left_cell(coordinate);
            pane.set_horizontal_split(sheet_data.freeze_col as f64);
            pane.set_vertical_split(sheet_data.freeze_row as f64);
            pane.set_state(structs::PaneStateValues::Frozen);

            let views = sheet.get_sheet_views_mut().get_sheet_view_list_mut();
            if views.is_empty() {
                views.push(structs::SheetView::default());
            }
            views[0].set_pane(pane);
        }
    }

    let mut out: Vec<u8> = Vec::new();
    writer::xlsx::write_writer(&book, &mut out).map_err(|e| e.to_string())?;
    // Colour rules go into the sheet XML and their styles into `styles.xml`.
    let out = crate::io::color_rules::write_rules(out, &workbook.sheets)?;
    // The filter and its rules go into the sheet XML too.
    let out = crate::io::filter::write_filter(out, &workbook.sheets)?;
    // Input checks go in at their schema place, after the colour rules.
    crate::io::validation::write_validations(out, &workbook.sheets)
}
