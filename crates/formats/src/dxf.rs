//! DXF reader (the published DXF reference): the outlines and texts of a CAD drawing, with its
//! blocks placed. Sizes, nesting and counts are bounded; what isn't understood is skipped.

use std::collections::HashMap;

use visiocraft_doc::kurbo::{Affine, Arc, BezPath, Point, Rect, Shape as _, Vec2};

use crate::FormatError;

const MAX_ENTITIES: usize = 60_000;
const MAX_DEPTH: usize = 5;

/// What a DXF draws, in its own units, y up.
#[derive(Debug, Clone, Default)]
pub struct Drawing {
    pub paths: Vec<BezPath>,
    /// Position, height and text.
    pub texts: Vec<(Point, f64, String)>,
    pub inches_per_unit: f64,
}

impl Drawing {
    pub fn bounds(&self) -> Option<Rect> {
        let lines = self.paths.iter().map(|p| p.bounding_box());
        let texts = self.texts.iter().map(|(p, h, t)| Rect::new(p.x, p.y, p.x + h * 0.7 * t.chars().count() as f64, p.y + h));
        lines.chain(texts).filter(|r| r.is_finite()).reduce(|a, b| a.union(b)).filter(|r| r.width().max(r.height()) > 1e-12)
    }
}

/// An entity: its kind and its (code, value) pairs.
#[derive(Debug, Clone, Default)]
struct Entity<'a> {
    kind: &'a str,
    codes: Vec<(i32, &'a str)>,
}

impl<'a> Entity<'a> {
    fn text(&self, code: i32) -> Option<&'a str> {
        self.codes.iter().find(|c| c.0 == code).map(|c| c.1)
    }
    fn num(&self, code: i32) -> Option<f64> {
        self.text(code).and_then(number)
    }
    fn or(&self, code: i32, d: f64) -> f64 {
        self.num(code).unwrap_or(d)
    }
    fn all(&self, code: i32) -> Vec<f64> {
        self.codes.iter().filter(|c| c.0 == code).filter_map(|c| number(c.1)).collect()
    }
    fn point(&self, code: i32) -> Point {
        Point::new(self.or(code, 0.0), self.or(code + 10, 0.0))
    }
    fn points(&self, code: i32) -> Vec<Point> {
        self.all(code).into_iter().zip(self.all(code + 10)).map(|(x, y)| Point::new(x, y)).collect()
    }
    fn flag(&self, bit: i64) -> bool {
        self.num(70).is_some_and(|v| v as i64 & bit != 0)
    }
}

fn number(v: &str) -> Option<f64> {
    v.trim().parse::<f64>().ok().filter(|x| x.is_finite() && x.abs() < 1e12)
}

/// Lines joined, each with its bulge (the tangent of a quarter of the arc's angle).
fn polyline(pts: &[(Point, f64)], closed: bool) -> BezPath {
    let mut path = BezPath::new();
    let Some((first, _)) = pts.first() else { return path };
    path.move_to(*first);
    let n = pts.len();
    for i in 0..if closed { n } else { n.saturating_sub(1) } {
        let (Some((a, bulge)), Some((b, _))) = (pts.get(i), pts.get((i + 1) % n)) else { break };
        let chord = *b - *a;
        let len = chord.hypot();
        if bulge.abs() < 1e-6 || len < 1e-12 {
            path.line_to(*b);
            continue;
        }
        let sweep = 4.0 * bulge.atan();
        let radius = len / (2.0 * (sweep / 2.0).sin().abs().max(1e-9));
        // From the middle of the chord to the centre, to the left for a positive bulge.
        let up = Vec2::new(-chord.y, chord.x) / len;
        let away = radius * (sweep / 2.0).cos() * bulge.signum();
        let c = a.midpoint(*b) + up * away;
        let from = (*a - c).atan2();
        path.extend(Arc::new(c, (radius, radius), from, sweep, 0.0).append_iter(radius.max(1e-6) * 1e-3));
    }
    if closed {
        path.close_path();
    }
    path
}

/// Points of a B-spline (de Boor), or its fit points joined.
fn spline(e: &Entity<'_>) -> Vec<Point> {
    let (control, fit) = (e.points(10), e.points(11));
    let degree = (e.or(71, 3.0) as usize).clamp(1, 8);
    let knots = e.all(40);
    let n = control.len();
    if n <= degree || knots.len() < n + degree + 1 || n > 5_000 {
        return if fit.len() > 1 { fit } else { control };
    }
    let at = |i: usize| knots.get(i).copied().unwrap_or(0.0);
    let (from, to) = (at(degree), at(n));
    let steps = (n * 6).min(2_000);
    (0..=steps)
        .map(|s| {
            let t = from + (to - from) * s as f64 / steps as f64;
            let k = (degree..n).rev().find(|k| at(*k) <= t).unwrap_or(degree);
            let mut d: Vec<Point> = (0..=degree).map(|j| control.get(j + k - degree).copied().unwrap_or(Point::ZERO)).collect();
            for r in 1..=degree {
                for j in (r..=degree).rev() {
                    let (lo, hi) = (at(j + k - degree), at(j + 1 + k - r));
                    let a = if hi - lo > 1e-12 { (t - lo) / (hi - lo) } else { 0.0 };
                    let (p, q) = (d.get(j - 1).copied().unwrap_or_default(), d.get(j).copied().unwrap_or_default());
                    if let Some(x) = d.get_mut(j) {
                        *x = p.lerp(q, a);
                    }
                }
            }
            d.last().copied().unwrap_or_default()
        })
        .collect()
}

/// MTEXT without its format codes.
fn plain(t: &str) -> String {
    let mut out = String::new();
    let mut it = t.chars();
    while let Some(c) = it.next() {
        match c {
            '\\' => match it.next() {
                Some('P') => out.push(' '),
                Some(x @ ('\\' | '{' | '}')) => out.push(x),
                Some('~') => out.push(' '),
                Some('L' | 'l' | 'O' | 'o' | 'K' | 'k') | None => {}
                Some(_) => {
                    // A code with a value, up to its semicolon.
                    for x in it.by_ref().take(200) {
                        if x == ';' {
                            break;
                        }
                    }
                }
            },
            '{' | '}' => {}
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out.trim().chars().take(500).collect()
}

struct Reader<'a> {
    blocks: HashMap<&'a str, (Point, Vec<Entity<'a>>)>,
    out: Drawing,
    count: usize,
}

impl<'a> Reader<'a> {
    fn put(&mut self, t: Affine, path: BezPath) {
        if path.elements().len() > 1 && path.is_finite() {
            self.out.paths.push(t * path);
        }
    }

    fn entities(&mut self, list: &[Entity<'a>], t: Affine, depth: usize) {
        let mut i = 0;
        while let Some(e) = list.get(i) {
            i += 1;
            self.count += 1;
            if self.count > MAX_ENTITIES {
                return;
            }
            if e.kind == "POLYLINE" {
                let rest = list.get(i..).unwrap_or_default();
                let n = rest.iter().take_while(|v| v.kind == "VERTEX").count();
                let pts: Vec<(Point, f64)> = rest.iter().take(n).map(|v| (v.point(10), v.or(42, 0.0))).collect();
                self.put(t, polyline(&pts, e.flag(1)));
                i += n;
                continue;
            }
            self.entity(e, t, depth);
        }
    }

    fn entity(&mut self, e: &Entity<'a>, t: Affine, depth: usize) {
        match e.kind {
            "LINE" => self.put(t, polyline(&[(e.point(10), 0.0), (e.point(11), 0.0)], false)),
            "SOLID" | "3DFACE" => {
                let c = [10, 11, 13, 12].map(|k| (e.point(k), 0.0));
                self.put(t, polyline(&c, true));
            }
            "LWPOLYLINE" => {
                // The bulge comes after the vertex it belongs to.
                let mut pts: Vec<(Point, f64)> = Vec::new();
                for (code, v) in &e.codes {
                    let Some(v) = number(v) else { continue };
                    match (code, pts.last_mut()) {
                        (10, _) => pts.push((Point::new(v, 0.0), 0.0)),
                        (20, Some(p)) => p.0.y = v,
                        (42, Some(p)) => p.1 = v,
                        _ => {}
                    }
                }
                self.put(t, polyline(&pts, e.flag(1)));
            }
            "CIRCLE" | "ARC" => {
                let r = e.or(40, 0.0).abs();
                let (from, to) =
                    if e.kind == "ARC" { (e.or(50, 0.0).to_radians(), e.or(51, 360.0).to_radians()) } else { (0.0, std::f64::consts::TAU) };
                self.arc(t, e.point(10), (r, r), from, to, 0.0);
            }
            "ELLIPSE" => {
                let major = e.point(11).to_vec2();
                let a = major.hypot();
                self.arc(t, e.point(10), (a, a * e.or(40, 1.0).abs()), e.or(41, 0.0), e.or(42, std::f64::consts::TAU), major.atan2());
            }
            "SPLINE" => {
                let pts: Vec<(Point, f64)> = spline(e).into_iter().map(|p| (p, 0.0)).collect();
                self.put(t, polyline(&pts, false));
            }
            "TEXT" | "MTEXT" | "ATTRIB" => {
                let text = plain(e.text(1).unwrap_or(""));
                let at = t * e.point(10);
                let scale = t.determinant().abs().sqrt();
                let h = e.or(40, 1.0).abs() * scale;
                if !text.is_empty() && at.is_finite() && h.is_finite() && h > 0.0 {
                    // MTEXT hangs from its point; TEXT stands on it.
                    let at = if e.kind == "MTEXT" { at - Vec2::new(0.0, h) } else { at };
                    self.out.texts.push((at, h, text));
                }
            }
            "INSERT" if depth < MAX_DEPTH => {
                let Some((base, list)) = e.text(2).and_then(|n| self.blocks.get(n.trim())).cloned() else { return };
                let at = e.point(10);
                let placed = t
                    * Affine::translate(at.to_vec2())
                    * Affine::rotate(e.or(50, 0.0).to_radians())
                    * Affine::scale_non_uniform(e.or(41, 1.0), e.or(42, 1.0))
                    * Affine::translate(-base.to_vec2());
                self.entities(&list, placed, depth + 1);
            }
            _ => {}
        }
    }

    fn arc(&mut self, t: Affine, c: Point, radii: (f64, f64), from: f64, to: f64, turn: f64) {
        let tau = std::f64::consts::TAU;
        let sweep = (to - from).rem_euclid(tau);
        let sweep = if sweep < 1e-9 { tau } else { sweep };
        let r = radii.0.max(radii.1);
        if r <= 0.0 || !from.is_finite() {
            return;
        }
        let mut path = BezPath::new();
        let arc = Arc::new(c, radii, from, sweep, turn);
        path.extend(arc.path_elements(r * 1e-3));
        self.put(t, path);
    }
}

/// Reads an ASCII DXF.
pub fn read(text: &str) -> Result<Drawing, FormatError> {
    if text.starts_with("AutoCAD Binary DXF") {
        return Err(FormatError::Unsupported("binary DXF: save it as ASCII DXF".into()));
    }
    let mut lines = text.lines();
    let mut pairs: Vec<(i32, &str)> = Vec::new();
    while let (Some(code), Some(value)) = (lines.next(), lines.next()) {
        let Ok(code) = code.trim().parse::<i32>() else {
            return Err(FormatError::Invalid("this is not a DXF file".into()));
        };
        pairs.push((code, value.trim()));
        if pairs.len() > 4_000_000 {
            return Err(FormatError::TooLarge);
        }
    }
    let mut r = Reader { blocks: HashMap::new(), out: Drawing { inches_per_unit: 1.0 / 25.4, ..Drawing::default() }, count: 0 };
    let units = pairs.iter().position(|p| *p == (9, "$INSUNITS")).and_then(|i| pairs.get(i + 1)).and_then(|p| number(p.1));
    r.out.inches_per_unit = match units.map(|u| u as i64) {
        Some(1) => 1.0,
        Some(2) => 12.0,
        Some(5) => 1.0 / 2.54,
        Some(6) => 1000.0 / 25.4,
        _ => 1.0 / 25.4,
    };
    // Every entity with the section it is in.
    let mut all: Vec<(&str, Entity<'_>)> = Vec::new();
    let mut section = "";
    for (i, (code, value)) in pairs.iter().enumerate() {
        if *code == 0 {
            if *value == "SECTION" {
                section = pairs.get(i + 1).filter(|p| p.0 == 2).map(|p| p.1).unwrap_or("");
            }
            all.push((section, Entity { kind: value, codes: Vec::new() }));
        } else if let Some((_, e)) = all.last_mut() {
            e.codes.push((*code, value));
        }
    }
    let mut open: Option<(&str, Point, Vec<Entity<'_>>)> = None;
    let mut drawn = Vec::new();
    for (section, e) in all {
        match (section, e.kind) {
            ("BLOCKS", "BLOCK") => open = Some((e.text(2).unwrap_or(""), e.point(10), Vec::new())),
            ("BLOCKS", "ENDBLK") => {
                if let Some((name, base, list)) = open.take() {
                    r.blocks.insert(name, (base, list));
                }
            }
            ("BLOCKS", _) => {
                if let Some(b) = &mut open {
                    b.2.push(e);
                }
            }
            ("ENTITIES", _) => drawn.push(e),
            _ => {}
        }
    }
    r.entities(&drawn, Affine::IDENTITY, 0);
    Ok(r.out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dxf(body: &str) -> String {
        let pairs: String = body.split_whitespace().map(|p| p.replace('=', "\n") + "\n").collect();
        format!("0\nSECTION\n2\nENTITIES\n{pairs}0\nENDSEC\n0\nEOF\n")
    }

    #[test]
    fn lines_arcs_polylines_and_texts() {
        let d =
            read(&dxf("0=LINE 10=0 20=0 11=10 21=5 0=CIRCLE 10=5 20=5 40=2 0=ARC 10=0 20=0 40=1 50=0 51=90 0=TEXT 10=1 20=2 40=0.5 1=Hola")).unwrap();
        assert_eq!((d.paths.len(), d.texts.len()), (3, 1));
        let r = d.paths[1].bounding_box();
        assert!((r.x0 - 3.0).abs() < 0.01 && (r.y1 - 7.0).abs() < 0.01, "{r:?}");
        let r = d.paths[2].bounding_box();
        assert!((r.x1 - 1.0).abs() < 0.01 && r.x0.abs() < 0.01 && (r.y1 - 1.0).abs() < 0.01, "a quarter: {r:?}");
        // A bulge of 1 is half a circle, to the right of the way it goes.
        let d = read(&dxf("0=LWPOLYLINE 70=0 10=0 20=0 42=1 10=2 20=0")).unwrap();
        let r = d.paths[0].bounding_box();
        assert!((r.y0 + 1.0).abs() < 0.01 && r.y1.abs() < 0.01, "{r:?}");
        let d = read(&dxf("0=SPLINE 71=2 40=0 40=0 40=0 40=1 40=1 40=1 10=0 20=0 10=1 20=2 10=2 20=0")).unwrap();
        let r = d.paths[0].bounding_box();
        assert!((r.y1 - 1.0).abs() < 0.02 && (r.x1 - 2.0).abs() < 1e-6, "the curve stays under its control point: {r:?}");
    }

    #[test]
    fn blocks_are_placed_and_never_loop() {
        let body =
            "0\nSECTION\n2\nBLOCKS\n0\nBLOCK\n2\nA\n10\n0\n20\n0\n0\nLINE\n10\n0\n20\n0\n11\n1\n21\n0\n0\nINSERT\n2\nA\n0\nENDBLK\n0\nENDSEC\n";
        let d = read(&format!("{body}{}", dxf("0=INSERT 2=A 10=5 20=5 41=2 42=2 50=90"))).unwrap();
        assert!(d.paths.len() < 10);
        let r = d.paths[0].bounding_box();
        assert!((r.y1 - 7.0).abs() < 1e-6 && (r.x0 - 5.0).abs() < 1e-6, "{r:?}");
    }

    #[test]
    fn junk_is_an_error_or_nothing() {
        assert!(read("no es un dxf\nx").is_err());
        assert!(read("").unwrap().bounds().is_none());
        let d = read(&dxf("0=ELLIPSE 0=SPLINE 71=99 0=CIRCLE 40=nan 0=LWPOLYLINE 0=INSERT 2=nadie 0=POLYLINE 0=VERTEX 0=ARC 40=-1")).unwrap();
        assert!(d.paths.iter().all(BezPath::is_finite));
        assert_eq!(plain("{\\fArial|b0;Hola}\\Pmundo \\\\"), "Hola mundo \\");
    }
}
