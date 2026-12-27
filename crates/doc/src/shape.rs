//! Shapes: a stable id, sparse cells, geometry sections, text, children and glue.

use imbl::OrdMap;
use serde::{Deserialize, Serialize};

use crate::cell::{Cell, CellValue};

/// A shape's id, stable for the life of the document (collaboration and the journal use it).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(transparent)]
pub struct ShapeId(pub u64);

/// A number, or the text of one: as a map key an id is text in JSON, and inside a tagged message
/// (the welcome of a live room) serde hands it over as such.
impl<'de> Deserialize<'de> for ShapeId {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Id;
        impl serde::de::Visitor<'_> for Id {
            type Value = ShapeId;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("a shape id")
            }
            fn visit_u64<E: serde::de::Error>(self, v: u64) -> Result<ShapeId, E> {
                Ok(ShapeId(v))
            }
            fn visit_i64<E: serde::de::Error>(self, v: i64) -> Result<ShapeId, E> {
                u64::try_from(v).map(ShapeId).map_err(E::custom)
            }
            fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<ShapeId, E> {
                v.parse().map(ShapeId).map_err(E::custom)
            }
        }
        d.deserialize_any(Id)
    }
}

impl std::fmt::Display for ShapeId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// What kind of object a shape is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ShapeKind {
    /// A 2-D shape (box, ellipse…).
    #[default]
    Shape,
    /// A 1-D shape: a connector or line with a begin and an end.
    Connector,
    /// A group of child shapes.
    Group,
    /// A container (plain, swimlane, list, pool): members are the shapes on it.
    Container,
    /// Whiteboard: a sticky note.
    Sticky,
    /// Whiteboard: a frame (presentation order).
    Frame,
    /// Whiteboard: a freehand stroke.
    Ink,
    /// Whiteboard: a card (Kanban fields).
    Card,
    /// A text-only shape.
    Text,
    /// An embedded raster image (bytes in [`Shape::image`]).
    Image,
}

impl ShapeKind {
    pub fn is_one_d(self) -> bool {
        matches!(self, ShapeKind::Connector)
    }
}

/// Container flavours.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ContainerKind {
    #[default]
    Plain,
    /// A swimlane (lane of a cross-functional flowchart).
    Swimlane,
    /// A list: members stacked in order.
    List,
    /// A BPMN pool.
    Pool,
}

/// A geometry row kind (cells X, Y, A, B, C, D of the row hold its parameters).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RowKind {
    MoveTo,
    LineTo,
    /// Circular arc to (X, Y) with bow A (distance from chord midpoint to arc).
    ArcTo,
    /// Elliptical arc to (X, Y) through control (A, B); C angle of major axis, D ratio.
    EllipticalArcTo,
    /// Ellipse centred at (X, Y) with a point on the major axis (A, B) and one on the minor (C, D).
    Ellipse,
    /// Like MoveTo/LineTo with X, Y as fractions of Width, Height.
    RelMoveTo,
    RelLineTo,
    /// Cubic Bézier to (X, Y) with controls (A, B) and (C, D) (relative, like RelCubBezTo).
    RelCubBezTo,
}

impl RowKind {
    pub fn name(self) -> &'static str {
        match self {
            RowKind::MoveTo => "MoveTo",
            RowKind::LineTo => "LineTo",
            RowKind::ArcTo => "ArcTo",
            RowKind::EllipticalArcTo => "EllipticalArcTo",
            RowKind::Ellipse => "Ellipse",
            RowKind::RelMoveTo => "RelMoveTo",
            RowKind::RelLineTo => "RelLineTo",
            RowKind::RelCubBezTo => "RelCubBezTo",
        }
    }
    pub fn from_name(s: &str) -> Option<RowKind> {
        Some(match s {
            "MoveTo" => RowKind::MoveTo,
            "LineTo" => RowKind::LineTo,
            "ArcTo" => RowKind::ArcTo,
            "EllipticalArcTo" => RowKind::EllipticalArcTo,
            "Ellipse" => RowKind::Ellipse,
            "RelMoveTo" => RowKind::RelMoveTo,
            "RelLineTo" => RowKind::RelLineTo,
            "RelCubBezTo" => RowKind::RelCubBezTo,
            _ => return None,
        })
    }
    /// The parameter cells this row uses.
    pub fn params(self) -> &'static [&'static str] {
        match self {
            RowKind::MoveTo | RowKind::LineTo | RowKind::RelMoveTo | RowKind::RelLineTo => &["X", "Y"],
            RowKind::ArcTo => &["X", "Y", "A"],
            RowKind::EllipticalArcTo | RowKind::Ellipse | RowKind::RelCubBezTo => &["X", "Y", "A", "B", "C", "D"],
        }
    }
}

/// One geometry section: its rows' kinds and flags. The row parameters are cells named
/// `Geometry{section}.{param}{row}` (1-based), e.g. `Geometry1.X2`.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
pub struct GeomSection {
    pub rows: Vec<RowKind>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub no_fill: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub no_line: bool,
    /// A face in shadow (the top or the side of a cube): 0 none, 1 light, 2 dark.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub shade: u8,
}

fn is_zero(v: &u8) -> bool {
    *v == 0
}

/// Name of a geometry parameter cell.
pub fn geom_cell(section: usize, param: &str, row: usize) -> String {
    format!("Geometry{section}.{param}{row}")
}

/// Where a connector end is glued.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Glue {
    pub shape: ShapeId,
    /// `None` = dynamic glue (to the shape: the nearest side is chosen while routing);
    /// `Some(i)` = static glue to connection point `i` (0-based).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub point: Option<usize>,
}

/// Whiteboard extras (sticky notes, cards, ink, frames).
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
pub struct Board {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub author: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    /// Who voted (one entry per vote).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub votes: Vec<String>,
    /// Freehand points in shape-local coordinates: (x, y, pressure).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ink: Vec<[f64; 3]>,
    /// Card fields (Kanban): status, assignee, due…
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fields: Vec<(String, String)>,
    /// Frame: position in the presentation order.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<u32>,
}

/// A link from a shape to a data-source row.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DataLink {
    pub source: String,
    pub key: String,
}

/// A shape.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
pub struct Shape {
    pub id: ShapeId,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    #[serde(default)]
    pub kind: ShapeKind,
    /// The master this shape is an instance of (key into `Document::masters`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub master: Option<String>,
    /// Named style (key into `Document::styles`): cells inherited after the master's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style: Option<String>,
    /// Local cells (only those that differ from the master).
    #[serde(default, skip_serializing_if = "OrdMap::is_empty")]
    pub cells: OrdMap<String, Cell>,
    /// Local geometry; `None` = the master's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub geometry: Option<Vec<GeomSection>>,
    /// Number of connection points; `None` = the master's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connections: Option<usize>,
    /// Number of control handles; `None` = the master's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub controls: Option<usize>,
    /// The shape's text; `None` = the master's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<ShapeId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<ShapeId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub begin_glue: Option<Glue>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_glue: Option<Glue>,
    /// Container flavour, when `kind == Container`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub container: Option<ContainerKind>,
    /// The container this shape is a member of.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub member_of: Option<ShapeId>,
    /// Layer indices this shape belongs to.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub layers: Vec<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub board: Option<Board>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data_link: Option<DataLink>,
    /// Hyperlink target.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
    /// Embedded image bytes (PNG/JPEG), base64 in the file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    /// VSDX XML this shape carried that VisioCraft doesn't model: written back verbatim (§1.2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preserved_xml: Option<String>,
    /// VSDX shape attributes (Master, MasterShape, styles, UniqueID…) written back verbatim.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub preserved_attrs: Vec<(String, String)>,
    /// Formula results (filled by the `cells` engine; not saved).
    #[serde(skip)]
    pub computed: OrdMap<String, CellValue>,
}

impl Shape {
    pub fn new(id: ShapeId, kind: ShapeKind) -> Shape {
        Shape { id, kind, ..Shape::default() }
    }

    /// Sets a local constant cell.
    pub fn set(&mut self, name: &str, v: impl Into<CellValue>) {
        self.cells.insert(name.to_string(), Cell::value(v));
        self.computed.remove(name);
    }

    /// Sets a local formula cell.
    pub fn set_formula(&mut self, name: &str, f: &str) {
        self.cells.insert(name.to_string(), Cell::formula(f));
    }

    /// Whether any local cell is unsupported (came from a file with a formula we can't evaluate).
    pub fn has_unsupported(&self) -> bool {
        self.cells.values().any(|c| c.unsupported)
    }

    /// Shape-data entries (`Prop.*`), name without prefix.
    pub fn props(&self) -> impl Iterator<Item = (&str, &Cell)> {
        self.cells.iter().filter_map(|(k, v)| k.strip_prefix(crate::cell::names::PROP_PREFIX).map(|n| (n, v)))
    }
}
