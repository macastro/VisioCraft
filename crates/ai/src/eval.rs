//! `ai-eval`: 40 diagram tasks with **structural** verifiers on the resulting graph (not "looks
//! right"): node and edge counts, roles, decision branches and labels, containment, validation.
//! Run with a provider: `visiocraft-cli ai eval --provider … --model …`.

use serde_json::{Value, json};
use visiocraft_doc::ShapeKind;
use visiocraft_engine::Session;

/// One task.
pub struct Task {
    pub id: &'static str,
    pub prompt: &'static str,
    /// Template or setup commands run first.
    pub setup: &'static [(&'static str, &'static str)],
    /// `Mode` for the run (most edit).
    pub mode: &'static str,
    pub check: fn(&mut Session, &str) -> Result<(), String>,
}

/// Facts about the current page for the verifiers.
pub struct Facts {
    pub nodes: usize,
    pub edges: usize,
    pub roles: Vec<String>,
    pub masters: Vec<String>,
    pub texts: Vec<String>,
    pub edge_labels: Vec<String>,
    pub containers: Vec<(String, usize)>,
    pub dangling: usize,
    pub errors: usize,
    pub warnings: usize,
    pub decisions_ok: bool,
    pub comments: usize,
    pub kinds: Vec<ShapeKind>,
}

pub fn facts(s: &mut Session) -> Facts {
    let g = s.graph().clone();
    let v = s.run("diagram.validate", &json!({})).unwrap_or_default();
    let issues = v.get("issues").and_then(Value::as_array).cloned().unwrap_or_default();
    let sev = |k: &str| issues.iter().filter(|i| i["severity"] == k).count();
    let decisions_ok = g.nodes.values().filter(|n| n.role == "decision").all(|n| g.outgoing(n.id).count() >= 2);
    Facts {
        nodes: g.nodes.len(),
        edges: g.edges.len(),
        roles: g.nodes.values().map(|n| n.role.clone()).collect(),
        masters: g.nodes.values().map(|n| n.master.clone()).collect(),
        texts: g.nodes.values().map(|n| n.text.to_lowercase()).collect(),
        edge_labels: g.edges.values().map(|e| e.text.to_lowercase()).collect(),
        containers: g.containers.values().map(|c| (c.kind.clone(), c.members.len())).collect(),
        dangling: g.dangling.len(),
        errors: sev("error"),
        warnings: sev("warning"),
        decisions_ok,
        comments: s.doc.comments.len(),
        kinds: s.page().map(|p| p.shapes.values().map(|x| x.kind).collect()).unwrap_or_default(),
    }
}

fn need(cond: bool, what: &str) -> Result<(), String> {
    if cond { Ok(()) } else { Err(what.to_string()) }
}

fn count(v: &[String], what: &str) -> usize {
    v.iter().filter(|x| x.as_str() == what).count()
}

fn flow(s: &mut Session, min_nodes: usize, decisions: usize) -> Result<Facts, String> {
    let f = facts(s);
    need(f.nodes >= min_nodes, &format!("expected ≥{min_nodes} nodes, got {}", f.nodes))?;
    need(count(&f.roles, "decision") >= decisions, "missing decision")?;
    need(f.decisions_ok, "a decision has fewer than two branches")?;
    need(f.dangling == 0, "dangling connectors")?;
    need(f.edges + 1 >= f.nodes, "not connected")?;
    Ok(f)
}

fn has_text(f: &Facts, t: &str) -> bool {
    f.texts.iter().any(|x| x.contains(t))
}

/// The 40 tasks.
pub fn tasks() -> Vec<Task> {
    vec![
        Task {
            id: "flow-coffee",
            prompt: "Haz un flujograma para preparar café, con una decisión '¿Hay agua?' y sus dos ramas etiquetadas Sí/No.",
            setup: &[],
            mode: "edit",
            check: |s, _| {
                flow(s, 5, 1).and_then(|f| {
                    need(
                        f.edge_labels.iter().any(|l| l.contains("sí") || l.contains("si")) && f.edge_labels.iter().any(|l| l.contains("no")),
                        "branches not labelled Sí/No",
                    )
                })
            },
        },
        Task {
            id: "flow-login",
            prompt: "Flujograma de inicio de sesión: pedir usuario y contraseña, validar, si falla volver a pedir (máximo 3 intentos), si acierta entrar.",
            setup: &[],
            mode: "edit",
            check: |s, _| flow(s, 5, 1).map(|_| ()),
        },
        Task {
            id: "flow-approval",
            prompt: "Proceso de aprobación de compras: si el monto supera 1000 lo aprueba el gerente, si no se aprueba automáticamente.",
            setup: &[],
            mode: "edit",
            check: |s, _| flow(s, 5, 1).map(|_| ()),
        },
        Task {
            id: "flow-steps",
            prompt: "Convierte estos pasos en un flujograma: 1) Recibir pedido 2) Verificar stock 3) Empaquetar 4) Enviar 5) Facturar.",
            setup: &[],
            mode: "edit",
            check: |s, _| flow(s, 5, 0).and_then(|f| need(has_text(&f, "empaquetar") && has_text(&f, "facturar"), "missing steps")),
        },
        Task {
            id: "flow-lr",
            prompt: "Un flujograma de izquierda a derecha con Inicio, Diseñar, Construir, Probar y Fin.",
            setup: &[],
            mode: "edit",
            check: |s, _| flow(s, 5, 0).map(|_| ()),
        },
        Task {
            id: "bpmn-order",
            prompt: "Proceso BPMN de un pedido en línea: evento de inicio, recibir pedido, compuerta '¿Pago aprobado?', enviar o cancelar, evento de fin.",
            setup: &[],
            mode: "edit",
            check: |s, _| flow(s, 5, 1).map(|_| ()),
        },
        Task {
            id: "class-animals",
            prompt: "Diagrama de clases: Animal (nombre, edad, comer()) con subclases Perro (ladrar()) y Gato (maullar()).",
            setup: &[],
            mode: "edit",
            check: |s, _| {
                let f = facts(s);
                need(count(&f.masters, "uml.class") >= 3, "three classes")?;
                need(s.graph().edges.values().filter(|e| e.role == "inherits").count() >= 2, "two inheritance edges")
            },
        },
        Task {
            id: "class-library",
            prompt: "Diagrama de clases de una biblioteca: Libro, Socio y Préstamo con sus asociaciones.",
            setup: &[],
            mode: "edit",
            check: |s, _| {
                let f = facts(s);
                need(count(&f.masters, "uml.class") >= 3 && f.edges >= 2, "three classes, two associations")
            },
        },
        Task {
            id: "er-shop",
            prompt: "Modelo entidad-relación de una tienda: Cliente, Pedido y Producto, con un cliente que hace muchos pedidos y pedidos con muchos productos.",
            setup: &[],
            mode: "edit",
            check: |s, _| {
                let f = facts(s);
                need(count(&f.masters, "er.table") >= 3 && f.edges >= 2, "three tables, two relationships")
            },
        },
        Task {
            id: "er-sql",
            prompt: "Crea el diagrama ER de este SQL: CREATE TABLE autor (id INT PRIMARY KEY, nombre TEXT); CREATE TABLE libro (id INT PRIMARY KEY, autor_id INT REFERENCES autor(id));",
            setup: &[],
            mode: "edit",
            check: |s, _| {
                let f = facts(s);
                need(count(&f.masters, "er.table") == 2 && f.edges == 1, "two tables, one relationship")
            },
        },
        Task {
            id: "org-csv",
            prompt: "Organigrama desde este CSV:\nnombre,cargo,jefe\nAna,Directora,\nLuis,TI,Ana\nMarta,Finanzas,Ana\nIván,Soporte,Luis\nSol,Redes,Luis",
            setup: &[],
            mode: "edit",
            check: |s, _| {
                let f = facts(s);
                need(f.nodes == 5 && f.edges == 4 && f.errors == 0, "five positions, four reporting lines")
            },
        },
        Task {
            id: "state-traffic",
            prompt: "Máquina de estados de un semáforo: rojo, verde, amarillo, con estado inicial.",
            setup: &[],
            mode: "edit",
            check: |s, _| {
                let f = facts(s);
                need(count(&f.masters, "uml.state") >= 3 && f.edges >= 3, "three states, transitions")
            },
        },
        Task {
            id: "seq-login",
            prompt: "Diagrama de secuencia: Usuario, App y Servidor durante el inicio de sesión (al menos 4 mensajes).",
            setup: &[],
            mode: "edit",
            check: |s, _| {
                let f = facts(s);
                need(count(&f.masters, "uml.lifeline") >= 3 && f.edges >= 4, "three lifelines, four messages")
            },
        },
        Task {
            id: "mind-project",
            prompt: "Mapa mental para planificar un proyecto con al menos 5 ramas.",
            setup: &[],
            mode: "edit",
            check: |s, _| {
                let f = facts(s);
                need(count(&f.masters, "mind.central") == 1 && f.nodes >= 6, "central topic and five branches")
            },
        },
        Task {
            id: "board-cluster",
            prompt: "Agrupa las notas adhesivas por tema.",
            setup: &[
                ("file.new", r#"{"template":"brainstorm"}"#),
                ("sticky.add", r#"{"text":"Guía de bienvenida"}"#),
                ("sticky.add", r#"{"text":"Guía en video"}"#),
                ("sticky.add", r#"{"text":"Mentor asignado"}"#),
                ("sticky.add", r#"{"text":"Mentor rotativo"}"#),
            ],
            mode: "edit",
            check: |s, _| {
                let headings = s.page().map(|p| p.shapes.values().filter(|x| x.master.as_deref() == Some("basic.text")).count()).unwrap_or(0);
                need(headings >= 2, "clusters with headings")
            },
        },
        Task {
            id: "board-summary",
            prompt: "Resume en tres frases lo que hay en la pizarra.",
            setup: &[("file.new", r#"{"template":"retro"}"#)],
            mode: "ask",
            check: |s, answer| {
                need(answer.trim().len() > 20, "an answer")?;
                need(s.can_undo().not(), "ask mode changed nothing")
            },
        },
        Task {
            id: "fix-decision",
            prompt: "Corrige los errores del diagrama.",
            setup: &[("code.import", r#"{"lang":"mermaid","code":"flowchart TD\n A([Inicio]) --> B{¿OK?}\n B --> C[Fin]","replace":true}"#)],
            mode: "edit",
            check: |s, _| need(facts(s).errors == 0, "validation errors remain"),
        },
        Task {
            id: "fix-dangling",
            prompt: "Hay un conector suelto: conéctalo o elimínalo.",
            setup: &[
                ("code.import", r#"{"lang":"mermaid","code":"flowchart TD\n A --> B","replace":true}"#),
                ("shape.add", r#"{"master":"basic.connector","x":6,"y":6}"#),
            ],
            mode: "edit",
            check: |s, _| need(facts(s).dangling == 0, "dangling connector"),
        },
        Task {
            id: "rename",
            prompt: "Cambia 'Paso' por 'Etapa' en todos los textos.",
            setup: &[("code.import", r#"{"lang":"mermaid","code":"flowchart TD\n A[Paso 1] --> B[Paso 2] --> C[Paso 3]","replace":true}"#)],
            mode: "edit",
            check: |s, _| {
                let f = facts(s);
                need(f.texts.iter().all(|t| !t.contains("paso")) && f.texts.iter().filter(|t| t.contains("etapa")).count() == 3, "renamed")
            },
        },
        Task {
            id: "color-decisions",
            prompt: "Pinta de amarillo todas las decisiones.",
            setup: &[("file.new", r#"{"template":"flowchart"}"#)],
            mode: "edit",
            check: |s, _| {
                let ids: Vec<_> = s.graph().nodes.values().filter(|n| n.role == "decision").map(|n| n.id).collect();
                need(
                    !ids.is_empty()
                        && ids.iter().all(|i| {
                            let c = s.value(*i, "FillForegnd").text();
                            c.starts_with("#FF") || c.starts_with("#F") && c.len() == 7 && c.get(5..7) < Some("80")
                        }),
                    "decisions yellow",
                )
            },
        },
        Task {
            id: "insert-step",
            prompt: "Inserta un paso 'Revisar' entre A y B.",
            setup: &[("code.import", r#"{"lang":"mermaid","code":"flowchart TD\n A --> B","replace":true}"#)],
            mode: "edit",
            check: |s, _| {
                let f = facts(s);
                need(f.nodes == 3 && has_text(&f, "revisar") && f.edges == 2, "A → Revisar → B")
            },
        },
        Task {
            id: "delete-reconnect",
            prompt: "Elimina el paso B y conecta A directamente con C.",
            setup: &[("code.import", r#"{"lang":"mermaid","code":"flowchart TD\n A --> B --> C","replace":true}"#)],
            mode: "edit",
            check: |s, _| {
                let f = facts(s);
                need(f.nodes == 2 && f.edges == 1 && f.dangling == 0, "A → C")
            },
        },
        Task {
            id: "comment-issues",
            prompt: "Deja comentarios señalando los problemas del diagrama, sin cambiarlo.",
            setup: &[("code.import", r#"{"lang":"mermaid","code":"flowchart TD\n A([Inicio]) --> B{¿OK?}\n B --> C[Fin]","replace":true}"#)],
            mode: "comment",
            check: |s, _| need(facts(s).comments >= 1, "a comment"),
        },
        Task {
            id: "explain",
            prompt: "Explica qué hace este diagrama.",
            setup: &[("file.new", r#"{"template":"flowchart"}"#)],
            mode: "ask",
            check: |_, a| need(a.to_lowercase().contains("solicitud") || a.to_lowercase().contains("request"), "mentions the request"),
        },
        Task {
            id: "translate",
            prompt: "Traduce todos los textos al inglés.",
            setup: &[("file.new", r#"{"template":"flowchart"}"#)],
            mode: "edit",
            check: |s, _| {
                let f = facts(s);
                need(has_text(&f, "start") && !has_text(&f, "inicio"), "translated")
            },
        },
        Task {
            id: "layout-lr",
            prompt: "Reordena el diagrama de izquierda a derecha.",
            setup: &[("file.new", r#"{"template":"flowchart"}"#)],
            mode: "edit",
            check: |s, _| {
                let g = s.graph().clone();
                let first = g.nodes.values().find(|n| n.text == "Inicio").map(|n| n.bounds[0]).unwrap_or(0.0);
                let last = g.nodes.values().find(|n| n.text == "Fin").map(|n| n.bounds[0]).unwrap_or(0.0);
                need(last > first + 1.0, "flows left to right")
            },
        },
        Task {
            id: "data-link",
            prompt: "Vincula estos datos a las formas por su nombre: nombre,ip\nweb,10.0.0.1\ndb,10.0.0.2",
            setup: &[("code.import", r#"{"lang":"mermaid","code":"flowchart LR\n w[web] --> d[db]","replace":true}"#)],
            mode: "edit",
            check: |s, _| {
                let ok = s.page().map(|p| p.shapes.values().filter(|x| x.cells.keys().any(|k| k.to_lowercase() == "prop.ip")).count()).unwrap_or(0);
                need(ok == 2, "both shapes linked")
            },
        },
        Task {
            id: "data-rule",
            prompt: "Importa nombre,cpu\nweb,90\ndb,20 , vincúlalo y colorea de rojo las formas con cpu mayor que 80.",
            setup: &[("code.import", r#"{"lang":"mermaid","code":"flowchart LR\n w[web] --> d[db]","replace":true}"#)],
            mode: "edit",
            check: |s, _| {
                let red: Vec<String> = s
                    .page()
                    .map(|p| {
                        p.shapes
                            .values()
                            .filter(|x| {
                                s.doc.value(x, "FillForegnd").text().starts_with("#E")
                                    || s.doc.value(x, "FillForegnd").text().starts_with("#F")
                                        && s.doc.value(x, "FillForegnd").text().get(3..5) < Some("80")
                            })
                            .map(|x| s.doc.text(x).to_string())
                            .collect()
                    })
                    .unwrap_or_default();
                need(red.iter().any(|t| t.starts_with("web")) && !red.iter().any(|t| t.starts_with("db")), "web red, db not")
            },
        },
        Task {
            id: "lanes",
            prompt: "Flujograma multifuncional con carriles Cliente y Ventas: el cliente pide, ventas revisa y confirma, el cliente paga.",
            setup: &[],
            mode: "edit",
            check: |s, _| {
                let f = facts(s);
                need(f.containers.len() >= 2 && f.containers.iter().all(|(_, m)| *m >= 1), "two lanes with steps")
            },
        },
        Task {
            id: "network",
            prompt: "Diagrama de red: Internet, cortafuegos, enrutador y dos servidores.",
            setup: &[],
            mode: "edit",
            check: |s, _| {
                let f = facts(s);
                need(f.nodes >= 5 && f.edges >= 4, "five devices, four links")
            },
        },
        Task {
            id: "timeline",
            prompt: "Una escala de tiempo con tres hitos: inicio, entrega y cierre.",
            setup: &[],
            mode: "edit",
            check: |s, _| need(facts(s).nodes >= 3, "three milestones"),
        },
        Task {
            id: "meeting-notes",
            prompt: "Notas de reunión: 'Primero recopilamos requisitos, luego diseñamos, si el cliente aprueba construimos, si no rediseñamos'. Conviértelo en flujograma.",
            setup: &[],
            mode: "edit",
            check: |s, _| flow(s, 4, 1).map(|_| ()),
        },
        Task {
            id: "label-branches",
            prompt: "Etiqueta con Sí/No las ramas de la decisión.",
            setup: &[(
                "code.import",
                r#"{"lang":"mermaid","code":"flowchart TD\n A([Inicio]) --> B{¿OK?}\n B --> C[Seguir]\n B --> D[Parar]\n C --> E([Fin])\n D --> E","replace":true}"#,
            )],
            mode: "edit",
            check: |s, _| {
                let f = facts(s);
                need(f.edge_labels.iter().filter(|l| !l.is_empty()).count() >= 2, "both branches labelled")
            },
        },
        Task {
            id: "mermaid-import",
            prompt: "Importa: flowchart TD\n A[Uno] --> B[Dos]\n B --> C[Tres]\n C --> A",
            setup: &[],
            mode: "edit",
            check: |s, _| {
                let f = facts(s);
                need(f.nodes == 3 && f.edges == 3, "three nodes, three edges")
            },
        },
        Task {
            id: "export-code",
            prompt: "Dame este diagrama en código Mermaid.",
            setup: &[("file.new", r#"{"template":"flowchart"}"#)],
            mode: "ask",
            check: |_, a| need(a.contains("flowchart") && a.contains("-->"), "Mermaid code"),
        },
        Task {
            id: "kanban",
            prompt: "Crea un tablero kanban con columnas Por hacer, En curso y Hecho, con al menos una tarjeta en cada una.",
            setup: &[],
            mode: "edit",
            check: |s, _| {
                let f = facts(s);
                need(
                    f.kinds.iter().filter(|k| **k == ShapeKind::Frame).count() >= 3 && f.kinds.iter().filter(|k| **k == ShapeKind::Card).count() >= 3,
                    "three columns, three cards",
                )
            },
        },
        Task {
            id: "container",
            prompt: "Agrupa los pasos B y C en un contenedor llamado 'Back office'.",
            setup: &[("code.import", r#"{"lang":"mermaid","code":"flowchart TD\n A --> B --> C --> D","replace":true}"#)],
            mode: "edit",
            check: |s, _| {
                let f = facts(s);
                need(f.containers.iter().any(|(_, m)| *m >= 2), "a container with B and C")
            },
        },
        Task {
            id: "curved",
            prompt: "Haz curvos todos los conectores.",
            setup: &[("file.new", r#"{"template":"flowchart"}"#)],
            mode: "edit",
            check: |s, _| {
                let ids: Vec<_> = s.graph().edges.keys().copied().collect();
                need(!ids.is_empty() && ids.iter().all(|i| s.num(*i, "ShapeRouteStyle") as i64 == 3), "curved connectors")
            },
        },
        Task {
            id: "plantuml",
            prompt: "Importa este PlantUML: @startuml\nclass Vehiculo\nclass Auto\nVehiculo <|-- Auto\n@enduml",
            setup: &[],
            mode: "edit",
            check: |s, _| {
                let f = facts(s);
                need(count(&f.masters, "uml.class") == 2 && f.edges == 1, "two classes, one generalization")
            },
        },
        Task {
            id: "board-to-diagram",
            prompt: "Convierte las notas adhesivas en un flujograma.",
            setup: &[
                ("file.new", r#"{"template":"blank"}"#),
                ("sticky.add", r#"{"text":"Recibir","x":2,"y":8}"#),
                ("sticky.add", r#"{"text":"Revisar","x":4,"y":8}"#),
                ("sticky.add", r#"{"text":"Publicar","x":6,"y":8}"#),
            ],
            mode: "edit",
            check: |s, _| {
                let f = facts(s);
                need(f.edges >= 2 && f.masters.iter().filter(|m| m.starts_with("flow.")).count() >= 3, "a flowchart of the notes")
            },
        },
    ]
}

trait Not {
    fn not(self) -> bool;
}
impl Not for bool {
    fn not(self) -> bool {
        !self
    }
}

/// Runs the setup of a task on a fresh session.
pub fn setup(t: &Task) -> Session {
    let mut s = Session::new();
    for (cmd, p) in t.setup {
        let v: Value = serde_json::from_str(p).unwrap_or(Value::Null);
        let _ = s.run(cmd, &v);
    }
    s.reset_history();
    s
}

/// One task's result.
#[derive(Debug, Clone)]
pub struct Score {
    pub id: &'static str,
    pub passed: bool,
    pub detail: String,
    pub tokens: u64,
}
