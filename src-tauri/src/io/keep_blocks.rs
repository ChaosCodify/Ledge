//! Keep the blocks inside a sheet that our writer never writes.
//!
//! A save rebuilds `xl/worksheets/sheetN.xml` from our model, and the model
//! holds only cells, sizes, merges, freeze and page breaks. So a save drops
//! every rule and setting that lives in the sheet XML: colour rules, input
//! checks, hyperlinks, sheet protection, a saved filter, ignored errors, a tab
//! colour and `extLst` blocks.
//!
//! This module copies those blocks from the file the user opened into the file
//! we just wrote, at the place the OOXML schema puts them. A wrong place makes
//! Excel show "We found a problem with some content", so the order below is the
//! whole point of the module.
//!
//! Order: ISO/IEC 29500-1, `CT_Worksheet`, which is an `xsd:sequence`.

/// Every top-level child of `<worksheet>`, in schema order.
const ORDER: &[&str] = &[
    "sheetPr",
    "dimension",
    "sheetViews",
    "sheetFormatPr",
    "cols",
    "sheetData",
    "sheetCalcPr",
    "sheetProtection",
    "protectedRanges",
    "scenarios",
    "autoFilter",
    "sortState",
    "dataConsolidate",
    "customSheetViews",
    "mergeCells",
    "phoneticPr",
    "conditionalFormatting",
    "dataValidations",
    "hyperlinks",
    "printOptions",
    "pageMargins",
    "pageSetup",
    "headerFooter",
    "rowBreaks",
    "colBreaks",
    "customProperties",
    "cellWatches",
    "ignoredErrors",
    "smartTags",
    "drawing",
    "legacyDrawing",
    "legacyDrawingHF",
    "picture",
    "oleObjects",
    "controls",
    "webPublishItems",
    "tableParts",
    "extLst",
];

/// Blocks we copy. Each one is written by us never, and by Excel often.
/// `sheetPr` is handled on its own (see `carry`), and the rest of the schema is
/// either written by our writer or carried as a whole part by `keep_parts`.
const CARRY: &[&str] = &[
    "sheetProtection",
    "protectedRanges",
    "scenarios",
    "autoFilter",
    "sortState",
    "dataConsolidate",
    "customSheetViews",
    "phoneticPr",
    "conditionalFormatting",
    "hyperlinks",
    "customProperties",
    "cellWatches",
    "ignoredErrors",
    "smartTags",
    "oleObjects",
    "controls",
    "webPublishItems",
    "extLst",
];

/// What a carry kept, for the log and the status line.
#[derive(Default, Clone, Debug)]
pub struct BlockKeep {
    pub conditional_formats: u32,
    pub validations: u32,
    pub hyperlinks: u32,
    pub protected_sheet: bool,
    pub auto_filter: bool,
    pub tab_colour: bool,
    /// How many blocks were copied in total.
    pub blocks: u32,
    pub notes: Vec<String>,
}

impl BlockKeep {
    pub fn is_empty(&self) -> bool {
        self.blocks == 0
    }

    pub fn describe(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        if self.conditional_formats > 0 {
            parts.push(format!("{} colour rule{}", self.conditional_formats, if self.conditional_formats == 1 { "" } else { "s" }));
        }
        if self.validations > 0 {
            parts.push(format!("{} input check{}", self.validations, if self.validations == 1 { "" } else { "s" }));
        }
        if self.hyperlinks > 0 {
            parts.push(format!("{} link{}", self.hyperlinks, if self.hyperlinks == 1 { "" } else { "s" }));
        }
        if self.protected_sheet {
            parts.push("the sheet protection".to_string());
        }
        if self.auto_filter {
            parts.push("the filter".to_string());
        }
        if self.tab_colour {
            parts.push("the tab colour".to_string());
        }
        if self.blocks > 0 && parts.is_empty() {
            parts.push(format!("{} sheet setting{}", self.blocks, if self.blocks == 1 { "" } else { "s" }));
        }
        parts.join(", ")
    }
}

/// Copy the carried blocks from `original_sheet_xml` into `new_sheet_xml`.
///
/// `structure_changed` says a row or column was inserted, deleted or moved in
/// this sheet, so a range inside a rule may now point at the wrong cells. The
/// blocks are still kept (a lost rule is worse than a moved one) and a note says
/// so.
pub fn carry(original_sheet_xml: &str, new_sheet_xml: &str, structure_changed: bool) -> (String, BlockKeep) {
    let mut kept = BlockKeep::default();
    if original_sheet_xml.is_empty() || new_sheet_xml.is_empty() {
        return (new_sheet_xml.to_string(), kept);
    }
    if !new_sheet_xml.contains("<worksheet") || !original_sheet_xml.contains("<worksheet") {
        return (new_sheet_xml.to_string(), kept);
    }

    // Everything we mean to put back, as (schema place, raw block text).
    let mut inserts: Vec<(usize, String)> = Vec::new();
    let mut replaced: Vec<&str> = Vec::new();
    let mut carried_text: Vec<String> = Vec::new();

    for name in CARRY {
        let found = blocks_of(original_sheet_xml, name);
        if found.is_empty() {
            continue;
        }
        // Our writer makes its own `<phoneticPr>`, and it writes the colour
        // rules and the filter from the model now. Keep ours rather than copy
        // a second one.
        if (*name == "phoneticPr" || *name == "conditionalFormatting" || *name == "autoFilter")
            && !blocks_of(new_sheet_xml, name).is_empty()
        {
            continue;
        }
        replaced.push(name);
        let place = order_of(name);
        for block in found {
            if *name == "conditionalFormatting" {
                kept.conditional_formats += 1;
            } else if *name == "dataValidations" {
                kept.validations += count_in(&block, "<dataValidation ");
            } else if *name == "hyperlinks" {
                kept.hyperlinks += count_in(&block, "<hyperlink ");
            } else if *name == "sheetProtection" {
                kept.protected_sheet = true;
            } else if *name == "autoFilter" {
                kept.auto_filter = true;
            }
            kept.blocks += 1;
            carried_text.push(block.clone());
            inserts.push((place, block));
        }
    }

    // A tab colour lives inside `<sheetPr>`. Our writer makes its own `sheetPr`
    // on some sheets, so the whole block goes back only when the new sheet has
    // none; otherwise the colour is named in a note.
    let original_sheet_pr = blocks_of(original_sheet_xml, "sheetPr");
    if let Some(pr) = original_sheet_pr.first() {
        if pr.contains("tabColor") {
            kept.tab_colour = true;
            if blocks_of(new_sheet_xml, "sheetPr").is_empty() {
                replaced.push("sheetPr");
                kept.blocks += 1;
                carried_text.push(pr.clone());
                inserts.push((order_of("sheetPr"), pr.clone()));
            } else {
                kept.notes.push("the tab colour stayed with the old file".to_string());
            }
        }
    }

    if inserts.is_empty() {
        return (new_sheet_xml.to_string(), kept);
    }

    // One pass over the new sheet: drop a block we are replacing, and put the
    // old block in its schema place.
    inserts.sort_by_key(|(place, _)| *place);
    let mut pending = inserts;
    let elements = top_level(new_sheet_xml);
    let mut out = String::with_capacity(new_sheet_xml.len() + 4096);
    let mut cursor = 0usize;
    let mut skipped = false;

    for element in &elements {
        let name = element.name.as_str();
        let closing = name.starts_with("</");
        if !closing && replaced.contains(&name) {
            out.push_str(&new_sheet_xml[cursor..element.start]);
            cursor = element.end;
            skipped = true;
            continue;
        }
        let place = if closing { usize::MAX } else { order_of(name) };
        let mut wrote = false;
        while pending.first().map(|(p, _)| *p < place).unwrap_or(false) {
            let (_, block) = pending.remove(0);
            out.push_str(&new_sheet_xml[cursor..element.start]);
            out.push_str(&block);
            cursor = element.start;
            wrote = true;
        }
        if wrote {
            out.push_str(&new_sheet_xml[cursor..element.start]);
            cursor = element.start;
        }
        out.push_str(&new_sheet_xml[cursor..element.end]);
        cursor = element.end;
    }
    out.push_str(&new_sheet_xml[cursor..]);
    let _ = skipped;

    // A prefix that the block uses must be declared on the new root, or the
    // file will not read. Copy the declaration from the old root.
    let fixed = ensure_prefixes(&out, original_sheet_xml, &carried_text);

    if structure_changed && kept.blocks > 0 {
        kept.notes.push(
            "the rules were kept; check their cell ranges, because rows or columns moved in this sheet".to_string(),
        );
    }

    (fixed, kept)
}

// -------------------------------------------------------------- xml reading

pub(crate) struct Element {
    pub(crate) name: String,
    pub(crate) start: usize,
    pub(crate) end: usize,
}

/// Where a name belongs in the schema order. A name we do not know goes last.
pub(crate) fn order_of(name: &str) -> usize {
    ORDER.iter().position(|known| *known == name).unwrap_or(ORDER.len())
}

fn count_in(text: &str, needle: &str) -> u32 {
    text.matches(needle).count() as u32
}

fn is_name_char(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-' || byte == b':' || byte == b'.'
}

/// Read the tag that starts at `at` (which holds `<`). Answer the name, the
/// place just after its `>` and whether it closes itself.
pub(crate) fn read_tag(xml: &str, at: usize) -> Option<(String, usize, bool)> {
    let bytes = xml.as_bytes();
    let mut name_end = at + 1;
    while name_end < bytes.len() && is_name_char(bytes[name_end]) {
        name_end += 1;
    }
    let name = xml[at + 1..name_end].to_string();
    let mut at_end = name_end;
    let mut quote: Option<u8> = None;
    while at_end < bytes.len() {
        let byte = bytes[at_end];
        match quote {
            Some(open) => {
                if byte == open {
                    quote = None;
                }
            }
            None => {
                if byte == b'"' || byte == b'\'' {
                    quote = Some(byte);
                } else if byte == b'>' {
                    let self_closing = bytes[at_end - 1] == b'/';
                    return Some((name, at_end + 1, self_closing));
                }
            }
        }
        at_end += 1;
    }
    None
}

/// Every child of the root element, with its span. The root close is added as a
/// last entry named `</...>` so inserted blocks can go after the final child.
pub(crate) fn top_level(xml: &str) -> Vec<Element> {
    let mut out: Vec<Element> = Vec::new();
    let Some(first) = root_start(xml) else { return out };
    let Some(root) = read_tag(xml, first) else { return out };
    let close = format!("</{}>", root.0);
    let mut at = root.1;
    while at < xml.len() {
        let Some(found) = xml[at..].find('<') else { break };
        let start = at + found;
        if xml[start..].starts_with("</") {
            out.push(Element { name: close, start, end: xml.len() });
            return out;
        }
        if xml[start..].starts_with("<!--") || xml[start..].starts_with("<?") {
            let marker = if xml[start..].starts_with("<!--") { "-->" } else { "?>" };
            match xml[start..].find(marker) {
                Some(end) => at = start + end + marker.len(),
                None => break,
            }
            continue;
        }
        let Some((name, after, self_closing)) = read_tag(xml, start) else { break };
        if self_closing {
            out.push(Element { name, start, end: after });
            at = after;
            continue;
        }
        // Find the matching close tag, counting nested tags of the same name.
        let open = format!("<{}", name);
        let shut = format!("</{}>", name);
        let mut depth = 1usize;
        let mut scan = after;
        let mut end = xml.len();
        while scan < xml.len() {
            let Some(found) = xml[scan..].find('<') else { break };
            let tag_at = scan + found;
            if xml[tag_at..].starts_with(&shut) {
                depth -= 1;
                let tag_end = tag_at + shut.len();
                if depth == 0 {
                    end = tag_end;
                    break;
                }
                scan = tag_end;
                continue;
            }
            if xml[tag_at..].starts_with(&open) {
                match read_tag(xml, tag_at) {
                    Some((_, after_inner, inner_self_closing)) => {
                        if !inner_self_closing {
                            depth += 1;
                        }
                        scan = after_inner;
                    }
                    None => break,
                }
                continue;
            }
            match read_tag(xml, tag_at) {
                Some((_, after_inner, _)) => scan = after_inner,
                None => break,
            }
        }
        out.push(Element { name, start, end });
        at = end.max(after);
    }
    out
}

/// Replace (or add) the blocks with this name in a sheet XML, at the schema
/// place the name belongs. Each block is its own XML element.
pub(crate) fn put_named_blocks(xml: &str, name: &str, blocks: &[String]) -> String {
    if blocks.is_empty() {
        return xml.to_string();
    }
    let elements = top_level(xml);
    let place = order_of(name);
    let mut out = String::with_capacity(xml.len() + 1024);
    let mut cursor = 0usize;
    let mut inserted = false;
    for element in &elements {
        if element.name == name {
            out.push_str(&xml[cursor..element.start]);
            cursor = element.end;
            continue;
        }
        let closing = element.name.starts_with("</");
        let here = if closing {
            usize::MAX
        } else {
            order_of(&element.name)
        };
        if !inserted && place < here {
            out.push_str(&xml[cursor..element.start]);
            for block in blocks {
                out.push_str(block);
            }
            cursor = element.start;
            inserted = true;
        }
    }
    out.push_str(&xml[cursor..]);
    out
}

/// The raw text of every child with this name.
fn blocks_of(xml: &str, name: &str) -> Vec<String> {
    top_level(xml)
        .into_iter()
        .filter(|element| element.name == name)
        .map(|element| xml[element.start..element.end].to_string())
        .collect()
}

/// The `<` that starts the root element, after any XML declaration or comment.
fn root_start(xml: &str) -> Option<usize> {
    let mut at = 0usize;
    loop {
        let found = xml[at..].find('<')? + at;
        if xml[found..].starts_with("<?") || xml[found..].starts_with("<!--") {
            let marker = if xml[found..].starts_with("<?") { "?>" } else { "-->" };
            let end = xml[found..].find(marker)? + found + marker.len();
            at = end;
            continue;
        }
        return Some(found);
    }
}

/// The root tag of a document, e.g. `<worksheet xmlns="..." ...>`.
fn root_tag(xml: &str) -> Option<String> {
    let start = root_start(xml)?;
    let (_, end, _) = read_tag(xml, start)?;
    Some(xml[start..end].to_string())
}

/// Add to the new root every prefix that a copied block uses and that the new
/// root does not declare yet.
fn ensure_prefixes(new_xml: &str, original_xml: &str, blocks: &[String]) -> String {
    let Some(old_root) = root_tag(original_xml) else { return new_xml.to_string() };
    let Some(new_root) = root_tag(new_xml) else { return new_xml.to_string() };

    let mut needed: Vec<String> = Vec::new();
    for block in blocks {
        for piece in block.split(|c: char| c == ' ' || c == '<' || c == '"' || c == '\'' || c == '\n') {
            let Some((prefix, _)) = piece.split_once(':') else { continue };
            if prefix.is_empty() || prefix.starts_with('/') || !prefix.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                continue;
            }
            if prefix == "xmlns" || prefix == "xml" {
                continue;
            }
            let declared = format!("xmlns:{}=", prefix);
            if new_root.contains(&declared) || needed.contains(&prefix.to_string()) {
                continue;
            }
            needed.push(prefix.to_string());
        }
    }
    if needed.is_empty() {
        return new_xml.to_string();
    }

    let mut extra = String::new();
    for prefix in needed {
        let needle = format!("xmlns:{}=\"", prefix);
        let Some(at) = old_root.find(&needle) else { continue };
        let Some(end) = old_root[at..].find('"') else { continue };
        let value_end = at + end;
        let Some(tail) = old_root[value_end + 1..].find('"') else { continue };
        extra.push_str(&format!(" xmlns:{}=\"{}\"", prefix, &old_root[value_end + 1..value_end + 1 + tail]));
    }
    if extra.is_empty() {
        return new_xml.to_string();
    }

    // Put the declarations inside the new root tag, before its final `>`.
    let Some(start) = root_start(new_xml) else { return new_xml.to_string() };
    let Some((_, after, self_closing)) = read_tag(new_xml, start) else { return new_xml.to_string() };
    let at = if self_closing { after - 2 } else { after - 1 };
    format!("{}{}{}", &new_xml[..at], extra, &new_xml[at..])
}

#[cfg(test)]
mod tests {
    use super::*;

    const NEW: &str = "<?xml version=\"1.0\"?><worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><dimension ref=\"A1:B2\"/><sheetViews><sheetView workbookViewId=\"0\"/></sheetViews><sheetData><row r=\"1\"><c r=\"A1\"><v>1</v></c></row></sheetData><pageMargins left=\"0.7\"/><tableParts count=\"0\"/></worksheet>";

    #[test]
    fn colour_rules_and_links_are_carried_in_schema_order() {
        let old = "<?xml version=\"1.0\"?><worksheet xmlns=\"x\"><conditionalFormatting sqref=\"A1:A9\"><cfRule type=\"cellIs\" priority=\"1\"/></conditionalFormatting><hyperlinks><hyperlink ref=\"B1\" r:id=\"rId1\"/></hyperlinks><pageMargins left=\"0.7\"/></worksheet>";
        let (out, kept) = carry(old, NEW, false);
        assert_eq!(kept.conditional_formats, 1);
        assert_eq!(kept.hyperlinks, 1);
        assert!(kept.notes.is_empty(), "no worry when no rows moved: {:?}", kept.notes);

        let rules_at = out.find("<conditionalFormatting").expect("rules");
        let links_at = out.find("<hyperlinks").expect("links");
        let data_at = out.find("<sheetData>").expect("data");
        let margins_at = out.find("<pageMargins").expect("margins");
        let tables_at = out.find("<tableParts").expect("tables");
        assert!(rules_at > data_at, "rules after sheetData");
        assert!(rules_at < links_at, "rules before links");
        assert!(links_at < margins_at, "links before pageMargins");
        assert!(margins_at < tables_at, "margins before tableParts");
    }

    #[test]
    fn old_input_checks_are_left_to_the_model() {
        // Input checks are read into the model and written from it now, so the
        // carry must not add a second copy of the old block.
        let old = "<worksheet xmlns=\"x\"><dataValidations count=\"1\"><dataValidation type=\"list\" sqref=\"B1\"/></dataValidations><pageMargins left=\"0.7\"/></worksheet>";
        let (out, kept) = carry(old, NEW, false);
        assert_eq!(kept.validations, 0);
        assert!(!out.contains("<dataValidations"), "left to the model: {}", out);
    }

    #[test]
    fn hyperlinks_and_a_saved_filter_are_kept() {
        let old = "<worksheet xmlns=\"x\"><hyperlinks><hyperlink ref=\"A1\" r:id=\"rId1\"/></hyperlinks><autoFilter ref=\"A1:C8\"/><sheetData/></worksheet>";
        let (out, kept) = carry(old, NEW, false);
        assert_eq!(kept.hyperlinks, 1);
        assert!(kept.auto_filter);
        assert!(out.contains("<hyperlink ref=\"A1\""));
        assert!(out.contains("<autoFilter ref=\"A1:C8\""));
    }

    #[test]
    fn a_protected_sheet_keeps_its_password_block() {
        let old = "<worksheet xmlns=\"x\"><sheetProtection sheet=\"1\" password=\"BB7B\"/><sheetData/></worksheet>";
        let (out, kept) = carry(old, NEW, false);
        assert!(kept.protected_sheet);
        assert!(out.contains("<sheetProtection "), "kept: {}", out);
        let protection_at = out.find("<sheetProtection").expect("protection");
        let data_at = out.find("<sheetData>").expect("data");
        assert!(protection_at > data_at, "protection comes after sheetData");
        let views_at = out.find("<sheetViews>").expect("views");
        assert!(views_at < protection_at, "protection comes after the views");
    }

    #[test]
    fn nothing_to_carry_leaves_the_new_sheet_alone() {
        let old = "<worksheet xmlns=\"x\"><sheetData/></worksheet>";
        let (out, kept) = carry(old, NEW, false);
        assert!(kept.is_empty());
        assert_eq!(out, NEW);
    }

    #[test]
    fn a_prefix_used_by_a_kept_block_is_declared_on_the_new_root() {
        let old = "<worksheet xmlns=\"x\" xmlns:x14=\"http://schemas.microsoft.com/office/spreadsheetml/2009/9/main\"><extLst><x14:conditionalFormattings><x14:conditionalFormatting/></x14:conditionalFormattings></extLst><sheetData/></worksheet>";
        let (out, kept) = carry(old, NEW, false);
        assert_eq!(kept.blocks, 1);
        assert!(out.contains("xmlns:x14=\"http://schemas.microsoft.com/office/spreadsheetml/2009/9/main\""), "declared: {}", out);
        assert!(out.contains("<x14:conditionalFormattings>"));
    }

    #[test]
    fn a_tab_colour_is_kept_when_the_new_sheet_has_no_sheet_properties() {
        let old = "<worksheet xmlns=\"x\"><sheetPr><tabColor rgb=\"FFFF0000\"/></sheetPr><sheetData/></worksheet>";
        let (out, kept) = carry(old, NEW, false);
        assert!(kept.tab_colour);
        assert!(out.contains("<tabColor rgb=\"FFFF0000\"/>"), "colour kept: {}", out);
        let pr_at = out.find("<sheetPr").expect("sheetPr");
        let dim_at = out.find("<dimension").expect("dimension");
        assert!(pr_at < dim_at, "sheetPr is the first child");
    }

    #[test]
    fn a_moved_row_is_named_in_a_note_and_the_rules_stay() {
        let old = "<worksheet xmlns=\"x\"><conditionalFormatting sqref=\"A1\"><cfRule type=\"expression\" priority=\"1\"/></conditionalFormatting><sheetData/></worksheet>";
        let (out, kept) = carry(old, NEW, true);
        assert_eq!(kept.conditional_formats, 1);
        assert!(out.contains("<conditionalFormatting"));
        assert!(
            kept.notes.iter().any(|note| note.contains("rows or columns moved")),
            "the user is told: {:?}",
            kept.notes
        );
    }

    #[test]
    fn a_block_that_our_writer_wrote_is_not_doubled() {
        let old = "<worksheet xmlns=\"x\"><autoFilter ref=\"A1:B2\"/><sheetData/></worksheet>";
        let with_filter = NEW.replace("<tableParts", "<autoFilter ref=\"A1:Z9\"/><tableParts");
        let (out, _) = carry(old, &with_filter, false);
        assert_eq!(out.matches("<autoFilter").count(), 1, "one filter only: {}", out);
        assert!(out.contains("A1:B2"), "the file's own filter wins");
    }
}
