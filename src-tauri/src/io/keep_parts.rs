//! Keep the parts of an opened workbook that Ledge does not edit.
//!
//! Saving rebuilds the whole file from our own model, so every part we do not
//! model would be dropped. This module keeps the original archive in memory, and
//! after a save copies back the parts the user can see or lose:
//!
//! * charts, the drawings that hold them, and their pictures
//! * cell comments, with the VML shape sheet that shows them
//! * Excel tables (the table part, with its filter state)
//! * a VBA project, when the target file is `.xlsm`
//!
//! The rules and settings that live inside the sheet XML (colour rules, input
//! checks, hyperlinks, sheet protection, a saved filter) are copied back by
//! `keep_blocks`, which is called from `merge_into_with` below.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::Read;
use std::sync::Mutex;

/// The archive the open workbook came from, so a save can copy parts back.
static ORIGINAL: Mutex<Option<Vec<u8>>> = Mutex::new(None);

/// Keep the bytes of the file the user opened. Call once per open.
pub fn remember(bytes: Vec<u8>) {
    if let Ok(mut slot) = ORIGINAL.lock() {
        *slot = Some(bytes);
    }
}

/// Drop the remembered file, for a new or closed workbook.
pub fn forget() {
    if let Ok(mut slot) = ORIGINAL.lock() {
        *slot = None;
    }
}

/// A copy of the archive the open workbook came from.
pub fn original() -> Option<Vec<u8>> {
    ORIGINAL.lock().ok().and_then(|slot| slot.clone())
}

/// What a save kept, for the log and for the status line.
#[derive(Default, Clone, Debug)]
pub struct Kept {
    pub charts: u32,
    pub drawings: u32,
    pub comments: u32,
    pub tables: u32,
    pub pivots: u32,
    pub threaded_comments: u32,
    /// Sheets saved by patching the opened file, so every byte we do not touch
    /// stays as it was.
    pub patched_sheets: u32,
    pub macros: bool,
    /// Blocks copied back inside the sheet XML, from `keep_blocks`.
    pub conditional_formats: u32,
    pub validations: u32,
    pub hyperlinks: u32,
    pub protected_sheet: bool,
    pub auto_filter: bool,
    pub tab_colour: bool,
    /// Plain words for those blocks, for the status line.
    pub blocks: String,
    /// Things we still had to drop, in plain words.
    pub notes: Vec<String>,
}

impl Kept {
    pub fn is_empty(&self) -> bool {
        self.charts == 0
            && self.drawings == 0
            && self.comments == 0
            && self.tables == 0
            && self.pivots == 0
            && self.threaded_comments == 0
            && self.patched_sheets == 0
            && !self.macros
            && self.conditional_formats == 0
            && self.validations == 0
            && self.hyperlinks == 0
            && !self.protected_sheet
            && !self.auto_filter
            && !self.tab_colour
    }

    pub fn describe(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        if !self.blocks.is_empty() {
            parts.push(self.blocks.clone());
        }
        let add = |n: u32, one: &str, many: &str, parts: &mut Vec<String>| {
            if n > 0 {
                parts.push(format!("{} {}", n, if n == 1 { one } else { many }));
            }
        };
        add(self.charts, "chart", "charts", &mut parts);
        add(self.comments, "comment", "comments", &mut parts);
        add(self.tables, "table", "tables", &mut parts);
        add(self.pivots, "pivot table", "pivot tables", &mut parts);
        add(self.patched_sheets, "sheet kept whole", "sheets kept whole", &mut parts);
        add(self.threaded_comments, "threaded comment", "threaded comments", &mut parts);
        if self.charts > 0 && self.drawings > self.charts {
            parts.push("a drawing".to_string());
        }
        if self.macros {
            parts.push("the macro".to_string());
        }
        parts.join(", ")
    }
}

/// Merge the parts we keep from `original` into the freshly saved `new_bytes`.
pub fn merge_into(new_bytes: &[u8], original: &[u8], target_is_xlsm: bool) -> Result<(Vec<u8>, Kept), String> {
    merge_into_with(new_bytes, original, target_is_xlsm, &[])
}

/// The same merge, plus the names of the sheets where a row or a column moved.
/// A moved range inside a kept rule gets a note, because its cells may be off.
pub fn merge_into_with(
    new_bytes: &[u8],
    original: &[u8],
    target_is_xlsm: bool,
    moved_sheets: &[String],
) -> Result<(Vec<u8>, Kept), String> {
    merge_with_sheets(new_bytes, original, target_is_xlsm, moved_sheets, &[])
}

/// The same merge, plus the model, so a sheet that only had cell edits can be
/// patched in place instead of rebuilt.
pub fn merge_with_sheets(
    new_bytes: &[u8],
    original: &[u8],
    target_is_xlsm: bool,
    moved_sheets: &[String],
    sheets: &[crate::model::sheet::SheetData],
) -> Result<(Vec<u8>, Kept), String> {
    let mut new = read_zip(new_bytes)?;
    let orig = read_zip(original)?;
    let orig_ct = text_of(&orig, "[Content_Types].xml");
    let new_sheets = sheet_parts(&new);
    let orig_sheets = sheet_parts(&orig);
    let mut kept = Kept::default();
    let mut carried: HashSet<String> = HashSet::new();
    let mut generated_parts: Vec<String> = Vec::new();
    let mut any_generated = false;
    let mut pivot_caches: Vec<String> = Vec::new();
    let mut renamed = false;

    // Keep the file's own sheets when every one of them can be patched. The
    // styles, the theme and the shared strings are one set, so a save either
    // keeps all of them or rebuilds all of them. The sheet's own style numbers
    // then still mean what they meant in the file the user opened.
    let mut plan: HashMap<String, (String, u32)> = HashMap::new();
    let mut patch_all = !sheets.is_empty()
        && !new_sheets.is_empty()
        && new_sheets.len() == orig_sheets.len()
        && orig.contains_key("xl/styles.xml");
    if patch_all {
        let strings = super::sheet_patch::shared_strings(&orig);
        for (name, _) in &new_sheets {
            let Some((_, orig_part)) = orig_sheets.iter().find(|(old_name, _)| old_name == name) else {
                patch_all = false;
                break;
            };
            let Some(sheet) = sheets.iter().find(|sheet| &sheet.name == name) else {
                patch_all = false;
                break;
            };
            if sheet.structure_changed || sheet.format_changed || sheet.rules_changed || sheet.filter_changed || sheet.validations_changed || sheet.comments_changed {
                patch_all = false;
                break;
            }
            let orig_xml = text_of(&orig, orig_part);
            match super::sheet_patch::patch_sheet(&orig_xml, &strings, sheet) {
                Some((patched_xml, patched)) => {
                    plan.insert(name.clone(), (patched_xml, patched.cells));
                }
                None => {
                    patch_all = false;
                    break;
                }
            }
        }
        if !patch_all {
            plan.clear();
        } else {
            // Every part a kept sheet points at must come from the same file.
            for part in ["xl/styles.xml", "xl/theme/theme1.xml", "xl/sharedStrings.xml"] {
                match orig.get(part) {
                    Some(bytes) => {
                        new.insert(part.to_string(), bytes.clone());
                    }
                    None => {
                        new.remove(part);
                    }
                }
            }
        }
    }

    for (index, (name, new_part)) in new_sheets.iter().enumerate() {
        let by_name = orig_sheets.iter().position(|(n, _)| n == name);
        // A renamed sheet keeps its place in the list. Use the place only when
        // the old name is gone, so a sheet moved next to it cannot take its
        // parts, and only when the sheet count is the same.
        let found = by_name.or_else(|| {
            if new_sheets.len() != orig_sheets.len() {
                return None;
            }
            let (old_name, _) = orig_sheets.get(index)?;
            if new_sheets.iter().any(|(n, _)| n == old_name) {
                return None;
            }
            Some(index)
        });
        let Some(position) = found else { continue };
        if by_name.is_none() {
            renamed = true;
        }
        let orig_part = orig_sheets[position].1.clone();

        // Blocks inside the sheet XML that our writer never writes: colour
        // rules, input checks, hyperlinks, protection, a saved filter, a tab
        // colour. Copied back at the schema place they belong.
        let orig_xml = text_of(&orig, &orig_part);
        let new_xml = text_of(&new, new_part);
        let moved = moved_sheets.iter().any(|moved_name| moved_name == name);
        let mut patched_this_sheet = false;
        {
            // The other road: keep the opened sheet and patch only the cells
            // that changed, so every byte we do not touch stays.
            if let Some((patched_xml, cells)) = plan.get(name) {
                new.insert(new_part.clone(), patched_xml.clone().into_bytes());
                patched_this_sheet = true;
                if *cells > 0 {
                    kept.patched_sheets += 1;
                }
            }
            if !patched_this_sheet {
                let (fixed, blocks) = super::keep_blocks::carry(&orig_xml, &new_xml, moved);
                if !blocks.is_empty() {
                    kept.conditional_formats += blocks.conditional_formats;
                    kept.validations += blocks.validations;
                    kept.hyperlinks += blocks.hyperlinks;
                    kept.protected_sheet |= blocks.protected_sheet;
                    kept.auto_filter |= blocks.auto_filter;
                    kept.tab_colour |= blocks.tab_colour;
                    let said = blocks.describe();
                    kept.blocks = if kept.blocks.is_empty() {
                        said
                    } else if said.is_empty() {
                        kept.blocks
                    } else {
                        format!("{}, {}", kept.blocks, said)
                    };
                    kept.notes.extend(blocks.notes);
                    new.insert(new_part.clone(), fixed.into_bytes());
                }
            }
        }

        // A kept sheet is the file's own XML, so it keeps its own
        // relationships: they already point at the parts copied below.
        if patched_this_sheet {
            if let Some(bytes) = orig.get(&rels_path_for(&orig_part)) {
                new.insert(rels_path_for(new_part), bytes.clone());
            }
        }

        // A changed comments list is written from the model. The file's own
        // comments part and note shapes are then not carried over.
        let comments_changed = !patched_this_sheet
            && sheets
                .iter()
                .find(|sheet| &sheet.name == name)
                .map(|sheet| sheet.comments_changed)
                .unwrap_or(false);

        let mut add_drawings: Vec<String> = Vec::new();
        let mut add_vml: Option<String> = None;
        let mut add_tables: Vec<String> = Vec::new();
        let mut add_comments: Vec<String> = Vec::new();
        let mut add_pivots: Vec<String> = Vec::new();
        let mut add_threaded: Vec<String> = Vec::new();

        for (_, ty, target) in relationships(&orig, &orig_part) {
            let path = resolve(&dir_of(&orig_part), &target);
            if ty.ends_with("/drawing") {
                add_drawings.push(path);
            } else if ty.ends_with("/vmlDrawing") {
                if !comments_changed {
                    add_vml = Some(path);
                }
            } else if ty.ends_with("/table") {
                add_tables.push(path);
            } else if ty.ends_with("/comments") {
                if !comments_changed {
                    add_comments.push(path);
                }
            } else if ty.ends_with("/pivotTable") {
                add_pivots.push(path);
            } else if ty.ends_with("/threadedComment") {
                add_threaded.push(path);
            }
        }

        if !patched_this_sheet
            && add_drawings.is_empty()
            && add_vml.is_none()
            && add_tables.is_empty()
            && add_comments.is_empty()
            && add_pivots.is_empty()
            && add_threaded.is_empty()
        {
            continue;
        }

        for path in add_comments.iter() {
            carry(path, &orig, &mut new, &mut kept, &mut carried, 0);
        }
        let mut drawing_parts: Vec<String> = Vec::new();
        for path in add_drawings {
            if orig.contains_key(&path) {
                carry(&path, &orig, &mut new, &mut kept, &mut carried, 0);
                drawing_parts.push(path);
            }
        }
        if let Some(vml) = &add_vml {
            carry(vml, &orig, &mut new, &mut kept, &mut carried, 0);
        }
        for path in add_tables.iter() {
            carry(path, &orig, &mut new, &mut kept, &mut carried, 0);
        }

        // Point the rebuilt sheet at the parts, with fresh relationship ids.
        let rels_path = rels_path_for(new_part);
        let mut rels_xml = text_of(&new, &rels_path);
        if rels_xml.is_empty() {
            rels_xml = String::from(
                "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"></Relationships>",
            );
        }
        let mut next = next_relationship_id(&rels_xml);
        let mut sheet_xml = text_of(&new, new_part);
        let mut inserts = String::new();
        // A threaded comment and a pivot table are found through the sheet
        // relationships only, so the rels file must be written even when the
        // sheet XML gets no new element.
        let mut rels_changed = false;

        for path in &drawing_parts {
            let rid = format!("rId{}", next);
            next += 1;
            inserts.push_str(&format!("<drawing r:id=\"{}\"/>", rid));
            rels_xml = push_relationship(&rels_xml, &rid, drawing_type(), &relative_target(new_part, path));
        }
        if let Some(vml) = &add_vml {
            let rid = format!("rId{}", next);
            next += 1;
            inserts.push_str(&format!("<legacyDrawing r:id=\"{}\"/>", rid));
            rels_xml = push_relationship(&rels_xml, &rid, vml_type(), &relative_target(new_part, vml));
        }
        if !add_tables.is_empty() {
            let mut parts_xml = String::new();
            for path in &add_tables {
                let rid = format!("rId{}", next);
                next += 1;
                parts_xml.push_str(&format!("<tablePart r:id=\"{}\"/>", rid));
                rels_xml = push_relationship(&rels_xml, &rid, table_type(), &relative_target(new_part, path));
            }
            inserts.push_str(&format!("<tableParts count=\"{}\">{}</tableParts>", add_tables.len(), parts_xml));
        }

        for path in &add_threaded {
            if !orig.contains_key(path) {
                continue;
            }
            carry(path, &orig, &mut new, &mut kept, &mut carried, 0);
            kept.threaded_comments += 1;
            let rid = format!("rId{}", next);
            next += 1;
            rels_xml = push_relationship(&rels_xml, &rid, threaded_type(), &relative_target(new_part, path));
            rels_changed = true;
        }
        for path in &add_pivots {
            if !orig.contains_key(path) {
                continue;
            }
            carry(path, &orig, &mut new, &mut kept, &mut carried, 0);
            kept.pivots += 1;
            let rid = format!("rId{}", next);
            next += 1;
            rels_xml = push_relationship(&rels_xml, &rid, pivot_type(), &relative_target(new_part, path));
            rels_changed = true;
            // The workbook lists the cache, not the sheet, so remember it.
            for (_, child_ty, child_target) in relationships(&orig, path) {
                if child_ty.ends_with("/pivotCacheDefinition") {
                    let cache = resolve(&dir_of(path), &child_target);
                    if !pivot_caches.contains(&cache) {
                        pivot_caches.push(cache);
                    }
                }
            }
        }

        if !patched_this_sheet && (!inserts.is_empty() || rels_changed) {
            // `r:id` needs the r prefix on the worksheet root.
            sheet_xml = ensure_r_namespace(&sheet_xml);
            if !inserts.is_empty() {
                sheet_xml = insert_before_close(&sheet_xml, "worksheet", &inserts);
            }
            new.insert(new_part.clone(), sheet_xml.into_bytes());
            new.insert(rels_path, rels_xml.into_bytes());
        }
    }

    // Comments are written from the model for every changed sheet, including a
    // new sheet that has no part in the opened file.
    for (name, new_part) in &new_sheets {
        let Some(sheet) = sheets.iter().find(|sheet| &sheet.name == name) else { continue };
        if !sheet.comments_changed || sheet.comments.is_empty() {
            continue;
        }
        let mut n = 1u32;
        let (comments_path, vml_path) = loop {
            let c = format!("xl/comments{}.xml", n);
            let v = format!("xl/drawings/vmlDrawing{}.vml", n);
            if !new.contains_key(&c) && !new.contains_key(&v) && !orig.contains_key(&c) && !orig.contains_key(&v) {
                break (c, v);
            }
            n += 1;
        };
        new.insert(comments_path.clone(), super::comments::comments_xml(&sheet.comments).into_bytes());
        new.insert(vml_path.clone(), super::comments::vml_xml(&sheet.comments).into_bytes());
        generated_parts.push(comments_path.clone());
        generated_parts.push(vml_path.clone());
        let rels_path = rels_path_for(new_part);
        let mut rels_xml = text_of(&new, &rels_path);
        if rels_xml.is_empty() {
            rels_xml = String::from(
                "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"></Relationships>",
            );
        }
        let mut next = next_relationship_id(&rels_xml);
        let rid = format!("rId{}", next);
        next += 1;
        rels_xml = push_relationship(&rels_xml, &rid, comments_type(), &relative_target(new_part, &comments_path));
        let vid = format!("rId{}", next);
        rels_xml = push_relationship(&rels_xml, &vid, vml_type(), &relative_target(new_part, &vml_path));
        new.insert(rels_path, rels_xml.into_bytes());
        let mut sheet_xml = text_of(&new, new_part);
        sheet_xml = ensure_r_namespace(&sheet_xml);
        sheet_xml = insert_before_close(&sheet_xml, "worksheet", &format!("<legacyDrawing r:id=\"{}\"/>", vid));
        new.insert(new_part.clone(), sheet_xml.into_bytes());
        any_generated = true;
    }

    // A pivot table also needs its cache listed in the workbook, or Excel finds
    // an orphan part and drops the pivot.
    if !pivot_caches.is_empty() {
        let mut wb_rels = text_of(&new, "xl/_rels/workbook.xml.rels");
        let mut cache_id = 1usize;
        let mut entries = String::new();
        for path in &pivot_caches {
            if !new.contains_key(path) {
                continue;
            }
            let rid = format!("rId{}", next_relationship_id(&wb_rels));
            entries.push_str(&format!("<pivotCache cacheId=\"{}\" r:id=\"{}\"/>", cache_id, rid));
            cache_id += 1;
            wb_rels = push_relationship(&wb_rels, &rid, pivot_cache_type(), &relative_target("xl/workbook.xml", path));
        }
        if !entries.is_empty() {
            let mut wb_xml = text_of(&new, "xl/workbook.xml");
            wb_xml = ensure_r_declaration(&wb_xml, "workbook");
            let block = format!("<pivotCaches>{}</pivotCaches>", entries);
            wb_xml = match wb_xml.find("<calcPr") {
                Some(at) => format!("{}{}{}", &wb_xml[..at], block, &wb_xml[at..]),
                None => insert_before_close(&wb_xml, "workbook", &block),
            };
            new.insert("xl/workbook.xml".to_string(), wb_xml.into_bytes());
            new.insert("xl/_rels/workbook.xml.rels".to_string(), wb_rels.into_bytes());
        }
    }

    if renamed && !carried.is_empty() {
        kept.notes
            .push("the parts kept under a new sheet name; a chart may need its data range picked again".to_string());
    }

    // A macro only makes sense in a macro-enabled file.
    if orig.contains_key("xl/vbaProject.bin") {
        if target_is_xlsm {
            if let Some(bytes) = orig.get("xl/vbaProject.bin") {
                new.insert("xl/vbaProject.bin".to_string(), bytes.clone());
                kept.macros = true;
            }
        } else {
            kept.notes.push("the macro needs Save as .xlsm".to_string());
        }
    }

    // Content types for every part we added.
    let mut ct = text_of(&new, "[Content_Types].xml");
    for part in carried.iter().chain(generated_parts.iter()) {
        ct = ensure_content_type(&ct, part, &orig_ct);
    }
    if kept.macros {
        ct = ensure_default(&mut ct, "bin", "application/vnd.ms-office.vbaProject");
        ct = ct.replace(
            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml",
            "application/vnd.ms-excel.sheet.macroEnabled.main+xml",
        );
    }
    new.insert("[Content_Types].xml".to_string(), ct.into_bytes());

    if kept.is_empty() && !any_generated {
        // Nothing to copy: hand back the file we just wrote, unchanged, so a
        // plain workbook saves as fast as before Phase 12.
        return Ok((new_bytes.to_vec(), kept));
    }

    let out = write_zip(&new)?;
    Ok((out, kept))
}

/// Parts that were carried over, for the file-health report.
pub fn remember_after_merge(bytes: Vec<u8>) {
    remember(bytes);
}

// ---------------------------------------------------------------- zip helpers

pub(crate) fn read_zip(bytes: &[u8]) -> Result<BTreeMap<String, Vec<u8>>, String> {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| format!("Not an .xlsx file: {}", e))?;
    let mut map = BTreeMap::new();
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).map_err(|e| e.to_string())?;
        if entry.is_dir() {
            continue;
        }
        let name = entry.name().to_string();
        let mut data = Vec::with_capacity(entry.size() as usize);
        entry.read_to_end(&mut data).map_err(|e| e.to_string())?;
        map.insert(name, data);
    }
    Ok(map)
}

pub(crate) fn write_zip(map: &BTreeMap<String, Vec<u8>>) -> Result<Vec<u8>, String> {
    let mut cursor = std::io::Cursor::new(Vec::new());
    {
        use std::io::Write;
        let mut writer = zip::ZipWriter::new(&mut cursor);
        let deflated = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        let stored = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        for (name, data) in map {
            // Pictures and a macro are already packed; squeezing them again only
            // costs time on a slow PC.
            let options = if is_packed(name) { stored } else { deflated };
            writer.start_file(name.as_str(), options).map_err(|e| e.to_string())?;
            writer.write_all(data).map_err(|e| e.to_string())?;
        }
        writer.finish().map_err(|e| e.to_string())?;
    }
    Ok(cursor.into_inner())
}

/// A part that is already compressed, so deflate cannot make it smaller.
fn is_packed(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    [".png", ".jpg", ".jpeg", ".gif", ".webp", ".emf", ".wmf", ".bin"]
        .iter()
        .any(|extension| lower.ends_with(extension))
}

// ---------------------------------------------------------------- xml helpers

pub(crate) fn text_of(map: &BTreeMap<String, Vec<u8>>, path: &str) -> String {
    map.get(path).map(|b| String::from_utf8_lossy(b).to_string()).unwrap_or_default()
}

pub(crate) fn attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let needle = format!("{}=\"", name);
    let mut from = 0usize;
    loop {
        let at = tag[from..].find(&needle)? + from;
        // `Id="` must not match inside `sheetId="`.
        let boundary = at == 0 || tag.as_bytes()[at - 1] == b' ';
        if boundary {
            let start = at + needle.len();
            let rest = &tag[start..];
            let end = rest.find('"')?;
            return Some(&rest[..end]);
        }
        from = at + 1;
    }
}

/// The `r` prefix is needed by `r:id`; add it when the sheet does not have it.
fn ensure_r_namespace(xml: &str) -> String {
    ensure_r_declaration(xml, "worksheet")
}

fn ensure_r_declaration(xml: &str, root: &str) -> String {
    if xml.contains("xmlns:r=") {
        return xml.to_string();
    }
    let open_tag = format!("<{}", root);
    let Some(start) = xml.find(&open_tag) else {
        return xml.to_string();
    };
    let Some(found) = xml[start..].find('>') else {
        return xml.to_string();
    };
    let mut at = start + found;
    // A self-closing root ends with `/>`, so the name goes before the slash.
    if xml.as_bytes().get(at.wrapping_sub(1)) == Some(&b'/') {
        at -= 1;
    }
    let mut out = String::with_capacity(xml.len() + 80);
    out.push_str(&xml[..at]);
    out.push_str(" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"");
    out.push_str(&xml[at..]);
    out
}

fn tags<'a>(xml: &'a str, open: &str) -> Vec<&'a str> {
    let mut out = Vec::new();
    let mut pos = 0usize;
    while let Some(found) = xml[pos..].find(open) {
        let start = pos + found + open.len();
        let Some(end) = xml[start..].find('>') else { break };
        out.push(&xml[start..start + end]);
        pos = start + end;
    }
    out
}

fn dir_of(part: &str) -> String {
    part.rsplit_once('/').map(|(dir, _)| dir.to_string()).unwrap_or_default()
}

fn file_name(part: &str) -> &str {
    part.rsplit_once('/').map(|(_, name)| name).unwrap_or(part)
}

fn rels_path_for(part: &str) -> String {
    format!("{}/_rels/{}.rels", dir_of(part), file_name(part))
}

fn resolve(base_dir: &str, target: &str) -> String {
    if let Some(rest) = target.strip_prefix('/') {
        return rest.to_string();
    }
    let mut stack: Vec<String> = base_dir.split('/').filter(|s| !s.is_empty()).map(|s| s.to_string()).collect();
    for segment in target.split('/') {
        match segment {
            ".." => {
                stack.pop();
            }
            "." => {}
            other => stack.push(other.to_string()),
        }
    }
    stack.join("/")
}

fn relative_target(from_part: &str, to_part: &str) -> String {
    let from_dir = dir_of(from_part);
    let from: Vec<&str> = from_dir.split('/').filter(|s| !s.is_empty()).collect();
    let to: Vec<&str> = to_part.split('/').filter(|s| !s.is_empty()).collect();
    let mut common = 0;
    while common < from.len() && common + 1 < to.len() && from[common] == to[common] {
        common += 1;
    }
    let mut out = String::new();
    for _ in common..from.len() {
        out.push_str("../");
    }
    out.push_str(&to[common..].join("/"));
    out
}

// -------------------------------------------------------------- opc helpers

fn drawing_type() -> &'static str {
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/drawing"
}

fn vml_type() -> &'static str {
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/vmlDrawing"
}

fn comments_type() -> &'static str {
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/comments"
}

fn table_type() -> &'static str {
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/table"
}

fn pivot_type() -> &'static str {
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/pivotTable"
}

fn pivot_cache_type() -> &'static str {
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/pivotCacheDefinition"
}

fn threaded_type() -> &'static str {
    "http://schemas.microsoft.com/office/2017/10/relationships/threadedComment"
}

fn relationships(map: &BTreeMap<String, Vec<u8>>, part: &str) -> Vec<(String, String, String)> {
    let xml = text_of(map, &rels_path_for(part));
    tags(&xml, "<Relationship ")
        .into_iter()
        .filter_map(|tag| Some((attr(tag, "Id")?.to_string(), attr(tag, "Type")?.to_string(), attr(tag, "Target")?.to_string())))
        .collect()
}

fn next_relationship_id(rels_xml: &str) -> u32 {
    let highest = tags(rels_xml, "<Relationship ")
        .into_iter()
        .filter_map(|tag| attr(tag, "Id"))
        .filter_map(|id| id.strip_prefix("rId"))
        .filter_map(|n| n.parse::<u32>().ok())
        .max()
        .unwrap_or(0);
    highest + 1
}

fn push_relationship(rels_xml: &str, id: &str, kind: &str, target: &str) -> String {
    let entry = format!("<Relationship Id=\"{}\" Type=\"{}\" Target=\"{}\"/>", id, kind, target);
    insert_before_close(rels_xml, "Relationships", &entry)
}

/// The content-type list must hold every `Default` before the first `Override`.
fn insert_after_open(xml: &str, element: &str, insert: &str) -> String {
    let open = format!("<{}", element);
    let Some(start) = xml.find(&open) else {
        return format!("{}{}", xml, insert);
    };
    let Some(found) = xml[start..].find('>') else {
        return format!("{}{}", xml, insert);
    };
    let at = start + found + 1;
    format!("{}{}{}", &xml[..at], insert, &xml[at..])
}

fn insert_before_close(xml: &str, element: &str, insert: &str) -> String {
    let close = format!("</{}>", element);
    match xml.rfind(&close) {
        Some(at) => format!("{}{}{}", &xml[..at], insert, &xml[at..]),
        None => format!("{}{}", xml, insert),
    }
}

/// The comments part of one sheet, when the sheet has one.
pub(crate) fn comments_part(map: &BTreeMap<String, Vec<u8>>, sheet_part: &str) -> Option<String> {
    for (_, ty, target) in relationships(map, sheet_part) {
        if ty.ends_with("/comments") {
            return Some(resolve(&dir_of(sheet_part), &target));
        }
    }
    None
}

/// The sheet name and part path of every sheet, in workbook order.
pub(crate) fn sheet_parts(map: &BTreeMap<String, Vec<u8>>) -> Vec<(String, String)> {
    let workbook = text_of(map, "xl/workbook.xml");
    if workbook.is_empty() {
        return Vec::new();
    }
    let rels = relationships(map, "xl/workbook.xml");
    let mut out = Vec::new();
    for tag in tags(&workbook, "<sheet ") {
        let name = attr(tag, "name").unwrap_or("").to_string();
        let Some(id) = attr(tag, "r:id") else { continue };
        let Some((_, ty, target)) = rels.iter().find(|(rid, _, _)| rid == id) else { continue };
        if !ty.ends_with("/worksheet") {
            continue;
        }
        out.push((name, resolve("xl", target)));
    }
    out
}

fn count_part(path: &str, kept: &mut Kept) {
    let lower = path.to_ascii_lowercase();
    if lower.starts_with("xl/charts/") && lower.ends_with(".xml") {
        kept.charts += 1;
    } else if lower.starts_with("xl/drawings/") && lower.ends_with(".xml") {
        kept.drawings += 1;
    } else if lower.starts_with("xl/comments") {
        kept.comments += 1;
    } else if lower.starts_with("xl/tables/") {
        kept.tables += 1;
    }
}

/// Copy one part, its relationship file and everything that file points at.
fn carry(
    path: &str,
    orig: &BTreeMap<String, Vec<u8>>,
    new: &mut BTreeMap<String, Vec<u8>>,
    kept: &mut Kept,
    carried: &mut HashSet<String>,
    depth: u8,
) {
    if depth > 4 || carried.contains(path) {
        return;
    }
    let Some(bytes) = orig.get(path) else { return };
    carried.insert(path.to_string());
    count_part(path, kept);
    new.insert(path.to_string(), bytes.clone());

    let rels_path = rels_path_for(path);
    if let Some(rels_bytes) = orig.get(&rels_path) {
        new.insert(rels_path, rels_bytes.clone());
        for (_, _, target) in relationships(orig, path) {
            let child = resolve(&dir_of(path), &target);
            carry(&child, orig, new, kept, carried, depth + 1);
        }
    }
}

fn guess_content_type(part: &str) -> Option<&'static str> {
    let lower = part.to_ascii_lowercase();
    if lower.starts_with("xl/pivotcache/pivotcachedefinition") && lower.ends_with(".xml") {
        Some("application/vnd.openxmlformats-officedocument.spreadsheetml.pivotCacheDefinition+xml")
    } else if lower.starts_with("xl/pivotcache/pivotcacherecords") && lower.ends_with(".xml") {
        Some("application/vnd.openxmlformats-officedocument.spreadsheetml.pivotCacheRecords+xml")
    } else if lower.starts_with("xl/pivottables/") && lower.ends_with(".xml") {
        Some("application/vnd.openxmlformats-officedocument.spreadsheetml.pivotTable+xml")
    } else if lower.starts_with("xl/threadedcomments/") && lower.ends_with(".xml") {
        Some("application/vnd.ms-excel.threadedcomments+xml")
    } else if lower.starts_with("xl/persons/") && lower.ends_with(".xml") {
        Some("application/vnd.ms-excel.person+xml")
    } else if lower.starts_with("xl/charts/") && lower.ends_with(".xml") {
        Some("application/vnd.openxmlformats-officedocument.drawingml.chart+xml")
    } else if lower.starts_with("xl/drawings/") && lower.ends_with(".xml") {
        Some("application/vnd.openxmlformats-officedocument.drawing+xml")
    } else if lower.starts_with("xl/comments") && lower.ends_with(".xml") {
        Some("application/vnd.openxmlformats-officedocument.spreadsheetml.comments+xml")
    } else if lower.starts_with("xl/tables/") && lower.ends_with(".xml") {
        Some("application/vnd.openxmlformats-officedocument.spreadsheetml.table+xml")
    } else {
        None
    }
}

fn default_type_for(extension: &str) -> Option<&'static str> {
    match extension.to_ascii_lowercase().as_str() {
        "vml" => Some("application/vnd.openxmlformats-officedocument.vmlDrawing"),
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "gif" => Some("image/gif"),
        "bmp" => Some("image/bmp"),
        "emf" => Some("image/x-emf"),
        "wmf" => Some("image/x-wmf"),
        "svg" => Some("image/svg+xml"),
        "bin" => Some("application/vnd.ms-office.vbaProject"),
        _ => None,
    }
}

fn ensure_default(ct: &str, extension: &str, kind: &str) -> String {
    let has = tags(ct, "<Default ")
        .into_iter()
        .any(|tag| attr(tag, "Extension").map(|e| e.eq_ignore_ascii_case(extension)) == Some(true));
    if has {
        return ct.to_string();
    }
    insert_after_open(
        ct,
        "Types",
        &format!("<Default Extension=\"{}\" ContentType=\"{}\"/>", extension, kind),
    )
}

/// Make sure a part has a content type: the original one when we have it,
/// otherwise a default for its extension, otherwise a known override.
fn ensure_content_type(ct: &str, part: &str, orig_ct: &str) -> String {
    let extension = part.rsplit_once('.').map(|(_, ext)| ext.to_string()).unwrap_or_default();
    let part_name = format!("/{}", part);

    let original = tags(orig_ct, "<Override ")
        .into_iter()
        .find(|tag| attr(tag, "PartName") == Some(part_name.as_str()))
        .and_then(|tag| attr(tag, "ContentType"))
        .map(|s| s.to_string());

    if let Some(kind) = original {
        let has = tags(ct, "<Override ")
            .into_iter()
            .any(|tag| attr(tag, "PartName") == Some(part_name.as_str()));
        if has {
            return ct.to_string();
        }
        return insert_before_close(
            ct,
            "Types",
            &format!("<Override PartName=\"{}\" ContentType=\"{}\"/>", part_name, kind),
        );
    }

    if let Some(kind) = default_type_for(&extension) {
        return ensure_default(ct, &extension, kind);
    }
    if let Some(kind) = guess_content_type(part) {
        let has = tags(ct, "<Override ")
            .into_iter()
            .any(|tag| attr(tag, "PartName") == Some(part_name.as_str()));
        if !has {
            return insert_before_close(
                ct,
                "Types",
                &format!("<Override PartName=\"{}\" ContentType=\"{}\"/>", part_name, kind),
            );
        }
    }
    ct.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    /// A small but valid xlsx skeleton, with the extra parts a given test needs.
    fn build_zip(entries: &[(&str, &str)]) -> Vec<u8> {
        let mut cursor = std::io::Cursor::new(Vec::new());
        {
            let mut writer = zip::ZipWriter::new(&mut cursor);
            let options = zip::write::SimpleFileOptions::default();
            for (name, body) in entries {
                writer.start_file(*name, options).expect("entry");
                writer.write_all(body.as_bytes()).expect("write");
            }
            writer.finish().expect("finish");
        }
        cursor.into_inner()
    }

    fn base_entries() -> Vec<(&'static str, &'static str)> {
        vec![
            (
                "[Content_Types].xml",
                "<?xml version=\"1.0\"?><Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"xml\" ContentType=\"application/xml\"/><Override PartName=\"/xl/workbook.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml\"/><Override PartName=\"/xl/worksheets/sheet1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml\"/></Types>",
            ),
            (
                "xl/workbook.xml",
                "<?xml version=\"1.0\"?><workbook xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"><sheets><sheet name=\"Sheet1\" sheetId=\"1\" r:id=\"rId1\"/></sheets></workbook>",
            ),
            (
                "xl/_rels/workbook.xml.rels",
                "<?xml version=\"1.0\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet\" Target=\"worksheets/sheet1.xml\"/></Relationships>",
            ),
            (
                "xl/worksheets/sheet1.xml",
                "<?xml version=\"1.0\"?><worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"><sheetData/></worksheet>",
            ),
        ]
    }

    fn saved_bytes() -> Vec<u8> {
        let mut wb = crate::model::workbook::Workbook::new();
        wb.sheets[0].set_cell_value(1, 1, "42".to_string());
        crate::io::xlsx_writer::save_workbook_to_bytes(&wb).expect("save")
    }

    fn entries_of(bytes: &[u8]) -> BTreeMap<String, Vec<u8>> {
        read_zip(bytes).expect("read zip")
    }

    #[test]
    fn a_chart_and_its_drawing_survive_a_save() {
        let mut entries = base_entries();
        entries.push((
            "xl/worksheets/_rels/sheet1.xml.rels",
            "<?xml version=\"1.0\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/drawing\" Target=\"../drawings/drawing1.xml\"/></Relationships>",
        ));
        entries.push((
            "xl/drawings/drawing1.xml",
            "<?xml version=\"1.0\"?><xdr:wsDr xmlns:xdr=\"http://schemas.openxmlformats.org/drawingml/2006/spreadsheetDrawing\"><xdr:graphicFrame><xdr:graphicFrame><c:chart xmlns:c=\"x\" r:id=\"rId1\"/></xdr:graphicFrame></xdr:graphicFrame></xdr:wsDr>",
        ));
        entries.push((
            "xl/drawings/_rels/drawing1.xml.rels",
            "<?xml version=\"1.0\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/chart\" Target=\"../charts/chart1.xml\"/></Relationships>",
        ));
        entries.push(("xl/charts/chart1.xml", "<?xml version=\"1.0\"?><c:chartSpace/>"));
        let original = build_zip(&entries);

        let (merged, kept) = merge_into(&saved_bytes(), &original, false).expect("merge");
        let out = entries_of(&merged);

        assert_eq!(kept.charts, 1, "one chart kept");
        assert_eq!(kept.drawings, 1, "one drawing kept");
        assert!(out.contains_key("xl/charts/chart1.xml"), "chart part in the saved file");
        assert!(out.contains_key("xl/drawings/drawing1.xml"), "drawing part in the saved file");
        assert!(out.contains_key("xl/drawings/_rels/drawing1.xml.rels"), "drawing rels kept");

        let sheet = String::from_utf8_lossy(&out["xl/worksheets/sheet1.xml"]).to_string();
        assert!(sheet.contains("<drawing r:id="), "sheet points at the drawing: {}", sheet);
        let rels = String::from_utf8_lossy(&out["xl/worksheets/_rels/sheet1.xml.rels"]).to_string();
        assert!(rels.contains("drawings/drawing1.xml"), "sheet rels point at the drawing: {}", rels);
        let ct = String::from_utf8_lossy(&out["[Content_Types].xml"]).to_string();
        assert!(ct.contains("/xl/charts/chart1.xml"), "chart content type added: {}", ct);
        assert!(ct.contains("/xl/drawings/drawing1.xml"), "drawing content type added: {}", ct);

        // The result must still open as a workbook.
        crate::io::xlsx_reader::load_workbook_from_bytes(&merged, "merged").expect("merged file opens");
    }

    #[test]
    fn comments_and_tables_survive_a_save() {
        let mut entries = base_entries();
        entries.push((
            "xl/worksheets/_rels/sheet1.xml.rels",
            "<?xml version=\"1.0\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/comments\" Target=\"../comments1.xml\"/><Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/vmlDrawing\" Target=\"../drawings/vmlDrawing1.vml\"/><Relationship Id=\"rId3\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/table\" Target=\"../tables/table1.xml\"/></Relationships>",
        ));
        entries.push(("xl/comments1.xml", "<?xml version=\"1.0\"?><comments/>"));
        entries.push(("xl/drawings/vmlDrawing1.vml", "<xml/>"));
        entries.push(("xl/tables/table1.xml", "<?xml version=\"1.0\"?><table id=\"1\"/>"));
        let original = build_zip(&entries);

        let (merged, kept) = merge_into(&saved_bytes(), &original, false).expect("merge");
        let out = entries_of(&merged);

        assert_eq!(kept.comments, 1);
        assert_eq!(kept.tables, 1);
        let sheet = String::from_utf8_lossy(&out["xl/worksheets/sheet1.xml"]).to_string();
        assert!(sheet.contains("<legacyDrawing r:id="), "sheet shows comments: {}", sheet);
        assert!(sheet.contains("<tableParts count=\"1\">"), "sheet has the table: {}", sheet);
        assert!(out.contains_key("xl/tables/table1.xml"));
        assert!(out.contains_key("xl/comments1.xml"));

        let ct = String::from_utf8_lossy(&out["[Content_Types].xml"]).to_string();
        assert!(ct.contains("Extension=\"vml\""), "vml default added: {}", ct);
        assert!(ct.contains("/xl/tables/table1.xml"), "table content type added: {}", ct);
        crate::io::xlsx_reader::load_workbook_from_bytes(&merged, "merged").expect("merged file opens");
    }

    #[test]
    fn a_macro_is_kept_only_for_xlsm() {
        let mut entries = base_entries();
        entries.push(("xl/vbaProject.bin", "macro-bytes"));
        let original = build_zip(&entries);

        let (dropped, kept) = merge_into(&saved_bytes(), &original, false).expect("merge");
        assert!(!kept.macros);
        assert!(kept.notes.iter().any(|n| n.contains(".xlsm")), "the note tells the user why");
        assert!(!entries_of(&dropped).contains_key("xl/vbaProject.bin"));

        let (kept_file, kept) = merge_into(&saved_bytes(), &original, true).expect("merge");
        assert!(kept.macros);
        let out = entries_of(&kept_file);
        assert_eq!(out["xl/vbaProject.bin"], b"macro-bytes".to_vec());
        let ct = String::from_utf8_lossy(&out["[Content_Types].xml"]).to_string();
        assert!(ct.contains("macroEnabled.main+xml"), "macro file content type: {}", ct);
        assert!(ct.contains("Extension=\"bin\""));
    }

    #[test]
    fn a_pivot_table_keeps_its_cache_and_the_workbook_points_at_it() {
        let mut entries = base_entries();
        entries.push((
            "xl/worksheets/_rels/sheet1.xml.rels",
            "<?xml version=\"1.0\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/pivotTable\" Target=\"../pivotTables/pivotTable1.xml\"/></Relationships>",
        ));
        entries.push(("xl/pivotTables/pivotTable1.xml", "<?xml version=\"1.0\"?><pivotTableDefinition name=\"PivotTable1\"/>"));
        entries.push((
            "xl/pivotTables/_rels/pivotTable1.xml.rels",
            "<?xml version=\"1.0\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/pivotCacheDefinition\" Target=\"../pivotCache/pivotCacheDefinition1.xml\"/></Relationships>",
        ));
        entries.push(("xl/pivotCache/pivotCacheDefinition1.xml", "<?xml version=\"1.0\"?><pivotCacheDefinition/>"));
        let original = build_zip(&entries);

        let (merged, kept) = merge_into(&saved_bytes(), &original, false).expect("merge");
        let out = entries_of(&merged);
        assert_eq!(kept.pivots, 1, "one pivot kept");
        assert!(out.contains_key("xl/pivotTables/pivotTable1.xml"));
        assert!(out.contains_key("xl/pivotCache/pivotCacheDefinition1.xml"), "the cache is kept");

        let workbook = String::from_utf8_lossy(&out["xl/workbook.xml"]).to_string();
        assert!(workbook.contains("<pivotCaches>"), "the workbook lists the cache: {}", workbook);
        let wb_rels = String::from_utf8_lossy(&out["xl/_rels/workbook.xml.rels"]).to_string();
        assert!(wb_rels.contains("pivotCacheDefinition1.xml"), "the workbook rel points at it: {}", wb_rels);
        let ct = String::from_utf8_lossy(&out["[Content_Types].xml"]).to_string();
        assert!(ct.contains("pivotTable+xml"), "content type: {}", ct);
        crate::io::xlsx_reader::load_workbook_from_bytes(&merged, "merged").expect("merged file opens");
    }

    #[test]
    fn threaded_comments_keep_their_parts_and_the_sheet_points_at_them() {
        let mut entries = base_entries();
        entries.push((
            "xl/worksheets/_rels/sheet1.xml.rels",
            "<?xml version=\"1.0\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.microsoft.com/office/2017/10/relationships/threadedComment\" Target=\"../threadedComments/threadedComment1.xml\"/></Relationships>",
        ));
        entries.push(("xl/threadedComments/threadedComment1.xml", "<?xml version=\"1.0\"?><ThreadedComments/>"));
        let original = build_zip(&entries);

        let (merged, kept) = merge_into(&saved_bytes(), &original, false).expect("merge");
        let out = entries_of(&merged);
        assert_eq!(kept.threaded_comments, 1);
        assert!(out.contains_key("xl/threadedComments/threadedComment1.xml"));
        let rels = String::from_utf8_lossy(&out["xl/worksheets/_rels/sheet1.xml.rels"]).to_string();
        assert!(rels.contains("threadedComments/threadedComment1.xml"), "sheet rel: {}", rels);
        crate::io::xlsx_reader::load_workbook_from_bytes(&merged, "merged").expect("opens");
    }

    #[test]
    fn a_colour_rule_survives_the_whole_save_pipeline() {
        // The base sheet already exists, so it is replaced, not added twice.
        let entries: Vec<(&str, &str)> = base_entries()
            .into_iter()
            .map(|(name, body)| {
                if name == "xl/worksheets/sheet1.xml" {
                    (name, "<?xml version=\"1.0\"?><worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><sheetData/><conditionalFormatting sqref=\"A1:A9\"><cfRule type=\"cellIs\" priority=\"1\"/></conditionalFormatting></worksheet>")
                } else {
                    (name, body)
                }
            })
            .collect();
        let original = build_zip(&entries);

        let (merged, kept) = merge_into(&saved_bytes(), &original, false).expect("merge");
        assert_eq!(kept.conditional_formats, 1, "the rule is kept");
        let sheet = String::from_utf8_lossy(&entries_of(&merged)["xl/worksheets/sheet1.xml"]).to_string();
        assert!(sheet.contains("<conditionalFormatting sqref=\"A1:A9\""), "rule in the saved sheet: {}", sheet);
        assert!(sheet.contains("<v>42</v>"), "and the edit too: {}", sheet);
        crate::io::xlsx_reader::load_workbook_from_bytes(&merged, "merged").expect("opens");
    }

    #[test]
    fn a_patched_save_keeps_the_files_own_styles_and_shared_strings() {
        let entries: Vec<(&str, &str)> = base_entries()
            .into_iter()
            .map(|(name, body)| match name {
                "xl/worksheets/sheet1.xml" => (
                    name,
                    "<?xml version=\"1.0\"?><worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><sheetData><row r=\"1\"><c r=\"A1\" t=\"s\" s=\"1\"><v>0</v></c></row></sheetData><conditionalFormatting sqref=\"A1\"><cfRule type=\"expression\" priority=\"1\"/></conditionalFormatting></worksheet>",
                ),
                other => (other, body),
            })
            .chain(vec![
                ("xl/styles.xml", "<?xml version=\"1.0\"?><styleSheet><cellXfs count=\"2\"><xf numFmtId=\"0\"/><xf numFmtId=\"0\" applyFill=\"1\"/></cellXfs></styleSheet>"),
                ("xl/sharedStrings.xml", "<?xml version=\"1.0\"?><sst><si><t>Total</t></si></sst>"),
            ])
            .collect();
        let original = build_zip(&entries);

        let mut wb = crate::model::workbook::Workbook::new();
        // A new workbook carries a sample sheet; this file has only A1.
        wb.sheets[0].cells.clear();
        wb.sheets[0].set_cell_value(1, 1, "Total 2".to_string());
        let plain = crate::io::xlsx_writer::save_workbook_to_bytes(&wb).expect("save");
        let (merged, kept) = merge_with_sheets(&plain, &original, false, &[], &wb.sheets).expect("merge");

        assert_eq!(kept.patched_sheets, 1, "the sheet was patched, not rebuilt");
        let out = entries_of(&merged);
        assert_eq!(
            String::from_utf8_lossy(&out["xl/styles.xml"]).to_string(),
            String::from_utf8_lossy(&entries[4].1.as_bytes()).to_string(),
            "the file's own style table is kept"
        );
        assert!(
            out.contains_key("xl/sharedStrings.xml"),
            "the cells still point at the file's own shared strings"
        );
        let sheet = String::from_utf8_lossy(&out["xl/worksheets/sheet1.xml"]).to_string();
        assert!(sheet.contains("t=\"inlineStr\""), "the new text is inline: {}", sheet);
        assert!(sheet.contains("<conditionalFormatting"), "the rule is still there");
    }

    #[test]
    fn a_plain_file_is_unchanged() {
        let original = build_zip(&base_entries());
        let plain = saved_bytes();
        let (merged, kept) = merge_into(&plain, &original, false).expect("merge");
        assert!(kept.is_empty(), "nothing to keep: {:?}", kept);
        assert_eq!(merged, plain, "a plain file comes back byte for byte");
        crate::io::xlsx_reader::load_workbook_from_bytes(&merged, "merged").expect("opens");
    }

    #[test]
    fn the_r_prefix_is_added_only_when_missing() {
        let without = "<worksheet xmlns=\"x\"><sheetData/></worksheet>";
        let fixed = ensure_r_namespace(without);
        assert!(fixed.starts_with("<worksheet xmlns=\"x\" xmlns:r=\"http"), "{}", fixed);

        let already = "<worksheet xmlns=\"x\" xmlns:r=\"http://r\"><sheetData/></worksheet>";
        assert_eq!(ensure_r_namespace(already), already);

        let empty_root = ensure_r_namespace("<worksheet/>");
        assert_eq!(
            empty_root,
            "<worksheet xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"/>"
        );
    }

    #[test]
    fn a_new_default_goes_before_the_overrides() {
        let ct = "<Types xmlns=\"t\"><Override PartName=\"/a\" ContentType=\"x\"/></Types>";
        let out = ensure_default(ct, "vml", "application/vnd.openxmlformats-officedocument.vmlDrawing");
        let default_at = out.find("<Default").expect("default");
        let override_at = out.find("<Override").expect("override");
        assert!(default_at < override_at, "defaults come first: {}", out);
    }

    #[test]
    fn an_attribute_name_is_not_matched_inside_another_one() {
        let tag = " Id=\"rId9\" Type=\"x\" Target=\"y\" sheetId=\"1\"";
        assert_eq!(attr(tag, "Id"), Some("rId9"));
        let sheet = " name=\"Sheet1\" sheetId=\"1\" r:id=\"rId1\"";
        assert_eq!(attr(sheet, "r:id"), Some("rId1"));
    }

    #[test]
    fn a_renamed_sheet_keeps_its_parts_and_says_so() {
        let mut entries = base_entries();
        entries.push((
            "xl/worksheets/_rels/sheet1.xml.rels",
            "<?xml version=\"1.0\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/table\" Target=\"../tables/table1.xml\"/></Relationships>",
        ));
        entries.push(("xl/tables/table1.xml", "<?xml version=\"1.0\"?><table id=\"1\"/>"));
        let original = build_zip(&entries);

        let mut wb = crate::model::workbook::Workbook::new();
        wb.sheets[0].name = "Sales".to_string();
        let saved = crate::io::xlsx_writer::save_workbook_to_bytes(&wb).expect("save");

        let (merged, kept) = merge_into(&saved, &original, false).expect("merge");
        assert_eq!(kept.tables, 1, "the table follows its sheet to the new name");
        assert!(
            kept.notes.iter().any(|n| n.contains("new sheet name")),
            "the user is told: {:?}",
            kept.notes
        );
        assert!(entries_of(&merged).contains_key("xl/tables/table1.xml"));
    }

    #[test]
    fn the_save_pipeline_keeps_the_chart_and_the_edit() {
        // Same order as the desktop commands: open, remember, edit, save, merge.
        let mut entries = base_entries();
        entries.push((
            "xl/worksheets/_rels/sheet1.xml.rels",
            "<?xml version=\"1.0\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/drawing\" Target=\"../drawings/drawing1.xml\"/></Relationships>",
        ));
        entries.push(("xl/drawings/drawing1.xml", "<?xml version=\"1.0\"?><xdr:wsDr/>"));
        entries.push((
            "xl/drawings/_rels/drawing1.xml.rels",
            "<?xml version=\"1.0\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/chart\" Target=\"../charts/chart1.xml\"/></Relationships>",
        ));
        entries.push(("xl/charts/chart1.xml", "<?xml version=\"1.0\"?><c:chartSpace/>"));
        let original = build_zip(&entries);

        remember(original.clone());
        assert!(super::original().is_some(), "the archive is remembered right after open");
        let mut wb = crate::model::workbook::Workbook::new();
        wb.sheets[0].set_cell_value(1, 1, "99".to_string());
        let plain = crate::io::xlsx_writer::save_workbook_to_bytes(&wb).expect("save");
        let (merged, kept) = merge_into(&plain, &super::original().expect("remembered"), false).expect("merge");
        forget();

        let reopened = crate::io::xlsx_reader::load_workbook_from_bytes(&merged, "reopen").expect("reopen");
        assert_eq!(reopened.sheets[0].get_cell(1, 1).expect("cell").raw_value, "99", "the edit is in the file");
        assert_eq!(kept.charts, 1, "the chart is still there");
        assert!(entries_of(&merged).contains_key("xl/charts/chart1.xml"));
    }

    /// Build a sheet of `rows` x 10 numbers, write it, then time reading it back.
    /// Shared by the two timing tests below.
    #[cfg(test)]
    fn time_open(rows: u32) {
        let mut wb = crate::model::workbook::Workbook::new();
        for row in 1..=rows {
            for col in 1..=10u32 {
                wb.sheets[0].set_cell_value(row, col, format!("{}", row * col));
            }
        }
        let write_start = std::time::Instant::now();
        let bytes = crate::io::xlsx_writer::save_workbook_to_bytes(&wb).expect("save");
        let write_time = write_start.elapsed();
        let start = std::time::Instant::now();
        let loaded = crate::io::xlsx_reader::load_workbook_from_bytes(&bytes, "big").expect("open");
        let read_time = start.elapsed();
        println!(
            "{}k rows x 10 cols: {} cells; write {:?}, read {:?} ({} kB file)",
            rows / 1000,
            loaded.sheets[0].cells.len(),
            write_time,
            read_time,
            bytes.len() / 1024
        );
        assert_eq!(loaded.sheets[0].cells.len(), rows as usize * 10);
    }

    #[test]
    #[ignore = "timing, run by hand: cargo test -- --ignored --nocapture"]
    fn open_time_for_ten_thousand_rows() {
        time_open(10_000);
    }

    #[test]
    #[ignore = "timing, run by hand: cargo test -- --ignored --nocapture"]
    fn open_time_for_fifty_thousand_rows() {
        time_open(50_000);
    }

    #[test]
    fn a_renamed_sheet_does_not_lose_its_parts() {
        let mut entries = base_entries();
        entries.push((
            "xl/worksheets/_rels/sheet1.xml.rels",
            "<?xml version=\"1.0\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/table\" Target=\"../tables/table1.xml\"/></Relationships>",
        ));
        entries.push(("xl/tables/table1.xml", "<?xml version=\"1.0\"?><table id=\"1\"/>"));
        let original = build_zip(&entries);

        let mut wb = crate::model::workbook::Workbook::new();
        wb.sheets[0].name = "Sales".to_string();
        wb.sheets[0].set_cell_value(1, 1, "7".to_string());
        let saved = crate::io::xlsx_writer::save_workbook_to_bytes(&wb).expect("save");

        let (merged, kept) = merge_into(&saved, &original, false).expect("merge");
        assert_eq!(kept.tables, 1, "a renamed sheet keeps its table");
        assert!(
            kept.notes.iter().any(|n| n.contains("new sheet name")),
            "the rename is reported: {:?}",
            kept.notes
        );
        let reopened = crate::io::xlsx_reader::load_workbook_from_bytes(&merged, "merged").expect("opens");
        assert_eq!(reopened.sheets[0].get_cell(1, 1).expect("cell").raw_value, "7");
    }
}
