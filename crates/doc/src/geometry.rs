//! Shape geometry: geometry rows → paths, local → page transforms, connection points.
//!
//! Coordinates follow the shape sheet: y grows **up**, a shape's local origin is its bottom-left
//! corner, and `(PinX, PinY)` in the parent is where the local `(LocPinX, LocPinY)` sits.

use visiocraft_geom::kurbo::{Affine, Arc, BezPath, ParamCurveNearest as _, Point, Rect, Shape as _, Vec2};

use crate::shape::{RowKind, Shape, ShapeId, geom_cell};
use crate::{Document, Page, names};

fn finite(v: f64) -> f64 {
    if v.is_finite() { v } else { 0.0 }
}

/// The local → parent transform of one shape (connectors draw in parent coordinates).
fn own_transform(doc: &Document, shape: &Shape) -> Affine {
    if shape.kind.is_one_d() {
        return Affine::IDENTITY;
    }
    let n = |c: &str| finite(doc.num(shape, c));
    let (px, py, lx, ly, a) = (n(names::PIN_X), n(names::PIN_Y), n(names::LOC_PIN_X), n(names::LOC_PIN_Y), n(names::ANGLE));
    let fx = if doc.value(shape, names::FLIP_X).boolean() { -1.0 } else { 1.0 };
    let fy = if doc.value(shape, names::FLIP_Y).boolean() { -1.0 } else { 1.0 };
    Affine::translate((px, py)) * Affine::rotate(a) * Affine::scale_non_uniform(fx, fy) * Affine::translate((-lx, -ly))
}

/// The local → page transform (through parent groups, at most 64 deep).
pub fn transform(doc: &Document, page: &Page, shape: &Shape) -> Affine {
    let mut t = own_transform(doc, shape);
    let mut parent = shape.parent;
    let mut depth = 0;
    while let Some(p) = parent.and_then(|p| page.shape(p)) {
        depth += 1;
        if depth > 64 {
            break;
        }
        t = own_transform(doc, p) * t;
        parent = p.parent;
    }
    t
}

/// Circle through three points, if they aren't collinear.
fn circle3(a: Point, b: Point, c: Point) -> Option<(Point, f64)> {
    let d = 2.0 * (a.x * (b.y - c.y) + b.x * (c.y - a.y) + c.x * (a.y - b.y));
    if d.abs() < 1e-12 {
        return None;
    }
    let (a2, b2, c2) = (a.to_vec2().hypot2(), b.to_vec2().hypot2(), c.to_vec2().hypot2());
    let ux = (a2 * (b.y - c.y) + b2 * (c.y - a.y) + c2 * (a.y - b.y)) / d;
    let uy = (a2 * (c.x - b.x) + b2 * (a.x - c.x) + c2 * (b.x - a.x)) / d;
    let center = Point::new(ux, uy);
    Some((center, (a - center).hypot()))
}

/// Appends a circular arc from `from` through `mid` to `to`.
fn arc3(path: &mut BezPath, from: Point, mid: Point, to: Point) {
    let Some((c, r)) = circle3(from, mid, to) else {
        path.line_to(to);
        return;
    };
    let ang = |p: Point| (p.y - c.y).atan2(p.x - c.x);
    let (a0, am, a1) = (ang(from), ang(mid), ang(to));
    let tau = std::f64::consts::TAU;
    let norm = |x: f64| ((x % tau) + tau) % tau;
    // Counter-clockwise sweep from a0 to a1; if mid isn't on it, go clockwise.
    let ccw = norm(a1 - a0);
    let sweep = if norm(am - a0) <= ccw { ccw } else { ccw - tau };
    let arc = Arc { center: c, radii: Vec2::new(r, r), start_angle: a0, sweep_angle: sweep, x_rotation: 0.0 };
    for el in arc.append_iter(1e-3) {
        path.push(el);
    }
}

/// The shape's path in local coordinates (one sub-path per geometry section).
pub fn local_path(doc: &Document, shape: &Shape) -> BezPath {
    let mut path = BezPath::new();
    for (p, _, _, _) in local_sections(doc, shape) {
        path.extend(p.elements().iter().copied());
    }
    path
}

/// Each geometry section's path in local coordinates, with its `no_fill` and `no_line` flags and its shade.
pub fn local_sections(doc: &Document, shape: &Shape) -> Vec<(BezPath, bool, bool, u8)> {
    let w = finite(doc.num(shape, names::WIDTH));
    let h = finite(doc.num(shape, names::HEIGHT));
    let mut out = Vec::new();
    for (si, sec) in doc.geometry(shape).iter().enumerate().take(64) {
        let mut path = BezPath::new();
        let s = si + 1;
        let mut cur = Point::ZERO;
        let mut started = false;
        for (ri, kind) in sec.rows.iter().enumerate().take(4096) {
            let r = ri + 1;
            let v = |p: &str| finite(doc.num(shape, &geom_cell(s, p, r)));
            let (x, y) = (v("X"), v("Y"));
            match kind {
                RowKind::MoveTo => {
                    cur = Point::new(x, y);
                    path.move_to(cur);
                    started = true;
                }
                RowKind::RelMoveTo => {
                    cur = Point::new(x * w, y * h);
                    path.move_to(cur);
                    started = true;
                }
                RowKind::LineTo | RowKind::RelLineTo => {
                    let p = if *kind == RowKind::RelLineTo { Point::new(x * w, y * h) } else { Point::new(x, y) };
                    if !started {
                        path.move_to(cur);
                        started = true;
                    }
                    path.line_to(p);
                    cur = p;
                }
                RowKind::ArcTo => {
                    let to = Point::new(x, y);
                    if !started {
                        path.move_to(cur);
                        started = true;
                    }
                    let bow = v("A");
                    let chord = to - cur;
                    let len = chord.hypot();
                    if bow.abs() < 1e-9 || len < 1e-12 {
                        path.line_to(to);
                    } else {
                        // Positive bow bulges to the left of the travel direction.
                        let normal = Vec2::new(-chord.y, chord.x) / len;
                        let mid = cur.midpoint(to) + normal * bow;
                        arc3(&mut path, cur, mid, to);
                    }
                    cur = to;
                }
                RowKind::EllipticalArcTo => {
                    let to = Point::new(x, y);
                    if !started {
                        path.move_to(cur);
                        started = true;
                    }
                    let ctrl = Point::new(v("A"), v("B"));
                    let (angle, ratio) = (v("C"), v("D"));
                    let ratio = if ratio.abs() < 1e-9 { 1.0 } else { ratio };
                    // Map the ellipse to a circle, take the 3-point arc there, map back.
                    let to_circle = Affine::scale_non_uniform(1.0, 1.0 / ratio) * Affine::rotate(-angle);
                    let back = to_circle.inverse();
                    let mut sub = BezPath::new();
                    sub.move_to(to_circle * cur);
                    arc3(&mut sub, to_circle * cur, to_circle * ctrl, to_circle * to);
                    for el in (back * sub).elements().iter().skip(1) {
                        path.push(*el);
                    }
                    cur = to;
                }
                RowKind::Ellipse => {
                    let c = Point::new(x, y);
                    let u = Point::new(v("A"), v("B")) - c;
                    let vv = Point::new(v("C"), v("D")) - c;
                    let map = Affine::new([u.x, u.y, vv.x, vv.y, c.x, c.y]);
                    let circle = visiocraft_geom::kurbo::Circle::new(Point::ZERO, 1.0).to_path(1e-4);
                    path.extend((map * circle).elements().iter().copied());
                    started = false;
                }
                RowKind::RelCubBezTo => {
                    if !started {
                        path.move_to(cur);
                        started = true;
                    }
                    let p = Point::new(x * w, y * h);
                    path.curve_to(Point::new(v("A") * w, v("B") * h), Point::new(v("C") * w, v("D") * h), p);
                    cur = p;
                }
            }
        }
        out.push((path, sec.no_fill, sec.no_line, sec.shade));
    }
    out
}

/// The shape's path in page coordinates.
pub fn page_path(doc: &Document, page: &Page, shape: &Shape) -> BezPath {
    transform(doc, page, shape) * local_path(doc, shape)
}

/// The shape's axis-aligned bounds on the page: its geometry's, or its box when it has none.
pub fn shape_bounds(doc: &Document, page: &Page, shape: &Shape) -> Rect {
    let t = transform(doc, page, shape);
    if shape.kind.is_one_d() {
        let p = local_path(doc, shape);
        let b = p.bounding_box();
        if b.is_finite() && p.elements().len() > 1 {
            return b;
        }
        let n = |c: &str| finite(doc.num(shape, c));
        return Rect::from_points((n(names::BEGIN_X), n(names::BEGIN_Y)), (n(names::END_X), n(names::END_Y)));
    }
    let w = finite(doc.num(shape, names::WIDTH));
    let h = finite(doc.num(shape, names::HEIGHT));
    (t * Rect::new(0.0, 0.0, w, h).to_path(1e-3)).bounding_box()
}

/// Connection points in page coordinates (`Connections.X{i}`, `Connections.Y{i}`).
pub fn connection_points(doc: &Document, page: &Page, shape: &Shape) -> Vec<Point> {
    let t = transform(doc, page, shape);
    (1..=doc.connection_count(shape).min(256))
        .map(|i| {
            let x = finite(doc.num(shape, &format!("{}X{i}", names::CONNECTION_PREFIX)));
            let y = finite(doc.num(shape, &format!("{}Y{i}", names::CONNECTION_PREFIX)));
            t * Point::new(x, y)
        })
        .collect()
}

/// Control handles in page coordinates (`Controls.X{i}`, `Controls.Y{i}`).
pub fn control_points(doc: &Document, page: &Page, shape: &Shape) -> Vec<Point> {
    let t = transform(doc, page, shape);
    (1..=doc.control_count(shape).min(64))
        .map(|i| {
            let x = finite(doc.num(shape, &format!("{}X{i}", names::CONTROL_PREFIX)));
            let y = finite(doc.num(shape, &format!("{}Y{i}", names::CONTROL_PREFIX)));
            t * Point::new(x, y)
        })
        .collect()
}

/// Distance from `p` to a path's outline (curves flattened).
pub fn distance_to_path(path: &BezPath, p: Point) -> f64 {
    use visiocraft_geom::kurbo::{Line, PathEl};
    let mut best = f64::INFINITY;
    let mut last: Option<Point> = None;
    let mut start: Option<Point> = None;
    visiocraft_geom::kurbo::flatten(path, 0.01, |el| match el {
        PathEl::MoveTo(a) => {
            last = Some(a);
            start = Some(a);
        }
        PathEl::LineTo(b) => {
            if let Some(a) = last {
                best = best.min(Line::new(a, b).nearest(p, 1e-6).distance_sq.sqrt());
            }
            last = Some(b);
        }
        PathEl::ClosePath => {
            if let (Some(a), Some(b)) = (last, start) {
                best = best.min(Line::new(a, b).nearest(p, 1e-6).distance_sq.sqrt());
            }
        }
        _ => {}
    });
    best
}

/// Ids of shapes under the point (topmost first): 2-D shapes by their bounds, connectors and
/// lines by their path (within 0.06 in), so a long connector doesn't steal clicks.
pub fn hit_test(doc: &Document, page: &Page, p: Point) -> Vec<ShapeId> {
    let mut hits: Vec<ShapeId> = page
        .paint_order()
        .into_iter()
        .filter(|id| {
            page.shape(*id).is_some_and(|s| {
                let b = shape_bounds(doc, page, s);
                if s.kind.is_one_d() {
                    return b.inflate(0.08, 0.08).contains(p) && distance_to_path(&page_path(doc, page, s), p) < 0.06;
                }
                b.inflate(0.02, 0.02).contains(p)
            })
        })
        .collect();
    hits.reverse();
    hits
}
