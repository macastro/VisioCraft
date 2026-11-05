//! DXF export (ASCII, AutoCAD R12 / AC1009 — the most widely read flavour), written from the
//! published DXF reference: polylines for outlines, TEXT for labels, one layer per kind
//! (`VC_SHAPES`, `VC_CONNECTORS`, `VC_TEXT`) or per VisioCraft layer.

use std::fmt::Write as _;

use visiocraft_doc::kurbo::{Affine, BezPath, PathEl, Point};
use visiocraft_doc::{Document, Page, ShapeKind};
use visiocraft_render::{Item, Paint, SceneOptions, build};

/// Nearest AutoCAD colour index (1–9) for a paint.
fn aci(p: &Paint) -> u8 {
    const BASIC: [(u8, [f32; 3]); 9] = [
        (1, [1.0, 0.0, 0.0]),
        (2, [1.0, 1.0, 0.0]),
        (3, [0.0, 1.0, 0.0]),
        (4, [0.0, 1.0, 1.0]),
        (5, [0.0, 0.0, 1.0]),
        (6, [1.0, 0.0, 1.0]),
        (7, [0.0, 0.0, 0.0]),
        (8, [0.5, 0.5, 0.5]),
        (9, [0.75, 0.75, 0.75]),
    ];
    let d = |c: [f32; 3]| (c[0] - p.r).powi(2) + (c[1] - p.g).powi(2) + (c[2] - p.b).powi(2);
    BASIC.iter().min_by(|a, b| d(a.1).total_cmp(&d(b.1))).map(|x| x.0).unwrap_or(7)
}

fn num(v: f64) -> String {
    if !v.is_finite() {
        return "0".into();
    }
    let r = (v * 1e6).round() / 1e6;
    if r == 0.0 { "0.0".into() } else { format!("{r}") }
}

fn layer_name(s: &str) -> String {
    let n: String =
        s.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c.to_ascii_uppercase() } else { '_' }).take(31).collect();
    if n.is_empty() { "0".into() } else { n }
}

/// Polylines (flattened) of a path, with whether each is closed.
fn polylines(p: &BezPath, tol: f64) -> Vec<(Vec<Point>, bool)> {
    let mut out: Vec<(Vec<Point>, bool)> = Vec::new();
    let mut cur: Vec<Point> = Vec::new();
    visiocraft_doc::kurbo::flatten(p, tol, |el| match el {
        PathEl::MoveTo(a) => {
            if cur.len() > 1 {
                out.push((std::mem::take(&mut cur), false));
            }
            cur = vec![a];
        }
        PathEl::LineTo(a) => cur.push(a),
        PathEl::ClosePath if cur.len() > 1 => {
            if cur.first() == cur.last() {
                cur.pop();
            }
            out.push((std::mem::take(&mut cur), true));
        }
        _ => {}
    });
    if cur.len() > 1 {
        out.push((cur, false));
    }
    out
}

/// The DXF of a page. With `world`, coordinates are in the page's drawing scale and unit
/// (a 1:100 floor plan comes out in real metres); otherwise in inches.
pub fn dxf(doc: &Document, page: &Page, world: bool) -> String {
    let scene = build(doc, page, &SceneOptions { printing: true, ..SceneOptions::default() });
    let (k, units) = if world {
        let s = page.scale;
        (s.unit.from_internal(s.to_drawing(visiocraft_units::Unit::In.to_internal(1.0))), s.unit)
    } else {
        (1.0, visiocraft_units::Unit::In)
    };
    let t = Affine::scale(k);
    // $INSUNITS: 1 in, 2 ft, 4 mm, 5 cm, 6 m.
    let insunits = match units.suffix() {
        "ft" | "'" => 2,
        "mm" => 4,
        "cm" => 5,
        "m" => 6,
        _ => 1,
    };
    let mut layers: Vec<String> = vec!["0".into(), "VC_SHAPES".into(), "VC_CONNECTORS".into(), "VC_TEXT".into()];
    let mut ents = String::new();
    let layer_of = |id| -> String {
        let Some(s) = page.shape(id) else { return "VC_SHAPES".into() };
        if let Some(l) = s.layers.first().and_then(|i| page.layers.get(*i as usize)) {
            return layer_name(&l.name);
        }
        match s.kind {
            ShapeKind::Connector => "VC_CONNECTORS".into(),
            _ => "VC_SHAPES".into(),
        }
    };
    for item in scene.items.iter().take(500_000) {
        match item {
            Item::Path { shape, path, fill, stroke } => {
                let Some(paint) = stroke.as_ref().map(|s| s.paint).or(*fill) else { continue };
                let layer = layer_of(*shape);
                if !layers.contains(&layer) {
                    layers.push(layer.clone());
                }
                for (pts, closed) in polylines(&(t * path.clone()), 0.005 * k.max(1e-9)) {
                    let _ = write!(
                        ents,
                        "0\nPOLYLINE\n8\n{layer}\n62\n{}\n66\n1\n10\n0.0\n20\n0.0\n30\n0.0\n70\n{}\n",
                        aci(&paint),
                        if closed { 1 } else { 0 }
                    );
                    for p in pts.iter().take(100_000) {
                        let _ = write!(ents, "0\nVERTEX\n8\n{layer}\n10\n{}\n20\n{}\n30\n0.0\n", num(p.x), num(p.y));
                    }
                    let _ = write!(ents, "0\nSEQEND\n8\n{layer}\n");
                }
            }
            Item::Text { run, .. } => {
                let m = (t * run.transform).as_coeffs();
                let origin = Point::new(m[4], m[5]);
                let scale_x = (m[0] * m[0] + m[1] * m[1]).sqrt();
                let angle = m[1].atan2(m[0]).to_degrees();
                // Cap height ≈ 0.7 em.
                let h = run.size * 0.7 * scale_x;
                let text: String = run.text.chars().filter(|c| !c.is_control()).take(250).collect();
                if text.trim().is_empty() {
                    continue;
                }
                let _ = write!(
                    ents,
                    "0\nTEXT\n8\nVC_TEXT\n62\n{}\n10\n{}\n20\n{}\n30\n0.0\n40\n{}\n1\n{}\n50\n{}\n",
                    aci(&run.paint),
                    num(origin.x),
                    num(origin.y),
                    num(h),
                    text,
                    num(angle)
                );
            }
            Item::Image { rect, .. } => {
                let r = t.transform_rect_bbox(*rect);
                let _ = write!(ents, "0\nPOLYLINE\n8\nVC_SHAPES\n62\n8\n66\n1\n10\n0.0\n20\n0.0\n30\n0.0\n70\n1\n");
                for p in [Point::new(r.x0, r.y0), Point::new(r.x1, r.y0), Point::new(r.x1, r.y1), Point::new(r.x0, r.y1)] {
                    let _ = write!(ents, "0\nVERTEX\n8\nVC_SHAPES\n10\n{}\n20\n{}\n30\n0.0\n", num(p.x), num(p.y));
                }
                let _ = write!(ents, "0\nSEQEND\n8\nVC_SHAPES\n");
            }
        }
    }
    let (w, h) = (page.width * k, page.height * k);
    let mut out = String::new();
    let _ = write!(
        out,
        "999\nVisioCraft\n0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1009\n9\n$INSUNITS\n70\n{insunits}\n9\n$EXTMIN\n10\n0.0\n20\n0.0\n30\n0.0\n9\n$EXTMAX\n10\n{}\n20\n{}\n30\n0.0\n0\nENDSEC\n",
        num(w),
        num(h)
    );
    let _ = write!(out, "0\nSECTION\n2\nTABLES\n0\nTABLE\n2\nLAYER\n70\n{}\n", layers.len());
    for l in &layers {
        let _ = write!(out, "0\nLAYER\n2\n{l}\n70\n0\n62\n7\n6\nCONTINUOUS\n");
    }
    let _ = write!(out, "0\nENDTAB\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n{ents}0\nENDSEC\n0\nEOF\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use visiocraft_doc::{Shape, ShapeId, names};

    #[test]
    fn dxf_has_polylines_text_and_scale() {
        let mut d = Document::new();
        let mut a = Shape::new(ShapeId(1), ShapeKind::Shape);
        a.master = Some("flow.process".into());
        a.set(names::PIN_X, 2.0);
        a.set(names::PIN_Y, 2.0);
        a.text = Some("Sala".into());
        d.pages[0].add(a);
        let out = dxf(&d, &d.pages[0], false);
        assert!(out.contains("AC1009") && out.contains("POLYLINE") && out.contains("\nSala\n") && out.ends_with("EOF\n"));
        // Every group code line is an integer.
        let lines: Vec<&str> = out.lines().collect();
        assert!(lines.chunks(2).all(|c| c[0].trim().parse::<i32>().is_ok()), "group codes");
        // 1 in = 100 in → coordinates 100× larger.
        d.pages[0].scale = visiocraft_units::DrawingScale { page: 1.0, drawing: 100.0, unit: visiocraft_units::Unit::In };
        let world = dxf(&d, &d.pages[0], true);
        assert!(world.contains("\n200\n") || world.contains("\n150\n") || world.contains("\n250\n"), "scaled coordinates");
    }
}
