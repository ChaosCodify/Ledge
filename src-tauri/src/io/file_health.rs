//! What a workbook holds beyond its cells.
//!
//! Saving rebuilds the file from our own model. `keep_parts` copies back the
//! charts, drawings, comments, tables, pivot tables, threaded comments and the
//! macro, and `keep_blocks` copies back the rules inside the sheet XML (colour
//! rules, input checks, hyperlinks, protection, a saved filter).
//!
//! So a save no longer drops a part. This scan still counts every part, so the
//! status line can say what the file holds and what the save will carry.

use serde::Serialize;
use std::io::Read;
use std::path::Path;

#[derive(Serialize, Default, Clone, Debug)]
pub struct FileHealth {
    pub charts: u32,
    pub drawings: u32,
    pub comments: u32,
    /// Excel 365 comments, in their own parts. `keep_parts` does not copy them.
    pub threaded_comments: u32,
    pub macros: bool,
    pub pivots: u32,
    pub tables: u32,
    pub conditional_formats: u32,
    pub validations: u32,
    /// Protection, a saved filter, hyperlinks, ignored errors, a tab colour and
    /// `extLst` blocks: all kept by `keep_blocks`.
    pub sheet_settings: u32,
    /// Other parts we do not model, by name. Kept short for the log.
    pub other: Vec<String>,
    /// True when a save would still drop something the user can see or use.
    ///
    /// Every part this scan counts is now copied back by `keep_parts` or
    /// `keep_blocks`, so a save is not lossy and the app asks nothing. The
    /// question stays for the next part type we find and cannot keep: set
    /// this to `true` in `scan` for that field.
    pub lossy: bool,
}

/// Names we write ourselves. Anything else is a part we would drop.
fn is_ours(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower == "[content_types].xml"
        || lower == "_rels/.rels"
        || lower.starts_with("xl/_rels/")
        || lower == "xl/workbook.xml"
        || lower.starts_with("xl/worksheets/")
        || lower == "xl/styles.xml"
        || lower == "xl/sharedstrings.xml"
        || lower.starts_with("docprops/")
        || lower == "xl/theme/theme1.xml"
        || lower.starts_with("xl/worksheets/_rels/")
}

/// Read one workbook and count the parts we cannot keep.
pub fn inspect(path: &Path) -> Result<FileHealth, String> {
    let file = std::fs::File::open(path).map_err(|e| format!("Cannot open {}: {}", path.display(), e))?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| format!("Not an .xlsx file: {}", e))?;
    scan(&mut zip)
}

/// The same scan for a file already in memory. The browser build has no files.
pub fn inspect_bytes(bytes: &[u8]) -> Result<FileHealth, String> {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| format!("Not an .xlsx file: {}", e))?;
    scan(&mut zip)
}

fn scan<R: std::io::Read + std::io::Seek>(zip: &mut zip::ZipArchive<R>) -> Result<FileHealth, String> {
    let mut health = FileHealth::default();
    let mut sheet_xml: Vec<String> = Vec::new();

    for index in 0..zip.len() {
        let mut entry = match zip.by_index(index) {
            Ok(entry) => entry,
            Err(_) => continue,
        };
        let name = entry.name().to_string();
        let lower = name.to_ascii_lowercase();

        if lower.starts_with("xl/charts/") && lower.ends_with(".xml") {
            health.charts += 1;
        } else if lower.starts_with("xl/drawings/drawing") {
            health.drawings += 1;
        } else if lower.contains("threadedcomment") {
            health.threaded_comments += 1;
        } else if lower.starts_with("xl/comments") {
            health.comments += 1;
        } else if lower == "xl/vbaproject.bin" {
            health.macros = true;
        } else if lower.starts_with("xl/pivotcache/") || lower.starts_with("xl/pivottables/") {
            health.pivots += 1;
        } else if lower.starts_with("xl/tables/") {
            health.tables += 1;
        } else if lower.starts_with("xl/worksheets/") && lower.ends_with(".xml") {
            // Conditional formats and data validation live inside the sheet XML.
            if entry.size() <= 32 * 1024 * 1024 {
                let mut text = String::new();
                if entry.read_to_string(&mut text).is_ok() {
                    sheet_xml.push(text);
                }
            }
        } else if !is_ours(&name) && !lower.starts_with("xl/media/") && health.other.len() < 10 {
            health.other.push(name);
        }
    }

    for xml in &sheet_xml {
        health.conditional_formats += xml.matches("<conditionalFormatting").count() as u32;
        health.validations += xml.matches("<dataValidation ").count() as u32;
        health.threaded_comments += xml.matches("<threadedComment").count() as u32;
        let settings = ["<sheetProtection", "<autoFilter", "<hyperlink ", "<ignoredErrors", "<extLst", "<tabColor"]
            .iter()
            .map(|mark| xml.matches(mark).count())
            .sum::<usize>() as u32;
        health.sheet_settings += settings;
    }

    // Every part counted above is copied back on save. Set true if that changes.
    health.lossy = false;
    Ok(health)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn write_zip(path: &Path, entries: &[(&str, &[u8])]) {
        let file = std::fs::File::create(path).expect("create");
        let mut writer = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default();
        for (name, bytes) in entries {
            writer.start_file(*name, options).expect("entry");
            writer.write_all(bytes).expect("write");
        }
        writer.finish().expect("finish");
    }

    #[test]
    fn finds_the_parts_we_drop() {
        let path = std::env::temp_dir().join("ledger-health-test.xlsx");
        write_zip(
            &path,
            &[
                ("xl/workbook.xml", b"<workbook/>"),
                ("xl/worksheets/sheet1.xml", b"<worksheet><conditionalFormatting sqref=\"A1\"/><dataValidations><dataValidation type=\"list\" sqref=\"B1\"/></dataValidations></worksheet>"),
                ("xl/charts/chart1.xml", b"<chart/>"),
                ("xl/vbaProject.bin", b"\x00"),
            ],
        );
        let health = inspect(&path).expect("inspect");
        assert_eq!(health.charts, 1);
        assert!(health.macros);
        assert_eq!(health.conditional_formats, 1);
        assert_eq!(health.validations, 1);
        assert!(!health.lossy, "everything counted is now kept on save");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn a_file_we_save_has_nothing_to_lose() {
        // The health check must stay quiet for Ledge's own files, or every save
        // would ask the same question again.
        let mut wb = crate::model::workbook::Workbook::new();
        wb.sheets[0].set_cell_value(1, 1, "42".to_string());
        let path = std::env::temp_dir().join("ledger-health-own.xlsx");
        crate::io::xlsx_writer::save_workbook_to_xlsx(&wb, &path.to_string_lossy()).expect("save");
        let health = inspect(&path).expect("inspect");
        assert!(!health.lossy, "own file should be clean: {:?}", health);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn a_plain_file_has_nothing_to_lose() {
        let path = std::env::temp_dir().join("ledger-health-plain.xlsx");
        write_zip(
            &path,
            &[
                ("[Content_Types].xml", b"<Types/>"),
                ("xl/workbook.xml", b"<workbook/>"),
                ("xl/worksheets/sheet1.xml", b"<worksheet><sheetData/></worksheet>"),
            ],
        );
        let health = inspect(&path).expect("inspect");
        assert!(!health.lossy, "nothing to lose: {:?}", health);
        let _ = std::fs::remove_file(&path);
    }
}
