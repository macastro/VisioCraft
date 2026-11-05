//! The synthetic VSDX corpus (plan §7, D-3): scenarios built by VisioCraft itself (never files
//! produced by Visio), written to VSDX, read back and compared — structure (shapes, glue, text,
//! data) and pixels (our own render of the original vs. of the round trip).

use serde_json::{Value, json};
use visiocraft_doc::{Document, ShapeId};

use crate::Session;

fn add(s: &mut Session, p: Value) -> u64 {
    s.run("shape.add", &p).ok().and_then(|v| v["id"].as_u64()).unwrap_or(0)
}

fn connect(s: &mut Session, a: u64, b: u64) {
    let _ = s.run("connector.add", &json!({"from": a, "to": b}));
}

/// (name, document) for every scenario.
pub fn scenarios() -> Vec<(&'static str, Document)> {
    let mut out = Vec::new();
    for t in ["flowchart", "bpmn", "crossFunctional", "org"] {
        if let Some(d) = crate::sample::template(t) {
            out.push((t, d));
        }
    }
    // Groups, rotation, flips.
    let mut s = Session::new();
    let a = add(&mut s, json!({"master": "basic.star", "x": 2, "y": 6, "text": "Rotada"}));
    let _ = s.run("shape.rotate", &json!({"ids": [a], "degrees": 30}));
    let b = add(&mut s, json!({"master": "basic.triangle", "x": 4, "y": 6}));
    let _ = s.run("shape.flip", &json!({"ids": [b], "axis": "vertical"}));
    let c = add(&mut s, json!({"master": "basic.hexagon", "x": 6, "y": 6}));
    let _ = s.run("arrange.group", &json!({"ids": [b, c]}));
    out.push(("groups-rotation", s.doc.clone()));
    // Parametric shapes and cross-sheet formulas.
    let mut s = Session::new();
    let a = add(&mut s, json!({"master": "basic.arrowRight", "x": 2.5, "y": 6}));
    let _ = s.run("shape.setCell", &json!({"id": a, "name": "Controls.Y1", "value": 0.5}));
    let b = add(&mut s, json!({"master": "basic.rectangle", "x": 6, "y": 6}));
    let _ = s.run("shape.setCell", &json!({"id": b, "name": "Width", "formula": format!("Sheet.{a}!Width*1.5")}));
    let _ = s.run("shape.setCell", &json!({"id": b, "name": "FillForegnd", "formula": "RGB(200,230,250)"}));
    out.push(("formulas", s.doc.clone()));
    // Shape data, layers, links.
    let mut s = Session::new();
    let a = add(&mut s, json!({"master": "net.server", "x": 2, "y": 6, "text": "web-01"}));
    let _ = s.run("shape.setData", &json!({"ids": [a], "name": "IP", "value": "10.0.0.5"}));
    let _ = s.run("shape.setData", &json!({"ids": [a], "name": "Cores", "value": 8}));
    let _ = s.run("layer.add", &json!({"name": "Red"}));
    let _ = s.run("layer.assign", &json!({"layer": 0, "ids": [a]}));
    let _ = s.run("shape.setLink", &json!({"id": a, "target": "https://example.org"}));
    let b = add(&mut s, json!({"master": "net.router", "x": 5, "y": 6}));
    connect(&mut s, a, b);
    out.push(("data-layers-links", s.doc.clone()));
    // Pages, background, scale.
    let mut s = Session::new();
    let _ = s.run("page.add", &json!({"name": "Fondo", "background": true}));
    let bg = s.doc.pages.iter().find(|p| p.background).map(|p| p.id).unwrap_or(0);
    let _ = s.run("page.select", &json!({"id": bg}));
    add(&mut s, json!({"master": "basic.text", "x": 5.5, "y": 8, "text": "Membrete"}));
    let _ = s.run("page.select", &json!({"index": 0}));
    let _ = s.run("page.setBackground", &json!({"background": bg}));
    let _ = s.run("page.setScale", &json!({"scale": "1:100"}));
    add(&mut s, json!({"master": "plan.wall", "x": 4, "y": 4}));
    let _ = s.run("page.add", &json!({"name": "Segunda"}));
    add(&mut s, json!({"master": "plan.door", "x": 3, "y": 3}));
    out.push(("pages-background-scale", s.doc.clone()));
    // Unicode text and styles.
    let mut s = Session::new();
    let a = add(&mut s, json!({"master": "flow.process", "x": 2, "y": 6, "text": "Ñandú — ¿qué tal? 中文 ✓"}));
    let _ = s.run("format.font", &json!({"ids": [a], "size": 16, "bold": true, "color": "#C0662B"}));
    let b = add(&mut s, json!({"master": "basic.ellipse", "x": 5, "y": 6, "text": "Línea discontinua"}));
    let _ = s.run("format.line", &json!({"ids": [b], "pattern": 2, "weight": 2.25, "color": "#8A4FA3"}));
    let _ = s.run("format.fill", &json!({"ids": [b], "color": "#FFF5CC"}));
    connect(&mut s, a, b);
    out.push(("unicode-styles", s.doc.clone()));
    // Whiteboard objects.
    if let Some(d) = crate::sample::template("retro") {
        out.push(("whiteboard", d));
    }
    out
}

/// Structural fingerprint: per page, the shapes (master, text, kind, data) and glued edges.
pub fn fingerprint(doc: &Document) -> Value {
    let pages: Vec<Value> = doc
        .pages
        .iter()
        .map(|p| {
            let mut shapes: Vec<String> = p
                .shapes
                .values()
                .map(|s| {
                    let props: Vec<String> = s.props().map(|(k, c)| format!("{k}={}", c.value.text())).collect();
                    format!("{:?}|{}|{}|{}", s.kind, doc.text(s), props.join(","), s.board.as_ref().map(|b| b.tags.len()).unwrap_or(0))
                })
                .collect();
            shapes.sort();
            let mut edges: Vec<String> = p
                .shapes
                .values()
                .filter_map(|s| {
                    let (a, b) = (s.begin_glue?, s.end_glue?);
                    let t = |id: ShapeId| p.shape(id).map(|x| doc.text(x).to_string()).unwrap_or_default();
                    Some(format!("{}->{}", t(a.shape), t(b.shape)))
                })
                .collect();
            edges.sort();
            json!({"name": p.name, "background": p.background, "shapes": shapes, "edges": edges})
        })
        .collect();
    Value::Array(pages)
}

/// Fraction of pixels that differ noticeably between two PNGs of the same size.
pub fn pixel_diff(a: &[u8], b: &[u8]) -> Option<f64> {
    let pa = tiny_skia_decode(a)?;
    let pb = tiny_skia_decode(b)?;
    if pa.0 != pb.0 || pa.1 != pb.1 {
        return Some(1.0);
    }
    let n = (pa.0 * pa.1) as usize;
    let diff = pa.2.chunks(4).zip(pb.2.chunks(4)).filter(|(x, y)| x.iter().zip(y.iter()).any(|(u, v)| u.abs_diff(*v) > 48)).count();
    Some(diff as f64 / n.max(1) as f64)
}

fn tiny_skia_decode(png: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    visiocraft_render::decode_png(png)
}

/// One scenario's result.
#[derive(Debug, Clone)]
pub struct Outcome {
    pub name: &'static str,
    pub structure_ok: bool,
    pub pixel_diff: f64,
    pub bytes: usize,
}

/// Round-trips every scenario through VSDX.
pub fn run(subset: bool) -> Vec<Outcome> {
    let mut out = Vec::new();
    for (name, doc) in scenarios().into_iter().take(if subset { 4 } else { usize::MAX }) {
        let original = Session::with_document(doc);
        let Ok(bytes) = visiocraft_formats::vsdx::write(&original.doc) else {
            out.push(Outcome { name, structure_ok: false, pixel_diff: 1.0, bytes: 0 });
            continue;
        };
        let back = match visiocraft_formats::vsdx::read(&bytes) {
            Ok(d) => Session::with_document(d),
            Err(_) => {
                out.push(Outcome { name, structure_ok: false, pixel_diff: 1.0, bytes: bytes.len() });
                continue;
            }
        };
        let structure_ok = fingerprint(&original.doc) == fingerprint(&back.doc);
        let mut worst: f64 = 0.0;
        for (pa, pb) in original.doc.pages.iter().zip(back.doc.pages.iter()) {
            let a = visiocraft_export::png(&original.doc, pa, 40.0).unwrap_or_default();
            let b = visiocraft_export::png(&back.doc, pb, 40.0).unwrap_or_default();
            worst = worst.max(pixel_diff(&a, &b).unwrap_or(1.0));
        }
        out.push(Outcome { name, structure_ok, pixel_diff: worst, bytes: bytes.len() });
    }
    out
}

/// The visual threshold: at most this fraction of pixels may differ.
pub const PIXEL_THRESHOLD: f64 = 0.01;
