//! Basic, arrow, decorative and mathematical shapes. Plain geometry written for this project:
//! polygons, arcs and curves as fractions of the shape's width and height, y up.

use super::{B, master};
use crate::Master;
use crate::cell::names;
use crate::shape::RowKind;

/// A quarter of an ellipse as a Bézier curve.
const K: f64 = 0.552_284_75;

impl B {
    /// A face in shadow over the outline: `shade` 1 is light and 2 dark.
    fn face(mut self, d: &str, shade: u8) -> B {
        self = self.path(d, false);
        if let Some(sec) = self.m.shape.geometry.as_mut().and_then(|g| g.last_mut()) {
            sec.shade = shade;
        }
        self
    }
    /// Outlines written as text: `M x y`, `L x y`, `C ax ay bx by x y` and `Z`, in fractions of
    /// width and height. Each call adds one geometry section.
    fn path(self, d: &str, no_fill: bool) -> B {
        let mut rows: Vec<(RowKind, Vec<String>)> = Vec::new();
        let mut words = d.split_whitespace();
        let mut start: Option<Vec<String>> = None;
        while let Some(op) = words.next() {
            let n = match op {
                "M" | "L" => 2,
                "C" => 6,
                _ => 0,
            };
            let v: Vec<String> = words.by_ref().take(n).map(str::to_string).collect();
            match op {
                "M" => {
                    start = Some(v.clone());
                    rows.push((RowKind::RelMoveTo, v));
                }
                "L" => rows.push((RowKind::RelLineTo, v)),
                // The row keeps the end point first, then the two controls.
                "C" => rows.push((RowKind::RelCubBezTo, v.iter().skip(4).chain(v.iter().take(4)).cloned().collect())),
                _ => rows.extend(start.clone().map(|s| (RowKind::RelLineTo, s))),
            }
        }
        self.rows_owned(&rows, no_fill)
    }
    /// A regular polygon of `n` corners, one of them up (`flat`: a side up), filling its box.
    fn ngon(self, n: usize, flat: bool) -> B {
        self.star(n, 1.0, flat)
    }
    /// A star of `n` points; `inner` is the radius of its inner corners (1: a plain polygon).
    fn star(self, n: usize, inner: f64, flat: bool) -> B {
        let plain = inner >= 1.0;
        let count = if plain { n } else { 2 * n };
        let turn = std::f64::consts::TAU / count as f64;
        let start = std::f64::consts::FRAC_PI_2 + if flat { turn / 2.0 } else { 0.0 };
        let pts: Vec<(f64, f64)> = (0..count)
            .map(|i| {
                let r = if !plain && i % 2 == 1 { inner } else { 1.0 };
                let a = start - turn * i as f64;
                (r * a.cos(), r * a.sin())
            })
            .collect();
        let side = |f: fn(f64, f64) -> f64, get: fn(&(f64, f64)) -> f64, from: f64| pts.iter().map(get).fold(from, f);
        let (x0, x1) = (side(f64::min, |p| p.0, 9.0), side(f64::max, |p| p.0, -9.0));
        let (y0, y1) = (side(f64::min, |p| p.1, 9.0), side(f64::max, |p| p.1, -9.0));
        let round = |v: f64| (v * 1e4).round() / 1e4;
        let fitted: Vec<(f64, f64)> = pts.iter().map(|p| (round((p.0 - x0) / (x1 - x0)), round((p.1 - y0) / (y1 - y0)))).collect();
        self.poly(&fitted, false)
    }
}

/// An ellipse centred at (x, y) with radii (a, b), as path text; `back` runs it the other way
/// (a hole).
fn oval(x: f64, y: f64, a: f64, b: f64, back: bool) -> String {
    let (ka, mut kb, mut b) = (a * K, b * K, b);
    if back {
        (kb, b) = (-kb, -b);
    }
    format!(
        "M {} {y} C {} {} {} {} {x} {} C {} {} {} {} {} {y} C {} {} {} {} {x} {} C {} {} {} {} {} {y} Z",
        x + a,
        x + a,
        y + kb,
        x + ka,
        y + b,
        y + b,
        x - ka,
        y + b,
        x - a,
        y + kb,
        x - a,
        x - a,
        y - kb,
        x - ka,
        y - b,
        y - b,
        x + ka,
        y - b,
        x + a,
        y - kb,
        x + a,
    )
}

/// The basic shapes, in the order the gallery shows them (the first ones come from `basic`).
pub(super) fn basic() -> Vec<Master> {
    let s = "basic";
    let new = |id: &str, en: &str, es: &str, w: f64, h: f64| master(id, s, en, es, "", w, h);
    vec![
        new("basic.rightTriangle", "Right triangle", "Triángulo rectángulo", 1.0, 0.85)
            .poly(&[(0.0, 0.0), (1.0, 0.0), (0.0, 1.0)], false)
            .sides()
            .done(),
        new("basic.turnedTriangle", "Turned triangle", "Triángulo girado", 0.85, 1.0)
            .poly(&[(1.0, 0.0), (1.0, 1.0), (0.0, 0.5)], false)
            .sides()
            .done(),
        new("basic.heptagon", "Heptagon", "Heptágono", 1.0, 0.98).ngon(7, false).sides().done(),
        new("basic.octagon", "Octagon", "Octágono", 1.0, 1.0).ngon(8, true).sides().done(),
        new("basic.decagon", "Decagon", "Decágono", 1.0, 0.95).ngon(10, true).sides().done(),
        new("basic.cylinder", "Cylinder", "Cilindro", 0.8, 1.0)
            .path("M 0 0.88 L 0 0.12 C 0 -0.04 1 -0.04 1 0.12 L 1 0.88 C 1 1.04 0 1.04 0 0.88 Z", false)
            .path("M 0 0.88 C 0 0.72 1 0.72 1 0.88", true)
            .sides()
            .kw(&["can", "lata", "base de datos"])
            .done(),
        new("basic.parallelogram", "Parallelogram", "Paralelogramo", 1.2, 0.75)
            .poly(&[(0.0, 0.0), (0.78, 0.0), (1.0, 1.0), (0.22, 1.0)], false)
            .sides()
            .done(),
        new("basic.trapezoid", "Trapezoid", "Trapecio", 1.1, 0.75).poly(&[(0.0, 0.0), (1.0, 0.0), (0.78, 1.0), (0.22, 1.0)], false).sides().done(),
        new("basic.rhombus", "Diamond", "Rombo", 1.0, 1.0)
            .poly(&[(0.5, 0.0), (1.0, 0.5), (0.5, 1.0), (0.0, 0.5)], false)
            .sides()
            .kw(&["diamante"])
            .done(),
        new("basic.cross", "Cross", "Cruz", 1.0, 1.0).path(PLUS, false).sides().kw(&["cruz", "plus"]).done(),
        new("basic.chevron", "Chevron", "Comillas", 1.0, 0.75)
            .poly(&[(0.0, 0.0), (0.68, 0.0), (1.0, 0.5), (0.68, 1.0), (0.0, 1.0), (0.32, 0.5)], false)
            .sides()
            .kw(&["cheurón", "paso", "fase"])
            .done(),
        new("basic.cube", "Cube", "Cubo", 1.0, 1.0)
            .poly(&[(0.0, 0.0), (0.76, 0.0), (1.0, 0.24), (1.0, 1.0), (0.24, 1.0), (0.0, 0.76)], false)
            .face("M 0 0.76 L 0.24 1 L 1 1 L 0.76 0.76 Z", 1)
            .face("M 0.76 0.76 L 1 1 L 1 0.24 L 0.76 0 Z", 2)
            .sides()
            .done(),
        new("basic.drop", "Drop", "Gota", 0.8, 1.0)
            .path("M 0.5 1 C 0.42 0.8 0 0.62 0 0.36 C 0 0.12 0.24 0 0.5 0 C 0.76 0 1 0.12 1 0.36 C 1 0.62 0.58 0.8 0.5 1 Z", false)
            .sides()
            .kw(&["soltar", "agua", "lágrima"])
            .done(),
        new("basic.halfCircle", "Semicircle", "Semicírculo", 1.0, 0.5).path(HALF, false).sides().done(),
        new("basic.halfEllipse", "Half ellipse", "Semielipse", 1.0, 0.3).path(HALF, false).sides().done(),
        new("basic.cone", "Cone", "Cono", 0.85, 1.0)
            .path("M 0 0.12 C 0 -0.04 1 -0.04 1 0.12 L 0.5 1 Z", false)
            .path("M 0 0.12 C 0 0.28 1 0.28 1 0.12", true)
            .sides()
            .done(),
        new("basic.truncatedCone", "Truncated cone", "Cono truncado", 0.9, 0.9)
            .path("M 0 0.12 C 0 -0.04 1 -0.04 1 0.12 L 0.76 0.92 C 0.76 1.03 0.24 1.03 0.24 0.92 Z", false)
            .face("M 0.24 0.92 C 0.24 0.81 0.76 0.81 0.76 0.92 C 0.76 1.03 0.24 1.03 0.24 0.92 Z", 1)
            .sides()
            .done(),
        new("basic.pyramid", "Pyramid", "Pirámide", 1.0, 0.95)
            .poly(&[(0.0, 0.16), (0.62, 0.0), (1.0, 0.24), (0.5, 1.0)], false)
            .face("M 0.62 0 L 1 0.24 L 0.5 1 Z", 2)
            .sides()
            .done(),
        new("basic.donut", "Ring", "Anillo", 1.0, 1.0)
            .path(&format!("{} {}", oval(0.5, 0.5, 0.5, 0.5, false), oval(0.5, 0.5, 0.3, 0.3, true)), false)
            .sides()
            .kw(&["dona", "donut"])
            .done(),
        new("basic.cutRectangle", "Cut corners", "Esquinas cortadas", 1.0, 0.75)
            .poly(&[(0.12, 0.0), (0.88, 0.0), (1.0, 0.16), (1.0, 0.84), (0.88, 1.0), (0.12, 1.0), (0.0, 0.84), (0.0, 0.16)], false)
            .sides()
            .done(),
    ]
}

const PLUS: &str = "M 0.34 0 L 0.66 0 L 0.66 0.34 L 1 0.34 L 1 0.66 L 0.66 0.66 L 0.66 1 L 0.34 1 L 0.34 0.66 L 0 0.66 L 0 0.34 L 0.34 0.34 Z";
const HALF: &str = "M 0 0 L 1 0 C 1 0.5523 0.7761 1 0.5 1 C 0.2239 1 0 0.5523 0 0 Z";

pub(super) fn arrows() -> Vec<Master> {
    let s = "arrows";
    let new = |id: &str, en: &str, es: &str, w: f64, h: f64| master(id, s, en, es, "", w, h).kw(&["arrow", "flecha"]);
    vec![
        new("arrow.right", "Right arrow", "Flecha derecha", 1.4, 0.75)
            .poly(&[(0.0, 0.27), (0.62, 0.27), (0.62, 0.0), (1.0, 0.5), (0.62, 1.0), (0.62, 0.73), (0.0, 0.73)], false)
            .sides()
            .done(),
        new("arrow.left", "Left arrow", "Flecha izquierda", 1.4, 0.75)
            .poly(&[(1.0, 0.27), (0.38, 0.27), (0.38, 0.0), (0.0, 0.5), (0.38, 1.0), (0.38, 0.73), (1.0, 0.73)], false)
            .sides()
            .done(),
        new("arrow.up", "Up arrow", "Flecha arriba", 0.75, 1.4)
            .poly(&[(0.27, 0.0), (0.73, 0.0), (0.73, 0.62), (1.0, 0.62), (0.5, 1.0), (0.0, 0.62), (0.27, 0.62)], false)
            .sides()
            .done(),
        new("arrow.down", "Down arrow", "Flecha abajo", 0.75, 1.4)
            .poly(&[(0.27, 1.0), (0.73, 1.0), (0.73, 0.38), (1.0, 0.38), (0.5, 0.0), (0.0, 0.38), (0.27, 0.38)], false)
            .sides()
            .done(),
        new("arrow.leftRight", "Left-right arrow", "Flecha izquierda y derecha", 1.6, 0.75)
            .poly(
                &[(0.0, 0.5), (0.26, 0.0), (0.26, 0.27), (0.74, 0.27), (0.74, 0.0), (1.0, 0.5), (0.74, 1.0), (0.74, 0.73), (0.26, 0.73), (0.26, 1.0)],
                false,
            )
            .sides()
            .done(),
        new("arrow.upDown", "Up-down arrow", "Flecha arriba y abajo", 0.75, 1.6)
            .poly(
                &[(0.5, 0.0), (1.0, 0.26), (0.73, 0.26), (0.73, 0.74), (1.0, 0.74), (0.5, 1.0), (0.0, 0.74), (0.27, 0.74), (0.27, 0.26), (0.0, 0.26)],
                false,
            )
            .sides()
            .done(),
        new("arrow.quad", "Four-way arrow", "Flecha en cuatro direcciones", 1.3, 1.3)
            .path(
                "M 0.5 0 L 0.66 0.18 L 0.57 0.18 L 0.57 0.43 L 0.82 0.43 L 0.82 0.34 L 1 0.5 L 0.82 0.66 L 0.82 0.57 L 0.57 0.57 L 0.57 0.82 L 0.66 0.82 \
                 L 0.5 1 L 0.34 0.82 L 0.43 0.82 L 0.43 0.57 L 0.18 0.57 L 0.18 0.66 L 0 0.5 L 0.18 0.34 L 0.18 0.43 L 0.43 0.43 L 0.43 0.18 L 0.34 0.18 Z",
                false,
            )
            .sides()
            .done(),
        new("arrow.notched", "Notched arrow", "Flecha con muesca", 1.4, 0.75)
            .poly(&[(0.0, 0.27), (0.62, 0.27), (0.62, 0.0), (1.0, 0.5), (0.62, 1.0), (0.62, 0.73), (0.0, 0.73), (0.14, 0.5)], false)
            .sides()
            .done(),
        new("arrow.pentagon", "Pentagon arrow", "Flecha pentagonal", 1.4, 0.6)
            .poly(&[(0.0, 0.0), (0.76, 0.0), (1.0, 0.5), (0.76, 1.0), (0.0, 1.0)], false)
            .sides()
            .kw(&["paso", "fase"])
            .done(),
        new("arrow.chevron", "Chevron arrow", "Flecha de comillas", 1.4, 0.6)
            .poly(&[(0.0, 0.0), (0.76, 0.0), (1.0, 0.5), (0.76, 1.0), (0.0, 1.0), (0.24, 0.5)], false)
            .sides()
            .kw(&["paso", "fase"])
            .done(),
        new("arrow.bent", "Bent arrow", "Flecha doblada", 1.1, 1.1)
            .path("M 0 0 L 0.22 0 L 0.22 0.42 C 0.22 0.55 0.3 0.62 0.42 0.62 L 0.68 0.62 L 0.68 0.46 L 1 0.73 L 0.68 1 L 0.68 0.84 L 0.4 0.84 C 0.16 0.84 0 0.68 0 0.44 Z", false)
            .sides()
            .done(),
        new("arrow.uTurn", "U-turn arrow", "Flecha en U", 1.1, 1.1)
            .path(
                "M 0 0 L 0.22 0 L 0.22 0.58 C 0.22 0.7 0.29 0.77 0.4 0.77 C 0.51 0.77 0.58 0.7 0.58 0.58 L 0.58 0.42 L 0.42 0.42 L 0.71 0.1 L 1 0.42 L 0.82 0.42 \
                 L 0.82 0.58 C 0.82 0.84 0.65 1 0.41 1 C 0.17 1 0 0.84 0 0.58 Z",
                false,
            )
            .sides()
            .done(),
        new("arrow.curved", "Curved arrow", "Flecha curva", 1.3, 0.9)
            .path("M 0 0 C 0.06 0.5 0.34 0.74 0.66 0.74 L 0.66 1 L 1 0.62 L 0.66 0.24 L 0.66 0.48 C 0.4 0.48 0.16 0.34 0 0 Z", false)
            .sides()
            .done(),
        new("arrow.cycle", "Circular arrow", "Flecha circular", 1.1, 1.1)
            .path(
                "M 0.5 0 C 0.22 0 0 0.22 0 0.5 C 0 0.78 0.22 1 0.5 1 C 0.66 1 0.8 0.93 0.89 0.82 L 1 0.92 L 0.98 0.56 L 0.63 0.6 L 0.75 0.7 \
                 C 0.69 0.77 0.6 0.81 0.5 0.81 C 0.33 0.81 0.19 0.67 0.19 0.5 C 0.19 0.33 0.33 0.19 0.5 0.19 C 0.6 0.19 0.69 0.24 0.75 0.31 L 0.9 0.19 C 0.8 0.07 0.66 0 0.5 0 Z",
                false,
            )
            .sides()
            .kw(&["ciclo", "actualizar"])
            .done(),
        new("arrow.callout", "Arrow box", "Cuadro con flecha", 1.5, 0.9)
            .poly(&[(0.0, 0.0), (0.66, 0.0), (0.66, 0.38), (0.8, 0.38), (0.8, 0.2), (1.0, 0.5), (0.8, 0.8), (0.8, 0.62), (0.66, 0.62), (0.66, 1.0), (0.0, 1.0)], false)
            .sides()
            .cell("TxtPinX", "=Width*0.33")
            .cell("TxtPinY", "=Height*0.5")
            .cell("TxtWidth", "=Width*0.66")
            .cell("TxtHeight", "=Height")
            .done(),
    ]
}

pub(super) fn decorative() -> Vec<Master> {
    let s = "decorative";
    let new = |id: &str, en: &str, es: &str, w: f64, h: f64| master(id, s, en, es, "", w, h);
    // A short sentence keeps each outline readable here.
    let rays: String = (0..12)
        .map(|i| {
            let at = |r: f64, turn: f64| {
                let a = std::f64::consts::TAU * (f64::from(i) + turn) / 12.0;
                format!("{:.4} {:.4}", 0.5 + r * a.cos(), 0.5 + r * a.sin())
            };
            format!("M {} L {} L {} Z ", at(0.35, -0.3), at(0.5, 0.0), at(0.35, 0.3))
        })
        .collect();
    vec![
        new("decor.star4", "4-point star", "Estrella de 4 puntas", 1.0, 1.0).star(4, 0.4, false).sides().kw(&["star"]).done(),
        new("decor.star6", "6-point star", "Estrella de 6 puntas", 0.9, 1.0).star(6, 0.58, false).sides().kw(&["star"]).done(),
        new("decor.star8", "8-point star", "Estrella de 8 puntas", 1.0, 1.0).star(8, 0.7, false).sides().kw(&["star"]).done(),
        new("decor.burst", "Burst", "Destello", 1.1, 1.1).star(16, 0.78, false).sides().kw(&["sello", "oferta"]).done(),
        new("decor.heart", "Heart", "Corazón", 1.0, 0.9)
            .path("M 0.5 0 C 0.35 0.2 0 0.42 0 0.72 C 0 0.9 0.13 1 0.27 1 C 0.38 1 0.46 0.93 0.5 0.83 C 0.54 0.93 0.62 1 0.73 1 C 0.87 1 1 0.9 1 0.72 C 1 0.42 0.65 0.2 0.5 0 Z", false)
            .sides()
            .done(),
        new("decor.moon", "Moon", "Luna", 0.7, 1.0)
            .path("M 1 0.04 C 0.9 0.01 0.8 0 0.7 0 C 0.31 0 0 0.22 0 0.5 C 0 0.78 0.31 1 0.7 1 C 0.8 1 0.9 0.99 1 0.96 C 0.7 0.88 0.5 0.7 0.5 0.5 C 0.5 0.3 0.7 0.12 1 0.04 Z", false)
            .sides()
            .done(),
        new("decor.sun", "Sun", "Sol", 1.1, 1.1).path(&oval(0.5, 0.5, 0.29, 0.29, false), false).path(rays.trim(), false).sides().done(),
        new("decor.lightning", "Lightning bolt", "Rayo", 0.8, 1.1)
            .poly(&[(0.244, 0.0), (0.439, 0.4), (0.0, 0.4), (0.415, 1.0), (0.902, 1.0), (0.585, 0.6), (1.0, 0.6)], false)
            .sides()
            .done(),
        new("decor.cloud", "Cloud", "Nube", 1.3, 0.85)
            .path(
                "M 0.24 0.05 C 0.08 0.05 0 0.16 0 0.3 C 0 0.43 0.07 0.53 0.17 0.55 C 0.17 0.75 0.27 0.88 0.4 0.88 C 0.45 0.96 0.52 1 0.6 1 \
                 C 0.74 1 0.84 0.87 0.84 0.7 C 0.94 0.66 1 0.54 1 0.38 C 1 0.18 0.9 0.05 0.76 0.05 Z",
                false,
            )
            .sides()
            .done(),
        new("decor.smile", "Smiley face", "Cara sonriente", 1.0, 1.0)
            .path(&oval(0.5, 0.5, 0.5, 0.5, false), false)
            .path(&format!("{} {}", oval(0.34, 0.64, 0.05, 0.075, false), oval(0.66, 0.64, 0.05, 0.075, false)), true)
            .path("M 0.24 0.38 C 0.34 0.14 0.66 0.14 0.76 0.38", true)
            .sides()
            .done(),
        new("decor.ribbon", "Banner", "Cinta", 1.7, 0.6)
            .path("M 0 0 L 0.24 0 L 0.24 0.22 L 0.76 0.22 L 0.76 0 L 1 0 L 0.92 0.39 L 1 0.78 L 0.84 0.78 L 0.84 1 L 0.16 1 L 0.16 0.78 L 0 0.78 L 0.08 0.39 Z", false)
            .path("M 0.16 0.78 L 0.16 0.22 L 0.24 0.22 M 0.84 0.78 L 0.84 0.22 L 0.76 0.22", true)
            .sides()
            .kw(&["listón", "banner"])
            .done(),
        new("decor.plaque", "Plaque", "Placa", 1.2, 0.8)
            .path(
                "M 0.12 0 L 0.88 0 C 0.88 0.1 0.93 0.18 1 0.18 L 1 0.82 C 0.93 0.82 0.88 0.9 0.88 1 L 0.12 1 C 0.12 0.9 0.07 0.82 0 0.82 L 0 0.18 C 0.07 0.18 0.12 0.1 0.12 0 Z",
                false,
            )
            .sides()
            .done(),
        new("decor.frame", "Frame", "Marco", 1.2, 0.9).path("M 0 0 L 1 0 L 1 1 L 0 1 Z M 0.1 0.13 L 0.1 0.87 L 0.9 0.87 L 0.9 0.13 Z", false).sides().done(),
        new("decor.wave", "Wave", "Onda", 1.4, 0.7).path("M 0 0.12 C 0.3 -0.14 0.65 0.36 1 0.12 L 1 0.88 C 0.65 1.12 0.3 0.62 0 0.88 Z", false).sides().kw(&["bandera"]).done(),
        new("decor.flower", "Flower", "Flor", 1.0, 1.0)
            .path(
                "M 0.5 0.5 C 0.2 0.32 0.32 0 0.5 0 C 0.68 0 0.8 0.32 0.5 0.5 C 0.68 0.2 1 0.32 1 0.5 C 1 0.68 0.68 0.8 0.5 0.5 \
                 C 0.8 0.68 0.68 1 0.5 1 C 0.32 1 0.2 0.68 0.5 0.5 C 0.32 0.8 0 0.68 0 0.5 C 0 0.32 0.32 0.2 0.5 0.5 Z",
                false,
            )
            .sides()
            .done(),
    ]
}

pub(super) fn math() -> Vec<Master> {
    let s = "math";
    let new = |id: &str, en: &str, es: &str, w: f64, h: f64| master(id, s, en, es, "", w, h);
    let slice = |quarters: usize| {
        // Clockwise from the top.
        let steps = [
            format!("C {} 1 1 {} 1 0.5 ", 0.5 + K / 2.0, 0.5 + K / 2.0),
            format!("C 1 {} {} 0 0.5 0 ", 0.5 - K / 2.0, 0.5 + K / 2.0),
            format!("C {} 0 0 {} 0 0.5 ", 0.5 - K / 2.0, 0.5 - K / 2.0),
        ];
        format!("M 0.5 0.5 L 0.5 1 {}Z", steps.iter().take(quarters).map(String::as_str).collect::<String>())
    };
    let line = |b: B| b.cell(names::FILL_PATTERN, "0");
    vec![
        new("math.plus", "Plus sign", "Signo más", 0.9, 0.9).path(PLUS, false).sides().kw(&["suma"]).done(),
        new("math.minus", "Minus sign", "Signo menos", 0.9, 0.28).rect().sides().kw(&["resta"]).done(),
        new("math.multiply", "Multiplication sign", "Signo de multiplicación", 0.9, 0.9)
            .path("M 0.2 0 L 0.5 0.3 L 0.8 0 L 1 0.2 L 0.7 0.5 L 1 0.8 L 0.8 1 L 0.5 0.7 L 0.2 1 L 0 0.8 L 0.3 0.5 L 0 0.2 Z", false)
            .sides()
            .kw(&["por"])
            .done(),
        new("math.divide", "Division sign", "Signo de división", 0.9, 0.9)
            .path("M 0 0.39 L 1 0.39 L 1 0.61 L 0 0.61 Z", false)
            .path(&oval(0.5, 0.87, 0.13, 0.13, false), false)
            .path(&oval(0.5, 0.13, 0.13, 0.13, false), false)
            .sides()
            .done(),
        new("math.equal", "Equal sign", "Signo igual", 0.9, 0.65)
            .path("M 0 0.1 L 1 0.1 L 1 0.4 L 0 0.4 Z", false)
            .path("M 0 0.6 L 1 0.6 L 1 0.9 L 0 0.9 Z", false)
            .sides()
            .done(),
        new("math.notEqual", "Not equal sign", "Signo distinto", 0.9, 0.9)
            .path("M 0 0.24 L 0.33 0.24 L 0.22 0 L 0.4 0 L 0.51 0.24 L 1 0.24 L 1 0.42 L 0.59 0.42 L 0.66 0.58 L 1 0.58 L 1 0.76 L 0.74 0.76 L 0.85 1 L 0.67 1 L 0.56 0.76 L 0 0.76 L 0 0.58 L 0.48 0.58 L 0.41 0.42 L 0 0.42 Z", false)
            .sides()
            .done(),
        new("math.sum", "Summation", "Sumatoria", 0.85, 1.0)
            .poly(&[(0.0, 0.0), (1.0, 0.0), (1.0, 0.22), (0.94, 0.22), (0.88, 0.1), (0.3, 0.1), (0.68, 0.52), (0.32, 0.9), (0.86, 0.9), (0.9, 0.8), (0.96, 0.8), (0.96, 1.0), (0.02, 1.0), (0.02, 0.92), (0.42, 0.5), (0.0, 0.08)], false)
            .sides()
            .done(),
        line(new("math.brackets", "Brackets", "Corchetes", 1.2, 0.9)).path("M 0.12 0 L 0 0 L 0 1 L 0.12 1 M 0.88 0 L 1 0 L 1 1 L 0.88 1", true).sides().done(),
        line(new("math.braces", "Braces", "Llaves", 1.2, 0.9))
            .path(
                "M 0.13 0 C 0.03 0 0.09 0.5 0 0.5 C 0.09 0.5 0.03 1 0.13 1 M 0.87 0 C 0.97 0 0.91 0.5 1 0.5 C 0.91 0.5 0.97 1 0.87 1",
                true,
            )
            .sides()
            .done(),
        line(new("math.parentheses", "Parentheses", "Paréntesis", 1.2, 0.9)).path("M 0.13 0 C -0.04 0.3 -0.04 0.7 0.13 1 M 0.87 0 C 1.04 0.3 1.04 0.7 0.87 1", true).sides().done(),
        new("math.quarter", "Quarter of a circle", "Cuarto de círculo", 0.8, 0.8).path("M 0 0 L 1 0 C 1 0.5523 0.5523 1 0 1 Z", false).sides().done(),
        new("math.pie1", "Pie, one quarter", "Gráfico circular, un cuarto", 1.0, 1.0).path(&oval(0.5, 0.5, 0.5, 0.5, false), true).path(&slice(1), false).sides().kw(&["pie", "sector"]).done(),
        new("math.pie2", "Pie, half", "Gráfico circular, mitad", 1.0, 1.0).path(&oval(0.5, 0.5, 0.5, 0.5, false), true).path(&slice(2), false).sides().kw(&["pie", "sector"]).done(),
        new("math.pie3", "Pie, three quarters", "Gráfico circular, tres cuartos", 1.0, 1.0).path(&oval(0.5, 0.5, 0.5, 0.5, false), true).path(&slice(3), false).sides().kw(&["pie", "sector"]).done(),
        line(new("math.axes", "Axes", "Ejes", 1.4, 1.1)).path("M 0 1 L 0 0 L 1 0 M -0.03 0.93 L 0 1 L 0.03 0.93 M 0.95 0.04 L 1 0 L 0.95 -0.04", true).sides().kw(&["x", "y", "gráfico"]).done(),
        new("math.bars", "Bar chart", "Gráfico de barras", 1.2, 0.9)
            .path("M 0.06 0 L 0.26 0 L 0.26 0.45 L 0.06 0.45 Z", false)
            .path("M 0.4 0 L 0.6 0 L 0.6 0.95 L 0.4 0.95 Z", false)
            .path("M 0.74 0 L 0.94 0 L 0.94 0.7 L 0.74 0.7 Z", false)
            .path("M 0 0 L 1 0", true)
            .sides()
            .kw(&["columnas"])
            .done(),
        line(new("math.trend", "Line chart", "Gráfico de líneas", 1.2, 0.9)).path("M 0 1 L 0 0 L 1 0 M 0.08 0.2 L 0.34 0.55 L 0.58 0.38 L 0.92 0.88", true).sides().kw(&["tendencia"]).done(),
    ]
}

#[cfg(test)]
mod tests {
    use crate::stencils::all;
    use crate::{Document, Shape, ShapeId, local_path};
    use visiocraft_geom::kurbo::Shape as _;

    /// Every new shape fills its box: nothing outside it and nothing left empty.
    #[test]
    fn the_new_shapes_fill_their_box() {
        let doc = Document::new();
        let new = all()
            .into_iter()
            .filter(|m| matches!(m.stencil.as_str(), "arrows" | "decorative" | "math") || m.stencil == "basic" && !m.shape.kind.is_one_d());
        let mut n = 0;
        for m in new {
            n += 1;
            let mut s = Shape::new(ShapeId(1), m.shape.kind);
            s.master = Some(m.id.clone());
            let path = local_path(&doc, &s);
            let b = path.bounding_box();
            let (w, h) = (doc.num(&s, "Width"), doc.num(&s, "Height"));
            // Only the constant outlines are checked: formula cells need the recalculation.
            let rows: Vec<_> = m.shape.geometry.iter().flatten().flat_map(|g| &g.rows).collect();
            if rows.is_empty() || rows.iter().any(|r| !r.name().starts_with("Rel")) {
                continue;
            }
            let near = |a: f64, b: f64| (a - b).abs() < 0.07;
            assert!(b.is_finite() && near(b.x0, 0.0) && near(b.x1, w), "{}: x {b:?} in {w}×{h}", m.id);
            assert!(near(b.y0, 0.0) && near(b.y1, h), "{}: y {b:?} in {w}×{h}", m.id);
        }
        assert!(n > 70, "{n} shapes");
    }
}
