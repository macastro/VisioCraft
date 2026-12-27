//! The ShapeSheet editor (sections and rows), shape actions and control handles, the master
//! editor, and dimension lines that measure in the page's drawing scale.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use visiocraft_doc::{Cell, GeomSection, Master, Page, RowKind, Shape, ShapeId, ShapeKind, geom_cell, names};

use super::{NoParams, ok};
use crate::registry::{Registry, m};
use crate::{CmdError, DocPart, Op, Session, fail};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct IdParam {
    #[serde(default)]
    pub id: Option<u64>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AddRowParams {
    #[serde(default)]
    pub id: Option<u64>,
    /// `User`, `Prop`, `Controls`, `Connections` or `Geometry1`, `Geometry2`… (`Geometry` = a new section).
    pub section: String,
    /// Row name for `User`/`Prop` (letters, digits, `_`).
    #[serde(default)]
    pub name: Option<String>,
    /// Geometry row kind (`LineTo`, `MoveTo`, `ArcTo`, `RelLineTo`…; default `LineTo`).
    #[serde(default)]
    pub kind: Option<String>,
    /// Initial formulas or values by parameter (`{"X": "Width*0.5", "Y": "0"}`; `Value` for User/Prop).
    #[serde(default)]
    pub cells: BTreeMap<String, String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeleteRowParams {
    #[serde(default)]
    pub id: Option<u64>,
    pub section: String,
    /// 1-based row (Geometry, Controls, Connections) …
    #[serde(default)]
    pub row: Option<usize>,
    /// … or row name (User, Prop).
    #[serde(default)]
    pub name: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ActionParams {
    #[serde(default)]
    pub id: Option<u64>,
    /// Menu text shown in the shape's context menu.
    pub menu: String,
    /// A command to run (`format.fill`…; file, plugin, collaboration and assistant commands are not allowed) …
    #[serde(default)]
    pub command: Option<String>,
    #[serde(default)]
    pub params: Option<Value>,
    /// … or a cell to set (`Prop.Estado`) to `formula` (Visio's SETF).
    #[serde(default)]
    pub set_cell: Option<String>,
    #[serde(default)]
    pub formula: Option<String>,
    /// Formula for the check mark (`Prop.Estado="Hecho"`).
    #[serde(default)]
    pub checked: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RunActionParams {
    #[serde(default)]
    pub id: Option<u64>,
    /// 1-based action row.
    pub row: usize,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MasterRef {
    pub master: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MasterFromShape {
    #[serde(default)]
    pub id: Option<u64>,
    /// Master name; its id becomes `user.<name>` unless `master` names an existing one to replace.
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub master: Option<String>,
    #[serde(default)]
    pub keywords: Vec<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MasterCellParams {
    pub master: String,
    pub name: String,
    /// A formula (`=Width*0.5`) or a value.
    pub formula: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DimensionParams {
    /// Start point `[x, y]` in page inches …
    #[serde(default)]
    pub from: Option<[f64; 2]>,
    #[serde(default)]
    pub to: Option<[f64; 2]>,
    /// … or measure a shape's width (`side: "width"`) or height.
    #[serde(default)]
    pub shape: Option<u64>,
    #[serde(default)]
    pub side: Option<String>,
    /// Distance from the measured edge (inches).
    #[serde(default)]
    pub offset: Option<f64>,
}

const SECTIONS: &[(&str, &str)] = &[
    ("Shape Transform", "PinX PinY Width Height LocPinX LocPinY Angle FlipX FlipY"),
    ("Line Format", "LineColor LineWeight LinePattern LineCap CompoundType LineColorTrans Rounding BeginArrow EndArrow BeginArrowSize EndArrowSize"),
    (
        "Fill Format",
        "FillForegnd FillBkgnd FillPattern FillForegndTrans ShdwPattern ShdwForegnd ShdwOffsetX ShdwOffsetY ShdwForegndTrans ShapeShdwType ShapeShdwObliqueAngle ShapeShdwBlur ShapeShdwScaleFactor",
    ),
    ("Gradient Properties", "FillGradientEnabled FillGradientDir FillGradientAngle LineGradientEnabled LineGradientDir LineGradientAngle"),
    ("Additional Effects", "GlowSize GlowColor GlowColorTrans ReflectionSize ReflectionTrans ReflectionDist ReflectionBlur SoftEdgesSize"),
    (
        "Bevel Properties",
        "BevelTopType BevelTopWidth BevelTopHeight BevelBottomType BevelBottomWidth BevelBottomHeight BevelDepthColor BevelDepthSize BevelContourColor BevelContourSize BevelMaterialType BevelLightingType BevelLightingAngle",
    ),
    ("3-D Rotation Properties", "RotationXAngle RotationYAngle RotationZAngle Perspective KeepTextFlat DistanceFromGround"),
    ("Character", "Char.Size Char.Color Char.Style Char.Strikethru Char.Font"),
    ("Paragraph", "Para.HorzAlign Para.IndLeft Para.Bullet"),
    ("Text Block", "VerticalAlign LeftMargin TxtPinX TxtPinY TxtWidth TxtHeight TxtAngle"),
    ("Protection", "LockWidth LockHeight LockVtxEdit HideText"),
];

fn target(s: &Session, id: Option<u64>) -> Result<ShapeId, CmdError> {
    let id = id.map(ShapeId).or_else(|| s.selection.first().copied()).ok_or_else(|| CmdError::Params("select a shape or give `id`".into()))?;
    if s.shape(id).is_none() {
        return fail(format!("no shape {id} on this page"));
    }
    Ok(id)
}

fn row_name(n: &str) -> Result<String, CmdError> {
    let ok = !n.is_empty() && n.len() <= 40 && n.chars().all(|c| c.is_alphanumeric() || c == '_') && !n.starts_with(|c: char| c.is_ascii_digit());
    if ok { Ok(n.to_string()) } else { Err(CmdError::Params(format!("`{n}` is not a valid row name"))) }
}

fn cell_of(text: &str) -> Cell {
    let t = text.trim();
    match t.strip_prefix('=') {
        Some(f) => Cell::formula(f),
        None => match t.parse::<f64>() {
            Ok(v) if v.is_finite() => Cell::value(v),
            _ => Cell::value(t),
        },
    }
}

fn describe(s: &Session, sh: &Shape, name: &str) -> Value {
    let c = s.doc.cell(sh, name);
    let mut e = json!({"value": s.doc.value(sh, name).text()});
    if let Some(f) = c.and_then(|c| c.formula.clone()) {
        e["formula"] = json!(f);
    }
    if sh.cells.contains_key(name) {
        e["local"] = json!(true);
    }
    e
}

fn sheet(s: &Session, id: ShapeId) -> Result<Value, CmdError> {
    let Some(sh) = s.shape(id) else { return fail("no shape") };
    let all = s.doc.cell_names(sh);
    let mut out = serde_json::Map::new();
    let mut used = std::collections::BTreeSet::new();
    for (sec, list) in SECTIONS {
        let mut cells = serde_json::Map::new();
        for n in list.split_whitespace() {
            cells.insert(n.to_string(), describe(s, sh, n));
            used.insert(n.to_string());
        }
        out.insert((*sec).to_string(), Value::Object(cells));
    }
    for prefix in ["User.", "Prop.", "Actions.", "Controls.", "Connections."] {
        let mut cells = serde_json::Map::new();
        for n in all.iter().filter(|n| n.starts_with(prefix)) {
            cells.insert(n.clone(), describe(s, sh, n));
            used.insert(n.clone());
        }
        out.insert(prefix.trim_end_matches('.').to_string(), Value::Object(cells));
    }
    let geometry: Vec<Value> = s
        .doc
        .geometry(sh)
        .iter()
        .enumerate()
        .map(|(si, sec)| {
            let rows: Vec<Value> = sec
                .rows
                .iter()
                .enumerate()
                .map(|(ri, k)| {
                    let mut row = json!({"row": ri + 1, "kind": k.name()});
                    for p in k.params() {
                        let n = geom_cell(si + 1, p, ri + 1);
                        used.insert(n.clone());
                        row[*p] = describe(s, sh, &n);
                    }
                    row
                })
                .collect();
            json!({"section": format!("Geometry{}", si + 1), "noFill": sec.no_fill, "noLine": sec.no_line, "rows": rows})
        })
        .collect();
    let mut other = serde_json::Map::new();
    for n in all.iter().filter(|n| !used.contains(*n) && !n.starts_with("Geometry")) {
        other.insert(n.clone(), describe(s, sh, n));
    }
    out.insert("Miscellaneous".into(), Value::Object(other));
    out.insert("Geometry".into(), json!(geometry));
    Ok(json!({"id": id.0, "master": sh.master, "sections": out}))
}

/// The shape with its geometry made local (to edit rows).
fn with_local_geometry(s: &Session, id: ShapeId) -> Result<Shape, CmdError> {
    let Some(sh) = s.shape(id) else { return fail("no shape") };
    let mut copy = sh.clone();
    if copy.geometry.is_none() {
        copy.geometry = Some(s.doc.geometry(sh).to_vec());
    }
    copy.computed.clear();
    Ok(copy)
}

fn add_row(s: &mut Session, p: AddRowParams) -> Result<Value, CmdError> {
    let id = target(s, p.id)?;
    let page = s.page;
    let sec = p.section.trim();
    match sec {
        "User" | "Prop" => {
            let name = row_name(p.name.as_deref().unwrap_or("Row_1"))?;
            let full = format!("{sec}.{name}");
            let v = p.cells.get("Value").map(String::as_str).unwrap_or("0");
            s.set_cell(id, &full, cell_of(v))?;
            if sec == "Prop"
                && let Some(label) = p.cells.get("Label")
            {
                s.set_cell(id, &format!("{full}.Label"), Cell::value(label.as_str()))?;
            }
            Ok(json!({"cell": full}))
        }
        "Controls" | "Connections" => {
            let Some(sh) = s.shape(id).cloned() else { return fail("no shape") };
            let n = if sec == "Controls" { s.doc.control_count(&sh) } else { s.doc.connection_count(&sh) } + 1;
            if n > 64 {
                return fail("too many rows");
            }
            let mut copy = sh.clone();
            copy.computed.clear();
            if sec == "Controls" {
                copy.controls = Some(n);
            } else {
                copy.connections = Some(n);
            }
            s.apply(Op::SetShape { page, shape: Box::new(copy) })?;
            let x = p.cells.get("X").cloned().unwrap_or_else(|| "=Width*0.5".into());
            let y = p.cells.get("Y").cloned().unwrap_or_else(|| "=Height*0.5".into());
            s.set_cell(id, &format!("{sec}.X{n}"), cell_of(&x))?;
            s.set_cell(id, &format!("{sec}.Y{n}"), cell_of(&y))?;
            Ok(json!({"row": n}))
        }
        g if g.starts_with("Geometry") => {
            let kind = match p.kind.as_deref() {
                None => RowKind::LineTo,
                Some(k) => RowKind::from_name(k).ok_or_else(|| CmdError::Params(format!("unknown row kind `{k}`")))?,
            };
            let mut copy = with_local_geometry(s, id)?;
            let geo = copy.geometry.get_or_insert_with(Vec::new);
            let si = match g.trim_start_matches("Geometry").parse::<usize>() {
                Ok(n) if n >= 1 && n <= geo.len() => n,
                _ => {
                    if geo.len() >= 32 {
                        return fail("too many geometry sections");
                    }
                    geo.push(GeomSection { rows: vec![RowKind::MoveTo], no_fill: false, no_line: false, shade: 0 });
                    geo.len()
                }
            };
            let Some(section) = geo.get_mut(si - 1) else { return fail("no such section") };
            if section.rows.len() >= 4096 {
                return fail("too many rows");
            }
            section.rows.push(kind);
            let ri = section.rows.len();
            s.apply(Op::SetShape { page, shape: Box::new(copy) })?;
            for param in kind.params() {
                let v = p.cells.get(*param).cloned().unwrap_or_else(|| "0".into());
                s.set_cell(id, &geom_cell(si, param, ri), cell_of(&v))?;
            }
            Ok(json!({"section": format!("Geometry{si}"), "row": ri}))
        }
        other => fail(format!("unknown section `{other}`")),
    }
}

fn delete_row(s: &mut Session, p: DeleteRowParams) -> Result<Value, CmdError> {
    let id = target(s, p.id)?;
    let page = s.page;
    let sec = p.section.trim();
    match sec {
        "User" | "Prop" | "Actions" => {
            let prefix = match (&p.name, p.row) {
                (Some(n), _) => format!("{sec}.{n}"),
                (None, Some(r)) => format!("{sec}.{r}"),
                _ => return fail("give `name` or `row`"),
            };
            let Some(sh) = s.shape(id) else { return fail("no shape") };
            let gone: Vec<(String, Option<Cell>)> =
                sh.cells.keys().filter(|k| *k == &prefix || k.starts_with(&format!("{prefix}."))).map(|k| (k.clone(), None)).collect();
            if gone.is_empty() {
                return fail(format!("no row {prefix}"));
            }
            let n = gone.len();
            s.apply(Op::SetCells { page, id, cells: gone })?;
            Ok(json!({"removed": n}))
        }
        g if g.starts_with("Geometry") => {
            let si: usize = g.trim_start_matches("Geometry").parse().map_err(|_| CmdError::Params("Geometry1, Geometry2…".into()))?;
            let mut copy = with_local_geometry(s, id)?;
            let geo = copy.geometry.get_or_insert_with(Vec::new);
            match p.row {
                None => {
                    if si == 0 || si > geo.len() {
                        return fail("no such section");
                    }
                    geo.remove(si - 1);
                }
                Some(r) => {
                    let Some(section) = geo.get_mut(si.wrapping_sub(1)) else { return fail("no such section") };
                    if r == 0 || r > section.rows.len() {
                        return fail("no such row");
                    }
                    // Later rows shift up: move their cells.
                    let kinds = section.rows.clone();
                    section.rows.remove(r - 1);
                    let mut cells: Vec<(String, Option<Cell>)> = Vec::new();
                    for (ri, k) in kinds.iter().enumerate().skip(r - 1) {
                        for param in k.params() {
                            cells.push((geom_cell(si, param, ri + 1), None));
                        }
                    }
                    for (ri, k) in kinds.iter().enumerate().skip(r) {
                        for param in k.params() {
                            let from = geom_cell(si, param, ri + 1);
                            let c = s.shape(id).and_then(|sh| s.doc.cell(sh, &from).map(std::borrow::Cow::into_owned));
                            cells.push((geom_cell(si, param, ri), c));
                        }
                    }
                    s.apply(Op::SetShape { page, shape: Box::new(copy) })?;
                    s.apply(Op::SetCells { page, id, cells })?;
                    return ok();
                }
            }
            s.apply(Op::SetShape { page, shape: Box::new(copy) })?;
            ok()
        }
        other => fail(format!("unknown section `{other}`")),
    }
}

/// Commands an action may not run.
const ACTION_BLOCKED: &[&str] = &["file.", "plugin.", "collab.", "history.", "ai.", "prefs.", "shape.runAction"];

fn has_cell(doc: &visiocraft_doc::Document, sh: &Shape, name: &str) -> bool {
    sh.cells.contains_key(name) || doc.master_of(sh).is_some_and(|m| m.shape.cells.contains_key(name))
}

fn actions(s: &Session, id: ShapeId) -> Vec<Value> {
    let Some(sh) = s.shape(id) else { return vec![] };
    let mut out = Vec::new();
    for n in 1..=64 {
        if !has_cell(&s.doc, sh, &format!("Actions.{n}.Menu")) {
            break;
        }
        let menu = s.doc.value(sh, &format!("Actions.{n}.Menu")).text();
        let checked = has_cell(&s.doc, sh, &format!("Actions.{n}.Checked")) && s.doc.value(sh, &format!("Actions.{n}.Checked")).boolean();
        out.push(json!({"row": n, "menu": menu, "checked": checked}));
    }
    out
}

fn run_action(s: &mut Session, p: RunActionParams) -> Result<Value, CmdError> {
    let id = target(s, p.id)?;
    let Some(sh) = s.shape(id).cloned() else { return fail("no shape") };
    let key = |k: &str| format!("Actions.{}.{k}", p.row);
    let text_of = |k: &str| if has_cell(&s.doc, &sh, &key(k)) { s.doc.value(&sh, &key(k)).text() } else { String::new() };
    let cmd = text_of("Cmd");
    if !cmd.is_empty() {
        if ACTION_BLOCKED.iter().any(|b| cmd.starts_with(b)) {
            return fail(format!("actions can't run `{cmd}`"));
        }
        let params_text = text_of("Params");
        let mut params: Value =
            if params_text.is_empty() { json!({}) } else { serde_json::from_str(&params_text).map_err(|e| CmdError::Params(e.to_string()))? };
        // Default the target to the shape itself.
        if let Some(o) = params.as_object_mut()
            && !o.contains_key("ids")
            && !o.contains_key("id")
        {
            s.selection = vec![id];
        }
        return s.run(&cmd, &params);
    }
    let cell = text_of("SetCell");
    if !cell.is_empty() {
        let formula = text_of("Formula");
        s.set_cell(id, &cell, cell_of(&formula))?;
        return Ok(json!({"set": cell}));
    }
    fail(format!("no action {} on shape {id}", p.row))
}

fn master_json(m: &Master, doc: &visiocraft_doc::Document) -> Value {
    let cells: serde_json::Map<String, Value> = m
        .shape
        .cells
        .iter()
        .map(|(k, c)| {
            let mut e = json!({"value": c.value.text()});
            if let Some(f) = &c.formula {
                e["formula"] = json!(f);
            }
            (k.clone(), e)
        })
        .collect();
    let instances: usize = doc.pages.iter().map(|p| p.shapes.values().filter(|s| s.master.as_deref() == Some(m.id.as_str())).count()).sum();
    json!({"id": m.id, "name": m.name, "stencil": m.stencil, "role": m.role, "cells": cells, "geometrySections": m.shape.geometry.as_ref().map(Vec::len).unwrap_or(0), "connections": m.shape.connections, "controls": m.shape.controls, "text": m.shape.text, "instances": instances})
}

fn set_masters(s: &mut Session, masters: impl serde::Serialize) -> Result<(), CmdError> {
    s.apply(Op::SetDoc { part: DocPart::Masters, value: serde_json::to_value(&masters).unwrap_or_default() })?;
    // Instances inherit: recalculate everything.
    s.recalc_all();
    Ok(())
}

/// The editing page of a master, if this is one.
fn editing_master(page: &Page) -> Option<String> {
    page.name.strip_prefix("✎ ").map(str::to_string)
}

fn master_from_shape(s: &mut Session, p: MasterFromShape) -> Result<Value, CmdError> {
    let id = target(s, p.id)?;
    let Some(sh) = s.shape(id).cloned() else { return fail("no shape") };
    let mut shape = sh.clone();
    // Fill in everything inherited, so the master stands on its own.
    for n in s.doc.cell_names(&sh) {
        if !shape.cells.contains_key(&n)
            && let Some(c) = s.doc.cell(&sh, &n)
            && !visiocraft_doc::DEFAULTS.iter().any(|(d, _)| *d == n)
        {
            shape.cells.insert(n.clone(), c.into_owned());
        }
    }
    shape.geometry = Some(s.doc.geometry(&sh).to_vec());
    shape.text = Some(s.doc.text(&sh).to_string());
    shape.connections = Some(s.doc.connection_count(&sh));
    shape.controls = Some(s.doc.control_count(&sh));
    for k in [names::PIN_X, names::PIN_Y, "LocPinX", "LocPinY"] {
        shape.cells.remove(k);
    }
    shape.master = None;
    shape.computed.clear();
    shape.parent = None;
    shape.children.clear();
    shape.begin_glue = None;
    shape.end_glue = None;
    shape.member_of = None;
    shape.layers.clear();
    shape.preserved_xml = None;
    shape.preserved_attrs.clear();
    let existing = p.master.as_ref().and_then(|k| s.doc.masters.get(k).cloned());
    let name: String =
        p.name.clone().or_else(|| existing.as_ref().map(|m| m.name.clone())).unwrap_or_else(|| "Forma".into()).chars().take(80).collect();
    let key = match &existing {
        Some(m) => m.id.clone(),
        None => {
            let slug: String = name.to_lowercase().chars().map(|c| if c.is_alphanumeric() { c } else { '_' }).collect();
            let mut k = format!("user.{slug}");
            let mut i = 2;
            while s.doc.masters.contains_key(&k) {
                k = format!("user.{slug}{i}");
                i += 1;
            }
            k
        }
    };
    let master = Master {
        id: key.clone(),
        name: name.clone(),
        name_es: existing.as_ref().map(|m| m.name_es.clone()).unwrap_or_else(|| name.clone()),
        stencil: existing.as_ref().map(|m| m.stencil.clone()).unwrap_or_else(|| "user".into()),
        keywords: if p.keywords.is_empty() { existing.as_ref().map(|m| m.keywords.clone()).unwrap_or_default() } else { p.keywords },
        shape,
        role: existing.as_ref().map(|m| m.role.clone()).unwrap_or_default(),
    };
    let mut masters = s.doc.masters.clone();
    masters.insert(key.clone(), master);
    set_masters(s, masters)?;
    Ok(json!({"master": key}))
}

fn dimension(s: &mut Session, p: DimensionParams) -> Result<Value, CmdError> {
    let off = p.offset.filter(|o| o.is_finite()).unwrap_or(0.3).clamp(-20.0, 20.0);
    let (a, b) = match (p.from, p.to, p.shape) {
        (Some(a), Some(b), _) => (a, b),
        (_, _, Some(id)) => {
            let page = s.page().ok_or_else(|| CmdError::Failed("no page".into()))?;
            let sh = page.shape(ShapeId(id)).ok_or_else(|| CmdError::Params(format!("no shape {id}")))?;
            let r = visiocraft_doc::shape_bounds(&s.doc, page, sh);
            if p.side.as_deref() == Some("height") { ([r.x1 + off, r.y0], [r.x1 + off, r.y1]) } else { ([r.x0, r.y1 + off], [r.x1, r.y1 + off]) }
        }
        _ => return fail("give `from` and `to`, or `shape`"),
    };
    if !a.iter().chain(b.iter()).all(|v| v.is_finite()) {
        return fail("points must be finite");
    }
    let id = ShapeId(s.doc.next_id);
    s.apply(Op::SetNextId { next: id.0 + 1 })?;
    let mut sh = Shape::new(id, ShapeKind::Connector);
    sh.name = format!("Cota.{}", id.0);
    for (n, v) in [("BeginX", a[0]), ("BeginY", a[1]), ("EndX", b[0]), ("EndY", b[1])] {
        sh.set(n, v);
    }
    sh.geometry = Some(vec![GeomSection { rows: vec![RowKind::MoveTo, RowKind::LineTo], no_fill: true, no_line: false, shade: 0 }]);
    sh.cells.insert(geom_cell(1, "X", 1), Cell::value(a[0]));
    sh.cells.insert(geom_cell(1, "Y", 1), Cell::value(a[1]));
    sh.cells.insert(geom_cell(1, "X", 2), Cell::value(b[0]));
    sh.cells.insert(geom_cell(1, "Y", 2), Cell::value(b[1]));
    sh.cells.insert("BeginArrow".into(), Cell::value(1.0));
    sh.cells.insert("EndArrow".into(), Cell::value(1.0));
    sh.cells.insert(names::LINE_WEIGHT.into(), Cell::value(0.75 / 72.0));
    sh.cells.insert("User.vcDimension".into(), Cell::value(1.0));
    sh.text = Some(measure_text(s, a, b));
    s.apply(Op::AddShape { page: s.page, shape: Box::new(sh) })?;
    Ok(json!({"id": id.0, "text": measure_text(s, a, b)}))
}

fn measure_text(s: &Session, a: [f64; 2], b: [f64; 2]) -> String {
    let len = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
    let scale = s.page().map(|p| p.scale).unwrap_or_default();
    let world = scale.to_drawing(visiocraft_units::Unit::In.to_internal(len));
    let locale = visiocraft_units::Locale::from_tag(&s.view.language);
    visiocraft_units::format(world, scale.unit, 2, locale)
}

/// Re-measures every dimension line on the page (after a scale change or a move).
fn update_dimensions(s: &mut Session) -> Result<Value, CmdError> {
    let page = s.page;
    let dims: Vec<(ShapeId, [f64; 2], [f64; 2])> = s
        .page()
        .map(|pg| {
            pg.shapes
                .values()
                .filter(|x| x.cells.contains_key("User.vcDimension"))
                .map(|x| (x.id, [s.doc.num(x, "BeginX"), s.doc.num(x, "BeginY")], [s.doc.num(x, "EndX"), s.doc.num(x, "EndY")]))
                .collect()
        })
        .unwrap_or_default();
    let n = dims.len();
    for (id, a, b) in dims {
        let t = measure_text(s, a, b);
        s.apply(Op::SetText { page, id, text: Some(t) })?;
    }
    Ok(json!({"updated": n}))
}

pub fn register(r: &mut Registry) {
    r.add(
        m("sheet.get", "ShapeSheet", "Hoja de formas", "Developer", "Shape Design")
            .ro()
            .doc("Every cell of a shape grouped by section, with geometry rows."),
        |s, p: IdParam| {
            let id = target(s, p.id)?;
            sheet(s, id)
        },
    );
    r.add(m("sheet.addRow", "Insert Row", "Insertar fila", "Developer", "Shape Design"), add_row);
    r.add(m("sheet.deleteRow", "Delete Row", "Eliminar fila", "Developer", "Shape Design"), delete_row);
    r.add(m("shape.addAction", "Add Action", "Agregar acción", "Developer", "Shape Design"), |s, p: ActionParams| {
        let id = target(s, p.id)?;
        let n = actions(s, id).len() + 1;
        if n > 64 {
            return fail("too many actions");
        }
        if let Some(c) = &p.command {
            if ACTION_BLOCKED.iter().any(|b| c.starts_with(b)) || s.registry.get(c).is_none() {
                return fail(format!("`{c}` can't be an action"));
            }
        } else if p.set_cell.is_none() {
            return fail("give `command` or `set_cell`");
        }
        let menu: String = p.menu.chars().take(80).collect();
        s.set_cell(id, &format!("Actions.{n}.Menu"), Cell::value(menu.as_str()))?;
        if let Some(c) = p.command {
            s.set_cell(id, &format!("Actions.{n}.Cmd"), Cell::value(c.as_str()))?;
            if let Some(pp) = p.params {
                s.set_cell(id, &format!("Actions.{n}.Params"), Cell::value(pp.to_string().as_str()))?;
            }
        }
        if let Some(c) = p.set_cell {
            s.set_cell(id, &format!("Actions.{n}.SetCell"), Cell::value(c.as_str()))?;
            s.set_cell(id, &format!("Actions.{n}.Formula"), Cell::value(p.formula.unwrap_or_default().as_str()))?;
        }
        if let Some(c) = p.checked {
            s.set_cell(id, &format!("Actions.{n}.Checked"), Cell::formula(c.trim_start_matches('=')))?;
        }
        Ok(json!({"row": n}))
    });
    r.add(m("shape.actions", "Shape Actions", "Acciones de forma", "", "").ro(), |s, p: IdParam| {
        let id = target(s, p.id)?;
        Ok(json!({"actions": actions(s, id)}))
    });
    r.add(m("shape.runAction", "Run Action", "Ejecutar acción", "", ""), run_action);
    r.add(m("master.get", "Master Details", "Detalles del maestro", "Developer", "Shape Design").ro(), |s, p: MasterRef| {
        let Some(mm) = s.doc.masters.get(&p.master) else { return fail(format!("no master `{}`", p.master)) };
        Ok(master_json(mm, &s.doc))
    });
    r.add(
        m("master.fromShape", "Create Master", "Crear maestro", "Developer", "Shape Design")
            .doc("Makes the selected shape a master in My Shapes (or replaces `master`)."),
        master_from_shape,
    );
    r.add(
        m("master.setCell", "Set Master Cell", "Cambiar celda del maestro", "Developer", "Shape Design").doc("Every instance inherits the change."),
        |s, p: MasterCellParams| {
            let mut masters = s.doc.masters.clone();
            let Some(mm) = masters.get_mut(&p.master) else { return fail(format!("no master `{}`", p.master)) };
            let name = p.name.trim();
            if name.is_empty() || name.len() > 80 {
                return fail("bad cell name");
            }
            mm.shape.cells.insert(name.to_string(), cell_of(&p.formula));
            set_masters(s, masters)?;
            ok()
        },
    );
    r.add(m("master.delete", "Delete Master", "Eliminar maestro", "Developer", "Shape Design"), |s, p: MasterRef| {
        let used = s.doc.pages.iter().any(|pg| pg.shapes.values().any(|x| x.master.as_deref() == Some(p.master.as_str())));
        if used {
            return fail("the master has instances; delete or change them first");
        }
        let mut masters = s.doc.masters.clone();
        if masters.remove(&p.master).is_none() {
            return fail(format!("no master `{}`", p.master));
        }
        set_masters(s, masters)?;
        ok()
    });
    r.add(
        m("master.edit", "Edit Master", "Editar maestro", "Developer", "Shape Design")
            .doc("Opens the master on its own page; `master.save` writes it back."),
        |s, p: MasterRef| {
            let Some(mm) = s.doc.masters.get(&p.master).cloned() else { return fail(format!("no master `{}`", p.master)) };
            s.run("page.add", &json!({"name": format!("✎ {}", mm.id)}))?;
            let w = s.doc.num(&mm.shape, names::WIDTH).max(0.1);
            let h = s.doc.num(&mm.shape, names::HEIGHT).max(0.1);
            let id = super::shape::add_master(
                s,
                &super::shape::AddParams {
                    master: mm.id.clone(),
                    x: Some(4.25),
                    y: Some(5.5),
                    width: Some(w),
                    height: Some(h),
                    text: None,
                    container: None,
                    select: Some(true),
                },
            )?;
            // Local copies of everything, so the editor changes the shape and save copies it back.
            let mut copy = with_local_geometry(s, id)?;
            copy.master = None;
            for (k, c) in &mm.shape.cells {
                copy.cells.entry(k.clone()).or_insert_with(|| c.clone());
            }
            copy.text = mm.shape.text.clone();
            copy.connections = mm.shape.connections;
            copy.controls = mm.shape.controls;
            s.apply(Op::SetShape { page: s.page, shape: Box::new(copy) })?;
            Ok(json!({"page": s.page, "shape": id.0}))
        },
    );
    r.add(m("master.save", "Save Master", "Guardar maestro", "Developer", "Shape Design"), |s, _: NoParams| {
        let Some(page) = s.page().cloned() else { return fail("no page") };
        let Some(key) = editing_master(&page) else { return fail("this is not a master editing page") };
        let Some(id) = page.z.iter().next().copied() else { return fail("the page is empty") };
        let r = master_from_shape(s, MasterFromShape { id: Some(id.0), name: None, master: Some(key.clone()), keywords: vec![] })?;
        s.run("page.delete", &json!({"id": page.id}))?;
        Ok(r)
    });
    r.add(
        m("dimension.add", "Dimension", "Cota", "Insert", "Diagram Parts").doc("A dimension line that shows the length in the page's drawing scale."),
        dimension,
    );
    r.add(m("dimension.update", "Update Dimensions", "Actualizar cotas", "Design", "Page Setup"), |s, _: NoParams| update_dimensions(s));
}
