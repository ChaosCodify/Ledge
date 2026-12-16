pub mod model;
pub mod formula;
pub mod io;
pub mod commands;

use model::workbook::AppState;
use formula::eval::FormulaEngine;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app_state = AppState::new();
    {
        let mut wb = app_state.workbook.lock().expect("workbook lock");
        FormulaEngine::new().evaluate_workbook(&mut wb);
    }

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(app_state)
        .invoke_handler(tauri::generate_handler![
            commands::get_workbook_info,
            commands::get_sheet_data,
            commands::set_cell_value,
            commands::edit_cells,
            commands::reorder_rows,
            commands::set_color_rules,
            commands::conditional_styles,
            commands::set_validations,
            commands::validation_marks,
            commands::validation_info,
            commands::validation_list,
            commands::set_comment,
            commands::set_filter,
            commands::clear_filter,
            commands::filter_values,
            commands::filter_hidden,
            commands::sort_range,
            commands::new_workbook,
            commands::rename_sheet,
            commands::delete_sheet,
            commands::move_sheet,
            commands::set_col_width,
            commands::set_row_height,
            commands::set_freeze_panes,
            commands::set_page_breaks,
            commands::cell_history,
            commands::version_snapshot,
            commands::version_list,
            commands::version_restore,
            commands::version_copy_out,
            commands::insert_rows,
            commands::delete_rows,
            commands::insert_cols,
            commands::delete_cols,
            commands::merge_cells,
            commands::unmerge_cells,
            commands::import_csv_file,
            commands::write_text_file,
            commands::open_path_external,
            commands::save_recovery,
            commands::recovery_info,
            commands::load_recovery,
            commands::clear_recovery,
            commands::undo,
            commands::redo,
            commands::open_xlsx_file,
            commands::save_xlsx_file,
            commands::switch_active_sheet,
            commands::create_new_sheet,
            commands::save_debug_log,
            commands::list_folder,
            commands::list_themes,
            commands::save_theme,
            commands::delete_theme,
            commands::themes_path,
            commands::read_text_file,
            commands::file_health,
            commands::read_file_data_url,
            commands::diff_workbooks
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
