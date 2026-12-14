use super::{ArgValue, FunctionRegistry};
use crate::model::cell::EvaluatedValue;

enum Criterion {
    Numeric { op: String, value: f64 },
    Exact { value: String },
}

fn parse_criterion(input: &str) -> Criterion {
    let trimmed = input.trim();
    let ops = ["<=", ">=", "<>", "=", ">", "<"];
    for op in ops {
        if trimmed.starts_with(op) {
            let rest = trimmed[op.len()..].trim();
            if let Ok(num) = rest.parse::<f64>() {
                return Criterion::Numeric {
                    op: op.to_string(),
                    value: num,
                };
            }
        }
    }
    Criterion::Exact {
        value: trimmed.to_string(),
    }
}

/// Compare a cell's evaluated value against a criterion string.
fn criterion_matches(value: &EvaluatedValue, criterion: &Criterion) -> bool {
    match criterion {
        Criterion::Numeric { op, value: target } => {
            let n = match value {
                EvaluatedValue::Number(n) => *n,
                _ => return false,
            };
            match op.as_str() {
                "=" => n == *target,
                "<>" => n != *target,
                ">" => n > *target,
                ">=" => n >= *target,
                "<" => n < *target,
                "<=" => n <= *target,
                _ => false,
            }
        }
        Criterion::Exact { value: target } => {
            match value {
                EvaluatedValue::Number(n) => match target.trim().parse::<f64>() {
                    Ok(t) => *n == t,
                    Err(_) => false,
                },
                other => other.to_display_string().eq_ignore_ascii_case(target),
            }
        }
    }
}

pub fn register(registry: &mut FunctionRegistry) {
    registry.register("SUM", fn_sum);
    registry.register("AVERAGE", fn_average);
    registry.register("MIN", fn_min);
    registry.register("MAX", fn_max);
    registry.register("COUNT", fn_count);
    registry.register("COUNTA", fn_counta);
    registry.register("ROUND", fn_round);
    registry.register("ROUNDUP", fn_roundup);
    registry.register("ROUNDDOWN", fn_rounddown);
    registry.register("ABS", fn_abs);
    registry.register("PRODUCT", fn_product);
    registry.register("POWER", fn_power);
    registry.register("SQRT", fn_sqrt);
    registry.register("MOD", fn_mod);
    registry.register("INT", fn_int);
    registry.register("SUMIF", fn_sumif);
    registry.register("COUNTIF", fn_countif);
    registry.register("SUMIFS", fn_sumifs);
    registry.register("COUNTIFS", fn_countifs);
    registry.register("AVERAGEIF", fn_averageif);
    registry.register("RAND", fn_rand);
    registry.register("RANDBETWEEN", fn_randbetween);
    registry.register("ROWS", fn_rows);
    registry.register("COLUMNS", fn_columns);
}

fn fn_rows(args: &[ArgValue]) -> EvaluatedValue {
    match args.first() {
        Some(ArgValue::Range(rows)) => EvaluatedValue::Number(rows.len() as f64),
        _ => EvaluatedValue::Number(1.0),
    }
}

fn fn_columns(args: &[ArgValue]) -> EvaluatedValue {
    match args.first() {
        Some(ArgValue::Range(rows)) => {
            EvaluatedValue::Number(rows.first().map(|line| line.len()).unwrap_or(0) as f64)
        }
        _ => EvaluatedValue::Number(1.0),
    }
}

fn round_to(number: f64, digits: i32, mode: fn(f64) -> f64) -> f64 {
    let multiplier = 10.0_f64.powi(digits);
    mode(number * multiplier) / multiplier
}

fn fn_sum(args: &[ArgValue]) -> EvaluatedValue {
    let mut total = 0.0;
    for arg in args {
        for val in arg.flatten() {
            if let EvaluatedValue::Number(n) = val {
                total += n;
            }
        }
    }
    EvaluatedValue::Number(total)
}

fn fn_average(args: &[ArgValue]) -> EvaluatedValue {
    let mut total = 0.0;
    let mut count = 0;
    for arg in args {
        for val in arg.flatten() {
            if let EvaluatedValue::Number(n) = val {
                total += n;
                count += 1;
            }
        }
    }
    if count == 0 {
        EvaluatedValue::Error("DIV/0!".to_string())
    } else {
        EvaluatedValue::Number(total / count as f64)
    }
}

fn fn_min(args: &[ArgValue]) -> EvaluatedValue {
    let mut min_val: Option<f64> = None;
    for arg in args {
        for val in arg.flatten() {
            if let EvaluatedValue::Number(n) = val {
                min_val = Some(min_val.map_or(n, |m| m.min(n)));
            }
        }
    }
    match min_val {
        Some(v) => EvaluatedValue::Number(v),
        None => EvaluatedValue::Number(0.0),
    }
}

fn fn_max(args: &[ArgValue]) -> EvaluatedValue {
    let mut max_val: Option<f64> = None;
    for arg in args {
        for val in arg.flatten() {
            if let EvaluatedValue::Number(n) = val {
                max_val = Some(max_val.map_or(n, |m| m.max(n)));
            }
        }
    }
    match max_val {
        Some(v) => EvaluatedValue::Number(v),
        None => EvaluatedValue::Number(0.0),
    }
}

fn fn_count(args: &[ArgValue]) -> EvaluatedValue {
    let mut count = 0;
    for arg in args {
        for val in arg.flatten() {
            if let EvaluatedValue::Number(_) = val {
                count += 1;
            }
        }
    }
    EvaluatedValue::Number(count as f64)
}

fn fn_counta(args: &[ArgValue]) -> EvaluatedValue {
    let mut count = 0;
    for arg in args {
        for val in arg.flatten() {
            if val != EvaluatedValue::Empty {
                count += 1;
            }
        }
    }
    EvaluatedValue::Number(count as f64)
}

fn fn_round(args: &[ArgValue]) -> EvaluatedValue {
    if args.is_empty() {
        return EvaluatedValue::Error("VALUE! ROUND requires arguments".to_string());
    }
    let number = match args[0].flatten().first() {
        Some(EvaluatedValue::Number(n)) => *n,
        _ => return EvaluatedValue::Error("VALUE! Invalid number in ROUND".to_string()),
    };
    let digits = if args.len() > 1 {
        match args[1].flatten().first() {
            Some(EvaluatedValue::Number(n)) => *n as i32,
            _ => 0,
        }
    } else {
        0
    };

    let multiplier = 10.0_f64.powi(digits);
    let rounded = (number * multiplier).round() / multiplier;
    EvaluatedValue::Number(rounded)
}

fn fn_roundup(args: &[ArgValue]) -> EvaluatedValue {
    if args.is_empty() {
        return EvaluatedValue::Error("VALUE! ROUNDUP requires arguments".to_string());
    }
    let number = match args[0].flatten().first() {
        Some(EvaluatedValue::Number(n)) => *n,
        _ => return EvaluatedValue::Error("VALUE! Invalid number in ROUNDUP".to_string()),
    };
    let digits = if args.len() > 1 {
        match args[1].flatten().first() {
            Some(EvaluatedValue::Number(n)) => *n as i64,
            _ => 0,
        }
    } else {
        0
    };
    EvaluatedValue::Number(round_to(number, digits as i32, |x| x.ceil()))
}

fn fn_rounddown(args: &[ArgValue]) -> EvaluatedValue {
    if args.is_empty() {
        return EvaluatedValue::Error("VALUE! ROUNDDOWN requires arguments".to_string());
    }
    let number = match args[0].flatten().first() {
        Some(EvaluatedValue::Number(n)) => *n,
        _ => return EvaluatedValue::Error("VALUE! Invalid number in ROUNDDOWN".to_string()),
    };
    let digits = if args.len() > 1 {
        match args[1].flatten().first() {
            Some(EvaluatedValue::Number(n)) => *n as i64,
            _ => 0,
        }
    } else {
        0
    };
    EvaluatedValue::Number(round_to(number, digits as i32, |x| x.floor()))
}

fn fn_abs(args: &[ArgValue]) -> EvaluatedValue {
    if args.is_empty() {
        return EvaluatedValue::Error("VALUE! ABS requires 1 argument".to_string());
    }
    match args[0].flatten().first() {
        Some(EvaluatedValue::Number(n)) => EvaluatedValue::Number(n.abs()),
        _ => EvaluatedValue::Error("VALUE! Invalid number in ABS".to_string()),
    }
}

fn fn_product(args: &[ArgValue]) -> EvaluatedValue {
    let mut prod = 1.0;
    let mut has_value = false;
    for arg in args {
        for val in arg.flatten() {
            if let EvaluatedValue::Number(n) = val {
                prod *= n;
                has_value = true;
            }
        }
    }
    if has_value {
        EvaluatedValue::Number(prod)
    } else {
        EvaluatedValue::Number(0.0)
    }
}

fn fn_power(args: &[ArgValue]) -> EvaluatedValue {
    if args.len() < 2 {
        return EvaluatedValue::Error("VALUE! POWER requires number and power".to_string());
    }
    let base = match args[0].flatten().first() {
        Some(EvaluatedValue::Number(n)) => *n,
        _ => return EvaluatedValue::Error("VALUE! Invalid base in POWER".to_string()),
    };
    let exp = match args[1].flatten().first() {
        Some(EvaluatedValue::Number(n)) => *n,
        _ => return EvaluatedValue::Error("VALUE! Invalid power in POWER".to_string()),
    };
    EvaluatedValue::Number(base.powf(exp))
}

fn fn_sqrt(args: &[ArgValue]) -> EvaluatedValue {
    if args.is_empty() {
        return EvaluatedValue::Error("VALUE! SQRT requires 1 argument".to_string());
    }
    match args[0].flatten().first() {
        Some(EvaluatedValue::Number(n)) if *n >= 0.0 => EvaluatedValue::Number(n.sqrt()),
        Some(_) => EvaluatedValue::Error("NUM! SQRT negative input".to_string()),
        _ => EvaluatedValue::Error("VALUE! Invalid number in SQRT".to_string()),
    }
}

fn fn_mod(args: &[ArgValue]) -> EvaluatedValue {
    if args.len() < 2 {
        return EvaluatedValue::Error("VALUE! MOD requires number and divisor".to_string());
    }
    let n = match args[0].flatten().first() {
        Some(EvaluatedValue::Number(x)) => *x,
        _ => return EvaluatedValue::Error("VALUE! Invalid number in MOD".to_string()),
    };
    let d = match args[1].flatten().first() {
        Some(EvaluatedValue::Number(x)) => *x,
        _ => return EvaluatedValue::Error("VALUE! Invalid divisor in MOD".to_string()),
    };
    if d == 0.0 {
        return EvaluatedValue::Error("DIV/0! MOD by zero".to_string());
    }
    EvaluatedValue::Number(n % d)
}

fn fn_int(args: &[ArgValue]) -> EvaluatedValue {
    if args.is_empty() {
        return EvaluatedValue::Error("VALUE! INT requires 1 argument".to_string());
    }
    match args[0].flatten().first() {
        Some(EvaluatedValue::Number(n)) => EvaluatedValue::Number(n.floor()),
        _ => EvaluatedValue::Error("VALUE! Invalid number in INT".to_string()),
    }
}

fn fn_sumif(args: &[ArgValue]) -> EvaluatedValue {
    if args.len() < 2 {
        return EvaluatedValue::Error("VALUE! SUMIF requires range and criteria".to_string());
    }
    let range = match &args[0] {
        ArgValue::Range(rows) => rows.clone(),
        _ => return EvaluatedValue::Error("VALUE! SUMIF first argument must be a range".to_string()),
    };
    let crit_str = match args[1].flatten().into_iter().next() {
        Some(v) => v.to_display_string(),
        None => return EvaluatedValue::Number(0.0),
    };
    let criterion = parse_criterion(&crit_str);

    let sum_range = if args.len() > 2 {
        match &args[2] {
            ArgValue::Range(rows) => Some(rows.clone()),
            _ => None,
        }
    } else {
        None
    };

    let mut total = 0.0f64;
    let mut row_idx = 0usize;
    for row in &range {
        let mut col_idx = 0usize;
        for val in row {
            if criterion_matches(val, &criterion) {
                match &sum_range {
                    Some(srows) => {
                        if row_idx < srows.len() && col_idx < srows[row_idx].len() {
                            if let EvaluatedValue::Number(n) = srows[row_idx][col_idx] {
                                total += n;
                            }
                        }
                    }
                    None => {
                        if let EvaluatedValue::Number(n) = val {
                            total += n;
                        }
                    }
                }
            }
            col_idx += 1;
        }
        row_idx += 1;
    }
    EvaluatedValue::Number(total)
}

fn range_rows(arg: &ArgValue) -> Option<Vec<Vec<EvaluatedValue>>> {
    match arg {
        ArgValue::Range(rows) => Some(rows.clone()),
        _ => None,
    }
}

fn criterion_of(arg: &ArgValue) -> Criterion {
    let text = arg
        .flatten()
        .into_iter()
        .next()
        .map(|value| value.to_display_string())
        .unwrap_or_default();
    parse_criterion(&text)
}

/// The criterion ranges of SUMIFS, COUNTIFS and AVERAGEIF-like calls.
fn criterion_pairs(args: &[ArgValue], start: usize) -> Option<Vec<(Vec<Vec<EvaluatedValue>>, Criterion)>> {
    let mut pairs = Vec::new();
    let mut index = start;
    while index + 1 < args.len() {
        let rows = range_rows(&args[index])?;
        pairs.push((rows, criterion_of(&args[index + 1])));
        index += 2;
    }
    if pairs.is_empty() {
        None
    } else {
        Some(pairs)
    }
}

fn matches_every(pairs: &[(Vec<Vec<EvaluatedValue>>, Criterion)], row: usize, col: usize) -> bool {
    pairs.iter().all(|(rows, criterion)| match rows.get(row).and_then(|line| line.get(col)) {
        Some(value) => criterion_matches(value, criterion),
        None => false,
    })
}

fn fn_sumifs(args: &[ArgValue]) -> EvaluatedValue {
    if args.len() < 3 {
        return EvaluatedValue::Error("VALUE! SUMIFS requires sum_range and criteria".to_string());
    }
    let sum_range = match range_rows(&args[0]) {
        Some(rows) => rows,
        None => return EvaluatedValue::Error("VALUE! SUMIFS first argument must be a range".to_string()),
    };
    let pairs = match criterion_pairs(args, 1) {
        Some(pairs) => pairs,
        None => return EvaluatedValue::Error("VALUE! SUMIFS needs range and criteria pairs".to_string()),
    };

    let mut total = 0.0;
    for (row_index, line) in sum_range.iter().enumerate() {
        for (col_index, value) in line.iter().enumerate() {
            if matches_every(&pairs, row_index, col_index) {
                if let EvaluatedValue::Number(number) = value {
                    total += number;
                }
            }
        }
    }
    EvaluatedValue::Number(total)
}

fn fn_countifs(args: &[ArgValue]) -> EvaluatedValue {
    let pairs = match criterion_pairs(args, 0) {
        Some(pairs) => pairs,
        None => return EvaluatedValue::Error("VALUE! COUNTIFS needs range and criteria pairs".to_string()),
    };
    let height = pairs[0].0.len();
    let width = pairs[0].0.first().map(|line| line.len()).unwrap_or(0);
    let mut count = 0usize;
    for row_index in 0..height {
        for col_index in 0..width {
            if matches_every(&pairs, row_index, col_index) {
                count += 1;
            }
        }
    }
    EvaluatedValue::Number(count as f64)
}

fn fn_averageif(args: &[ArgValue]) -> EvaluatedValue {
    if args.len() < 2 {
        return EvaluatedValue::Error("VALUE! AVERAGEIF requires range and criteria".to_string());
    }
    let range = match range_rows(&args[0]) {
        Some(rows) => rows,
        None => return EvaluatedValue::Error("VALUE! AVERAGEIF first argument must be a range".to_string()),
    };
    let criterion = criterion_of(&args[1]);
    let average_range = if args.len() > 2 {
        range_rows(&args[2]).unwrap_or_else(|| range.clone())
    } else {
        range.clone()
    };

    let mut total = 0.0;
    let mut count = 0u32;
    for (row_index, line) in range.iter().enumerate() {
        for (col_index, value) in line.iter().enumerate() {
            if !criterion_matches(value, &criterion) {
                continue;
            }
            if let Some(EvaluatedValue::Number(number)) = average_range
                .get(row_index)
                .and_then(|line| line.get(col_index))
            {
                total += number;
                count += 1;
            }
        }
    }
    if count == 0 {
        EvaluatedValue::Error("DIV/0! AVERAGEIF found no numbers".to_string())
    } else {
        EvaluatedValue::Number(total / count as f64)
    }
}

/// A cheap random number in [0, 1). Uses the clock, so no extra crate is needed.
fn random_fraction() -> f64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.subsec_nanos() as u64 ^ d.as_secs())
        .unwrap_or(0);
    let mut x = nanos.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    x ^= x >> 33;
    x = x.wrapping_mul(0xff51afd7ed558ccd);
    x ^= x >> 33;
    (x >> 11) as f64 / (1u64 << 53) as f64
}

fn fn_rand(_args: &[ArgValue]) -> EvaluatedValue {
    EvaluatedValue::Number(random_fraction())
}

fn fn_randbetween(args: &[ArgValue]) -> EvaluatedValue {
    if args.len() < 2 {
        return EvaluatedValue::Error("VALUE! RANDBETWEEN requires bottom and top".to_string());
    }
    let bottom = match args[0].flatten().into_iter().next() {
        Some(EvaluatedValue::Number(n)) => n.ceil(),
        _ => return EvaluatedValue::Error("VALUE! Invalid bottom in RANDBETWEEN".to_string()),
    };
    let top = match args[1].flatten().into_iter().next() {
        Some(EvaluatedValue::Number(n)) => n.floor(),
        _ => return EvaluatedValue::Error("VALUE! Invalid top in RANDBETWEEN".to_string()),
    };
    if top < bottom {
        return EvaluatedValue::Error("NUM! RANDBETWEEN top below bottom".to_string());
    }
    let span = top - bottom + 1.0;
    EvaluatedValue::Number(bottom + (random_fraction() * span).floor())
}

fn fn_countif(args: &[ArgValue]) -> EvaluatedValue {
    if args.len() < 2 {
        return EvaluatedValue::Error("VALUE! COUNTIF requires range and criteria".to_string());
    }
    let range = match &args[0] {
        ArgValue::Range(rows) => rows.clone(),
        _ => return EvaluatedValue::Error("VALUE! COUNTIF first argument must be a range".to_string()),
    };
    let crit_str = match args[1].flatten().into_iter().next() {
        Some(v) => v.to_display_string(),
        None => return EvaluatedValue::Number(0.0),
    };
    let criterion = parse_criterion(&crit_str);

    let mut count = 0usize;
    for row in &range {
        for val in row {
            if criterion_matches(val, &criterion) {
                count += 1;
            }
        }
    }
    EvaluatedValue::Number(count as f64)
}
