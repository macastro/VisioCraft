//! VisioCraft path operations (L2): arrowheads, dash patterns and line jumps.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

use visiocraft_geom::kurbo::{BezPath, Circle, PathEl, Point, Shape, Vec2};

/// An arrowhead: its outline and whether it is filled.
pub struct Arrow {
    pub path: BezPath,
    pub filled: bool,
}

/// The arrowhead `kind` (the `BeginArrow`/`EndArrow` index) at `tip`, pointing along `dir`
/// (from the line towards the tip), sized for line weight `w` (inches).
///
/// 0 none, 1 filled triangle, 2 open V, 3 hollow triangle (generalization), 4 open half (message),
/// 5 filled circle, 6 hollow diamond, 7 filled diamond, 10 "one" bar, 11 "many" crow's foot.
pub fn arrow(kind: u32, tip: Point, dir: Vec2, w: f64) -> Option<Arrow> {
    let len = dir.hypot();
    if kind == 0 || len < 1e-12 || !tip.is_finite() {
        return None;
    }
    let d = dir / len;
    let n = Vec2::new(-d.y, d.x);
    let size = (0.09 + w * 3.0).min(0.6);
    let back = |k: f64| tip - d * size * k;
    let mut p = BezPath::new();
    let filled = match kind {
        1 | 3 => {
            p.move_to(tip);
            p.line_to(back(1.0) + n * size * 0.45);
            p.line_to(back(1.0) - n * size * 0.45);
            p.close_path();
            kind == 1
        }
        2 => {
            p.move_to(back(1.0) + n * size * 0.45);
            p.line_to(tip);
            p.line_to(back(1.0) - n * size * 0.45);
            false
        }
        4 => {
            p.move_to(back(1.0) + n * size * 0.45);
            p.line_to(tip);
            false
        }
        5 => {
            p = Circle::new(back(0.4), size * 0.4).to_path(1e-3);
            true
        }
        6 | 7 => {
            p.move_to(tip);
            p.line_to(back(0.6) + n * size * 0.35);
            p.line_to(back(1.2));
            p.line_to(back(0.6) - n * size * 0.35);
            p.close_path();
            kind == 7
        }
        10 => {
            p.move_to(back(0.6) + n * size * 0.5);
            p.line_to(back(0.6) - n * size * 0.5);
            false
        }
        11 => {
            p.move_to(tip + n * size * 0.5);
            p.line_to(back(1.0));
            p.line_to(tip - n * size * 0.5);
            p.move_to(tip);
            p.line_to(back(1.0));
            false
        }
        _ => {
            p.move_to(tip);
            p.line_to(back(1.0) + n * size * 0.45);
            p.line_to(back(1.0) - n * size * 0.45);
            p.close_path();
            true
        }
    };
    Some(Arrow { path: p, filled })
}

/// Dash lengths (as multiples of the line weight, min 1/72 in) for a `LinePattern` index.
pub fn dashes(pattern: u32, weight: f64) -> Vec<f64> {
    let u = weight.max(1.0 / 72.0);
    match pattern {
        2 => vec![6.0 * u, 3.0 * u],
        3 => vec![1.0 * u, 2.0 * u],
        4 => vec![6.0 * u, 2.5 * u, 1.0 * u, 2.5 * u],
        5 => vec![6.0 * u, 2.0 * u, 1.0 * u, 2.0 * u, 1.0 * u, 2.0 * u],
        6 => vec![12.0 * u, 4.0 * u],
        _ => vec![],
    }
}

/// The polyline of a path made of lines (curves are approximated).
pub fn polyline(path: &BezPath) -> Vec<Point> {
    let mut out = Vec::new();
    visiocraft_geom::kurbo::flatten(path, 0.01, |el| match el {
        PathEl::MoveTo(p) | PathEl::LineTo(p) => out.push(p),
        _ => {}
    });
    out
}

/// The point halfway along a polyline and the direction there.
pub fn midpoint(pts: &[Point]) -> Option<(Point, Vec2)> {
    let total: f64 = pts.windows(2).map(|w| (w[1] - w[0]).hypot()).sum();
    if total <= 0.0 {
        return pts.first().map(|p| (*p, Vec2::new(1.0, 0.0)));
    }
    let mut left = total / 2.0;
    for w in pts.windows(2) {
        let l = (w[1] - w[0]).hypot();
        if l >= left && l > 0.0 {
            return Some((w[0].lerp(w[1], left / l), w[1] - w[0]));
        }
        left -= l;
    }
    None
}

/// A polyline with arc "jumps" where its horizontal segments cross the vertical segments of
/// `others` (connectors drawn before it), the way diagram tools show crossings.
pub fn with_jumps(pts: &[Point], others: &[Vec<Point>], radius: f64) -> BezPath {
    let mut p = BezPath::new();
    let Some(first) = pts.first() else { return p };
    p.move_to(*first);
    let verticals: Vec<(f64, f64, f64)> = others
        .iter()
        .flat_map(|o| o.windows(2).filter(|w| (w[0].x - w[1].x).abs() < 1e-9).map(|w| (w[0].x, w[0].y.min(w[1].y), w[0].y.max(w[1].y))))
        .collect();
    for w in pts.windows(2) {
        let (a, b) = (w[0], w[1]);
        if (a.y - b.y).abs() < 1e-9 && !verticals.is_empty() {
            let dir = if b.x >= a.x { 1.0 } else { -1.0 };
            let mut xs: Vec<f64> = verticals
                .iter()
                .filter(|(x, y0, y1)| a.y > *y0 + 1e-6 && a.y < *y1 - 1e-6 && (*x - a.x) * dir > radius * 1.5 && (b.x - *x) * dir > radius * 1.5)
                .map(|(x, _, _)| *x)
                .collect();
            xs.sort_by(|u, v| ((u - a.x) * dir).partial_cmp(&((v - a.x) * dir)).unwrap_or(std::cmp::Ordering::Equal));
            xs.dedup_by(|u, v| (*u - *v).abs() < radius * 2.0);
            for x in xs {
                p.line_to(Point::new(x - radius * dir, a.y));
                // A half circle above the line.
                let c = Point::new(x, a.y);
                let s = Point::new(x - radius * dir, a.y);
                let e = Point::new(x + radius * dir, a.y);
                let k = 0.5523 * radius;
                p.curve_to(Point::new(s.x, s.y + k), Point::new(c.x - k * dir, c.y + radius), Point::new(c.x, c.y + radius));
                p.curve_to(Point::new(c.x + k * dir, c.y + radius), Point::new(e.x, e.y + k), e);
            }
        }
        p.line_to(b);
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrows_dashes_jumps() {
        for k in [1, 2, 3, 4, 5, 6, 7, 10, 11, 99] {
            assert!(arrow(k, Point::new(1.0, 1.0), Vec2::new(1.0, 0.0), 0.01).is_some(), "{k}");
        }
        assert!(arrow(0, Point::ZERO, Vec2::new(1.0, 0.0), 0.01).is_none());
        assert!(arrow(1, Point::ZERO, Vec2::ZERO, 0.01).is_none());
        assert_eq!(dashes(1, 0.01), Vec::<f64>::new());
        assert_eq!(dashes(2, 0.01).len(), 2);
        let line = vec![Point::new(0.0, 0.0), Point::new(4.0, 0.0)];
        let other = vec![vec![Point::new(2.0, -1.0), Point::new(2.0, 1.0)]];
        let jumped = with_jumps(&line, &other, 0.08);
        assert!(jumped.elements().iter().any(|e| matches!(e, PathEl::CurveTo(..))));
        let (m, _) = midpoint(&line).unwrap();
        assert_eq!(m, Point::new(2.0, 0.0));
    }
}
