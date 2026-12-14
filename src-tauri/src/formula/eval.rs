use crate::model::cell::EvaluatedValue;
use crate::model::sheet::SheetData;
use super::lexer::tokenize;
use super::parser::{Expr, Parser};
use super::functions::{ArgValue, FunctionRegistry};
use super::dag::DependencyGraph;

pub struct FormulaEngine {
    registry: FunctionRegistry,
}

impl FormulaEngine {
    pub fn new() -> Self {
        Self {
            registry: FunctionRegistry::new(),
        }
    }

    /// Recompute every formula. Returns the cells whose value changed, so the
    /// frontend can receive a small patch instead of the whole sheet.
    pub fn evaluate_sheet(&self, sheet: &mut SheetData) -> Vec<(u32, u32)> {
        let mut changed: Vec<(u32, u32)> = Vec::new();
        let mut dag = DependencyGraph::new();
        let mut ast_cache = std::collections::HashMap::new();

        // 1. Tokenize & Parse formulas, track dependencies in DAG
        let cell_keys: Vec<(u32, u32)> = sheet.cells.keys().cloned().collect();

        for &(row, col) in &cell_keys {
            let raw = match sheet.cells.get(&(row, col)) {
                Some(cell) if cell.raw_value.starts_with('=') => cell.raw_value.clone(),
                _ => continue,
            };

            // A reference died in a structural edit.
            if raw.trim() == "=#REF!" {
                set_evaluated(sheet, row, col, EvaluatedValue::Error("REF!".to_string()), &mut changed);
                continue;
            }

            match tokenize(&raw) {
                Ok(tokens) => {
                    let mut parser = Parser::new(tokens);
                    match parser.parse() {
                        Ok(ast) => {
                            let mut deps = Vec::new();
                            self.collect_dependencies(&ast, &*sheet, &mut deps);
                            dag.update_cell_dependencies((row, col), &deps);
                            ast_cache.insert((row, col), ast);
                        }
                        Err(_) => set_evaluated(
                            sheet,
                            row,
                            col,
                            EvaluatedValue::Error("VALUE!".to_string()),
                            &mut changed,
                        ),
                    }
                }
                Err(_) => set_evaluated(
                    sheet,
                    row,
                    col,
                    EvaluatedValue::Error("VALUE!".to_string()),
                    &mut changed,
                ),
            }
        }

        // 2. Compute evaluation topological order
        match dag.get_eval_order() {
            Ok(order) => {
                for (row, col) in order {
                    if let Some(ast) = ast_cache.get(&(row, col)) {
                        let result = self.eval_expr(ast, sheet, row, col);
                        set_evaluated(sheet, row, col, result, &mut changed);
                    }
                }
            }
            Err((cycle_row, cycle_col)) => {
                set_evaluated(
                    sheet,
                    cycle_row,
                    cycle_col,
                    EvaluatedValue::Error("CIRC!".to_string()),
                    &mut changed,
                );
            }
        }

        changed
    }

    fn collect_dependencies(&self, expr: &Expr, sheet: &SheetData, deps: &mut Vec<(u32, u32)>) {
        match expr {
            Expr::CellRef(coord) => {
                deps.push((coord.row, coord.col));
            }
            Expr::RangeRef { start, end } => {
                let min_row = start.row.min(end.row);
                let max_row = start.row.max(end.row);
                let min_col = start.col.min(end.col);
                let max_col = start.col.max(end.col);

                for r in min_row..=max_row {
                    for c in min_col..=max_col {
                        deps.push((r, c));
                    }
                }
            }
            // A whole column or row only depends on the cells the sheet has.
            Expr::ColumnRange { start_col, end_col } => {
                let low = (*start_col).min(*end_col);
                let high = (*start_col).max(*end_col);
                for (row, col) in sheet.cells.keys() {
                    if *col >= low && *col <= high && *row > 0 {
                        deps.push((*row, *col));
                    }
                }
            }
            Expr::RowRange { start_row, end_row } => {
                let low = (*start_row).min(*end_row);
                let high = (*start_row).max(*end_row);
                for (row, col) in sheet.cells.keys() {
                    if *row >= low && *row <= high && *col > 0 {
                        deps.push((*row, *col));
                    }
                }
            }
            Expr::BinaryOp { left, right, .. } => {
                self.collect_dependencies(left, sheet, deps);
                self.collect_dependencies(right, sheet, deps);
            }
            Expr::UnaryOp { expr, .. } => {
                self.collect_dependencies(expr, sheet, deps);
            }
            Expr::FunctionCall { args, .. } => {
                for arg in args {
                    self.collect_dependencies(arg, sheet, deps);
                }
            }
            Expr::Literal(_) => {}
        }
    }

    /// Cells of a whole column or row range, limited to the used part of the sheet.
    fn whole_range_rows(expr: &Expr, sheet: &SheetData) -> Vec<Vec<EvaluatedValue>> {
        let mut rows = Vec::new();
        match expr {
            Expr::ColumnRange { start_col, end_col } => {
                let low = (*start_col).min(*end_col).max(1);
                let high = (*start_col).max(*end_col);
                let last_row = sheet.max_row.max(1);
                for row in 1..=last_row {
                    let mut line = Vec::new();
                    for col in low..=high {
                        line.push(
                            sheet
                                .get_cell(row, col)
                                .map(|cell| cell.evaluated_value.clone())
                                .unwrap_or(EvaluatedValue::Empty),
                        );
                    }
                    rows.push(line);
                }
            }
            Expr::RowRange { start_row, end_row } => {
                let low = (*start_row).min(*end_row).max(1);
                let high = (*start_row).max(*end_row);
                let last_col = sheet.max_col.max(1);
                for row in low..=high {
                    let mut line = Vec::new();
                    for col in 1..=last_col {
                        line.push(
                            sheet
                                .get_cell(row, col)
                                .map(|cell| cell.evaluated_value.clone())
                                .unwrap_or(EvaluatedValue::Empty),
                        );
                    }
                    rows.push(line);
                }
            }
            _ => {}
        }
        rows
    }

    /// Evaluate one expression. `ctx_row` and `ctx_col` are the position of the
    /// formula cell, so `ROW()` and `COLUMN()` can answer without arguments.
    pub fn eval_expr(&self, expr: &Expr, sheet: &SheetData, ctx_row: u32, ctx_col: u32) -> EvaluatedValue {
        match expr {
            Expr::Literal(val) => val.clone(),
            Expr::CellRef(coord) => {
                sheet.get_cell(coord.row, coord.col)
                    .map(|c| c.evaluated_value.clone())
                    .unwrap_or(EvaluatedValue::Empty)
            }
            Expr::RangeRef { start: _, end: _ } => {
                EvaluatedValue::Error("VALUE! Unexpected range reference in single value position".to_string())
            }
            Expr::ColumnRange { .. } | Expr::RowRange { .. } => EvaluatedValue::Error(
                "VALUE! A whole column or row needs a function such as SUM".to_string(),
            ),
            Expr::UnaryOp { op, expr } => {
                let val = self.eval_expr(expr, sheet, ctx_row, ctx_col);
                match (op.as_str(), val) {
                    ("-", EvaluatedValue::Number(n)) => EvaluatedValue::Number(-n),
                    ("+", EvaluatedValue::Number(n)) => EvaluatedValue::Number(n),
                    _ => EvaluatedValue::Error("VALUE! Invalid unary operation".to_string()),
                }
            }
            Expr::BinaryOp { op, left, right } => {
                let left_val = self.eval_expr(left, sheet, ctx_row, ctx_col);
                let right_val = self.eval_expr(right, sheet, ctx_row, ctx_col);
                self.eval_binary_op(op, &left_val, &right_val)
            }
            Expr::FunctionCall { name, args } => {
                // ROW() and COLUMN() answer from the formula cell itself.
                match name.as_str() {
                    "ROW" | "COLUMN" if args.is_empty() => {
                        return EvaluatedValue::Number(if name == "ROW" {
                            ctx_row as f64
                        } else {
                            ctx_col as f64
                        });
                    }
                    "ROW" | "COLUMN" if args.len() == 1 => {
                        if let Expr::CellRef(coord) = &args[0] {
                            return EvaluatedValue::Number(if name == "ROW" {
                                coord.row as f64
                            } else {
                                coord.col as f64
                            });
                        }
                    }
                    _ => {}
                }

                let mut evaluated_args = Vec::new();
                for arg in args {
                    match arg {
                        Expr::RangeRef { start, end } => {
                            let min_row = start.row.min(end.row);
                            let max_row = start.row.max(end.row);
                            let min_col = start.col.min(end.col);
                            let max_col = start.col.max(end.col);

                            let mut rows = Vec::new();
                            for r in min_row..=max_row {
                                let mut row_vals = Vec::new();
                                for c in min_col..=max_col {
                                    let v = sheet.get_cell(r, c).map(|cell| cell.evaluated_value.clone()).unwrap_or(EvaluatedValue::Empty);
                                    row_vals.push(v);
                                }
                                rows.push(row_vals);
                            }
                            evaluated_args.push(ArgValue::Range(rows));
                        }
                        Expr::ColumnRange { .. } | Expr::RowRange { .. } => {
                            evaluated_args.push(ArgValue::Range(Self::whole_range_rows(arg, sheet)));
                        }
                        _ => {
                            let val = self.eval_expr(arg, sheet, ctx_row, ctx_col);
                            evaluated_args.push(ArgValue::Single(val));
                        }
                    }
                }
                self.registry.call(name, &evaluated_args)
            }
        }
    }

    fn eval_binary_op(&self, op: &str, left: &EvaluatedValue, right: &EvaluatedValue) -> EvaluatedValue {
        // Errors flow through any operator.
        if let EvaluatedValue::Error(_) = left {
            return left.clone();
        }
        if let EvaluatedValue::Error(_) = right {
            return right.clone();
        }

        let numeric = |a: &EvaluatedValue, b: &EvaluatedValue| -> Option<(f64, f64)> {
            Some((coerce_number(a)?, coerce_number(b)?))
        };

        match op {
            "+" | "-" | "*" | "/" | "^" => {
                let (a, b) = match numeric(left, right) {
                    Some(pair) => pair,
                    None => return EvaluatedValue::Error("VALUE!".to_string()),
                };
                match op {
                    "+" => EvaluatedValue::Number(a + b),
                    "-" => EvaluatedValue::Number(a - b),
                    "*" => EvaluatedValue::Number(a * b),
                    "/" => {
                        if b == 0.0 {
                            EvaluatedValue::Error("DIV/0!".to_string())
                        } else {
                            EvaluatedValue::Number(a / b)
                        }
                    }
                    _ => EvaluatedValue::Number(a.powf(b)),
                }
            }
            "&" => EvaluatedValue::Text(format!(
                "{}{}",
                left.to_display_string(),
                right.to_display_string()
            )),
            "=" | "<>" | "<" | ">" | "<=" | ">=" => {
                let ordering = compare_values(left, right);
                match (op, ordering) {
                    (_, None) => EvaluatedValue::Error("VALUE!".to_string()),
                    ("=", Some(ord)) => EvaluatedValue::Boolean(ord == std::cmp::Ordering::Equal),
                    ("<>", Some(ord)) => EvaluatedValue::Boolean(ord != std::cmp::Ordering::Equal),
                    ("<", Some(ord)) => EvaluatedValue::Boolean(ord == std::cmp::Ordering::Less),
                    (">", Some(ord)) => EvaluatedValue::Boolean(ord == std::cmp::Ordering::Greater),
                    ("<=", Some(ord)) => EvaluatedValue::Boolean(ord != std::cmp::Ordering::Greater),
                    (">=", Some(ord)) => EvaluatedValue::Boolean(ord != std::cmp::Ordering::Less),
                    _ => EvaluatedValue::Error("VALUE!".to_string()),
                }
            }
            _ => EvaluatedValue::Error(format!("VALUE!")),
        }
    }
}

/// Write a computed value and record the change when it differs.
fn set_evaluated(
    sheet: &mut SheetData,
    row: u32,
    col: u32,
    value: EvaluatedValue,
    changed: &mut Vec<(u32, u32)>,
) {
    if let Some(cell) = sheet.cells.get_mut(&(row, col)) {
        if cell.evaluated_value != value {
            cell.evaluated_value = value;
            changed.push((row, col));
        }
    }
}

/// Number view of a value, the way Excel treats it: text that looks like a
/// number counts, TRUE is 1, FALSE is 0 and an empty cell is 0.
fn coerce_number(value: &EvaluatedValue) -> Option<f64> {
    match value {
        EvaluatedValue::Number(n) => Some(*n),
        EvaluatedValue::Boolean(b) => Some(if *b { 1.0 } else { 0.0 }),
        EvaluatedValue::Text(t) => {
            let trimmed = t.trim();
            if trimmed.is_empty() {
                Some(0.0)
            } else {
                trimmed.parse::<f64>().ok()
            }
        }
        EvaluatedValue::Empty => Some(0.0),
        EvaluatedValue::Error(_) => None,
    }
}

/// Excel sorts numbers before text, and text before TRUE/FALSE.
#[derive(PartialEq)]
enum CmpKey {
    Num(f64),
    Text(String),
    Bool(bool),
}

fn cmp_key(value: &EvaluatedValue, other: &EvaluatedValue) -> Option<CmpKey> {
    match value {
        EvaluatedValue::Number(n) => Some(CmpKey::Num(*n)),
        EvaluatedValue::Boolean(b) => Some(CmpKey::Bool(*b)),
        EvaluatedValue::Text(t) => Some(CmpKey::Text(t.to_lowercase())),
        EvaluatedValue::Empty => match other {
            EvaluatedValue::Number(_) => Some(CmpKey::Num(0.0)),
            EvaluatedValue::Boolean(_) => Some(CmpKey::Bool(false)),
            _ => Some(CmpKey::Text(String::new())),
        },
        EvaluatedValue::Error(_) => None,
    }
}

fn rank(key: &CmpKey) -> u8 {
    match key {
        CmpKey::Num(_) => 0,
        CmpKey::Text(_) => 1,
        CmpKey::Bool(_) => 2,
    }
}

/// Compare two values with Excel rules (text compares without case).
fn compare_values(left: &EvaluatedValue, right: &EvaluatedValue) -> Option<std::cmp::Ordering> {
    let a = cmp_key(left, right)?;
    let b = cmp_key(right, left)?;
    match (a, b) {
        (CmpKey::Num(x), CmpKey::Num(y)) => x.partial_cmp(&y),
        (CmpKey::Text(x), CmpKey::Text(y)) => Some(x.cmp(&y)),
        (CmpKey::Bool(x), CmpKey::Bool(y)) => Some(x.cmp(&y)),
        (a, b) => Some(rank(&a).cmp(&rank(&b))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::sheet::SheetData;

    #[test]
    fn test_simple_formulas() {
        let engine = FormulaEngine::new();
        let mut sheet = SheetData::new("Sheet1".to_string());
        sheet.set_cell_value(1, 1, "10".to_string()); // A1 = 10
        sheet.set_cell_value(1, 2, "=A1 * 2".to_string()); // B1 = 20
        sheet.set_cell_value(1, 3, "=SUM(A1:B1)".to_string()); // C1 = 30

        engine.evaluate_sheet(&mut sheet);

        assert_eq!(sheet.get_cell(1, 2).unwrap().evaluated_value, EvaluatedValue::Number(20.0));
        assert_eq!(sheet.get_cell(1, 3).unwrap().evaluated_value, EvaluatedValue::Number(30.0));
    }

    #[test]
    fn test_vlookup() {
        let engine = FormulaEngine::new();
        let mut sheet = SheetData::new("Sheet1".to_string());
        sheet.set_cell_value(1, 1, "Apple".to_string()); // A1
        sheet.set_cell_value(1, 2, "1.50".to_string()); // B1
        sheet.set_cell_value(2, 1, "Banana".to_string()); // A2
        sheet.set_cell_value(2, 2, "0.75".to_string()); // B2
        sheet.set_cell_value(3, 1, "=VLOOKUP(\"Banana\", A1:B2, 2, FALSE)".to_string()); // C1

        engine.evaluate_sheet(&mut sheet);
        assert_eq!(sheet.get_cell(3, 1).unwrap().evaluated_value, EvaluatedValue::Number(0.75));
    }

    #[test]
    fn test_circular_reference() {
        let engine = FormulaEngine::new();
        let mut sheet = SheetData::new("Sheet1".to_string());
        sheet.set_cell_value(1, 1, "=B1 + 1".to_string()); // A1
        sheet.set_cell_value(1, 2, "=A1 + 1".to_string()); // B1

        engine.evaluate_sheet(&mut sheet);
        let val_a = &sheet.get_cell(1, 1).unwrap().evaluated_value;
        let val_b = &sheet.get_cell(1, 2).unwrap().evaluated_value;

        assert!(matches!(val_a, EvaluatedValue::Error(e) if e == "CIRC!") || matches!(val_b, EvaluatedValue::Error(e) if e == "CIRC!"));
    }

    #[test]
    fn test_new_math_functions() {
        let engine = FormulaEngine::new();
        let mut sheet = SheetData::new("Sheet1".to_string());
        sheet.set_cell_value(1, 1, "=POWER(2, 10)".to_string()); // A1 = 1024
        sheet.set_cell_value(1, 2, "=SQRT(16)".to_string()); // B1 = 4
        sheet.set_cell_value(1, 3, "=MOD(10, 3)".to_string()); // C1 = 1
        sheet.set_cell_value(1, 4, "=INT(3.7)".to_string()); // D1 = 3
        sheet.set_cell_value(1, 5, "=PRODUCT(2, 3, 4)".to_string()); // E1 = 24
        sheet.set_cell_value(1, 6, "=ROUNDUP(2.01, 1)".to_string()); // F1 = 2.1
        sheet.set_cell_value(1, 7, "=ROUNDDOWN(2.99, 1)".to_string()); // G1 = 2.9

        engine.evaluate_sheet(&mut sheet);

        assert_eq!(sheet.get_cell(1, 1).unwrap().evaluated_value, EvaluatedValue::Number(1024.0));
        assert_eq!(sheet.get_cell(1, 2).unwrap().evaluated_value, EvaluatedValue::Number(4.0));
        assert_eq!(sheet.get_cell(1, 3).unwrap().evaluated_value, EvaluatedValue::Number(1.0));
        assert_eq!(sheet.get_cell(1, 4).unwrap().evaluated_value, EvaluatedValue::Number(3.0));
        assert_eq!(sheet.get_cell(1, 5).unwrap().evaluated_value, EvaluatedValue::Number(24.0));
        assert_eq!(sheet.get_cell(1, 6).unwrap().evaluated_value, EvaluatedValue::Number(2.1));
        assert_eq!(sheet.get_cell(1, 7).unwrap().evaluated_value, EvaluatedValue::Number(2.9));
    }

    #[test]
    fn test_sumif_countif() {
        let engine = FormulaEngine::new();
        let mut sheet = SheetData::new("Sheet1".to_string());
        sheet.set_cell_value(1, 1, "10".to_string()); // A1
        sheet.set_cell_value(1, 2, "20".to_string()); // B1
        sheet.set_cell_value(1, 3, "30".to_string()); // C1
        sheet.set_cell_value(2, 1, "10".to_string()); // A2
        sheet.set_cell_value(2, 2, "=SUMIF(A1:C1, \">15\")".to_string()); // B2 = 50 (20+30)
        sheet.set_cell_value(2, 3, "=COUNTIF(A1:A2, 10)".to_string()); // C2 = 2

        engine.evaluate_sheet(&mut sheet);

        assert_eq!(sheet.get_cell(2, 2).unwrap().evaluated_value, EvaluatedValue::Number(50.0));
        assert_eq!(sheet.get_cell(2, 3).unwrap().evaluated_value, EvaluatedValue::Number(2.0));
    }

    #[test]
    fn test_text_numbers_and_text_compare() {
        let engine = FormulaEngine::new();
        let mut sheet = SheetData::new("Sheet1".to_string());
        sheet.set_cell_value(1, 1, "5".to_string()); // text "5"
        sheet.set_cell_value(1, 2, "=A1 + 1".to_string());
        sheet.set_cell_value(1, 3, "=\"apple\" < \"banana\"".to_string());
        sheet.set_cell_value(1, 4, "=\"Apple\" = \"apple\"".to_string());
        sheet.set_cell_value(1, 5, "=B1 = 6".to_string());
        sheet.set_cell_value(1, 6, "=Z9 = 0".to_string());
        sheet.set_cell_value(1, 7, "=1/0".to_string());

        engine.evaluate_sheet(&mut sheet);

        assert_eq!(sheet.get_cell(1, 2).unwrap().evaluated_value, EvaluatedValue::Number(6.0));
        assert_eq!(sheet.get_cell(1, 3).unwrap().evaluated_value, EvaluatedValue::Boolean(true));
        assert_eq!(sheet.get_cell(1, 4).unwrap().evaluated_value, EvaluatedValue::Boolean(true));
        assert_eq!(sheet.get_cell(1, 5).unwrap().evaluated_value, EvaluatedValue::Boolean(true));
        assert_eq!(sheet.get_cell(1, 6).unwrap().evaluated_value, EvaluatedValue::Boolean(true));
        assert_eq!(
            sheet.get_cell(1, 7).unwrap().evaluated_value,
            EvaluatedValue::Error("DIV/0!".to_string())
        );
    }

    #[test]
    fn test_substitute() {
        let engine = FormulaEngine::new();
        let mut sheet = SheetData::new("Sheet1".to_string());
        sheet.set_cell_value(1, 1, "=SUBSTITUTE(\"hello world\", \"o\", \"0\")".to_string());
        engine.evaluate_sheet(&mut sheet);
        assert_eq!(
            sheet.get_cell(1, 1).unwrap().evaluated_value,
            EvaluatedValue::Text("hell0 w0rld".to_string())
        );
    }

    fn value_of(cell: &str, formula: &str) -> EvaluatedValue {
        let engine = FormulaEngine::new();
        let mut sheet = SheetData::new("S".to_string());
        sheet.set_cell_value(1, 1, "10".to_string());
        sheet.set_cell_value(1, 2, "20".to_string());
        sheet.set_cell_value(2, 1, "30".to_string());
        sheet.set_cell_value(2, 2, "40".to_string());
        let coord = crate::formula::lexer::parse_cell_coord(cell).expect("cell coord");
        let (row, col) = (coord.row, coord.col);
        sheet.set_cell_value(row, col, formula.to_string());
        engine.evaluate_sheet(&mut sheet);
        sheet.get_cell(row, col).expect("cell exists").evaluated_value.clone()
    }

    #[test]
    fn new_text_and_logic_functions() {
        assert_eq!(value_of("D1", "=IFERROR(1/0, \"no\")"), EvaluatedValue::Text("no".to_string()));
        assert_eq!(value_of("D1", "=IFNA(NA(), 7)"), EvaluatedValue::Number(7.0));
        assert_eq!(value_of("D1", "=IFERROR(5, 0)"), EvaluatedValue::Number(5.0));
        assert_eq!(value_of("D1", "=VALUE(\"12.5\")"), EvaluatedValue::Number(12.5));
        assert_eq!(value_of("D1", "=TEXT(1234.5, \"#,##0.00\")"), EvaluatedValue::Text("1,234.50".to_string()));
        assert_eq!(value_of("D1", "=TEXT(46367, \"yyyy-mm-dd\")"), EvaluatedValue::Text("2026-12-11".to_string()));
        assert_eq!(value_of("D1", "=FIND(\"b\", \"abc\")"), EvaluatedValue::Number(2.0));
        assert_eq!(value_of("D1", "=SEARCH(\"B\", \"abc\")"), EvaluatedValue::Number(2.0));
        assert_eq!(value_of("D1", "=REPLACE(\"abcdef\", 2, 3, \"X\")"), EvaluatedValue::Text("aXef".to_string()));
        assert_eq!(value_of("D1", "=TEXTJOIN(\"-\", TRUE, \"a\", \"\", \"b\")"), EvaluatedValue::Text("a-b".to_string()));
        assert_eq!(value_of("D1", "=EXACT(\"a\", \"A\")"), EvaluatedValue::Boolean(false));
        assert_eq!(value_of("D1", "=CHOOSE(2, \"a\", \"b\")"), EvaluatedValue::Text("b".to_string()));
        assert_eq!(value_of("D1", "=IFS(FALSE, 1, TRUE, 2)"), EvaluatedValue::Number(2.0));
    }

    #[test]
    fn new_number_and_date_functions() {
        assert_eq!(value_of("D1", "=SUMIFS(A1:B2, A1:B2, \">15\")"), EvaluatedValue::Number(90.0));
        assert_eq!(value_of("D1", "=COUNTIFS(A1:B2, \">15\")"), EvaluatedValue::Number(3.0));
        assert_eq!(value_of("D1", "=AVERAGEIF(A1:B2, \">15\")"), EvaluatedValue::Number(30.0));
        assert_eq!(value_of("D1", "=ROWS(A1:B2)"), EvaluatedValue::Number(2.0));
        assert_eq!(value_of("D1", "=COLUMNS(A1:B2)"), EvaluatedValue::Number(2.0));
        assert_eq!(value_of("D3", "=ROW()"), EvaluatedValue::Number(3.0));
        assert_eq!(value_of("D3", "=COLUMN()"), EvaluatedValue::Number(4.0));
        assert_eq!(value_of("D1", "=WEEKDAY(46367)"), EvaluatedValue::Number(6.0));
        assert_eq!(value_of("D1", "=WEEKDAY(46367, 2)"), EvaluatedValue::Number(5.0));
        assert_eq!(value_of("D1", "=EDATE(46367, 1)"), EvaluatedValue::Number(46398.0));
        assert_eq!(value_of("D1", "=EOMONTH(46367, 0)"), EvaluatedValue::Number(46387.0));
        assert_eq!(value_of("D1", "=HOUR(0.5)"), EvaluatedValue::Number(12.0));
        assert_eq!(value_of("D1", "=RANDBETWEEN(4, 4)"), EvaluatedValue::Number(4.0));
        assert_eq!(value_of("D1", "=LOOKUP(25, A1:A2, B1:B2)"), EvaluatedValue::Number(20.0));
        assert_eq!(value_of("D1", "=VLOOKUP(35, A1:B2, 2, TRUE)"), EvaluatedValue::Number(40.0));
        assert_eq!(value_of("D1", "=XLOOKUP(30, A1:A2, B1:B2)"), EvaluatedValue::Number(40.0));
        assert_eq!(value_of("D1", "=XLOOKUP(99, A1:A2, B1:B2, \"none\")"), EvaluatedValue::Text("none".to_string()));
    }

    #[test]
    fn whole_column_and_row_ranges() {
        // The helper fills A1=10, B1=20, A2=30, B2=40.
        assert_eq!(value_of("D5", "=SUM(A:A)"), EvaluatedValue::Number(40.0));
        assert_eq!(value_of("D5", "=SUM($B:$B)"), EvaluatedValue::Number(60.0));
        assert_eq!(value_of("D5", "=SUM(1:1)"), EvaluatedValue::Number(30.0));
        assert_eq!(value_of("D5", "=SUM(2:2)"), EvaluatedValue::Number(70.0));
        assert_eq!(value_of("D5", "=COUNT(A:B)"), EvaluatedValue::Number(4.0));
        assert_eq!(
            value_of("D5", "=A:A"),
            EvaluatedValue::Error("VALUE! A whole column or row needs a function such as SUM".to_string())
        );
    }
}

