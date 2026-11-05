use serde_json::{Value, json};

use super::*;

fn ids_of(v: &Value) -> u64 {
    v.get("id").and_then(Value::as_u64).unwrap_or(0)
}

/// Every command with junk parameters: errors are fine, panics are not.
#[test]
fn hostile_params_never_panic() {
    let junk: Vec<Value> = vec![
        Value::Null,
        json!({}),
        json!([]),
        json!("x"),
        json!(1e308),
        json!({"ids": [u64::MAX, 0]}),
        json!({"id": u64::MAX}),
        json!({"x": f64::MAX, "y": -1e308, "width": -5, "height": 1e300}),
    ];
    let leaf = [Value::Null, json!(-1), json!(1e308), json!(""), json!("\u{0}zz"), json!([]), json!({}), json!(true), json!(u64::MAX), json!("NaN")];
    let mut s = Session::with_document(sample::sample());
    let _ = s.run("select.all", &json!({}));
    let reg = s.registry.clone();
    for spec in reg.all() {
        if matches!(spec.id, "file.open" | "file.save" | "file.export" | "file.print") {
            // Exercised with harmless paths below (junk must not write files).
            for p in [json!({"path": ""}), json!({"path": "/nonexistent-dir-visiocraft/x.vcraft"}), json!({"path": "\u{0}"})] {
                let r = s.run(spec.id, &p);
                assert!(!matches!(r, Err(CmdError::Internal(_))), "{} panicked: {r:?}", spec.id);
            }
            continue;
        }
        let mut cases = junk.clone();
        if let Some(props) = spec.schema.get("properties").and_then(Value::as_object) {
            for key in props.keys() {
                for v in &leaf {
                    cases.push(json!({ key: v }));
                }
            }
            let all: serde_json::Map<String, Value> = props.keys().map(|k| (k.clone(), json!(1e308))).collect();
            cases.push(Value::Object(all));
        }
        for p in cases {
            let r = s.run(spec.id, &p);
            assert!(!matches!(r, Err(CmdError::Internal(_))), "{} with {p} panicked: {r:?}", spec.id);
        }
        // Keep a document to work on.
        if s.doc.shape_count() < 3 {
            s = Session::with_document(sample::sample());
            let _ = s.run("select.all", &json!({}));
        }
    }
}

/// F2 exit criterion: a 30-node flowchart built only through commands, and the journal replays to
/// the same document.
#[test]
fn flowchart_of_thirty_nodes_by_commands_and_replay() {
    let mut s = Session::new();
    let start = s.doc.clone();
    let mut prev = ids_of(&s.run("shape.add", &json!({"master": "flow.terminator", "text": "Inicio", "x": 1, "y": 30})).unwrap());
    let mut ids = vec![prev];
    for i in 1..30 {
        let master = if i % 5 == 0 { "flow.decision" } else { "flow.process" };
        let id = ids_of(&s.run("shape.add", &json!({"master": master, "text": format!("Paso {i}"), "x": 1, "y": 30 - i})).unwrap());
        s.run("connector.add", &json!({"from": prev, "to": id, "text": if i % 5 == 1 && i > 1 { "Sí" } else { "" }})).unwrap();
        ids.push(id);
        prev = id;
    }
    let laid = s.run("layout.apply", &json!({"algo": "layered"})).unwrap();
    assert_eq!(laid["overlaps"], 0, "{laid}");
    let g = s.graph().clone();
    assert_eq!(g.nodes.len(), 30);
    assert_eq!(g.edges.len(), 29);
    assert!(g.dangling.is_empty());
    // Every connector got a routed path.
    for e in g.edges.values() {
        let c = s.shape(e.id).unwrap();
        assert!(s.doc.geometry(c).first().is_some_and(|sec| sec.rows.len() >= 2));
    }
    // Replay the journal on the starting document.
    let mut again = start;
    visiocraft_collab::replay(&mut again, &s.journal).unwrap();
    assert_eq!(serde_json::to_value(&again.pages).unwrap(), serde_json::to_value(&s.doc.pages).unwrap());
}

#[test]
fn undo_redo_and_rollback() {
    let mut s = Session::new();
    let a = ids_of(&s.run("shape.add", &json!({"master": "flow.process", "x": 2, "y": 2})).unwrap());
    let b = ids_of(&s.run("shape.add", &json!({"master": "flow.process", "x": 5, "y": 2})).unwrap());
    let c = ids_of(&s.run("connector.add", &json!({"from": a, "to": b})).unwrap());
    let before = serde_json::to_value(&s.doc.pages).unwrap();
    s.run("shape.move", &json!({"ids": [b], "dx": 0, "dy": 3})).unwrap();
    // The connector followed.
    assert!((s.num(ShapeId(c), "EndY") - 2.0).abs() > 0.5);
    s.run("edit.undo", &json!({})).unwrap();
    assert_eq!(serde_json::to_value(&s.doc.pages).unwrap(), before);
    s.run("edit.redo", &json!({})).unwrap();
    assert!((s.num(ShapeId(b), "PinY") - 5.0).abs() < 1e-9);
    // A failing command leaves no trace.
    let snapshot = serde_json::to_value(&s.doc.pages).unwrap();
    let journal = s.journal.len();
    assert!(s.run("connector.add", &json!({"from": a, "to": 9999})).is_err());
    assert_eq!(serde_json::to_value(&s.doc.pages).unwrap(), snapshot);
    assert_eq!(s.journal.len(), journal);
    // Unknown fields are rejected with the field name (ADR-5).
    let e = s.run("shape.add", &json!({"master": "flow.process", "bottom": 1})).unwrap_err();
    assert!(e.to_string().contains("bottom"), "{e}");
}

#[test]
fn parametric_cells_and_guard() {
    let mut s = Session::new();
    let a = ids_of(&s.run("shape.add", &json!({"master": "basic.rectangle", "x": 2, "y": 2})).unwrap());
    let b = ids_of(&s.run("shape.add", &json!({"master": "basic.rectangle", "x": 5, "y": 2})).unwrap());
    s.run("shape.setCell", &json!({"id": b, "name": "Width", "formula": format!("GUARD(Sheet.{a}!Width*2)")})).unwrap();
    s.run("shape.resize", &json!({"ids": [a], "width": 3})).unwrap();
    assert_eq!(s.num(ShapeId(b), "Width"), 6.0);
    // GUARD keeps the formula when the UI resizes.
    s.run("shape.resize", &json!({"ids": [b], "width": 1})).unwrap();
    assert_eq!(s.num(ShapeId(b), "Width"), 6.0);
    assert!(s.run("shape.setCell", &json!({"id": b, "name": "Width", "formula": "1+"})).is_err());
}

#[test]
fn group_ungroup_containers_layers_pages() {
    let mut s = Session::with_document(sample::sample());
    let n = s.doc.shape_count();
    s.run("select.by", &json!({"role": "process"})).unwrap();
    let g = ids_of(&s.run("arrange.group", &json!({})).unwrap());
    assert!(s.shape(ShapeId(g)).is_some_and(|x| x.children.len() == 2));
    s.run("arrange.ungroup", &json!({"ids": [g]})).unwrap();
    assert_eq!(s.doc.shape_count(), n);
    s.run("select.by", &json!({"role": "decision"})).unwrap();
    let c = ids_of(&s.run("container.add", &json!({"text": "Revisión"})).unwrap());
    assert_eq!(s.graph().containers.get(&ShapeId(c)).map(|c| c.members.len()), Some(1));
    s.run("layer.add", &json!({"name": "Notas"})).unwrap();
    s.run("layer.assign", &json!({"layer": "Notas", "ids": [c]})).unwrap();
    s.run("page.add", &json!({"name": "Dos"})).unwrap();
    assert_eq!(s.doc.pages.len(), 2);
    s.run("page.setScale", &json!({"scale": "1:100"})).unwrap();
    assert!(s.run("page.delete", &json!({"name": "nope"})).is_err());
}

#[test]
fn every_command_has_a_schema_and_labels() {
    let s = Session::new();
    for c in s.registry.all() {
        assert!(c.schema.is_object(), "{}", c.id);
        assert!(!c.label.is_empty() && !c.label_es.is_empty(), "{}", c.id);
    }
}

/// The parity floor only rises (raise it when features land).
#[test]
fn parity_floor() {
    let s = Session::new();
    let (done, total) = catalog::score(&s.registry);
    assert!(total >= 150, "{total}");
    assert!(done >= PARITY_FLOOR, "parity fell to {done}/{total}");
}

pub const PARITY_FLOOR: usize = 92;

#[test]
fn auto_connect_lanes_change_and_subprocess() {
    let mut s = Session::new();
    let a = ids_of(&s.run("shape.add", &json!({"master": "flow.process", "x": 2, "y": 6, "text": "A"})).unwrap());
    let r = s.run("connector.autoConnect", &json!({"from": a, "direction": "down"})).unwrap();
    let b = r["to"].as_u64().unwrap();
    assert!(s.num(ShapeId(b), "PinY") < 6.0);
    // A shape already there is connected instead of creating one.
    let c = ids_of(&s.run("shape.add", &json!({"master": "flow.process", "x": 5, "y": 6})).unwrap());
    let r = s.run("connector.autoConnect", &json!({"from": a, "direction": "right"})).unwrap();
    assert_eq!(r["to"].as_u64(), Some(c));
    assert_eq!(s.graph().edges.len(), 2);
    s.run("lane.add", &json!({"text": "Ventas"})).unwrap();
    s.run("lane.add", &json!({})).unwrap();
    assert_eq!(s.graph().containers.len(), 2);
    s.run("shape.change", &json!({"ids": [c], "master": "flow.decision"})).unwrap();
    assert_eq!(s.shape(ShapeId(c)).unwrap().master.as_deref(), Some("flow.decision"));
    assert_eq!(s.graph().edges.len(), 2, "connections survive a shape change");
    let pages = s.doc.pages.len();
    let r = s.run("process.subprocess", &json!({"ids": [b], "name": "Detalle"})).unwrap();
    assert_eq!(s.doc.pages.len(), pages + 1);
    let sub = ShapeId(r["id"].as_u64().unwrap());
    assert!(s.graph().edges.values().any(|e| e.to == sub), "the connector now ends at the subprocess");
}
