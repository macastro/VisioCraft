//! Automatic layout of the page's graph (or part of it), lists and swimlanes.

use std::collections::HashMap;

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;
use visiocraft_autolayout::{Algo, Direction, LEdge, LNode, Options, Point, layout, metrics};
use visiocraft_doc::{ContainerKind, ShapeId, ShapeKind, names, shape_bounds};

use crate::registry::{Registry, m};
use crate::{CmdError, Session, fail};

#[derive(Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct LayoutParams {
    /// `layered`, `tree`, `compactTree`, `radial`, `circular`, `force`, `mindMap`; default by
    /// diagram type.
    #[serde(default)]
    pub algo: Option<String>,
    /// `TB`, `BT`, `LR`, `RL`.
    #[serde(default)]
    pub direction: Option<String>,
    #[serde(default)]
    pub node_gap: Option<f64>,
    #[serde(default)]
    pub layer_gap: Option<f64>,
    /// Only these shapes (default: every node on the page, or the selection if 2+ selected).
    #[serde(default)]
    pub ids: Option<Vec<u64>>,
}

/// Stacks a list container's members from the top.
pub fn arrange_list(s: &mut Session, c: ShapeId) -> Result<(), CmdError> {
    let Some(page) = s.page() else { return Ok(()) };
    let Some(cs) = page.shape(c) else { return Ok(()) };
    if cs.container != Some(ContainerKind::List) {
        return Ok(());
    }
    let cb = shape_bounds(&s.doc, page, cs);
    let mut members: Vec<(ShapeId, visiocraft_doc::kurbo::Rect)> =
        page.shapes.iter().filter(|(_, x)| x.member_of == Some(c)).map(|(id, x)| (*id, shape_bounds(&s.doc, page, x))).collect();
    members.sort_by(|a, b| b.1.center().y.partial_cmp(&a.1.center().y).unwrap_or(std::cmp::Ordering::Equal));
    let mut y = cb.y1 - 0.4;
    for (id, r) in members {
        let (dx, dy) = (cb.center().x - r.center().x, y - r.height() / 2.0 - r.center().y);
        crate::cmd::shape::move_by(s, &[id], dx, dy)?;
        y -= r.height() + 0.1;
    }
    crate::cmd::shape::fit_container(s, c)
}

/// The default algorithm for a diagram type.
pub fn default_algo(diagram: &str) -> Algo {
    match diagram {
        "org" => Algo::Tree,
        "mindmap" => Algo::MindMap,
        "network" => Algo::Force,
        _ => Algo::Layered,
    }
}

pub fn apply(s: &mut Session, p: &LayoutParams) -> Result<serde_json::Value, CmdError> {
    let diagram = {
        let doc = s.doc.clone();
        let g = s.graph().clone();
        visiocraft_graph::detect_type(&doc, &g)
    };
    let algo = match &p.algo {
        Some(a) => Algo::parse(a).ok_or_else(|| CmdError::Params(format!("unknown algorithm `{a}`")))?,
        None => default_algo(&diagram),
    };
    let g = s.graph().clone();
    let only: Option<Vec<ShapeId>> = match &p.ids {
        Some(v) => Some(v.iter().map(|i| ShapeId(*i)).collect()),
        None if s.selection.len() >= 2 => Some(s.selection.clone()),
        None => None,
    };
    let Some(page) = s.page() else { return fail("no page") };
    let nodes: Vec<(ShapeId, visiocraft_doc::kurbo::Rect)> = g
        .nodes
        .values()
        .filter(|n| only.as_ref().is_none_or(|o| o.contains(&n.id)))
        .filter(|n| {
            page.shape(n.id).is_some_and(|x| !matches!(x.kind, ShapeKind::Sticky | ShapeKind::Card) || only.is_some() || algo != Algo::Layered)
        })
        .map(|n| (n.id, visiocraft_doc::kurbo::Rect::new(n.bounds[0], n.bounds[1], n.bounds[2], n.bounds[3])))
        .collect();
    if nodes.is_empty() {
        return fail("nothing to lay out");
    }
    let lnodes: Vec<LNode> = nodes.iter().map(|(id, r)| LNode { id: id.0, w: r.width(), h: r.height() }).collect();
    let ledges: Vec<LEdge> = g.edges.values().map(|e| LEdge { from: e.from.0, to: e.to.0 }).collect();
    let all = nodes.iter().map(|x| x.1).reduce(|a, b| a.union(b)).unwrap_or_default();
    // Swimlanes: lay out left to right, then put each node on its lane's centre line.
    let lanes: HashMap<ShapeId, ShapeId> = nodes
        .iter()
        .filter_map(|(id, _)| {
            let c = page.shape(*id)?.member_of?;
            (page.shape(c)?.container == Some(ContainerKind::Swimlane)).then_some((*id, c))
        })
        .collect();
    let laned = !lanes.is_empty() && lanes.len() == nodes.len();
    let direction = match &p.direction {
        Some(d) => Direction::parse(d),
        None if laned => Direction::LeftRight,
        None => Direction::TopDown,
    };
    let origin = if laned {
        let left = lanes.values().filter_map(|c| page.shape(*c).map(|cs| shape_bounds(&s.doc, page, cs).x0)).fold(f64::INFINITY, f64::min);
        Point::new(left + 0.8, all.y1)
    } else {
        Point::new(all.x0, all.y1)
    };
    let opts = Options { direction, node_gap: p.node_gap.unwrap_or(0.5), layer_gap: p.layer_gap.unwrap_or(if laned { 0.6 } else { 0.75 }), origin };
    let mut pos = layout(&lnodes, &ledges, algo, &opts);
    if laned {
        for (id, lane) in &lanes {
            if let (Some(p), Some(ls)) = (pos.get_mut(&id.0), page.shape(*lane)) {
                p.y = shape_bounds(&s.doc, page, ls).center().y;
            }
        }
    }
    let before = metrics(&lnodes, &ledges, &nodes.iter().map(|(id, r)| (id.0, r.center())).collect());
    let after = metrics(&lnodes, &ledges, &pos);
    for (id, r) in &nodes {
        if let Some(target) = pos.get(&id.0) {
            let (dx, dy) = (target.x - r.center().x, target.y - r.center().y);
            if dx.abs() > 1e-9 || dy.abs() > 1e-9 {
                let (x, y) = (s.num(*id, names::PIN_X), s.num(*id, names::PIN_Y));
                s.set_nums(*id, &[(names::PIN_X, x + dx), (names::PIN_Y, y + dy)])?;
            }
        }
    }
    if laned {
        // Lanes grow to hold their nodes.
        let mut lane_ids: Vec<ShapeId> = lanes.values().copied().collect();
        lane_ids.sort();
        lane_ids.dedup();
        let right = pos.values().map(|p| p.x).fold(f64::NEG_INFINITY, f64::max) + 1.2;
        for l in lane_ids {
            let Some(page) = s.page() else { break };
            let Some(ls) = page.shape(l) else { continue };
            let b = shape_bounds(&s.doc, page, ls);
            if right > b.x1 {
                let w = right - b.x0;
                s.set_nums(l, &[(names::WIDTH, w), (names::PIN_X, b.x0 + w / 2.0)])?;
            }
        }
    }
    Ok(
        json!({"algo": format!("{algo:?}"), "nodes": nodes.len(), "crossingsBefore": before.crossings, "crossings": after.crossings, "overlaps": after.overlaps}),
    )
}

pub fn register(r: &mut Registry) {
    r.add(
        m("layout.apply", "Re-Layout Page", "Rediseñar página", "Design", "Layout")
            .doc("Lays out the page's graph automatically (layered, tree, radial, force, mind map…)."),
        |s, p: LayoutParams| {
            let v = apply(s, &p)?;
            super::position::respect_breaks(s, &p.ids)?;
            Ok(v)
        },
    );
    r.add(m("layout.list", "Arrange list", "Ordenar lista", "", ""), |s, p: super::Ids| {
        for c in s.targets(&p.ids) {
            arrange_list(s, c)?;
        }
        super::ok()
    });
}
