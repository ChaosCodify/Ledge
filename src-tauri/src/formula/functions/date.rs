use super::{ArgValue, FunctionRegistry};
use crate::model::cell::EvaluatedValue;
use chrono::{Datelike, Local, NaiveDate, Timelike};

pub fn register(registry: &mut FunctionRegistry) {
    registry.register("TODAY", fn_today);
    registry.register("NOW", fn_now);
    registry.register("DATE", fn_date);
    registry.register("YEAR", fn_year);
    registry.register("MONTH", fn_month);
    registry.register("DAY", fn_day);
    registry.register("HOUR", fn_hour);
    registry.register("MINUTE", fn_minute);
    registry.register("SECOND", fn_second);
    registry.register("WEEKDAY", fn_weekday);
    registry.register("EDATE", fn_edate);
    registry.register("EOMONTH", fn_eomonth);
    registry.register("NETWORKDAYS", fn_networkdays);
}

// Convert spreadsheet serial date (days since 1899-12-30) to NaiveDate
fn serial_to_date(serial: f64) -> Option<NaiveDate> {
    let days = serial.floor() as i64;
    NaiveDate::from_ymd_opt(1899, 12, 30).map(|base| base + chrono::Duration::days(days))
}

fn date_to_serial(year: i32, month: u32, day: u32) -> Option<f64> {
    let date = NaiveDate::from_ymd_opt(year, month, day)?;
    let base = NaiveDate::from_ymd_opt(1899, 12, 30)?;
    let days = (date - base).num_days();
    Some(days as f64)
}

fn fn_today(_args: &[ArgValue]) -> EvaluatedValue {
    let now = Local::now().date_naive();
    if let Some(serial) = date_to_serial(now.year(), now.month(), now.day()) {
        EvaluatedValue::Number(serial)
    } else {
        EvaluatedValue::Error("DATE! Failed to get TODAY".to_string())
    }
}

fn fn_now(_args: &[ArgValue]) -> EvaluatedValue {
    let now = Local::now();
    let date = now.date_naive();
    if let Some(day_serial) = date_to_serial(date.year(), date.month(), date.day()) {
        let time_fraction = (now.hour() as f64 * 3600.0 + now.minute() as f64 * 60.0 + now.second() as f64) / 86400.0;
        EvaluatedValue::Number(day_serial + time_fraction)
    } else {
        EvaluatedValue::Error("DATE! Failed to get NOW".to_string())
    }
}

fn fn_date(args: &[ArgValue]) -> EvaluatedValue {
    if args.len() < 3 {
        return EvaluatedValue::Error("VALUE! DATE requires year, month, day".to_string());
    }

    let year = match args[0].flatten().into_iter().next() {
        Some(EvaluatedValue::Number(n)) => n as i32,
        _ => return EvaluatedValue::Error("VALUE! Invalid year in DATE".to_string()),
    };
    let month = match args[1].flatten().into_iter().next() {
        Some(EvaluatedValue::Number(n)) => n as u32,
        _ => return EvaluatedValue::Error("VALUE! Invalid month in DATE".to_string()),
    };
    let day = match args[2].flatten().into_iter().next() {
        Some(EvaluatedValue::Number(n)) => n as u32,
        _ => return EvaluatedValue::Error("VALUE! Invalid day in DATE".to_string()),
    };

    if let Some(serial) = date_to_serial(year, month, day) {
        EvaluatedValue::Number(serial)
    } else {
        EvaluatedValue::Error("VALUE! Invalid date components".to_string())
    }
}

fn fn_year(args: &[ArgValue]) -> EvaluatedValue {
    if args.is_empty() {
        return EvaluatedValue::Error("VALUE! YEAR requires serial_number".to_string());
    }
    match args[0].flatten().into_iter().next() {
        Some(EvaluatedValue::Number(serial)) => {
            if let Some(date) = serial_to_date(serial) {
                EvaluatedValue::Number(date.year() as f64)
            } else {
                EvaluatedValue::Error("VALUE! Invalid date serial".to_string())
            }
        }
        _ => EvaluatedValue::Error("VALUE! Invalid date serial".to_string()),
    }
}

fn fn_month(args: &[ArgValue]) -> EvaluatedValue {
    if args.is_empty() {
        return EvaluatedValue::Error("VALUE! MONTH requires serial_number".to_string());
    }
    match args[0].flatten().into_iter().next() {
        Some(EvaluatedValue::Number(serial)) => {
            if let Some(date) = serial_to_date(serial) {
                EvaluatedValue::Number(date.month() as f64)
            } else {
                EvaluatedValue::Error("VALUE! Invalid date serial".to_string())
            }
        }
        _ => EvaluatedValue::Error("VALUE! Invalid date serial".to_string()),
    }
}

fn fn_day(args: &[ArgValue]) -> EvaluatedValue {
    if args.is_empty() {
        return EvaluatedValue::Error("VALUE! DAY requires serial_number".to_string());
    }
    match args[0].flatten().into_iter().next() {
        Some(EvaluatedValue::Number(serial)) => {
            if let Some(date) = serial_to_date(serial) {
                EvaluatedValue::Number(date.day() as f64)
            } else {
                EvaluatedValue::Error("VALUE! Invalid date serial".to_string())
            }
        }
        _ => EvaluatedValue::Error("VALUE! Invalid date serial".to_string()),
    }
}

fn first_number(args: &[ArgValue], index: usize) -> Option<f64> {
    match args.get(index).and_then(|arg| arg.flatten().into_iter().next()) {
        Some(EvaluatedValue::Number(n)) => Some(n),
        _ => None,
    }
}

/// Split a serial into a day and a whole-second count inside that day.
fn split_serial(serial: f64) -> (i64, u32) {
    let fraction = serial - serial.floor();
    let seconds = (fraction * 86400.0).round() as i64;
    (0, seconds.rem_euclid(86400) as u32)
}

fn fn_hour(args: &[ArgValue]) -> EvaluatedValue {
    match first_number(args, 0) {
        Some(serial) => EvaluatedValue::Number((split_serial(serial).1 / 3600) as f64),
        None => EvaluatedValue::Error("VALUE! HOUR needs a time value".to_string()),
    }
}

fn fn_minute(args: &[ArgValue]) -> EvaluatedValue {
    match first_number(args, 0) {
        Some(serial) => EvaluatedValue::Number(((split_serial(serial).1 % 3600) / 60) as f64),
        None => EvaluatedValue::Error("VALUE! MINUTE needs a time value".to_string()),
    }
}

fn fn_second(args: &[ArgValue]) -> EvaluatedValue {
    match first_number(args, 0) {
        Some(serial) => EvaluatedValue::Number((split_serial(serial).1 % 60) as f64),
        None => EvaluatedValue::Error("VALUE! SECOND needs a time value".to_string()),
    }
}

fn fn_weekday(args: &[ArgValue]) -> EvaluatedValue {
    let serial = match first_number(args, 0) {
        Some(value) => value,
        None => return EvaluatedValue::Error("VALUE! WEEKDAY needs a date".to_string()),
    };
    let date = match serial_to_date(serial) {
        Some(date) => date,
        None => return EvaluatedValue::Error("VALUE! WEEKDAY got a bad date".to_string()),
    };
    let kind = first_number(args, 1).unwrap_or(1.0) as i32;
    let sunday_first = date.weekday().num_days_from_sunday() as i32;
    let monday_first = date.weekday().num_days_from_monday() as i32;
    let answer = match kind {
        2 => monday_first + 1,
        3 => monday_first,
        _ => sunday_first + 1,
    };
    EvaluatedValue::Number(answer as f64)
}

/// Add whole months and clamp the day to the end of the shorter month.
fn add_months(date: NaiveDate, months: i32) -> Option<NaiveDate> {
    let total = date.year() * 12 + date.month0() as i32 + months;
    let year = total.div_euclid(12);
    let month = total.rem_euclid(12) as u32 + 1;
    let wanted_day = date.day();
    for day in (1..=wanted_day).rev() {
        if let Some(next) = NaiveDate::from_ymd_opt(year, month, day) {
            return Some(next);
        }
    }
    None
}

fn fn_edate(args: &[ArgValue]) -> EvaluatedValue {
    let serial = match first_number(args, 0) {
        Some(value) => value,
        None => return EvaluatedValue::Error("VALUE! EDATE needs a date".to_string()),
    };
    let months = first_number(args, 1).unwrap_or(0.0) as i32;
    let date = match serial_to_date(serial).and_then(|d| add_months(d, months)) {
        Some(date) => date,
        None => return EvaluatedValue::Error("VALUE! EDATE got a bad date".to_string()),
    };
    match date_to_serial(date.year(), date.month(), date.day()) {
        Some(value) => EvaluatedValue::Number(value),
        None => EvaluatedValue::Error("VALUE! EDATE got a bad date".to_string()),
    }
}

fn fn_eomonth(args: &[ArgValue]) -> EvaluatedValue {
    let serial = match first_number(args, 0) {
        Some(value) => value,
        None => return EvaluatedValue::Error("VALUE! EOMONTH needs a date".to_string()),
    };
    let months = first_number(args, 1).unwrap_or(0.0) as i32;
    let last_day = serial_to_date(serial)
        .and_then(|date| add_months(date.with_day(1)?, months))
        .and_then(|first| add_months(first, 1))
        .map(|next| next - chrono::Duration::days(1));
    match last_day.and_then(|date| date_to_serial(date.year(), date.month(), date.day())) {
        Some(value) => EvaluatedValue::Number(value),
        None => EvaluatedValue::Error("VALUE! EOMONTH got a bad date".to_string()),
    }
}

fn fn_networkdays(args: &[ArgValue]) -> EvaluatedValue {
    let start = match first_number(args, 0) {
        Some(value) => value,
        None => return EvaluatedValue::Error("VALUE! NETWORKDAYS needs a start date".to_string()),
    };
    let end = match first_number(args, 1) {
        Some(value) => value,
        None => return EvaluatedValue::Error("VALUE! NETWORKDAYS needs an end date".to_string()),
    };
    let (first, last) = if start <= end { (start, end) } else { (end, start) };
    let mut holidays: Vec<i64> = Vec::new();
    if let Some(arg) = args.get(2) {
        for value in arg.flatten() {
            if let EvaluatedValue::Number(n) = value {
                holidays.push(n.floor() as i64);
            }
        }
    }

    let first_day = first.floor() as i64;
    let last_day = last.floor() as i64;
    let mut count = 0i64;
    for day in first_day..=last_day {
        let date = match serial_to_date(day as f64) {
            Some(date) => date,
            None => continue,
        };
        let weekend = matches!(date.weekday(), chrono::Weekday::Sat | chrono::Weekday::Sun);
        if !weekend && !holidays.contains(&day) {
            count += 1;
        }
    }
    EvaluatedValue::Number(count as f64)
}
