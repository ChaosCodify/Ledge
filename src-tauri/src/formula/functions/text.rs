use super::{ArgValue, FunctionRegistry};
use crate::model::cell::EvaluatedValue;

pub fn register(registry: &mut FunctionRegistry) {
    registry.register("CONCATENATE", fn_concatenate);
    registry.register("CONCAT", fn_concatenate);
    registry.register("LEFT", fn_left);
    registry.register("RIGHT", fn_right);
    registry.register("MID", fn_mid);
    registry.register("LEN", fn_len);
    registry.register("TRIM", fn_trim);
    registry.register("UPPER", fn_upper);
    registry.register("LOWER", fn_lower);
    registry.register("SUBSTITUTE", fn_substitute);
    registry.register("VALUE", fn_value);
    registry.register("FIND", fn_find);
    registry.register("SEARCH", fn_search);
    registry.register("REPLACE", fn_replace);
    registry.register("TEXTJOIN", fn_textjoin);
    registry.register("EXACT", fn_exact);
    registry.register("TEXT", fn_text);
}

fn first(args: &[ArgValue], index: usize) -> EvaluatedValue {
    args.get(index)
        .and_then(|arg| arg.flatten().into_iter().next())
        .unwrap_or(EvaluatedValue::Empty)
}

fn text_of(args: &[ArgValue], index: usize) -> String {
    first(args, index).to_display_string()
}

fn number_of(args: &[ArgValue], index: usize) -> Option<f64> {
    match first(args, index) {
        EvaluatedValue::Number(n) => Some(n),
        EvaluatedValue::Text(text) => text.trim().parse::<f64>().ok(),
        EvaluatedValue::Boolean(b) => Some(if b { 1.0 } else { 0.0 }),
        _ => None,
    }
}

/// FIND and SEARCH share this: 1-based position, optional start, 0 when missing.
fn position_of(haystack: &str, needle: &str, start: usize, ignore_case: bool) -> usize {
    if needle.is_empty() {
        return 0;
    }
    let hay = if ignore_case { haystack.to_lowercase() } else { haystack.to_string() };
    let pin = if ignore_case { needle.to_lowercase() } else { needle.to_string() };
    let hay_chars: Vec<char> = hay.chars().collect();
    let pin_chars: Vec<char> = pin.chars().collect();
    if pin_chars.len() > hay_chars.len() {
        return 0;
    }
    let from = start.saturating_sub(1);
    for index in from..=hay_chars.len().saturating_sub(pin_chars.len()) {
        if hay_chars[index..index + pin_chars.len()] == pin_chars[..] {
            return index + 1;
        }
    }
    0
}

fn fn_concatenate(args: &[ArgValue]) -> EvaluatedValue {
    let mut res = String::new();
    for arg in args {
        for val in arg.flatten() {
            res.push_str(&val.to_display_string());
        }
    }
    EvaluatedValue::Text(res)
}

fn fn_left(args: &[ArgValue]) -> EvaluatedValue {
    if args.is_empty() {
        return EvaluatedValue::Text(String::new());
    }
    let text = args[0].flatten().into_iter().next().unwrap_or(EvaluatedValue::Empty).to_display_string();
    let num_chars = if args.len() > 1 {
        match args[1].flatten().into_iter().next() {
            Some(EvaluatedValue::Number(n)) => n as usize,
            _ => 1,
        }
    } else {
        1
    };

    let result: String = text.chars().take(num_chars).collect();
    EvaluatedValue::Text(result)
}

fn fn_right(args: &[ArgValue]) -> EvaluatedValue {
    if args.is_empty() {
        return EvaluatedValue::Text(String::new());
    }
    let text = args[0].flatten().into_iter().next().unwrap_or(EvaluatedValue::Empty).to_display_string();
    let num_chars = if args.len() > 1 {
        match args[1].flatten().into_iter().next() {
            Some(EvaluatedValue::Number(n)) => n as usize,
            _ => 1,
        }
    } else {
        1
    };

    let char_count = text.chars().count();
    let skip = if char_count > num_chars { char_count - num_chars } else { 0 };
    let result: String = text.chars().skip(skip).collect();
    EvaluatedValue::Text(result)
}

fn fn_mid(args: &[ArgValue]) -> EvaluatedValue {
    if args.len() < 3 {
        return EvaluatedValue::Error("VALUE! MID requires text, start_num, num_chars".to_string());
    }
    let text = args[0].flatten().into_iter().next().unwrap_or(EvaluatedValue::Empty).to_display_string();
    let start_num = match args[1].flatten().into_iter().next() {
        Some(EvaluatedValue::Number(n)) => n as usize,
        _ => return EvaluatedValue::Error("VALUE! Invalid start_num in MID".to_string()),
    };
    let num_chars = match args[2].flatten().into_iter().next() {
        Some(EvaluatedValue::Number(n)) => n as usize,
        _ => return EvaluatedValue::Error("VALUE! Invalid num_chars in MID".to_string()),
    };

    if start_num == 0 {
        return EvaluatedValue::Error("VALUE! start_num must be >= 1".to_string());
    }

    let result: String = text.chars().skip(start_num - 1).take(num_chars).collect();
    EvaluatedValue::Text(result)
}

fn fn_len(args: &[ArgValue]) -> EvaluatedValue {
    if args.is_empty() {
        return EvaluatedValue::Number(0.0);
    }
    let text = args[0].flatten().into_iter().next().unwrap_or(EvaluatedValue::Empty).to_display_string();
    EvaluatedValue::Number(text.chars().count() as f64)
}

fn fn_trim(args: &[ArgValue]) -> EvaluatedValue {
    if args.is_empty() {
        return EvaluatedValue::Text(String::new());
    }
    let text = args[0].flatten().into_iter().next().unwrap_or(EvaluatedValue::Empty).to_display_string();
    let trimmed = text.split_whitespace().collect::<Vec<&str>>().join(" ");
    EvaluatedValue::Text(trimmed)
}

fn fn_upper(args: &[ArgValue]) -> EvaluatedValue {
    if args.is_empty() {
        return EvaluatedValue::Text(String::new());
    }
    let text = args[0].flatten().into_iter().next().unwrap_or(EvaluatedValue::Empty).to_display_string();
    EvaluatedValue::Text(text.to_uppercase())
}

fn fn_lower(args: &[ArgValue]) -> EvaluatedValue {
    if args.is_empty() {
        return EvaluatedValue::Text(String::new());
    }
    let text = args[0].flatten().into_iter().next().unwrap_or(EvaluatedValue::Empty).to_display_string();
    EvaluatedValue::Text(text.to_lowercase())
}

fn fn_substitute(args: &[ArgValue]) -> EvaluatedValue {
    if args.len() < 3 {
        return EvaluatedValue::Error("VALUE! SUBSTITUTE requires text, old_text, new_text".to_string());
    }
    let text = args[0].flatten().into_iter().next().unwrap_or(EvaluatedValue::Empty).to_display_string();
    let old_text = args[1].flatten().into_iter().next().unwrap_or(EvaluatedValue::Empty).to_display_string();
    let new_text = args[2].flatten().into_iter().next().unwrap_or(EvaluatedValue::Empty).to_display_string();

    if old_text.is_empty() {
        return EvaluatedValue::Error("VALUE! SUBSTITUTE old_text cannot be empty".to_string());
    }
    EvaluatedValue::Text(text.replace(&old_text, &new_text))
}

fn fn_value(args: &[ArgValue]) -> EvaluatedValue {
    if args.is_empty() {
        return EvaluatedValue::Error("VALUE! VALUE requires text".to_string());
    }
    let text = text_of(args, 0);
    let cleaned = text.trim().replace(',', "").replace('$', "").replace('%', "");
    if let Ok(number) = cleaned.parse::<f64>() {
        let scale = if text.contains('%') { 0.01 } else { 1.0 };
        EvaluatedValue::Number(number * scale)
    } else {
        EvaluatedValue::Error("VALUE! VALUE could not read the text".to_string())
    }
}

fn fn_find(args: &[ArgValue]) -> EvaluatedValue {
    if args.len() < 2 {
        return EvaluatedValue::Error("VALUE! FIND requires find_text and within_text".to_string());
    }
    let start = number_of(args, 2).unwrap_or(1.0).max(1.0) as usize;
    match position_of(&text_of(args, 1), &text_of(args, 0), start, false) {
        0 => EvaluatedValue::Error("VALUE! FIND did not find the text".to_string()),
        position => EvaluatedValue::Number(position as f64),
    }
}

fn fn_search(args: &[ArgValue]) -> EvaluatedValue {
    if args.len() < 2 {
        return EvaluatedValue::Error("VALUE! SEARCH requires find_text and within_text".to_string());
    }
    let start = number_of(args, 2).unwrap_or(1.0).max(1.0) as usize;
    match position_of(&text_of(args, 1), &text_of(args, 0), start, true) {
        0 => EvaluatedValue::Error("VALUE! SEARCH did not find the text".to_string()),
        position => EvaluatedValue::Number(position as f64),
    }
}

fn fn_replace(args: &[ArgValue]) -> EvaluatedValue {
    if args.len() < 4 {
        return EvaluatedValue::Error("VALUE! REPLACE requires text, start, count and new text".to_string());
    }
    let text = text_of(args, 0);
    let start = number_of(args, 1).unwrap_or(1.0).max(1.0) as usize;
    let count = number_of(args, 2).unwrap_or(0.0).max(0.0) as usize;
    let new_text = text_of(args, 3);

    let chars: Vec<char> = text.chars().collect();
    let head: String = chars.iter().take(start - 1).collect();
    let tail: String = chars.iter().skip(start - 1 + count).collect();
    EvaluatedValue::Text(format!("{}{}{}", head, new_text, tail))
}

fn fn_textjoin(args: &[ArgValue]) -> EvaluatedValue {
    if args.len() < 2 {
        return EvaluatedValue::Error("VALUE! TEXTJOIN requires a delimiter".to_string());
    }
    let delimiter = text_of(args, 0);
    let ignore_empty = match first(args, 1) {
        EvaluatedValue::Boolean(b) => b,
        EvaluatedValue::Number(n) => n != 0.0,
        _ => false,
    };
    let mut parts: Vec<String> = Vec::new();
    for arg in &args[2..] {
        for value in arg.flatten() {
            let text = value.to_display_string();
            if ignore_empty && text.is_empty() {
                continue;
            }
            parts.push(text);
        }
    }
    EvaluatedValue::Text(parts.join(&delimiter))
}

fn fn_exact(args: &[ArgValue]) -> EvaluatedValue {
    EvaluatedValue::Boolean(text_of(args, 0) == text_of(args, 1))
}

fn fn_text(args: &[ArgValue]) -> EvaluatedValue {
    if args.len() < 2 {
        return EvaluatedValue::Error("VALUE! TEXT requires a value and a format".to_string());
    }
    let format = text_of(args, 1);
    let value = first(args, 0);
    match value {
        EvaluatedValue::Number(number) => match super::numfmt::format_number(number, &format) {
            Some(text) => EvaluatedValue::Text(text),
            None => EvaluatedValue::Text(number.to_string()),
        },
        EvaluatedValue::Empty => EvaluatedValue::Text(String::new()),
        other => EvaluatedValue::Text(other.to_display_string()),
    }
}
