//! VisioCraft automatic layout (L2).
//!
//! Works on a plain graph of sized nodes ([`LNode`]) and edges ([`LEdge`]) so it can be tested
//! and benchmarked on its own; the engine maps shapes to it and back. Coordinates are y-up
//! (page), positions are node **centres**.
//!
//! - [`layout`] — layered (Sugiyama: cycle removal, longest-path layering, dummy nodes, barycentre
//!   crossing reduction, median alignment), tree, compact tree, radial, circular, force-directed
//!   and mind map.
//! - [`route`] — orthogonal routing around obstacles (A* on a sparse grid with a bend penalty),
//!   straight and curved styles.
//! - [`metrics`] — crossings, total edge length and overlaps, for the graph bench (§1.2).
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

mod layered;
mod route;
mod trees;

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
pub use visiocraft_geom::kurbo::{Point, Rect};

pub use route::{Port, RouteStyle, Side, route};

/// A node to place: id and size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LNode {
    pub id: u64,
    pub w: f64,
    pub h: f64,
}

/// A directed edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LEdge {
    pub from: u64,
    pub to: u64,
}

/// Flow direction.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Direction {
    /// Top to bottom.
    #[default]
    TopDown,
    BottomUp,
    LeftRight,
    RightLeft,
}

impl Direction {
    pub fn parse(s: &str) -> Direction {
        match s.to_ascii_lowercase().as_str() {
            "lr" | "leftright" | "left-right" | "right" => Direction::LeftRight,
            "rl" | "rightleft" | "right-left" | "left" => Direction::RightLeft,
            "bt" | "bottomup" | "bottom-up" | "up" => Direction::BottomUp,
            _ => Direction::TopDown,
        }
    }
    pub fn horizontal(self) -> bool {
        matches!(self, Direction::LeftRight | Direction::RightLeft)
    }
}

/// Layout algorithms.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Algo {
    Layered,
    Tree,
    CompactTree,
    Radial,
    Circular,
    Force,
    MindMap,
}

impl Algo {
    pub fn parse(s: &str) -> Option<Algo> {
        Some(match s.to_ascii_lowercase().as_str() {
            "layered" | "flowchart" | "hierarchy" | "capas" | "sugiyama" => Algo::Layered,
            "tree" | "arbol" | "árbol" | "org" => Algo::Tree,
            "compacttree" | "compact" => Algo::CompactTree,
            "radial" => Algo::Radial,
            "circular" | "circle" => Algo::Circular,
            "force" | "fuerzas" | "organic" => Algo::Force,
            "mindmap" | "mind" | "mapa" => Algo::MindMap,
            _ => return None,
        })
    }
    pub const ALL: [Algo; 7] = [Algo::Layered, Algo::Tree, Algo::CompactTree, Algo::Radial, Algo::Circular, Algo::Force, Algo::MindMap];
}

/// Layout options.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Options {
    pub direction: Direction,
    /// Gap between nodes in a layer / siblings.
    pub node_gap: f64,
    /// Gap between layers / levels.
    pub layer_gap: f64,
    /// Where the layout's top-left goes (page coordinates, y-up: the top edge).
    pub origin: Point,
}

impl Default for Options {
    fn default() -> Self {
        Options { direction: Direction::TopDown, node_gap: 0.5, layer_gap: 0.75, origin: Point::new(1.0, 10.0) }
    }
}

/// Maximum nodes a layout accepts (larger graphs are laid out as a grid).
pub const MAX_NODES: usize = 20_000;

/// Lays out the graph; returns node centres.
pub fn layout(nodes: &[LNode], edges: &[LEdge], algo: Algo, opts: &Options) -> HashMap<u64, Point> {
    let nodes: Vec<LNode> = nodes
        .iter()
        .map(|n| LNode {
            id: n.id,
            w: if n.w.is_finite() { n.w.clamp(0.01, 1000.0) } else { 1.0 },
            h: if n.h.is_finite() { n.h.clamp(0.01, 1000.0) } else { 1.0 },
        })
        .collect();
    let ids: std::collections::HashSet<u64> = nodes.iter().map(|n| n.id).collect();
    let edges: Vec<LEdge> = edges.iter().copied().filter(|e| e.from != e.to && ids.contains(&e.from) && ids.contains(&e.to)).collect();
    let opts = Options {
        node_gap: if opts.node_gap.is_finite() { opts.node_gap.clamp(0.0, 100.0) } else { 0.5 },
        layer_gap: if opts.layer_gap.is_finite() { opts.layer_gap.clamp(0.0, 100.0) } else { 0.75 },
        origin: if opts.origin.is_finite() { opts.origin } else { Point::new(1.0, 10.0) },
        ..*opts
    };
    if nodes.is_empty() {
        return HashMap::new();
    }
    if nodes.len() > MAX_NODES {
        return grid(&nodes, &opts);
    }
    match algo {
        Algo::Layered => layered::layout(&nodes, &edges, &opts),
        Algo::Tree => trees::tree(&nodes, &edges, &opts, false),
        Algo::CompactTree => trees::tree(&nodes, &edges, &opts, true),
        Algo::Radial => trees::radial(&nodes, &edges, &opts),
        Algo::Circular => trees::circular(&nodes, &opts),
        Algo::Force => trees::force(&nodes, &edges, &opts),
        Algo::MindMap => trees::mind_map(&nodes, &edges, &opts),
    }
}

/// A plain grid (also the fallback for huge graphs).
pub fn grid(nodes: &[LNode], opts: &Options) -> HashMap<u64, Point> {
    let cols = (nodes.len() as f64).sqrt().ceil().max(1.0) as usize;
    let cw = nodes.iter().map(|n| n.w).fold(0.0, f64::max) + opts.node_gap;
    let ch = nodes.iter().map(|n| n.h).fold(0.0, f64::max) + opts.node_gap;
    nodes
        .iter()
        .enumerate()
        .map(|(i, n)| (n.id, Point::new(opts.origin.x + (i % cols) as f64 * cw + cw / 2.0, opts.origin.y - (i / cols) as f64 * ch - ch / 2.0)))
        .collect()
}

/// Layout quality numbers.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Metrics {
    pub crossings: usize,
    pub total_length: f64,
    pub overlaps: usize,
}

fn seg_cross(a: Point, b: Point, c: Point, d: Point) -> bool {
    let o = |p: Point, q: Point, r: Point| (q.x - p.x) * (r.y - p.y) - (q.y - p.y) * (r.x - p.x);
    let (d1, d2, d3, d4) = (o(c, d, a), o(c, d, b), o(a, b, c), o(a, b, d));
    ((d1 > 1e-12 && d2 < -1e-12) || (d1 < -1e-12 && d2 > 1e-12)) && ((d3 > 1e-12 && d4 < -1e-12) || (d3 < -1e-12 && d4 > 1e-12))
}

/// Crossings of straight edges, total length and node overlaps.
pub fn metrics(nodes: &[LNode], edges: &[LEdge], pos: &HashMap<u64, Point>) -> Metrics {
    let mut m = Metrics::default();
    let seg: Vec<(u64, u64, Point, Point)> = edges.iter().filter_map(|e| Some((e.from, e.to, *pos.get(&e.from)?, *pos.get(&e.to)?))).collect();
    for (i, a) in seg.iter().enumerate() {
        m.total_length += (a.3 - a.2).hypot();
        for b in seg.iter().skip(i + 1) {
            let shares = a.0 == b.0 || a.0 == b.1 || a.1 == b.0 || a.1 == b.1;
            if !shares && seg_cross(a.2, a.3, b.2, b.3) {
                m.crossings += 1;
            }
        }
    }
    let rects: Vec<Rect> = nodes.iter().filter_map(|n| pos.get(&n.id).map(|p| Rect::from_center_size(*p, (n.w, n.h)))).collect();
    for (i, a) in rects.iter().enumerate() {
        for b in rects.iter().skip(i + 1) {
            let o = a.intersect(*b);
            if o.width() > 1e-6 && o.height() > 1e-6 {
                m.overlaps += 1;
            }
        }
    }
    m
}

#[cfg(test)]
mod tests;
