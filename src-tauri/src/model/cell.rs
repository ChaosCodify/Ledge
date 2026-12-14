use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum EvaluatedValue {
    Empty,
    Number(f64),
    Text(String),
    Boolean(bool),
    Error(String),
}

impl EvaluatedValue {
    pub fn to_display_string(&self) -> String {
        match self {
            EvaluatedValue::Empty => String::new(),
            EvaluatedValue::Number(n) => {
                if n.fract() == 0.0 && n.abs() < 1e15 {
                    format!("{:.0}", n)
                } else {
                    format!("{}", n)
                }
            }
            EvaluatedValue::Text(s) => s.clone(),
            EvaluatedValue::Boolean(b) => if *b { "TRUE".to_string() } else { "FALSE".to_string() },
            EvaluatedValue::Error(e) => format!("#{}", e),
        }
    }
}

/// `serde(default)` on the struct: a format that names only some fields (for
/// example just a fill colour on an empty cell) keeps the defaults for the rest.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct CellFormat {
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub font_size: Option<u16>,
    pub font_color: Option<String>,
    pub bg_color: Option<String>,
    pub align: Option<String>, // "left", "center", "right"
    pub vertical_align: Option<String>, // "top", "middle", "bottom"
    pub number_format: Option<String>,
    pub wrap_text: bool,
    /// Text angle in degrees, -90 to 90. 0 or None lies flat. Positive turns up.
    pub text_rotation: Option<i32>,
    pub border_style: Option<String>, // "solid"
    pub border_color: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CellData {
    pub raw_value: String,
    pub evaluated_value: EvaluatedValue,
    pub format: CellFormat,
}

impl CellData {
    pub fn new(raw_value: String) -> Self {
        let evaluated_value = if raw_value.starts_with('=') {
            EvaluatedValue::Empty
        } else if let Ok(num) = raw_value.parse::<f64>() {
            EvaluatedValue::Number(num)
        } else if raw_value.eq_ignore_ascii_case("TRUE") {
            EvaluatedValue::Boolean(true)
        } else if raw_value.eq_ignore_ascii_case("FALSE") {
            EvaluatedValue::Boolean(false)
        } else if raw_value.is_empty() {
            EvaluatedValue::Empty
        } else {
            EvaluatedValue::Text(raw_value.clone())
        };

        Self {
            raw_value,
            evaluated_value,
            format: CellFormat::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_partial_format_keeps_the_defaults() {
        // The grid sends only the field the user changed on an empty cell.
        let format: CellFormat = serde_json::from_str(r##"{"bg_color":"#FFCC00"}"##).unwrap();
        assert_eq!(format.bg_color.as_deref(), Some("#FFCC00"));
        assert!(!format.bold);
        assert!(!format.italic);
        assert_eq!(format.font_size, None);
        assert_eq!(format.text_rotation, None);
    }
}
