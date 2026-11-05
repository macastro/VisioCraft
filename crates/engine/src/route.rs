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

fn end_port(doc: &Document, page: &Page, glue: Option<Glue>, free: Point, toward: Point) -> Port {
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
    cands
        .iter()
        .min_by(|a, b| {
            let pa = (a.0 - toward).hypot() + if facing(a.1) { 0.0 } else { 100.0 };
            let pb = (b.0 - toward).hypot() + if facing(b.1) { 0.0 } else { 100.0 };
            pa.partial_cmp(&pb).unwrap_or(std::cmp::Ordering::Equal)
        })
        .map(|(p, s)| Port { point: *p, side: *s })
        .unwrap_or(Port { point: c, side: Side::Any })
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
    let a = end_port(doc, page, c.begin_glue, free_a, ref_b);
    let b = end_port(doc, page, c.end_glue, free_b, ref_a);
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
    let section = GeomSection { rows, no_fill: true, no_line: false };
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
