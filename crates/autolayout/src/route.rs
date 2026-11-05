//! Connector routing: orthogonal around obstacles (A* on a sparse grid, bend penalty), straight
//! and curved.

use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap};

use serde::{Deserialize, Serialize};

use crate::{Point, Rect};

/// Which side of its shape a port leaves from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Side {
    Top,
    Right,
    Bottom,
    Left,
    /// Decide from the other end's position.
    Any,
}

impl Side {
    fn dir(self) -> (f64, f64) {
        match self {
            Side::Top => (0.0, 1.0),
            Side::Right => (1.0, 0.0),
            Side::Bottom => (0.0, -1.0),
            Side::Left => (-1.0, 0.0),
            Side::Any => (0.0, 0.0),
        }
    }
    /// The side of `r` nearest to `p`.
    pub fn nearest(r: Rect, p: Point) -> Side {
        let d = [
            (Side::Top, (r.y1 - p.y).abs()),
            (Side::Right, (r.x1 - p.x).abs()),
            (Side::Bottom, (p.y - r.y0).abs()),
            (Side::Left, (p.x - r.x0).abs()),
        ];
        d.iter().min_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(Ordering::Equal)).map(|x| x.0).unwrap_or(Side::Any)
    }
}

/// One end of a route.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Port {
    pub point: Point,
    pub side: Side,
}

/// How a connector is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RouteStyle {
    #[default]
    Orthogonal,
    Straight,
    Curved,
}

impl RouteStyle {
    /// From the `ShapeRouteStyle` cell (1 orthogonal, 2 straight, 3 curved).
    pub fn from_cell(v: f64) -> RouteStyle {
        match v.round() as i64 {
            2 => RouteStyle::Straight,
            3 => RouteStyle::Curved,
            _ => RouteStyle::Orthogonal,
        }
    }
    pub fn cell(self) -> f64 {
        match self {
            RouteStyle::Orthogonal => 1.0,
            RouteStyle::Straight => 2.0,
            RouteStyle::Curved => 3.0,
        }
    }
}

/// Clearance kept around obstacles.
pub const MARGIN: f64 = 0.15;
const BEND: f64 = 0.4;
const MAX_OBSTACLES: usize = 160;

fn inside(r: &Rect, p: Point) -> bool {
    p.x > r.x0 + 1e-9 && p.x < r.x1 - 1e-9 && p.y > r.y0 + 1e-9 && p.y < r.y1 - 1e-9
}

fn blocks(r: &Rect, a: Point, b: Point) -> bool {
    if (a.y - b.y).abs() < 1e-12 {
        let (x0, x1) = (a.x.min(b.x), a.x.max(b.x));
        a.y > r.y0 + 1e-9 && a.y < r.y1 - 1e-9 && x1.min(r.x1) - x0.max(r.x0) > 1e-9
    } else {
        let (y0, y1) = (a.y.min(b.y), a.y.max(b.y));
        a.x > r.x0 + 1e-9 && a.x < r.x1 - 1e-9 && y1.min(r.y1) - y0.max(r.y0) > 1e-9
    }
}

fn pick_side(p: Port, other: Point) -> Side {
    if p.side != Side::Any {
        return p.side;
    }
    let (dx, dy) = (other.x - p.point.x, other.y - p.point.y);
    if dx.abs() >= dy.abs() {
        if dx >= 0.0 { Side::Right } else { Side::Left }
    } else if dy >= 0.0 {
        Side::Top
    } else {
        Side::Bottom
    }
}

fn simplify(pts: Vec<Point>) -> Vec<Point> {
    let mut out: Vec<Point> = Vec::with_capacity(pts.len());
    for p in pts {
        if out.last().is_some_and(|l| (*l - p).hypot() < 1e-9) {
            continue;
        }
        if out.len() >= 2 {
            let (a, b) = (out[out.len() - 2], out[out.len() - 1]);
            let collinear = ((a.x - b.x).abs() < 1e-9 && (b.x - p.x).abs() < 1e-9) || ((a.y - b.y).abs() < 1e-9 && (b.y - p.y).abs() < 1e-9);
            if collinear {
                out.pop();
            }
        }
        out.push(p);
    }
    out
}

/// A fallback route with at most two bends.
fn elbow(a: Point, a_side: Side, b: Point) -> Vec<Point> {
    if matches!(a_side, Side::Top | Side::Bottom) {
        let my = (a.y + b.y) / 2.0;
        vec![a, Point::new(a.x, my), Point::new(b.x, my), b]
    } else {
        let mx = (a.x + b.x) / 2.0;
        vec![a, Point::new(mx, a.y), Point::new(mx, b.y), b]
    }
}

#[derive(PartialEq)]
struct St {
    f: f64,
    g: f64,
    node: usize,
    dir: u8,
}
impl Eq for St {}
impl Ord for St {
    fn cmp(&self, o: &Self) -> Ordering {
        o.f.partial_cmp(&self.f).unwrap_or(Ordering::Equal).then(o.node.cmp(&self.node))
    }
}
impl PartialOrd for St {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

fn orthogonal(from: Port, to: Port, obstacles: &[Rect]) -> Vec<Point> {
    let fs = pick_side(from, to.point);
    let ts = pick_side(to, from.point);
    let (fd, td) = (fs.dir(), ts.dir());
    let a = Point::new(from.point.x + fd.0 * MARGIN, from.point.y + fd.1 * MARGIN);
    let b = Point::new(to.point.x + td.0 * MARGIN, to.point.y + td.1 * MARGIN);
    // Nearby obstacles only.
    let area = Rect::from_points(a, b).inflate(3.0, 3.0);
    let mut obs: Vec<Rect> = obstacles
        .iter()
        .filter(|r| r.is_finite() && r.width() >= 0.0 && r.height() >= 0.0)
        .map(|r| r.inflate(MARGIN - 1e-6, MARGIN - 1e-6))
        .filter(|r| r.intersect(area).area() > 0.0 && !inside(r, a) && !inside(r, b))
        .collect();
    if obs.len() > MAX_OBSTACLES {
        let c = area.center();
        obs.sort_by(|p, q| (p.center() - c).hypot2().partial_cmp(&(q.center() - c).hypot2()).unwrap_or(Ordering::Equal));
        obs.truncate(MAX_OBSTACLES);
    }
    let mut xs = vec![a.x, b.x, (a.x + b.x) / 2.0];
    let mut ys = vec![a.y, b.y, (a.y + b.y) / 2.0];
    for r in &obs {
        xs.extend([r.x0, r.x1]);
        ys.extend([r.y0, r.y1]);
    }
    let sort = |v: &mut Vec<f64>| {
        v.sort_by(|p, q| p.partial_cmp(q).unwrap_or(Ordering::Equal));
        v.dedup_by(|p, q| (*p - *q).abs() < 1e-9);
    };
    sort(&mut xs);
    sort(&mut ys);
    let (nx, ny) = (xs.len(), ys.len());
    let at = |i: usize| Point::new(xs.get(i % nx).copied().unwrap_or(0.0), ys.get(i / nx).copied().unwrap_or(0.0));
    let find = |v: &[f64], x: f64| v.iter().position(|q| (q - x).abs() < 1e-9);
    let (Some(ax), Some(ay), Some(bx), Some(by)) = (find(&xs, a.x), find(&ys, a.y), find(&xs, b.x), find(&ys, b.y)) else {
        return elbow(from.point, fs, to.point);
    };
    let start = ay * nx + ax;
    let goal = by * nx + bx;
    let free = |p: Point| !obs.iter().any(|r| inside(r, p));
    let h = |i: usize| {
        let p = at(i);
        (p.x - b.x).abs() + (p.y - b.y).abs()
    };
    // Directions: 0 +x, 1 -x, 2 +y, 3 -y; 4 = start.
    let start_dir = match fs {
        Side::Right => 0,
        Side::Left => 1,
        Side::Top => 2,
        Side::Bottom => 3,
        Side::Any => 4,
    };
    let mut best: HashMap<(usize, u8), f64> = HashMap::new();
    let mut prev: HashMap<(usize, u8), (usize, u8)> = HashMap::new();
    let mut heap = BinaryHeap::new();
    heap.push(St { f: h(start), g: 0.0, node: start, dir: start_dir });
    best.insert((start, start_dir), 0.0);
    let mut end: Option<(usize, u8)> = None;
    let mut pops = 0usize;
    while let Some(St { g, node, dir, .. }) = heap.pop() {
        pops += 1;
        if pops > 200_000 {
            break;
        }
        if node == goal {
            end = Some((node, dir));
            break;
        }
        if best.get(&(node, dir)).is_some_and(|b| *b < g - 1e-12) {
            continue;
        }
        let (ix, iy) = (node % nx, node / nx);
        let p = at(node);
        let nbrs = [
            (ix + 1 < nx).then(|| (node + 1, 0u8)),
            (ix > 0).then(|| (node - 1, 1u8)),
            (iy + 1 < ny).then(|| (node + nx, 2u8)),
            (iy > 0).then(|| (node - nx, 3u8)),
        ];
        for (m, d) in nbrs.into_iter().flatten() {
            let q = at(m);
            if !free(q) && m != goal || obs.iter().any(|r| blocks(r, p, q)) {
                continue;
            }
            // No immediate U-turns back into the start direction.
            let bend = if dir == 4 || dir == d { 0.0 } else { BEND };
            let ng = g + (q - p).hypot() + bend;
            if best.get(&(m, d)).is_none_or(|b| ng < *b - 1e-12) {
                best.insert((m, d), ng);
                prev.insert((m, d), (node, dir));
                heap.push(St { f: ng + h(m), g: ng, node: m, dir: d });
            }
        }
    }
    let Some(mut cur) = end else { return elbow(from.point, fs, to.point) };
    let mut pts = vec![at(cur.0)];
    let mut guard = 0;
    while let Some(p) = prev.get(&cur) {
        guard += 1;
        if guard > nx * ny * 4 + 8 {
            break;
        }
        pts.push(at(p.0));
        cur = *p;
    }
    pts.reverse();
    let mut full = vec![from.point];
    full.extend(pts);
    full.push(to.point);
    simplify(full)
}

/// Routes a connector between two ports avoiding `obstacles` (shape bounds, including the two
/// ends' shapes: the route leaves them through their sides).
pub fn route(from: Port, to: Port, obstacles: &[Rect], style: RouteStyle) -> Vec<Point> {
    if !from.point.is_finite() || !to.point.is_finite() {
        return vec![];
    }
    match style {
        RouteStyle::Straight => vec![from.point, to.point],
        RouteStyle::Curved => {
            let fs = pick_side(from, to.point).dir();
            let ts = pick_side(to, from.point).dir();
            let k = ((to.point - from.point).hypot() * 0.4).max(0.2);
            vec![
                from.point,
                Point::new(from.point.x + fs.0 * k, from.point.y + fs.1 * k),
                Point::new(to.point.x + ts.0 * k, to.point.y + ts.1 * k),
                to.point,
            ]
        }
        RouteStyle::Orthogonal => orthogonal(from, to, obstacles),
    }
}
