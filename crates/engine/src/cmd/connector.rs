//! Connectors: connect two shapes, glue/unglue ends, routing style, arrows.

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;
use visiocraft_doc::{Glue, ShapeId, ShapeKind, names};

use super::shape::{AddParams, add_master};
use super::{Ids, ok};
use crate::registry::{Registry, m};
use crate::{CmdError, End, Op, Session, fail};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ConnectParams {
    pub from: u64,
    pub to: u64,
    #[serde(default)]
    pub text: Option<String>,
    /// Connector master (default `basic.connector`).
    #[serde(default)]
    pub master: Option<String>,
    /// `orthogonal`, `straight` or `curved`.
    #[serde(default)]
    pub style: Option<String>,
    /// Connection point index on `from` (0-based); default: dynamic glue.
    #[serde(default)]
    pub from_point: Option<usize>,
    #[serde(default)]
    pub to_point: Option<usize>,
}

/// Connects two shapes; returns the connector id.
pub fn connect(s: &mut Session, p: &ConnectParams) -> Result<ShapeId, CmdError> {
    let (a, b) = (ShapeId(p.from), ShapeId(p.to));
    for x in [a, b] {
        match s.shape(x) {
            None => return fail(format!("no shape {x} on this page")),
            Some(sh) if sh.kind.is_one_d() => return fail(format!("{x} is a connector")),
            _ => {}
        }
    }
    let master = p.master.clone().unwrap_or_else(|| "basic.connector".into());
    if s.doc.masters.get(&master).is_none_or(|m| m.shape.kind != ShapeKind::Connector) {
        return Err(CmdError::Params(format!("`{master}` is not a connector master")));
    }
    let id = add_master(
        s,
        &AddParams { master, x: Some(0.0), y: Some(0.0), width: None, height: None, text: p.text.clone(), container: None, select: Some(false) },
    )?;
    for (end, shape, point) in [(End::Begin, a, p.from_point), (End::End, b, p.to_point)] {
        let n = s.shape(shape).map(|sh| s.doc.connection_count(sh)).unwrap_or(0);
        let point = point.filter(|i| *i < n);
        s.apply(Op::SetGlue { page: s.page, id, end, glue: Some(Glue { shape, point }) })?;
    }
    if let Some(st) = &p.style {
        set_style(s, id, st)?;
    }
    super::format::themed(s, id)?;
    Ok(id)
}

fn set_style(s: &mut Session, id: ShapeId, style: &str) -> Result<(), CmdError> {
    let v = match style {
        "orthogonal" | "right-angle" | "rightAngle" => 1.0,
        "straight" => 2.0,
        "curved" => 3.0,
        other => return Err(CmdError::Params(format!("style must be orthogonal, straight or curved, not `{other}`"))),
    };
    s.set_nums(id, &[(names::ROUTE_STYLE, v)])
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GlueParams {
    pub id: u64,
    /// `begin` or `end`.
    pub end: String,
    pub to: u64,
    #[serde(default)]
    pub point: Option<usize>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UnglueParams {
    pub id: u64,
    /// `begin`, `end` or `both` (default).
    #[serde(default)]
    pub end: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StyleParams {
    #[serde(default)]
    pub ids: Option<Vec<u64>>,
    pub style: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ArrowParams {
    #[serde(default)]
    pub ids: Option<Vec<u64>>,
    /// Arrowhead index (0 none, 1 filled, 2 open, 3 hollow triangle, 4 line, 10 one, 11 many…).
    #[serde(default)]
    pub begin: Option<u32>,
    #[serde(default)]
    pub end: Option<u32>,
}

fn parse_end(e: &str) -> Result<End, CmdError> {
    match e {
        "begin" | "start" | "from" => Ok(End::Begin),
        "end" | "to" => Ok(End::End),
        other => Err(CmdError::Params(format!("end must be begin or end, not `{other}`"))),
    }
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SplitParams {
    /// The shape that was put over a connector.
    pub shape: u64,
}

/// A shape put over a connector goes in the middle of it: A → B becomes A → shape → B.
fn split(s: &mut Session, id: ShapeId) -> Result<Option<ShapeId>, CmdError> {
    let Some(page) = s.page() else { return Ok(None) };
    let Some(sh) = page.shape(id).filter(|x| x.kind == ShapeKind::Shape && x.parent.is_none()) else { return Ok(None) };
    let joined = |c: &visiocraft_doc::Shape, to: ShapeId| [c.begin_glue, c.end_glue].iter().flatten().any(|g| g.shape == to);
    let lines: Vec<&visiocraft_doc::Shape> = page.shapes.values().filter(|c| c.kind.is_one_d()).collect();
    // One already connected was moved, not inserted.
    if lines.iter().any(|c| joined(c, id)) {
        return Ok(None);
    }
    let b = visiocraft_doc::shape_bounds(&s.doc, page, sh);
    let near = b.width().min(b.height()) * 0.3;
    let cut = lines.iter().find_map(|c| {
        let (from, to) = (c.begin_glue?, c.end_glue?);
        let path = visiocraft_doc::page_path(&s.doc, page, c);
        (from.shape != to.shape && visiocraft_doc::distance_to_path(&path, b.center()) <= near).then(|| (c.id, to, c.master.clone(), (*c).clone()))
    });
    let Some((line, to, master, was)) = cut else { return Ok(None) };
    s.apply(Op::SetGlue { page: s.page, id: line, end: End::End, glue: Some(Glue { shape: id, point: None }) })?;
    let master = master.filter(|m| s.doc.masters.get(m).is_some_and(|m| m.shape.kind == ShapeKind::Connector));
    let new = connect(s, &ConnectParams { from: id.0, to: to.shape.0, text: None, master, style: None, from_point: None, to_point: to.point })?;
    // Only what was changed in the other half: the rest goes on following the theme.
    let look = super::visio::look_of(s, &was).into_iter().filter_map(|(n, _)| was.cells.get(&n).cloned().map(|c| (n, Some(c)))).collect();
    s.apply(Op::SetCells { page: s.page, id: new, cells: look })?;
    let route = s.doc.num(&was, names::ROUTE_STYLE);
    s.set_nums(new, &[(names::ROUTE_STYLE, route)])?;
    Ok(Some(new))
}

pub fn register(r: &mut Registry) {
    r.add(
        m("connector.add", "Connect shapes", "Conectar formas", "Home", "Tools")
            .doc("Connects shape `from` to shape `to` with a glued, routed connector."),
        |s, p: ConnectParams| {
            let id = connect(s, &p)?;
            Ok(json!({"id": id.0}))
        },
    );
    r.add(m("connector.glue", "Glue end", "Pegar extremo", "", ""), |s, p: GlueParams| {
        let end = parse_end(&p.end)?;
        let id = ShapeId(p.id);
        if !s.shape(id).is_some_and(|c| c.kind.is_one_d()) {
            return fail(format!("{id} is not a connector"));
        }
        if s.shape(ShapeId(p.to)).is_none_or(|t| t.kind.is_one_d()) {
            return fail(format!("can't glue to {}", p.to));
        }
        s.apply(Op::SetGlue { page: s.page, id, end, glue: Some(Glue { shape: ShapeId(p.to), point: p.point }) })?;
        ok()
    });
    r.add(m("connector.unglue", "Unglue", "Despegar", "", ""), |s, p: UnglueParams| {
        let id = ShapeId(p.id);
        if !s.shape(id).is_some_and(|c| c.kind.is_one_d()) {
            return fail(format!("{id} is not a connector"));
        }
        let ends: Vec<End> = match p.end.as_deref() {
            None | Some("both") => vec![End::Begin, End::End],
            Some(e) => vec![parse_end(e)?],
        };
        for end in ends {
            s.apply(Op::SetGlue { page: s.page, id, end, glue: None })?;
        }
        ok()
    });
    r.add(
        m("connector.split", "Split connector", "Dividir conector", "", "")
            .doc("Puts a shape in the middle of the connector it is over, if it is over one."),
        |s, p: SplitParams| Ok(json!({"connector": split(s, ShapeId(p.shape))?.map(|c| c.0)})),
    );
    r.add(m("connector.setStyle", "Connector style", "Estilo de conector", "Design", "Layout"), |s, p: StyleParams| {
        let ids: Vec<ShapeId> = s.targets(&p.ids).into_iter().filter(|i| s.shape(*i).is_some_and(|x| x.kind.is_one_d())).collect();
        for id in ids {
            set_style(s, id, &p.style)?;
        }
        ok()
    });
    r.add(m("connector.arrows", "Arrows", "Flechas", "Home", "Shape Styles"), |s, p: ArrowParams| {
        for id in s.targets(&p.ids) {
            let mut cells = Vec::new();
            if let Some(b) = p.begin {
                cells.push((names::BEGIN_ARROW, f64::from(b.min(45))));
            }
            if let Some(e) = p.end {
                cells.push((names::END_ARROW, f64::from(e.min(45))));
            }
            s.set_nums(id, &cells)?;
        }
        ok()
    });
    r.add(m("connector.reroute", "Reroute connectors", "Reenrutar conectores", "Design", "Layout"), |s, p: Ids| {
        let ids = match &p.ids {
            Some(_) => s.targets(&p.ids),
            None => s.page().map(|pg| pg.shapes.iter().filter(|(_, x)| x.kind.is_one_d()).map(|(k, _)| *k).collect()).unwrap_or_default(),
        };
        for id in ids {
            for op in crate::route::reroute(&s.doc, s.page, id) {
                s.apply(op)?;
            }
        }
        ok()
    });
}
