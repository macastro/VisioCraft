use super::*;
use visiocraft_doc::{Glue, names};

fn node(id: u64, master: &str, text: &str, x: f64) -> Shape {
    let mut s = Shape::new(ShapeId(id), ShapeKind::Shape);
    s.master = Some(master.into());
    s.text = Some(text.into());
    s.set(names::PIN_X, x);
    s.set(names::PIN_Y, 5.0);
    s
}

fn edge(id: u64, a: u64, b: u64, text: &str) -> Shape {
    let mut s = Shape::new(ShapeId(id), ShapeKind::Connector);
    s.master = Some("basic.connector".into());
    s.text = Some(text.into());
    s.begin_glue = Some(Glue { shape: ShapeId(a), point: None });
    s.end_glue = Some(Glue { shape: ShapeId(b), point: None });
    s
}

fn flow() -> Document {
    let mut d = Document::new();
    let p = &mut d.pages[0];
    p.add(node(1, "flow.terminator", "Inicio", 1.0));
    p.add(node(2, "flow.decision", "¿OK?", 3.0));
    p.add(node(3, "flow.process", "Hacer", 5.0));
    p.add(node(4, "flow.process", "Suelto", 7.0));
    p.add(edge(10, 1, 2, ""));
    p.add(edge(11, 2, 3, ""));
    let mut dangling = edge(12, 3, 3, "");
    dangling.end_glue = None;
    p.add(dangling);
    d
}

#[test]
fn derives_nodes_edges_and_validates() {
    let d = flow();
    let g = Graph::build(&d, &d.pages[0]);
    assert_eq!(g.nodes.len(), 4);
    assert_eq!(g.edges.len(), 2);
    assert_eq!(g.dangling.len(), 1);
    assert_eq!(detect_type(&d, &g), "flowchart");
    let issues = validate(&d, &d.pages[0], &g, "flowchart");
    let rules: Vec<&str> = issues.iter().map(|i| i.rule).collect();
    assert!(rules.contains(&"decision.branches"), "{rules:?}");
    assert!(rules.contains(&"node.connected"), "{rules:?}");
    assert!(rules.contains(&"connector.glued"), "{rules:?}");
    assert!(rules.contains(&"process.dead_end"), "{rules:?}");
}

#[test]
fn update_equals_build() {
    let mut d = flow();
    let mut g = Graph::build(&d, &d.pages[0]);
    // Edits: retext a node, remove a node (its edge dangles), glue the dangling connector.
    d.pages[0].shape_mut(ShapeId(3)).unwrap().text = Some("Nuevo".into());
    d.pages[0].remove(ShapeId(1));
    d.pages[0].shape_mut(ShapeId(12)).unwrap().end_glue = Some(Glue { shape: ShapeId(4), point: None });
    g.update(&d, &d.pages[0], &[ShapeId(3), ShapeId(1), ShapeId(12)]);
    assert_eq!(g, Graph::build(&d, &d.pages[0]));
}
