use super::{ArgValue, FunctionRegistry};
use crate::model::cell::EvaluatedValue;

pub fn register(registry: &mut FunctionRegistry) {
    registry.register("VLOOKUP", fn_vlookup);
    registry.register("HLOOKUP", fn_hlookup);
    registry.register("INDEX", fn_index);
    registry.register("MATCH", fn_match);
    registry.register("LOOKUP", fn_lookup);
    registry.register("XLOOKUP", fn_xlookup);
}

/// True when the caller asked for an exact match. Excel defaults to the
/// approximate match when the 4th argument is missing.
fn exact_requested(args: &[ArgValue], index: usize) -> bool {
    match args.get(index).and_then(|arg| arg.flatten().into_iter().next()) {
        Some(EvaluatedValue::Boolean(flag)) => !flag,
        Some(EvaluatedValue::Number(n)) => n == 0.0,
        Some(EvaluatedValue::Text(text)) => {
            let value = text.trim();
            value == "0" || value.eq_ignore_ascii_case("FALSE")
        }
        _ => false,
    }
}

/// Compare two values for the approximate match. Numbers compare as numbers,
/// text compares without case.
fn order_of(a: &EvaluatedValue, b: &EvaluatedValue) -> Option<std::cmp::Ordering> {
    match (a, b) {
        (EvaluatedValue::Number(x), EvaluatedValue::Number(y)) => x.partial_cmp(y),
        (EvaluatedValue::Text(x), EvaluatedValue::Text(y)) => {
            Some(x.to_lowercase().cmp(&y.to_lowercase()))
        }
        _ => None,
    }
}

fn fn_lookup(args: &[ArgValue]) -> EvaluatedValue {
    if args.len() < 2 {
        return EvaluatedValue::Error("N/A! LOOKUP requires a value and a lookup vector".to_string());
    }
    let needle = args[0].flatten().into_iter().next().unwrap_or(EvaluatedValue::Empty);
    let vectors = match &args[1] {
        ArgValue::Range(rows) => rows,
        _ => return EvaluatedValue::Error("VALUE! LOOKUP needs a range".to_string()),
    };
    let keys: Vec<EvaluatedValue> = vectors.iter().flat_map(|line| line.iter().cloned()).collect();
    let results: Vec<EvaluatedValue> = if args.len() > 2 {
        args[2].flatten()
    } else {
        keys.clone()
    };

    let mut best: Option<usize> = None;
    for (index, key) in keys.iter().enumerate() {
        if values_equal(key, &needle) {
            return results.get(index).cloned().unwrap_or(EvaluatedValue::Error("N/A".to_string()));
        }
        if let Some(order) = order_of(key, &needle) {
            if order != std::cmp::Ordering::Greater {
                best = Some(index);
            }
        }
    }
    match best.and_then(|index| results.get(index).cloned()) {
        Some(value) => value,
        None => EvaluatedValue::Error("N/A".to_string()),
    }
}

fn fn_xlookup(args: &[ArgValue]) -> EvaluatedValue {
    if args.len() < 3 {
        return EvaluatedValue::Error("N/A! XLOOKUP requires a value, a lookup array and a return array".to_string());
    }
    let needle = args[0].flatten().into_iter().next().unwrap_or(EvaluatedValue::Empty);
    let keys = args[1].flatten();
    let return_rows = match &args[2] {
        ArgValue::Range(rows) => rows.clone(),
        _ => return EvaluatedValue::Error("VALUE! XLOOKUP needs a return range".to_string()),
    };
    let match_mode = args
        .get(4)
        .and_then(|arg| arg.flatten().into_iter().next())
        .and_then(|value| match value {
            EvaluatedValue::Number(n) => Some(n as i32),
            _ => None,
        })
        .unwrap_or(0);
    let search_mode = args
        .get(5)
        .and_then(|arg| arg.flatten().into_iter().next())
        .and_then(|value| match value {
            EvaluatedValue::Number(n) => Some(n as i32),
            _ => None,
        })
        .unwrap_or(1);
    let not_found = args.get(3).and_then(|arg| arg.flatten().into_iter().next());

    let indexes: Vec<usize> = if search_mode == -1 {
        (0..keys.len()).rev().collect()
    } else {
        (0..keys.len()).collect()
    };

    let mut found: Option<usize> = None;
    let mut nearest: Option<usize> = None;
    for index in indexes {
        let key = &keys[index];
        if values_equal(key, &needle) {
            found = Some(index);
            break;
        }
        // Exact match or next smaller / next larger, for sorted or numeric data.
        if match_mode == -1 || match_mode == 1 {
            if let Some(order) = order_of(key, &needle) {
                let usable = if match_mode == -1 {
                    order == std::cmp::Ordering::Less
                } else {
                    order == std::cmp::Ordering::Greater
                };
                if usable {
                    let better = nearest.map_or(true, |current| {
                        match order_of(&keys[current], key) {
                            Some(std::cmp::Ordering::Greater) => match_mode == -1,
                            Some(std::cmp::Ordering::Less) => match_mode == 1,
                            _ => false,
                        }
                    });
                    if better {
                        nearest = Some(index);
                    }
                }
            }
        }
    }

    let chosen = found.or(nearest);
    let value = chosen.and_then(|index| {
        if return_rows.len() == keys.len() {
            return_rows.get(index).and_then(|line| line.first()).cloned()
        } else if return_rows.first().map(|line| line.len()).unwrap_or(0) == keys.len() {
            return_rows.first().and_then(|line| line.get(index)).cloned()
        } else if return_rows.len() == 1 {
            return_rows.first().and_then(|line| line.first()).cloned()
        } else {
            return_rows.get(index).and_then(|line| line.get(index)).cloned()
        }
    });

    match value {
        Some(value) if !matches!(value, EvaluatedValue::Empty) => value,
        _ => not_found.unwrap_or(EvaluatedValue::Error("N/A".to_string())),
    }
}

fn values_equal(a: &EvaluatedValue, b: &EvaluatedValue) -> bool {
    match (a, b) {
        (EvaluatedValue::Number(n1), EvaluatedValue::Number(n2)) => (n1 - n2).abs() < 1e-9,
        (EvaluatedValue::Text(s1), EvaluatedValue::Text(s2)) => s1.eq_ignore_ascii_case(s2),
        (EvaluatedValue::Boolean(b1), EvaluatedValue::Boolean(b2)) => b1 == b2,
        (EvaluatedValue::Empty, EvaluatedValue::Empty) => true,
        _ => false,
    }
}

fn fn_vlookup(args: &[ArgValue]) -> EvaluatedValue {
    if args.len() < 3 {
        return EvaluatedValue::Error("N/A! VLOOKUP requires lookup_value, table_array, col_index".to_string());
    }

    let lookup_val = args[0].flatten().into_iter().next().unwrap_or(EvaluatedValue::Empty);
    let table = match &args[1] {
        ArgValue::Range(rows) => rows,
        _ => return EvaluatedValue::Error("VALUE! VLOOKUP second argument must be a range".to_string()),
    };
    let col_idx = match args[2].flatten().into_iter().next() {
        Some(EvaluatedValue::Number(n)) => n as usize,
        _ => return EvaluatedValue::Error("VALUE! Invalid col_index in VLOOKUP".to_string()),
    };

    if col_idx == 0 {
        return EvaluatedValue::Error("VALUE! col_index must be >= 1".to_string());
    }
    let exact = exact_requested(args, 3);

    let mut nearest: Option<usize> = None;
    for (index, row) in table.iter().enumerate() {
        if row.is_empty() {
            continue;
        }
        if values_equal(&row[0], &lookup_val) {
            if col_idx <= row.len() {
                return row[col_idx - 1].clone();
            } else {
                return EvaluatedValue::Error("REF! Column index out of bounds".to_string());
            }
        }
        if !exact {
            if let Some(order) = order_of(&row[0], &lookup_val) {
                if order != std::cmp::Ordering::Greater {
                    nearest = Some(index);
                }
            }
        }
    }

    if let Some(index) = nearest {
        let row = &table[index];
        if col_idx <= row.len() {
            return row[col_idx - 1].clone();
        }
    }

    EvaluatedValue::Error("N/A".to_string())
}

fn fn_hlookup(args: &[ArgValue]) -> EvaluatedValue {
    if args.len() < 3 {
        return EvaluatedValue::Error("N/A! HLOOKUP requires lookup_value, table_array, row_index".to_string());
    }

    let lookup_val = args[0].flatten().into_iter().next().unwrap_or(EvaluatedValue::Empty);
    let table = match &args[1] {
        ArgValue::Range(rows) => rows,
        _ => return EvaluatedValue::Error("VALUE! HLOOKUP second argument must be a range".to_string()),
    };
    let row_idx = match args[2].flatten().into_iter().next() {
        Some(EvaluatedValue::Number(n)) => n as usize,
        _ => return EvaluatedValue::Error("VALUE! Invalid row_index in HLOOKUP".to_string()),
    };

    if row_idx == 0 || table.is_empty() {
        return EvaluatedValue::Error("VALUE! Invalid HLOOKUP range/row index".to_string());
    }

    let num_cols = table[0].len();
    for col in 0..num_cols {
        if values_equal(&table[0][col], &lookup_val) {
            if row_idx <= table.len() {
                return table[row_idx - 1][col].clone();
            } else {
                return EvaluatedValue::Error("REF! Row index out of bounds".to_string());
            }
        }
    }

    EvaluatedValue::Error("N/A".to_string())
}

fn fn_index(args: &[ArgValue]) -> EvaluatedValue {
    if args.is_empty() {
        return EvaluatedValue::Error("VALUE! INDEX requires range".to_string());
    }

    let table = match &args[0] {
        ArgValue::Range(rows) => rows,
        _ => return EvaluatedValue::Error("VALUE! INDEX first argument must be a range".to_string()),
    };

    let row_num = if args.len() > 1 {
        match args[1].flatten().into_iter().next() {
            Some(EvaluatedValue::Number(n)) => n as usize,
            _ => 1,
        }
    } else {
        1
    };

    let col_num = if args.len() > 2 {
        match args[2].flatten().into_iter().next() {
            Some(EvaluatedValue::Number(n)) => n as usize,
            _ => 1,
        }
    } else {
        1
    };

    if row_num == 0 || row_num > table.len() {
        return EvaluatedValue::Error("REF! Row number out of bounds".to_string());
    }

    let row = &table[row_num - 1];
    if col_num == 0 || col_num > row.len() {
        return EvaluatedValue::Error("REF! Column number out of bounds".to_string());
    }

    row[col_num - 1].clone()
}

fn fn_match(args: &[ArgValue]) -> EvaluatedValue {
    if args.len() < 2 {
        return EvaluatedValue::Error("N/A! MATCH requires lookup_value and lookup_array".to_string());
    }

    let lookup_val = args[0].flatten().into_iter().next().unwrap_or(EvaluatedValue::Empty);
    let list = args[1].flatten();

    for (idx, item) in list.iter().enumerate() {
        if values_equal(item, &lookup_val) {
            return EvaluatedValue::Number((idx + 1) as f64);
        }
    }

    EvaluatedValue::Error("N/A".to_string())
}
