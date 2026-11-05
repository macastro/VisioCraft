//! Cells: every shape property is a cell holding a constant or a formula (ADR-1).
//!
//! The document stores cells **sparsely**: a shape keeps only the cells that differ from what it
//! inherits (master → style → defaults). Formula results live in [`crate::Shape::computed`], which
//! the `cells` crate fills; constants need no evaluation.

use serde::{Deserialize, Serialize};

/// A cell's value: numbers are in internal units (inches, radians).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum CellValue {
    Num(f64),
    Bool(bool),
    Str(String),
    /// An evaluation error (cycle, bad reference…) with its message.
    #[serde(skip)]
    Error(String),
}

impl Default for CellValue {
    fn default() -> Self {
        CellValue::Num(0.0)
    }
}

impl CellValue {
    pub fn num(&self) -> f64 {
        match self {
            CellValue::Num(n) if n.is_finite() => *n,
            CellValue::Bool(b) => f64::from(u8::from(*b)),
            CellValue::Str(s) => s.trim().parse().unwrap_or(0.0),
            _ => 0.0,
        }
    }
    pub fn boolean(&self) -> bool {
        match self {
            CellValue::Num(n) => *n != 0.0,
            CellValue::Bool(b) => *b,
            CellValue::Str(s) => matches!(s.to_ascii_uppercase().as_str(), "TRUE" | "1"),
            CellValue::Error(_) => false,
        }
    }
    pub fn text(&self) -> String {
        match self {
            CellValue::Num(n) => {
                let r = (n * 1e6).round() / 1e6;
                if r.fract() == 0.0 && r.abs() < 1e15 { format!("{}", r as i64) } else { format!("{r}") }
            }
            CellValue::Bool(b) => if *b { "TRUE" } else { "FALSE" }.into(),
            CellValue::Str(s) => s.clone(),
            CellValue::Error(e) => format!("#ERR {e}"),
        }
    }
    pub fn is_error(&self) -> bool {
        matches!(self, CellValue::Error(_))
    }
}

impl From<f64> for CellValue {
    fn from(v: f64) -> Self {
        CellValue::Num(if v.is_finite() { v } else { 0.0 })
    }
}
impl From<bool> for CellValue {
    fn from(v: bool) -> Self {
        CellValue::Bool(v)
    }
}
impl From<&str> for CellValue {
    fn from(v: &str) -> Self {
        CellValue::Str(v.to_string())
    }
}
impl From<String> for CellValue {
    fn from(v: String) -> Self {
        CellValue::Str(v)
    }
}

/// A stored cell: a constant, or a formula (whose last result is cached in `computed`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cell {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub formula: Option<String>,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub value: CellValue,
    /// The cell came from a file and its formula isn't understood: its last value is kept and
    /// written back unchanged (plan §8, C2-5).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unsupported: bool,
}

fn is_zero(v: &CellValue) -> bool {
    *v == CellValue::Num(0.0)
}

impl Cell {
    pub fn value(v: impl Into<CellValue>) -> Cell {
        Cell { formula: None, value: v.into(), unsupported: false }
    }
    pub fn formula(f: impl Into<String>) -> Cell {
        Cell { formula: Some(f.into()), value: CellValue::Num(0.0), unsupported: false }
    }
}

/// Names of the standard cells (the shape-sheet vocabulary).
pub mod names {
    pub const PIN_X: &str = "PinX";
    pub const PIN_Y: &str = "PinY";
    pub const WIDTH: &str = "Width";
    pub const HEIGHT: &str = "Height";
    pub const LOC_PIN_X: &str = "LocPinX";
    pub const LOC_PIN_Y: &str = "LocPinY";
    pub const ANGLE: &str = "Angle";
    pub const FLIP_X: &str = "FlipX";
    pub const FLIP_Y: &str = "FlipY";
    pub const BEGIN_X: &str = "BeginX";
    pub const BEGIN_Y: &str = "BeginY";
    pub const END_X: &str = "EndX";
    pub const END_Y: &str = "EndY";
    pub const LINE_WEIGHT: &str = "LineWeight";
    pub const LINE_COLOR: &str = "LineColor";
    pub const LINE_PATTERN: &str = "LinePattern";
    pub const ROUNDING: &str = "Rounding";
    pub const BEGIN_ARROW: &str = "BeginArrow";
    pub const END_ARROW: &str = "EndArrow";
    pub const FILL_FOREGND: &str = "FillForegnd";
    pub const FILL_PATTERN: &str = "FillPattern";
    pub const FILL_TRANSPARENCY: &str = "FillForegndTrans";
    pub const CHAR_SIZE: &str = "Char.Size";
    pub const CHAR_COLOR: &str = "Char.Color";
    pub const CHAR_STYLE: &str = "Char.Style";
    pub const CHAR_FONT: &str = "Char.Font";
    pub const PARA_HORZ_ALIGN: &str = "Para.HorzAlign";
    pub const VERTICAL_ALIGN: &str = "VerticalAlign";
    pub const LEFT_MARGIN: &str = "LeftMargin";
    pub const TXT_ANGLE: &str = "TxtAngle";
    pub const ROUTE_STYLE: &str = "ShapeRouteStyle";
    pub const LOCK_WIDTH: &str = "LockWidth";
    pub const LOCK_HEIGHT: &str = "LockHeight";
    pub const LOCK_GEOMETRY: &str = "LockVtxEdit";
    pub const HIDE_TEXT: &str = "HideText";
    pub const CONTROL_PREFIX: &str = "Controls.";
    pub const PROP_PREFIX: &str = "Prop.";
    pub const USER_PREFIX: &str = "User.";
    pub const CONNECTION_PREFIX: &str = "Connections.";
}
