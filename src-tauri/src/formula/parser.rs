use super::lexer::{CellCoord, SheetSpan, Token};
use crate::model::cell::EvaluatedValue;

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Literal(EvaluatedValue),
    /// `A1`, `Sheet2!A1`, `'My Sheet'!$B$2`, `Sheet1:Sheet3!A1`.
    CellRef { sheet: Option<SheetSpan>, coord: CellCoord },
    /// `A1:B4`, `Sheet2!A1:B4`, `Sheet1:Sheet3!A1:B4`.
    RangeRef { sheet: Option<SheetSpan>, start: CellCoord, end: CellCoord },
    /// `A:C` — a whole column range. Bounds use the sheet's used rows.
    ColumnRange { sheet: Option<SheetSpan>, start_col: u32, end_col: u32 },
    /// `2:5` — a whole row range. Bounds use the sheet's used columns.
    RowRange { sheet: Option<SheetSpan>, start_row: u32, end_row: u32 },
    BinaryOp {
        op: String,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    UnaryOp {
        op: String,
        expr: Box<Expr>,
    },
    FunctionCall {
        name: String,
        args: Vec<Expr>,
    },
}

pub struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    pub fn new(tokens: Vec<Token>) -> Self {
        Self { tokens, pos: 0 }
    }

    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    fn advance(&mut self) -> Option<Token> {
        if self.pos < self.tokens.len() {
            let tok = self.tokens[self.pos].clone();
            self.pos += 1;
            Some(tok)
        } else {
            None
        }
    }

    pub fn parse(&mut self) -> Result<Expr, String> {
        let expr = self.parse_comparison()?;
        if self.pos < self.tokens.len() {
            return Err(format!("Unexpected token remaining: {:?}", self.peek()));
        }
        Ok(expr)
    }

    // Comparison: =, <>, <, >, <=, >=
    fn parse_comparison(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_concat()?;
        while let Some(Token::Op(op)) = self.peek() {
            if ["=", "<>", "<", ">", "<=", ">="].contains(&op.as_str()) {
                let op = op.clone();
                self.advance();
                let right = self.parse_concat()?;
                left = Expr::BinaryOp {
                    op,
                    left: Box::new(left),
                    right: Box::new(right),
                };
            } else {
                break;
            }
        }
        Ok(left)
    }

    // String Concatenation: &
    fn parse_concat(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_additive()?;
        while let Some(Token::Op(op)) = self.peek() {
            if op == "&" {
                let op = op.clone();
                self.advance();
                let right = self.parse_additive()?;
                left = Expr::BinaryOp {
                    op,
                    left: Box::new(left),
                    right: Box::new(right),
                };
            } else {
                break;
            }
        }
        Ok(left)
    }

    // Additive: +, -
    fn parse_additive(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_multiplicative()?;
        while let Some(Token::Op(op)) = self.peek() {
            if op == "+" || op == "-" {
                let op = op.clone();
                self.advance();
                let right = self.parse_multiplicative()?;
                left = Expr::BinaryOp {
                    op,
                    left: Box::new(left),
                    right: Box::new(right),
                };
            } else {
                break;
            }
        }
        Ok(left)
    }

    // Multiplicative: *, /
    fn parse_multiplicative(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_power()?;
        while let Some(Token::Op(op)) = self.peek() {
            if op == "*" || op == "/" {
                let op = op.clone();
                self.advance();
                let right = self.parse_power()?;
                left = Expr::BinaryOp {
                    op,
                    left: Box::new(left),
                    right: Box::new(right),
                };
            } else {
                break;
            }
        }
        Ok(left)
    }

    // Power: ^
    fn parse_power(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_unary()?;
        while let Some(Token::Op(op)) = self.peek() {
            if op == "^" {
                let op = op.clone();
                self.advance();
                let right = self.parse_unary()?;
                left = Expr::BinaryOp {
                    op,
                    left: Box::new(left),
                    right: Box::new(right),
                };
            } else {
                break;
            }
        }
        Ok(left)
    }

    // Unary: +, -
    fn parse_unary(&mut self) -> Result<Expr, String> {
        if let Some(Token::Op(op)) = self.peek() {
            if op == "+" || op == "-" {
                let op = op.clone();
                self.advance();
                let expr = self.parse_unary()?;
                return Ok(Expr::UnaryOp {
                    op,
                    expr: Box::new(expr),
                });
            }
        }
        self.parse_primary()
    }

    // Primary: literals, cell refs, range refs, function calls, parenthesized expr
    fn parse_primary(&mut self) -> Result<Expr, String> {
        match self.advance() {
            Some(Token::Number(num)) => Ok(Expr::Literal(EvaluatedValue::Number(num))),
            Some(Token::StringLiteral(s)) => Ok(Expr::Literal(EvaluatedValue::Text(s))),
            Some(Token::Boolean(b)) => Ok(Expr::Literal(EvaluatedValue::Boolean(b))),
            Some(Token::ErrorLit(code)) => Ok(Expr::Literal(EvaluatedValue::Error(code))),
            Some(Token::CellRef(coord)) => Ok(Expr::CellRef { sheet: None, coord }),
            Some(Token::RangeRef { start, end }) => Ok(Expr::RangeRef { sheet: None, start, end }),
            Some(Token::ColumnRange { start, end }) => Ok(Expr::ColumnRange {
                sheet: None,
                start_col: start,
                end_col: end,
            }),
            Some(Token::RowRange { start, end }) => Ok(Expr::RowRange {
                sheet: None,
                start_row: start,
                end_row: end,
            }),
            Some(Token::SheetPrefix(span)) => match self.advance() {
                Some(Token::CellRef(coord)) => Ok(Expr::CellRef {
                    sheet: Some(span),
                    coord,
                }),
                Some(Token::RangeRef { start, end }) => Ok(Expr::RangeRef {
                    sheet: Some(span),
                    start,
                    end,
                }),
                Some(Token::ColumnRange { start, end }) => Ok(Expr::ColumnRange {
                    sheet: Some(span),
                    start_col: start,
                    end_col: end,
                }),
                Some(Token::RowRange { start, end }) => Ok(Expr::RowRange {
                    sheet: Some(span),
                    start_row: start,
                    end_row: end,
                }),
                // A sheet in front of an error value: `Sheet2!#REF!`.
                Some(Token::ErrorLit(code)) => Ok(Expr::Literal(EvaluatedValue::Error(code))),
                other => Err(format!(
                    "A sheet name must be followed by a cell or a range, not {:?}",
                    other
                )),
            },
            Some(Token::Ident(name)) => {
                if let Some(Token::LParen) = self.peek() {
                    self.advance(); // Consume LParen
                    let mut args = Vec::new();
                    if let Some(Token::RParen) = self.peek() {
                        self.advance(); // Consume RParen (no args)
                    } else {
                        loop {
                            let arg = self.parse_comparison()?;
                            args.push(arg);
                            if let Some(Token::Comma) = self.peek() {
                                self.advance(); // Consume comma
                            } else if let Some(Token::RParen) = self.peek() {
                                self.advance(); // Consume RParen
                                break;
                            } else {
                                return Err("Expected ',' or ')' in function call".to_string());
                            }
                        }
                    }
                    Ok(Expr::FunctionCall { name, args })
                } else {
                    Err(format!("Unknown identifier '{}'", name))
                }
            }
            Some(Token::LParen) => {
                let expr = self.parse_comparison()?;
                if let Some(Token::RParen) = self.advance() {
                    Ok(expr)
                } else {
                    Err("Missing matching closing parenthesis ')'".to_string())
                }
            }
            token => Err(format!("Unexpected token: {:?}", token)),
        }
    }
}
