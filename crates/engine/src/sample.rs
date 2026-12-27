//! Templates and sample drawings, built with the same commands an agent would use (our own
//! text and colours; nothing from any product's templates).

use serde_json::{Value, json};
use visiocraft_doc::Document;

use crate::Session;

/// (id, English name, Spanish name).
pub const TEMPLATES: &[(&str, &str, &str)] = &[
    ("basic", "Basic diagram", "Diagrama básico"),
    ("blank", "Blank drawing", "Dibujo en blanco"),
    ("flowchart", "Basic flowchart", "Flujograma básico"),
    ("crossFunctional", "Cross-functional flowchart", "Flujograma multifuncional"),
    ("bpmn", "BPMN process", "Proceso BPMN"),
    ("org", "Organization chart", "Organigrama"),
    ("mindmap", "Mind map", "Mapa mental"),
    ("er", "Database (ER)", "Base de datos (ER)"),
    ("network", "Network diagram", "Diagrama de red"),
    ("whiteboard", "Whiteboard", "Pizarra"),
    ("retro", "Retrospective", "Retrospectiva"),
    ("brainstorm", "Brainstorm", "Lluvia de ideas"),
    ("journey", "Customer journey map", "Mapa de viaje del cliente"),
    ("matrix", "2×2 matrix", "Matriz 2×2"),
    ("kanban", "Kanban board", "Tablero Kanban"),
];

fn run(s: &mut Session, id: &str, p: Value) -> Option<u64> {
    s.run(id, &p).ok().and_then(|v| v.get("id").and_then(Value::as_u64))
}

fn add(s: &mut Session, master: &str, x: f64, y: f64, text: &str) -> u64 {
    run(s, "shape.add", json!({"master": master, "x": x, "y": y, "text": text})).unwrap_or(0)
}

fn connect(s: &mut Session, a: u64, b: u64, text: &str) {
    let _ = run(s, "connector.add", json!({"from": a, "to": b, "text": text}));
}

fn sticky(s: &mut Session, x: f64, y: f64, text: &str, color: &str) {
    if let Some(id) = run(s, "shape.add", json!({"master": "board.sticky", "x": x, "y": y, "text": text})) {
        let _ = s.run("format.fill", &json!({"ids": [id], "color": color}));
    }
}

fn frame(s: &mut Session, x: f64, y: f64, w: f64, h: f64, text: &str) {
    let _ = run(s, "shape.add", json!({"master": "board.frame", "x": x, "y": y, "width": w, "height": h, "text": text}));
}

/// Builds a template document.
pub fn template(id: &str) -> Option<Document> {
    let mut s = Session::new();
    s.doc.meta.diagram_type = id.to_string();
    match id {
        "blank" => {}
        "basic" => {
            // What each kind of outline looks like, ready to move and rename.
            for (master, x, y, w, h) in [
                ("decor.cloud", 3.6, 6.2, 3.0, 1.9),
                ("basic.triangle", 7.0, 6.2, 2.1, 1.9),
                ("basic.square", 3.6, 3.7, 1.9, 1.9),
                ("basic.circle", 7.0, 3.7, 1.9, 1.9),
            ] {
                let _ = s.run("shape.add", &json!({"master": master, "x": x, "y": y, "width": w, "height": h}));
            }
        }
        "flowchart" => {
            let a = add(&mut s, "flow.terminator", 4.0, 7.5, "Inicio");
            let b = add(&mut s, "flow.data", 4.0, 6.3, "Recibir solicitud");
            let c = add(&mut s, "flow.decision", 4.0, 5.0, "¿Completa?");
            let d = add(&mut s, "flow.process", 4.0, 3.6, "Procesar");
            let e = add(&mut s, "flow.process", 6.5, 5.0, "Pedir datos");
            let f = add(&mut s, "flow.terminator", 4.0, 2.4, "Fin");
            connect(&mut s, a, b, "");
            connect(&mut s, b, c, "");
            connect(&mut s, c, d, "Sí");
            connect(&mut s, c, e, "No");
            connect(&mut s, e, b, "");
            connect(&mut s, d, f, "");
        }
        "crossFunctional" => {
            let _ = s.run("page.setSize", &json!({"width": 14, "height": 8.5}));
            let l1 = run(
                &mut s,
                "shape.add",
                json!({"master": "container.swimlane", "x": 7.0, "y": 6.5, "width": 12.0, "height": 2.0, "text": "Cliente"}),
            )
            .unwrap_or(0);
            let l2 =
                run(&mut s, "shape.add", json!({"master": "container.swimlane", "x": 7.0, "y": 4.5, "width": 12.0, "height": 2.0, "text": "Ventas"}))
                    .unwrap_or(0);
            let a =
                run(&mut s, "shape.add", json!({"master": "flow.terminator", "x": 2.5, "y": 6.5, "text": "Pedido", "container": l1})).unwrap_or(0);
            let b = run(&mut s, "shape.add", json!({"master": "flow.process", "x": 4.5, "y": 4.5, "text": "Revisar", "container": l2})).unwrap_or(0);
            let c = run(&mut s, "shape.add", json!({"master": "flow.process", "x": 6.5, "y": 6.5, "text": "Pagar", "container": l1})).unwrap_or(0);
            connect(&mut s, a, b, "");
            connect(&mut s, b, c, "");
        }
        "bpmn" => {
            let p = run(&mut s, "shape.add", json!({"master": "bpmn.pool", "x": 5.5, "y": 5.0, "width": 9.0, "height": 2.5, "text": "Tienda"}))
                .unwrap_or(0);
            let a = run(&mut s, "shape.add", json!({"master": "bpmn.startEvent", "x": 2.0, "y": 5.0, "container": p})).unwrap_or(0);
            let b =
                run(&mut s, "shape.add", json!({"master": "bpmn.task", "x": 3.6, "y": 5.0, "text": "Recibir pedido", "container": p})).unwrap_or(0);
            let g = run(&mut s, "shape.add", json!({"master": "bpmn.exclusiveGateway", "x": 5.2, "y": 5.0, "container": p})).unwrap_or(0);
            let c = run(&mut s, "shape.add", json!({"master": "bpmn.task", "x": 6.8, "y": 5.6, "text": "Enviar", "container": p})).unwrap_or(0);
            let d = run(&mut s, "shape.add", json!({"master": "bpmn.task", "x": 6.8, "y": 4.3, "text": "Rechazar", "container": p})).unwrap_or(0);
            let e = run(&mut s, "shape.add", json!({"master": "bpmn.endEvent", "x": 8.6, "y": 5.0, "container": p})).unwrap_or(0);
            for (x, y, t) in [(a, b, ""), (b, g, ""), (g, c, "en stock"), (g, d, "agotado"), (c, e, ""), (d, e, "")] {
                let _ = run(&mut s, "connector.add", json!({"from": x, "to": y, "text": t, "master": "bpmn.sequenceFlow"}));
            }
        }
        "org" => {
            let ceo = add(&mut s, "org.position", 5.5, 7.0, "Ana Ruiz\nDirección");
            for (i, name) in ["Luis Paz\nTecnología", "Marta Gil\nFinanzas", "Iván Sol\nOperaciones"].iter().enumerate() {
                let x = add(&mut s, "org.position", 2.5 + i as f64 * 3.0, 5.2, name);
                connect(&mut s, ceo, x, "");
            }
            let _ = s.run("layout.apply", &json!({"algo": "tree"}));
        }
        "mindmap" => {
            let c = add(&mut s, "mind.central", 5.5, 4.25, "Proyecto");
            for t in ["Objetivos", "Equipo", "Riesgos", "Calendario", "Presupuesto", "Comunicación"] {
                let x = add(&mut s, "mind.topic", 5.5, 4.25, t);
                let _ = run(&mut s, "connector.add", json!({"from": c, "to": x, "master": "mind.branch"}));
            }
            let _ = s.run("layout.apply", &json!({"algo": "mindMap"}));
        }
        "er" => {
            let a = add(&mut s, "er.table", 2.5, 6.0, "cliente\nid PK\nnombre\nemail");
            let b = add(&mut s, "er.table", 6.5, 6.0, "pedido\nid PK\ncliente_id FK\nfecha");
            let _ = run(&mut s, "connector.add", json!({"from": a, "to": b, "master": "er.oneToMany"}));
        }
        "network" => {
            let cloud = add(&mut s, "net.cloud", 5.5, 7.2, "Internet");
            let fw = add(&mut s, "net.firewall", 5.5, 5.6, "Cortafuegos");
            let rt = add(&mut s, "net.router", 5.5, 4.3, "Enrutador");
            connect(&mut s, cloud, fw, "");
            connect(&mut s, fw, rt, "");
            for (i, t) in ["Servidor web", "Base de datos", "Equipo 1"].iter().enumerate() {
                let m = if i == 2 { "net.workstation" } else { "net.server" };
                let x = add(&mut s, m, 2.5 + i as f64 * 3.0, 2.6, t);
                connect(&mut s, rt, x, "");
            }
        }
        "whiteboard" | "brainstorm" | "retro" | "journey" | "matrix" | "kanban" => {
            if let Some(p) = s.doc.pages.first_mut() {
                p.infinite = true;
                p.width = 24.0;
                p.height = 14.0;
            }
            s.recalc_all();
            board_template(&mut s, id);
        }
        _ => return None,
    }
    let _ = s.run("select.none", &json!({}));
    Some(s.doc)
}

fn board_template(s: &mut Session, id: &str) {
    match id {
        "brainstorm" => {
            frame(s, 12.0, 7.0, 22.0, 12.0, "Lluvia de ideas: ¿cómo mejoramos la incorporación?");
            for (i, c) in ["#FFE98A", "#BDE7C6", "#BFD9F7", "#F8C9D4"].iter().enumerate() {
                sticky(s, 3.0 + i as f64 * 2.2, 10.0, "Idea", c);
            }
        }
        "retro" => {
            for (i, (t, c)) in [("Qué salió bien", "#BDE7C6"), ("Qué mejorar", "#F8C9D4"), ("Acciones", "#BFD9F7")].iter().enumerate() {
                let x = 4.0 + i as f64 * 8.0;
                frame(s, x, 7.0, 7.5, 12.0, t);
                sticky(s, x - 1.6, 10.5, "…", c);
            }
        }
        "journey" => {
            for (i, t) in ["Descubrir", "Considerar", "Comprar", "Usar", "Recomendar"].iter().enumerate() {
                let x = 2.6 + i as f64 * 4.6;
                frame(s, x, 7.0, 4.4, 12.0, t);
                sticky(s, x, 10.8, "Acción", "#BFD9F7");
                sticky(s, x, 8.8, "Emoción", "#FFE98A");
                sticky(s, x, 6.8, "Oportunidad", "#BDE7C6");
            }
        }
        "matrix" => {
            for (i, t) in
                ["Urgente · Importante", "No urgente · Importante", "Urgente · No importante", "No urgente · No importante"].iter().enumerate()
            {
                frame(s, 6.0 + (i % 2) as f64 * 10.2, 10.0 - (i / 2) as f64 * 6.2, 10.0, 6.0, t);
            }
        }
        "kanban" => {
            for (i, t) in ["Por hacer", "En curso", "Hecho"].iter().enumerate() {
                let x = 4.0 + i as f64 * 7.0;
                frame(s, x, 7.0, 6.5, 12.0, t);
                if let Some(c) = run(s, "shape.add", json!({"master": "board.card", "x": x, "y": 11.0, "text": "Tarea"})) {
                    let _ = s.run("board.setCard", &json!({"id": c, "fields": {"estado": t}}));
                }
            }
        }
        _ => {}
    }
}

/// The sample shown by `--sample`.
pub fn sample() -> Document {
    template("flowchart").unwrap_or_default()
}
