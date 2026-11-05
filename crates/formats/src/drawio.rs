//! draw.io / diagrams.net files (`.drawio`, Apache-2.0 format): `<mxfile>` with one
//! `<diagram>` per page holding an `<mxGraphModel>` (plain, or deflated + base64 + URI-encoded).
//! Read and write; draw.io units are pixels at 100 per inch, y down.

use std::io::Read;

use base64::Engine;
use visiocraft_doc::{ContainerKind, Document, Glue, Page, Shape, ShapeId, ShapeKind, names};

use crate::FormatError;
use crate::xml::{Element, escape, parse};

const PX: f64 = 100.0;

fn bad(m: impl Into<String>) -> FormatError {
    FormatError::Invalid(m.into())
}

fn uri_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && i + 2 < b.len()
            && let Ok(v) = u8::from_str_radix(std::str::from_utf8(&b[i + 1..i + 3]).unwrap_or("zz"), 16)
        {
            out.push(v);
            i += 3;
            continue;
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

/// The model of a `<diagram>`: inline, or compressed.
fn model_of(diagram: &Element) -> Result<Element, FormatError> {
    if let Some(m) = diagram.child("mxGraphModel") {
        return Ok(m.clone());
    }
    let data = diagram.own_text();
    let raw = base64::engine::general_purpose::STANDARD.decode(data.trim().as_bytes()).map_err(|e| bad(format!("draw.io: {e}")))?;
    let mut inflated = Vec::new();
    flate2::read::DeflateDecoder::new(raw.as_slice()).take(64 * 1024 * 1024).read_to_end(&mut inflated).map_err(|e| bad(format!("draw.io: {e}")))?;
    parse(&uri_decode(&String::from_utf8_lossy(&inflated)))
}

fn style_map(style: &str) -> Vec<(String, String)> {
    style
        .split(';')
        .filter(|x| !x.is_empty())
        .map(|kv| match kv.split_once('=') {
            Some((k, v)) => (k.to_string(), v.to_string()),
            None => (kv.to_string(), String::new()),
        })
        .collect()
}

/// HTML labels → plain text.
fn plain(value: &str) -> String {
    let v = value.replace("<br>", "\n").replace("<br/>", "\n").replace("<br />", "\n").replace("</div>", "\n").replace("</p>", "\n");
    let mut out = String::new();
    let mut in_tag = false;
    for c in v.chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    out.replace("&nbsp;", " ").replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">").trim_end_matches('\n').to_string()
}

fn master_for(style: &[(String, String)]) -> (&'static str, ShapeKind) {
    let has = |k: &str| style.iter().any(|(a, b)| a == k || b == k || (a == "shape" && b == k));
    if has("swimlane") {
        return ("container.swimlane", ShapeKind::Container);
    }
    if has("group") {
        return ("container.plain", ShapeKind::Container);
    }
    if has("rhombus") {
        return ("flow.decision", ShapeKind::Shape);
    }
    if has("ellipse") {
        return ("basic.ellipse", ShapeKind::Shape);
    }
    if has("cylinder") || has("cylinder3") || has("mxgraph.flowchart.database") {
        return ("flow.database", ShapeKind::Shape);
    }
    if has("parallelogram") {
        return ("flow.data", ShapeKind::Shape);
    }
    if has("hexagon") {
        return ("basic.hexagon", ShapeKind::Shape);
    }
    if has("triangle") {
        return ("basic.triangle", ShapeKind::Shape);
    }
    if has("text") {
        return ("basic.text", ShapeKind::Text);
    }
    if has("note") || has("mxgraph.basic.note") {
        return ("uml.note", ShapeKind::Shape);
    }
    if has("umlActor") {
        return ("uml.actor", ShapeKind::Shape);
    }
    if style.iter().any(|(a, b)| a == "rounded" && b == "1") {
        return ("basic.roundedRectangle", ShapeKind::Shape);
    }
    ("basic.rectangle", ShapeKind::Shape)
}

fn num_attr(e: &Element, k: &str) -> Option<f64> {
    e.attr(k).and_then(|v| v.parse::<f64>().ok()).filter(|v| v.is_finite())
}

/// A vertex cell (absolute pixel box `(x, y, w, h)`) as a shape.
fn vertex(c: &Element, sid: ShapeId, (x, y, w, h): (f64, f64, f64, f64), page_h: f64) -> Shape {
    let style = style_map(c.attr("style").unwrap_or(""));
    let (master, kind) = master_for(&style);
    let mut s = Shape::new(sid, kind);
    s.master = Some(master.to_string());
    if kind == ShapeKind::Container {
        s.container = Some(if master == "container.swimlane" { ContainerKind::Swimlane } else { ContainerKind::Plain });
    }
    s.text = Some(plain(c.attr("value").unwrap_or("")));
    s.set(names::PIN_X, (x + w / 2.0) / PX);
    s.set(names::PIN_Y, page_h - (y + h / 2.0) / PX);
    s.set(names::WIDTH, (w / PX).max(0.01));
    s.set(names::HEIGHT, (h / PX).max(0.01));
    for (k, v) in &style {
        match k.as_str() {
            "fillColor" if v.starts_with('#') => s.set(names::FILL_FOREGND, v.to_uppercase()),
            "fillColor" if v == "none" => s.set(names::FILL_PATTERN, 0.0),
            "strokeColor" if v.starts_with('#') => s.set(names::LINE_COLOR, v.to_uppercase()),
            "strokeColor" if v == "none" => s.set(names::LINE_PATTERN, 0.0),
            "fontColor" if v.starts_with('#') => s.set(names::CHAR_COLOR, v.to_uppercase()),
            "fontSize" => s.set(names::CHAR_SIZE, v.parse::<f64>().unwrap_or(12.0) / 72.0),
            "strokeWidth" => s.set(names::LINE_WEIGHT, v.parse::<f64>().unwrap_or(1.0) / 72.0),
            "dashed" if v == "1" => s.set(names::LINE_PATTERN, 2.0),
            _ => {}
        }
    }
    s
}

/// An edge cell as a connector glued to the shapes of `ids`.
fn edge(c: &Element, sid: ShapeId, ids: &std::collections::HashMap<String, ShapeId>, page_h: f64) -> Shape {
    let num = num_attr;
    let style = style_map(c.attr("style").unwrap_or(""));
    let mut s = Shape::new(sid, ShapeKind::Connector);
    s.master = Some("basic.connector".into());
    let t = plain(c.attr("value").unwrap_or(""));
    if !t.is_empty() {
        s.text = Some(t);
    }
    s.begin_glue = c.attr("source").and_then(|x| ids.get(x)).map(|id| Glue { shape: *id, point: None });
    s.end_glue = c.attr("target").and_then(|x| ids.get(x)).map(|id| Glue { shape: *id, point: None });
    let geo = c.child("mxGeometry");
    for (pt, xn, yn) in [("sourcePoint", names::BEGIN_X, names::BEGIN_Y), ("targetPoint", names::END_X, names::END_Y)] {
        if let Some(p) = geo.and_then(|g| g.children_named("mxPoint").find(|p| p.attr("as") == Some(pt))) {
            s.set(xn, num(p, "x").unwrap_or(0.0) / PX);
            s.set(yn, page_h - num(p, "y").unwrap_or(0.0) / PX);
        }
    }
    for (k, v) in &style {
        match k.as_str() {
            "edgeStyle" if v.contains("orthogonal") || v.contains("elbow") => s.set(names::ROUTE_STYLE, 1.0),
            "curved" if v == "1" => s.set(names::ROUTE_STYLE, 3.0),
            "endArrow" if v == "none" => s.set(names::END_ARROW, 0.0),
            "startArrow" if v != "none" => s.set(names::BEGIN_ARROW, 1.0),
            "dashed" if v == "1" => s.set(names::LINE_PATTERN, 2.0),
            "strokeColor" if v.starts_with('#') => s.set(names::LINE_COLOR, v.to_uppercase()),
            _ => {}
        }
    }
    if !style.iter().any(|(k, _)| k == "edgeStyle" || k == "curved") {
        s.set(names::ROUTE_STYLE, 2.0);
    }
    s
}

pub fn read(bytes: &[u8]) -> Result<Document, FormatError> {
    let root = parse(&String::from_utf8_lossy(bytes))?;
    let diagrams: Vec<Element> = match root.local() {
        "mxfile" => root.children_named("diagram").cloned().collect(),
        "mxGraphModel" => vec![{
            let mut d = Element::new("diagram");
            d.push(root.clone());
            d
        }],
        other => return Err(bad(format!("not a draw.io file (<{other}>)"))),
    };
    let mut doc = Document::new();
    doc.pages.clear();
    let mut next = 1u64;
    for (pi, d) in diagrams.iter().enumerate() {
        let model = model_of(d)?;
        let mut page = Page::new(pi as u32 + 1, d.attr("name").unwrap_or("Página"));
        let num = |e: &Element, k: &str| e.attr(k).and_then(|v| v.parse::<f64>().ok()).filter(|v| v.is_finite());
        page.width = num(&model, "pageWidth").map(|v| v / PX).unwrap_or(8.5).clamp(1.0, 500.0);
        page.height = num(&model, "pageHeight").map(|v| v / PX).unwrap_or(11.0).clamp(1.0, 500.0);
        let Some(cells) = model.child("root") else { continue };
        let all: Vec<&Element> = cells.children_named("mxCell").collect();
        // Absolute positions (children are relative to their parent cell).
        let mut abs: std::collections::HashMap<String, (f64, f64, f64, f64)> = std::collections::HashMap::new();
        let mut ids: std::collections::HashMap<String, ShapeId> = std::collections::HashMap::new();
        for _ in 0..8 {
            for c in &all {
                let (Some(id), true) = (c.attr("id"), c.attr("vertex") == Some("1")) else { continue };
                if abs.contains_key(id) {
                    continue;
                }
                let g = c.child("mxGeometry");
                let (x, y, w, h) = g
                    .map(|g| {
                        (num(g, "x").unwrap_or(0.0), num(g, "y").unwrap_or(0.0), num(g, "width").unwrap_or(120.0), num(g, "height").unwrap_or(60.0))
                    })
                    .unwrap_or((0.0, 0.0, 120.0, 60.0));
                let parent = c.attr("parent").unwrap_or("1");
                let off = if let Some(p) = abs.get(parent) {
                    (p.0, p.1)
                } else if all.iter().any(|o| o.attr("id") == Some(parent) && o.attr("vertex") == Some("1")) {
                    continue;
                } else {
                    (0.0, 0.0)
                };
                abs.insert(id.to_string(), (off.0 + x, off.1 + y, w, h));
            }
        }
        for c in &all {
            let Some(id) = c.attr("id") else { continue };
            if c.attr("vertex") != Some("1") {
                continue;
            }
            let Some((x, y, w, h)) = abs.get(id).copied() else { continue };
            let sid = ShapeId(next);
            next += 1;
            ids.insert(id.to_string(), sid);
            page.add(vertex(c, sid, (x, y, w, h), page.height));
        }
        // Containment: a vertex whose parent is a container vertex.
        for c in &all {
            if let (Some(id), Some(p)) = (c.attr("id"), c.attr("parent"))
                && let (Some(sid), Some(pid)) = (ids.get(id).copied(), ids.get(p).copied())
                && page.shape(pid).is_some_and(|x| x.kind == ShapeKind::Container)
                && let Some(s) = page.shape_mut(sid)
            {
                s.member_of = Some(pid);
            }
        }
        for c in &all {
            if c.attr("edge") != Some("1") {
                continue;
            }
            let sid = ShapeId(next);
            next += 1;
            page.add(edge(c, sid, &ids, page.height));
        }
        doc.pages.push(page);
    }
    if doc.pages.is_empty() {
        doc.pages.push(Page::new(1, "Página-1"));
    }
    doc.next_id = next;
    Ok(doc)
}

fn style_for(doc: &Document, s: &Shape) -> String {
    let base = match s.master.as_deref().unwrap_or("") {
        "flow.decision" | "bpmn.exclusiveGateway" | "bpmn.parallelGateway" => "rhombus;",
        m if m.contains("ellipse") || m.contains("circle") || m.contains("Event") || m == "uml.useCase" || m == "uml.initial" || m == "uml.final" => {
            "ellipse;"
        }
        "flow.database" => "shape=cylinder3;",
        "flow.data" => "shape=parallelogram;",
        "basic.hexagon" | "flow.preparation" => "shape=hexagon;",
        "basic.triangle" => "triangle;",
        "basic.text" => "text;",
        "uml.note" => "shape=note;",
        "uml.actor" => "shape=umlActor;verticalLabelPosition=bottom;",
        "container.swimlane" | "bpmn.pool" => "swimlane;horizontal=0;",
        "container.plain" | "container.list" => "rounded=0;verticalAlign=top;",
        m if m.contains("rounded")
            || m == "bpmn.task"
            || m == "flow.terminator"
            || m.starts_with("mind.")
            || m == "uml.state"
            || m == "org.position" =>
        {
            "rounded=1;arcSize=30;"
        }
        _ => "rounded=0;",
    };
    let mut st = format!("{base}whiteSpace=wrap;html=1;");
    let txt = |n: &str| doc.value(s, n).text();
    if doc.num(s, names::FILL_PATTERN) as i64 == 0 {
        st.push_str("fillColor=none;");
    } else if txt(names::FILL_FOREGND).starts_with('#') {
        st.push_str(&format!("fillColor={};", txt(names::FILL_FOREGND)));
    }
    if txt(names::LINE_COLOR).starts_with('#') {
        st.push_str(&format!("strokeColor={};", txt(names::LINE_COLOR)));
    }
    st.push_str(&format!("fontSize={};", (doc.num(s, names::CHAR_SIZE) * 72.0).round()));
    st
}

fn html(t: &str) -> String {
    t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('\n', "<br>")
}

pub fn write(doc: &Document) -> Result<Vec<u8>, FormatError> {
    let mut out = String::from("<mxfile host=\"VisioCraft\" type=\"device\">");
    for p in &doc.pages {
        out.push_str(&format!(
            "<diagram id=\"page{}\" name=\"{}\"><mxGraphModel dx=\"800\" dy=\"600\" grid=\"1\" gridSize=\"10\" guides=\"1\" tooltips=\"1\" connect=\"1\" arrows=\"1\" fold=\"1\" page=\"1\" pageScale=\"1\" pageWidth=\"{}\" pageHeight=\"{}\"><root><mxCell id=\"0\"/><mxCell id=\"1\" parent=\"0\"/>",
            p.id,
            escape(&p.name),
            (p.width * PX).round(),
            (p.height * PX).round()
        ));
        for id in p.paint_order() {
            let Some(s) = p.shape(id) else { continue };
            if s.kind.is_one_d() || s.parent.is_some() {
                continue;
            }
            let b = visiocraft_doc::shape_bounds(doc, p, s);
            let (x, y) = (b.x0 * PX, (p.height - b.y1) * PX);
            out.push_str(&format!(
                "<mxCell id=\"s{}\" value=\"{}\" style=\"{}\" vertex=\"1\" parent=\"1\"><mxGeometry x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"{:.1}\" as=\"geometry\"/></mxCell>",
                s.id.0,
                escape(&html(doc.text(s))),
                escape(&style_for(doc, s)),
                x,
                y,
                b.width() * PX,
                b.height() * PX
            ));
        }
        for (id, s) in p.shapes.iter().filter(|(_, s)| s.kind.is_one_d()) {
            let mut st = String::from("edgeStyle=orthogonalEdgeStyle;rounded=0;html=1;");
            if doc.num(s, names::END_ARROW) as i64 == 0 {
                st.push_str("endArrow=none;");
            }
            if doc.num(s, names::LINE_PATTERN) as i64 == 2 {
                st.push_str("dashed=1;");
            }
            let src = s.begin_glue.map(|g| format!(" source=\"s{}\"", g.shape.0)).unwrap_or_default();
            let tgt = s.end_glue.map(|g| format!(" target=\"s{}\"", g.shape.0)).unwrap_or_default();
            let pts = format!(
                "<mxPoint x=\"{:.1}\" y=\"{:.1}\" as=\"sourcePoint\"/><mxPoint x=\"{:.1}\" y=\"{:.1}\" as=\"targetPoint\"/>",
                doc.num(s, names::BEGIN_X) * PX,
                (p.height - doc.num(s, names::BEGIN_Y)) * PX,
                doc.num(s, names::END_X) * PX,
                (p.height - doc.num(s, names::END_Y)) * PX
            );
            out.push_str(&format!(
                "<mxCell id=\"s{}\" value=\"{}\" style=\"{st}\" edge=\"1\" parent=\"1\"{src}{tgt}><mxGeometry relative=\"1\" as=\"geometry\">{pts}</mxGeometry></mxCell>",
                id.0,
                escape(&html(doc.text(s)))
            ));
        }
        out.push_str("</root></mxGraphModel></diagram>");
    }
    out.push_str("</mxfile>\n");
    Ok(out.into_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    const SAMPLE: &str = r#"<mxfile><diagram name="Uno"><mxGraphModel pageWidth="850" pageHeight="1100"><root><mxCell id="0"/><mxCell id="1" parent="0"/>
<mxCell id="2" value="Inicio" style="ellipse;whiteSpace=wrap;html=1;fillColor=#dae8fc;" vertex="1" parent="1"><mxGeometry x="100" y="50" width="120" height="60" as="geometry"/></mxCell>
<mxCell id="3" value="¿Ok?&lt;br&gt;sí" style="rhombus;" vertex="1" parent="1"><mxGeometry x="100" y="200" width="120" height="80" as="geometry"/></mxCell>
<mxCell id="4" value="" style="edgeStyle=orthogonalEdgeStyle;" edge="1" parent="1" source="2" target="3"><mxGeometry relative="1" as="geometry"/></mxCell>
</root></mxGraphModel></diagram></mxfile>"#;

    #[test]
    fn reads_plain_and_compressed_and_round_trips() {
        let d = read(SAMPLE.as_bytes()).unwrap();
        let p = &d.pages[0];
        assert_eq!(p.shapes.len(), 3);
        let dec = p.shapes.values().find(|s| s.master.as_deref() == Some("flow.decision")).unwrap();
        assert_eq!(dec.text.as_deref(), Some("¿Ok?\nsí"));
        assert!(p.shapes.values().any(|s| s.begin_glue.is_some() && s.end_glue.is_some()));
        // Compressed form: deflate + base64 of the URI-encoded model.
        let model = SAMPLE.split("<diagram name=\"Uno\">").nth(1).unwrap().split("</diagram>").next().unwrap();
        let enc: String = model.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
        let mut z = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
        z.write_all(enc.as_bytes()).unwrap();
        let b64 = base64::engine::general_purpose::STANDARD.encode(z.finish().unwrap());
        let compressed = format!("<mxfile><diagram name=\"Z\">{b64}</diagram></mxfile>");
        assert_eq!(read(compressed.as_bytes()).unwrap().pages[0].shapes.len(), 3);
        let again = read(&write(&d).unwrap()).unwrap();
        assert_eq!(again.pages[0].shapes.len(), 3);
        assert!(read(b"<nope/>").is_err());
        assert!(read(b"<mxfile><diagram>!!!</diagram></mxfile>").is_err());
    }
}
