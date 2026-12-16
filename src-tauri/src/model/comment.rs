//! Cell comments (Excel notes): a short text attached to one cell.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Comment {
    pub row: u32,
    pub col: u32,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub author: String,
}
