use super::*;

#[test]
fn new_document_has_stencils_and_a_page() {
    let d = Document::new();
    assert_eq!(d.pages.len(), 1);
    assert!(d.masters.len() > 60, "{} masters", d.masters.len());
    for (_, m) in d.masters.iter() {
        assert!(stencils::STENCILS.iter().any(|(s, _, _)| *s == m.stencil), "{} has unknown stencil {}", m.id, m.stencil);
    }
}

#[test]
fn cells_inherit_from_master_then_defaults() {
    let mut d = Document::new();
    let id = d.alloc_id();
    let mut s = Shape::new(id, ShapeKind::Shape);
    s.master = Some("board.sticky".into());
    assert_eq!(d.value(&s, names::FILL_FOREGND), CellValue::Str("#FFE98A".into()));
    assert_eq!(d.value(&s, names::ANGLE), CellValue::Num(0.0));
    s.set(names::FILL_FOREGND, "#FF0000");
    assert_eq!(d.value(&s, names::FILL_FOREGND), CellValue::Str("#FF0000".into()));
    d.pages[0].add(s);
    assert_eq!(d.shape_count(), 1);
}

#[test]
fn remove_unglues_connectors() {
    let mut p = Page::new(1, "p");
    let a = Shape::new(ShapeId(1), ShapeKind::Shape);
    let mut c = Shape::new(ShapeId(2), ShapeKind::Connector);
    c.begin_glue = Some(Glue { shape: ShapeId(1), point: None });
    p.add(a);
    p.add(c);
    assert_eq!(p.remove(ShapeId(1)).len(), 1);
    assert!(p.shape(ShapeId(2)).is_some_and(|c| c.begin_glue.is_none()));
    assert_eq!(p.paint_order(), vec![ShapeId(2)]);
}

#[test]
fn comment_mentions() {
    let c = Comment {
        id: 1,
        page: 1,
        shape: None,
        at: (0.0, 0.0),
        author: "a".into(),
        text: "hola @ana y @luis.p, mira".into(),
        time: String::new(),
        replies: vec![],
        reactions: vec![],
        resolved: false,
    };
    assert_eq!(c.mentions(), vec!["ana", "luis.p"]);
}

#[test]
fn document_roundtrips_through_json() {
    let mut d = Document::new();
    let id = d.alloc_id();
    let mut s = Shape::new(id, ShapeKind::Shape);
    s.master = Some("flow.process".into());
    s.set(names::PIN_X, 2.0);
    s.set_formula(names::WIDTH, "Height*2");
    d.pages[0].add(s);
    let json = serde_json::to_string(&d).unwrap();
    let back: Document = serde_json::from_str(&json).unwrap();
    assert_eq!(back, d);
}
