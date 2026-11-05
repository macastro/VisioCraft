//! AI proposals (ADR-6): changes computed on a branch of the document, previewed over the canvas,
//! then applied as one undo step or discarded. The assistant itself (providers, transport, agent)
//! lives above the engine in `visiocraft-ai`; these commands are what it calls.

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use visiocraft_doc::{ShapeId, shape_bounds};

use super::NoParams;
use crate::registry::{Registry, m};
use crate::{Branch, CmdError, Session, fail};

/// A command to run on the branch.
#[derive(Deserialize, JsonSchema, Clone)]
#[serde(deny_unknown_fields)]
pub struct Change {
    pub command: String,
    #[serde(default)]
    pub params: Value,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ProposeParams {
    /// What the proposal does (shown to the user).
    #[serde(default)]
    pub label: Option<String>,
    pub changes: Vec<Change>,
}

#[derive(Deserialize, JsonSchema, Clone)]
#[serde(deny_unknown_fields)]
pub struct GraphNode {
    pub id: String,
    pub label: String,
    /// `process`, `decision`, `terminator`, `data`, `database`, `subprocess`, `class`, `table`,
    /// `state`, `start`, `end`, `actor`, `usecase`, `topic`, `central`…
    #[serde(default)]
    pub shape: Option<String>,
    /// Group / lane id.
    #[serde(default)]
    pub group: Option<String>,
}

#[derive(Deserialize, JsonSchema, Clone)]
#[serde(deny_unknown_fields)]
pub struct GraphEdge {
    pub from: String,
    pub to: String,
    #[serde(default)]
    pub label: Option<String>,
    /// `arrow`, `dotted`, `inherit`, `message`, `one-many`…
    #[serde(default)]
    pub style: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ProposeGraphParams {
    /// `flowchart`, `class`, `er`, `state`, `sequence`, `mindmap`.
    #[serde(default)]
    pub kind: Option<String>,
    /// `TD` or `LR`.
    #[serde(default)]
    pub direction: Option<String>,
    pub nodes: Vec<GraphNode>,
    #[serde(default)]
    pub edges: Vec<GraphEdge>,
    /// (id, title) of groups.
    #[serde(default)]
    pub groups: Vec<(String, String)>,
    /// Replace the page's contents instead of adding beside them.
    #[serde(default)]
    pub replace: bool,
    #[serde(default)]
    pub label: Option<String>,
}

/// Runs commands on a copy of the session; returns the branch.
fn branch_with(s: &Session, label: &str, run: impl FnOnce(&mut Session) -> Result<Value, CmdError>) -> Result<(Branch, Value), CmdError> {
    let mut tmp = Session::with_document(s.doc.clone());
    tmp.page = s.page;
    tmp.user = s.user.clone();
    tmp.journal.clear();
    let v = run(&mut tmp)?;
    Ok((Branch { label: label.to_string(), base: s.doc.clone(), ops: tmp.journal.clone(), preview: tmp.doc }, v))
}

/// A summary of what a branch changes on the current page: added, removed, changed shape ids.
pub fn diff(s: &Session) -> Value {
    let Some(b) = &s.branch else { return Value::Null };
    let (Some(old), Some(new)) = (s.doc.page(s.page), b.preview.page(s.page)) else { return Value::Null };
    let added: Vec<u64> = new.shapes.keys().filter(|k| !old.shapes.contains_key(*k)).map(|k| k.0).collect();
    let removed: Vec<u64> = old.shapes.keys().filter(|k| !new.shapes.contains_key(*k)).map(|k| k.0).collect();
    let changed: Vec<u64> = new
        .shapes
        .iter()
        .filter(|(k, v)| {
            old.shapes.get(*k).is_some_and(|o| o.cells != v.cells || o.text != v.text || o.begin_glue != v.begin_glue || o.end_glue != v.end_glue)
        })
        .map(|(k, _)| k.0)
        .collect();
    json!({"label": b.label, "added": added, "removed": removed, "changed": changed, "ops": b.ops.len()})
}

/// Outlines for the canvas preview: (page-bounds rect, state) for added/changed/removed shapes.
pub fn preview_outlines(s: &Session) -> Vec<([f64; 4], &'static str)> {
    let Some(b) = &s.branch else { return vec![] };
    let (Some(old), Some(new)) = (s.doc.page(s.page), b.preview.page(s.page)) else { return vec![] };
    let mut out = Vec::new();
    for (k, v) in new.shapes.iter() {
        let r = shape_bounds(&b.preview, new, v);
        match old.shapes.get(k) {
            None => out.push(([r.x0, r.y0, r.x1, r.y1], "added")),
            Some(o) if o.cells != v.cells || o.text != v.text => out.push(([r.x0, r.y0, r.x1, r.y1], "changed")),
            _ => {}
        }
    }
    for (k, v) in old.shapes.iter() {
        if !new.shapes.contains_key(k) {
            let r = shape_bounds(&s.doc, old, v);
            out.push(([r.x0, r.y0, r.x1, r.y1], "removed"));
        }
    }
    out
}

fn graph_spec(p: &ProposeGraphParams) -> visiocraft_formats::code::Spec {
    use visiocraft_formats::code::{SEdge, SNode, Spec};
    Spec {
        kind: p.kind.clone().unwrap_or_else(|| "flowchart".into()),
        direction: p.direction.clone().unwrap_or_else(|| "TD".into()),
        nodes: p
            .nodes
            .iter()
            .map(|n| SNode {
                id: n.id.clone(),
                label: n.label.clone(),
                shape: n.shape.clone().unwrap_or_else(|| "process".into()),
                group: n.group.clone(),
            })
            .collect(),
        edges: p
            .edges
            .iter()
            .map(|e| SEdge {
                from: e.from.clone(),
                to: e.to.clone(),
                label: e.label.clone().unwrap_or_default(),
                style: e.style.clone().unwrap_or_else(|| "arrow".into()),
            })
            .collect(),
        groups: p.groups.clone(),
        parents: if p.kind.as_deref() == Some("mindmap") { p.edges.iter().map(|e| (e.to.clone(), e.from.clone())).collect() } else { vec![] },
    }
}

pub fn register(r: &mut Registry) {
    r.add(
        m("ai.propose", "Propose changes", "Proponer cambios", "", "")
            .ro()
            .doc("Runs commands on a branch of the drawing; the user previews and applies or discards them."),
        |s, p: ProposeParams| {
            if p.changes.is_empty() || p.changes.len() > 500 {
                return Err(CmdError::Params("1–500 changes".into()));
            }
            for c in &p.changes {
                if s.vetoed.contains(c.command.as_str()) || c.command.starts_with("ai.") {
                    return Err(CmdError::Disabled(format!("the assistant may not run `{}`", c.command)));
                }
            }
            let label = p.label.unwrap_or_else(|| "Propuesta".into());
            let (branch, results) = branch_with(s, &label, |tmp| {
                let mut out = Vec::new();
                for c in &p.changes {
                    let r = tmp.run(&c.command, &c.params).map_err(|e| CmdError::Failed(format!("{}: {e}", c.command)))?;
                    out.push(r);
                }
                Ok(Value::Array(out))
            })?;
            s.branch = Some(branch);
            Ok(json!({"results": results, "diff": diff(s)}))
        },
    );
    r.add(
        m("ai.proposeGraph", "Propose a diagram", "Proponer un diagrama", "", "")
            .ro()
            .doc("The assistant describes a graph (nodes, edges, groups, kind); the engine picks shapes and lays it out on a branch."),
        |s, p: ProposeGraphParams| {
            if p.nodes.is_empty() || p.nodes.len() > 2000 || p.edges.len() > 5000 {
                return Err(CmdError::Params("1–2000 nodes, up to 5000 edges".into()));
            }
            let spec = graph_spec(&p);
            let mut code = visiocraft_formats::code::emit_mermaid(&spec);
            if spec.kind == "flowchart" && code.trim().lines().count() < 2 {
                code.clear();
            }
            let label = p.label.clone().unwrap_or_else(|| "Diagrama propuesto".into());
            let doc = visiocraft_formats::code::to_document(&spec);
            let replace = p.replace;
            let (branch, v) = branch_with(s, &label, |tmp| {
                if replace {
                    let ids: Vec<ShapeId> = tmp.page().map(|pg| pg.z.iter().copied().collect()).unwrap_or_default();
                    for id in ids {
                        if tmp.shape(id).is_some() {
                            tmp.apply(crate::Op::RemoveShape { page: tmp.page, id })?;
                        }
                    }
                }
                let dx = if replace {
                    0.0
                } else {
                    tmp.page()
                        .map(|pg| {
                            pg.shapes
                                .values()
                                .filter(|x| x.parent.is_none())
                                .map(|x| shape_bounds(&tmp.doc, pg, x).x1)
                                .fold(f64::NEG_INFINITY, f64::max)
                        })
                        .filter(|x| x.is_finite())
                        .map(|x| x + 1.0)
                        .unwrap_or(0.0)
                };
                let added = crate::cmd::code::merge_page(tmp, &doc, dx)?;
                tmp.finish_public()?;
                Ok(json!({"shapes": added.len()}))
            })?;
            s.branch = Some(branch);
            Ok(json!({"result": v, "diff": diff(s), "mermaid": code}))
        },
    );
    r.add(m("ai.preview", "Proposal", "Propuesta", "", "").ro(), |s, _: NoParams| Ok(diff(s)));
    r.add(m("ai.apply", "Apply proposal", "Aplicar propuesta", "", "").doc("Applies the previewed proposal as one undo step."), |s, _: NoParams| {
        let Some(b) = s.branch.take() else { return fail("no proposal") };
        if b.base != s.doc {
            // The drawing changed since the proposal: refuse rather than apply onto a different state.
            s.branch = Some(b);
            return fail("the drawing changed since the proposal; ask again");
        }
        let n = b.ops.len();
        for op in b.ops {
            s.apply(op)?;
        }
        Ok(json!({"applied": n}))
    });
    r.add(m("ai.discard", "Discard proposal", "Descartar propuesta", "", "").ro(), |s, _: NoParams| {
        s.branch = None;
        Ok(json!({"ok": true}))
    });
}
