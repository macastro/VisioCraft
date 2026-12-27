//! Diagram intelligence: auto-connect, swimlanes, change shape, subprocesses.

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;
use visiocraft_doc::kurbo::Rect;
use visiocraft_doc::{ContainerKind, ShapeId, ShapeKind, names, shape_bounds};

use super::connector::{ConnectParams, connect};
use super::shape::{AddParams, add_master, set_member};
use crate::registry::{Registry, m};
use crate::{CmdError, Op, Session, fail};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AutoConnectParams {
    /// The shape to connect from (default: the selection).
    #[serde(default)]
    pub from: Option<u64>,
    /// `up`, `down`, `left` or `right`.
    pub direction: String,
    /// Master of the new shape (default: the same as `from`).
    #[serde(default)]
    pub master: Option<String>,
    #[serde(default)]
    pub text: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LaneParams {
    #[serde(default)]
    pub text: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChangeParams {
    #[serde(default)]
    pub ids: Option<Vec<u64>>,
    pub master: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SubprocessParams {
    #[serde(default)]
    pub ids: Option<Vec<u64>>,
    /// Name of the new page.
    #[serde(default)]
    pub name: Option<String>,
}

/// The nearest 2-D shape from `r` in a direction (within a cone), if any.
fn neighbour(s: &Session, from: ShapeId, r: Rect, dir: (f64, f64)) -> Option<ShapeId> {
    let page = s.page()?;
    let c = r.center();
    page.shapes
        .iter()
        .filter(|(id, x)| **id != from && x.parent.is_none() && !x.kind.is_one_d() && !matches!(x.kind, ShapeKind::Container | ShapeKind::Frame))
        .filter_map(|(id, x)| {
            let o = shape_bounds(&s.doc, page, x).center();
            let (dx, dy) = (o.x - c.x, o.y - c.y);
            let along = dx * dir.0 + dy * dir.1;
            let across = (dx * dir.1 - dy * dir.0).abs();
            (along > 0.1 && across < along * 0.5 && along < 6.0).then_some((*id, along))
        })
        .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
        .map(|(id, _)| id)
}

pub fn register(r: &mut Registry) {
    r.add(
        m("connector.autoConnect", "AutoConnect", "Conexión automática", "Home", "Tools")
            .doc("Connects to the next shape in a direction, or adds a new one there and connects to it."),
        |s, p: AutoConnectParams| {
            let from = match p.from {
                Some(i) => ShapeId(i),
                None => s.selection.first().copied().ok_or_else(|| CmdError::Params("give `from` or select a shape".into()))?,
            };
            let Some(page) = s.page() else { return fail("no page") };
            let Some(src) = page.shape(from).cloned() else { return fail(format!("no shape {from}")) };
            if src.kind.is_one_d() {
                return fail("auto-connect starts from a shape, not a connector");
            }
            let r = shape_bounds(&s.doc, page, &src);
            let dir = match p.direction.as_str() {
                "up" | "top" => (0.0, 1.0),
                "down" | "bottom" => (0.0, -1.0),
                "left" => (-1.0, 0.0),
                "right" => (1.0, 0.0),
                other => return Err(CmdError::Params(format!("direction must be up, down, left or right, not `{other}`"))),
            };
            let to = match neighbour(s, from, r, dir) {
                Some(n) if p.master.is_none() => n,
                _ => {
                    let master = p.master.clone().or(src.master.clone()).unwrap_or_else(|| "flow.process".into());
                    let gap = 0.6;
                    let (w, h) = (r.width(), r.height());
                    let (x, y) = (r.center().x + dir.0 * (w + gap), r.center().y + dir.1 * (h + gap));
                    let container = src.member_of.map(|c| c.0);
                    let id = add_master(
                        s,
                        &AddParams { master, x: Some(x), y: Some(y), width: None, height: None, text: p.text.clone(), container, select: Some(true) },
                    )?;
                    super::format::themed(s, id)?;
                    id
                }
            };
            let c = connect(s, &ConnectParams { from: from.0, to: to.0, text: None, master: None, style: None, from_point: None, to_point: None })?;
            s.selection = vec![to];
            Ok(json!({"to": to.0, "connector": c.0}))
        },
    );
    r.add(
        m("lane.add", "Swimlane", "Carril", "Insert", "Diagram Parts").doc("Adds a swimlane under the last one (cross-functional flowchart)."),
        |s, p: LaneParams| {
            let Some(page) = s.page() else { return fail("no page") };
            let lanes: Vec<Rect> =
                page.shapes.values().filter(|x| x.container == Some(ContainerKind::Swimlane)).map(|x| shape_bounds(&s.doc, page, x)).collect();
            let (x, y, w, h) = match lanes.iter().copied().reduce(|a, b| a.union(b)) {
                Some(u) => {
                    let h = lanes.first().map(|l| l.height()).unwrap_or(1.5);
                    (u.center().x, u.y0 - h / 2.0, u.width(), h)
                }
                None => (page.width / 2.0, page.height - 1.5, (page.width - 1.0).max(4.0), 1.5),
            };
            let n = lanes.len() + 1;
            let text = p.text.unwrap_or_else(|| format!("Función {n}"));
            let id = add_master(
                s,
                &AddParams {
                    master: "container.swimlane".into(),
                    x: Some(x),
                    y: Some(y),
                    width: Some(w),
                    height: Some(h),
                    text: Some(text),
                    container: None,
                    select: Some(true),
                },
            )?;
            // Lanes sit behind the process shapes.
            if let Some(page) = s.page() {
                let mut z: Vec<ShapeId> = page.z.iter().copied().filter(|i| *i != id).collect();
                z.insert(0, id);
                s.apply(Op::Reorder { page: s.page, z })?;
            }
            Ok(json!({"id": id.0}))
        },
    );
    r.add(
        m("shape.change", "Change Shape", "Cambiar forma", "Home", "Editing")
            .doc("Replaces shapes' master, keeping position, size, text, data and connections."),
        |s, p: ChangeParams| {
            let Some(master) = s.doc.masters.get(&p.master).cloned() else { return Err(CmdError::Params(format!("no master `{}`", p.master))) };
            if master.shape.kind.is_one_d() {
                return Err(CmdError::Params("pick a 2-D master".into()));
            }
            let ids = s.targets(&p.ids);
            for id in ids {
                let Some(mut sh) = s.shape(id).cloned() else { continue };
                if sh.kind.is_one_d() {
                    continue;
                }
                // Keep the size the shape shows now.
                let (w, h) = (s.num(id, names::WIDTH), s.num(id, names::HEIGHT));
                sh.master = Some(master.id.clone());
                sh.kind = master.shape.kind;
                sh.geometry = None;
                sh.connections = None;
                sh.controls = None;
                sh.computed.clear();
                s.apply(Op::SetShape { page: s.page, shape: Box::new(sh) })?;
                s.set_nums(id, &[(names::WIDTH, w), (names::HEIGHT, h)])?;
            }
            Ok(json!({"ok": true}))
        },
    );
    r.add(
        m("process.subprocess", "Create from Selection", "Crear subproceso desde la selección", "Process", "Subprocess")
            .doc("Moves the selected shapes to a new page and replaces them with a linked subprocess shape."),
        |s, p: SubprocessParams| {
            let ids: Vec<ShapeId> = s.targets(&p.ids).into_iter().filter(|i| s.shape(*i).is_some_and(|x| !x.kind.is_one_d())).collect();
            if ids.is_empty() {
                return fail("select the shapes of the subprocess");
            }
            let Some(page) = s.page() else { return fail("no page") };
            let r = ids.iter().filter_map(|i| page.shape(*i).map(|x| shape_bounds(&s.doc, page, x))).reduce(|a, b| a.union(b)).unwrap_or(Rect::ZERO);
            // Connectors between the selected shapes go with them.
            let inner: Vec<ShapeId> = page
                .shapes
                .iter()
                .filter(|(_, c)| {
                    c.kind.is_one_d() && c.begin_glue.is_some_and(|g| ids.contains(&g.shape)) && c.end_glue.is_some_and(|g| ids.contains(&g.shape))
                })
                .map(|(id, _)| *id)
                .collect();
            let mut moving = ids.clone();
            moving.extend(inner);
            let src_page = s.page;
            let name = p.name.unwrap_or_else(|| "Subproceso".into());
            crate::cmd::edit::copy(s, &moving);
            let new_page = s.run("page.add", &json!({"name": name}))?.get("id").and_then(serde_json::Value::as_u64).unwrap_or(0) as u32;
            crate::cmd::edit::paste(s, 1.0 - r.x0, 7.5 - r.y1)?;
            s.page = src_page;
            // The shapes leave; one subprocess shape linked to the page takes their place.
            let external: Vec<(ShapeId, bool)> = s
                .page()
                .map(|pg| {
                    pg.shapes
                        .iter()
                        .filter(|(_, c)| c.kind.is_one_d())
                        .filter_map(|(cid, c)| {
                            let b = c.begin_glue.is_some_and(|g| ids.contains(&g.shape));
                            let e = c.end_glue.is_some_and(|g| ids.contains(&g.shape));
                            (b ^ e).then_some((*cid, b))
                        })
                        .collect()
                })
                .unwrap_or_default();
            let sub = add_master(
                s,
                &AddParams {
                    master: "flow.predefined".into(),
                    x: Some(r.center().x),
                    y: Some(r.center().y),
                    width: None,
                    height: None,
                    text: Some(name.clone()),
                    container: None,
                    select: Some(true),
                },
            )?;
            super::format::themed(s, sub)?;
            for (cid, begin) in external {
                let end = if begin { crate::End::Begin } else { crate::End::End };
                s.apply(Op::SetGlue { page: s.page, id: cid, end, glue: Some(visiocraft_doc::Glue { shape: sub, point: None }) })?;
            }
            for id in moving {
                if s.shape(id).is_some() {
                    s.apply(Op::RemoveShape { page: s.page, id })?;
                }
            }
            if let Some(mut sh) = s.shape(sub).cloned() {
                sh.link = Some(format!("page:{name}"));
                sh.computed.clear();
                s.apply(Op::SetShape { page: s.page, shape: Box::new(sh) })?;
            }
            let _ = set_member;
            Ok(json!({"id": sub.0, "page": new_page}))
        },
    );
}
