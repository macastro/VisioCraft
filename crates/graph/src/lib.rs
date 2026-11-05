//! VisioCraft semantic graph (L2, ADR-2).
//!
//! The graph is **derived** from the shapes — nodes are 2-D shapes, edges are connectors glued
//! at both ends, containers/lanes/lists are container shapes and their members — never stored
//! apart, so it can't drift. [`Graph::build`] derives it; [`Graph::update`] refreshes only the
//! shapes an edit touched (a test pins `update == build`). Diagram types add validation rules
//! ([`validate`]) used by "Check diagram", the assistant and diagrams-as-code.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use visiocraft_doc::kurbo::Rect;
use visiocraft_doc::{Document, Page, Shape, ShapeId, ShapeKind, shape_bounds};

/// A node of the semantic graph.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Node {
    pub id: ShapeId,
    pub role: String,
    pub master: String,
    pub text: String,
    /// Page bounds (x0, y0, x1, y1).
    pub bounds: [f64; 4],
    #[serde(skip_serializing_if = "Option::is_none")]
    pub container: Option<ShapeId>,
}

/// An edge: a connector glued at both ends.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Edge {
    pub id: ShapeId,
    pub from: ShapeId,
    pub to: ShapeId,
    pub role: String,
    pub text: String,
}

/// A container, lane, list or pool and its members.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Container {
    pub id: ShapeId,
    pub kind: String,
    pub text: String,
    pub members: Vec<ShapeId>,
}

/// The derived graph of one page.
#[derive(Clone, Debug, PartialEq, Default, Serialize)]
pub struct Graph {
    pub nodes: BTreeMap<ShapeId, Node>,
    pub edges: BTreeMap<ShapeId, Edge>,
    pub containers: BTreeMap<ShapeId, Container>,
    /// Connectors glued at fewer than two ends.
    pub dangling: BTreeSet<ShapeId>,
}

fn rect4(r: Rect) -> [f64; 4] {
    [r.x0, r.y0, r.x1, r.y1]
}

fn is_node(s: &Shape) -> bool {
    !matches!(s.kind, ShapeKind::Connector | ShapeKind::Ink | ShapeKind::Frame | ShapeKind::Text | ShapeKind::Container) && s.parent.is_none()
}

impl Graph {
    /// Derives the graph of a page.
    pub fn build(doc: &Document, page: &Page) -> Graph {
        let mut g = Graph::default();
        let ids: Vec<ShapeId> = page.shapes.keys().copied().collect();
        g.refresh(doc, page, &ids);
        g
    }

    /// Re-derives what depends on `touched` shapes (and connectors glued to them).
    pub fn update(&mut self, doc: &Document, page: &Page, touched: &[ShapeId]) {
        let mut set: BTreeSet<ShapeId> = touched.iter().copied().collect();
        // Connectors glued to touched shapes, and containers whose members changed.
        for (id, s) in page.shapes.iter() {
            if s.begin_glue.is_some_and(|g| set.contains(&g.shape)) || s.end_glue.is_some_and(|g| set.contains(&g.shape)) {
                set.insert(*id);
            }
        }
        for e in self.edges.values() {
            if set.contains(&e.from) || set.contains(&e.to) {
                set.insert(e.id);
            }
        }
        for t in touched {
            if let Some(m) = self.nodes.get(t).and_then(|n| n.container) {
                set.insert(m);
            }
            if let Some(m) = page.shape(*t).and_then(|s| s.member_of) {
                set.insert(m);
            }
        }
        for c in self.containers.values() {
            if c.members.iter().any(|m| set.contains(m)) {
                set.insert(c.id);
            }
        }
        let ids: Vec<ShapeId> = set.into_iter().collect();
        self.refresh(doc, page, &ids);
    }

    fn refresh(&mut self, doc: &Document, page: &Page, ids: &[ShapeId]) {
        for id in ids {
            self.nodes.remove(id);
            self.edges.remove(id);
            self.containers.remove(id);
            self.dangling.remove(id);
            let Some(s) = page.shape(*id) else { continue };
            let text = doc.text(s).to_string();
            let master = s.master.clone().unwrap_or_default();
            match s.kind {
                ShapeKind::Connector => match (s.begin_glue, s.end_glue) {
                    (Some(a), Some(b)) if page.shape(a.shape).is_some() && page.shape(b.shape).is_some() => {
                        self.edges.insert(*id, Edge { id: *id, from: a.shape, to: b.shape, role: doc.role(s), text });
                    }
                    _ => {
                        self.dangling.insert(*id);
                    }
                },
                ShapeKind::Container => {
                    let mut members: Vec<ShapeId> = page.shapes.iter().filter(|(_, m)| m.member_of == Some(*id)).map(|(mid, _)| *mid).collect();
                    members.sort();
                    let kind = s.container.map(|k| format!("{k:?}").to_lowercase()).unwrap_or_else(|| "plain".into());
                    self.containers.insert(*id, Container { id: *id, kind, text, members });
                }
                _ if is_node(s) => {
                    self.nodes.insert(
                        *id,
                        Node { id: *id, role: doc.role(s), master, text, bounds: rect4(shape_bounds(doc, page, s)), container: s.member_of },
                    );
                }
                _ => {}
            }
        }
    }

    pub fn outgoing(&self, id: ShapeId) -> impl Iterator<Item = &Edge> {
        self.edges.values().filter(move |e| e.from == id)
    }

    pub fn incoming(&self, id: ShapeId) -> impl Iterator<Item = &Edge> {
        self.edges.values().filter(move |e| e.to == id)
    }

    /// A compact summary for agents: counts by role and the edges as `from -> to` text.
    pub fn summary(&self) -> serde_json::Value {
        let mut roles: BTreeMap<String, usize> = BTreeMap::new();
        for n in self.nodes.values() {
            *roles.entry(if n.role.is_empty() { "shape".into() } else { n.role.clone() }).or_default() += 1;
        }
        serde_json::json!({
            "nodes": self.nodes.len(),
            "edges": self.edges.len(),
            "containers": self.containers.len(),
            "dangling": self.dangling.len(),
            "roles": roles,
        })
    }
}

/// Severity of a validation issue.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warning,
}

/// A validation issue with an optional suggested fix (a command id and params).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Issue {
    pub shape: Option<ShapeId>,
    pub rule: &'static str,
    pub severity: Severity,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fix: Option<(String, serde_json::Value)>,
}

fn issue(shape: Option<ShapeId>, rule: &'static str, severity: Severity, message: String) -> Issue {
    Issue { shape, rule, severity, message, fix: None }
}

/// Diagram types with rules.
pub const DIAGRAM_TYPES: &[&str] =
    &["flowchart", "crossFunctional", "bpmn", "uml.class", "uml.state", "uml.sequence", "er", "org", "mindmap", "network", "whiteboard", "general"];

/// Guesses the diagram type from the masters in use.
pub fn detect_type(doc: &Document, g: &Graph) -> String {
    let mut stencils: BTreeMap<String, usize> = BTreeMap::new();
    for n in g.nodes.values() {
        if let Some(m) = doc.masters.get(&n.master) {
            *stencils.entry(m.stencil.clone()).or_default() += 1;
        }
    }
    let lanes = g.containers.values().any(|c| c.kind == "swimlane");
    let top = stencils.iter().max_by_key(|(_, c)| **c).map(|(s, _)| s.clone()).unwrap_or_default();
    match top.as_str() {
        "flowchart" if lanes => "crossFunctional".into(),
        "flowchart" => "flowchart".into(),
        "bpmn" => "bpmn".into(),
        "uml" => "uml.class".into(),
        "er" => "er".into(),
        "org" => "org".into(),
        "mindmap" => "mindmap".into(),
        "network" => "network".into(),
        "whiteboard" => "whiteboard".into(),
        _ => "general".into(),
    }
}

/// Validates a page's graph against its diagram type's rules.
pub fn validate(_doc: &Document, page: &Page, g: &Graph, diagram_type: &str) -> Vec<Issue> {
    let mut out = Vec::new();
    for d in &g.dangling {
        let mut i = issue(Some(*d), "connector.glued", Severity::Warning, format!("Connector {d} is not glued at both ends"));
        if page.shape(*d).is_some() {
            i.fix = Some(("shape.delete".into(), serde_json::json!({"ids": [d.0]})));
        }
        out.push(i);
    }
    if matches!(diagram_type, "flowchart" | "crossFunctional" | "bpmn" | "uml.state") {
        validate_flow(g, &mut out);
    }
    match diagram_type {
        "bpmn" => validate_bpmn(page, g, &mut out),
        "uml.class" => validate_uml(g, &mut out),
        "er" => validate_er(g, &mut out),
        "org" => validate_org(g, &mut out),
        _ => {}
    }
    out
}

fn validate_node(g: &Graph, n: &Node, out: &mut Vec<Issue>) {
    let outs = g.outgoing(n.id).count();
    let ins = g.incoming(n.id).count();
    if ins == 0 && outs == 0 && !matches!(n.role.as_str(), "note" | "text" | "data" | "") {
        out.push(issue(Some(n.id), "node.connected", Severity::Warning, format!("“{}” is not connected", n.text)));
    }
    match n.role.as_str() {
        "decision" | "gateway" if outs < 2 && ins > 0 => {
            out.push(issue(Some(n.id), "decision.branches", Severity::Error, format!("“{}” should have at least two outgoing branches", n.text)))
        }
        "decision" if outs >= 2 => {
            let unlabeled = g.outgoing(n.id).filter(|e| e.text.trim().is_empty()).count();
            if unlabeled > 0 {
                out.push(issue(
                    Some(n.id),
                    "decision.labels",
                    Severity::Warning,
                    format!("{unlabeled} branch(es) of “{}” have no label (Yes/No)", n.text),
                ));
            }
        }
        "start" if ins > 0 => out.push(issue(Some(n.id), "start.incoming", Severity::Error, "A start event cannot have incoming flows".into())),
        "end" if outs > 0 => out.push(issue(Some(n.id), "end.outgoing", Severity::Error, "An end event cannot have outgoing flows".into())),
        "process" | "task" | "subprocess" if outs == 0 && ins > 0 => {
            out.push(issue(Some(n.id), "process.dead_end", Severity::Warning, format!("“{}” has no outgoing flow", n.text)))
        }
        _ => {}
    }
}

fn validate_flow(g: &Graph, out: &mut Vec<Issue>) {
    for n in g.nodes.values() {
        validate_node(g, n, out);
    }
    let starts = g.nodes.values().filter(|n| matches!(n.role.as_str(), "start" | "terminator") && g.incoming(n.id).count() == 0).count();
    if !g.nodes.is_empty() && starts == 0 {
        out.push(issue(None, "flow.start", Severity::Warning, "The flow has no start".into()));
    }
}

/// The pool a shape is in, if any.
fn pool_of(page: &Page, id: ShapeId) -> Option<ShapeId> {
    let mut cur = page.shape(id)?.member_of;
    for _ in 0..32 {
        let c = cur?;
        let cs = page.shape(c)?;
        if cs.container == Some(visiocraft_doc::ContainerKind::Pool) {
            return Some(c);
        }
        cur = cs.member_of;
    }
    None
}

fn validate_bpmn(page: &Page, g: &Graph, out: &mut Vec<Issue>) {
    for e in g.edges.values() {
        let (pa, pb) = (pool_of(page, e.from), pool_of(page, e.to));
        if e.role == "edge" && pa.is_some() && pb.is_some() && pa != pb {
            out.push(issue(
                Some(e.id),
                "bpmn.sequence_across_pools",
                Severity::Error,
                "Sequence flows cannot cross pools; use a message flow".into(),
            ));
        }
        if e.role == "message" && pa.is_some() && pa == pb {
            out.push(issue(Some(e.id), "bpmn.message_in_pool", Severity::Error, "Message flows connect different pools".into()));
        }
    }
}

fn validate_uml(g: &Graph, out: &mut Vec<Issue>) {
    let inh: Vec<(ShapeId, ShapeId)> = g.edges.values().filter(|e| e.role == "inherits").map(|e| (e.from, e.to)).collect();
    for (a, _) in &inh {
        let mut cur = *a;
        for _ in 0..=inh.len() {
            match inh.iter().find(|(f, _)| *f == cur) {
                Some((_, t)) if *t == *a => {
                    out.push(issue(Some(*a), "uml.inheritance_cycle", Severity::Error, "Inheritance cycle".into()));
                    break;
                }
                Some((_, t)) => cur = *t,
                None => break,
            }
        }
    }
}

fn validate_er(g: &Graph, out: &mut Vec<Issue>) {
    let role = |id: ShapeId| g.nodes.get(&id).map(|n| n.role.as_str()).unwrap_or("");
    for n in g.nodes.values().filter(|n| n.role == "relationship") {
        let ents = g
            .outgoing(n.id)
            .chain(g.incoming(n.id))
            .filter(|e| matches!(role(if e.from == n.id { e.to } else { e.from }), "entity" | "table"))
            .count();
        if ents < 2 {
            out.push(issue(
                Some(n.id),
                "er.relationship_arity",
                Severity::Error,
                format!("Relationship “{}” must connect at least two entities", n.text),
            ));
        }
    }
}

fn validate_org(g: &Graph, out: &mut Vec<Issue>) {
    for n in g.nodes.values() {
        if g.incoming(n.id).count() > 1 {
            out.push(issue(Some(n.id), "org.single_manager", Severity::Warning, format!("“{}” reports to more than one position", n.text)));
        }
    }
}

#[cfg(test)]
mod tests;
