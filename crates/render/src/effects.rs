//! The looks a plain fill and stroke cannot give: gradients, patterns, compound lines, blurred
//! shadows, reflections, soft edges, bevels and 3-D rotation (the Shape Sheet cells of the
//! published format). What is flat stays vector; the rest becomes small images, clipped to the
//! outline so that their edge is sharp at any zoom. Images are kept between redraws.

use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};

use tiny_skia::Pixmap;
use visiocraft_doc::kurbo::{self, Affine, BezPath, PathEl, Point, Rect, Shape as _, Vec2};
use visiocraft_doc::{Document, Shape, ShapeId, names};

use crate::raster::{View, encode_png, rasterize};
use crate::scene::{Cap, Item, Paint, Scene, Stroke, color_cell, num};

/// One geometry section on the page.
pub(crate) struct Part {
    pub path: BezPath,
    pub no_fill: bool,
    pub no_line: bool,
    /// 0: the shape's fill; 1 and 2: a face in shadow, ever darker.
    pub shade: u8,
}

/// Cells that need this module; the rest of the shapes take the short way.
fn is_effect(name: &str) -> bool {
    matches!(
        name,
        "FillGradientEnabled"
            | "LineGradientEnabled"
            | "CompoundType"
            | "ShapeShdwType"
            | "ShapeShdwBlur"
            | "ShapeShdwScaleFactor"
            | "GlowSize"
            | "ReflectionSize"
            | "SoftEdgesSize"
            | "BevelTopType"
            | "BevelBottomType"
            | "BevelDepthSize"
            | "BevelContourSize"
            | "RotationType"
            | "RotationXAngle"
            | "RotationYAngle"
            | "RotationZAngle"
            | "DistanceFromGround"
    )
}

pub(crate) fn has_effects(doc: &Document, s: &Shape) -> bool {
    s.cells.keys().any(|k| is_effect(k)) || doc.master_of(s).is_some_and(|m| m.shape.cells.keys().any(|k| is_effect(k)))
}

fn mix(a: Paint, b: Paint, t: f64) -> Paint {
    let t = t.clamp(0.0, 1.0) as f32;
    let m = |x: f32, y: f32| x + (y - x) * t;
    Paint { r: m(a.r, b.r), g: m(a.g, b.g), b: m(a.b, b.b), a: m(a.a, b.a) }
}

/// The colour of a cell, if it is there (a missing one reads as black).
fn own_color(doc: &Document, s: &Shape, cell: &str) -> Option<Paint> {
    doc.cell(s, cell).and_then(|_| color_cell(doc, s, cell))
}

/// The colour of a face in shadow, between the fill and the line of its shape.
pub(crate) fn shaded(fill: Paint, line: Option<Paint>, shade: u8) -> Paint {
    let k = match shade {
        0 => return fill,
        1 => 0.45,
        _ => 0.72,
    };
    let to = line.unwrap_or(Paint { r: fill.r * 0.4, g: fill.g * 0.4, b: fill.b * 0.4, a: fill.a });
    mix(fill, to.with_alpha(fill.a), k)
}

// ---------------------------------------------------------------------------------------------
// Images kept between redraws

type Made = Option<(Rect, Vec<u8>)>;

thread_local! {
    static KEPT: RefCell<HashMap<u64, Made>> = RefCell::new(HashMap::new());
}

/// A hash of numbers, coarse enough not to notice rounding.
struct Key(std::collections::hash_map::DefaultHasher);

impl Key {
    fn new(kind: &str) -> Key {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        kind.hash(&mut h);
        Key(h)
    }
    fn num(&mut self, v: f64) -> &mut Key {
        ((v * 1e4).round() as i64).hash(&mut self.0);
        self
    }
    fn paint(&mut self, p: Paint) -> &mut Key {
        for v in [p.r, p.g, p.b, p.a] {
            self.num(f64::from(v));
        }
        self
    }
    fn point(&mut self, p: Point, o: Point) {
        self.num(p.x - o.x).num(p.y - o.y);
    }
    fn path(&mut self, p: &BezPath, o: Point) -> &mut Key {
        for e in p.elements() {
            match e {
                PathEl::MoveTo(a) => self.point(*a, o),
                PathEl::LineTo(a) => self.point(*a, o),
                PathEl::QuadTo(a, b) => {
                    self.point(*a, o);
                    self.point(*b, o);
                }
                PathEl::CurveTo(a, b, c) => {
                    self.point(*a, o);
                    self.point(*b, o);
                    self.point(*c, o);
                }
                PathEl::ClosePath => {
                    self.num(-7.7);
                }
            }
        }
        self
    }
    fn item(&mut self, i: &Item, o: Point) {
        match i {
            Item::Path { path, fill, stroke, .. } => {
                self.path(path, o);
                if let Some(f) = fill {
                    self.paint(*f);
                }
                if let Some(s) = stroke {
                    self.paint(s.paint).num(s.width).num(s.cap as u8 as f64);
                    for d in &s.dash {
                        self.num(*d);
                    }
                }
            }
            Item::Text { run, .. } => {
                (&run.text, &run.font, run.bold, run.italic, run.underline, run.strike).hash(&mut self.0);
                let c = run.transform.as_coeffs();
                self.num(run.size).paint(run.paint).num(c[0]).num(c[1]).num(c[2]).num(c[3]);
                self.point(Point::new(c[4], c[5]), o);
            }
            Item::Image { rect, png, clip, .. } => {
                png.hash(&mut self.0);
                self.point(rect.origin(), o);
                self.num(rect.width()).num(rect.height());
                if let Some(c) = clip {
                    self.path(c, o);
                }
            }
        }
    }
    /// The image for this key; `make` works at the origin given to the key and may be skipped.
    fn image(&self, o: Point, make: impl FnOnce() -> Made) -> Made {
        let key = self.0.finish();
        let found = KEPT.with(|k| k.borrow().get(&key).cloned());
        let at = o.to_vec2();
        let made = match found {
            Some(m) => m,
            None => {
                let m = make().map(|(r, png)| (r - at, png));
                KEPT.with(|k| {
                    let mut k = k.borrow_mut();
                    if k.len() > 400 {
                        k.clear();
                    }
                    k.insert(key, m.clone());
                });
                m
            }
        };
        made.map(|(r, png)| (r + at, png))
    }
}

// ---------------------------------------------------------------------------------------------
// Pixels

/// Transparent room around a drawing, so that a blur is not cut.
fn canvas(b: Rect, pad: f64) -> Option<View> {
    let r = b.inflate(pad, pad);
    if !r.is_finite() || r.width() <= 0.0 || r.height() <= 0.0 {
        return None;
    }
    let scale = (900.0 / r.width().max(r.height())).min(200.0);
    let (w, h) = ((r.width() * scale).ceil().max(2.0), (r.height() * scale).ceil().max(2.0));
    Some(View { origin: Point::new(r.x0, r.y1), scale, width: w as u32, height: h as u32 })
}

fn layer(items: Vec<Item>, v: &View) -> Option<Pixmap> {
    let mut scene = Scene::default();
    for i in items {
        scene.push(i);
    }
    rasterize(&scene, v, None)
}

/// Three passes of a box blur, close to a Gaussian of `radius` pixels.
fn blur(pm: &mut Pixmap, radius: f64) {
    let r = (radius / 1.8).round().clamp(0.0, 200.0) as usize;
    if r == 0 {
        return;
    }
    let (w, h) = (pm.width() as usize, pm.height() as usize);
    let data = pm.data_mut();
    for _ in 0..3 {
        for y in 0..h {
            box_line(data, y * w * 4, 4, w, r);
        }
        for x in 0..w {
            box_line(data, x * 4, w * 4, h, r);
        }
    }
}

fn box_line(data: &mut [u8], start: usize, step: usize, n: usize, r: usize) {
    let line: Vec<[u32; 4]> = (0..n)
        .map(|i| {
            let p = start + i * step;
            data.get(p..p + 4).map_or([0; 4], |b| [b[0].into(), b[1].into(), b[2].into(), b[3].into()])
        })
        .collect();
    let mut sum = [0u32; 4];
    let at = |i: isize| usize::try_from(i).ok().and_then(|i| line.get(i)).copied().unwrap_or([0; 4]);
    for i in 0..=r {
        let v = at(i as isize);
        for (s, v) in sum.iter_mut().zip(v) {
            *s += v;
        }
    }
    let size = (2 * r + 1) as u32;
    for i in 0..n {
        let p = start + i * step;
        if let Some(b) = data.get_mut(p..p + 4) {
            for (b, s) in b.iter_mut().zip(sum) {
                *b = (s / size) as u8;
            }
        }
        let (add, sub) = (at((i + r + 1) as isize), at(i as isize - r as isize));
        for ((s, a), b) in sum.iter_mut().zip(add).zip(sub) {
            *s = (*s + a).saturating_sub(b);
        }
    }
}

/// How far each pixel inside the drawing is from its edge, in pixels (0 outside).
fn depth_map(pm: &Pixmap) -> Vec<f32> {
    let (w, h) = (pm.width() as usize, pm.height() as usize);
    const FAR: f32 = 1e12;
    let mut d: Vec<f32> = pm.data().as_chunks::<4>().0.iter().map(|p| if p[3] > 127 { FAR } else { 0.0 }).collect();
    // The border of the picture counts as outside.
    for y in 0..h {
        let l: Vec<f32> = (0..w).filter_map(|x| d.get(y * w + x).copied()).collect();
        for (x, v) in squared(&l).into_iter().enumerate() {
            if let Some(o) = d.get_mut(y * w + x) {
                *o = v;
            }
        }
    }
    for x in 0..w {
        let l: Vec<f32> = (0..h).filter_map(|y| d.get(y * w + x).copied()).collect();
        for (y, v) in squared(&l).into_iter().enumerate() {
            if let Some(o) = d.get_mut(y * w + x) {
                *o = v;
            }
        }
    }
    for v in &mut d {
        *v = if *v >= FAR { 1e6 } else { v.sqrt() };
    }
    d
}

/// One pass of the exact distance transform (lower envelope of parabolas).
fn squared(f: &[f32]) -> Vec<f32> {
    let n = f.len();
    let at = |i: usize| f64::from(f.get(i).copied().unwrap_or(0.0));
    let mut v: Vec<usize> = Vec::with_capacity(n);
    let mut z: Vec<f64> = Vec::with_capacity(n);
    for q in 0..n {
        loop {
            let Some(&p) = v.last() else {
                v.push(q);
                z.push(f64::NEG_INFINITY);
                break;
            };
            let s = ((at(q) + (q * q) as f64) - (at(p) + (p * p) as f64)) / (2.0 * (q as f64 - p as f64));
            if s <= z.last().copied().unwrap_or(f64::NEG_INFINITY) {
                v.pop();
                z.pop();
            } else {
                v.push(q);
                z.push(s);
                break;
            }
        }
    }
    let mut k = 0;
    (0..n)
        .map(|q| {
            while z.get(k + 1).is_some_and(|x| *x < q as f64) {
                k += 1;
            }
            let p = v.get(k).copied().unwrap_or(q);
            ((q as f64 - p as f64).powi(2) + at(p)) as f32
        })
        .collect()
}

/// An image of `w`×`h` pixels from a function of the pixel (column, row from the top).
fn paint_pixels(w: u32, h: u32, f: impl Fn(f64, f64) -> Paint) -> Option<Pixmap> {
    let mut pm = Pixmap::new(w, h)?;
    for (i, px) in pm.data_mut().as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let c = f(f64::from(i as u32 % w) + 0.5, f64::from(i as u32 / w) + 0.5);
        let a = c.a.clamp(0.0, 1.0);
        let b = |v: f32| (v.clamp(0.0, 1.0) * a * 255.0).round() as u8;
        px.copy_from_slice(&[b(c.r), b(c.g), b(c.b), (a * 255.0).round() as u8]);
    }
    Some(pm)
}

// ---------------------------------------------------------------------------------------------
// Fills

/// What a shape or its line is painted with.
#[derive(Clone, Debug)]
pub(crate) enum Ink {
    Solid(Paint),
    Gradient { stops: Vec<(f64, Paint)>, dir: i64, angle: f64 },
    Pattern { kind: i64, ink: Paint, paper: Paint },
}

fn at_stop(stops: &[(f64, Paint)], t: f64) -> Paint {
    let mut last = stops.first().copied().unwrap_or((0.0, Paint::WHITE));
    for s in stops {
        if t <= s.0 {
            return mix(last.1, s.1, if s.0 > last.0 { (t - last.0) / (s.0 - last.0) } else { 1.0 });
        }
        last = *s;
    }
    last.1
}

/// The gradient of `FillGradient.*` or `LineGradient.*`, if it is on.
fn gradient(doc: &Document, s: &Shape, kind: &str, trans: f32) -> Option<Ink> {
    if !doc.value(s, &format!("{kind}GradientEnabled")).boolean() {
        return None;
    }
    let mut stops: Vec<(f64, Paint)> = (1..=10)
        .map_while(|i| {
            let c = own_color(doc, s, &format!("{kind}Gradient.GradientStopColor{i}"))?;
            let t = num(doc, s, &format!("{kind}Gradient.GradientStopColorTrans{i}")).clamp(0.0, 1.0) as f32;
            Some((num(doc, s, &format!("{kind}Gradient.GradientStopPosition{i}")).clamp(0.0, 1.0), c.with_alpha(c.a * (1.0 - t) * (1.0 - trans))))
        })
        .collect();
    if stops.is_empty() {
        return None;
    }
    stops.sort_by(|a, b| a.0.total_cmp(&b.0));
    let turn = num(doc, s, names::ANGLE);
    Some(Ink::Gradient {
        stops,
        dir: num(doc, s, &format!("{kind}GradientDir")).round() as i64,
        angle: num(doc, s, &format!("{kind}GradientAngle")) + turn,
    })
}

pub(crate) fn fill_ink(doc: &Document, s: &Shape) -> Option<Ink> {
    let kind = num(doc, s, names::FILL_PATTERN).round() as i64;
    if kind <= 0 {
        return None;
    }
    let t = num(doc, s, names::FILL_TRANSPARENCY).clamp(0.0, 1.0) as f32;
    if let Some(g) = gradient(doc, s, "Fill", t) {
        return Some(g);
    }
    let p = color_cell(doc, s, names::FILL_FOREGND)?;
    let p = p.with_alpha(p.a * (1.0 - t));
    if (2..=24).contains(&kind) {
        let paper = own_color(doc, s, "FillBkgnd").unwrap_or(Paint::WHITE);
        return Some(Ink::Pattern { kind, ink: p, paper: paper.with_alpha(1.0 - t) });
    }
    Some(Ink::Solid(p))
}

/// Whether a pattern has ink at (x, y), in repeats: from 0 to 1, softened over `aa`.
fn hatch(kind: i64, x: f64, y: f64, aa: f64) -> f64 {
    let line = |v: f64, w: f64| {
        let d = (v - v.floor() - 0.5).abs();
        ((w / 2.0 - d) / aa + 0.5).clamp(0.0, 1.0)
    };
    let dot = |x: f64, y: f64, r: f64| {
        let (u, v) = (x - x.floor() - 0.5, y - y.floor() - 0.5);
        ((r - u.hypot(v)) / aa + 0.5).clamp(0.0, 1.0)
    };
    let (up, down) = ((x - y) * 0.75, (x + y) * 0.75);
    match kind {
        2 => line(up, 0.14),
        3 => line(x, 0.14).max(line(y, 0.14)),
        4 => line(up, 0.14).max(line(down, 0.14)),
        5 => line(down, 0.14),
        6 => line(y, 0.14),
        7 => line(x, 0.14),
        // Dots, ever denser.
        8 => dot(x, y, 0.12),
        9 => dot(x, y, 0.2),
        10 => dot(x, y, 0.3),
        11 => dot(x, y, 0.4),
        12 => dot(x, y, 0.5),
        13 => line(y, 0.5),
        14 => line(x, 0.5),
        15 => line(down, 0.5),
        16 => line(up, 0.5),
        // A chessboard.
        17 => {
            if (x.floor() + y.floor()).rem_euclid(2.0) < 1.0 {
                1.0
            } else {
                0.0
            }
        }
        18 => line(x, 0.35).max(line(y, 0.35)),
        19 => line(y * 2.0, 0.2),
        20 => line(x * 2.0, 0.2),
        21 => line(down * 2.0, 0.2),
        22 => line(up * 2.0, 0.2),
        23 => line(x * 2.0, 0.2).max(line(y * 2.0, 0.2)),
        _ => line(up * 2.0, 0.2).max(line(down * 2.0, 0.2)),
    }
}

/// Paints `path` with an ink.
fn fill_with(id: ShapeId, path: BezPath, ink: &Ink, scene: &mut Scene) {
    let b = path.bounding_box();
    let made = match ink {
        Ink::Solid(p) => return scene.push(Item::Path { shape: id, path, fill: Some(*p), stroke: None }),
        _ if !b.is_finite() || b.width() <= 0.0 && b.height() <= 0.0 => return,
        Ink::Gradient { stops, dir, angle } => {
            let mut key = Key::new("gradient");
            key.num(b.width()).num(b.height()).num(*dir as f64).num(*angle);
            for s in stops {
                key.num(s.0).paint(s.1);
            }
            key.image(b.origin(), || {
                let r = b.inflate(b.width().max(0.01) * 0.02, b.height().max(0.01) * 0.02);
                let n = 160u32;
                let (sin, cos) = angle.sin_cos();
                let reach = (b.width() * cos.abs() + b.height() * sin.abs()).max(1e-9);
                let pm = paint_pixels(n, n, |px, py| {
                    let x = r.x0 + px / f64::from(n) * r.width() - b.center().x;
                    let y = r.y1 - py / f64::from(n) * r.height() - b.center().y;
                    let (u, v) = (2.0 * x / b.width().max(1e-9), 2.0 * y / b.height().max(1e-9));
                    let t = match dir {
                        1..=7 => u.hypot(v) / std::f64::consts::SQRT_2,
                        8..=13 => u.abs().max(v.abs()),
                        _ => (x * cos + y * sin) / reach + 0.5,
                    };
                    at_stop(stops, t)
                })?;
                Some((r, encode_png(&pm)?))
            })
        }
        Ink::Pattern { kind, ink, paper } => {
            let mut key = Key::new("pattern");
            key.num(b.width()).num(b.height()).num(*kind as f64).paint(*ink).paint(*paper);
            key.image(b.origin(), || {
                let scale = (1400.0 / b.width().max(b.height())).min(300.0);
                let (w, h) = ((b.width() * scale).ceil().max(1.0), (b.height() * scale).ceil().max(1.0));
                // Twelve repeats per inch.
                let k = 12.0 / scale;
                let pm = paint_pixels(w as u32, h as u32, |x, y| mix(*paper, *ink, hatch(*kind, x * k, y * k, k)))?;
                Some((b, encode_png(&pm)?))
            })
        }
    };
    if let Some((rect, png)) = made {
        scene.push(Item::Image { shape: id, rect, png, clip: Some(path) });
    }
}

// ---------------------------------------------------------------------------------------------
// Lines

/// The lines a compound type is made of: where each goes across the width, and how wide.
fn strands(kind: i64) -> &'static [(f64, f64)] {
    match kind {
        1 => &[(-0.333, 0.333), (0.333, 0.333)],
        2 => &[(-0.2, 0.6), (0.4, 0.2)],
        3 => &[(-0.4, 0.2), (0.2, 0.6)],
        4 => &[(-0.417, 0.166), (0.0, 0.333), (0.417, 0.166)],
        _ => &[(0.0, 1.0)],
    }
}

/// The sub-paths of a path as polylines, and whether each is closed.
fn polylines(path: &BezPath) -> Vec<(Vec<Point>, bool)> {
    let mut out: Vec<(Vec<Point>, bool)> = Vec::new();
    kurbo::flatten(path, 0.004, |el| match el {
        PathEl::MoveTo(p) => out.push((vec![p], false)),
        PathEl::LineTo(p) => {
            if let Some(l) = out.last_mut()
                && l.0.last().is_none_or(|q| (*q - p).hypot() > 1e-6)
            {
                l.0.push(p);
            }
        }
        PathEl::ClosePath => {
            if let Some(l) = out.last_mut() {
                l.1 = true;
            }
        }
        _ => {}
    });
    for (pts, closed) in &mut out {
        if pts.len() > 3 && pts.first().zip(pts.last()).is_some_and(|(a, b)| (*a - *b).hypot() < 1e-6) {
            pts.pop();
            *closed = true;
        }
    }
    out.retain(|l| l.0.len() > 1);
    out
}

/// The path moved sideways by `d`, to the outside of closed outlines.
fn aside(path: &BezPath, d: f64) -> BezPath {
    if d == 0.0 {
        return path.clone();
    }
    let mut out = BezPath::new();
    for (pts, closed) in polylines(path) {
        let n = pts.len();
        let get = |i: usize| pts.get(i % n).copied().unwrap_or(Point::ZERO);
        let area: f64 = (0..n).map(|i| get(i).to_vec2().cross(get(i + 1).to_vec2())).sum();
        let d = if closed && area > 0.0 { d } else { -d };
        let normal = |a: Point, b: Point| {
            let v = b - a;
            let l = v.hypot().max(1e-12);
            Vec2::new(v.y / l, -v.x / l)
        };
        for i in 0..n {
            let after = (closed || i + 1 < n).then(|| normal(get(i), get(i + 1)));
            let before = (closed || i > 0).then(|| normal(get(i + n - 1), get(i)));
            let (a, b) = (before.or(after).unwrap_or(Vec2::ZERO), after.or(before).unwrap_or(Vec2::ZERO));
            let m = a + b;
            // Sharp corners would throw the point far away.
            let k = (2.0 / m.hypot2().max(0.25)).min(4.0);
            let p = get(i) + m * k * d;
            if i == 0 { out.move_to(p) } else { out.line_to(p) }
        }
        if closed {
            out.close_path();
        }
    }
    out
}

/// Draws a line with its strands and its ink.
pub(crate) fn line_with(doc: &Document, s: &Shape, path: &BezPath, stroke: &Stroke, scene: &mut Scene) {
    let ink = gradient(doc, s, "Line", num(doc, s, "LineColorTrans").clamp(0.0, 1.0) as f32);
    for (side, wide) in strands(num(doc, s, "CompoundType").round() as i64) {
        let one = Stroke { width: stroke.width * wide, ..stroke.clone() };
        let path = aside(path, side * stroke.width);
        match &ink {
            None => scene.push(Item::Path { shape: s.id, path, fill: None, stroke: Some(one) }),
            Some(ink) => {
                let cap = match one.cap {
                    Cap::Flat => kurbo::Cap::Butt,
                    Cap::Round => kurbo::Cap::Round,
                    Cap::Extended => kurbo::Cap::Square,
                };
                let k = kurbo::Stroke::new(one.width.max(0.007)).with_caps(cap).with_join(kurbo::Join::Round).with_dashes(0.0, one.dash.clone());
                let outline = kurbo::stroke(path.elements().iter().copied(), &k, &kurbo::StrokeOpts::default(), 0.002);
                fill_with(s.id, outline, ink, scene);
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Three dimensions

/// A turn in space around the centre of the shape, seen from the front.
struct Turn {
    c: Point,
    m: [[f64; 3]; 3],
    /// Distance to the eye; none without perspective.
    eye: Option<f64>,
    z: f64,
}

impl Turn {
    fn of(doc: &Document, s: &Shape, b: Rect) -> Option<Turn> {
        let a = |n: &str| num(doc, s, n) % std::f64::consts::TAU;
        let (x, y, z) = (a("RotationXAngle"), a("RotationYAngle"), a("RotationZAngle"));
        let ground = num(doc, s, "DistanceFromGround").clamp(-20.0, 20.0);
        // Oblique: the front stays as it is and the depth goes to a corner.
        let corner = match num(doc, s, "RotationType").round() as i64 {
            3 => Some((0.5, -0.5)),
            4 => Some((-0.5, -0.5)),
            5 => Some((0.5, 0.5)),
            6 => Some((-0.5, 0.5)),
            _ => None,
        };
        if let Some((kx, ky)) = corner {
            return Some(Turn { c: b.center(), m: [[1.0, 0.0, kx], [0.0, 1.0, ky], [0.0, 0.0, 1.0]], eye: None, z: ground });
        }
        if x == 0.0 && y == 0.0 && z == 0.0 && ground == 0.0 {
            return None;
        }
        // X turns the shape to its sides and Y up and down, as the pane's arrows show.
        let ((sx, cx), (sy, cy), (sz, cz)) = (x.sin_cos(), y.sin_cos(), z.sin_cos());
        let side = [[cx, 0.0, sx], [0.0, 1.0, 0.0], [-sx, 0.0, cx]];
        let tilt = [[1.0, 0.0, 0.0], [0.0, cy, -sy], [0.0, sy, cy]];
        let spin = [[cz, -sz, 0.0], [sz, cz, 0.0], [0.0, 0.0, 1.0]];
        let mul = |a: &[[f64; 3]; 3], b: &[[f64; 3]; 3]| {
            let cell = |r: &[f64; 3], c: usize| r.iter().zip(b).map(|(v, row)| v * row.get(c).copied().unwrap_or(0.0)).sum::<f64>();
            a.map(|r| [cell(&r, 0), cell(&r, 1), cell(&r, 2)])
        };
        let p = num(doc, s, "Perspective").clamp(0.0, 2.1);
        let eye = (p > 0.01).then(|| (b.width().max(b.height()) * 0.5 / (p / 2.0).tan()).max(b.width().hypot(b.height()) * 0.55));
        Some(Turn { c: b.center(), m: mul(&spin, &mul(&tilt, &side)), eye, z: ground })
    }
    fn space(&self, x: f64, y: f64, z: f64) -> [f64; 3] {
        self.m.map(|r| r[0] * x + r[1] * y + r[2] * z)
    }
    fn at(&self, p: Point, z: f64) -> Point {
        let q = self.space(p.x - self.c.x, p.y - self.c.y, z + self.z);
        let k = self.eye.map_or(1.0, |e| e / (e - q[2]).max(e * 0.1));
        self.c + Vec2::new(q[0] * k, q[1] * k)
    }
    /// Exact without perspective; with it, the best fit at the centre (for text).
    fn affine(&self) -> Affine {
        let o = self.at(self.c, 0.0);
        let e = 1e-3;
        let (u, v) = ((self.at(self.c + Vec2::new(e, 0.0), 0.0) - o) / e, (self.at(self.c + Vec2::new(0.0, e), 0.0) - o) / e);
        Affine::translate(o.to_vec2()) * Affine::new([u.x, u.y, v.x, v.y, 0.0, 0.0]) * Affine::translate(-self.c.to_vec2())
    }
    fn path(&self, p: &BezPath, z: f64) -> BezPath {
        if self.eye.is_none() && z == 0.0 {
            return self.affine() * p.clone();
        }
        let mut out = BezPath::new();
        for (pts, closed) in polylines(p) {
            for (i, q) in pts.iter().enumerate() {
                let q = self.at(*q, z);
                if i == 0 { out.move_to(q) } else { out.line_to(q) }
            }
            if closed {
                out.close_path();
            }
        }
        out
    }
    /// Whether the front of the shape is seen.
    fn front(&self) -> bool {
        self.m[2][2] >= 0.0
    }
}

/// How a light falls: its colour, how strong it is and how dark the far side gets.
fn light(kind: i64) -> (Paint, f64, f64) {
    let c = |r: f32, g: f32, b: f32| Paint { r, g, b, a: 1.0 };
    match kind {
        2 => (Paint::WHITE, 0.7, 0.45),
        3 => (Paint::WHITE, 0.55, 0.35),
        4 => (Paint::WHITE, 1.0, 1.0),
        5 => (Paint::WHITE, 0.9, 0.3),
        6 => (Paint::WHITE, 1.0, 0.85),
        7 => (c(1.0, 0.95, 0.85), 0.8, 0.5),
        8 => (c(1.0, 0.85, 0.7), 0.8, 0.6),
        9 => (c(1.0, 0.72, 0.5), 0.8, 0.7),
        10 => (c(0.85, 0.92, 1.0), 0.8, 0.5),
        11 => (c(0.72, 0.86, 1.0), 0.85, 0.6),
        12 => (Paint::WHITE, 0.35, 0.2),
        13 => (Paint::WHITE, 0.85, 0.75),
        14 => (c(1.0, 0.97, 0.88), 1.0, 0.25),
        15 => (Paint::WHITE, 1.0, 0.4),
        _ => (Paint::WHITE, 0.8, 0.6),
    }
}

/// How a material answers: shine, shade, and how much of it lets the light through.
fn material(kind: i64) -> (f64, f64, f32) {
    match kind {
        1 | 2 => (0.45, 0.8, 0.0),
        4 => (1.3, 1.2, 0.0),
        5 => (0.8, 1.6, 0.0),
        6 => (0.7, 0.5, 0.0),
        7 | 8 => (0.0, 0.0, 0.0),
        9 => (0.3, 0.6, 0.0),
        10 => (0.4, 0.6, 0.35),
        11 => (1.0, 0.5, 0.65),
        _ => (0.8, 0.9, 0.0),
    }
}

/// The height of a bevel's profile at `t` of its width (0 the edge, 1 the inside).
fn profile(kind: i64, t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    match kind {
        1 => (1.0 - (1.0 - t).powi(2)).sqrt(),
        2 => t * t * (3.0 - 2.0 * t),
        3 => (t * 2.0).min(1.0) * 0.6 + ((t - 0.5) * 2.0).max(0.0).sqrt() * 0.4,
        4 => t.powf(0.6),
        6 => (t * std::f64::consts::FRAC_PI_2).sin(),
        7 => 1.0 - (1.0 - t).powi(3),
        8 => t * t,
        9 => t - 0.5 * (std::f64::consts::PI * t).sin(),
        10 => t + 0.12 * (std::f64::consts::TAU * 2.0 * t).sin(),
        11 => {
            if t < 0.25 {
                t * 2.8
            } else {
                0.7 + (t - 0.25) * 0.4
            }
        }
        12 => ((t * 3.0).floor() + ((t * 3.0).fract() * 3.0).min(1.0)) / 3.0,
        _ => t,
    }
}

struct Bevel {
    kind: i64,
    width: f64,
    height: f64,
    angle: f64,
    light: i64,
    material: i64,
}

/// Light and shade over a face whose edge is bevelled.
fn bevel(id: ShapeId, path: &BezPath, v: &Bevel, scene: &mut Scene) {
    let b = path.bounding_box();
    if v.kind <= 0 || v.width <= 0.0 || v.height <= 0.0 || !b.is_finite() {
        return;
    }
    let mut key = Key::new("bevel");
    key.path(path, b.origin()).num(v.kind as f64).num(v.width).num(v.height).num(v.angle).num(v.light as f64).num(v.material as f64);
    let made = key.image(b.origin(), || {
        let view = canvas(b, 0.02)?;
        let mask = layer(vec![Item::Path { shape: id, path: path.clone(), fill: Some(Paint::BLACK), stroke: None }], &view)?;
        let d = depth_map(&mask);
        let (w, h) = (view.width as usize, view.height as usize);
        let up = |x: usize, y: usize| {
            let d = d.get(y.min(h - 1) * w + x.min(w - 1)).copied().unwrap_or(0.0);
            profile(v.kind, f64::from(d) / view.scale / v.width) * v.height * view.scale
        };
        let (tint, shine, shade) = light(v.light);
        let (gloss, dark, _) = material(v.material);
        // The light comes from above, and the angle turns it.
        let a = std::f64::consts::FRAC_PI_2 + std::f64::consts::FRAC_PI_4 + v.angle;
        let l = [a.cos() * 0.62, a.sin() * 0.62, 0.785];
        let pm = paint_pixels(view.width, view.height, |px, py| {
            let (x, y) = (px as usize, py as usize);
            // Two pixels apart, so that the steps of the distance do not show.
            let gx = (up(x + 2, y) - up(x.saturating_sub(2), y)) / 4.0;
            let gy = (up(x, y.saturating_sub(2)) - up(x, y + 2)) / 4.0;
            let n = (gx * gx + gy * gy + 1.0).sqrt();
            let lum = (-gx * l[0] - gy * l[1] + l[2]) / n - l[2];
            if lum > 0.0 {
                tint.with_alpha((lum * 2.2 * shine * gloss).min(0.85) as f32)
            } else {
                Paint::BLACK.with_alpha((-lum * 0.75 * shade * dark).min(0.75) as f32)
            }
        })?;
        let r = Rect::new(view.origin.x, view.origin.y - h as f64 / view.scale, view.origin.x + w as f64 / view.scale, view.origin.y);
        Some((r, encode_png(&pm)?))
    });
    if let Some((rect, png)) = made {
        scene.push(Item::Image { shape: id, rect, png, clip: Some(path.clone()) });
    }
}

/// The sides of a shape with depth, from the farthest to the nearest.
fn sides(id: ShapeId, parts: &[Part], turn: &Turn, depth: f64, paint: Paint, scene: &mut Scene) {
    let mut faces: Vec<(f64, BezPath, Paint)> = Vec::new();
    for (pts, _) in parts.iter().filter(|p| !p.no_fill && p.shade == 0).flat_map(|p| polylines(&p.path)) {
        // Long curves are thinned: each piece is a face.
        let step = pts.len().div_ceil(240);
        let pts: Vec<Point> = pts.into_iter().step_by(step).collect();
        let n = pts.len();
        let get = |i: usize| pts.get(i % n).copied().unwrap_or(Point::ZERO);
        let area: f64 = (0..n).map(|i| get(i).to_vec2().cross(get(i + 1).to_vec2())).sum();
        for i in 0..n {
            let (a, b) = (get(i), get(i + 1));
            let v = (b - a) / (b - a).hypot().max(1e-12) * area.signum();
            // From the two edges of the face, so that it also serves when the depth is slanted.
            let ([tx, ty, tz], [dx, dy, dz]) = (turn.space(v.x, v.y, 0.0), turn.space(0.0, 0.0, 1.0));
            let out = [ty * dz - tz * dy, tz * dx - tx * dz, tx * dy - ty * dx];
            if out[2] <= 0.0 {
                continue;
            }
            let lum = (0.62 + 0.38 * (out[1] * 0.8 - out[0] * 0.4)).clamp(0.3, 1.0) as f32;
            let mut q = BezPath::new();
            q.move_to(turn.at(a, 0.0));
            for p in [turn.at(b, 0.0), turn.at(b, -depth), turn.at(a, -depth)] {
                q.line_to(p);
            }
            q.close_path();
            let mid = a.midpoint(b) - turn.c;
            let z = turn.space(mid.x, mid.y, -depth / 2.0)[2];
            faces.push((z, q, Paint { r: paint.r * lum, g: paint.g * lum, b: paint.b * lum, a: paint.a }));
        }
    }
    faces.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (_, path, p) in faces {
        // A hair of line hides the seams between faces.
        let seam = Stroke { paint: p, width: 0.002, ..Stroke::default() };
        scene.push(Item::Path { shape: id, path, fill: Some(p), stroke: Some(seam) });
    }
}

// ---------------------------------------------------------------------------------------------
// The whole shape

fn bounds(items: &[Item]) -> Option<Rect> {
    let mut s = Scene::default();
    for i in items {
        s.push(i.clone());
    }
    s.content_bounds()
}

fn hash_items(kind: &str, items: &[Item], o: Point) -> Key {
    let mut key = Key::new(kind);
    for i in items {
        key.item(i, o);
    }
    key
}

/// A shadow with a blurred edge, or of another size than its shape.
pub(crate) fn shadow(doc: &Document, s: &Shape, parts: &[Part], scene: &mut Scene) {
    if num(doc, s, "ShdwPattern").round() as i64 <= 0 {
        return;
    }
    let off = Vec2::new(num(doc, s, "ShdwOffsetX").clamp(-2.0, 2.0), num(doc, s, "ShdwOffsetY").clamp(-2.0, 2.0));
    let base = own_color(doc, s, "ShdwForegnd").unwrap_or(Paint::BLACK);
    let paint = base.with_alpha(base.a * (1.0 - num(doc, s, "ShdwForegndTrans").clamp(0.0, 1.0) as f32));
    let soft = num(doc, s, "ShapeShdwBlur").clamp(0.0, 1.5);
    let size = num(doc, s, "ShapeShdwScaleFactor");
    let size = if size > 0.0 { size.clamp(0.05, 4.0) } else { 1.0 };
    let Some(b) = parts.iter().filter(|p| !p.no_fill).map(|p| p.path.bounding_box()).reduce(|a, b| a.union(b)) else { return };
    let place = match num(doc, s, "ShapeShdwType").round() as i64 {
        // Drawn inside, with the shape.
        3 => return,
        2 => {
            // Lying on the floor the shape stands on: slanted and shorter.
            let foot = Vec2::new(b.center().x, b.y0);
            let slant = num(doc, s, "ShapeShdwObliqueAngle").clamp(-1.3, 1.3).tan();
            let flat = Some(num(doc, s, "User.vcShdwHeight")).filter(|v| *v != 0.0).unwrap_or(1.0).clamp(-4.0, 4.0);
            Affine::translate(off + foot) * Affine::new([size, 0.0, slant * flat, size * flat, 0.0, 0.0]) * Affine::translate(-foot)
        }
        _ => {
            let c = b.center().to_vec2();
            Affine::translate(off + c) * Affine::scale(size) * Affine::translate(-c)
        }
    };
    let items: Vec<Item> = parts
        .iter()
        .filter(|p| !p.no_fill && p.shade == 0)
        .map(|p| Item::Path { shape: s.id, path: place * p.path.clone(), fill: Some(paint), stroke: None })
        .collect();
    if soft <= 0.0 {
        items.into_iter().for_each(|i| scene.push(i));
        return;
    }
    let Some(b) = bounds(&items) else { return };
    let mut key = hash_items("shadow", &items, b.origin());
    key.num(soft);
    let made = key.image(b.origin(), || {
        let v = canvas(b, soft * 1.2)?;
        let mut pm = layer(items, &v)?;
        blur(&mut pm, soft * v.scale * 0.5);
        Some((v.page_rect(), encode_png(&pm)?))
    });
    if let Some((rect, png)) = made {
        scene.push(Item::Image { shape: s.id, rect, png, clip: None });
    }
}

/// A shadow cast into the shape by its own edge.
fn inner_shadow(doc: &Document, s: &Shape, path: &BezPath, scene: &mut Scene) {
    if num(doc, s, "ShdwPattern").round() as i64 <= 0 || num(doc, s, "ShapeShdwType").round() as i64 != 3 {
        return;
    }
    let off = Vec2::new(num(doc, s, "ShdwOffsetX").clamp(-2.0, 2.0), num(doc, s, "ShdwOffsetY").clamp(-2.0, 2.0));
    let base = own_color(doc, s, "ShdwForegnd").unwrap_or(Paint::BLACK);
    let alpha = f64::from(base.a) * (1.0 - num(doc, s, "ShdwForegndTrans").clamp(0.0, 1.0));
    let soft = num(doc, s, "ShapeShdwBlur").clamp(0.0, 1.5);
    let b = path.bounding_box();
    let mut key = Key::new("inner");
    key.path(path, b.origin()).paint(base).num(alpha).num(soft).num(off.x).num(off.y);
    let made = key.image(b.origin(), || {
        let v = canvas(b, 0.02)?;
        // Room to blur in, or the edge of the picture would look like one of the shape.
        let pad = soft * 1.2 + off.x.abs().max(off.y.abs()) + 0.02;
        let extra = (pad * v.scale).ceil().min(600.0);
        let wide = View {
            origin: v.origin + Vec2::new(-extra / v.scale, extra / v.scale),
            scale: v.scale,
            width: v.width + 2 * extra as u32,
            height: v.height + 2 * extra as u32,
        };
        let hole = Item::Path { shape: s.id, path: Affine::translate(off) * path.clone(), fill: Some(Paint::BLACK), stroke: None };
        let mut pm = layer(vec![hole], &wide)?;
        blur(&mut pm, soft * v.scale * 0.5);
        let (w, e) = (pm.width() as usize, extra as usize);
        let src = pm.data();
        let out = paint_pixels(v.width, v.height, |x, y| {
            let i = ((y as usize + e) * w + x as usize + e) * 4 + 3;
            let inside = src.get(i).copied().unwrap_or(0);
            base.with_alpha((alpha * (1.0 - f64::from(inside) / 255.0)) as f32)
        })?;
        Some((v.page_rect(), encode_png(&out)?))
    });
    if let Some((rect, png)) = made {
        scene.push(Item::Image { shape: s.id, rect, png, clip: Some(path.clone()) });
    }
}

/// A glow: the outline stroked ever wider and fainter behind the shape.
pub(crate) fn glow(doc: &Document, s: &Shape, parts: &[Part], scene: &mut Scene) {
    // Drawings made before this had the size in a cell of their own.
    let (size, color) = if doc.cell(s, "GlowSize").is_some() { ("GlowSize", "GlowColor") } else { ("User.GlowSize", "User.GlowColor") };
    let size = num(doc, s, size).clamp(0.0, 1.5);
    if size <= 0.0 {
        return;
    }
    let base = own_color(doc, s, color).unwrap_or(Paint { r: 0.2, g: 0.5, b: 0.8, a: 1.0 });
    let faint = if doc.cell(s, "GlowColorTrans").is_some() { (1.0 - num(doc, s, "GlowColorTrans").clamp(0.0, 1.0)) * 0.22 } else { 0.13 };
    for p in parts.iter().filter(|p| !p.no_fill && p.shade == 0) {
        for i in (1..=5).rev() {
            let stroke = Stroke { paint: base.with_alpha(base.a * faint as f32), width: size * 2.0 * f64::from(i) / 5.0, ..Stroke::default() };
            scene.push(Item::Path { shape: s.id, path: p.path.clone(), fill: None, stroke: Some(stroke) });
        }
    }
}

fn reflection(doc: &Document, s: &Shape, items: &[Item], scene: &mut Scene) {
    let size = num(doc, s, "ReflectionSize").clamp(0.0, 1.0);
    let Some(b) = bounds(items).filter(|_| size > 0.0) else { return };
    let clear = num(doc, s, "ReflectionTrans").clamp(0.0, 1.0);
    let gap = num(doc, s, "ReflectionDist").clamp(0.0, 5.0);
    let soft = num(doc, s, "ReflectionBlur").clamp(0.0, 1.5);
    let mut key = hash_items("reflection", items, b.origin());
    key.num(size).num(clear).num(gap).num(soft);
    let made = key.image(b.origin(), || {
        let v = canvas(b, soft * 1.2 + 0.01)?;
        let mut pm = layer(items.to_vec(), &v)?;
        let (w, h) = (pm.width() as usize, pm.height() as usize);
        let src = pm.data().to_vec();
        let pad = (soft * 1.2 + 0.01) * v.scale;
        for (y, row) in pm.data_mut().chunks_exact_mut(w * 4).enumerate() {
            // Upside down, and fading away from the shape.
            let t = (y as f64 - pad) / (b.height() * v.scale * size).max(1.0);
            let k = (1.0 - t.max(0.0)).clamp(0.0, 1.0) * (1.0 - clear);
            let from = (h - 1 - y) * w * 4;
            for (o, i) in row.iter_mut().zip(src.get(from..from + w * 4).unwrap_or_default()) {
                *o = (f64::from(*i) * k) as u8;
            }
        }
        blur(&mut pm, soft * v.scale * 0.5);
        let r = v.page_rect();
        Some((r + Vec2::new(0.0, 2.0 * b.y0 - gap - r.y0 - r.y1), encode_png(&pm)?))
    });
    if let Some((rect, png)) = made {
        scene.push(Item::Image { shape: s.id, rect, png, clip: None });
    }
}

/// The drawing with its edge fading out over `size`.
fn soft_edges(id: ShapeId, items: Vec<Item>, size: f64) -> Vec<Item> {
    let Some(b) = bounds(&items) else { return items };
    let mut key = hash_items("soft", &items, b.origin());
    key.num(size);
    let kept = items.clone();
    let made = key.image(b.origin(), || {
        let v = canvas(b, 0.02)?;
        let mut pm = layer(items, &v)?;
        let d = depth_map(&pm);
        for (p, d) in pm.data_mut().as_chunks_mut::<4>().0.iter_mut().zip(d) {
            let t = (f64::from(d) / v.scale / size).clamp(0.0, 1.0);
            let k = t * t * (3.0 - 2.0 * t);
            for c in p {
                *c = (f64::from(*c) * k) as u8;
            }
        }
        Some((v.page_rect(), encode_png(&pm)?))
    });
    match made {
        Some((rect, png)) => vec![Item::Image { shape: id, rect, png, clip: None }],
        None => kept,
    }
}

/// A shape with effects. `picture` replaces the fill of an image, and `text` writes its words.
pub(crate) fn shape(
    doc: &Document,
    s: &Shape,
    parts: Vec<Part>,
    picture: Option<Item>,
    stroke: Option<Stroke>,
    text: impl FnOnce(&mut Scene),
    scene: &mut Scene,
) {
    let Some(b) = parts.iter().map(|p| p.path.bounding_box()).reduce(|a, b| a.union(b)).filter(|b| b.is_finite()) else {
        return text(scene);
    };
    let turn = Turn::of(doc, s, b);
    let turned: Vec<Part> = parts
        .iter()
        .map(|p| Part {
            path: turn.as_ref().map_or_else(|| p.path.clone(), |t| t.path(&p.path, 0.0)),
            no_fill: p.no_fill,
            no_line: p.no_line,
            shade: p.shade,
        })
        .collect();
    let int = |n: &str| num(doc, s, n).round() as i64;
    let size = |n: &str| num(doc, s, n).clamp(0.0, 20.0);
    let side = if turn.as_ref().is_none_or(Turn::front) { "Top" } else { "Bottom" };
    let look = Bevel {
        kind: int(&format!("Bevel{side}Type")),
        width: size(&format!("Bevel{side}Width")),
        height: size(&format!("Bevel{side}Height")),
        angle: num(doc, s, "BevelLightingAngle"),
        light: int("BevelLightingType"),
        material: int("BevelMaterialType"),
    };
    // The material only counts with a bevel, as the format says.
    let solid = int("BevelTopType") > 0 || int("BevelBottomType") > 0;
    let (_, _, clear) = if solid { material(look.material) } else { (0.0, 0.0, 0.0) };
    let wire = solid && look.material == 8;
    let ink = fill_ink(doc, s).filter(|_| !wire);
    let line = stroke.as_ref().map(|s| s.paint);

    let mut body = Scene::default();
    let depth = size("BevelDepthSize");
    if let Some(t) = turn.as_ref().filter(|_| depth > 0.0) {
        let own = match &ink {
            Some(Ink::Solid(p)) => *p,
            Some(Ink::Gradient { stops, .. }) => at_stop(stops, 0.5),
            Some(Ink::Pattern { paper, .. }) => *paper,
            None => Paint { r: 0.6, g: 0.6, b: 0.6, a: 1.0 },
        };
        let paint = own_color(doc, s, "BevelDepthColor").unwrap_or(own);
        sides(s.id, &parts, t, depth, paint.with_alpha(paint.a * (1.0 - clear)), &mut body);
    }
    let around = size("BevelContourSize");
    if around > 0.0 {
        let paint = own_color(doc, s, "BevelContourColor").unwrap_or(Paint::BLACK);
        let out = stroke.as_ref().map_or(0.0, |s| s.width / 2.0) + around / 2.0;
        for p in turned.iter().filter(|p| !p.no_fill && p.shade == 0) {
            let stroke = Stroke { paint, width: around, ..Stroke::default() };
            body.push(Item::Path { shape: s.id, path: aside(&p.path, out), fill: None, stroke: Some(stroke) });
        }
    }
    let pictured = picture.is_some();
    if let Some(p) = picture {
        body.push(p);
    }
    for p in &turned {
        if let Some(ink) = ink.as_ref().filter(|_| !p.no_fill && !pictured) {
            let ink = match ink {
                Ink::Solid(c) => {
                    let c = shaded(*c, line, p.shade);
                    Ink::Solid(c.with_alpha(c.a * (1.0 - clear)))
                }
                other => other.clone(),
            };
            fill_with(s.id, p.path.clone(), &ink, &mut body);
        }
        if !p.no_fill && p.shade == 0 {
            bevel(s.id, &p.path, &look, &mut body);
            inner_shadow(doc, s, &p.path, &mut body);
        }
        if let Some(st) = stroke.as_ref().filter(|_| !p.no_line) {
            line_with(doc, s, &p.path, st, &mut body);
        }
    }
    let soft = size("SoftEdgesSize").min(1.5);
    let mut items = body.items;
    if soft > 0.0 {
        items = soft_edges(s.id, items, soft);
    }
    let mut words = Scene::default();
    text(&mut words);
    let flat = doc.value(s, "KeepTextFlat").boolean();
    let tilt = turn.as_ref().filter(|_| !flat).map(Turn::affine);
    for mut i in words.items {
        if let (Item::Text { run, .. }, Some(t)) = (&mut i, tilt) {
            run.transform = t * run.transform;
        }
        items.push(i);
    }
    reflection(doc, s, &items, scene);
    glow(doc, s, &turned, scene);
    shadow(doc, s, &turned, scene);
    items.into_iter().for_each(|i| scene.push(i));
}
