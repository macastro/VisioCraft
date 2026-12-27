//! The commands behind the menus of the Home tab.

use serde_json::{Value, json};
use visiocraft_doc::kurbo::Rect;
use visiocraft_doc::{ShapeId, ShapeKind, shape_bounds};

use crate::Session;

fn run(s: &mut Session, id: &str, p: Value) -> Value {
    s.run(id, &p).unwrap_or_else(|e| panic!("{id} {p}: {e}"))
}

fn add(s: &mut Session, x: f64, y: f64, w: f64, h: f64) -> ShapeId {
    let v = run(s, "shape.add", json!({"master": "basic.rectangle", "x": x, "y": y, "width": w, "height": h}));
    ShapeId(v["id"].as_u64().unwrap())
}

fn at(s: &Session, id: ShapeId) -> Rect {
    let p = s.page().unwrap();
    shape_bounds(&s.doc, p, p.shape(id).unwrap())
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

fn ids(v: &[ShapeId]) -> Vec<u64> {
    v.iter().map(|i| i.0).collect()
}

/// A grid of 3 × 2 with every shape a little out of place.
fn uneven(s: &mut Session) -> Vec<ShapeId> {
    [(1.0, 6.0), (3.1, 6.1), (6.0, 5.95), (1.1, 4.0), (3.0, 3.9), (6.1, 4.05)].map(|(x, y)| add(s, x, y, 1.0, 0.6)).to_vec()
}

#[test]
fn automatic_alignment_and_spacing_make_a_grid() {
    let mut s = Session::new();
    let v = uneven(&mut s);
    s.selection.clear();
    run(&mut s, "arrange.autoAlign", json!({}));
    for (a, b) in [(0, 1), (1, 2), (3, 4), (4, 5)] {
        assert!(close(at(&s, v[a]).center().y, at(&s, v[b]).center().y), "a row");
    }
    for a in 0..3 {
        assert!(close(at(&s, v[a]).center().x, at(&s, v[a + 3]).center().x), "a column");
    }
    run(&mut s, "arrange.autoSpace", json!({"horizontal": 0.4, "vertical": 0.3}));
    assert!(close(at(&s, v[1]).x0 - at(&s, v[0]).x1, 0.4) && close(at(&s, v[2]).x0 - at(&s, v[1]).x1, 0.4));
    assert!(close(at(&s, v[0]).y0 - at(&s, v[3]).y1, 0.3));
    assert_eq!(s.page().unwrap().spacing, Some((0.4, 0.3)), "the page keeps it");
    // Again, nothing is left to move.
    let v = run(&mut s, "arrange.autoSpace", json!({"align": true}));
    assert_eq!(v["moved"], 0);
}

#[test]
fn alignment_never_piles_shapes_up() {
    let mut s = Session::new();
    let v = [(2.0, 5.0), (2.3, 4.2), (2.6, 3.4)].map(|(x, y)| add(&mut s, x, y, 1.0, 0.7));
    s.selection.clear();
    run(&mut s, "arrange.autoSpace", json!({"align": true}));
    for (a, b) in [(0, 1), (0, 2), (1, 2)] {
        let r = at(&s, v[a]).intersect(at(&s, v[b]));
        assert!(r.width() <= 1e-6 || r.height() <= 1e-6, "{a} is over {b}");
    }
}

#[test]
fn shapes_leave_the_edge_between_sheets() {
    let mut s = Session::new();
    run(&mut s, "page.setSize", json!({"width": 8.0, "height": 6.0}));
    let out = add(&mut s, 7.9, 3.0, 1.0, 1.0);
    let inside = add(&mut s, 4.0, 3.0, 1.0, 1.0);
    let before = at(&s, inside);
    run(&mut s, "arrange.offPageBreaks", json!({}));
    s.selection.clear();
    run(&mut s, "arrange.offPageBreaks", json!({}));
    assert!(at(&s, out).x1 <= 8.0, "{:?}", at(&s, out));
    assert_eq!(at(&s, inside), before);
    assert_eq!(run(&mut s, "arrange.avoidPageBreaks", json!({}))["value"], true);
    assert_eq!(run(&mut s, "arrange.avoidPageBreaks", json!({}))["value"], false);
}

#[test]
fn a_diagram_turns_with_its_shapes_upright() {
    let mut s = Session::new();
    let (a, b) = (add(&mut s, 2.0, 4.0, 1.0, 0.5), add(&mut s, 6.0, 4.0, 1.0, 0.5));
    s.selection.clear();
    run(&mut s, "arrange.rotateDiagram", json!({"how": "right"}));
    let (ra, rb) = (at(&s, a), at(&s, b));
    assert!(close(ra.center().x, rb.center().x) && ra.center().y > rb.center().y, "the first is on top: {ra:?} {rb:?}");
    assert!(close(ra.width(), 1.0), "it did not turn itself");
    for _ in 0..3 {
        run(&mut s, "arrange.rotateDiagram", json!({"how": "right"}));
    }
    assert!(close(at(&s, a).center().x, 2.0) && close(at(&s, a).center().y, 4.0), "four quarters are a whole turn");
    assert!(s.run("arrange.rotateDiagram", &json!({"how": "inside out"})).is_err());
}

#[test]
fn distribution_by_an_edge() {
    let mut s = Session::new();
    let v = [add(&mut s, 1.5, 3.0, 1.0, 0.5), add(&mut s, 3.0, 3.0, 2.0, 0.5), add(&mut s, 7.0, 3.0, 1.0, 0.5)];
    run(&mut s, "arrange.distribute", json!({"ids": ids(&v), "axis": "horizontal", "by": "start"}));
    let x = v.map(|i| at(&s, i).x0);
    assert!(close(x[1] - x[0], x[2] - x[1]), "{x:?}");
}

#[test]
fn groups_take_and_leave_shapes_where_they_are() {
    let mut s = Session::new();
    let (a, b, c) = (add(&mut s, 2.0, 4.0, 1.0, 1.0), add(&mut s, 4.0, 4.0, 1.0, 1.0), add(&mut s, 6.0, 5.0, 1.0, 1.0));
    run(&mut s, "connector.add", json!({"from": b.0, "to": c.0}));
    let glued = |s: &Session| s.page().unwrap().shapes.values().filter(|x| x.begin_glue.is_some() && x.end_glue.is_some()).count();
    let g = ShapeId(run(&mut s, "arrange.group", json!({"ids": [a.0, b.0]}))["id"].as_u64().unwrap());
    assert_eq!(glued(&s), 1, "grouping keeps the connector joined");
    run(&mut s, "shape.rotate", json!({"ids": [g.0], "degrees": 30}));
    let same = |x: Rect, y: Rect| close(x.x0, y.x0) && close(x.y0, y.y0) && close(x.x1, y.x1) && close(x.y1, y.y1);
    let before = [a, b, c].map(|i| at(&s, i));
    run(&mut s, "arrange.addToGroup", json!({"ids": [g.0, c.0]}));
    assert_eq!(s.shape(c).unwrap().parent, Some(g));
    for (i, r) in [a, b, c].into_iter().zip(before) {
        assert!(same(at(&s, i), r), "{i}: {:?} was {r:?}", at(&s, i));
    }
    assert!(at(&s, g).union(before[2]).area() <= at(&s, g).area() + 0.5, "the frame grew to hold it");
    // Inside the group a shape moves in the page's directions.
    run(&mut s, "shape.move", json!({"ids": [c.0], "dx": 1.0, "dy": 0.0}));
    assert!(close(at(&s, c).x0, before[2].x0 + 1.0) && close(at(&s, c).y0, before[2].y0));
    run(&mut s, "shape.setPosition", json!({"ids": [c.0], "x": 6.0, "y": 5.0}));
    assert!(same(at(&s, c), before[2]));
    run(&mut s, "arrange.removeFromGroup", json!({"ids": [c.0]}));
    assert!(s.shape(c).unwrap().parent.is_none() && same(at(&s, c), before[2]));
    assert_eq!(glued(&s), 1);
    // Moving the group and one of its shapes at once moves it once.
    run(&mut s, "shape.move", json!({"ids": [g.0, a.0], "dx": 1.0, "dy": 0.0}));
    assert!(close(at(&s, a).x0, before[0].x0 + 1.0));
}

#[test]
fn a_shape_turned_into_a_group_comes_back() {
    let mut s = Session::new();
    let (a, b) = (add(&mut s, 2.0, 4.0, 2.0, 2.0), add(&mut s, 5.0, 4.0, 1.0, 1.0));
    run(&mut s, "arrange.toGroup", json!({"ids": [a.0]}));
    assert_eq!(s.shape(a).unwrap().kind, ShapeKind::Group);
    run(&mut s, "arrange.addToGroup", json!({"ids": [a.0, b.0]}));
    run(&mut s, "arrange.ungroup", json!({"ids": [a.0]}));
    assert_eq!(s.shape(a).unwrap().kind, ShapeKind::Shape);
    assert!(s.shape(b).unwrap().parent.is_none());
}

#[test]
fn a_lasso_takes_what_is_wholly_inside() {
    let mut s = Session::new();
    let (a, b) = (add(&mut s, 2.0, 2.0, 1.0, 1.0), add(&mut s, 5.0, 5.0, 1.0, 1.0));
    run(&mut s, "select.lasso", json!({"points": [[0.5, 0.5], [6.0, 0.5], [0.5, 6.0]]}));
    assert_eq!(s.selection, vec![a], "{b} is across the slanted side");
    run(&mut s, "select.lasso", json!({"points": [[4.0, 4.0], [6.0, 4.0], [6.0, 6.0], [4.0, 6.0]], "add": true}));
    assert_eq!(s.selection, vec![a, b]);
    assert!(s.run("select.lasso", &json!({"points": [[0.0, 0.0]]})).is_err());
}

#[test]
fn selecting_by_several_kinds_and_layers() {
    let mut s = Session::new();
    let (a, b) = (add(&mut s, 2.0, 2.0, 1.0, 1.0), add(&mut s, 5.0, 5.0, 1.0, 1.0));
    let line = run(&mut s, "connector.add", json!({"from": a.0, "to": b.0}))["id"].as_u64().unwrap();
    run(&mut s, "select.by", json!({"kinds": ["connector", "group"]}));
    assert_eq!(ids(&s.selection), vec![line]);
    let n = run(&mut s, "layer.add", json!({"name": "Notas"}))["index"].clone();
    run(&mut s, "layer.assign", json!({"layer": n, "ids": [b.0]}));
    run(&mut s, "select.by", json!({"layers": [n]}));
    assert_eq!(s.selection, vec![b]);
    // An area takes a group, not its parts.
    let g = run(&mut s, "arrange.group", json!({"ids": [a.0, b.0]}))["id"].as_u64().unwrap();
    run(&mut s, "select.by", json!({"region": [0.0, 0.0, 9.0, 9.0], "kinds": ["shape", "group"]}));
    assert_eq!(ids(&s.selection), vec![g]);
}

#[test]
fn pasting_as_something_else() {
    let mut s = Session::new();
    let a = add(&mut s, 2.0, 2.0, 1.0, 1.0);
    run(&mut s, "shape.setText", json!({"id": a.0, "text": "Hola"}));
    run(&mut s, "shape.setLink", json!({"id": a.0, "target": "https://example.com"}));
    run(&mut s, "format.fill", json!({"ids": [a.0], "color": "#112233"}));
    run(&mut s, "edit.copy", json!({"ids": [a.0]}));
    let new = |s: &mut Session, how: &str| {
        let before: Vec<ShapeId> = s.page().unwrap().shapes.keys().copied().collect();
        run(s, "edit.pasteSpecial", json!({"as": how}));
        s.page().unwrap().shapes.values().find(|x| !before.contains(&x.id)).unwrap().clone()
    };
    assert!(new(&mut s, "shapes").link.is_some());
    assert!(new(&mut s, "unlinked").link.is_none());
    let t = new(&mut s, "text");
    assert_eq!((t.kind, s.doc.text(&t).to_string().as_str()), (ShapeKind::Text, "Hola"));
    assert_eq!(new(&mut s, "picture").kind, ShapeKind::Image);
    let b = add(&mut s, 5.0, 5.0, 1.0, 1.0);
    s.selection = vec![b];
    run(&mut s, "edit.pasteSpecial", json!({"as": "format"}));
    assert_eq!(s.value(b, "FillForegnd").text(), "#112233");
    run(&mut s, "edit.pasteLink", json!({"ids": [b.0]}));
    assert!(s.shape(b).unwrap().link.is_some());
}

#[test]
fn quick_styles_follow_the_theme_until_a_colour_is_chosen() {
    let mut s = Session::new();
    let a = add(&mut s, 2.0, 2.0, 1.0, 1.0);
    let fill = |s: &Session| s.value(a, "FillForegnd").text();
    run(&mut s, "format.quickStyle", json!({"accent": 3, "row": 5}));
    let first = fill(&s);
    assert_eq!(first, s.doc.theme.palette()[2]);
    let other = visiocraft_doc::themes().into_iter().find(|t| t.palette()[2] != first).unwrap();
    run(&mut s, "design.theme", json!({"name": other.name}));
    assert_eq!(fill(&s), other.palette()[2], "the style changes with the theme");
    run(&mut s, "format.allowThemes", json!({"value": false}));
    let kept = fill(&s);
    let back = visiocraft_doc::themes().into_iter().find(|t| t.palette()[2] != kept).unwrap();
    run(&mut s, "design.theme", json!({"name": back.name}));
    assert_eq!(fill(&s), kept, "themes are not allowed on it");
    run(&mut s, "format.allowThemes", json!({"value": true}));
    run(&mut s, "format.fill", json!({"color": "#010203"}));
    run(&mut s, "design.theme", json!({"name": other.name}));
    assert_eq!(fill(&s), "#010203");
    for (cmd, cell, theme) in [("format.fill", "FillForegnd", other.fill.clone()), ("format.line", "LineColor", other.line.clone())] {
        run(&mut s, cmd, json!({"color": "default"}));
        assert_eq!(s.value(a, cell).text(), theme, "{cmd}");
    }
    run(&mut s, "format.quickStyle", json!({"variant": 2}));
    run(&mut s, "format.removeTheme", json!({}));
    assert_eq!((fill(&s).as_str(), s.value(a, "LineColor").text().as_str()), ("#FFFFFF", "#000000"));
}

#[test]
fn shadows_of_the_three_kinds_and_oblique_depth() {
    let mut s = Session::new();
    let a = add(&mut s, 4.0, 4.0, 1.0, 1.0);
    let drawn = |s: &Session| {
        let scene = visiocraft_render::build(&s.doc, s.page().unwrap(), &visiocraft_render::SceneOptions::default());
        (scene.items.len(), scene.content_bounds().unwrap())
    };
    let bare = drawn(&s);
    for p in [
        json!({"kind": "outer", "dx": 0.1, "blur": 4}),
        json!({"kind": "inner", "dx": 0.1, "blur": 4}),
        json!({"kind": "floor", "slant": 45, "height": 0.5}),
    ] {
        run(&mut s, "format.shadow", p.clone());
        let now = drawn(&s);
        assert!(now.0 > bare.0, "{p} draws nothing");
        assert_eq!(now.1.width() > bare.1.width() + 0.05, p["kind"] != "inner", "{p}: {:?}", now.1);
    }
    assert!(s.run("format.shadow", &json!({"kind": "sideways"})).is_err());
    run(&mut s, "format.shadow", json!({"on": false}));
    run(&mut s, "format.rotate3d", json!({"oblique": "topRight"}));
    let now = drawn(&s).1;
    assert!(now.y1 > bare.1.y1 + 0.02 && now.x1 > bare.1.x1 + 0.02 && now.y0 > bare.1.y0 - 0.05, "{now:?} {:?}", bare.1);
    run(&mut s, "format.rotate3d", json!({"x": 20}));
    assert_eq!(s.num(a, "RotationType"), 0.0);
}

/// What File › Options asks of the engine.
#[test]
fn options_that_the_engine_obeys() {
    let mut s = Session::new();
    let add = |s: &mut Session, x: f64| {
        s.run("shape.add", &json!({"master": "flow.process", "x": x, "y": 5.0, "text": "Paso"})).unwrap()["id"].as_u64().unwrap()
    };
    let (a, b) = (add(&mut s, 2.0), add(&mut s, 8.0));
    let line = s.run("connector.add", &json!({"from": a, "to": b})).unwrap()["id"].as_u64().unwrap();
    s.run("format.line", &json!({"ids": [line], "color": "#FF0000"})).unwrap();
    // Away from the connector nothing happens; over it, it is split in two.
    let far = s.run("shape.add", &json!({"master": "flow.process", "x": 5.0, "y": 8.0})).unwrap()["id"].as_u64().unwrap();
    assert!(s.run("connector.split", &json!({"shape": far})).unwrap()["connector"].is_null());
    let c = add(&mut s, 5.0);
    let new = s.run("connector.split", &json!({"shape": c})).unwrap()["connector"].as_u64().unwrap();
    let ends = |s: &Session, id: u64| {
        let x = s.shape(ShapeId(id)).unwrap();
        (x.begin_glue.unwrap().shape.0, x.end_glue.unwrap().shape.0)
    };
    assert_eq!((ends(&s, line), ends(&s, new)), ((a, c), (c, b)));
    let color = |s: &Session, id: u64| s.doc.value(s.shape(ShapeId(id)).unwrap(), "LineColor").text();
    assert_eq!(color(&s, line), color(&s, new), "both halves look the same");
    assert!(!s.shape(ShapeId(new)).unwrap().cells.contains_key("LineWeight"), "what was not changed still follows the theme");
    assert!(s.run("connector.split", &json!({"shape": c})).unwrap()["connector"].is_null(), "only once");
    // Deleting a shape with what is glued to it.
    s.run("shape.delete", &json!({"ids": [c], "connectors": true})).unwrap();
    assert!(s.shape(ShapeId(line)).is_none() && s.shape(ShapeId(new)).is_none() && s.shape(ShapeId(a)).is_some());
    // An area that also takes what it touches.
    let hits = |s: &mut Session, partial: bool| {
        s.run("select.by", &json!({"region": [1.9, 4.9, 2.1, 5.1], "partial": partial})).unwrap();
        s.selection.len()
    };
    assert_eq!((hits(&mut s, false), hits(&mut s, true)), (0, 1));
    // As many changes back as asked for, also after opening another drawing.
    s.undo_limit = 3;
    for i in 0..6 {
        s.run("shape.move", &json!({"ids": [a], "dx": 0.1 * f64::from(i + 1), "dy": 0.0})).unwrap();
    }
    assert_eq!(s.undo_depth(), 3);
    s.automation = false;
    s.run("file.new", &json!({})).unwrap();
    assert_eq!((s.undo_limit, s.automation), (3, false));
    assert!(s.run("plugin.run", &json!({"name": "x"})).is_err());
}

#[test]
fn texts_in_other_encodings_and_svg_with_its_drawing() {
    use crate::cmd::io::{decode, read_any, read_as, undeclared, write_with};
    assert_eq!(decode(b"Revisi\xf3n", None), "Revisión");
    assert_eq!(decode(&[0xcf, 0xf0, 0xe8], Some("windows-1251")), "При");
    assert_eq!(decode("ñ".as_bytes(), Some("windows-1251")), "ñ", "UTF-8 is always recognized");
    let mmd = b"graph TD\nA[Revisi\xf3n] --> B[Fin]\n";
    assert!(undeclared("x.mmd", mmd) && !undeclared("x.vsdx", mmd) && !undeclared("x.mmd", b"graph TD"));
    assert!(!undeclared("x.svg", b"<?xml version='1.0' encoding='ISO-8859-1'?><svg>\xf3</svg>"));
    let d = read_as("x.mmd", mmd, Some("nada")).unwrap();
    assert!(d.pages[0].shapes.values().any(|s| d.text(s) == "Revisión"));
    let mut s = Session::new();
    s.run("file.new", &json!({"template": "flowchart"})).unwrap();
    s.run("comment.add", &json!({"text": "privado"})).unwrap();
    let plain = write_with("x.svg", &s.doc, s.page, false).unwrap();
    let whole = write_with("x.svg", &s.doc, s.page, true).unwrap();
    assert!(whole.len() > plain.len());
    let back = read_any("x.svg", &whole).unwrap();
    let count = |d: &visiocraft_doc::Document| d.pages.iter().map(|p| p.shapes.len()).sum::<usize>();
    assert_eq!(count(&back), count(&s.doc));
    assert!(back.masters.len() == s.doc.masters.len() && back.comments.is_empty(), "the comments stay here");
    // A drawing that is not one: the picture is read.
    let broken = String::from_utf8(whole).unwrap().replace("visiocraft-drawing\">", "visiocraft-drawing\">!!");
    assert!(read_any("x.svg", broken.as_bytes()).is_ok());
}

#[test]
fn a_table_with_other_column_names_becomes_a_flowchart() {
    let mut s = Session::new();
    let csv = "n,actividad,va\n1,Pedir,2\n2,Entregar,\n";
    let columns = json!({"id": "n", "text": "actividad", "next": "va"});
    s.run("data.toFlowchart", &json!({"csv": csv, "columns": columns})).unwrap();
    let page = s.page().unwrap();
    assert!(page.shapes.values().any(|x| s.doc.text(x) == "Entregar"));
    assert_eq!(page.shapes.values().filter(|x| x.kind.is_one_d()).count(), 1);
    assert!(s.run("data.toFlowchart", &json!({"csv": csv, "columns": {"id": "nada"}})).is_err());
}

#[test]
fn a_flowchart_from_a_table_lands_on_the_page_and_follows_the_theme() {
    let mut s = Session::new();
    s.run("design.theme", &json!({"name": "Bosque"})).unwrap();
    let csv = "id,paso,siguiente,tipo,carril\n1,Pedido,2,start,Cliente\n2,Revisar,3,process,Ventas\n3,Fin,,end,Cliente\n";
    s.run("data.toFlowchart", &json!({"csv": csv})).unwrap();
    let inside = |s: &Session| {
        let page = s.page().unwrap();
        let whole = visiocraft_doc::kurbo::Rect::new(0.0, 0.0, page.width, page.height).inflate(0.01, 0.01);
        page.shapes.values().all(|x| {
            let r = visiocraft_doc::shape_bounds(&s.doc, page, x);
            r.x0 >= whole.x0 && r.y0 >= whole.y0 && r.x1 <= whole.x1 && r.y1 <= whole.y1
        })
    };
    assert!(inside(&s));
    let size = |s: &Session| (s.page().unwrap().width, s.page().unwrap().height);
    let one = size(&s);
    for x in s.page().unwrap().shapes.values().filter(|x| x.kind.is_one_d() || x.container.is_some()) {
        assert_eq!(x.cells.get("LineColor").and_then(|c| c.formula.as_deref()), Some("THEMEVAL(\"line\")"), "{x:?}");
    }
    // The next ones go under it or, without room, beside it on more sheets; never on top.
    for _ in 0..2 {
        s.run("data.toFlowchart", &json!({"csv": csv})).unwrap();
        assert!(inside(&s));
    }
    assert!(size(&s).0 > one.0);
    let page = s.page().unwrap();
    let lanes: Vec<_> =
        page.shapes.values().filter(|x| x.container.is_some()).map(|x| visiocraft_doc::shape_bounds(&s.doc, page, x).inflate(-0.01, -0.01)).collect();
    for (i, a) in lanes.iter().enumerate() {
        assert!(lanes.iter().skip(i + 1).all(|b| a.intersect(*b).area() <= 0.0), "{lanes:?}");
    }
}

#[test]
fn a_mind_map_lays_itself_out() {
    let mut s = Session::new();
    let root = s.run("shape.add", &json!({"master": "mind.central", "x": 5.5, "y": 4.0})).unwrap()["id"].as_u64().unwrap();
    for _ in 0..4 {
        let t = s.run("mindmap.addTopic", &json!({"parent": root})).unwrap()["id"].clone();
        for _ in 0..3 {
            s.run("mindmap.addTopic", &json!({"parent": t})).unwrap();
        }
    }
    let page = s.page().unwrap();
    let boxes: Vec<_> = page.shapes.values().filter(|x| !x.kind.is_one_d()).map(|x| visiocraft_doc::shape_bounds(&s.doc, page, x)).collect();
    assert_eq!(boxes.len(), 17);
    for (i, a) in boxes.iter().enumerate() {
        assert!(boxes.iter().skip(i + 1).all(|b| a.intersect(*b).area() <= 0.0), "topics on top of each other");
    }
    let c = visiocraft_doc::shape_bounds(&s.doc, page, page.shape(ShapeId(root)).unwrap()).center();
    assert!((c.x - 5.5).abs() < 1e-6 && (c.y - 4.0).abs() < 1e-6, "the centre stays");
    for b in page.shapes.values().filter(|x| x.master.as_deref() == Some("mind.branch")) {
        let from = visiocraft_doc::shape_bounds(&s.doc, page, page.shape(b.begin_glue.unwrap().shape).unwrap());
        assert!((s.num(b.id, "BeginY") - from.center().y).abs() < 1e-6, "branches leave by the sides");
    }
    // One step back takes away one topic and puts the others where they were.
    s.run("edit.undo", &json!({})).unwrap();
    assert_eq!(s.page().unwrap().shapes.values().filter(|x| !x.kind.is_one_d()).count(), 16);
}

#[test]
fn notes_by_colour_name_are_soft_and_round_shapes_take_a_radius() {
    let mut s = Session::new();
    let n = s.run("sticky.add", &json!({"text": "a", "color": "blue"})).unwrap()["id"].as_u64().unwrap();
    assert_eq!(s.doc.value(s.shape(ShapeId(n)).unwrap(), "FillForegnd").text().to_uppercase(), "#BFD9F7");
    let r =
        s.run("shape.add", &json!({"master": "basic.roundedRectangle", "x": 3, "y": 3, "width": 4, "height": 3})).unwrap()["id"].as_u64().unwrap();
    s.run("format.line", &json!({"ids": [r], "rounding": 0.1})).unwrap();
    assert!((s.num(ShapeId(r), "User.r") - 0.1).abs() < 1e-9);
    s.run("format.line", &json!({"ids": [r], "rounding": 9})).unwrap();
    assert!((s.num(ShapeId(r), "User.r") - 1.5).abs() < 1e-9);
}

#[test]
fn a_class_diagram_keeps_its_whole_and_its_place() {
    let mut s = Session::new();
    s.run("insert.text", &json!({"text": "Clases", "x": 5.5, "y": 8, "width": 9})).unwrap();
    let code = "classDiagram\nclass Pedido {\n+int n\n+total() Dinero\n}\nPedido *-- Linea\nPago <|-- Tarjeta\nPago <|.. Vale\nLinea --* Caja\n";
    s.run("code.import", &json!({"lang": "mermaid", "code": code})).unwrap();
    let page = s.page().unwrap();
    let name = |id: ShapeId| s.doc.text(page.shape(id).unwrap()).lines().next().unwrap_or("").to_string();
    let ends = |m: &str| -> Vec<(String, String)> {
        page.shapes
            .values()
            .filter(|x| x.master.as_deref() == Some(m))
            .map(|x| (name(x.begin_glue.unwrap().shape), name(x.end_glue.unwrap().shape)))
            .collect()
    };
    let mut whole: Vec<String> = ends("uml.composition").into_iter().map(|e| e.0).collect();
    whole.sort();
    assert_eq!(whole, ["Caja", "Pedido"]);
    assert_eq!(ends("uml.inheritance"), [("Tarjeta".to_string(), "Pago".to_string())]);
    assert_eq!(ends("uml.realization").len(), 1);
    let y = |t: &str| page.shapes.values().find(|x| !x.kind.is_one_d() && name(x.id) == t).map(|x| s.num(x.id, "PinY")).unwrap();
    assert!(y("Pago") > y("Tarjeta"), "the parent on top");
    for x in page.shapes.values().filter(|x| x.master.as_deref() == Some("uml.class")) {
        let r = visiocraft_doc::shape_bounds(&s.doc, page, x);
        assert!(r.x0 >= 0.0 && r.x1 <= page.width && r.y1 < 7.8, "{r:?}");
    }
    let back = s.run("code.export", &json!({"lang": "mermaid"})).unwrap().to_string();
    assert!(back.contains("*--") && back.contains("..|>"), "{back}");
}

#[test]
fn the_values_of_a_server_go_under_its_name() {
    let mut s = Session::new();
    let id = s.run("shape.add", &json!({"master": "net.server", "x": 4, "y": 4, "text": "Web"})).unwrap()["id"].as_u64().unwrap();
    s.run("data.import", &json!({"name": "d", "csv": "equipo,carga\nWeb,45", "key": "equipo"})).unwrap();
    s.run("data.link", &json!({"source": "d"})).unwrap();
    s.run("data.graphicStyle", &json!({"style": "bar", "source": "d"})).unwrap();
    s.run("data.graphicPosition", &json!({"position": "below"})).unwrap();
    let page = s.page().unwrap();
    let x = page.shape(ShapeId(id)).unwrap();
    let label = visiocraft_doc::fields::graphic_label_rect(&s.doc, page, x).unwrap();
    assert!(label.y1 < visiocraft_doc::shape_bounds(&s.doc, page, x).y0 - 0.2, "{label:?}");
}

#[test]
fn the_names_of_relationships_fit_between_the_tables() {
    let mut s = Session::new();
    let sql = "CREATE TABLE a (id INT PRIMARY KEY);\nCREATE TABLE b (id INT PRIMARY KEY, identificador_largo INT REFERENCES a(id));";
    s.run("er.fromSql", &json!({"sql": sql})).unwrap();
    let page = s.page().unwrap();
    let mut boxes: Vec<_> = page.shapes.values().filter(|x| !x.kind.is_one_d()).map(|x| visiocraft_doc::shape_bounds(&s.doc, page, x)).collect();
    boxes.sort_by(|a, b| a.x0.total_cmp(&b.x0));
    assert!(boxes[1].x0 - boxes[0].x1 > visiocraft_text::measure("identificador_largo", 0.1528) + 0.2, "{boxes:?}");
}

#[test]
fn each_page_gives_the_code_of_its_own_kind_with_its_names() {
    let mut s = Session::new();
    s.run("code.import", &json!({"lang": "mermaid", "code": "erDiagram\n  CLIENTE ||--o{ PEDIDO : hace\n  PEDIDO {\n    int id PK\n  }\n"})).unwrap();
    s.run("page.add", &json!({})).unwrap();
    let classes = "classDiagram\n  class Pedido {\n    +total() Dinero\n  }\n  class L[\"Línea de pedido\"]\n  Pedido *-- L\n";
    s.run("code.import", &json!({"lang": "mermaid", "code": classes})).unwrap();
    for (lang, name) in [("mermaid", "[\"Línea de pedido\"]"), ("plantuml", "class \"Línea de pedido\" as ")] {
        let out = s.run("code.export", &json!({"lang": lang})).unwrap();
        let code = out["code"].as_str().unwrap().to_string();
        assert_eq!(out["kind"], "class", "the first page's kind is not this one's");
        assert!(code.contains("class Pedido {") && code.contains(name) && code.contains("Pedido *-- n"), "{code}");
        let back = visiocraft_formats::code::parse(lang, &code).unwrap();
        let labels: Vec<&str> = back.nodes.iter().map(|n| n.label.as_str()).collect();
        assert_eq!((labels.len(), back.edges.len()), (2, 1), "{code}");
        assert!(labels.contains(&"Pedido\n+total() Dinero") && labels.contains(&"Línea de pedido"), "{labels:?}");
    }
    let first = s.doc.pages[0].id;
    s.run("page.select", &json!({"id": first})).unwrap();
    let out = s.run("code.export", &json!({"lang": "mermaid"})).unwrap();
    assert!(out["kind"] == "er" && out["code"].as_str().unwrap().contains("CLIENTE ||--o{ PEDIDO"), "{out}");
}

#[test]
fn a_diagram_opened_from_code_is_wholly_on_the_page() {
    let code = "flowchart LR\n A([Received]) --> B[Check stock]\n B --> C{In stock?}\n C -->|Yes| D[Pack the order]\n C -->|No| E[Order from supplier]\n E --> B\n D --> F[/Print the label/]\n F --> G[(Orders database)]\n F --> H([Shipped])\n";
    let mut s = Session::new();
    s.run("file.load", &json!({"name": "x.mmd", "data": code})).unwrap();
    let page = s.page().unwrap();
    for x in page.shapes.values() {
        let r = shape_bounds(&s.doc, page, x);
        assert!(r.x0 >= 0.0 && r.y0 >= 0.0 && r.x1 <= page.width && r.y1 <= page.height, "{:?}: {r:?} in {} × {}", x.name, page.width, page.height);
    }
    assert!(!s.dirty && !s.can_undo());
}
