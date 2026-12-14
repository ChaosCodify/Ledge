pub mod math;
pub mod logic;
pub mod lookup;
pub mod text;
pub mod date;
pub mod numfmt;

use std::collections::HashMap;
use crate::model::cell::EvaluatedValue;

#[derive(Debug, Clone)]
pub enum ArgValue {
    Single(EvaluatedValue),
    Range(Vec<Vec<EvaluatedValue>>),
}

impl ArgValue {
    pub fn flatten(&self) -> Vec<EvaluatedValue> {
        match self {
            ArgValue::Single(val) => vec![val.clone()],
            ArgValue::Range(rows) => {
                let mut list = Vec::new();
                for row in rows {
                    for cell in row {
                        list.push(cell.clone());
                    }
                }
                list
            }
        }
    }
}

pub type FunctionFn = fn(args: &[ArgValue]) -> EvaluatedValue;

pub struct FunctionRegistry {
    functions: HashMap<String, FunctionFn>,
}

impl FunctionRegistry {
    pub fn new() -> Self {
        let mut registry = Self {
            functions: HashMap::new(),
        };
        registry.register_defaults();
        registry
    }

    pub fn register(&mut self, name: &str, func: FunctionFn) {
        self.functions.insert(name.to_ascii_uppercase(), func);
    }

    pub fn call(&self, name: &str, args: &[ArgValue]) -> EvaluatedValue {
        let upper_name = name.to_ascii_uppercase();
        if let Some(func) = self.functions.get(&upper_name) {
            func(args)
        } else {
            EvaluatedValue::Error(format!("NAME? Unknown function '{}'", name))
        }
    }

    fn register_defaults(&mut self) {
        math::register(self);
        logic::register(self);
        lookup::register(self);
        text::register(self);
        date::register(self);
    }
}
