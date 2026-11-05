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

pub const PARITY_FLOOR: usize = 135;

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

/// The VSDX corpus: every scenario keeps its structure and looks the same after a round trip.
#[test]
fn vsdx_corpus_round_trips() {
    for o in corpus::run(false) {
        assert!(o.structure_ok, "{}: structure changed", o.name);
        assert!(o.pixel_diff <= corpus::PIXEL_THRESHOLD, "{}: {:.2} % of pixels differ", o.name, o.pixel_diff * 100.0);
    }
}

/// What VisioCraft doesn't understand survives open → save: unknown parts byte for byte, unknown
/// sections, and formulas it can't evaluate (with their last value).
#[test]
fn vsdx_preserves_the_unknown() {
    use std::io::{Read, Write};
    let doc = sample::sample();
    let bytes = visiocraft_formats::vsdx::write(&Session::with_document(doc).doc).unwrap();
    // Inject: a custom part, an unknown section and an unsupported formula.
    let mut zin = zip_read(&bytes);
    let custom = b"<custom xmlns=\"urn:x\"><keep me=\"1\"/></custom>".to_vec();
    zin.insert("visio/extra/custom.xml".into(), custom.clone());
    let page = String::from_utf8(zin.get("visio/pages/page1.xml").unwrap().clone()).unwrap();
    let page = page.replacen("<Text>Inicio</Text>", "<Section N=\"Actions\"><Row N=\"Go\"><Cell N=\"Action\" V=\"0\" F=\"GOTOPAGE(&quot;x&quot;)\"/></Row></Section><Cell N=\"Misc1\" V=\"7\" F=\"SETATREF(Width)\"/><Text>Inicio</Text>", 1);
    zin.insert("visio/pages/page1.xml".into(), page.into_bytes());
    let ct = String::from_utf8(zin.get("[Content_Types].xml").unwrap().clone()).unwrap();
    zin.insert(
        "[Content_Types].xml".into(),
        ct.replace("</Types>", "<Override PartName=\"/visio/extra/custom.xml\" ContentType=\"application/x-custom+xml\"/></Types>").into_bytes(),
    );
    let injected = zip_write(&zin);
    // Open → save.
    let d = visiocraft_formats::vsdx::read(&injected).unwrap();
    let s = Session::with_document(d);
    let saved = visiocraft_formats::vsdx::write(&s.doc).unwrap();
    let out = zip_read(&saved);
    assert_eq!(out.get("visio/extra/custom.xml"), Some(&custom), "unknown part kept byte for byte");
    assert!(String::from_utf8_lossy(out.get("[Content_Types].xml").unwrap()).contains("application/x-custom+xml"));
    let page = String::from_utf8_lossy(out.get("visio/pages/page1.xml").unwrap()).to_string();
    assert!(page.contains("N=\"Actions\"") && page.contains("GOTOPAGE"), "unknown section kept");
    assert!(page.contains("F=\"SETATREF(Width)\"") && page.contains("N=\"Misc1\" V=\"7\""), "unsupported formula kept with its value");
    // The shape with it is flagged.
    assert!(s.doc.pages[0].shapes.values().any(|x| x.has_unsupported()));
    let _ = (std::io::empty().read(&mut [0u8; 0]), std::io::sink().write(b""));
}

fn zip_read(bytes: &[u8]) -> std::collections::BTreeMap<String, Vec<u8>> {
    use std::io::Read;
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut out = std::collections::BTreeMap::new();
    for i in 0..z.len() {
        let mut f = z.by_index(i).unwrap();
        let mut b = Vec::new();
        f.read_to_end(&mut b).unwrap();
        out.insert(f.name().unwrap().to_string(), b);
    }
    out
}

fn zip_write(parts: &std::collections::BTreeMap<String, Vec<u8>>) -> Vec<u8> {
    use std::io::Write;
    let mut buf = std::io::Cursor::new(Vec::new());
    let mut z = zip::ZipWriter::new(&mut buf);
    for (k, v) in parts {
        z.start_file(k.as_str(), zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(v).unwrap();
    }
    z.finish().unwrap();
    buf.into_inner()
}

/// Diagrams as code both ways: import Mermaid, move shapes, export — the code follows.
#[test]
fn diagrams_as_code_round_trip() {
    let mut s = Session::new();
    let r = s
        .run(
            "code.import",
            &json!({"lang": "mermaid", "code": "flowchart TD\n A([Inicio]) --> B{¿Ok?}\n B -->|Sí| C[Fin]\n B -->|No| A\n", "replace": true}),
        )
        .unwrap();
    assert_eq!(r["nodes"], 3);
    let g = s.graph().clone();
    assert_eq!(g.edges.len(), 3);
    assert!(g.edges.values().all(|e| s.shape(e.id).unwrap().geometry.is_some()), "connectors routed");
    let code = s.run("code.export", &json!({"lang": "mermaid"})).unwrap()["code"].as_str().unwrap().to_string();
    assert!(code.contains("{¿Ok?}") && code.contains("|Sí|") && code.contains("([Inicio])"), "{code}");
    let dot = s.run("code.export", &json!({"lang": "dot"})).unwrap()["code"].as_str().unwrap().to_string();
    assert!(dot.contains("shape=diamond"));
    let puml = s.run("code.export", &json!({"lang": "plantuml"})).unwrap();
    assert!(puml["code"].as_str().unwrap().starts_with("@startuml"));
    s.run("edit.undo", &json!({})).ok();
}

/// F6's exit criterion as a script: a 30-minute workshop done only in VisioCraft — brainstorm,
/// tag, cluster, vote with a timer, comment and mention, present by frames, turn the winners into
/// a flowchart, and sketch with the pen.
#[test]
fn workshop_on_the_whiteboard() {
    let mut s = Session::new();
    s.run("file.new", &json!({"template": "brainstorm"})).unwrap();
    s.user = "ana".into();
    let ideas = [
        "Mejorar la guía de bienvenida",
        "Guía de bienvenida en video",
        "Mentor por persona nueva",
        "Mentor rotativo",
        "Café semanal del equipo",
        "¿Medimos la satisfacción?",
    ];
    let mut ids = Vec::new();
    for (i, t) in ideas.iter().enumerate() {
        let id = ids_of(
            &s.run("sticky.add", &json!({"text": t, "x": 3 + i as i64 * 2, "y": 9, "tags": if i < 2 { vec!["docs"] } else { vec!["personas"] }}))
                .unwrap(),
        );
        ids.push(id);
    }
    s.run("timer.start", &json!({"minutes": 5, "now": 1000.0})).unwrap();
    assert_eq!(s.doc.board.timer_end, Some(1300.0));
    // Cluster by shared words: the two "guía" notes and the two "mentor" notes group together.
    let groups = s.run("board.cluster", &json!({"ids": ids})).unwrap();
    let names: Vec<String> = groups["groups"].as_array().unwrap().iter().map(|g| g["name"].as_str().unwrap().to_string()).collect();
    assert!(names.iter().any(|n| n == "guía" || n == "bienvenida") && names.iter().any(|n| n == "mentor"), "{names:?}");
    // Vote: three votes each.
    s.run("vote.start", &json!({"votes": 3})).unwrap();
    for id in [ids[2], ids[2], ids[0]] {
        s.run("vote.cast", &json!({"id": id})).unwrap();
    }
    assert!(s.run("vote.cast", &json!({"id": ids[1]})).is_err(), "only three votes");
    s.user = "luis".into();
    s.run("vote.cast", &json!({"id": ids[2]})).unwrap();
    let res = s.run("vote.end", &json!({})).unwrap();
    assert_eq!(res["results"][0]["id"].as_u64(), Some(ids[2]));
    assert_eq!(res["results"][0]["votes"], 3);
    // Comment with a mention and a reaction.
    let c = s.run("comment.add", &json!({"text": "@ana ¿lo pilotamos en enero?", "shape": ids[2]})).unwrap();
    assert_eq!(c["mentions"][0], "ana");
    s.run("comment.react", &json!({"id": c["id"], "emoji": "+1"})).unwrap();
    s.run("comment.reply", &json!({"id": c["id"], "text": "Sí"})).unwrap();
    // Present by frames.
    let p = s.run("present.start", &json!({})).unwrap();
    assert_eq!(p["frames"], 1);
    s.run("present.stop", &json!({})).unwrap();
    // Winners → flowchart; a mind map; ink.
    s.run("board.toDiagram", &json!({"ids": [ids[2], ids[5], ids[0]]})).unwrap();
    assert!(s.graph().edges.len() >= 2);
    let root = ids_of(&s.run("shape.add", &json!({"master": "mind.central", "x": 4, "y": 2, "text": "Incorporación"})).unwrap());
    s.run("mindmap.addTopic", &json!({"parent": root, "text": "Mentores"})).unwrap();
    let circle: Vec<Vec<f64>> = (0..40)
        .map(|i| {
            let a = i as f64 / 39.0 * std::f64::consts::TAU;
            vec![10.0 + a.cos(), 3.0 + a.sin() * 0.6]
        })
        .collect();
    s.run("ink.add", &json!({"points": circle})).unwrap();
    let line: Vec<Vec<f64>> = (0..20).map(|i| vec![12.0 + i as f64 * 0.1, 3.0 + i as f64 * 0.02]).collect();
    s.run("ink.add", &json!({"points": line})).unwrap();
    let made = s.run("ink.toShapes", &json!({})).unwrap();
    let masters: Vec<&str> = made["shapes"].as_array().unwrap().iter().map(|m| m["master"].as_str().unwrap()).collect();
    assert!(masters.contains(&"basic.ellipse") && masters.contains(&"basic.line"), "{masters:?}");
    // Card fields.
    let card = ids_of(&s.run("board.addCard", &json!({"title": "Piloto de mentores"})).unwrap());
    s.run("board.setCard", &json!({"id": card, "fields": {"estado": "En curso", "responsable": "Luis"}})).unwrap();
    // The whole board survives a VSDX round trip.
    let bytes = visiocraft_formats::vsdx::write(&s.doc).unwrap();
    let back = Session::with_document(visiocraft_formats::vsdx::read(&bytes).unwrap());
    let votes: usize = back.doc.pages[0].shapes.values().filter_map(|x| x.board.as_ref()).map(|b| b.votes.len()).sum();
    assert_eq!(votes, 4);
}

/// F7's data scenarios: link, rules, refresh from file, XLSX, org chart, ER from SQL, Data
/// Visualizer with lanes.
#[test]
fn data_scenarios() {
    let mut s = Session::new();
    let a = ids_of(&s.run("shape.add", &json!({"master": "net.server", "x": 2, "y": 6, "text": "web-01"})).unwrap());
    let b = ids_of(&s.run("shape.add", &json!({"master": "net.server", "x": 5, "y": 6, "text": "db-01"})).unwrap());
    s.run("data.import", &json!({"name": "inventario", "csv": "nombre,cpu,estado\nweb-01,85,activo\ndb-01,30,mantenimiento\n", "key": "nombre"}))
        .unwrap();
    let r = s.run("data.link", &json!({"source": "inventario"})).unwrap();
    assert_eq!(r["linked"], 2);
    assert_eq!(s.value(ShapeId(a), "Prop.cpu").num(), 85.0);
    s.run("data.addRule", &json!({"source": "inventario", "column": "cpu", "kind": "color", "op": ">", "value": "80", "arg": "#E64B3C"})).unwrap();
    s.run("data.addRule", &json!({"source": "inventario", "column": "cpu", "kind": "bar", "arg": "100"})).unwrap();
    assert_eq!(s.value(ShapeId(a), "FillForegnd").text(), "#E64B3C");
    assert_ne!(s.value(ShapeId(b), "FillForegnd").text(), "#E64B3C");
    assert!(s.shape(ShapeId(a)).unwrap().text.as_deref().unwrap().contains("█"));
    // Refresh from a file that changed.
    let dir = std::env::temp_dir().join(format!("vc-data-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("inv.csv");
    std::fs::write(&path, "nombre,cpu,estado\nweb-01,20,activo\ndb-01,95,activo\n").unwrap();
    s.run("data.import", &json!({"name": "inventario", "path": path.to_string_lossy(), "key": "nombre"})).unwrap();
    s.run("data.refresh", &json!({"source": "inventario"})).unwrap();
    assert_eq!(s.value(ShapeId(b), "Prop.cpu").num(), 95.0);
    assert_eq!(s.value(ShapeId(b), "FillForegnd").text(), "#E64B3C");
    // XLSX (a minimal workbook written by hand).
    let xlsx = minimal_xlsx(&[&["id", "valor"], &["1", "10"], &["2", "20"]]);
    let x = s.run("data.import", &json!({"name": "hoja", "xlsx_base64": base64_encode(&xlsx)})).unwrap();
    assert_eq!(x["rows"], 2);
    // Org chart.
    let mut s = Session::new();
    let o = s.run("org.fromCsv", &json!({"csv": "nombre,cargo,jefe\nAna,Dirección,\nLuis,TI,Ana\nMarta,Finanzas,Ana\nIván,Soporte,Luis\n"})).unwrap();
    assert_eq!((o["positions"].as_u64(), o["links"].as_u64()), (Some(4), Some(3)));
    let ana = s.page().unwrap().shapes.values().find(|x| s.doc.text(x).starts_with("Ana")).unwrap().id;
    let ivan = s.page().unwrap().shapes.values().find(|x| s.doc.text(x).starts_with("Iván")).unwrap().id;
    assert!(s.num(ana, "PinY") > s.num(ivan, "PinY"), "managers above their reports");
    assert!(s.run("diagram.validate", &json!({})).unwrap()["issues"].as_array().unwrap().is_empty());
    // ER from SQL.
    let mut s = Session::new();
    let e = s.run("er.fromSql", &json!({"sql": "CREATE TABLE cliente (id INT PRIMARY KEY, nombre TEXT); CREATE TABLE pedido (id INT PRIMARY KEY, cliente_id INT REFERENCES cliente(id));"})).unwrap();
    assert_eq!((e["tables"].as_u64(), e["relationships"].as_u64()), (Some(2), Some(1)));
    assert_eq!(s.run("code.export", &json!({"lang": "mermaid"})).unwrap()["kind"], "er");
    // Data Visualizer with lanes.
    let mut s = Session::new();
    let f = s.run("data.toFlowchart", &json!({"csv": "id,paso,siguiente,tipo,carril\n1,Pedido,2,start,Cliente\n2,¿Stock?,3:sí|4:no,decision,Ventas\n3,Enviar,5,process,Almacén\n4,Avisar,5,process,Ventas\n5,Fin,,end,Cliente\n"})).unwrap();
    assert_eq!((f["steps"].as_u64(), f["links"].as_u64(), f["lanes"].as_u64()), (Some(5), Some(5), Some(3)));
    let g = s.graph().clone();
    assert!(g.edges.values().any(|e| e.text == "sí"));
    // Every step sits in its lane.
    for n in g.nodes.values() {
        let lane = n.container.expect("in a lane");
        let lb = &g.containers[&lane];
        assert_eq!(lb.kind, "swimlane");
    }
}

fn base64_encode(b: &[u8]) -> String {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD.encode(b)
}

fn minimal_xlsx(rows: &[&[&str]]) -> Vec<u8> {
    use std::io::Write;
    let mut sheet = String::from(
        r#"<?xml version="1.0" encoding="UTF-8"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData>"#,
    );
    for (ri, r) in rows.iter().enumerate() {
        sheet.push_str(&format!("<row r=\"{}\">", ri + 1));
        for (ci, v) in r.iter().enumerate() {
            let cref = format!("{}{}", (b'A' + ci as u8) as char, ri + 1);
            if v.parse::<f64>().is_ok() {
                sheet.push_str(&format!("<c r=\"{cref}\"><v>{v}</v></c>"));
            } else {
                sheet.push_str(&format!("<c r=\"{cref}\" t=\"inlineStr\"><is><t>{v}</t></is></c>"));
            }
        }
        sheet.push_str("</row>");
    }
    sheet.push_str("</sheetData></worksheet>");
    let parts = [
        ("[Content_Types].xml", r#"<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/></Types>"#.to_string()),
        ("_rels/.rels", r#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#.to_string()),
        ("xl/workbook.xml", r#"<?xml version="1.0" encoding="UTF-8"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Hoja1" sheetId="1" r:id="rId1"/></sheets></workbook>"#.to_string()),
        ("xl/_rels/workbook.xml.rels", r#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#.to_string()),
        ("xl/worksheets/sheet1.xml", sheet),
    ];
    let mut buf = std::io::Cursor::new(Vec::new());
    let mut z = zip::ZipWriter::new(&mut buf);
    for (k, v) in parts {
        z.start_file(k, zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(v.as_bytes()).unwrap();
    }
    z.finish().unwrap();
    buf.into_inner()
}
