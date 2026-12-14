//! A small number and date formatter for the `TEXT()` function.
//!
//! It covers the formats that show up in real sheets: `0`, `0.00`, `#,##0`,
//! `0%`, `$#,##0.00`, `yyyy-mm-dd`, `dd/mm/yyyy hh:mm` and `@`.
//! Unknown formats return `None`, and the caller falls back to the plain value.

use chrono::{Datelike, NaiveDate};

/// Remove the quote marks that hold literal text, keeping the text.
fn strip_quotes(format: &str) -> String {
    let mut out = String::new();
    let mut chars = format.chars();
    while let Some(ch) = chars.next() {
        match ch {
            '"' => {}
            '\\' => {
                if let Some(next) = chars.next() {
                    out.push(next);
                }
            }
            _ => out.push(ch),
        }
    }
    out
}

fn month_short(month: u32) -> &'static str {
    ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"]
        [(month.saturating_sub(1) as usize).min(11)]
}

fn month_long(month: u32) -> &'static str {
    [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ][(month.saturating_sub(1) as usize).min(11)]
}

fn weekday_short(date: NaiveDate) -> &'static str {
    ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"][date.weekday().num_days_from_monday() as usize]
}

fn weekday_long(date: NaiveDate) -> &'static str {
    [
        "Monday",
        "Tuesday",
        "Wednesday",
        "Thursday",
        "Friday",
        "Saturday",
        "Sunday",
    ][date.weekday().num_days_from_monday() as usize]
}

/// True when the next letter after a short run of separators is `s`, which means
/// an `m` run in front of it is minutes, not a month.
fn next_letter_is_s(chars: &[char], mut index: usize) -> bool {
    while index < chars.len() && matches!(chars[index], ':' | ' ' | '.') {
        index += 1;
    }
    index < chars.len() && chars[index].to_ascii_lowercase() == 's'
}

/// Format a spreadsheet day serial as a date or a time.
pub fn format_date(serial: f64, format: &str) -> String {
    let base = match NaiveDate::from_ymd_opt(1899, 12, 30) {
        Some(date) => date,
        None => return String::new(),
    };
    let days = serial.floor() as i64;
    let date = base + chrono::Duration::days(days);
    let fraction = serial - serial.floor();
    let seconds = (fraction * 86400.0).round() as i64;
    let hour = (seconds / 3600) % 24;
    let minute = (seconds % 3600) / 60;
    let second = seconds % 60;

    let lower = format.to_ascii_lowercase();
    let has_ampm = lower.contains("am/pm");
    let chars: Vec<char> = format.chars().collect();
    let lower_chars: Vec<char> = lower.chars().collect();
    let mut out = String::new();
    let mut index = 0;
    let mut after_hour = false;

    while index < chars.len() {
        let ch = chars[index];
        let lower_ch = ch.to_ascii_lowercase();

        if lower_ch == 'a' && lower_chars[index..].starts_with(&['a', 'm', '/', 'p', 'm']) {
            out.push_str(if hour < 12 { "AM" } else { "PM" });
            index += 5;
            continue;
        }

        if "ymdhs".contains(lower_ch) {
            let mut end = index;
            while end < chars.len() && chars[end].to_ascii_lowercase() == lower_ch {
                end += 1;
            }
            let run = end - index;
            match lower_ch {
                'y' => {
                    if run >= 4 {
                        out.push_str(&format!("{:04}", date.year()));
                    } else {
                        out.push_str(&format!("{:02}", date.year().rem_euclid(100)));
                    }
                }
                'm' => {
                    let is_minutes = after_hour || next_letter_is_s(&chars, end);
                    if is_minutes {
                        out.push_str(&format!("{:0width$}", minute, width = run.min(2)));
                    } else {
                        match run {
                            1 => out.push_str(&date.month().to_string()),
                            2 => out.push_str(&format!("{:02}", date.month())),
                            3 => out.push_str(month_short(date.month())),
                            _ => out.push_str(month_long(date.month())),
                        }
                    }
                }
                'd' => match run {
                    1 => out.push_str(&date.day().to_string()),
                    2 => out.push_str(&format!("{:02}", date.day())),
                    3 => out.push_str(weekday_short(date)),
                    _ => out.push_str(weekday_long(date)),
                },
                'h' => {
                    let shown = if has_ampm {
                        let twelve = hour % 12;
                        if twelve == 0 {
                            12
                        } else {
                            twelve
                        }
                    } else {
                        hour
                    };
                    out.push_str(&format!("{:0width$}", shown, width = run.min(2)));
                }
                _ => out.push_str(&format!("{:0width$}", second, width = run.min(2))),
            }
            after_hour = lower_ch == 'h';
            index = end;
            continue;
        }

        out.push(ch);
        index += 1;
    }

    out
}

fn group_thousands(digits: &str) -> String {
    let mut out = String::new();
    let count = digits.chars().filter(|c| c.is_ascii_digit()).count();
    let mut seen = 0usize;
    for ch in digits.chars() {
        if ch.is_ascii_digit() {
            if seen > 0 && (count - seen) % 3 == 0 {
                out.push(',');
            }
            seen += 1;
        }
        out.push(ch);
    }
    out
}

/// Format a number with a format code. `None` means "show the plain value".
pub fn format_number(value: f64, format: &str) -> Option<String> {
    let clean = strip_quotes(format);
    let lower = clean.to_ascii_lowercase();
    if clean.trim().is_empty() || clean.contains('@') || lower.contains("general") {
        return None;
    }
    if lower.contains('y')
        || lower.contains('d')
        || (lower.contains('h') && lower.contains(':'))
        || lower.contains("am/pm")
    {
        return Some(format_date(value, &clean));
    }

    let sections: Vec<&str> = clean.split(';').collect();
    let pattern = if value < 0.0 && sections.len() > 1 {
        sections[1]
    } else if value == 0.0 && sections.len() > 2 {
        sections[2]
    } else {
        sections[0]
    };

    let mut number = value.abs();
    let percent = pattern.contains('%');
    if percent {
        number *= 100.0;
    }

    let chars: Vec<char> = pattern.chars().collect();
    let first = chars.iter().position(|c| matches!(c, '0' | '#' | '?'))?;
    let last = chars.iter().rposition(|c| matches!(c, '0' | '#' | '?'))?;
    let prefix: String = chars[..first].iter().collect();
    let suffix: String = chars[last + 1..].iter().collect();
    let body: String = chars[first..=last].iter().collect();

    let decimals = match body.find('.') {
        Some(dot) => body[dot + 1..]
            .chars()
            .filter(|c| matches!(c, '0' | '#' | '?'))
            .count(),
        None => 0,
    };
    let grouping = body.contains(',');
    let integer_part = body.split('.').next().unwrap_or("");
    let min_integer_digits = integer_part.chars().filter(|c| *c == '0').count();

    let rendered = format!("{:.*}", decimals, number);
    let (whole, fraction) = match rendered.split_once('.') {
        Some((a, b)) => (a.to_string(), Some(b.to_string())),
        None => (rendered, None),
    };
    let mut padded = whole;
    while padded.chars().filter(|c| c.is_ascii_digit()).count() < min_integer_digits {
        padded.insert(0, '0');
    }
    if grouping {
        padded = group_thousands(&padded);
    }
    let rendered = match fraction {
        Some(f) => format!("{}.{}", padded, f),
        None => padded,
    };

    let mut out = String::new();
    if value < 0.0 && sections.len() == 1 {
        out.push('-');
    }
    out.push_str(&prefix);
    out.push_str(&rendered);
    out.push_str(&suffix);
    if percent && !suffix.contains('%') {
        out.push('%');
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_with_places_and_grouping() {
        assert_eq!(format_number(1234.5, "#,##0.00").as_deref(), Some("1,234.50"));
        assert_eq!(format_number(7.0, "0").as_deref(), Some("7"));
        assert_eq!(format_number(7.0, "0.000").as_deref(), Some("7.000"));
        assert_eq!(format_number(-1234.5, "#,##0.00").as_deref(), Some("-1,234.50"));
    }

    #[test]
    fn percent_and_currency() {
        assert_eq!(format_number(0.126, "0%").as_deref(), Some("13%"));
        assert_eq!(format_number(12.5, "$#,##0.00").as_deref(), Some("$12.50"));
    }

    #[test]
    fn dates_and_times() {
        assert_eq!(format_date(46367.0, "yyyy-mm-dd"), "2026-12-11");
        assert_eq!(format_date(46367.0, "dd/mm/yyyy"), "11/12/2026");
        assert_eq!(format_date(46367.5, "yyyy-mm-dd hh:mm"), "2026-12-11 12:00");
        assert_eq!(format_date(46367.0, "ddd d mmm yyyy"), "Fri 11 Dec 2026");
    }

    #[test]
    fn unknown_format_falls_back() {
        assert_eq!(format_number(5.0, "General"), None);
        assert_eq!(format_number(5.0, "@"), None);
    }
}
