//! Connector geometry: where a glued end attaches (static point or dynamic glue) and the routed
//! path between the ends, written as the connector's geometry cells.

use visiocraft_autolayout::{Port, RouteStyle, Side, route};
use visiocraft_collab::Op;
use visiocraft_doc::kurbo::{Point, Rect};
use visiocraft_doc::{
    Cell, CellValue, Document, GeomSection, Glue, Page, RowKind, ShapeId, ShapeKind, connection_points, geom_cell, names, shape_bounds,
};

/// Candidate attachment points of a shape: its connection points, or its side midpoints.
fn candidates(doc: &Document, page: &Page, id: ShapeId) -> Vec<(Point, Side)> {
    let Some(s) = page.shape(id) else { return vec![] };
    let b = shape_bounds(doc, page, s);
    let pts = connection_points(doc, page, s);
    if pts.is_empty() {
        let c = b.center();
        return vec![
            (Point::new(c.x, b.y1), Side::Top),
            (Point::new(b.x1, c.y), Side::Right),
            (Point::new(c.x, b.y0), Side::Bottom),
            (Point::new(b.x0, c.y), Side::Left),
        ];
    }
    pts.into_iter().map(|p| (p, Side::nearest(b, p))).collect()
}

/// The reference point of an end (to aim the other end at).
fn reference(doc: &Document, page: &Page, glue: Option<Glue>, free: Point) -> Point {
    match glue.and_then(|g| page.shape(g.shape).map(|s| (g, s))) {
        Some((g, s)) => match g.point {
            Some(i) => connection_points(doc, page, s).get(i).copied().unwrap_or_else(|| shape_bounds(doc, page, s).center()),
            None => shape_bounds(doc, page, s).center(),
        },
        None => free,
    }
}

/// Points where other connectors already attach to `shape`, and whether they leave from there.
fn used_ports(doc: &Document, page: &Page, shape: ShapeId, except: ShapeId) -> Vec<(Point, bool)> {
    let mut out = Vec::new();
    for (id, c) in page.shapes.iter() {
        if *id == except || !c.kind.is_one_d() {
            continue;
        }
        if c.begin_glue.is_some_and(|g| g.shape == shape) {
            out.push((Point::new(doc.num(c, names::BEGIN_X), doc.num(c, names::BEGIN_Y)), true));
        }
        if c.end_glue.is_some_and(|g| g.shape == shape) {
            out.push((Point::new(doc.num(c, names::END_X), doc.num(c, names::END_Y)), false));
        }
    }
    out
}

fn end_port(doc: &Document, page: &Page, glue: Option<Glue>, free: Point, toward: Point, me: ShapeId) -> Port {
    let Some(g) = glue.filter(|g| page.shape(g.shape).is_some()) else { return Port { point: free, side: Side::Any } };
    let cands = candidates(doc, page, g.shape);
    if let (Some(i), Some(s)) = (g.point, page.shape(g.shape))
        && let Some(c) = connection_points(doc, page, s).get(i).copied()
    {
        return Port { point: c, side: Side::nearest(shape_bounds(doc, page, s), c) };
    }
    // Dynamic glue: the candidate facing the other end, nearest to it.
    let b = page.shape(g.shape).map(|s| shape_bounds(doc, page, s)).unwrap_or(Rect::ZERO);
    let c = b.center();
    let d = toward - c;
    let facing = |side: Side| match side {
        Side::Top => d.y > d.x.abs() * 0.5,
        Side::Bottom => -d.y > d.x.abs() * 0.5,
        Side::Right => d.x > d.y.abs() * 0.5,
        Side::Left => -d.x > d.y.abs() * 0.5,
        Side::Any => true,
    };
    let used = used_ports(doc, page, g.shape, me);
    let busy = |p: Point| if used.iter().any(|(u, _)| (*u - p).hypot() < 1e-6) { 1.5 } else { 0.0 };
    cands
        .iter()
        .min_by(|a, b| {
            let pa = (a.0 - toward).hypot() + if facing(a.1) { 0.0 } else { 100.0 } + busy(a.0);
            let pb = (b.0 - toward).hypot() + if facing(b.1) { 0.0 } else { 100.0 } + busy(b.0);
            pa.partial_cmp(&pb).unwrap_or(std::cmp::Ordering::Equal)
        })
        .map(|(p, s)| Port { point: *p, side: *s })
        .unwrap_or(Port { point: c, side: Side::Any })
}

/// Both ends dynamically glued: the pair of ports with the shortest, straightest route — facing,
/// opposite sides first (so a tree connects bottom → top), spread over free ports.
fn pair(doc: &Document, page: &Page, a: Option<Glue>, b: Option<Glue>, me: ShapeId) -> Option<(Port, Port)> {
    let (a, b) = (a?, b?);
    if a.point.is_some() || b.point.is_some() || a.shape == b.shape {
        return None;
    }
    let (mut ca, mut cb) = (candidates(doc, page, a.shape), candidates(doc, page, b.shape));
    // The branches of a mind map leave and arrive by the sides, unless one topic is over the other.
    if page.shape(me).is_some_and(|c| c.master.as_deref() == Some("mind.branch")) {
        let bounds = |id| page.shape(id).map(|s| shape_bounds(doc, page, s));
        let apart = bounds(a.shape).zip(bounds(b.shape)).is_some_and(|(x, y)| x.x1 < y.x0 || y.x1 < x.x0);
        for c in [&mut ca, &mut cb] {
            if apart && c.iter().any(|(_, s)| matches!(s, Side::Left | Side::Right)) {
                c.retain(|(_, s)| matches!(s, Side::Left | Side::Right));
            }
        }
    }
    let ua = used_ports(doc, page, a.shape, me);
    let ub = used_ports(doc, page, b.shape, me);
    // Fan-out from one port (a tree) is normal; leaving where another arrives is not.
    let busy = |u: &[(Point, bool)], p: Point, leaving: bool| {
        u.iter()
            .filter(|(q, _)| (*q - p).hypot() < 1e-6)
            .map(|(_, l)| if *l == leaving { if leaving { 0.0 } else { 0.3 } } else { 1.2 })
            .fold(0.0, f64::max)
    };
    let normal = |s: Side| match s {
        Side::Top => (0.0, 1.0),
        Side::Right => (1.0, 0.0),
        Side::Bottom => (0.0, -1.0),
        Side::Left => (-1.0, 0.0),
        Side::Any => (0.0, 0.0),
    };
    // Flow direction (top to bottom, then left to right): when one shape is clearly below the
    // other, vertical sides are preferred; side by side, horizontal ones.
    let (ra, rb) = (page.shape(a.shape).map(|s| shape_bounds(doc, page, s))?, page.shape(b.shape).map(|s| shape_bounds(doc, page, s))?);
    let vgap = (ra.y0 - rb.y1).max(rb.y0 - ra.y1);
    let hgap = (ra.x0 - rb.x1).max(rb.x0 - ra.x1);
    let prefer_vertical = vgap > 0.1 && vgap >= hgap * 0.5;
    let mut best: Option<(f64, Port, Port)> = None;
    for (pa, sa) in &ca {
        for (pb, sb) in &cb {
            let d = *pb - *pa;
            let (na, nb) = (normal(*sa), normal(*sb));
            let faces_a = na.0 * d.x + na.1 * d.y > 1e-9;
            let faces_b = -(nb.0 * d.x + nb.1 * d.y) > 1e-9;
            let opposite = (na.0 + nb.0).abs() < 1e-9 && (na.1 + nb.1).abs() < 1e-9;
            let aligned = if opposite { if na.0 != 0.0 { d.y.abs() } else { d.x.abs() } } else { 0.0 };
            let mut score = d.x.abs() + d.y.abs();
            score += if faces_a { 0.0 } else { 3.0 } + if faces_b { 0.0 } else { 3.0 };
            score += if opposite { aligned.min(0.6) * 0.5 } else { 1.2 };
            score += busy(&ua, *pa, true) + busy(&ub, *pb, false);
            let vertical_pair = matches!(sa, Side::Top | Side::Bottom) && matches!(sb, Side::Top | Side::Bottom);
            let horizontal_pair = matches!(sa, Side::Left | Side::Right) && matches!(sb, Side::Left | Side::Right);
            if (prefer_vertical && horizontal_pair) || (!prefer_vertical && hgap > 0.1 && vertical_pair) {
                score += 1.5;
            }
            if best.as_ref().is_none_or(|(s, _, _)| score < *s - 1e-9) {
                best = Some((score, Port { point: *pa, side: *sa }, Port { point: *pb, side: *sb }));
            }
        }
    }
    best.map(|(_, x, y)| (x, y))
}

/// Obstacles: the bounds of top-level 2-D shapes (not containers, frames or text).
fn obstacles(doc: &Document, page: &Page) -> Vec<Rect> {
    page.shapes
        .values()
        .filter(|s| {
            s.parent.is_none() && !matches!(s.kind, ShapeKind::Connector | ShapeKind::Container | ShapeKind::Frame | ShapeKind::Text | ShapeKind::Ink)
        })
        .map(|s| shape_bounds(doc, page, s))
        .filter(|r| r.is_finite())
        .collect()
}

/// The operations that bring a connector's ends and path up to date (empty if already so).
pub fn reroute(doc: &Document, page_id: u32, id: ShapeId) -> Vec<Op> {
    let Some(page) = doc.page(page_id) else { return vec![] };
    let Some(c) = page.shape(id) else { return vec![] };
    if !c.kind.is_one_d() {
        return vec![];
    }
    let n = |name: &str| {
        let v = doc.num(c, name);
        if v.is_finite() { v } else { 0.0 }
    };
    let free_a = Point::new(n(names::BEGIN_X), n(names::BEGIN_Y));
    let free_b = Point::new(n(names::END_X), n(names::END_Y));
    let ref_a = reference(doc, page, c.begin_glue, free_a);
    let ref_b = reference(doc, page, c.end_glue, free_b);
    let (a, b) = match pair(doc, page, c.begin_glue, c.end_glue, id) {
        Some(p) => p,
        None => (end_port(doc, page, c.begin_glue, free_a, ref_b, id), end_port(doc, page, c.end_glue, free_b, ref_a, id)),
    };
    let style = RouteStyle::from_cell(doc.num(c, names::ROUTE_STYLE));
    let obs = if style == RouteStyle::Orthogonal { obstacles(doc, page) } else { vec![] };
    let pts = route(a, b, &obs, style);
    if pts.len() < 2 {
        return vec![];
    }
    let mut rows = vec![RowKind::MoveTo];
    let mut cells: Vec<(String, f64)> = vec![
        (names::BEGIN_X.into(), a.point.x),
        (names::BEGIN_Y.into(), a.point.y),
        (names::END_X.into(), b.point.x),
        (names::END_Y.into(), b.point.y),
        (names::WIDTH.into(), 1.0),
        (names::HEIGHT.into(), 1.0),
    ];
    let first = pts.first().copied().unwrap_or(a.point);
    cells.push((geom_cell(1, "X", 1), first.x));
    cells.push((geom_cell(1, "Y", 1), first.y));
    if style == RouteStyle::Curved && pts.len() == 4 {
        rows.push(RowKind::RelCubBezTo);
        let (c1, c2, e) = (pts[1], pts[2], pts[3]);
        for (p, v) in [("X", e.x), ("Y", e.y), ("A", c1.x), ("B", c1.y), ("C", c2.x), ("D", c2.y)] {
            cells.push((geom_cell(1, p, 2), v));
        }
    } else {
        for (i, p) in pts.iter().enumerate().skip(1) {
            rows.push(RowKind::LineTo);
            cells.push((geom_cell(1, "X", i + 1), p.x));
            cells.push((geom_cell(1, "Y", i + 1), p.y));
        }
    }
    let mut ops = Vec::new();
    let section = GeomSection { rows, no_fill: true, no_line: false, shade: 0 };
    if c.geometry.as_deref() != Some(std::slice::from_ref(&section)) {
        let mut s = c.clone();
        s.geometry = Some(vec![section]);
        s.computed.clear();
        // Old row cells beyond the new path are cleared below.
        ops.push(Op::SetShape { page: page_id, shape: Box::new(s) });
    }
    let mut changes: Vec<(String, Option<Cell>)> = Vec::new();
    for (name, v) in &cells {
        let same = matches!(c.cells.get(name), Some(Cell { formula: None, value: CellValue::Num(x), .. }) if (x - v).abs() < 1e-9);
        if !same {
            changes.push((name.clone(), Some(Cell::value(*v))));
        }
    }
    for name in c.cells.keys() {
        if name.starts_with("Geometry") && !cells.iter().any(|(n, _)| n == name) {
            changes.push((name.clone(), None));
        }
    }
    if !changes.is_empty() {
        ops.push(Op::SetCells { page: page_id, id, cells: changes });
    }
    ops
}
