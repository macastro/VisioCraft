use super::*;

#[test]
fn mermaid_flowchart_round_trip() {
    let src = "flowchart LR\n  A([Inicio]) --> B{¿Válido?}\n  B -->|Sí| C[Procesar]\n  B -- No --> D[(Base)]\n  C & D --> E((Fin))\n  subgraph S1 [Back office]\n    C\n  end\n  %% comentario\n";
    let spec = parse_mermaid(src).unwrap();
    assert_eq!(spec.nodes.len(), 5);
    assert_eq!(spec.edges.len(), 5);
    assert_eq!(spec.nodes.iter().find(|n| n.id == "B").unwrap().shape, "decision");
    assert_eq!(spec.nodes.iter().find(|n| n.id == "D").unwrap().shape, "database");
    assert_eq!(spec.edges.iter().find(|e| e.to == "D").unwrap().label, "No");
    assert_eq!(spec.nodes.iter().find(|n| n.id == "C").unwrap().group.as_deref(), Some("S1"));
    let again = parse_mermaid(&emit_mermaid(&spec)).unwrap();
    assert_eq!(again.nodes.len(), spec.nodes.len());
    assert_eq!(
        again.edges.iter().map(|e| (&e.from, &e.to, &e.label)).collect::<Vec<_>>(),
        spec.edges.iter().map(|e| (&e.from, &e.to, &e.label)).collect::<Vec<_>>()
    );
}

#[test]
fn mermaid_other_diagrams() {
    let seq = parse_mermaid("sequenceDiagram\n  participant A as Alicia\n  A->>B: Hola\n  B-->>A: Adiós\n").unwrap();
    assert_eq!((seq.nodes.len(), seq.edges.len()), (2, 2));
    assert_eq!(seq.edges[1].style, "reply");
    let cls = parse_mermaid("classDiagram\n  class Animal {\n    +String nombre\n    +comer()\n  }\n  Animal <|-- Perro\n  Perro --> Hueso : come\n")
        .unwrap();
    assert_eq!(cls.edges[0].style, "inherit");
    assert_eq!(cls.edges[0].from, "Perro");
    assert!(cls.nodes.iter().find(|n| n.id == "Animal").unwrap().label.contains("+comer()"));
    let er = parse_mermaid("erDiagram\n  CLIENTE ||--o{ PEDIDO : hace\n  CLIENTE {\n    int id PK\n  }\n").unwrap();
    assert_eq!(er.edges[0].style, "one-many");
    let st = parse_mermaid("stateDiagram-v2\n  [*] --> Inactivo\n  Inactivo --> Activo : iniciar\n  Activo --> [*]\n").unwrap();
    assert_eq!(st.nodes.iter().filter(|n| n.shape == "start" || n.shape == "end").count(), 2);
    let mm = parse_mermaid("mindmap\n  root((Proyecto))\n    Metas\n      Meta 1\n    Equipo\n").unwrap();
    assert_eq!(mm.parents.len(), 3);
    for spec in [seq, cls, er, st, mm] {
        let text = emit_mermaid(&spec);
        let back = parse_mermaid(&text).unwrap();
        assert_eq!(back.edges.len(), spec.edges.len(), "{text}");
        let doc = to_document(&spec);
        assert!(doc.pages[0].shapes.len() >= spec.nodes.len());
    }
}

#[test]
fn plantuml_and_dot() {
    let p = parse_plantuml("@startuml\nclass Vehiculo\nclass Auto\nVehiculo <|-- Auto\nAuto --> Motor : tiene\n@enduml").unwrap();
    assert_eq!(p.kind, "class");
    assert_eq!(p.edges.len(), 2);
    let s = parse_plantuml("@startuml\nparticipant Cliente\nCliente -> Servidor : pedir\nServidor --> Cliente : responder\n@enduml").unwrap();
    assert_eq!(s.kind, "sequence");
    let u = parse_plantuml("@startuml\nactor Usuario\nUsuario --> (Entrar)\n@enduml").unwrap();
    assert_eq!(u.kind, "usecase");
    assert!(parse_plantuml(&emit_plantuml(&p)).unwrap().edges.len() == 2);
    let d =
        parse_dot("digraph G { rankdir=LR; a [label=\"Inicio\", shape=box]; a -> b -> c [label=\"x\"]; subgraph cluster_1 { label=\"Grupo\"; c; } }")
            .unwrap();
    assert_eq!(d.nodes.len(), 3);
    assert_eq!(d.edges.len(), 2);
    assert_eq!(d.direction, "LR");
    assert_eq!(d.nodes.iter().find(|n| n.id == "a").unwrap().label, "Inicio");
    let again = parse_dot(&emit_dot(&d)).unwrap();
    assert_eq!(again.edges.len(), 2);
}

#[test]
fn hostile_code_is_safe() {
    for src in [
        "",
        "flowchart",
        "graph TD\nA-->",
        "graph TD\n[[[[[[",
        "sequenceDiagram\n->>:",
        "erDiagram\n{",
        "digraph {",
        "digraph G { a -> }",
        "@startuml\n->\n@enduml",
        "mindmap\n  (((",
    ] {
        let _ = parse_mermaid(src);
        let _ = parse_dot(src);
        let _ = parse_plantuml(src);
    }
}
