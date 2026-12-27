//! Read-only queries for agents and the UI: compact summaries, paged shape queries, the graph,
//! validation, stencils, commands.

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use visiocraft_doc::{ShapeId, names, shape_bounds};

use super::NoParams;
use super::edit::{SelectByParams, filter};
use crate::registry::{Registry, m};
use crate::{CmdError, Session, fail};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetParams {
    pub id: u64,
    /// Include every cell (default: the relevant ones).
    #[serde(default)]
    pub all_cells: bool,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct QueryParams {
    #[serde(flatten)]
    pub filter: SelectByParams,
    #[serde(default)]
    pub offset: Option<usize>,
    /// Max results (default 50, max 500).
    #[serde(default)]
    pub limit: Option<usize>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GraphParams {
    /// Only inside this container.
    #[serde(default)]
    pub container: Option<u64>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ValidateParams {
    /// Diagram type; default detected.
    #[serde(default, rename = "type")]
    pub kind: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StencilParams {
    #[serde(default)]
    pub stencil: Option<String>,
    /// Search names and keywords (English or Spanish).
    #[serde(default)]
    pub search: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EvalParams {
    #[serde(default)]
    pub id: Option<u64>,
    pub formula: String,
}

/// A compact description of one shape.
pub fn brief(s: &Session, id: ShapeId) -> Value {
    let Some(page) = s.page() else { return Value::Null };
    let Some(sh) = page.shape(id) else { return Value::Null };
    let b = shape_bounds(&s.doc, page, sh);
    let r = |v: f64| (v * 1000.0).round() / 1000.0;
    let mut o = json!({
        "id": id.0,
        "kind": format!("{:?}", sh.kind).to_lowercase(),
        "master": sh.master,
        "role": s.doc.role(sh),
        "text": s.doc.text(sh),
        "bounds": [r(b.x0), r(b.y0), r(b.x1), r(b.y1)],
    });
    if sh.kind.is_one_d() {
        o["from"] = json!(sh.begin_glue.map(|g| g.shape.0));
        o["to"] = json!(sh.end_glue.map(|g| g.shape.0));
    }
    if let Some(c) = sh.member_of {
        o["container"] = json!(c.0);
    }
    let props: serde_json::Map<String, Value> =
        sh.props().map(|(k, _)| (k.to_string(), json!(s.doc.value(sh, &format!("Prop.{k}")).text()))).collect();
    if !props.is_empty() {
        o["data"] = Value::Object(props);
    }
    if let Some(b) = &sh.board {
        o["board"] = serde_json::to_value(b).unwrap_or_default();
    }
    o
}

pub fn register(r: &mut Registry) {
    r.add(m("doc.info", "Document info", "Información del documento", "", "").ro(), |s, _: NoParams| {
        Ok(json!({
            "title": s.doc.meta.title,
            "path": s.path,
            "dirty": s.dirty,
            "page": s.page,
            "pages": s.doc.pages.iter().map(|p| json!({"id": p.id, "name": p.name, "background": p.background, "shapes": p.shapes.len(), "width": p.width, "height": p.height})).collect::<Vec<_>>(),
            "selection": s.selection.iter().map(|i| i.0).collect::<Vec<_>>(),
            "canUndo": s.can_undo(),
            "canRedo": s.can_redo(),
            "dataSources": s.doc.data.iter().map(|d| d.name.clone()).collect::<Vec<_>>(),
            "comments": s.doc.comments.len(),
        }))
    });
    r.add(m("diagram.summary", "Diagram summary", "Resumen del diagrama", "", "").ro().doc("Pages, diagram type, counts by role, and validation issues — compact."), |s, _: NoParams| {
        let doc = s.doc.clone();
        let g = s.graph().clone();
        let kind = visiocraft_graph::detect_type(&doc, &g);
        let issues = s.page().map(|p| visiocraft_graph::validate(&doc, p, &g, &kind)).unwrap_or_default();
        Ok(json!({"type": kind, "graph": g.summary(), "issues": issues.len(), "firstIssues": issues.iter().take(5).map(|i| i.message.clone()).collect::<Vec<_>>(), "page": s.page, "pages": s.doc.pages.len()}))
    });
    r.add(m("shape.get", "Shape details", "Detalles de forma", "", "").ro(), |s, p: GetParams| {
        let id = ShapeId(p.id);
        let Some(sh) = s.shape(id) else { return fail(format!("no shape {id} on this page")) };
        let mut o = brief(s, id);
        let keys: Vec<String> = if p.all_cells {
            s.doc.cell_names(sh)
        } else {
            let mut k: Vec<String> = [
                names::PIN_X,
                names::PIN_Y,
                names::WIDTH,
                names::HEIGHT,
                names::ANGLE,
                names::FILL_FOREGND,
                names::LINE_COLOR,
                names::LINE_WEIGHT,
                names::CHAR_SIZE,
            ]
            .iter()
            .map(|x| x.to_string())
            .collect();
            k.extend(sh.cells.keys().filter(|n| !n.starts_with("Geometry")).cloned());
            k.sort();
            k.dedup();
            k
        };
        let cells: serde_json::Map<String, Value> = keys
            .iter()
            .take(400)
            .map(|k| {
                let c = s.doc.cell(sh, k);
                let v = s.doc.value(sh, k);
                let mut e = json!({"value": v.text()});
                if let Some(f) = c.and_then(|c| c.formula.clone()) {
                    e["formula"] = json!(f);
                }
                (k.clone(), e)
            })
            .collect();
        o["cells"] = Value::Object(cells);
        o["connections"] = json!(s.doc.connection_count(sh));
        o["locked"] = json!(sh.has_unsupported());
        Ok(o)
    });
    r.add(
        m("query.shapes", "Find shapes", "Buscar formas", "", "").ro().doc("Paged shape query by role, master, text, kind, region or layer."),
        |s, p: QueryParams| {
            let all = filter(s, &p.filter);
            let off = p.offset.unwrap_or(0).min(all.len());
            let lim = p.limit.unwrap_or(50).clamp(1, 500);
            let items: Vec<Value> = all.iter().skip(off).take(lim).map(|id| brief(s, *id)).collect();
            Ok(json!({"total": all.len(), "offset": off, "items": items}))
        },
    );
    r.add(
        m("graph.view", "Graph", "Grafo", "", "").ro().doc("Nodes (id, role, text) and edges (from → to, label) of the page or a container."),
        |s, p: GraphParams| {
            let g = s.graph().clone();
            let inside = |id: ShapeId| -> bool {
                match p.container {
                    None => true,
                    Some(c) => s.page().is_some_and(|pg| crate::cmd::shape::members(pg, ShapeId(c)).contains(&id)),
                }
            };
            let nodes: Vec<Value> = g
                .nodes
                .values()
                .filter(|n| inside(n.id))
                .map(|n| json!({"id": n.id.0, "role": n.role, "text": n.text, "container": n.container.map(|c| c.0)}))
                .collect();
            let edges: Vec<Value> = g
                .edges
                .values()
                .filter(|e| inside(e.from) || inside(e.to))
                .map(|e| json!({"id": e.id.0, "from": e.from.0, "to": e.to.0, "text": e.text, "role": e.role}))
                .collect();
            let containers: Vec<Value> = g
                .containers
                .values()
                .map(|c| json!({"id": c.id.0, "kind": c.kind, "text": c.text, "members": c.members.iter().map(|m| m.0).collect::<Vec<_>>()}))
                .collect();
            Ok(json!({"nodes": nodes, "edges": edges, "containers": containers, "dangling": g.dangling.iter().map(|d| d.0).collect::<Vec<_>>()}))
        },
    );
    r.add(m("diagram.validate", "Check Diagram", "Comprobar diagrama", "Process", "Diagram Validation"), |s, p: ValidateParams| {
        let doc = s.doc.clone();
        let g = s.graph().clone();
        let kind = p.kind.unwrap_or_else(|| visiocraft_graph::detect_type(&doc, &g));
        if !visiocraft_graph::DIAGRAM_TYPES.contains(&kind.as_str()) {
            return Err(CmdError::Params(format!("unknown diagram type; one of {}", visiocraft_graph::DIAGRAM_TYPES.join(", "))));
        }
        let issues = s.page().map(|pg| visiocraft_graph::validate(&doc, pg, &g, &kind)).unwrap_or_default();
        let (hidden, issues): (Vec<_>, Vec<_>) = issues.into_iter().partition(|i| super::process::ignored(s, i));
        Ok(json!({"type": kind, "issues": issues, "ignored": hidden.len()}))
    });
    r.add(m("stencil.list", "Shapes", "Formas", "Home", "Tools").ro(), |s, p: StencilParams| {
        let q = p.search.as_deref().map(str::to_lowercase);
        let items: Vec<Value> = s
            .doc
            .masters
            .values()
            .filter(|mm| p.stencil.as_deref().is_none_or(|st| mm.stencil == st))
            .filter(|mm| {
                q.as_deref().is_none_or(|q| {
                    mm.name.to_lowercase().contains(q) || mm.name_es.to_lowercase().contains(q) || mm.id.contains(q) || mm.keywords.iter().any(|k| k.to_lowercase().contains(q))
                })
            })
            .map(|mm| json!({"id": mm.id, "name": mm.name, "name_es": mm.name_es, "stencil": mm.stencil, "role": mm.role}))
            .collect();
        Ok(json!({"stencils": visiocraft_doc::stencils::STENCILS.iter().map(|(id, en, es)| json!({"id": id, "name": en, "name_es": es})).collect::<Vec<_>>(), "masters": items}))
    });
    r.add(m("commands.list", "Commands", "Comandos", "", "").ro(), |s, _: NoParams| Ok(s.registry.describe()));
    r.add(m("cell.evaluate", "Evaluate formula", "Evaluar fórmula", "Developer", "Shape Design").ro(), |s, p: EvalParams| {
        let Some(page) = s.page() else { return fail("no page") };
        let shape = match p.id {
            Some(i) => page.shape(ShapeId(i)).cloned().ok_or_else(|| CmdError::Failed(format!("no shape {i}")))?,
            None => visiocraft_doc::Shape::default(),
        };
        let v = visiocraft_cells::evaluate(&s.doc, page, &shape, &p.formula).map_err(|e| CmdError::Params(e.to_string()))?;
        Ok(json!({"value": v.text(), "error": v.is_error()}))
    });
}
