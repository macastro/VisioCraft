//! VisioCraft document model (L1).
//!
//! A [`Document`] has pages; a [`Page`] has shapes; a [`Shape`] is a stable id plus **sparse
//! cells** (ADR-1) inherited from its master ([`Master`], from a stencil) and its style, geometry
//! sections, text, children, glue and whiteboard extras. Persistent maps (`imbl`) make snapshots
//! for undo and branches for AI previews cheap.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

pub mod cell;
mod geometry;
pub mod page;
pub mod shape;
pub mod stencils;

use imbl::OrdMap;
use serde::{Deserialize, Serialize};

pub use cell::{Cell, CellValue, names};
pub use geometry::{connection_points, control_points, distance_to_path, hit_test, local_path, local_sections, page_path, shape_bounds, transform};
pub use page::{Layer, Page};
pub use shape::{Board, ContainerKind, DataLink, GeomSection, Glue, RowKind, Shape, ShapeId, ShapeKind, geom_cell};
pub use visiocraft_color::Color;
pub use visiocraft_geom::kurbo;

/// Errors from document edits.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum DocError {
    #[error("no page {0}")]
    NoPage(u32),
    #[error("no shape {0}")]
    NoShape(ShapeId),
    #[error("no master `{0}`")]
    NoMaster(String),
    #[error("{0}")]
    Invalid(String),
}

/// A master: a template shape in a stencil; instances inherit its cells.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Master {
    /// Stable key (`flow.process`, `bpmn.task`…).
    pub id: String,
    /// Display name (English) and Spanish name.
    pub name: String,
    #[serde(default)]
    pub name_es: String,
    /// The stencil it belongs to (`flowchart`, `bpmn`…).
    pub stencil: String,
    /// Search keywords.
    #[serde(default)]
    pub keywords: Vec<String>,
    /// The template shape (cells, geometry, text, connection points, controls).
    pub shape: Shape,
    /// Semantic role in the diagram graph (`process`, `decision`, `start`, `end`, `task`,
    /// `gateway`, `event`, `entity`, `class`…) used by validation and diagrams-as-code.
    #[serde(default)]
    pub role: String,
}

/// A named style: cells inherited after the master's.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
pub struct Style {
    pub name: String,
    pub cells: OrdMap<String, Cell>,
}

/// A theme: colours and font used by `THEMEVAL()`-like defaults and the Design tab.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Theme {
    pub name: String,
    pub fill: String,
    pub line: String,
    pub text: String,
    pub accent: Vec<String>,
    pub font: String,
}

impl Default for Theme {
    fn default() -> Self {
        Theme {
            name: "Azul".into(),
            fill: "#DCE8F7".into(),
            line: "#2F5D8A".into(),
            text: "#1B1F24".into(),
            accent: vec!["#2F5D8A".into(), "#3C8D5A".into(), "#C0662B".into(), "#8A4FA3".into(), "#B8A11F".into(), "#2E8C8C".into()],
            font: "Ubuntu".into(),
        }
    }
}

/// Built-in themes (our own colours).
pub fn themes() -> Vec<Theme> {
    let t = |name: &str, fill: &str, line: &str, text: &str, accent: &[&str]| Theme {
        name: name.into(),
        fill: fill.into(),
        line: line.into(),
        text: text.into(),
        accent: accent.iter().map(|s| s.to_string()).collect(),
        font: "Ubuntu".into(),
    };
    vec![
        Theme::default(),
        t("Lino", "#F4EFE6", "#6B5B45", "#2B2620", &["#6B5B45", "#9C7A4B", "#5E7D63", "#A35D4F"]),
        t("Bosque", "#E3F1E5", "#2E6B3F", "#132018", &["#2E6B3F", "#7BA05B", "#C9A227", "#3E7C8C"]),
        t("Carbón", "#2B2F36", "#9AA4B2", "#F2F4F7", &["#5FA8D3", "#F2B134", "#E4572E", "#76B041"]),
        t("Coral", "#FDE7DF", "#C4533A", "#2A1612", &["#C4533A", "#E89F71", "#5B8E7D", "#3D5A80"]),
        t("Monocromo", "#FFFFFF", "#222222", "#111111", &["#222222", "#555555", "#888888", "#BBBBBB"]),
    ]
}

/// Column type in a data source.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ColumnKind {
    #[default]
    Text,
    Number,
    Bool,
    Date,
}

/// An external data source (CSV/XLSX) linked to shapes by key.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
pub struct DataSource {
    pub name: String,
    pub columns: Vec<(String, ColumnKind)>,
    pub rows: Vec<Vec<String>>,
    /// The key column used to link rows to shapes.
    pub key: usize,
    /// Where it was loaded from (for refresh).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<String>,
}

impl DataSource {
    pub fn column(&self, name: &str) -> Option<usize> {
        self.columns.iter().position(|(n, _)| n.eq_ignore_ascii_case(name))
    }
    pub fn row_by_key(&self, key: &str) -> Option<&Vec<String>> {
        self.rows.iter().find(|r| r.get(self.key).is_some_and(|k| k == key))
    }
}

/// A data graphic / conditional formatting rule applied to shapes linked to a source.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DataRule {
    pub source: String,
    pub column: String,
    /// `color` (fill by value), `text` (append value), `bar` (data bar), `icon` (flag icon).
    pub kind: String,
    /// Comparison: `>`, `<`, `=`, `contains`, or empty for "always".
    #[serde(default)]
    pub op: String,
    #[serde(default)]
    pub value: String,
    /// Colour for `color`/`icon`, max for `bar`.
    #[serde(default)]
    pub arg: String,
}

/// A reaction on a comment.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Reaction {
    pub emoji: String,
    pub by: String,
}

/// A comment, anchored to a shape or a page point.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Comment {
    pub id: u64,
    pub page: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shape: Option<ShapeId>,
    #[serde(default)]
    pub at: (f64, f64),
    pub author: String,
    pub text: String,
    #[serde(default)]
    pub time: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub replies: Vec<Comment>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reactions: Vec<Reaction>,
    #[serde(default)]
    pub resolved: bool,
}

impl Comment {
    /// `@name` mentions in the text.
    pub fn mentions(&self) -> Vec<String> {
        self.text
            .split_whitespace()
            .filter_map(|w| w.strip_prefix('@'))
            .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric() && c != '_' && c != '.').to_string())
            .filter(|w| !w.is_empty())
            .collect()
    }
}

/// A whiteboard timer / vote session (session state stored with the board).
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
pub struct BoardSession {
    /// Timer end, seconds since the epoch, if running.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timer_end: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timer_seconds: Option<f64>,
    /// Voting: open, and votes per person.
    #[serde(default)]
    pub voting: bool,
    #[serde(default)]
    pub votes_per_person: u32,
}

/// Document metadata.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
pub struct Meta {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub description: String,
    /// The diagram type (`flowchart`, `bpmn`, `uml.class`, `er`, `org`, `mindmap`, `whiteboard`…).
    #[serde(default)]
    pub diagram_type: String,
    /// Words the spelling check accepts in this document.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dictionary: Vec<String>,
}

/// The document.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Document {
    pub meta: Meta,
    pub pages: Vec<Page>,
    pub masters: OrdMap<String, Master>,
    #[serde(default)]
    pub styles: OrdMap<String, Style>,
    #[serde(default)]
    pub theme: Theme,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub data: Vec<DataSource>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub data_rules: Vec<DataRule>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub comments: Vec<Comment>,
    #[serde(default)]
    pub board: BoardSession,
    /// Next shape / comment id.
    pub next_id: u64,
    /// VSDX package parts VisioCraft doesn't model (path → base64 bytes), written back verbatim.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub preserved_parts: Vec<(String, String)>,
}

impl Default for Document {
    fn default() -> Self {
        Document::new()
    }
}

/// Defaults for cells nothing else sets (constant or formula).
pub const DEFAULTS: &[(&str, &str)] = &[
    ("Width", "1"),
    ("Height", "0.75"),
    ("LocPinX", "=Width*0.5"),
    ("LocPinY", "=Height*0.5"),
    ("Angle", "0"),
    ("FlipX", "0"),
    ("FlipY", "0"),
    ("LineWeight", "0.01"),
    ("LineColor", "#2F5D8A"),
    ("LinePattern", "1"),
    ("FillForegnd", "#FFFFFF"),
    ("FillPattern", "1"),
    ("FillForegndTrans", "0"),
    ("Rounding", "0"),
    ("BeginArrow", "0"),
    ("EndArrow", "0"),
    ("Char.Size", "0.1528"),
    ("Char.Color", "#1B1F24"),
    ("Char.Style", "0"),
    ("Char.Font", "Ubuntu"),
    ("Para.HorzAlign", "1"),
    ("VerticalAlign", "1"),
    ("LeftMargin", "0.05"),
    ("TxtAngle", "0"),
    ("ShapeRouteStyle", "1"),
    ("HideText", "0"),
];

/// A default cell value, parsed: `=…` is a formula, `#…`/text a string, else a number.
pub fn default_cell(name: &str) -> Option<Cell> {
    let (_, v) = DEFAULTS.iter().find(|(n, _)| *n == name)?;
    Some(parse_literal(v))
}

/// Parses an author-written cell literal: `=formula`, a number, `TRUE`/`FALSE`, or a string.
pub fn parse_literal(v: &str) -> Cell {
    if let Some(f) = v.strip_prefix('=') {
        return Cell::formula(f);
    }
    if let Ok(n) = v.trim().parse::<f64>() {
        return Cell::value(n);
    }
    match v.trim().to_ascii_uppercase().as_str() {
        "TRUE" => Cell::value(true),
        "FALSE" => Cell::value(false),
        _ => Cell::value(v),
    }
}

/// The local pin defaults (`LocPinX = Width*0.5`, `LocPinY = Height*0.5`) are evaluated
/// implicitly rather than as a formula cell per shape (a 100k-note board would otherwise carry
/// 200k formulas). Returns the size cell the pin follows when `name` uses that default.
pub fn implicit_source(doc: &Document, shape: &Shape, name: &str) -> Option<&'static str> {
    let base = match name {
        "LocPinX" => "Width",
        "LocPinY" => "Height",
        _ => return None,
    };
    if shape.cells.contains_key(name) {
        return None;
    }
    if shape.master.as_ref().and_then(|m| doc.masters.get(m)).is_some_and(|m| m.shape.cells.contains_key(name)) {
        return None;
    }
    if shape.style.as_ref().and_then(|s| doc.styles.get(s)).is_some_and(|s| s.cells.contains_key(name)) {
        return None;
    }
    Some(base)
}

impl Document {
    /// A new document with one page and the built-in stencils loaded.
    pub fn new() -> Document {
        let mut masters = OrdMap::new();
        for m in stencils::all() {
            masters.insert(m.id.clone(), m);
        }
        Document {
            meta: Meta::default(),
            pages: vec![Page::new(1, "Página-1")],
            masters,
            styles: OrdMap::new(),
            theme: Theme::default(),
            data: Vec::new(),
            data_rules: Vec::new(),
            comments: Vec::new(),
            board: BoardSession::default(),
            next_id: 1,
            preserved_parts: Vec::new(),
        }
    }

    /// A fresh shape id.
    pub fn alloc_id(&mut self) -> ShapeId {
        let id = ShapeId(self.next_id);
        self.next_id = self.next_id.saturating_add(1);
        id
    }

    pub fn page(&self, id: u32) -> Option<&Page> {
        self.pages.iter().find(|p| p.id == id)
    }

    pub fn page_mut(&mut self, id: u32) -> Option<&mut Page> {
        self.pages.iter_mut().find(|p| p.id == id)
    }

    /// The cell a shape sees for `name`: local → master → style → defaults.
    pub fn cell<'a>(&'a self, shape: &'a Shape, name: &str) -> Option<std::borrow::Cow<'a, Cell>> {
        if let Some(c) = shape.cells.get(name) {
            return Some(std::borrow::Cow::Borrowed(c));
        }
        if let Some(m) = shape.master.as_ref().and_then(|m| self.masters.get(m))
            && let Some(c) = m.shape.cells.get(name)
        {
            return Some(std::borrow::Cow::Borrowed(c));
        }
        if let Some(st) = shape.style.as_ref().and_then(|s| self.styles.get(s))
            && let Some(c) = st.cells.get(name)
        {
            return Some(std::borrow::Cow::Borrowed(c));
        }
        default_cell(name).map(std::borrow::Cow::Owned)
    }

    /// The value a shape shows for `name`: the computed result for formula cells, else the
    /// constant (local, inherited, default).
    pub fn value(&self, shape: &Shape, name: &str) -> CellValue {
        if let Some(v) = shape.computed.get(name) {
            return v.clone();
        }
        if let Some(base) = implicit_source(self, shape, name) {
            return CellValue::Num(self.num(shape, base) * 0.5);
        }
        match self.cell(shape, name) {
            Some(c) if c.formula.is_none() || c.unsupported => c.value.clone(),
            Some(c) => c.value.clone(),
            None => CellValue::Num(0.0),
        }
    }

    pub fn num(&self, shape: &Shape, name: &str) -> f64 {
        self.value(shape, name).num()
    }

    /// Every cell name the shape sees (local, master, style, defaults).
    pub fn cell_names(&self, shape: &Shape) -> Vec<String> {
        let mut names: std::collections::BTreeSet<String> = shape.cells.keys().cloned().collect();
        if let Some(m) = shape.master.as_ref().and_then(|m| self.masters.get(m)) {
            names.extend(m.shape.cells.keys().cloned());
        }
        if let Some(st) = shape.style.as_ref().and_then(|s| self.styles.get(s)) {
            names.extend(st.cells.keys().cloned());
        }
        names.extend(DEFAULTS.iter().map(|(n, _)| n.to_string()));
        names.into_iter().collect()
    }

    pub fn master_of(&self, shape: &Shape) -> Option<&Master> {
        shape.master.as_ref().and_then(|m| self.masters.get(m))
    }

    /// The geometry the shape uses (local or the master's).
    pub fn geometry<'a>(&'a self, shape: &'a Shape) -> &'a [GeomSection] {
        if let Some(g) = &shape.geometry {
            return g;
        }
        self.master_of(shape).and_then(|m| m.shape.geometry.as_deref()).unwrap_or(&[])
    }

    /// The shape's text (local or the master's).
    pub fn text<'a>(&'a self, shape: &'a Shape) -> &'a str {
        if let Some(t) = &shape.text {
            return t;
        }
        self.master_of(shape).and_then(|m| m.shape.text.as_deref()).unwrap_or("")
    }

    pub fn connection_count(&self, shape: &Shape) -> usize {
        shape.connections.or_else(|| self.master_of(shape).and_then(|m| m.shape.connections)).unwrap_or(0)
    }

    pub fn control_count(&self, shape: &Shape) -> usize {
        shape.controls.or_else(|| self.master_of(shape).and_then(|m| m.shape.controls)).unwrap_or(0)
    }

    /// The semantic role of a shape (from its master), e.g. `decision`.
    pub fn role(&self, shape: &Shape) -> String {
        if let Some(c) = shape.cells.get("User.role")
            && let CellValue::Str(s) = &c.value
        {
            return s.clone();
        }
        self.master_of(shape).map(|m| m.role.clone()).unwrap_or_default()
    }

    /// A data source by name.
    pub fn source(&self, name: &str) -> Option<&DataSource> {
        self.data.iter().find(|d| d.name.eq_ignore_ascii_case(name))
    }

    /// Counts shapes across pages.
    pub fn shape_count(&self) -> usize {
        self.pages.iter().map(|p| p.shapes.len()).sum()
    }
}

#[cfg(test)]
mod tests;
