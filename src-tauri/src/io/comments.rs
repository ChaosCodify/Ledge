//! Cell comments (Excel notes) in the `.xlsx` file.
//!
//! Comments live in their own part, `xl/commentsN.xml`, with a VML shape sheet
//! `xl/drawings/vmlDrawingN.vml` that holds the note box. The sheet XML points
//! at the shape sheet with `<legacyDrawing r:id="..."/>`. A save that changes a
//! comment writes both parts from the model; an untouched sheet keeps the
//! file's own comment parts, like the other parts we do not edit.

use super::color_rules::{escape_xml, unescape_xml};
use super::keep_parts::{attr, read_zip, sheet_parts, text_of};
use crate::formula::lexer::{index_to_col, parse_cell_coord};
use crate::model::comment::Comment;
use crate::model::sheet::SheetData;

fn tag_end(xml: &str, from: usize) -> Option<usize> {
    xml[from..].find('>').map(|at| from + at)
}

fn authors_of(xml: &str) -> Vec<String> {
    let mut out = Vec::new();
    let start = xml.find("<authors>").map(|at| at + "<authors>".len()).unwrap_or(0);
    let end = xml.find("</authors>").unwrap_or(0);
    if end <= start {
        return out;
    }
    let block = &xml[start..end];
    let mut pos = 0usize;
    while let Some(found) = block[pos..].find("<author") {
        let at = pos + found;
        let Some(gt) = tag_end(block, at) else { break };
        let tag = &block[at..=gt];
        if tag.ends_with("/>") {
            out.push(String::new());
            pos = gt + 1;
            continue;
        }
        let Some(close) = block[gt..].find("</author>") else { break };
        out.push(unescape_xml(&block[gt + 1..gt + close]));
        pos = gt + close + "</author>".len();
    }
    out
}

fn comment_text(block: &str) -> String {
    let Some(start) = block.find("<text") else {
        return String::new();
    };
    let Some(gt) = tag_end(block, start) else { return String::new() };
    let Some(close) = block[gt..].find("</text>") else { return String::new() };
    let inner = &block[gt + 1..gt + close];
    let mut out = String::new();
    let mut pos = 0usize;
    while let Some(found) = inner[pos..].find("<t") {
        let at = pos + found;
        let next = inner[at + 2..].chars().next();
        if !matches!(next, Some('>') | Some(' ') | Some('/')) {
            pos = at + 2;
            continue;
        }
        let Some(gt) = tag_end(inner, at) else { break };
        if inner[at..=gt].ends_with("/>") {
            pos = gt + 1;
            continue;
        }
        let Some(close) = inner[gt..].find("</t>") else { break };
        out.push_str(&unescape_xml(&inner[gt + 1..gt + close]));
        pos = gt + close + "</t>".len();
    }
    if out.is_empty() {
        // A plain `<text>` with no runs.
        if !inner.contains("<t") {
            out = unescape_xml(&inner.replace("<r>", "").replace("</r>", ""));
        }
    }
    out
}

/// Every comment in one `commentsN.xml` part, in file order.
pub fn parse_comments(xml: &str) -> Vec<Comment> {
    let authors = authors_of(xml);
    let mut out = Vec::new();
    let mut pos = 0usize;
    while let Some(found) = xml[pos..].find("<comment ") {
        let at = pos + found;
        let Some(gt) = tag_end(xml, at) else { break };
        let tag = &xml[at..=gt];
        let Some(close) = xml[gt..].find("</comment>") else { break };
        let block = &xml[at..gt + close + "</comment>".len()];
        let reference = unescape_xml(attr(tag, "ref").unwrap_or(""));
        let author_id: usize = attr(tag, "authorId").and_then(|v| v.parse().ok()).unwrap_or(0);
        if let Some(coord) = parse_cell_coord(&reference) {
            let text = comment_text(block);
            out.push(Comment {
                row: coord.row,
                col: coord.col,
                text,
                author: authors.get(author_id).cloned().unwrap_or_default(),
            });
        }
        pos = gt + close + "</comment>".len();
    }
    out
}

/// Read the comments of every sheet from the opened workbook bytes.
pub fn read_comments(bytes: &[u8], sheets: &mut [SheetData]) {
    let Ok(map) = read_zip(bytes) else {
        return;
    };
    let parts = sheet_parts(&map);
    for sheet in sheets.iter_mut() {
        sheet.comments.clear();
        sheet.comments_changed = false;
        let Some((_, part)) = parts.iter().find(|(name, _)| name == &sheet.name) else {
            continue;
        };
        let Some(comments_path) = super::keep_parts::comments_part(&map, part) else {
            continue;
        };
        sheet.comments = parse_comments(&text_of(&map, &comments_path));
    }
}

fn author_of(comment: &Comment) -> &str {
    let trimmed = comment.author.trim();
    if trimmed.is_empty() {
        "Ledge"
    } else {
        trimmed
    }
}

/// The `xl/commentsN.xml` part for a set of comments.
pub fn comments_xml(comments: &[Comment]) -> String {
    let mut authors: Vec<String> = Vec::new();
    for comment in comments {
        let author = author_of(comment);
        if !authors.iter().any(|a| a == author) {
            authors.push(author.to_string());
        }
    }
    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<comments xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><authors>",
    );
    for author in &authors {
        xml.push_str(&format!("<author>{}</author>", escape_xml(author)));
    }
    xml.push_str("</authors><commentList>");
    for comment in comments {
        let id = authors.iter().position(|a| a == author_of(comment)).unwrap_or(0);
        xml.push_str(&format!(
            "<comment ref=\"{}{}\" authorId=\"{}\"><text><r><t xml:space=\"preserve\">{}</t></r></text></comment>",
            index_to_col(comment.col),
            comment.row,
            id,
            escape_xml(&comment.text)
        ));
    }
    xml.push_str("</commentList></comments>");
    xml
}

/// The `vmlDrawingN.vml` shape sheet for a set of comments.
pub fn vml_xml(comments: &[Comment]) -> String {
    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<xml xmlns:v=\"urn:schemas-microsoft-com:vml\" xmlns:o=\"urn:schemas-microsoft-com:office:office\" xmlns:x=\"urn:schemas-microsoft-com:office:excel\"><o:shapelayout v:ext=\"edit\"><o:idmap v:ext=\"edit\" data=\"1\"/></o:shapelayout><v:shapetype id=\"_x0000_t202\" coordsize=\"21600,21600\" o:spt=\"202\" path=\"m,l,21600r21600,l21600,xe\"><v:stroke joinstyle=\"miter\"/><v:path gradientshapeok=\"t\" o:connecttype=\"rect\"/></v:shapetype>",
    );
    for (i, comment) in comments.iter().enumerate() {
        let row = comment.row.saturating_sub(1);
        let col = comment.col.saturating_sub(1);
        xml.push_str(&format!(
            "<v:shape id=\"_x0000_s{}\" type=\"#_x0000_t202\" style='position:absolute;margin-left:59.25pt;margin-top:1.5pt;width:108pt;height:59.25pt;z-index:{};visibility:hidden' fillcolor=\"#ffffe1\" o:insetmode=\"auto\"><v:fill color2=\"#ffffe1\"/><v:shadow on=\"t\" color=\"black\" obscured=\"t\"/><v:path o:connecttype=\"none\"/><v:textbox style='mso-direction-alt:auto'><div style='text-align:left'></div></v:textbox><x:ClientData ObjectType=\"Note\"><x:MoveWithCells/><x:SizeWithCells/><x:Anchor>{}, 15, {}, 10, {}, 15, {}, 4</x:Anchor><x:AutoFill>False</x:AutoFill><x:Row>{}</x:Row><x:Column>{}</x:Column></x:ClientData></v:shape>",
            1025 + i,
            i + 1,
            col,
            row,
            col + 3,
            row + 4,
            row,
            col
        ));
    }
    xml.push_str("</xml>");
    xml
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::workbook::Workbook;

    #[test]
    fn parsing_keeps_authors_runs_and_entities() {
        let xml = "<?xml version=\"1.0\"?><comments xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><authors><author>Ann</author><author>Bob &amp; Co</author></authors><commentList><comment ref=\"B2\" authorId=\"1\"><text><r><rPr><b/></rPr><t>Hello </t></r><r><t>world &amp; more</t></r></text></comment><comment ref=\"A1\" authorId=\"0\"><text><t>Plain</t></text></comment></commentList></comments>";
        let got = parse_comments(xml);
        assert_eq!(got.len(), 2);
        assert_eq!((got[0].row, got[0].col), (2, 2));
        assert_eq!(got[0].text, "Hello world & more");
        assert_eq!(got[0].author, "Bob & Co");
        assert_eq!((got[1].row, got[1].col), (1, 1));
        assert_eq!(got[1].text, "Plain");
        assert_eq!(got[1].author, "Ann");
    }

    #[test]
    fn xml_and_vml_escape_and_point_at_the_cell() {
        let list = vec![Comment { row: 3, col: 2, text: "A < B & \"C\"".to_string(), author: "Ledge".to_string() }];
        let xml = comments_xml(&list);
        assert!(xml.contains("<author>Ledge</author>"), "{}", xml);
        assert!(xml.contains("<comment ref=\"B3\" authorId=\"0\">"), "{}", xml);
        assert!(xml.contains("A &lt; B &amp; &quot;C&quot;"), "{}", xml);
        let vml = vml_xml(&list);
        assert!(vml.contains("<x:Row>2</x:Row>"), "{}", vml);
        assert!(vml.contains("<x:Column>1</x:Column>"), "{}", vml);
        assert!(vml.contains("ObjectType=\"Note\""), "{}", vml);
    }

    #[test]
    fn a_new_comment_is_written_and_read_back() {
        let mut wb0 = Workbook::blank();
        wb0.sheets[0].set_cell_value(1, 1, "10".to_string());
        let plain = crate::io::xlsx_writer::save_workbook_to_bytes(&wb0).expect("save");
        let original = plain.clone();
        let mut wb = Workbook::blank();
        wb.sheets[0].set_cell_value(1, 1, "10".to_string());
        wb.sheets[0].set_comment(2, 2, "Check this & that", "Ledge");
        assert!(wb.sheets[0].comments_changed);
        let (merged, _) =
            crate::io::keep_parts::merge_with_sheets(&plain, &original, false, &[], &wb.sheets).expect("merge");
        let map = read_zip(&merged).expect("zip");
        let comments_path = map.keys().find(|k| k.starts_with("xl/comments")).cloned().expect("comments part");
        assert!(map.keys().any(|k| k.starts_with("xl/drawings/vmlDrawing") && k.ends_with(".vml")), "vml part");
        let sheet = map.keys().find(|k| k.starts_with("xl/worksheets/sheet") && k.ends_with(".xml")).unwrap();
        let sheet_xml = String::from_utf8_lossy(&map[sheet]).to_string();
        assert!(sheet_xml.contains("<legacyDrawing r:id="), "sheet points at the note: {}", sheet_xml);
        let rels = rels_text(&map, "xl/worksheets/sheet1.xml");
        assert!(rels.contains("/comments"), "rels has comments: {}", rels);
        assert!(rels.contains("/vmlDrawing"), "rels has vml: {}", rels);
        let ct = String::from_utf8_lossy(&map["[Content_Types].xml"]).to_string();
        assert!(ct.contains("spreadsheetml.comments+xml"), "content type: {}", ct);
        assert!(ct.contains("vmlDrawing"), "vml type: {}", ct);

        let reopened = crate::io::xlsx_reader::load_workbook_from_bytes(&merged, "x").expect("open");
        assert_eq!(reopened.sheets[0].comments.len(), 1);
        assert_eq!(reopened.sheets[0].comments[0].row, 2);
        assert_eq!(reopened.sheets[0].comments[0].col, 2);
        assert_eq!(reopened.sheets[0].comments[0].text, "Check this & that");
        assert_eq!(reopened.sheets[0].comments[0].author, "Ledge");
        assert!(!reopened.sheets[0].comments_changed, "a loaded file is not dirty");
        assert!(comments_path.starts_with("xl/comments"), "path");
    }

    fn rels_text(map: &std::collections::BTreeMap<String, Vec<u8>>, sheet: &str) -> String {
        let rels = sheet.replace("xl/worksheets/", "xl/worksheets/_rels/") + ".rels";
        String::from_utf8_lossy(&map[&rels]).to_string()
    }

    #[test]
    fn editing_and_removing_a_comment_updates_the_file() {
        let mut wb = Workbook::blank();
        let plain = crate::io::xlsx_writer::save_workbook_to_bytes(&wb).expect("save");
        wb.sheets[0].set_comment(2, 2, "First", "Ledge");
        let (merged, _) =
            crate::io::keep_parts::merge_with_sheets(&plain, &plain, false, &[], &wb.sheets).expect("merge");
        let map = read_zip(&merged).expect("zip");
        let comments_before = map.keys().filter(|k| k.starts_with("xl/comments")).count();
        assert_eq!(comments_before, 1, "one comments part");

        let mut wb2 = crate::io::xlsx_reader::load_workbook_from_bytes(&merged, "x").expect("open");
        let author = wb2.sheets[0].comment_at(2, 2).map(|c| c.author.clone()).unwrap_or_default();
        wb2.sheets[0].set_comment(2, 2, "Second", &author);
        let plain2 = crate::io::xlsx_writer::save_workbook_to_bytes(&wb2).expect("save");
        let (merged2, _) =
            crate::io::keep_parts::merge_with_sheets(&plain2, &merged, false, &[], &wb2.sheets).expect("merge2");
        let reopened = crate::io::xlsx_reader::load_workbook_from_bytes(&merged2, "x").expect("reopen");
        assert_eq!(reopened.sheets[0].comments.len(), 1);
        assert_eq!(reopened.sheets[0].comments[0].text, "Second");

        let mut wb3 = Workbook::blank();
        wb3.sheets = reopened.sheets.clone();
        wb3.sheets[0].set_comment(2, 2, "   ", "Ledge");
        assert!(wb3.sheets[0].comments.is_empty(), "blank text removes the comment");
        let plain3 = crate::io::xlsx_writer::save_workbook_to_bytes(&wb3).expect("save3");
        let (merged3, _) =
            crate::io::keep_parts::merge_with_sheets(&plain3, &merged2, false, &[], &wb3.sheets).expect("merge3");
        let map3 = read_zip(&merged3).expect("zip");
        assert_eq!(map3.keys().filter(|k| k.starts_with("xl/comments")).count(), 0, "comments part removed");
        assert_eq!(map3.keys().filter(|k| k.starts_with("xl/drawings/vmlDrawing")).count(), 0, "vml removed");
        let sheet_xml = String::from_utf8_lossy(&map3["xl/worksheets/sheet1.xml"]).to_string();
        assert!(!sheet_xml.contains("<legacyDrawing"), "no legacyDrawing: {}", sheet_xml);
        let reopened3 = crate::io::xlsx_reader::load_workbook_from_bytes(&merged3, "x").expect("reopen3");
        assert!(reopened3.sheets[0].comments.is_empty());
    }

    #[test]
    fn an_untouched_comment_is_kept_and_rows_move_it() {
        let mut wb = Workbook::blank();
        wb.sheets[0].set_cell_value(1, 1, "1".to_string());
        wb.sheets[0].set_comment(2, 1, "Note", "Ledge");
        let plain = crate::io::xlsx_writer::save_workbook_to_bytes(&wb).expect("save");
        let (merged, _) =
            crate::io::keep_parts::merge_with_sheets(&plain, &plain, false, &[], &wb.sheets).expect("merge");

        // A plain save with no comment change keeps the file's own comments part.
        let mut untouched = Workbook::blank();
        untouched.sheets[0].set_cell_value(1, 1, "1".to_string());
        untouched.sheets[0].comments_changed = false;
        let plain2 = crate::io::xlsx_writer::save_workbook_to_bytes(&untouched).expect("save2");
        let (merged2, kept) =
            crate::io::keep_parts::merge_with_sheets(&plain2, &merged, false, &[], &untouched.sheets).expect("merge2");
        assert_eq!(kept.comments, 1, "the comment part is carried whole");
        let reopened = crate::io::xlsx_reader::load_workbook_from_bytes(&merged2, "x").expect("open");
        assert_eq!(reopened.sheets[0].comments[0].text, "Note");

        // Inserting a row above moves the comment with its cell.
        let mut moved = Workbook::blank();
        moved.sheets = reopened.sheets.clone();
        moved.sheets[0].insert_rows(1, 2);
        assert_eq!(moved.sheets[0].comment_at(4, 1).map(|c| c.text.as_str()), Some("Note"));
        let plain3 = crate::io::xlsx_writer::save_workbook_to_bytes(&moved).expect("save3");
        let (merged3, _) =
            crate::io::keep_parts::merge_with_sheets(&plain3, &merged2, false, &[], &moved.sheets).expect("merge3");
        let reopened3 = crate::io::xlsx_reader::load_workbook_from_bytes(&merged3, "x").expect("open3");
        assert_eq!(reopened3.sheets[0].comments.len(), 1);
        assert_eq!((reopened3.sheets[0].comments[0].row, reopened3.sheets[0].comments[0].col), (4, 1));
    }

    #[test]
    fn sheet_moves_and_deletes_comments() {
        let mut sheet = SheetData::new("S".to_string());
        sheet.set_comment(2, 1, "a", "Ledge");
        sheet.set_comment(1, 2, "b", "Ledge");
        assert_eq!(sheet.comments.len(), 2);
        sheet.insert_cols(1, 1);
        assert_eq!(sheet.comment_at(2, 2).map(|c| c.text.as_str()), Some("a"));
        assert_eq!(sheet.comment_at(1, 3).map(|c| c.text.as_str()), Some("b"));
        sheet.delete_rows(2, 1);
        assert_eq!(sheet.comments.len(), 1);
        assert_eq!(sheet.comment_at(1, 3).map(|c| c.text.as_str()), Some("b"));
        sheet.set_comment(1, 3, "changed", "Ann");
        assert_eq!(sheet.comment_at(1, 3).map(|c| c.author.as_str()), Some("Ann"));
        sheet.set_comment(1, 3, "", "Ann");
        assert!(sheet.comments.is_empty());
        assert!(sheet.comments_changed);
    }
}
