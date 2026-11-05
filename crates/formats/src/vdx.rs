//! VDX (Visio 2003–2010 XML drawing), read only: the same shape-sheet model as VSDX, written as
//! nested elements (`<XForm><PinX>…</PinX>`) instead of `<Cell N="PinX"/>`. Masters are
//! materialized into instances, as for VSDX.

use std::collections::HashMap;

use visiocraft_doc::{Cell, CellValue, Document, GeomSection, Glue, Page, RowKind, Shape, ShapeId, ShapeKind, geom_cell, names};

use crate::FormatError;
use crate::xml::{Element, parse};

/// Element groups whose children are plain cells, and the prefix they get.
const CELL_GROUPS: &[(&str, &str)] = &[
    ("XForm", ""),
    ("XForm1D", ""),
    ("Line", ""),
    ("Fill", ""),
    ("TextBlock", ""),
    ("Misc", ""),
    ("Protection", ""),
    ("Char", "Char."),
    ("Para", "Para."),
];

fn cell_value(name: &str, e: &Element) -> Cell {
    let v = e.own_text();
    let value = if name.ends_with("Color") || name == "FillForegnd" || name == "FillBkgnd" {
        if v.starts_with('#') {
            CellValue::Str(v.to_uppercase())
        } else {
            CellValue::Str(
                match v.trim() {
                    "1" => "#FFFFFF",
                    _ => "#000000",
                }
                .into(),
            )
        }
    } else {
        match v.trim().parse::<f64>() {
            Ok(n) if n.is_finite() => CellValue::Num(n),
            _ => CellValue::Str(v.clone()),
        }
    };
    let mut c = Cell::value(value);
    if let Some(f) = e.attr("F").filter(|f| *f != "Inh" && !f.is_empty()) {
        match visiocraft_cells::compile(f) {
            Ok(_) => c.formula = Some(f.to_string()),
            Err(_) => {
                c.formula = Some(f.to_string());
                c.unsupported = true;
            }
        }
    }
    c
}

fn read_content(e: &Element, sh: &mut Shape) {
    for g in e.elements() {
        let local = g.local();
        if let Some((_, prefix)) = CELL_GROUPS.iter().find(|(n, _)| *n == local) {
            if (local == "Char" || local == "Para") && g.attr("IX").is_some_and(|i| i != "0") {
                continue;
            }
            for c in g.elements() {
                let name = format!("{prefix}{}", c.local());
                sh.cells.insert(name.clone(), cell_value(&name, c));
            }
            continue;
        }
        match local {
            "Geom" => {
                let s = g.attr("IX").and_then(|i| i.parse::<usize>().ok()).unwrap_or(0) + 1;
                let mut sec = GeomSection::default();
                let mut r = 0;
                for row in g.elements() {
                    match row.local() {
                        "NoFill" => sec.no_fill = row.own_text().trim() == "1",
                        "NoLine" => sec.no_line = row.own_text().trim() == "1",
                        kind => {
                            let Some(k) = RowKind::from_name(kind) else { continue };
                            r += 1;
                            sec.rows.push(k);
                            for p in row.elements() {
                                sh.cells.insert(geom_cell(s, p.local(), r), cell_value(p.local(), p));
                            }
                        }
                    }
                }
                let geo = sh.geometry.get_or_insert_with(Vec::new);
                while geo.len() < s {
                    geo.push(GeomSection::default());
                }
                if let Some(slot) = geo.get_mut(s - 1) {
                    *slot = sec;
                }
            }
            "Connection" => {
                let ix = g.attr("IX").and_then(|i| i.parse::<usize>().ok()).unwrap_or(0) + 1;
                for p in g.elements().filter(|p| matches!(p.local(), "X" | "Y")) {
                    sh.cells.insert(format!("Connections.{}{ix}", p.local()), cell_value(p.local(), p));
                }
                sh.connections = Some(sh.connections.unwrap_or(0).max(ix));
            }
            "Prop" | "User" => {
                let prefix = if local == "Prop" { "Prop." } else { "User." };
                let Some(n) = g.attr("NameU").or(g.attr("Name")) else { continue };
                if let Some(v) = g.child("Value") {
                    sh.cells.insert(format!("{prefix}{n}"), cell_value("Value", v));
                }
            }
            "Text" => sh.text = Some(g.text().replace('\r', "\n")),
            _ => {}
        }
    }
}

fn read_shape(
    e: &Element,
    parent: Option<ShapeId>,
    masters: &HashMap<String, Element>,
    page: &mut Page,
    ids: &mut HashMap<String, ShapeId>,
    next: &mut u64,
) {
    if *next > 2_000_000 {
        return;
    }
    let id = ShapeId(*next);
    *next += 1;
    if let Some(v) = e.attr("ID") {
        ids.insert(v.to_string(), id);
    }
    let mut sh = Shape::new(id, ShapeKind::Shape);
    sh.parent = parent;
    sh.name = e.attr("NameU").unwrap_or("").to_string();
    if let Some(ms) = e.attr("Master").and_then(|m| masters.get(m)) {
        read_content(ms, &mut sh);
    }
    read_content(e, &mut sh);
    sh.kind = match e.attr("Type") {
        Some("Group") => ShapeKind::Group,
        _ if sh.cells.contains_key(names::BEGIN_X) => ShapeKind::Connector,
        _ => ShapeKind::Shape,
    };
    if sh.kind == ShapeKind::Connector {
        // Rerouted from Begin/End when the engine opens the drawing.
        sh.geometry = None;
    }
    page.add(sh);
    if let Some(kids) = e.child("Shapes") {
        for k in kids.children_named("Shape") {
            read_shape(k, Some(id), masters, page, ids, next);
        }
    }
}

pub fn read(bytes: &[u8]) -> Result<Document, FormatError> {
    let root = parse(&String::from_utf8_lossy(bytes))?;
    if root.local() != "VisioDocument" {
        return Err(FormatError::Invalid("not a VDX file".into()));
    }
    let mut masters = HashMap::new();
    if let Some(ms) = root.child("Masters") {
        for m in ms.children_named("Master") {
            if let (Some(id), Some(shape)) = (m.attr("ID"), m.child("Shapes").and_then(|s| s.children_named("Shape").next())) {
                masters.insert(id.to_string(), shape.clone());
            }
        }
    }
    let mut doc = Document::new();
    doc.pages.clear();
    let mut next = 1u64;
    for (i, p) in root.child("Pages").map(|ps| ps.children_named("Page").collect::<Vec<_>>()).unwrap_or_default().into_iter().enumerate() {
        let mut page = Page::new(i as u32 + 1, p.attr("Name").or(p.attr("NameU")).unwrap_or("Página"));
        page.background = p.attr("Background") == Some("1");
        if let Some(pp) = p.child("PageSheet").and_then(|s| s.child("PageProps")) {
            let n = |k: &str| pp.child(k).and_then(|x| x.own_text().trim().parse::<f64>().ok()).filter(|v| v.is_finite() && *v > 0.0);
            page.width = n("PageWidth").unwrap_or(page.width);
            page.height = n("PageHeight").unwrap_or(page.height);
        }
        let mut ids = HashMap::new();
        if let Some(shapes) = p.child("Shapes") {
            for s in shapes.children_named("Shape") {
                read_shape(s, None, &masters, &mut page, &mut ids, &mut next);
            }
        }
        if let Some(cs) = p.child("Connects") {
            for c in cs.children_named("Connect") {
                let (Some(from), Some(to)) =
                    (c.attr("FromSheet").and_then(|f| ids.get(f)).copied(), c.attr("ToSheet").and_then(|t| ids.get(t)).copied())
                else {
                    continue;
                };
                let point = c
                    .attr("ToCell")
                    .and_then(|tc| tc.strip_prefix("Connections.X"))
                    .and_then(|n| n.parse::<usize>().ok())
                    .map(|n| n.saturating_sub(1));
                if let Some(s) = page.shape_mut(from) {
                    match c.attr("FromCell") {
                        Some("BeginX") => s.begin_glue = Some(Glue { shape: to, point }),
                        Some("EndX") => s.end_glue = Some(Glue { shape: to, point }),
                        _ => {}
                    }
                }
            }
        }
        doc.pages.push(page);
    }
    if doc.pages.is_empty() {
        doc.pages.push(Page::new(1, "Página-1"));
    }
    doc.next_id = next;
    Ok(doc)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_vdx() {
        let x = r##"<VisioDocument xmlns="http://schemas.microsoft.com/visio/2003/core"><Masters><Master ID="2" NameU="Box"><Shapes><Shape ID="5" Type="Shape"><XForm><Width>2</Width><Height>1</Height></XForm><Fill><FillForegnd>#ff0000</FillForegnd></Fill><Geom IX="0"><MoveTo IX="1"><X>0</X><Y>0</Y></MoveTo><LineTo IX="2"><X F="Width">2</X><Y>0</Y></LineTo><LineTo IX="3"><X>2</X><Y>1</Y></LineTo></Geom></Shape></Shapes></Master></Masters>
        <Pages><Page ID="0" NameU="Page-1"><PageSheet><PageProps><PageWidth>11</PageWidth><PageHeight>8.5</PageHeight></PageProps></PageSheet><Shapes>
        <Shape ID="1" Master="2"><XForm><PinX>2</PinX><PinY>3</PinY></XForm><Text>Hola</Text></Shape>
        <Shape ID="2" Master="2"><XForm><PinX>6</PinX><PinY>3</PinY></XForm></Shape>
        <Shape ID="3" Type="Shape"><XForm1D><BeginX>3</BeginX><BeginY>3</BeginY><EndX>5</EndX><EndY>3</EndY></XForm1D></Shape>
        </Shapes><Connects><Connect FromSheet="3" FromCell="BeginX" ToSheet="1" ToCell="PinX"/><Connect FromSheet="3" FromCell="EndX" ToSheet="2" ToCell="PinX"/></Connects></Page></Pages></VisioDocument>"##;
        let d = read(x.as_bytes()).unwrap();
        let p = &d.pages[0];
        assert_eq!(p.shapes.len(), 3);
        let a = p.shape(ShapeId(1)).unwrap();
        assert_eq!(a.text.as_deref(), Some("Hola"));
        assert_eq!(a.cells.get("FillForegnd").map(|c| c.value.text()), Some("#FF0000".into()));
        assert_eq!(a.geometry.as_ref().map(|g| g[0].rows.len()), Some(3));
        let c = p.shape(ShapeId(3)).unwrap();
        assert!(c.begin_glue.is_some() && c.end_glue.is_some());
        assert!(read(b"<x/>").is_err());
    }
}
