//! SVG import: shapes become VisioCraft shapes with their own geometry (paths via kurbo's SVG
//! path parser); `to_master` turns an SVG icon into a user stencil master (plan D-5: cloud icon
//! sets are imported by the user, never shipped).

use visiocraft_doc::kurbo::{Affine, BezPath, PathEl, Point, Rect, Shape as _};
use visiocraft_doc::{Cell, Document, GeomSection, Master, Page, RowKind, Shape, ShapeId, ShapeKind, geom_cell, names};

use crate::FormatError;
use crate::xml::{Element, parse};

/// SVG user units per inch (CSS pixels).
const PX: f64 = 96.0;

fn num(s: &str) -> Option<f64> {
    let s = s.trim().trim_end_matches("px");
    let (v, k) = if let Some(x) = s.strip_suffix("in") {
        (x, PX)
    } else if let Some(x) = s.strip_suffix("mm") {
        (x, PX / 25.4)
    } else if let Some(x) = s.strip_suffix("cm") {
        (x, PX / 2.54)
    } else if let Some(x) = s.strip_suffix("pt") {
        (x, PX / 72.0)
    } else {
        (s, 1.0)
    };
    v.trim().parse::<f64>().ok().map(|x| x * k).filter(|x| x.is_finite())
}

fn transform_of(t: &str) -> Affine {
    let mut a = Affine::IDENTITY;
    for part in t.split(')') {
        let Some((name, args)) = part.split_once('(') else { continue };
        let v: Vec<f64> = args.split(|c: char| c == ',' || c.is_whitespace()).filter_map(|x| x.trim().parse().ok()).collect();
        let g = |i: usize| v.get(i).copied().unwrap_or(0.0);
        let m = match name.trim() {
            "translate" => Affine::translate((g(0), g(1))),
            "scale" => Affine::scale_non_uniform(g(0), if v.len() > 1 { g(1) } else { g(0) }),
            "rotate" if v.len() >= 3 => Affine::rotate_about(g(0).to_radians(), Point::new(g(1), g(2))),
            "rotate" => Affine::rotate(g(0).to_radians()),
            "matrix" if v.len() == 6 => Affine::new([g(0), g(1), g(2), g(3), g(4), g(5)]),
            _ => Affine::IDENTITY,
        };
        a *= m;
    }
    a
}

fn style_get(e: &Element, key: &str) -> Option<String> {
    if let Some(st) = e.attr("style") {
        for kv in st.split(';') {
            if let Some((k, v)) = kv.split_once(':')
                && k.trim() == key
            {
                return Some(v.trim().to_string());
            }
        }
    }
    e.attr(key).map(String::from)
}

fn element_path(e: &Element) -> Option<BezPath> {
    let n = |k: &str| e.attr(k).and_then(num).unwrap_or(0.0);
    Some(match e.local() {
        "rect" => Rect::new(n("x"), n("y"), n("x") + n("width"), n("y") + n("height")).to_path(0.01),
        "circle" => visiocraft_doc::kurbo::Circle::new((n("cx"), n("cy")), n("r")).to_path(0.01),
        "ellipse" => visiocraft_doc::kurbo::Ellipse::new((n("cx"), n("cy")), (n("rx"), n("ry")), 0.0).to_path(0.01),
        "line" => {
            let mut p = BezPath::new();
            p.move_to((n("x1"), n("y1")));
            p.line_to((n("x2"), n("y2")));
            p
        }
        "polyline" | "polygon" => {
            let v: Vec<f64> = e.attr("points").unwrap_or("").split(|c: char| c == ',' || c.is_whitespace()).filter_map(|x| x.parse().ok()).collect();
            let mut p = BezPath::new();
            for (i, xy) in v.chunks(2).enumerate().take(100_000) {
                let pt = Point::new(xy.first().copied().unwrap_or(0.0), xy.get(1).copied().unwrap_or(0.0));
                if i == 0 { p.move_to(pt) } else { p.line_to(pt) }
            }
            if e.local() == "polygon" {
                p.close_path();
            }
            p
        }
        "path" => BezPath::from_svg(e.attr("d")?).ok()?,
        _ => return None,
    })
}

/// A path (page coordinates, y-up) as geometry rows relative to its bounds.
fn geometry_rows(path: &BezPath, bounds: Rect, cells: &mut Vec<(String, f64)>, section: usize, rows: &mut Vec<RowKind>) {
    let (w, h) = (bounds.width().max(1e-9), bounds.height().max(1e-9));
    let rel = |p: Point| ((p.x - bounds.x0) / w, (p.y - bounds.y0) / h);
    let mut cur = Point::ZERO;
    let mut start = Point::ZERO;
    for el in path.elements().iter().take(100_000) {
        let r = rows.len() + 1;
        match el {
            PathEl::MoveTo(p) => {
                let (x, y) = rel(*p);
                rows.push(RowKind::RelMoveTo);
                cells.extend([(geom_cell(section, "X", r), x), (geom_cell(section, "Y", r), y)]);
                cur = *p;
                start = *p;
            }
            PathEl::LineTo(p) => {
                let (x, y) = rel(*p);
                rows.push(RowKind::RelLineTo);
                cells.extend([(geom_cell(section, "X", r), x), (geom_cell(section, "Y", r), y)]);
                cur = *p;
            }
            PathEl::QuadTo(c, p) => {
                let (c1, c2) = (cur + (*c - cur) * (2.0 / 3.0), *p + (*c - *p) * (2.0 / 3.0));
                let ((x, y), (a, b), (cc, d)) = (rel(*p), rel(c1), rel(c2));
                rows.push(RowKind::RelCubBezTo);
                cells.extend([
                    (geom_cell(section, "X", r), x),
                    (geom_cell(section, "Y", r), y),
                    (geom_cell(section, "A", r), a),
                    (geom_cell(section, "B", r), b),
                    (geom_cell(section, "C", r), cc),
                    (geom_cell(section, "D", r), d),
                ]);
                cur = *p;
            }
            PathEl::CurveTo(c1, c2, p) => {
                let ((x, y), (a, b), (cc, d)) = (rel(*p), rel(*c1), rel(*c2));
                rows.push(RowKind::RelCubBezTo);
                cells.extend([
                    (geom_cell(section, "X", r), x),
                    (geom_cell(section, "Y", r), y),
                    (geom_cell(section, "A", r), a),
                    (geom_cell(section, "B", r), b),
                    (geom_cell(section, "C", r), cc),
                    (geom_cell(section, "D", r), d),
                ]);
                cur = *p;
            }
            PathEl::ClosePath => {
                let (x, y) = rel(start);
                rows.push(RowKind::RelLineTo);
                cells.extend([(geom_cell(section, "X", r), x), (geom_cell(section, "Y", r), y)]);
                cur = start;
            }
        }
    }
    let _ = cur;
}

struct Item {
    path: BezPath,
    fill: Option<String>,
    stroke: Option<String>,
    width: f64,
    text: Option<(String, Point, f64)>,
}

fn walk(e: &Element, t: Affine, out: &mut Vec<Item>, depth: usize) {
    if depth > 64 || out.len() > 50_000 {
        return;
    }
    let t = t * e.attr("transform").map(transform_of).unwrap_or(Affine::IDENTITY);
    match e.local() {
        "g" | "svg" | "a" | "switch" => {
            for c in e.elements() {
                walk(c, t, out, depth + 1);
            }
        }
        "defs" | "style" | "title" | "desc" | "metadata" | "clipPath" | "mask" | "symbol" | "marker" => {}
        "text" => {
            let n = |k: &str| e.attr(k).and_then(num).unwrap_or(0.0);
            let size = style_get(e, "font-size").and_then(|s| num(&s)).unwrap_or(16.0);
            out.push(Item {
                path: BezPath::new(),
                fill: style_get(e, "fill"),
                stroke: None,
                width: 0.0,
                text: Some((e.text(), t * Point::new(n("x"), n("y")), size)),
            });
        }
        _ => {
            if let Some(p) = element_path(e) {
                let width = style_get(e, "stroke-width").and_then(|s| num(&s)).unwrap_or(1.0);
                out.push(Item { path: t * p, fill: style_get(e, "fill"), stroke: style_get(e, "stroke"), width, text: None });
            }
        }
    }
}

fn color(c: &Option<String>) -> Option<String> {
    let c = c.as_deref()?.trim();
    if c == "none" || c.starts_with("url(") {
        return None;
    }
    let parsed: visiocraft_doc::Color = serde_json::from_value(serde_json::Value::String(c.to_string())).ok()?;
    let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    Some(format!("#{:02X}{:02X}{:02X}", b(parsed.r), b(parsed.g), b(parsed.b)))
}

/// Parses an SVG into items in page coordinates (inches, y-up) and the page size.
fn items(bytes: &[u8]) -> Result<(Vec<Item>, f64, f64), FormatError> {
    let root = parse(&String::from_utf8_lossy(bytes))?;
    if root.local() != "svg" {
        return Err(FormatError::Invalid("not an SVG file".into()));
    }
    let vb: Vec<f64> = root.attr("viewBox").unwrap_or("").split(|c: char| c == ',' || c.is_whitespace()).filter_map(|x| x.parse().ok()).collect();
    let w_px = root.attr("width").and_then(num).or(vb.get(2).copied()).unwrap_or(800.0).max(1.0);
    let h_px = root.attr("height").and_then(num).or(vb.get(3).copied()).unwrap_or(600.0).max(1.0);
    let (vx, vy, vw, vh) = if vb.len() == 4 { (vb[0], vb[1], vb[2].max(1e-9), vb[3].max(1e-9)) } else { (0.0, 0.0, w_px, h_px) };
    let (wi, hi) = (w_px / PX, h_px / PX);
    // user units → inches, y flipped.
    let to_page = Affine::new([wi / vw, 0.0, 0.0, -hi / vh, -vx * wi / vw, hi + vy * hi / vh]);
    let mut out = Vec::new();
    for c in root.elements() {
        walk(c, Affine::IDENTITY, &mut out, 0);
    }
    for it in out.iter_mut() {
        it.path = to_page * it.path.clone();
        it.width *= wi / vw;
        if let Some((_, p, size)) = it.text.as_mut() {
            *p = to_page * *p;
            *size *= hi / vh;
        }
    }
    Ok((out, wi, hi))
}

/// Reads an SVG as a drawing: one shape per element.
pub fn read(bytes: &[u8]) -> Result<Document, FormatError> {
    let (items, w, h) = items(bytes)?;
    let mut doc = Document::new();
    let mut page = Page::new(1, "SVG");
    page.width = w.clamp(1.0, 500.0);
    page.height = h.clamp(1.0, 500.0);
    let mut next = 1;
    for it in items {
        let id = ShapeId(next);
        next += 1;
        if let Some((text, p, size)) = it.text {
            let mut s = Shape::new(id, ShapeKind::Text);
            s.master = Some("basic.text".into());
            s.text = Some(text.trim().to_string());
            let tw = visiocraft_text::measure(&s.text.clone().unwrap_or_default(), size / PX).max(0.2);
            s.set(names::PIN_X, p.x + tw / 2.0);
            s.set(names::PIN_Y, p.y + size / PX * 0.35);
            s.set(names::WIDTH, tw + 0.1);
            s.set(names::CHAR_SIZE, size / PX);
            s.set(names::PARA_HORZ_ALIGN, 0.0);
            if let Some(c) = color(&it.fill) {
                s.set(names::CHAR_COLOR, c);
            }
            page.add(s);
            continue;
        }
        let b = it.path.bounding_box();
        if !b.is_finite() || it.path.elements().is_empty() {
            continue;
        }
        let mut s = Shape::new(id, ShapeKind::Shape);
        let mut cells = Vec::new();
        let mut rows = Vec::new();
        geometry_rows(&it.path, b, &mut cells, 1, &mut rows);
        let fill = color(&it.fill.or(Some("#000000".into())));
        let stroke = color(&it.stroke);
        s.geometry = Some(vec![GeomSection { rows, no_fill: fill.is_none(), no_line: stroke.is_none(), shade: 0 }]);
        for (k, v) in cells {
            s.cells.insert(k, Cell::value(v));
        }
        s.set(names::PIN_X, b.center().x);
        s.set(names::PIN_Y, b.center().y);
        s.set(names::WIDTH, b.width().max(1e-4));
        s.set(names::HEIGHT, b.height().max(1e-4));
        if let Some(f) = fill {
            s.set(names::FILL_FOREGND, f);
        }
        if let Some(c) = stroke {
            s.set(names::LINE_COLOR, c);
            s.set(names::LINE_WEIGHT, it.width.max(0.001));
        }
        page.add(s);
    }
    doc.pages = vec![page];
    doc.next_id = next;
    Ok(doc)
}

/// Turns an SVG icon into a master of the user's stencil (one geometry section per element).
pub fn to_master(bytes: &[u8], id: &str, name: &str) -> Result<Master, FormatError> {
    let (items, _, _) = items(bytes)?;
    let paths: Vec<&Item> = items.iter().filter(|i| i.text.is_none() && !i.path.elements().is_empty()).collect();
    let all =
        paths.iter().map(|i| i.path.bounding_box()).reduce(|a, b| a.union(b)).ok_or_else(|| FormatError::Invalid("the SVG has no shapes".into()))?;
    let mut shape = Shape::new(ShapeId(0), ShapeKind::Shape);
    let mut sections = Vec::new();
    for (si, it) in paths.iter().enumerate().take(64) {
        let mut cells = Vec::new();
        let mut rows = Vec::new();
        geometry_rows(&it.path, all, &mut cells, si + 1, &mut rows);
        for (k, v) in cells {
            shape.cells.insert(k, Cell::value(v));
        }
        sections.push(GeomSection {
            rows,
            no_fill: color(&it.fill.clone().or(Some("#000".into()))).is_none(),
            no_line: color(&it.stroke).is_none(),
            shade: 0,
        });
    }
    shape.geometry = Some(sections);
    let scale = 1.0 / all.width().max(all.height()).max(1e-9);
    shape.set(names::WIDTH, (all.width() * scale).max(0.05));
    shape.set(names::HEIGHT, (all.height() * scale).max(0.05));
    if let Some(f) = paths.iter().find_map(|i| color(&i.fill)) {
        shape.set(names::FILL_FOREGND, f);
    }
    shape.cells.insert("Connections.X1".into(), Cell::formula("Width*0.5"));
    shape.cells.insert("Connections.Y1".into(), Cell::formula("Height"));
    shape.cells.insert("Connections.X2".into(), Cell::formula("Width"));
    shape.cells.insert("Connections.Y2".into(), Cell::formula("Height*0.5"));
    shape.cells.insert("Connections.X3".into(), Cell::formula("Width*0.5"));
    shape.cells.insert("Connections.Y3".into(), Cell::value(0.0));
    shape.cells.insert("Connections.X4".into(), Cell::value(0.0));
    shape.cells.insert("Connections.Y4".into(), Cell::formula("Height*0.5"));
    shape.connections = Some(4);
    Ok(Master {
        id: id.to_string(),
        name: name.to_string(),
        name_es: name.to_string(),
        stencil: "user".into(),
        keywords: vec![],
        shape,
        role: String::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imports_svg() {
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="100" viewBox="0 0 200 100">
            <rect x="10" y="10" width="80" height="40" fill="#336699"/>
            <g transform="translate(100,0)"><circle cx="40" cy="30" r="20" style="fill:red;stroke:black"/></g>
            <path d="M10 90 C 40 60, 60 60, 90 90 Z" fill="none" stroke="green"/>
            <text x="120" y="90" font-size="12">Hola</text></svg>"##;
        let d = read(svg).unwrap();
        assert_eq!(d.pages[0].shapes.len(), 4);
        let m = to_master(svg, "user.icon", "Icono").unwrap();
        assert_eq!(m.shape.geometry.as_ref().map(|g| g.len()), Some(3));
        assert!(read(b"<html/>").is_err());
        assert!(read(b"<svg><path d=\"M 1 1 L\"/></svg>").is_ok());
    }
}
