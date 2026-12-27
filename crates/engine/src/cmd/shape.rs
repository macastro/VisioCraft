//! Shapes: add, delete, move, resize, rotate, flip, text, cells, data, links, containers.

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use visiocraft_doc::kurbo::Point;
use visiocraft_doc::{Cell, ContainerKind, Shape, ShapeId, ShapeKind, names, parse_literal, shape_bounds};

use super::{Ids, ok};
use crate::registry::{Registry, m};
use crate::{CmdError, Op, Session, fail};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct AddParams {
    /// Master id (`flow.process`, `bpmn.task`…; see `stencil.list`).
    pub master: String,
    /// Centre x (inches); default: next free spot.
    #[serde(default)]
    pub x: Option<f64>,
    /// Centre y (inches, up).
    #[serde(default)]
    pub y: Option<f64>,
    #[serde(default)]
    pub width: Option<f64>,
    #[serde(default)]
    pub height: Option<f64>,
    #[serde(default)]
    pub text: Option<String>,
    /// Put it inside this container.
    #[serde(default)]
    pub container: Option<u64>,
    /// Select the new shape (default true).
    #[serde(default)]
    pub select: Option<bool>,
}

/// Adds an instance of a master; returns its id.
pub fn add_master(s: &mut Session, p: &AddParams) -> Result<ShapeId, CmdError> {
    let Some(master) = s.doc.masters.get(&p.master).cloned() else {
        let close: Vec<String> =
            s.doc.masters.keys().filter(|k| k.contains(p.master.split('.').next_back().unwrap_or(""))).take(5).cloned().collect();
        return Err(CmdError::Params(format!(
            "no master `{}`{}",
            p.master,
            if close.is_empty() { String::new() } else { format!(" (did you mean {})", close.join(", ")) }
        )));
    };
    let (w, h) = (
        p.width.unwrap_or_else(|| master.shape.cells.get(names::WIDTH).map(|c| c.value.num()).unwrap_or(1.0)),
        p.height.unwrap_or_else(|| master.shape.cells.get(names::HEIGHT).map(|c| c.value.num()).unwrap_or(0.75)),
    );
    for (n, v) in [("x", p.x), ("y", p.y), ("width", Some(w)), ("height", Some(h))] {
        if let Some(v) = v
            && (!v.is_finite() || v.abs() > 1e6)
        {
            return Err(CmdError::Params(format!("{n} must be a finite number")));
        }
    }
    let (x, y) = match (p.x, p.y) {
        (Some(x), Some(y)) => (x, y),
        _ => free_spot(s),
    };
    let id = s.doc.next_id;
    let id = ShapeId(id);
    s.apply(Op::SetNextId { next: id.0 + 1 })?;
    let mut shape = Shape::new(id, master.shape.kind);
    shape.master = Some(master.id.clone());
    shape.container = master.shape.container;
    shape.name = format!("{}.{}", master.name.replace(' ', ""), id.0);
    if master.shape.kind.is_one_d() {
        shape.set(names::BEGIN_X, x - w / 2.0);
        shape.set(names::BEGIN_Y, y);
        shape.set(names::END_X, x + w / 2.0);
        shape.set(names::END_Y, y);
    } else {
        shape.set(names::PIN_X, x);
        shape.set(names::PIN_Y, y);
        if p.width.is_some() {
            shape.set(names::WIDTH, w.abs().max(0.01));
        }
        if p.height.is_some() {
            shape.set(names::HEIGHT, h.abs().max(0.0));
        }
    }
    if let Some(t) = &p.text {
        shape.text = Some(t.clone());
    }
    if matches!(shape.kind, ShapeKind::Sticky | ShapeKind::Card | ShapeKind::Ink | ShapeKind::Frame) {
        shape.board = Some(visiocraft_doc::Board { author: s.user.clone(), ..Default::default() });
    }
    if let Some(c) = p.container {
        if s.shape(ShapeId(c)).is_none_or(|c| c.kind != ShapeKind::Container) {
            return Err(CmdError::Params(format!("{c} is not a container")));
        }
        shape.member_of = Some(ShapeId(c));
    }
    s.apply(Op::AddShape { page: s.page, shape: Box::new(shape) })?;
    if p.container.is_none() {
        membership(s, &[id])?;
    }
    if p.select.unwrap_or(true) {
        s.selection = vec![id];
    }
    Ok(id)
}

/// A spot to the right of the last shape (or the page's top-left area).
fn free_spot(s: &Session) -> (f64, f64) {
    let Some(page) = s.page() else { return (2.0, 6.0) };
    let mut best: Option<visiocraft_doc::kurbo::Rect> = None;
    for sh in page.shapes.values().filter(|x| x.parent.is_none() && !x.kind.is_one_d()) {
        let b = shape_bounds(&s.doc, page, sh);
        best = Some(best.map_or(b, |r| r.union(b)));
    }
    match best {
        Some(r) if r.x1 + 1.5 < page.width.max(11.0) * 3.0 => (r.x1 + 1.0, r.y1 - 0.5),
        _ => (1.5, page.height - 1.5),
    }
}

/// Puts shapes into the topmost container under their centre (or takes them out).
pub fn membership(s: &mut Session, ids: &[ShapeId]) -> Result<(), CmdError> {
    let Some(page) = s.page() else { return Ok(()) };
    let containers: Vec<(ShapeId, visiocraft_doc::kurbo::Rect)> = page
        .paint_order()
        .into_iter()
        .rev()
        .filter_map(|id| page.shape(id).filter(|c| c.kind == ShapeKind::Container).map(|c| (id, shape_bounds(&s.doc, page, c))))
        .collect();
    let mut changes = Vec::new();
    for id in ids {
        let Some(sh) = page.shape(*id) else { continue };
        if sh.kind.is_one_d() || sh.parent.is_some() {
            continue;
        }
        let b = shape_bounds(&s.doc, page, sh);
        let c = b.center();
        let new =
            containers.iter().find(|(cid, r)| cid != id && r.contains(c) && r.area() > b.area() && !is_inside(page, *cid, *id)).map(|(cid, _)| *cid);
        if new != sh.member_of {
            let mut copy = sh.clone();
            copy.member_of = new;
            copy.computed.clear();
            changes.push(copy);
        }
    }
    for c in changes {
        s.apply(Op::SetShape { page: s.page, shape: Box::new(c) })?;
    }
    Ok(())
}

/// Whether `a` is (transitively) a member of `b`.
fn is_inside(page: &visiocraft_doc::Page, a: ShapeId, b: ShapeId) -> bool {
    let mut cur = page.shape(a).and_then(|s| s.member_of);
    let mut guard = 0;
    while let Some(c) = cur {
        if c == b {
            return true;
        }
        guard += 1;
        if guard > 64 {
            return false;
        }
        cur = page.shape(c).and_then(|s| s.member_of);
    }
    false
}

/// Members of a container, transitively.
pub fn members(page: &visiocraft_doc::Page, c: ShapeId) -> Vec<ShapeId> {
    let mut out = Vec::new();
    let mut stack = vec![c];
    while let Some(x) = stack.pop() {
        for (id, s) in page.shapes.iter() {
            if s.member_of == Some(x) && !out.contains(id) && out.len() < 100_000 {
                out.push(*id);
                stack.push(*id);
            }
        }
    }
    out
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MoveParams {
    #[serde(default)]
    pub ids: Option<Vec<u64>>,
    /// Move by (inches).
    #[serde(default)]
    pub dx: f64,
    #[serde(default)]
    pub dy: f64,
}

/// Moves shapes (and members of moved containers; free connector ends move too).
pub fn move_by(s: &mut Session, ids: &[ShapeId], dx: f64, dy: f64) -> Result<(), CmdError> {
    if !dx.is_finite() || !dy.is_finite() || dx.abs() > 1e6 || dy.abs() > 1e6 {
        return Err(CmdError::Params("dx and dy must be finite".into()));
    }
    let Some(page) = s.page() else { return fail("no page") };
    // What is inside something that moves too, goes with it.
    let carried = |id: ShapeId| {
        let up = |i: ShapeId| page.shape(i).and_then(|x| x.parent);
        std::iter::successors(up(id), |p| up(*p)).take(64).any(|p| ids.contains(&p))
    };
    let mut all: Vec<ShapeId> = ids.iter().copied().filter(|i| !carried(*i)).collect();
    for id in ids {
        if page.shape(*id).is_some_and(|x| x.kind == ShapeKind::Container || x.kind == ShapeKind::Frame) {
            all.extend(members(page, *id));
        }
    }
    all.sort();
    all.dedup();
    for id in &all {
        let Some(sh) = s.shape(*id) else { continue };
        if sh.kind.is_one_d() {
            let mut cells = Vec::new();
            if sh.begin_glue.is_none() {
                cells.push((names::BEGIN_X, s.num(*id, names::BEGIN_X) + dx));
                cells.push((names::BEGIN_Y, s.num(*id, names::BEGIN_Y) + dy));
            }
            if sh.end_glue.is_none() {
                cells.push((names::END_X, s.num(*id, names::END_X) + dx));
                cells.push((names::END_Y, s.num(*id, names::END_Y) + dy));
            }
            s.set_nums(*id, &cells)?;
        } else if sh.parent.is_none() {
            let (x, y) = (s.num(*id, names::PIN_X), s.num(*id, names::PIN_Y));
            s.set_nums(*id, &[(names::PIN_X, x + dx), (names::PIN_Y, y + dy)])?;
        } else if let Some(g) = s.page().and_then(|p| p.shape(sh.parent?).map(|g| visiocraft_doc::transform(&s.doc, p, g))) {
            // In a group, its pin counts in the group's axes.
            let [a, b, c, d, ..] = g.inverse().as_coeffs();
            let (x, y) = (s.num(*id, names::PIN_X), s.num(*id, names::PIN_Y));
            let (px, py) = (x + a * dx + c * dy, y + b * dx + d * dy);
            if px.is_finite() && py.is_finite() {
                s.set_nums(*id, &[(names::PIN_X, px), (names::PIN_Y, py)])?;
            }
        }
    }
    membership(s, ids)
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PosParams {
    #[serde(default)]
    pub ids: Option<Vec<u64>>,
    /// New centre x / y (inches).
    #[serde(default)]
    pub x: Option<f64>,
    #[serde(default)]
    pub y: Option<f64>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ResizeParams {
    #[serde(default)]
    pub ids: Option<Vec<u64>>,
    #[serde(default)]
    pub width: Option<f64>,
    #[serde(default)]
    pub height: Option<f64>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RotateParams {
    #[serde(default)]
    pub ids: Option<Vec<u64>>,
    /// Angle in degrees (absolute unless `by` is set).
    pub degrees: f64,
    #[serde(default)]
    pub by: bool,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FlipParams {
    #[serde(default)]
    pub ids: Option<Vec<u64>>,
    /// `horizontal` or `vertical`.
    pub axis: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TextParams {
    #[serde(default)]
    pub id: Option<u64>,
    pub text: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CellParams {
    #[serde(default)]
    pub id: Option<u64>,
    /// Cell name (`Width`, `FillForegnd`, `Prop.Cost`, `User.x`, `Geometry1.X2`…).
    pub name: String,
    /// A constant (number, string or bool).
    #[serde(default)]
    pub value: Option<Value>,
    /// A formula (with or without `=`), e.g. `Sheet.3!Width*2`.
    #[serde(default)]
    pub formula: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DataParams {
    #[serde(default)]
    pub ids: Option<Vec<u64>>,
    /// Shape-data field name.
    pub name: String,
    pub value: Value,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LinkParams {
    #[serde(default)]
    pub id: Option<u64>,
    /// URL, `page:<name>` or empty to remove.
    pub target: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ContainerParams {
    /// `plain`, `swimlane`, `list` or `pool`.
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub text: Option<String>,
    /// Shapes to wrap (default: the selection).
    #[serde(default)]
    pub ids: Option<Vec<u64>>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MembersParams {
    pub container: u64,
    #[serde(default)]
    pub ids: Option<Vec<u64>>,
}

fn one(s: &Session, id: Option<u64>) -> Result<ShapeId, CmdError> {
    match id {
        Some(i) if s.shape(ShapeId(i)).is_some() => Ok(ShapeId(i)),
        Some(i) => fail(format!("no shape {i} on this page")),
        None => s.selection.first().copied().ok_or_else(|| CmdError::Params("give `id` or select a shape".into())),
    }
}

/// Converts a JSON value to a cell constant.
pub fn json_cell(v: &Value) -> Cell {
    match v {
        Value::Number(n) => Cell::value(n.as_f64().unwrap_or(0.0)),
        Value::Bool(b) => Cell::value(*b),
        Value::String(t) => parse_literal(t),
        other => Cell::value(other.to_string()),
    }
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeleteParams {
    #[serde(default)]
    pub ids: Option<Vec<u64>>,
    /// Also the connectors glued to them.
    #[serde(default)]
    pub connectors: bool,
}

pub fn register(r: &mut Registry) {
    r.add(
        m("shape.add", "Add shape", "Agregar forma", "Home", "Tools").key("").doc("Adds an instance of a master at (x, y); returns its id."),
        |s, p: AddParams| {
            let id = add_master(s, &p)?;
            super::format::themed(s, id)?;
            Ok(json!({"id": id.0}))
        },
    );
    r.add(m("shape.delete", "Delete", "Eliminar", "Home", "Editing").key("Delete"), |s, p: DeleteParams| {
        let mut ids = s.targets(&p.ids);
        if ids.is_empty() {
            return fail("nothing to delete");
        }
        if p.connectors {
            let loose: Vec<ShapeId> = s
                .page()
                .map(|g| g.shapes.values())
                .into_iter()
                .flatten()
                .filter(|c| c.kind.is_one_d() && [c.begin_glue, c.end_glue].iter().flatten().any(|g| ids.contains(&g.shape)))
                .map(|c| c.id)
                .collect();
            ids.extend(loose.into_iter().filter(|c| !ids.contains(c)).collect::<Vec<_>>());
        }
        for id in &ids {
            if s.shape(*id).is_some() {
                s.apply(Op::RemoveShape { page: s.page, id: *id })?;
            }
        }
        s.selection.retain(|x| !ids.contains(x));
        Ok(json!({"deleted": ids.len()}))
    });
    r.add(m("shape.move", "Move", "Mover", "", ""), |s, p: MoveParams| {
        let ids = s.targets(&p.ids);
        move_by(s, &ids, p.dx, p.dy)?;
        ok()
    });
    r.add(m("shape.setPosition", "Position", "Posición", "Home", "Arrange"), |s, p: PosParams| {
        for id in s.targets(&p.ids) {
            // On the page, also for a shape inside a group.
            let pin = visiocraft_doc::kurbo::Point::new(s.num(id, names::PIN_X), s.num(id, names::PIN_Y));
            let group = s.page().and_then(|g| Some(visiocraft_doc::transform(&s.doc, g, g.shape(g.shape(id)?.parent?)?)));
            let pin = group.map_or(pin, |t| t * pin);
            let dx = p.x.map(|x| x - pin.x).unwrap_or(0.0);
            let dy = p.y.map(|y| y - pin.y).unwrap_or(0.0);
            move_by(s, &[id], dx, dy)?;
        }
        ok()
    });
    r.add(m("shape.resize", "Size", "Tamaño", "Home", "Arrange"), |s, p: ResizeParams| {
        for id in s.targets(&p.ids) {
            let mut cells = Vec::new();
            if let Some(w) = p.width {
                cells.push((names::WIDTH, w.abs().clamp(0.0, 1e5)));
            }
            if let Some(h) = p.height {
                cells.push((names::HEIGHT, h.abs().clamp(0.0, 1e5)));
            }
            s.set_nums(id, &cells)?;
        }
        ok()
    });
    r.add(m("shape.rotate", "Rotate", "Girar", "Home", "Arrange"), |s, p: RotateParams| {
        if !p.degrees.is_finite() {
            return Err(CmdError::Params("degrees must be finite".into()));
        }
        for id in s.targets(&p.ids) {
            let base = if p.by { s.num(id, names::ANGLE) } else { 0.0 };
            let a = (base + p.degrees.to_radians()).rem_euclid(std::f64::consts::TAU);
            s.set_nums(id, &[(names::ANGLE, a)])?;
        }
        ok()
    });
    r.add(m("shape.flip", "Flip", "Voltear", "Home", "Arrange"), |s, p: FlipParams| {
        let cell = match p.axis.as_str() {
            "horizontal" | "h" | "x" => names::FLIP_X,
            "vertical" | "v" | "y" => names::FLIP_Y,
            other => return Err(CmdError::Params(format!("axis must be horizontal or vertical, not `{other}`"))),
        };
        for id in s.targets(&p.ids) {
            let v = if s.value(id, cell).boolean() { 0.0 } else { 1.0 };
            s.set_nums(id, &[(cell, v)])?;
        }
        ok()
    });
    r.add(m("shape.setText", "Edit text", "Editar texto", "Home", "Tools").key("F2"), |s, p: TextParams| {
        let id = one(s, p.id)?;
        if p.text.chars().count() > 100_000 {
            return Err(CmdError::Params("text too long".into()));
        }
        s.apply(Op::SetText { page: s.page, id, text: Some(p.text) })?;
        ok()
    });
    r.add(
        m("shape.setCell", "Set cell", "Establecer celda", "Developer", "Shape Design")
            .doc("Sets a shape-sheet cell to a constant `value` or a `formula`."),
        |s, p: CellParams| {
            let id = one(s, p.id)?;
            if p.name.is_empty() || p.name.len() > 128 || !p.name.chars().all(|c| c.is_alphanumeric() || c == '.' || c == '_') {
                return Err(CmdError::Params(format!("bad cell name `{}`", p.name)));
            }
            let cell = match (&p.formula, &p.value) {
                (Some(f), _) => {
                    visiocraft_cells::compile(f).map_err(|e| CmdError::Params(format!("formula: {e}")))?;
                    Cell::formula(f.trim().trim_start_matches('='))
                }
                (None, Some(v)) => json_cell(v),
                (None, None) => return Err(CmdError::Params("give `value` or `formula`".into())),
            };
            s.set_cell(id, &p.name, cell)?;
            Ok(json!({"value": s.value(id, &p.name).text()}))
        },
    );
    r.add(m("shape.setData", "Shape data", "Datos de forma", "Data", "Shape Data"), |s, p: DataParams| {
        if p.name.is_empty() || p.name.len() > 128 {
            return Err(CmdError::Params("bad field name".into()));
        }
        let name = format!("{}{}", names::PROP_PREFIX, p.name.replace(' ', "_"));
        for id in s.targets(&p.ids) {
            s.set_cell(id, &name, json_cell(&p.value))?;
        }
        ok()
    });
    r.add(m("shape.setLink", "Link", "Vínculo", "Insert", "Links").key("Ctrl+K"), |s, p: LinkParams| {
        let id = one(s, p.id)?;
        let Some(mut sh) = s.shape(id).cloned() else { return fail("no shape") };
        sh.link = if p.target.is_empty() { None } else { Some(p.target) };
        sh.computed.clear();
        s.apply(Op::SetShape { page: s.page, shape: Box::new(sh) })?;
        ok()
    });
    r.add(m("shape.duplicate", "Duplicate", "Duplicar", "Home", "Clipboard").key("Ctrl+D"), |s, p: Ids| {
        let ids = s.targets(&p.ids);
        crate::cmd::edit::copy(s, &ids);
        let new = crate::cmd::edit::paste(s, 0.25, -0.25)?;
        Ok(json!({"ids": new.iter().map(|i| i.0).collect::<Vec<_>>()}))
    });
    r.add(m("shape.materialize", "Convert to VisioCraft shape", "Convertir a forma de VisioCraft", "Developer", "Shape Design"), |s, p: Ids| {
        // Unsupported cells from a VSDX keep their last value; this turns them into constants.
        for id in s.targets(&p.ids) {
            let Some(sh) = s.shape(id).cloned() else { continue };
            let cells: Vec<(String, Option<Cell>)> =
                sh.cells.iter().filter(|(_, c)| c.unsupported).map(|(n, c)| (n.clone(), Some(Cell::value(c.value.clone())))).collect();
            if !cells.is_empty() {
                s.apply(Op::SetCells { page: s.page, id, cells })?;
            }
            if sh.preserved_xml.is_some() {
                let mut copy = sh.clone();
                copy.preserved_xml = None;
                copy.computed.clear();
                s.apply(Op::SetShape { page: s.page, shape: Box::new(copy) })?;
            }
        }
        ok()
    });
    r.add(m("container.add", "Container", "Contenedor", "Insert", "Diagram Parts"), |s, p: ContainerParams| {
        let kind = match p.kind.as_deref().unwrap_or("plain") {
            "plain" => ContainerKind::Plain,
            "swimlane" | "lane" => ContainerKind::Swimlane,
            "list" => ContainerKind::List,
            "pool" => ContainerKind::Pool,
            other => return Err(CmdError::Params(format!("unknown container kind `{other}`"))),
        };
        let master = match kind {
            ContainerKind::Plain => "container.plain",
            ContainerKind::Swimlane => "container.swimlane",
            ContainerKind::List => "container.list",
            ContainerKind::Pool => "bpmn.pool",
        };
        let ids = s.targets(&p.ids);
        let (mut x, mut y, mut w, mut h) = (None, None, None, None);
        if let Some(page) = s.page()
            && !ids.is_empty()
        {
            let mut r: Option<visiocraft_doc::kurbo::Rect> = None;
            for id in &ids {
                if let Some(sh) = page.shape(*id) {
                    let b = shape_bounds(&s.doc, page, sh);
                    r = Some(r.map_or(b, |x| x.union(b)));
                }
            }
            if let Some(r) = r {
                let r = r.inflate(0.4, 0.4);
                let r = visiocraft_doc::kurbo::Rect::new(r.x0, r.y0, r.x1, r.y1 + 0.3);
                (x, y, w, h) = (Some(r.center().x), Some(r.center().y), Some(r.width()), Some(r.height()));
            }
        }
        let cid = add_master(
            s,
            &AddParams { master: master.into(), x, y, width: w, height: h, text: p.text.clone(), container: None, select: Some(false) },
        )?;
        super::format::themed(s, cid)?;
        // Containers go behind their members.
        if let Some(page) = s.page() {
            let mut z: Vec<ShapeId> = page.z.iter().copied().filter(|i| *i != cid).collect();
            z.insert(0, cid);
            s.apply(Op::Reorder { page: s.page, z })?;
        }
        for id in ids {
            set_member(s, id, Some(cid))?;
        }
        s.selection = vec![cid];
        Ok(json!({"id": cid.0}))
    });
    r.add(m("container.addMembers", "Add to container", "Agregar al contenedor", "Home", "Arrange"), |s, p: MembersParams| {
        let c = ShapeId(p.container);
        if s.shape(c).is_none_or(|x| x.kind != ShapeKind::Container) {
            return fail(format!("{c} is not a container"));
        }
        for id in s.targets(&p.ids) {
            if id != c {
                set_member(s, id, Some(c))?;
            }
        }
        crate::cmd::layout::arrange_list(s, c)?;
        ok()
    });
    r.add(m("container.removeMembers", "Remove from container", "Quitar del contenedor", "Home", "Arrange"), |s, p: Ids| {
        for id in s.targets(&p.ids) {
            set_member(s, id, None)?;
        }
        ok()
    });
    r.add(m("container.fit", "Fit to contents", "Ajustar al contenido", "Home", "Arrange"), |s, p: Ids| {
        for c in s.targets(&p.ids) {
            fit_container(s, c)?;
        }
        ok()
    });
    r.add(m("shape.at", "Shape at point", "Forma en un punto", "", "").ro(), |s, p: PointParams| {
        let hits = s.page().map(|page| visiocraft_doc::hit_test(&s.doc, page, Point::new(p.x, p.y))).unwrap_or_default();
        Ok(json!({"ids": hits.iter().map(|i| i.0).collect::<Vec<_>>()}))
    });
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PointParams {
    pub x: f64,
    pub y: f64,
}

pub fn set_member(s: &mut Session, id: ShapeId, container: Option<ShapeId>) -> Result<(), CmdError> {
    let Some(mut sh) = s.shape(id).cloned() else { return Ok(()) };
    if sh.member_of == container {
        return Ok(());
    }
    sh.member_of = container;
    sh.computed.clear();
    s.apply(Op::SetShape { page: s.page, shape: Box::new(sh) })
}

/// Grows/shrinks a container around its members.
pub fn fit_container(s: &mut Session, c: ShapeId) -> Result<(), CmdError> {
    let Some(page) = s.page() else { return Ok(()) };
    let mut r: Option<visiocraft_doc::kurbo::Rect> = None;
    for id in members(page, c) {
        if let Some(sh) = page.shape(id) {
            let b = shape_bounds(&s.doc, page, sh);
            r = Some(r.map_or(b, |x| x.union(b)));
        }
    }
    let Some(r) = r else { return Ok(()) };
    let r = r.inflate(0.4, 0.4);
    let header = 0.35;
    s.set_nums(
        c,
        &[(names::PIN_X, r.center().x), (names::PIN_Y, r.center().y + header / 2.0), (names::WIDTH, r.width()), (names::HEIGHT, r.height() + header)],
    )
}
