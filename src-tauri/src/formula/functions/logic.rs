use super::{ArgValue, FunctionRegistry};
use crate::model::cell::EvaluatedValue;

pub fn register(registry: &mut FunctionRegistry) {
    registry.register("IF", fn_if);
    registry.register("AND", fn_and);
    registry.register("OR", fn_or);
    registry.register("NOT", fn_not);
    registry.register("IFERROR", fn_iferror);
    registry.register("IFNA", fn_ifna);
    registry.register("CHOOSE", fn_choose);
    registry.register("IFS", fn_ifs);
    registry.register("NA", fn_na);
}

fn fn_na(_args: &[ArgValue]) -> EvaluatedValue {
    EvaluatedValue::Error("N/A".to_string())
}

fn first(args: &[ArgValue], index: usize) -> Option<EvaluatedValue> {
    args.get(index)
        .and_then(|arg| arg.flatten().into_iter().next())
}

fn fn_iferror(args: &[ArgValue]) -> EvaluatedValue {
    if args.len() < 2 {
        return EvaluatedValue::Error("VALUE! IFERROR requires a value and a fallback".to_string());
    }
    match first(args, 0) {
        Some(EvaluatedValue::Error(_)) => first(args, 1).unwrap_or(EvaluatedValue::Empty),
        Some(value) => value,
        None => EvaluatedValue::Empty,
    }
}

fn fn_ifna(args: &[ArgValue]) -> EvaluatedValue {
    if args.len() < 2 {
        return EvaluatedValue::Error("VALUE! IFNA requires a value and a fallback".to_string());
    }
    match first(args, 0) {
        Some(EvaluatedValue::Error(code)) if code.to_ascii_uppercase().starts_with("N/A") => {
            first(args, 1).unwrap_or(EvaluatedValue::Empty)
        }
        Some(value) => value,
        None => EvaluatedValue::Empty,
    }
}

fn fn_choose(args: &[ArgValue]) -> EvaluatedValue {
    if args.is_empty() {
        return EvaluatedValue::Error("VALUE! CHOOSE requires an index".to_string());
    }
    let index = match first(args, 0) {
        Some(EvaluatedValue::Number(n)) => n as i64,
        _ => return EvaluatedValue::Error("VALUE! CHOOSE index must be a number".to_string()),
    };
    if index < 1 || index as usize >= args.len() {
        return EvaluatedValue::Error("VALUE! CHOOSE index is out of range".to_string());
    }
    first(args, index as usize).unwrap_or(EvaluatedValue::Empty)
}

fn fn_ifs(args: &[ArgValue]) -> EvaluatedValue {
    let mut index = 0;
    while index + 1 < args.len() {
        let condition = first(args, index).unwrap_or(EvaluatedValue::Empty);
        if is_truthy(&condition) {
            return first(args, index + 1).unwrap_or(EvaluatedValue::Empty);
        }
        index += 2;
    }
    EvaluatedValue::Error("N/A! IFS found no true condition".to_string())
}

fn is_truthy(val: &EvaluatedValue) -> bool {
    match val {
        EvaluatedValue::Boolean(b) => *b,
        EvaluatedValue::Number(n) => *n != 0.0,
        EvaluatedValue::Text(s) => !s.is_empty() && s != "0",
        EvaluatedValue::Empty => false,
        EvaluatedValue::Error(_) => false,
    }
}

fn fn_if(args: &[ArgValue]) -> EvaluatedValue {
    if args.is_empty() {
        return EvaluatedValue::Error("VALUE! IF requires at least 1 argument".to_string());
    }
    let condition_val = args[0].flatten().into_iter().next().unwrap_or(EvaluatedValue::Empty);
    let condition = is_truthy(&condition_val);

    if condition {
        if args.len() > 1 {
            args[1].flatten().into_iter().next().unwrap_or(EvaluatedValue::Boolean(true))
        } else {
            EvaluatedValue::Boolean(true)
        }
    } else {
        if args.len() > 2 {
            args[2].flatten().into_iter().next().unwrap_or(EvaluatedValue::Boolean(false))
        } else {
            EvaluatedValue::Boolean(false)
        }
    }
}

fn fn_and(args: &[ArgValue]) -> EvaluatedValue {
    if args.is_empty() {
        return EvaluatedValue::Error("VALUE! AND requires arguments".to_string());
    }
    for arg in args {
        for val in arg.flatten() {
            if !is_truthy(&val) {
                return EvaluatedValue::Boolean(false);
            }
        }
    }
    EvaluatedValue::Boolean(true)
}

fn fn_or(args: &[ArgValue]) -> EvaluatedValue {
    if args.is_empty() {
        return EvaluatedValue::Error("VALUE! OR requires arguments".to_string());
    }
    for arg in args {
        for val in arg.flatten() {
            if is_truthy(&val) {
                return EvaluatedValue::Boolean(true);
            }
        }
    }
    EvaluatedValue::Boolean(false)
}

fn fn_not(args: &[ArgValue]) -> EvaluatedValue {
    if args.is_empty() {
        return EvaluatedValue::Error("VALUE! NOT requires 1 argument".to_string());
    }
    let first = args[0].flatten().into_iter().next().unwrap_or(EvaluatedValue::Empty);
    EvaluatedValue::Boolean(!is_truthy(&first))
}
