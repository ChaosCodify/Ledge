// Sheet names inside formula text: quoting them the Excel way, and renaming a
// sheet so every formula that points at it follows the new name.

use super::lexer::{read_sheet_prefix, SheetSpan};

fn same(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

/// True when Excel needs quotes around this sheet name.
pub fn name_needs_quotes(name: &str) -> bool {
    if name.is_empty() {
        return true;
    }
    let first = name.chars().next().unwrap_or(' ');
    if !(first.is_ascii_alphabetic() || first == '_') {
        return true;
    }
    if !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.') {
        return true;
    }
    let upper = name.to_ascii_uppercase();
    if upper == "TRUE" || upper == "FALSE" {
        return true;
    }
    // Looks like a cell address: 1 to 3 letters then digits (`A1`, `BC12`).
    let letters = name.chars().take_while(|c| c.is_ascii_alphabetic()).count();
    if (1..=3).contains(&letters)
        && letters < name.len()
        && name[letters..].chars().all(|c| c.is_ascii_digit())
    {
        return true;
    }
    false
}

/// Write a sheet name the way a formula shows it: `Sheet2` or `'My Sheet'`.
pub fn quote_sheet_name(name: &str) -> String {
    if name_needs_quotes(name) {
        format!("'{}'", name.replace('\'', "''"))
    } else {
        name.to_string()
    }
}

fn format_span(span: &SheetSpan) -> String {
    match &span.end {
        None => quote_sheet_name(&span.start),
        Some(end) => {
            if name_needs_quotes(&span.start) || name_needs_quotes(end) {
                format!(
                    "'{}:{}'",
                    span.start.replace('\'', "''"),
                    end.replace('\'', "''")
                )
            } else {
                format!("{}:{}", span.start, end)
            }
        }
    }
}

/// Rewrite a formula so references to the sheet `old` point at `new` instead.
/// `Sheet2!A1` becomes `Sales!A1`; names with spaces are quoted the Excel way.
/// Text inside string literals stays as it is.
pub fn rename_sheet_in_formula(raw: &str, old: &str, new: &str) -> String {
    if !raw.starts_with('=') {
        return raw.to_string();
    }
    let chars: Vec<char> = raw[1..].chars().collect();
    let mut out = String::from("=");
    let mut i = 0;

    while i < chars.len() {
        if chars[i] == '"' {
            out.push('"');
            i += 1;
            while i < chars.len() {
                let c = chars[i];
                out.push(c);
                i += 1;
                if c == '"' {
                    break;
                }
            }
            continue;
        }
        if chars[i] == '#' {
            out.push('#');
            i += 1;
            while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '/') {
                out.push(chars[i]);
                i += 1;
            }
            if i < chars.len() && (chars[i] == '!' || chars[i] == '?') {
                out.push(chars[i]);
                i += 1;
            }
            continue;
        }
        if let Some((span, next)) = read_sheet_prefix(&chars, i) {
            let hits_old = same(&span.start, old)
                || span.end.as_deref().map(|e| same(e, old)).unwrap_or(false);
            if hits_old {
                let updated = SheetSpan {
                    start: if same(&span.start, old) {
                        new.to_string()
                    } else {
                        span.start.clone()
                    },
                    end: span
                        .end
                        .as_ref()
                        .map(|e| if same(e, old) { new.to_string() } else { e.clone() }),
                };
                out.push_str(&format_span(&updated));
                out.push('!');
            } else {
                out.extend(chars[i..next].iter());
            }
            i = next;
            continue;
        }
        out.push(chars[i]);
        i += 1;
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_quoted_only_when_excel_needs_it() {
        assert_eq!(quote_sheet_name("Sheet2"), "Sheet2");
        assert_eq!(quote_sheet_name("Sales_2026"), "Sales_2026");
        assert_eq!(quote_sheet_name("My Sheet"), "'My Sheet'");
        assert_eq!(quote_sheet_name("It's"), "'It''s'");
        assert_eq!(quote_sheet_name("A!B"), "'A!B'");
        assert_eq!(quote_sheet_name("A1"), "'A1'");
        assert_eq!(quote_sheet_name("2026"), "'2026'");
        assert_eq!(quote_sheet_name("TRUE"), "'TRUE'");
        assert_eq!(quote_sheet_name("Sheet1:Sheet3"), "'Sheet1:Sheet3'");
        assert_eq!(quote_sheet_name("Q1.2026"), "Q1.2026");
    }

    #[test]
    fn renaming_rewrites_plain_quoted_and_3d_references() {
        assert_eq!(
            rename_sheet_in_formula("=Sheet2!A1*2", "Sheet2", "Sales"),
            "=Sales!A1*2"
        );
        assert_eq!(
            rename_sheet_in_formula("=Sheet2!A1+Sheet2!B1", "sheet2", "Costs 2026"),
            "='Costs 2026'!A1+'Costs 2026'!B1"
        );
        assert_eq!(
            rename_sheet_in_formula("='My Sheet'!B2", "My Sheet", "Data"),
            "=Data!B2"
        );
        assert_eq!(
            rename_sheet_in_formula("=Sheet2!A1", "Sheet2", "It's"),
            "='It''s'!A1"
        );
        assert_eq!(
            rename_sheet_in_formula("=SUM(Sheet1:Sheet3!A1)", "Sheet3", "Last"),
            "=SUM(Sheet1:Last!A1)"
        );
        assert_eq!(
            rename_sheet_in_formula("=SUM('Sheet 1:Sheet 3'!A1)", "Sheet 3", "End"),
            "=SUM('Sheet 1:End'!A1)"
        );
        // A name inside a string is text, not a reference.
        assert_eq!(
            rename_sheet_in_formula("=\"Sheet2!A1\"&Sheet2!A1", "Sheet2", "Data"),
            "=\"Sheet2!A1\"&Data!A1"
        );
        // Other sheets stay as they were.
        assert_eq!(
            rename_sheet_in_formula("=Sheet3!A1+Sheet2!A1", "Sheet2", "Sales"),
            "=Sheet3!A1+Sales!A1"
        );
        // Error values are not sheet names.
        assert_eq!(
            rename_sheet_in_formula("=IFERROR(Sheet2!A1,#REF!)", "Sheet2", "Data"),
            "=IFERROR(Data!A1,#REF!)"
        );
    }
}
