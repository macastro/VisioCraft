//! F10: Visio advanced features.

use serde_json::json;
use visiocraft_doc::ShapeId;

use crate::Session;

fn add(s: &mut Session, master: &str, x: f64, y: f64) -> u64 {
    s.run("shape.add", &json!({"master": master, "x": x, "y": y, "text": "Hola"})).ok().and_then(|v| v["id"].as_u64()).unwrap_or(0)
}

#[test]
fn painter_shadow_tools_text_callout_title() {
    let mut s = Session::new();
    let a = add(&mut s, "flow.process", 2.0, 8.0);
    let b = add(&mut s, "flow.process", 5.0, 8.0);
    s.run("format.fill", &json!({"ids": [a], "color": "#FF0000"})).unwrap();
    s.run("format.shadow", &json!({"ids": [a]})).unwrap();
    s.run("select.set", &json!({"ids": [a]})).unwrap();
    assert_eq!(s.run("format.painter", &json!({})).unwrap()["picked"].as_u64().map(|n| n > 0), Some(true));
    s.run("format.painter", &json!({"ids": [b]})).unwrap();
    assert_eq!(s.doc.value(s.shape(ShapeId(b)).unwrap(), "FillForegnd").text(), "#FF0000");
    assert_eq!(s.num(ShapeId(b), "ShdwPattern"), 1.0);
    // The shadow is drawn (one more path than without).
    let with = visiocraft_render::build(&s.doc, s.page().unwrap(), &Default::default()).items.len();
    s.run("format.shadow", &json!({"ids": [a, b], "on": false})).unwrap();
    let without = visiocraft_render::build(&s.doc, s.page().unwrap(), &Default::default()).items.len();
    assert!(with > without);
    s.run("tool.pen", &json!({})).unwrap();
    assert_eq!(s.view.tool, "pen");
    let t = s.run("insert.text", &json!({"text": "Nota suelta", "x": 3, "y": 3})).unwrap()["id"].as_u64().unwrap();
    assert_eq!(s.shape(ShapeId(t)).map(|x| x.kind), Some(visiocraft_doc::ShapeKind::Text));
    s.run("select.set", &json!({"ids": [a]})).unwrap();
    let c = s.run("insert.callout", &json!({"text": "Revisar"})).unwrap();
    assert!(c["line"].as_u64().is_some(), "the callout points at the selected shape");
    let tb = s.run("page.title", &json!({"title": "Proceso de compras", "style": "band"})).unwrap();
    assert_eq!(tb["text"], "Proceso de compras");
    let n = s.page().unwrap().shapes.len();
    s.run("page.title", &json!({"title": "Otro"})).unwrap();
    assert_eq!(s.page().unwrap().shapes.len(), n, "re-running replaces the border and title");
    s.run("view.panZoom", &json!({})).unwrap();
    assert!(s.view.pan_zoom);
    s.run("ai.run", &json!({"prompt": "haz un flujograma"})).unwrap();
    assert!(s.ai_request.is_some());
}

#[test]
fn accessibility_and_spelling() {
    let mut s = Session::new();
    let a = add(&mut s, "flow.process", 2.0, 8.0);
    s.run("format.fill", &json!({"ids": [a], "color": "#FFFF66"})).unwrap();
    s.run("format.font", &json!({"ids": [a], "color": "#FFFFFF", "size": 6})).unwrap();
    let r = s.run("review.accessibility", &json!({})).unwrap();
    let kinds: Vec<&str> = r["issues"].as_array().unwrap().iter().filter_map(|i| i["kind"].as_str()).collect();
    assert!(kinds.contains(&"contrast") && kinds.contains(&"smallText"), "{r}");
    s.run("format.font", &json!({"ids": [a], "color": "#000000", "size": 12})).unwrap();
    let r = s.run("review.accessibility", &json!({})).unwrap();
    assert!(!r["issues"].as_array().unwrap().iter().any(|i| i["id"] == json!(a)), "{r}");
    assert!(
        (super::cmd::visio::contrast(
            visiocraft_doc::Color { r: 0.0, g: 0.0, b: 0.0, a: 1.0 },
            visiocraft_doc::Color { r: 1.0, g: 1.0, b: 1.0, a: 1.0 }
        ) - 21.0)
            .abs()
            < 0.01
    );
    s.run("shape.setText", &json!({"id": a, "text": "el el proceso"})).unwrap();
    let r = s.run("review.spelling", &json!({})).unwrap();
    assert!(r["issues"].as_array().unwrap().iter().any(|i| i["kind"] == "repeated"), "{r}");
    s.run("review.spelling", &json!({"accept": ["VisioCraft"]})).unwrap();
    assert_eq!(s.doc.meta.dictionary, vec!["VisioCraft".to_string()]);
    s.run("shape.altText", &json!({"id": a, "text": "Paso del proceso"})).unwrap();
}

#[test]
fn shapesheet_actions_masters_dimensions() {
    let mut s = Session::new();
    let a = add(&mut s, "flow.process", 2.0, 8.0);
    let sheet = s.run("sheet.get", &json!({"id": a})).unwrap();
    assert!(sheet["sections"]["Shape Transform"]["Width"]["value"].as_str().is_some());
    assert!(!sheet["sections"]["Geometry"].as_array().unwrap().is_empty());
    // User and Prop rows, a geometry row, a control handle.
    s.run("sheet.addRow", &json!({"id": a, "section": "Prop", "name": "Estado", "cells": {"Value": "Pendiente", "Label": "Estado"}})).unwrap();
    s.run("sheet.addRow", &json!({"id": a, "section": "User", "name": "Doble", "cells": {"Value": "=Width*2"}})).unwrap();
    assert!((s.num(ShapeId(a), "User.Doble") - 2.0 * s.num(ShapeId(a), "Width")).abs() < 1e-9);
    let rows_before = s.doc.geometry(s.shape(ShapeId(a)).unwrap())[0].rows.len();
    s.run("sheet.addRow", &json!({"id": a, "section": "Geometry1", "kind": "LineTo", "cells": {"X": "=Width*0.5", "Y": "=Height"}})).unwrap();
    assert_eq!(s.doc.geometry(s.shape(ShapeId(a)).unwrap())[0].rows.len(), rows_before + 1);
    s.run("sheet.deleteRow", &json!({"id": a, "section": "Geometry1", "row": rows_before + 1})).unwrap();
    assert_eq!(s.doc.geometry(s.shape(ShapeId(a)).unwrap())[0].rows.len(), rows_before);
    let c = s.run("sheet.addRow", &json!({"id": a, "section": "Controls"})).unwrap();
    assert_eq!(c["row"], 1);
    s.run("sheet.deleteRow", &json!({"id": a, "section": "User", "name": "Doble"})).unwrap();
    assert!(s.shape(ShapeId(a)).unwrap().cells.get("User.Doble").is_none());
    // Actions: set a cell (SETF) and run a command; blocked commands refused.
    s.run(
        "shape.addAction",
        &json!({"id": a, "menu": "Marcar hecho", "set_cell": "Prop.Estado", "formula": "Hecho", "checked": "Prop.Estado=\"Hecho\""}),
    )
    .unwrap();
    s.run("shape.addAction", &json!({"id": a, "menu": "Pintar de verde", "command": "format.fill", "params": {"color": "#00AA00"}})).unwrap();
    assert!(s.run("shape.addAction", &json!({"id": a, "menu": "x", "command": "file.save"})).is_err());
    let list = s.run("shape.actions", &json!({"id": a})).unwrap();
    assert_eq!(list["actions"].as_array().map(Vec::len), Some(2));
    s.run("shape.runAction", &json!({"id": a, "row": 1})).unwrap();
    assert_eq!(s.doc.value(s.shape(ShapeId(a)).unwrap(), "Prop.Estado").text(), "Hecho");
    assert_eq!(s.run("shape.actions", &json!({"id": a})).unwrap()["actions"][0]["checked"], true);
    s.run("shape.runAction", &json!({"id": a, "row": 2})).unwrap();
    assert_eq!(s.doc.value(s.shape(ShapeId(a)).unwrap(), "FillForegnd").text(), "#00AA00");
    // Masters: from a shape, change a master cell (instances inherit), edit and save.
    let mm = s.run("master.fromShape", &json!({"id": a, "name": "Paso verde"})).unwrap()["master"].as_str().unwrap().to_string();
    let b = add(&mut s, &mm, 6.0, 6.0);
    let c2 = add(&mut s, &mm, 6.0, 4.0);
    s.run("master.setCell", &json!({"master": mm, "name": "FillForegnd", "formula": "#123456"})).unwrap();
    for id in [b, c2] {
        assert_eq!(s.doc.value(s.shape(ShapeId(id)).unwrap(), "FillForegnd").text(), "#123456");
    }
    let info = s.run("master.get", &json!({"master": mm})).unwrap();
    assert_eq!(info["instances"], 2);
    let home = s.page;
    let e = s.run("master.edit", &json!({"master": mm})).unwrap();
    let sid = e["shape"].as_u64().unwrap();
    s.run("format.fill", &json!({"ids": [sid], "color": "#654321"})).unwrap();
    s.run("master.save", &json!({})).unwrap();
    s.run("page.select", &json!({"id": home})).unwrap();
    assert_eq!(s.doc.value(s.shape(ShapeId(b)).unwrap(), "FillForegnd").text(), "#654321");
    assert!(s.run("master.delete", &json!({"master": mm})).is_err(), "in use");
    // Dimensions in the drawing scale.
    s.run("page.setScale", &json!({"scale": "1 in = 10 ft"})).unwrap();
    let d = s.run("dimension.add", &json!({"from": [1.0, 1.0], "to": [3.0, 1.0]})).unwrap();
    assert!(d["text"].as_str().unwrap().contains("20"), "{d}");
    s.run("page.setScale", &json!({"scale": "1 in = 5 ft"})).unwrap();
    s.run("dimension.update", &json!({})).unwrap();
    let t = s.doc.text(s.shape(ShapeId(d["id"].as_u64().unwrap())).unwrap()).to_string();
    assert!(t.contains("10"), "{t}");
    s.run("dimension.add", &json!({"shape": b, "side": "height"})).unwrap();
}

#[test]
fn dxf_and_advanced_printing() {
    let mut s = Session::new();
    for i in 0..6 {
        add(&mut s, "flow.process", 1.0 + f64::from(i) * 3.0, 8.0);
    }
    s.run("page.add", &json!({})).unwrap();
    add(&mut s, "flow.decision", 2.0, 2.0);
    let dir = std::env::temp_dir().join(format!("vc-print-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let p = |n: &str| dir.join(n).to_string_lossy().to_string();
    // DXF.
    s.run("page.select", &json!({"index": 0})).unwrap();
    s.run("file.export", &json!({"path": p("a.dxf")})).unwrap();
    let dxf = std::fs::read_to_string(p("a.dxf")).unwrap();
    assert!(dxf.contains("POLYLINE") && dxf.contains("\nHola\n"));
    // Actual size tiles the wide drawing; fit to one sheet doesn't.
    let tiled = s.run("file.print", &json!({"path": p("t.pdf"), "current": true})).unwrap();
    assert!(tiled["sheets"].as_u64().unwrap() >= 2, "{tiled}");
    let fit = s.run("file.print", &json!({"path": p("f.pdf"), "current": true, "fit": [1, 1], "landscape": true, "header": "&f — &g", "footer": "Hoja &p de &n", "gridlines": true})).unwrap();
    assert_eq!(fit["sheets"], 1);
    let half = s.run("file.print", &json!({"path": p("h.pdf"), "current": true, "scale": 50})).unwrap();
    assert!(half["sheets"].as_u64().unwrap() < tiled["sheets"].as_u64().unwrap());
    let range = s.run("file.print", &json!({"path": p("r.pdf"), "pages": "2", "fit": [1, 1]})).unwrap();
    assert_eq!(range["sheets"], 1);
    assert!(s.run("file.print", &json!({"path": p("x.pdf"), "pages": "3-1"})).is_err());
    assert_eq!(super::cmd::file::page_range("1-3,5", 4).unwrap(), vec![1, 2, 3]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn wasm_plugins() {
    let mut s = Session::new();
    let wasm = wat::parse_str(include_str!("../../../examples/plugins/hello.wat")).unwrap();
    use base64::Engine;
    let b64 = base64::engine::general_purpose::STANDARD.encode(&wasm);
    s.run("plugin.install", &json!({"name": "hola", "base64": b64, "persist": false})).unwrap();
    assert!(s.run("plugin.install", &json!({"name": "malo", "base64": "AAAA", "persist": false})).is_err());
    let list = s.run("plugin.list", &json!({})).unwrap();
    assert!(list["plugins"].as_array().unwrap().iter().any(|p| p["name"] == "hola"));
    let before = s.undo_depth();
    let out = s.run("plugin.run", &json!({"name": "hola"})).unwrap();
    assert_eq!(out["ran"], 1, "{out}");
    assert_eq!(out["message"], "listo");
    assert!(out["log"].as_str().unwrap().contains("hola desde el plugin"));
    assert_eq!(s.page().unwrap().shapes.len(), 1);
    assert_eq!(s.undo_depth(), before + 1, "one undo step");
    s.run("edit.undo", &json!({})).unwrap();
    assert_eq!(s.page().unwrap().shapes.len(), 0);
    s.run("plugin.remove", &json!({"name": "hola"})).unwrap();
    assert!(s.run("plugin.run", &json!({"name": "hola"})).is_err());
}

#[test]
fn keyboard_navigation_reads_shapes_in_order() {
    let mut s = Session::new();
    let top = add(&mut s, "flow.process", 2.0, 8.0);
    let right = add(&mut s, "flow.decision", 5.0, 8.0);
    let low = add(&mut s, "flow.terminator", 2.0, 5.0);
    s.run("connector.add", &json!({"from": top, "to": low})).unwrap();
    s.run("select.none", &json!({})).unwrap();
    let ids: Vec<u64> = (0..4).map(|_| s.run("select.next", &json!({})).unwrap()["id"].as_u64().unwrap()).collect();
    assert_eq!(&ids[..3], &[top, right, low]);
    let d = s.run("select.next", &json!({})).unwrap();
    assert_eq!(d["id"], top, "wraps around");
    let back = s.run("select.next", &json!({"back": true})).unwrap();
    assert!(back["description"].as_str().unwrap().contains("→"), "the connector says what it joins: {back}");
}

#[test]
fn actions_and_shadows_survive_vsdx() {
    let mut s = Session::new();
    let a = add(&mut s, "flow.process", 2.0, 8.0);
    s.run("format.shadow", &json!({"ids": [a]})).unwrap();
    s.run("sheet.addRow", &json!({"id": a, "section": "Prop", "name": "Estado", "cells": {"Value": "Pendiente"}})).unwrap();
    s.run(
        "shape.addAction",
        &json!({"id": a, "menu": "Marcar hecho", "set_cell": "Prop.Estado", "formula": "Hecho", "checked": "Prop.Estado=\"Hecho\""}),
    )
    .unwrap();
    s.run("shape.addAction", &json!({"id": a, "menu": "Verde", "command": "format.fill", "params": {"color": "#00AA00"}})).unwrap();
    s.run("shape.addAction", &json!({"id": a, "menu": "Doble ancho", "set_cell": "Width", "formula": "=Height*2"})).unwrap();
    let b64 = s.run("file.serialize", &json!({"format": "vsdx"})).unwrap()["base64"].as_str().unwrap().to_string();
    let mut t = Session::new();
    t.run("file.load", &json!({"data": b64, "name": "x.vsdx", "base64": true})).unwrap();
    let list = t.run("shape.actions", &json!({"id": a})).unwrap();
    let menus: Vec<&str> = list["actions"].as_array().unwrap().iter().filter_map(|x| x["menu"].as_str()).collect();
    assert_eq!(menus, vec!["Marcar hecho", "Verde", "Doble ancho"], "{list}");
    assert_eq!(t.num(ShapeId(a), "ShdwPattern"), 1.0);
    t.run("shape.runAction", &json!({"id": a, "row": 1})).unwrap();
    assert_eq!(t.doc.value(t.shape(ShapeId(a)).unwrap(), "Prop.Estado").text(), "Hecho");
    assert_eq!(t.run("shape.actions", &json!({"id": a})).unwrap()["actions"][0]["checked"], true);
    t.run("shape.runAction", &json!({"id": a, "row": 2})).unwrap();
    assert_eq!(t.doc.value(t.shape(ShapeId(a)).unwrap(), "FillForegnd").text(), "#00AA00");
    t.run("shape.runAction", &json!({"id": a, "row": 3})).unwrap();
    assert!((t.num(ShapeId(a), "Width") - 2.0 * t.num(ShapeId(a), "Height")).abs() < 1e-9);
}
