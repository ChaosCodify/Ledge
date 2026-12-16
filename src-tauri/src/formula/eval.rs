use std::collections::HashMap;
use crate::model::cell::EvaluatedValue;
use crate::model::sheet::SheetData;
use crate::model::workbook::Workbook;
use super::lexer::{tokenize, SheetSpan};
use super::parser::{Expr, Parser};
use super::functions::{ArgValue, FunctionRegistry};
use super::dag::{CellKey, DependencyGraph};

pub struct FormulaEngine {
    registry: FunctionRegistry,
}

/// True for a 3D reference: `Sheet1:Sheet3!A1`.
fn is_3d(sheet: &Option<SheetSpan>) -> bool {
    sheet.as_ref().and_then(|span| span.end.as_ref()).is_some()
}

/// The sheets a reference points at, in tab order. `sheet` is `None` for a
/// plain local reference. An `Err` means a name does not exist (or the span is
/// backwards): the caller answers `#REF!`.
fn span_sheets(sheets: &[SheetData], sheet: &Option<SheetSpan>, current: usize) -> Result<Vec<usize>, ()> {
    match sheet {
        None => Ok(vec![current]),
        Some(span) => match &span.end {
            None => sheets
                .iter()
                .position(|s| s.name.eq_ignore_ascii_case(&span.start))
                .map(|idx| vec![idx])
                .ok_or(()),
            Some(end) => {
                let first = sheets
                    .iter()
                    .position(|s| s.name.eq_ignore_ascii_case(&span.start))
                    .ok_or(())?;
                let last = sheets
                    .iter()
                    .position(|s| s.name.eq_ignore_ascii_case(end))
                    .ok_or(())?;
                if first > last {
                    return Err(());
                }
                Ok((first..=last).collect())
            }
        },
    }
}

/// Everything a formula can read while one workbook is evaluated: the sheets,
/// and the values already computed in dependency order.
struct Book<'a> {
    sheets: &'a [SheetData],
    values: &'a std::cell::RefCell<HashMap<CellKey, EvaluatedValue>>,
}

impl<'a> Book<'a> {
    fn value(&self, sheet: usize, row: u32, col: u32) -> EvaluatedValue {
        if let Some(value) = self.values.borrow().get(&(sheet, row, col)) {
            return value.clone();
        }
        self.sheets
            .get(sheet)
            .and_then(|s| s.get_cell(row, col))
            .map(|cell| cell.evaluated_value.clone())
            .unwrap_or(EvaluatedValue::Empty)
    }
}

/// A reference to a sheet that is not in the workbook. The formula gets
/// `#REF!`, unless the function around it catches errors itself.
fn has_missing_sheet(expr: &Expr, book: &Book, current: usize) -> bool {
    match expr {
        Expr::CellRef { sheet, .. }
        | Expr::RangeRef { sheet, .. }
        | Expr::ColumnRange { sheet, .. }
        | Expr::RowRange { sheet, .. } => span_sheets(book.sheets, sheet, current).is_err(),
        Expr::BinaryOp { left, right, .. } => {
            has_missing_sheet(left, book, current) || has_missing_sheet(right, book, current)
        }
        Expr::UnaryOp { expr, .. } => has_missing_sheet(expr, book, current),
        Expr::FunctionCall { name, args } => {
            // IFERROR and IFNA turn the error into their own answer.
            if matches!(name.as_str(), "IFERROR" | "IFNA") {
                false
            } else {
                args.iter().any(|arg| has_missing_sheet(arg, book, current))
            }
        }
        Expr::Literal(_) => false,
    }
}

impl FormulaEngine {
    pub fn new() -> Self {
        Self {
            registry: FunctionRegistry::new(),
        }
    }

    /// Recompute every formula in the workbook. Cross-sheet references are
    /// resolved by name, and all sheets take part in one dependency order.
    /// Returns the cells whose value changed, as `(sheet index, row, col)`.
    pub fn evaluate_workbook(&self, workbook: &mut Workbook) -> Vec<CellKey> {
        self.evaluate_sheets(&mut workbook.sheets)
    }

    /// Recompute one sheet on its own. Any reference to another sheet gives
    /// `#REF!`, because there is no other sheet here.
    pub fn evaluate_sheet(&self, sheet: &mut SheetData) -> Vec<(u32, u32)> {
        let changed = self.evaluate_sheets(std::slice::from_mut(sheet));
        changed
            .into_iter()
            .filter(|(s, _, _)| *s == 0)
            .map(|(_, row, col)| (row, col))
            .collect()
    }

    /// Evaluate one formula text at a cell position, reading the values that
    /// are already in the workbook. Used by a colour rule of kind "formula".
    pub fn evaluate_formula_text(
        &self,
        workbook: &Workbook,
        sheet_idx: usize,
        formula: &str,
        row: u32,
        col: u32,
    ) -> EvaluatedValue {
        let tokens = match tokenize(formula) {
            Ok(tokens) => tokens,
            Err(_) => return EvaluatedValue::Error("VALUE!".to_string()),
        };
        let ast = match Parser::new(tokens).parse() {
            Ok(ast) => ast,
            Err(_) => return EvaluatedValue::Error("NAME?".to_string()),
        };
        let values = std::cell::RefCell::new(HashMap::new());
        let book = Book {
            sheets: &workbook.sheets,
            values: &values,
        };
        self.eval_expr(&ast, &book, sheet_idx, row, col)
    }

    fn evaluate_sheets(&self, sheets: &mut [SheetData]) -> Vec<CellKey> {
        let mut changed: Vec<CellKey> = Vec::new();
        let mut dag = DependencyGraph::new();
        let mut asts: HashMap<CellKey, Expr> = HashMap::new();
        let mut values: HashMap<CellKey, EvaluatedValue> = HashMap::new();

        // 1. Parse every formula in every sheet and record its dependencies
        //    across the whole workbook.
        for (sheet_idx, sheet) in sheets.iter().enumerate() {
            let cell_keys: Vec<(u32, u32)> = sheet.cells.keys().cloned().collect();
            for (row, col) in cell_keys {
                let raw = match sheet.cells.get(&(row, col)) {
                    Some(cell) if cell.raw_value.starts_with('=') => cell.raw_value.clone(),
                    _ => continue,
                };
                let key = (sheet_idx, row, col);
                match tokenize(&raw) {
                    Ok(tokens) => match Parser::new(tokens).parse() {
                        Ok(ast) => {
                            let mut deps = Vec::new();
                            collect_dependencies(&ast, sheet_idx, sheets, &mut deps);
                            dag.update_cell_dependencies(key, &deps);
                            asts.insert(key, ast);
                        }
                        Err(_) => {
                            values.insert(key, EvaluatedValue::Error("VALUE!".to_string()));
                        }
                    },
                    Err(_) => {
                        values.insert(key, EvaluatedValue::Error("VALUE!".to_string()));
                    }
                }
            }
        }

        // 2. One evaluation order for the whole workbook. A circular group is
        //    marked `#CIRC!` and taken out, so the rest still gets fresh values.
        let order: Vec<CellKey> = loop {
            match dag.get_eval_order() {
                Ok(nodes) => break nodes,
                Err(cycle_key) => {
                    values.insert(cycle_key, EvaluatedValue::Error("CIRC!".to_string()));
                    dag.remove_node(cycle_key);
                }
            }
        };

        // 3. Evaluate in that order. `values` holds the results computed so far.
        {
            let cell_values = std::cell::RefCell::new(values);
            let book = Book {
                sheets,
                values: &cell_values,
            };
            for key in order {
                if let Some(ast) = asts.get(&key) {
                    let (sheet_idx, row, col) = key;
                    let result = self.eval_expr(ast, &book, sheet_idx, row, col);
                    cell_values.borrow_mut().insert(key, result);
                }
            }
            values = cell_values.into_inner();
        }

        // 4. Write the new values back and report what changed.
        for (key, value) in values {
            let (sheet_idx, row, col) = key;
            if let Some(cell) = sheets
                .get_mut(sheet_idx)
                .and_then(|sheet| sheet.cells.get_mut(&(row, col)))
            {
                if cell.evaluated_value != value {
                    cell.evaluated_value = value;
                    changed.push(key);
                }
            }
        }

        changed
    }

    /// Cells of a whole column or row range, limited to the used part of the
    /// sheet. A 3D span adds the same range of each sheet in the span.
    fn whole_range_rows(expr: &Expr, book: &Book, current: usize) -> Vec<Vec<EvaluatedValue>> {
        let mut rows = Vec::new();
        match expr {
            Expr::ColumnRange { sheet, start_col, end_col } => {
                let targets = match span_sheets(book.sheets, sheet, current) {
                    Ok(list) => list,
                    Err(_) => return rows,
                };
                let low = (*start_col).min(*end_col).max(1);
                let high = (*start_col).max(*end_col);
                for target in targets {
                    let last_row = book.sheets[target].max_row.max(1);
                    for row in 1..=last_row {
                        let mut line = Vec::new();
                        for col in low..=high {
                            line.push(book.value(target, row, col));
                        }
                        rows.push(line);
                    }
                }
            }
            Expr::RowRange { sheet, start_row, end_row } => {
                let targets = match span_sheets(book.sheets, sheet, current) {
                    Ok(list) => list,
                    Err(_) => return rows,
                };
                let low = (*start_row).min(*end_row).max(1);
                let high = (*start_row).max(*end_row);
                for target in targets {
                    let last_col = book.sheets[target].max_col.max(1);
                    for row in low..=high {
                        let mut line = Vec::new();
                        for col in 1..=last_col {
                            line.push(book.value(target, row, col));
                        }
                        rows.push(line);
                    }
                }
            }
            _ => {}
        }
        rows
    }

    /// Evaluate one expression. `ctx_row` and `ctx_col` are the position of the
    /// formula cell, so `ROW()` and `COLUMN()` can answer without arguments.
    fn eval_expr(&self, expr: &Expr, book: &Book, current: usize, ctx_row: u32, ctx_col: u32) -> EvaluatedValue {
        match expr {
            Expr::Literal(val) => val.clone(),
            Expr::CellRef { sheet, coord } => match span_sheets(book.sheets, sheet, current) {
                Err(_) => EvaluatedValue::Error("REF!".to_string()),
                Ok(_) if is_3d(sheet) => {
                    EvaluatedValue::Error("VALUE! A 3D reference needs a function such as SUM".to_string())
                }
                Ok(targets) => book.value(targets[0], coord.row, coord.col),
            },
            Expr::RangeRef { .. } => {
                EvaluatedValue::Error("VALUE! Unexpected range reference in single value position".to_string())
            }
            Expr::ColumnRange { .. } | Expr::RowRange { .. } => EvaluatedValue::Error(
                "VALUE! A whole column or row needs a function such as SUM".to_string(),
            ),
            Expr::UnaryOp { op, expr } => {
                let val = self.eval_expr(expr, book, current, ctx_row, ctx_col);
                match (op.as_str(), val) {
                    ("-", EvaluatedValue::Number(n)) => EvaluatedValue::Number(-n),
                    ("+", EvaluatedValue::Number(n)) => EvaluatedValue::Number(n),
                    (_, other @ EvaluatedValue::Error(_)) => other,
                    _ => EvaluatedValue::Error("VALUE! Invalid unary operation".to_string()),
                }
            }
            Expr::BinaryOp { op, left, right } => {
                let left_val = self.eval_expr(left, book, current, ctx_row, ctx_col);
                let right_val = self.eval_expr(right, book, current, ctx_row, ctx_col);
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
                        if let Expr::CellRef { sheet, coord } = &args[0] {
                            if span_sheets(book.sheets, sheet, current).is_err() {
                                return EvaluatedValue::Error("REF!".to_string());
                            }
                            if is_3d(sheet) {
                                return EvaluatedValue::Error(
                                    "VALUE! A 3D reference has more than one row and column".to_string(),
                                );
                            }
                            return EvaluatedValue::Number(if name == "ROW" {
                                coord.row as f64
                            } else {
                                coord.col as f64
                            });
                        }
                    }
                    _ => {}
                }

                // A sheet that is not there gives `#REF!` for the whole call,
                // unless this function is one that turns errors into answers.
                if !matches!(name.as_str(), "IFERROR" | "IFNA")
                    && args.iter().any(|arg| has_missing_sheet(arg, book, current))
                {
                    return EvaluatedValue::Error("REF!".to_string());
                }

                let mut evaluated_args = Vec::new();
                for arg in args {
                    match arg {
                        Expr::CellRef { sheet, coord } if is_3d(sheet) => {
                            match span_sheets(book.sheets, sheet, current) {
                                Err(_) => evaluated_args
                                    .push(ArgValue::Single(EvaluatedValue::Error("REF!".to_string()))),
                                Ok(targets) => {
                                    let rows = targets
                                        .iter()
                                        .map(|target| vec![book.value(*target, coord.row, coord.col)])
                                        .collect();
                                    evaluated_args.push(ArgValue::Range(rows));
                                }
                            }
                        }
                        Expr::RangeRef { sheet, start, end } => {
                            match span_sheets(book.sheets, sheet, current) {
                                Err(_) => evaluated_args
                                    .push(ArgValue::Single(EvaluatedValue::Error("REF!".to_string()))),
                                Ok(targets) => {
                                    let min_row = start.row.min(end.row);
                                    let max_row = start.row.max(end.row);
                                    let min_col = start.col.min(end.col);
                                    let max_col = start.col.max(end.col);
                                    let mut rows = Vec::new();
                                    for target in targets {
                                        for r in min_row..=max_row {
                                            let mut row_vals = Vec::new();
                                            for c in min_col..=max_col {
                                                row_vals.push(book.value(target, r, c));
                                            }
                                            rows.push(row_vals);
                                        }
                                    }
                                    evaluated_args.push(ArgValue::Range(rows));
                                }
                            }
                        }
                        Expr::ColumnRange { .. } | Expr::RowRange { .. } => {
                            evaluated_args.push(ArgValue::Range(Self::whole_range_rows(arg, book, current)));
                        }
                        _ => {
                            let val = self.eval_expr(arg, book, current, ctx_row, ctx_col);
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
            _ => EvaluatedValue::Error("VALUE!".to_string()),
        }
    }
}

/// Every cell a formula reads, as `(sheet, row, col)`. A reference to a sheet
/// that does not exist adds no dependency: it evaluates to `#REF!`.
fn collect_dependencies(expr: &Expr, current: usize, sheets: &[SheetData], deps: &mut Vec<CellKey>) {
    match expr {
        Expr::CellRef { sheet, coord } => {
            if let Ok(targets) = span_sheets(sheets, sheet, current) {
                for target in targets {
                    deps.push((target, coord.row, coord.col));
                }
            }
        }
        Expr::RangeRef { sheet, start, end } => {
            if let Ok(targets) = span_sheets(sheets, sheet, current) {
                let min_row = start.row.min(end.row);
                let max_row = start.row.max(end.row);
                let min_col = start.col.min(end.col);
                let max_col = start.col.max(end.col);
                for target in targets {
                    for r in min_row..=max_row {
                        for c in min_col..=max_col {
                            deps.push((target, r, c));
                        }
                    }
                }
            }
        }
        // A whole column or row only depends on the cells the sheet has.
        Expr::ColumnRange { sheet, start_col, end_col } => {
            if let Ok(targets) = span_sheets(sheets, sheet, current) {
                let low = (*start_col).min(*end_col);
                let high = (*start_col).max(*end_col);
                for target in targets {
                    for (row, col) in sheets[target].cells.keys() {
                        if *col >= low && *col <= high && *row > 0 {
                            deps.push((target, *row, *col));
                        }
                    }
                }
            }
        }
        Expr::RowRange { sheet, start_row, end_row } => {
            if let Ok(targets) = span_sheets(sheets, sheet, current) {
                let low = (*start_row).min(*end_row);
                let high = (*start_row).max(*end_row);
                for target in targets {
                    for (row, col) in sheets[target].cells.keys() {
                        if *row >= low && *row <= high && *col > 0 {
                            deps.push((target, *row, *col));
                        }
                    }
                }
            }
        }
        Expr::BinaryOp { left, right, .. } => {
            collect_dependencies(left, current, sheets, deps);
            collect_dependencies(right, current, sheets, deps);
        }
        Expr::UnaryOp { expr, .. } => {
            collect_dependencies(expr, current, sheets, deps);
        }
        Expr::FunctionCall { args, .. } => {
            for arg in args {
                collect_dependencies(arg, current, sheets, deps);
            }
        }
        Expr::Literal(_) => {}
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

    // ---- Phase 13: formulas that read other sheets ----

    fn book_with(names: &[&str]) -> Workbook {
        let mut wb = Workbook::blank();
        wb.sheets = names.iter().map(|name| SheetData::new(name.to_string())).collect();
        wb.active_sheet = 0;
        wb
    }

    fn set(wb: &mut Workbook, sheet: usize, a1: &str, raw: &str) {
        let coord = crate::formula::lexer::parse_cell_coord(a1).expect("cell coord");
        wb.sheets[sheet].set_cell_value(coord.row, coord.col, raw.to_string());
    }

    fn at(wb: &Workbook, sheet: usize, a1: &str) -> EvaluatedValue {
        let coord = crate::formula::lexer::parse_cell_coord(a1).expect("cell coord");
        wb.sheets[sheet].get_cell(coord.row, coord.col).expect("cell").evaluated_value.clone()
    }

    #[test]
    fn cross_sheet_references_read_the_other_sheet() {
        let engine = FormulaEngine::new();
        let mut wb = book_with(&["Sheet1", "Sheet2"]);
        set(&mut wb, 0, "A1", "10");
        set(&mut wb, 1, "A1", "5");
        set(&mut wb, 1, "B1", "=Sheet1!A1*2");
        set(&mut wb, 1, "B2", "=Sheet2!A1+1");
        set(&mut wb, 1, "B3", "=sheet1!a1+sheet1!a1");
        engine.evaluate_workbook(&mut wb);

        assert_eq!(at(&wb, 1, "B1"), EvaluatedValue::Number(20.0));
        assert_eq!(at(&wb, 1, "B2"), EvaluatedValue::Number(6.0));
        assert_eq!(at(&wb, 1, "B3"), EvaluatedValue::Number(20.0));
    }

    #[test]
    fn quoted_names_ranges_and_absolute_marks() {
        let engine = FormulaEngine::new();
        let mut wb = book_with(&["Sheet1", "My Sheet", "It's", "A!B"]);
        set(&mut wb, 0, "A1", "7");
        set(&mut wb, 1, "A1", "1");
        set(&mut wb, 1, "A2", "2");
        set(&mut wb, 1, "B2", "3");
        set(&mut wb, 2, "A1", "100");
        set(&mut wb, 3, "C3", "50");
        set(&mut wb, 0, "B1", "='My Sheet'!B2+$Sheet1!$A$1");
        set(&mut wb, 0, "B2", "=SUM('My Sheet'!A1:B2)");
        set(&mut wb, 0, "B3", "='It''s'!A1+'A!B'!C3");
        set(&mut wb, 0, "B4", "=SUM($Sheet1!$A$1)");
        engine.evaluate_workbook(&mut wb);

        assert_eq!(at(&wb, 0, "B1"), EvaluatedValue::Number(10.0));
        assert_eq!(at(&wb, 0, "B2"), EvaluatedValue::Number(6.0));
        assert_eq!(at(&wb, 0, "B3"), EvaluatedValue::Number(150.0));
        assert_eq!(at(&wb, 0, "B4"), EvaluatedValue::Number(7.0));
    }

    #[test]
    fn three_d_ranges_add_every_sheet_in_tab_order() {
        let engine = FormulaEngine::new();
        let mut wb = book_with(&["Sheet1", "Sheet2", "Sheet3", "Sheet4"]);
        set(&mut wb, 0, "A1", "1");
        set(&mut wb, 1, "A1", "2");
        set(&mut wb, 1, "A2", "4");
        set(&mut wb, 2, "A1", "3");
        set(&mut wb, 3, "A1", "1000");
        set(&mut wb, 0, "B1", "=SUM(Sheet1:Sheet3!A1)");
        set(&mut wb, 0, "B2", "=SUM(Sheet1:Sheet2!A1:A2)");
        set(&mut wb, 0, "B3", "=COUNT(Sheet1:Sheet3!A1)");
        set(&mut wb, 0, "B4", "=Sheet1:Sheet3!A1");
        engine.evaluate_workbook(&mut wb);

        assert_eq!(at(&wb, 0, "B1"), EvaluatedValue::Number(6.0));
        assert_eq!(at(&wb, 0, "B2"), EvaluatedValue::Number(7.0));
        assert_eq!(at(&wb, 0, "B3"), EvaluatedValue::Number(3.0));
        assert!(matches!(at(&wb, 0, "B4"), EvaluatedValue::Error(e) if e.starts_with("VALUE!")));
    }

    #[test]
    fn a_missing_sheet_gives_ref_and_iferror_can_catch_it() {
        let engine = FormulaEngine::new();
        let mut wb = book_with(&["Sheet1", "Sheet2"]);
        set(&mut wb, 0, "A1", "=Sheet9!A1");
        set(&mut wb, 0, "A2", "=Sheet9!A1+1");
        set(&mut wb, 0, "A3", "=SUM(Sheet9!A1:B2)");
        set(&mut wb, 0, "A4", "=SUM(Sheet9!A1)");
        set(&mut wb, 0, "A5", "=IFERROR(Sheet9!A1, 42)");
        set(&mut wb, 0, "A6", "=SUM(IFERROR(Sheet9!A1, 42))");
        set(&mut wb, 0, "A7", "=SUM(Sheet1:Sheet9!A1)");
        set(&mut wb, 0, "A8", "=SUM(Sheet2:Sheet1!A1)");
        set(&mut wb, 0, "A9", "=SUM(Sheet9!A:A)");
        set(&mut wb, 0, "A10", "=ROW(Sheet9!A1)");
        engine.evaluate_workbook(&mut wb);

        for cell in ["A1", "A2", "A3", "A4", "A7", "A8", "A9", "A10"] {
            assert!(
                matches!(at(&wb, 0, cell), EvaluatedValue::Error(ref e) if e.starts_with("REF!")),
                "{} gave {:?}",
                cell,
                at(&wb, 0, cell)
            );
        }
        assert_eq!(at(&wb, 0, "A5"), EvaluatedValue::Number(42.0));
        assert_eq!(at(&wb, 0, "A6"), EvaluatedValue::Number(42.0));
    }

    #[test]
    fn recalc_across_sheets_follows_the_real_order() {
        let engine = FormulaEngine::new();
        let mut wb = book_with(&["Sheet1", "Sheet2", "Sheet3"]);
        set(&mut wb, 2, "C1", "5");
        set(&mut wb, 1, "B1", "=Sheet3!C1+1");
        set(&mut wb, 0, "A1", "=Sheet2!B1*2");
        set(&mut wb, 2, "C2", "=Sheet1!A1+Sheet2!B1");
        engine.evaluate_workbook(&mut wb);
        assert_eq!(at(&wb, 0, "A1"), EvaluatedValue::Number(12.0));
        assert_eq!(at(&wb, 2, "C2"), EvaluatedValue::Number(18.0));

        // One edit on Sheet3 must reach the values on the other sheets.
        set(&mut wb, 2, "C1", "10");
        let changed = engine.evaluate_workbook(&mut wb);
        assert_eq!(at(&wb, 1, "B1"), EvaluatedValue::Number(11.0));
        assert_eq!(at(&wb, 0, "A1"), EvaluatedValue::Number(22.0));
        assert_eq!(at(&wb, 2, "C2"), EvaluatedValue::Number(33.0));
        assert!(changed.contains(&(0, 1, 1)), "Sheet1!A1 changed: {:?}", changed);
        assert!(changed.contains(&(2, 2, 3)), "Sheet3!C2 changed: {:?}", changed);
        assert!(!changed.contains(&(2, 1, 3)), "the input itself did not change");
    }

    #[test]
    fn cross_sheet_circular_references_give_circ() {
        let engine = FormulaEngine::new();
        let mut wb = book_with(&["Sheet1", "Sheet2"]);
        set(&mut wb, 0, "A1", "=Sheet2!A1+1");
        set(&mut wb, 1, "A1", "=Sheet1!A1+1");
        set(&mut wb, 0, "B1", "99");
        set(&mut wb, 1, "B1", "=Sheet1!B1*2");
        engine.evaluate_workbook(&mut wb);

        assert!(matches!(at(&wb, 0, "A1"), EvaluatedValue::Error(e) if e == "CIRC!"));
        assert!(matches!(at(&wb, 1, "A1"), EvaluatedValue::Error(e) if e == "CIRC!"));
        // Cells outside the circle still get their value.
        assert_eq!(at(&wb, 1, "B1"), EvaluatedValue::Number(198.0));
    }

    #[test]
    fn every_error_code_is_an_error_value() {
        let engine = FormulaEngine::new();
        let mut wb = book_with(&["Sheet1"]);
        let codes = ["VALUE!", "DIV/0!", "NAME?", "REF!", "NUM!", "N/A", "NULL!", "CIRC!"];
        for (i, code) in codes.iter().enumerate() {
            let cell = format!("A{}", i + 1);
            set(&mut wb, 0, &cell, &format!("=#{}", code));
        }
        set(&mut wb, 0, "B1", "=IFERROR(#NULL!, 5)");
        set(&mut wb, 0, "B2", "=1/0");
        set(&mut wb, 0, "B3", "=SQRT(-1)");
        set(&mut wb, 0, "B4", "=NA()");
        set(&mut wb, 0, "B5", "=NOSUCHFN(1)");
        set(&mut wb, 0, "B6", "=\"a\"+1");
        engine.evaluate_workbook(&mut wb);

        for (i, code) in codes.iter().enumerate() {
            let cell = format!("A{}", i + 1);
            let got = at(&wb, 0, &cell);
            assert_eq!(got, EvaluatedValue::Error(code.to_string()), "{}", cell);
            let text = got.to_display_string();
            assert!(text.starts_with('#'), "{} shows {}", cell, text);
        }
        assert_eq!(at(&wb, 0, "B1"), EvaluatedValue::Number(5.0));
        assert_eq!(at(&wb, 0, "B2"), EvaluatedValue::Error("DIV/0!".to_string()));
        assert_eq!(at(&wb, 0, "B3"), EvaluatedValue::Error("NUM! SQRT negative input".to_string()));
        assert_eq!(at(&wb, 0, "B4"), EvaluatedValue::Error("N/A".to_string()));
        assert!(matches!(at(&wb, 0, "B5"), EvaluatedValue::Error(e) if e.starts_with("NAME?")));
        assert_eq!(at(&wb, 0, "B6"), EvaluatedValue::Error("VALUE!".to_string()));
    }

    #[test]
    fn renaming_a_sheet_rewrites_formulas_and_keeps_values() {
        let engine = FormulaEngine::new();
        let mut wb = book_with(&["Sheet1", "My Sheet"]);
        set(&mut wb, 1, "A1", "25");
        set(&mut wb, 0, "A1", "='My Sheet'!A1*2");
        set(&mut wb, 0, "A2", "=SUM('Sheet1:My Sheet'!A1)");
        engine.evaluate_workbook(&mut wb);
        assert_eq!(at(&wb, 0, "A1"), EvaluatedValue::Number(50.0));

        // What the rename command does: rename the sheet and fix every formula.
        let old = wb.sheets[1].name.clone();
        let new = "Costs 2026";
        for sheet in &mut wb.sheets {
            for cell in sheet.cells.values_mut() {
                if cell.raw_value.starts_with('=') {
                    cell.raw_value = crate::formula::sheet_names::rename_sheet_in_formula(&cell.raw_value, &old, new);
                }
            }
        }
        wb.sheets[1].name = new.to_string();
        engine.evaluate_workbook(&mut wb);

        assert_eq!(wb.sheets[0].get_cell(1, 1).unwrap().raw_value, "='Costs 2026'!A1*2");
        assert_eq!(at(&wb, 0, "A1"), EvaluatedValue::Number(50.0));
        assert_eq!(wb.sheets[0].get_cell(2, 1).unwrap().raw_value, "=SUM('Sheet1:Costs 2026'!A1)");
        assert_eq!(at(&wb, 0, "A2"), EvaluatedValue::Number(75.0));
        // The old name no longer exists, so a formula that still uses it breaks.
        set(&mut wb, 0, "A3", "='My Sheet'!A1");
        engine.evaluate_workbook(&mut wb);
        assert!(matches!(at(&wb, 0, "A3"), EvaluatedValue::Error(e) if e == "REF!"));
    }

    #[test]
    fn cross_sheet_formulas_survive_save_and_reopen() {
        let engine = FormulaEngine::new();
        let mut wb = book_with(&["Sheet1", "My Sheet"]);
        set(&mut wb, 1, "A1", "7");
        set(&mut wb, 1, "A2", "8");
        set(&mut wb, 0, "A1", "=SUM('My Sheet'!A1:A2)");
        engine.evaluate_workbook(&mut wb);
        assert_eq!(at(&wb, 0, "A1"), EvaluatedValue::Number(15.0));

        let bytes = crate::io::xlsx_writer::save_workbook_to_bytes(&wb).expect("save");
        let mut reopened = crate::io::xlsx_reader::load_workbook_from_bytes(&bytes, "reopen.xlsx").expect("reopen");
        assert_eq!(reopened.sheets.len(), 2);
        assert_eq!(reopened.sheets[1].name, "My Sheet");
        assert_eq!(reopened.sheets[0].get_cell(1, 1).expect("formula cell").raw_value, "=SUM('My Sheet'!A1:A2)");

        engine.evaluate_workbook(&mut reopened);
        assert_eq!(at(&reopened, 0, "A1"), EvaluatedValue::Number(15.0));
    }
}
