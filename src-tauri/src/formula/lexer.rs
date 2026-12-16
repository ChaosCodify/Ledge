#[derive(Debug, Clone, PartialEq)]
pub struct CellCoord {
    pub row: u32, // 1-indexed
    pub col: u32, // 1-indexed
    pub is_row_absolute: bool,
    pub is_col_absolute: bool,
}

/// A sheet name written in front of a reference, or a 3D span of two names:
/// `Sheet2!`, `'My Sheet'!`, `Sheet1:Sheet3!`. The names are stored without
/// quotes and with `''` already turned back into `'`.
#[derive(Debug, Clone, PartialEq)]
pub struct SheetSpan {
    pub start: String,
    pub end: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Token {
    Number(f64),
    StringLiteral(String),
    Boolean(bool),
    CellRef(CellCoord),
    RangeRef { start: CellCoord, end: CellCoord },
    /// A whole column range from the sheet: `A:C` or `$A:$C`.
    ColumnRange { start: u32, end: u32 },
    /// A whole row range from the sheet: `2:5`.
    RowRange { start: u32, end: u32 },
    /// `Sheet2!`, `'My Sheet'!` or `Sheet1:Sheet3!`: the reference after it
    /// lives on that sheet (or on every sheet of the span).
    SheetPrefix(SheetSpan),
    /// An error value written in the formula: `#REF!`, `#DIV/0!`, `#N/A`.
    ErrorLit(String),
    Ident(String),
    Op(String),
    LParen,
    RParen,
    Comma,
    Colon,
}

pub fn col_to_index(col_str: &str) -> u32 {
    let mut result: u32 = 0;
    for ch in col_str.to_ascii_uppercase().chars() {
        if ch >= 'A' && ch <= 'Z' {
            result = result * 26 + (ch as u32 - 'A' as u32 + 1);
        }
    }
    result
}

pub fn index_to_col(mut col_idx: u32) -> String {
    let mut result = String::new();
    while col_idx > 0 {
        let rem = (col_idx - 1) % 26;
        result.insert(0, (b'A' + rem as u8) as char);
        col_idx = (col_idx - 1) / 26;
    }
    result
}

pub fn parse_cell_coord(s: &str) -> Option<CellCoord> {
    let bytes = s.as_bytes();
    let mut i = 0;
    let mut is_col_abs = false;
    let mut is_row_abs = false;

    if i < bytes.len() && bytes[i] == b'$' {
        is_col_abs = true;
        i += 1;
    }

    let col_start = i;
    while i < bytes.len() && (bytes[i] as char).is_ascii_alphabetic() {
        i += 1;
    }
    let col_str = &s[col_start..i];
    if col_str.is_empty() {
        return None;
    }

    if i < bytes.len() && bytes[i] == b'$' {
        is_row_abs = true;
        i += 1;
    }

    let row_start = i;
    while i < bytes.len() && (bytes[i] as char).is_ascii_digit() {
        i += 1;
    }
    let row_str = &s[row_start..i];
    if row_str.is_empty() || i != bytes.len() {
        return None;
    }

    let row = row_str.parse::<u32>().ok()?;
    let col = col_to_index(col_str);

    Some(CellCoord {
        row,
        col,
        is_row_absolute: is_row_abs,
        is_col_absolute: is_col_abs,
    })
}

fn is_name_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '.'
}

/// Read a quoted sheet name that starts at `chars[i]` (a `'`). A doubled `''`
/// inside stands for one apostrophe. Returns the name and the index after the
/// closing quote.
fn read_quoted(chars: &[char], i: usize) -> Option<(String, usize)> {
    if i >= chars.len() || chars[i] != '\'' {
        return None;
    }
    let mut j = i + 1;
    let mut inner = String::new();
    while j < chars.len() {
        if chars[j] == '\'' {
            if j + 1 < chars.len() && chars[j + 1] == '\'' {
                inner.push('\'');
                j += 2;
                continue;
            }
            return Some((inner, j + 1));
        }
        inner.push(chars[j]);
        j += 1;
    }
    None
}

/// Split the inside of a quoted 3D name at its colon: `Sheet 1:Sheet 3`.
fn split_span(inner: String) -> SheetSpan {
    match inner.find(':') {
        Some(at) if at > 0 && at + 1 < inner.len() => SheetSpan {
            start: inner[..at].to_string(),
            end: Some(inner[at + 1..].to_string()),
        },
        _ => SheetSpan { start: inner, end: None },
    }
}

/// Try to read a sheet qualifier at `i`: `Sheet2!`, `$Sheet2!`, `'My Sheet'!`,
/// `'It''s'!`, `'A!B'!`, `Sheet1:Sheet3!` or `'Sheet 1:Sheet 3'!`.
/// Returns the span and the index just after the `!`.
pub fn read_sheet_prefix(chars: &[char], i: usize) -> Option<(SheetSpan, usize)> {
    if i >= chars.len() {
        return None;
    }
    if chars[i] == '\'' {
        let (inner, after) = read_quoted(chars, i)?;
        if after < chars.len() && chars[after] == '!' {
            return Some((split_span(inner), after + 1));
        }
        return None;
    }

    let mut j = i;
    if chars[j] == '$' {
        j += 1;
    }
    let first_start = j;
    while j < chars.len() && is_name_char(chars[j]) {
        j += 1;
    }
    if j == first_start {
        return None;
    }
    let first: String = chars[first_start..j].iter().collect();
    if j < chars.len() && chars[j] == '!' {
        return Some((SheetSpan { start: first, end: None }, j + 1));
    }
    if j < chars.len() && chars[j] == ':' {
        let mut k = j + 1;
        if k < chars.len() && chars[k] == '$' {
            k += 1;
        }
        let second_start = k;
        while k < chars.len() && is_name_char(chars[k]) {
            k += 1;
        }
        if k > second_start && k < chars.len() && chars[k] == '!' {
            let second: String = chars[second_start..k].iter().collect();
            return Some((
                SheetSpan {
                    start: first,
                    end: Some(second),
                },
                k + 1,
            ));
        }
    }
    None
}

/// The error codes a formula or a cell may hold.
pub fn is_error_code(code: &str) -> bool {
    matches!(
        code.to_ascii_uppercase().as_str(),
        "REF!" | "VALUE!" | "DIV/0!" | "NAME?" | "NUM!" | "N/A" | "NULL!" | "CIRC!"
    )
}

/// Read an error constant at `i` (`#REF!`, `#N/A`, `#DIV/0!`). Returns the
/// upper-case code and the index after it.
pub fn read_error_literal(chars: &[char], i: usize) -> Option<(String, usize)> {
    if i >= chars.len() || chars[i] != '#' {
        return None;
    }
    let mut j = i + 1;
    while j < chars.len() && (chars[j].is_ascii_alphanumeric() || chars[j] == '/' || chars[j] == '_' || chars[j] == '.') {
        j += 1;
    }
    if j < chars.len() && (chars[j] == '!' || chars[j] == '?') {
        j += 1;
    }
    let code: String = chars[i + 1..j].iter().collect::<String>().to_ascii_uppercase();
    if is_error_code(&code) {
        Some((code, j))
    } else {
        None
    }
}

pub fn tokenize(input: &str) -> Result<Vec<Token>, String> {
    let expr_str = if input.starts_with('=') { &input[1..] } else { input };
    let chars: Vec<char> = expr_str.chars().collect();
    let mut i = 0;
    let mut tokens = Vec::new();

    while i < chars.len() {
        let ch = chars[i];

        if ch.is_whitespace() {
            i += 1;
            continue;
        }

        // A quoted sheet name: `'My Sheet'!B2`, `'It''s'!A1`, `'Sheet 1:Sheet 3'!A1`.
        if ch == '\'' {
            match read_sheet_prefix(&chars, i) {
                Some((span, next)) => {
                    tokens.push(Token::SheetPrefix(span));
                    i = next;
                    continue;
                }
                None => return Err(format!("Unexpected character '{}' at index {}", ch, i)),
            }
        }

        // An error value written in the formula: `#REF!`, `#N/A`.
        if ch == '#' {
            match read_error_literal(&chars, i) {
                Some((code, next)) => {
                    tokens.push(Token::ErrorLit(code));
                    i = next;
                    continue;
                }
                None => return Err(format!("Unknown error value at index {}", i)),
            }
        }

        // An unquoted sheet name in front of a reference: `Sheet2!A1`,
        // `$Sheet2!$A$1`, `Sheet1:Sheet3!A1`.
        if ch == '$' || ch.is_ascii_alphabetic() || ch.is_ascii_digit() {
            if let Some((span, next)) = read_sheet_prefix(&chars, i) {
                tokens.push(Token::SheetPrefix(span));
                i = next;
                continue;
            }
        }

        if ch == '(' {
            tokens.push(Token::LParen);
            i += 1;
            continue;
        }
        if ch == ')' {
            tokens.push(Token::RParen);
            i += 1;
            continue;
        }
        if ch == ',' {
            tokens.push(Token::Comma);
            i += 1;
            continue;
        }
        if ch == ':' {
            tokens.push(Token::Colon);
            i += 1;
            continue;
        }

        // Multi-char operators: <>, <=, >=, ==, or single operators +, -, *, /, ^, &, =, <, >
        if "+-*/^&=<>".contains(ch) {
            let mut op_str = ch.to_string();
            if i + 1 < chars.len() {
                let next_ch = chars[i + 1];
                if (ch == '<' && (next_ch == '>' || next_ch == '=')) || (ch == '>' && next_ch == '=') {
                    op_str.push(next_ch);
                    i += 1;
                }
            }
            tokens.push(Token::Op(op_str));
            i += 1;
            continue;
        }

        // String literal
        if ch == '"' {
            i += 1;
            let mut s = String::new();
            while i < chars.len() && chars[i] != '"' {
                if chars[i] == '\\' && i + 1 < chars.len() {
                    i += 1;
                    s.push(chars[i]);
                } else {
                    s.push(chars[i]);
                }
                i += 1;
            }
            if i < chars.len() && chars[i] == '"' {
                i += 1;
            }
            tokens.push(Token::StringLiteral(s));
            continue;
        }

        // Numbers
        if ch.is_ascii_digit() || (ch == '.' && i + 1 < chars.len() && chars[i + 1].is_ascii_digit()) {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                i += 1;
            }
            let num_str: String = chars[start..i].iter().collect();
            let num = num_str.parse::<f64>().map_err(|_| format!("Invalid number: {}", num_str))?;

            // A whole row range like `2:5` starts with digits too.
            if !num_str.contains('.') && i < chars.len() && chars[i] == ':' {
                let row_start = i + 1;
                let mut row_end = row_start;
                while row_end < chars.len() && chars[row_end].is_ascii_digit() {
                    row_end += 1;
                }
                if row_end > row_start {
                    let end_row: u32 = chars[row_start..row_end]
                        .iter()
                        .collect::<String>()
                        .parse()
                        .unwrap_or(0);
                    tokens.push(Token::RowRange {
                        start: num as u32,
                        end: end_row,
                    });
                    i = row_end;
                    continue;
                }
            }

            tokens.push(Token::Number(num));
            continue;
        }

        // Identifiers or Cell references (or Ranges like A1:B10)
        if ch.is_ascii_alphabetic() || ch == '$' {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '$' || chars[i] == '_') {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();

            // Check if followed by colon (Range)
            let mut is_range = false;
            if i < chars.len() && chars[i] == ':' {
                let save_i = i;
                i += 1;
                let end_start = i;
                while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '$') {
                    i += 1;
                }
                let cand_end: String = chars[end_start..i].iter().collect();
                if let (Some(start_coord), Some(end_coord)) = (parse_cell_coord(&word), parse_cell_coord(&cand_end)) {
                    tokens.push(Token::RangeRef { start: start_coord, end: end_coord });
                    is_range = true;
                } else {
                    // A whole column range like `A:C` has letters on both sides.
                    let start_letters = word.trim_start_matches('$');
                    let end_letters = cand_end.trim_start_matches('$');
                    let only_letters = |text: &str| {
                        !text.is_empty() && text.chars().all(|ch| ch.is_ascii_alphabetic())
                    };
                    if only_letters(start_letters) && only_letters(end_letters) {
                        tokens.push(Token::ColumnRange {
                            start: col_to_index(start_letters),
                            end: col_to_index(end_letters),
                        });
                        is_range = true;
                    } else {
                        i = save_i; // Backtrack
                    }
                }
            }

            if !is_range {
                let upper = word.to_ascii_uppercase();
                if upper == "TRUE" {
                    tokens.push(Token::Boolean(true));
                } else if upper == "FALSE" {
                    tokens.push(Token::Boolean(false));
                } else if let Some(coord) = parse_cell_coord(&word) {
                    tokens.push(Token::CellRef(coord));
                } else {
                    tokens.push(Token::Ident(upper));
                }
            }
            continue;
        }

        return Err(format!("Unexpected character '{}' at index {}", ch, i));
    }

    Ok(tokens)
}
