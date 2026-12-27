//! Pages: foreground or background, their shapes, z-order and layers.

use imbl::{OrdMap, Vector};
use serde::{Deserialize, Serialize};
use visiocraft_units::DrawingScale;

use crate::shape::{Shape, ShapeId};

/// A layer: shapes can belong to several; visibility/lock/print apply to members.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Layer {
    pub name: String,
    #[serde(default = "yes")]
    pub visible: bool,
    #[serde(default)]
    pub locked: bool,
    #[serde(default = "yes")]
    pub print: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
}

fn yes() -> bool {
    true
}

impl Layer {
    pub fn new(name: &str) -> Layer {
        Layer { name: name.to_string(), visible: true, locked: false, print: true, color: None }
    }
}

/// A page.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Page {
    pub id: u32,
    pub name: String,
    /// A background page (shown behind the pages that use it).
    #[serde(default)]
    pub background: bool,
    /// The background page shown behind this one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background_page: Option<u32>,
    /// Page size (inches).
    pub width: f64,
    pub height: f64,
    /// The page grows and shrinks by whole sheets of this size to hold the drawing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_size: Option<(f64, f64)>,
    #[serde(default)]
    pub scale: DrawingScale,
    /// An infinite whiteboard canvas (page size only bounds printing).
    #[serde(default)]
    pub infinite: bool,
    pub shapes: OrdMap<ShapeId, Shape>,
    /// Top-level shapes back to front (children are ordered in their parent).
    pub z: Vector<ShapeId>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub layers: Vec<Layer>,
    /// Grid spacing (inches); 0 = automatic.
    #[serde(default)]
    pub grid: f64,
    /// Room left between shapes by automatic spacing: across and down (inches).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spacing: Option<(f64, f64)>,
    /// Automatic arrangements keep shapes off the edges of the sheets.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub avoid_breaks: bool,
    /// Page-level XML VisioCraft doesn't model (VSDX), written back verbatim.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preserved_xml: Option<String>,
}

impl Page {
    pub fn new(id: u32, name: &str) -> Page {
        Page {
            id,
            name: name.to_string(),
            background: false,
            background_page: None,
            width: 11.0,
            height: 8.5,
            auto_size: None,
            scale: DrawingScale::default(),
            infinite: false,
            shapes: OrdMap::new(),
            z: Vector::new(),
            layers: Vec::new(),
            grid: 0.0,
            spacing: None,
            avoid_breaks: false,
            preserved_xml: None,
        }
    }

    pub fn shape(&self, id: ShapeId) -> Option<&Shape> {
        self.shapes.get(&id)
    }

    pub fn shape_mut(&mut self, id: ShapeId) -> Option<&mut Shape> {
        self.shapes.get_mut(&id)
    }

    /// Adds a shape on top (or inside its `parent`, which must exist).
    pub fn add(&mut self, shape: Shape) {
        let id = shape.id;
        match shape.parent {
            Some(p) if self.shapes.contains_key(&p) => {
                if let Some(ps) = self.shapes.get_mut(&p) {
                    ps.children.push(id);
                }
            }
            _ => self.z.push_back(id),
        }
        self.shapes.insert(id, shape);
    }

    /// Removes a shape and its children; connectors glued to it are unglued. Returns the removed
    /// shapes (for undo / operations).
    pub fn remove(&mut self, id: ShapeId) -> Vec<Shape> {
        let mut gone = Vec::new();
        let mut stack = vec![id];
        while let Some(s) = stack.pop() {
            if let Some(shape) = self.shapes.remove(&s) {
                stack.extend(shape.children.iter().copied());
                gone.push(shape);
            }
        }
        let ids: Vec<ShapeId> = gone.iter().map(|s| s.id).collect();
        self.z.retain(|z| !ids.contains(z));
        let keys: Vec<ShapeId> = self.shapes.keys().copied().collect();
        for k in keys {
            if let Some(s) = self.shapes.get_mut(&k) {
                s.children.retain(|c| !ids.contains(c));
                if s.begin_glue.is_some_and(|g| ids.contains(&g.shape)) {
                    s.begin_glue = None;
                }
                if s.end_glue.is_some_and(|g| ids.contains(&g.shape)) {
                    s.end_glue = None;
                }
                if s.member_of.is_some_and(|m| ids.contains(&m)) {
                    s.member_of = None;
                }
            }
        }
        gone
    }

    /// Every shape id in paint order (back to front, children after their parent).
    pub fn paint_order(&self) -> Vec<ShapeId> {
        let mut out = Vec::with_capacity(self.shapes.len());
        let mut stack: Vec<ShapeId> = self.z.iter().rev().copied().collect();
        let mut guard = 0usize;
        while let Some(id) = stack.pop() {
            guard += 1;
            if guard > self.shapes.len().saturating_mul(2) + 16 {
                break;
            }
            out.push(id);
            if let Some(s) = self.shapes.get(&id) {
                stack.extend(s.children.iter().rev().copied());
            }
        }
        out
    }

    /// Moves a top-level shape in the z-order: `to_front` or back; `step` one place or all the way.
    pub fn reorder(&mut self, id: ShapeId, to_front: bool, all_the_way: bool) -> bool {
        let Some(i) = self.z.index_of(&id) else { return false };
        let n = self.z.len();
        let j = match (to_front, all_the_way) {
            (true, true) => n - 1,
            (true, false) => (i + 1).min(n - 1),
            (false, true) => 0,
            (false, false) => i.saturating_sub(1),
        };
        if i == j {
            return false;
        }
        self.z.remove(i);
        self.z.insert(j, id);
        true
    }

    /// Whether a shape is hidden or locked by its layers.
    pub fn layer_state(&self, shape: &Shape) -> (bool, bool) {
        let mut visible = true;
        let mut locked = false;
        for l in &shape.layers {
            if let Some(layer) = self.layers.get(*l as usize) {
                visible &= layer.visible;
                locked |= layer.locked;
            }
        }
        (visible, locked)
    }
}
