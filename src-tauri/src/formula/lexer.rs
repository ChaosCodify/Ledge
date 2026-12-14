#[derive(Debug, Clone, PartialEq)]
pub struct CellCoord {
    pub row: u32, // 1-indexed
    pub col: u32, // 1-indexed
    pub is_row_absolute: bool,
    pub is_col_absolute: bool,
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
