//! The commands behind the options of the ribbon's prototypes.

use serde_json::{Value, json};
use visiocraft_doc::{ShapeId, names, shape_bounds};

use crate::Session;

fn run(s: &mut Session, id: &str, p: Value) -> Value {
    s.run(id, &p).unwrap_or_else(|e| panic!("{id} {p}: {e}"))
}

fn id_of(v: &Value) -> ShapeId {
    ShapeId(v["id"].as_u64().unwrap())
}

fn text(s: &Session, id: ShapeId) -> String {
    s.doc.text(s.shape(id).unwrap()).to_string()
}

fn shape(s: &mut Session, text: &str) -> ShapeId {
    let v = run(s, "shape.add", json!({"master": "basic.rectangle", "x": 4, "y": 4, "text": text}));
    id_of(&v)
}

#[test]
fn drawing_tools_make_shapes() {
    let mut s = Session::new();
    for (kind, pts, w) in [
        ("rectangle", json!([[1, 1], [3, 2]]), 2.0),
        ("ellipse", json!([[1, 1], [3, 2]]), 2.0),
        ("arc", json!([[1, 1], [2, 3]]), 1.0),
        ("freeform", json!([[1, 1], [2, 2], [3, 1], [4, 2]]), 3.0),
    ] {
        let id = id_of(&run(&mut s, "shape.draw", json!({"kind": kind, "points": pts})));
        let page = s.page().unwrap();
        let r = shape_bounds(&s.doc, page, page.shape(id).unwrap());
        assert!((r.width() - w).abs() < 0.2 && (r.x0 - 1.0).abs() < 0.1, "{kind}: {r:?}");
    }
    let id = id_of(&run(&mut s, "shape.draw", json!({"kind": "line", "points": [[1, 1], [5, 2]]})));
    assert_eq!((s.num(id, names::BEGIN_X), s.num(id, names::END_X)), (1.0, 5.0));
    assert!(s.run("shape.draw", &json!({"kind": "freeform", "points": [[1, 1], [1, 1]]})).is_err());
    assert!(s.run("shape.draw", &json!({"kind": "rombo", "points": [[1, 1], [2, 2]]})).is_err());
}

#[test]
fn text_options() {
    let mut s = Session::new();
    let id = shape(&mut s, "revisar pedido");
    s.selection = vec![id];
    run(&mut s, "text.case", json!({"mode": "title"}));
    assert_eq!(text(&s, id), "Revisar Pedido");
    run(&mut s, "text.bullets", json!({}));
    assert_eq!((s.num(id, "Para.Bullet"), s.num(id, names::PARA_HORZ_ALIGN)), (1.0, 0.0));
    run(&mut s, "text.bullets", json!({}));
    assert_eq!(s.num(id, "Para.Bullet"), 0.0);
    run(&mut s, "text.indent", json!({"by": 2}));
    run(&mut s, "text.indent", json!({"by": -1}));
    assert!((s.num(id, "Para.IndLeft") - 0.1).abs() < 1e-9);
    run(&mut s, "text.rotate", json!({}));
    assert!((s.num(id, names::TXT_ANGLE) - std::f64::consts::FRAC_PI_2).abs() < 1e-9);
    run(&mut s, "text.block", json!({"x": 0.5, "y": -0.2, "width": 1, "height": 0.3}));
    assert_eq!(s.num(id, "TxtPinY"), -0.2);
    run(&mut s, "text.block", json!({"reset": true}));
    assert!(s.doc.cell(s.shape(id).unwrap(), "TxtWidth").is_none());
    run(&mut s, "insert.field", json!({"field": "page"}));
    run(&mut s, "insert.symbol", json!({"symbol": "€"}));
    assert_eq!(text(&s, id), "Revisar Pedido&[page]€");
    assert!(s.run("insert.field", &json!({"field": "nada"})).is_err());
    run(&mut s, "shape.screenTip", json!({"text": "Lo hace ventas"}));
    assert_eq!(s.value(id, "Comment").text(), "Lo hace ventas");
    run(&mut s, "format.font", json!({"strike": true, "align": "justify", "font": "Arial"}));
    assert_eq!((s.num(id, "Char.Strikethru"), s.num(id, names::PARA_HORZ_ALIGN)), (1.0, 3.0));
    run(&mut s, "format.glow", json!({"size": 6}));
    assert!(s.num(id, "GlowSize") > 0.0);
    run(&mut s, "format.glow", json!({"size": 0}));
    assert!(!s.shape(id).unwrap().cells.contains_key("GlowSize"));
}

#[test]
fn charts_and_cad() {
    let mut s = Session::new();
    for kind in ["column", "bar", "line", "pie"] {
        let id = id_of(&run(&mut s, "insert.chart", json!({"kind": kind, "csv": "mes,ventas\nEne,3\nFeb,5\nMar,4"})));
        assert!(s.shape(id).unwrap().children.len() > 6, "{kind}");
        run(&mut s, "edit.undo", json!({}));
        assert_eq!(s.doc.shape_count(), 0, "one step");
    }
    assert!(s.run("insert.chart", &json!({"csv": "a,b\nx,y"})).is_err());
    let dxf = "0\nSECTION\n2\nENTITIES\n0\nLINE\n10\n0\n20\n0\n11\n100\n21\n50\n0\nTEXT\n10\n5\n20\n5\n40\n4\n1\nPlanta\n0\nENDSEC\n0\nEOF\n";
    let v = run(&mut s, "insert.cad", json!({"dxf": dxf}));
    assert_eq!((v["lines"].clone(), v["texts"].clone()), (json!(1), json!(1)));
    let page = s.page().unwrap();
    let r = shape_bounds(&s.doc, page, page.shape(id_of(&v)).unwrap());
    assert!((r.width() - 100.0 / 25.4).abs() < 0.05, "real size: {r:?}");
    let v = run(&mut s, "insert.object", json!({"path": "C:/datos/plan.xlsx"}));
    assert_eq!(text(&s, id_of(&v)), "plan.xlsx");
}

#[test]
fn themes_have_variants_that_read_well() {
    let mut s = Session::new();
    let id = shape(&mut s, "A");
    let fill = |s: &Session| s.value(id, names::FILL_FOREGND).text();
    run(&mut s, "design.theme", json!({"name": "Océano"}));
    let first = fill(&s);
    run(&mut s, "design.variant", json!({"variant": 2}));
    assert_ne!(fill(&s), first);
    assert_eq!(s.value(id, names::CHAR_COLOR).text(), "#FFFFFF", "white on the solid colour");
    run(&mut s, "design.variant", json!({"variant": 0}));
    assert_eq!(fill(&s), first);
}

#[test]
fn backgrounds_are_a_page_of_their_own() {
    let mut s = Session::new();
    let here = s.page;
    for (style, ..) in crate::cmd::graphics::BACKGROUNDS {
        run(&mut s, "page.backgroundStyle", json!({"style": style}));
        assert_eq!(s.page, here);
        let back = s.page().unwrap().background_page.unwrap();
        assert!(!s.doc.page(back).unwrap().shapes.is_empty(), "{style}");
    }
    assert_eq!(s.doc.pages.len(), 2, "the same background page is drawn again");
    run(&mut s, "page.backgroundStyle", json!({"style": "none"}));
    assert!(s.page().unwrap().background_page.is_none());
}

#[test]
fn the_page_follows_the_drawing() {
    let mut s = Session::new();
    let (w, h) = s.page().map(|p| (p.width, p.height)).unwrap();
    let id = shape(&mut s, "A");
    run(&mut s, "page.autoExpand", json!({"value": true}));
    run(&mut s, "shape.setPosition", json!({"ids": [id.0], "x": w + 1.0}));
    assert_eq!(s.page().unwrap().width, w, "one sheet, the other one now");
    let other = shape(&mut s, "B");
    let shift = s.page_shift;
    assert!(s.page().unwrap().width <= 2.0 * w);
    run(&mut s, "shape.setPosition", json!({"ids": [other.0], "y": -1.0}));
    assert_eq!(s.page().unwrap().height, 2.0 * h);
    assert!(s.num(other, names::PIN_Y) > 0.0 && s.page_shift.1 > shift.1);
    run(&mut s, "edit.undo", json!({}));
    assert_eq!(s.page().unwrap().height, h);
}

#[test]
fn data_graphics_styles_positions_and_legend() {
    let mut s = Session::new();
    for (i, n) in ["Norte", "Sur", "Este"].iter().enumerate() {
        run(&mut s, "shape.add", json!({"master": "basic.rectangle", "x": 3.0 + 0.5 * i as f64, "y": 4, "text": n}));
    }
    assert!(s.run("data.graphicStyle", &json!({"style": "bar"})).is_err(), "no data yet");
    run(&mut s, "data.import", json!({"csv": "zona,ventas,jefe\nNorte,10,Ana\nSur,20,Luis\nEste,5,Eva"}));
    assert_eq!(run(&mut s, "data.link", json!({"source": "datos"}))["linked"], 3);
    let first = *s.page().unwrap().shapes.keys().next().unwrap();
    for style in ["text", "bar", "icon", "color", "combo"] {
        run(&mut s, "data.graphicStyle", json!({"style": style}));
        assert!(!s.doc.data_rules.is_empty(), "{style}");
    }
    assert!(text(&s, first).contains("Ana") && text(&s, first).contains('█'));
    run(&mut s, "data.graphicPosition", json!({"position": "right"}));
    assert_eq!(text(&s, first), "Norte", "the label is outside");
    assert!(run(&mut s, "data.autoSpacing", json!({}))["moved"].as_u64() > Some(0));
    let page = s.page().unwrap();
    let boxes: Vec<_> = page
        .shapes
        .values()
        .map(|x| shape_bounds(&s.doc, page, x).union(visiocraft_doc::fields::graphic_label_rect(&s.doc, page, x).unwrap()))
        .collect();
    for (i, a) in boxes.iter().enumerate() {
        assert!(boxes[i + 1..].iter().all(|b| a.intersect(*b).area() < 1e-6), "{boxes:?}");
    }
    run(&mut s, "data.legend", json!({}));
    let n = s.doc.shape_count();
    run(&mut s, "data.legend", json!({"orientation": "vertical"}));
    assert_eq!(s.doc.shape_count(), n, "one legend");
    run(&mut s, "data.graphicPosition", json!({"position": "inside"}));
    assert!(text(&s, first).contains('█'));
    let rules = s.doc.data_rules.len();
    run(&mut s, "data.removeRule", json!({"index": 0}));
    assert_eq!(s.doc.data_rules.len(), rules - 1);
    run(&mut s, "data.graphicStyle", json!({"style": "none"}));
    assert_eq!(text(&s, first), "Norte");
    run(&mut s, "data.link", json!({"source": "datos", "ids": [first.0], "row": "Sur"}));
    assert_eq!(s.shape(first).unwrap().data_link.as_ref().unwrap().key, "Sur");
}

#[test]
fn subprocesses_problems_and_workflows() {
    let mut s = Session::new();
    let here = s.page;
    let a = run(&mut s, "process.newSubprocess", json!({"name": "Cobro"}));
    s.selection.clear();
    let b = run(&mut s, "process.newSubprocess", json!({"name": "Cobro"}));
    assert_eq!((a["name"].clone(), b["name"].clone()), (json!("Cobro"), json!("Cobro 2")));
    assert_eq!((s.page, s.doc.pages.len()), (here, 3));
    run(&mut s, "process.linkPage", json!({"id": b["id"], "page": "cobro"}));
    assert_eq!(s.shape(id_of(&b)).unwrap().link.as_deref(), Some("page:Cobro"));

    run(&mut s, "workflow.create", json!({}));
    let v = run(&mut s, "workflow.export", json!({}));
    assert_eq!(v["steps"], 7);
    run(&mut s, "page.add", json!({}));
    let back = run(&mut s, "workflow.import", json!({"json": v["json"]}));
    assert_eq!((back["steps"].clone(), back["links"].clone()), (json!(7), json!(7)));
    assert!(s.run("workflow.import", &json!({"json": "{\"format\": \"otro\", \"steps\": []}"})).is_err());
    run(&mut s, "workflow.stages", json!({"names": ["Pedido", "Entrega"]}));

    run(&mut s, "page.add", json!({}));
    run(&mut s, "shape.add", json!({"master": "flow.process", "text": "suelta"}));
    run(&mut s, "shape.add", json!({"master": "flow.decision", "x": 6}));
    let v = run(&mut s, "diagram.validate", json!({"type": "flowchart"}));
    let all = v["issues"].as_array().unwrap().len();
    assert!(all > 0);
    let first = v["issues"][0].clone();
    run(&mut s, "diagram.ignore", json!({"rule": first["rule"], "shape": first["shape"]}));
    let v = run(&mut s, "diagram.validate", json!({"type": "flowchart"}));
    assert_eq!((v["issues"].as_array().unwrap().len(), v["ignored"].clone()), (all - 1, json!(1)));
    run(&mut s, "diagram.unignore", json!({}));
    assert_eq!(run(&mut s, "diagram.validate", json!({"type": "flowchart"}))["issues"].as_array().unwrap().len(), all);
}

#[test]
fn reports_presentation_and_ink() {
    let mut s = Session::new();
    shape(&mut s, "a");
    shape(&mut s, "b");
    let v = run(&mut s, "report.shapes", json!({"insert": true}));
    assert_eq!((v["total"].clone(), v["rows"][0]["count"].clone()), (json!(2), json!(2)));
    assert!(v["csv"].as_str().unwrap().contains(",2,"));
    // Without frames the pages are the slides.
    run(&mut s, "page.add", json!({}));
    assert_eq!(run(&mut s, "present.start", json!({}))["index"], 1, "from this page");
    run(&mut s, "present.prev", json!({}));
    assert_eq!(s.page, s.first_page());
    run(&mut s, "present.stop", json!({}));

    run(&mut s, "page.add", json!({}));
    let v = run(&mut s, "ink.add", json!({"points": [[1, 1], [1, 2]], "color": "#C00000", "width": 3}));
    let v = run(&mut s, "ink.add", json!({"points": [[1.65, 1], [1.65, 2]], "to": v["id"]}));
    let v = run(&mut s, "ink.add", json!({"points": [[1, 1.5], [1.65, 1.5]], "to": v["id"]}));
    assert_eq!(s.doc.pages.last().unwrap().shapes.len(), 1, "three strokes, one drawing");
    assert_eq!(run(&mut s, "ink.toText", json!({"ids": [v["id"]]}))["text"], "H");
}

/// A level drag drew a flat line, and the report gave lines no length.
#[test]
fn level_arcs_bow_and_lines_have_a_length() {
    let mut s = Session::new();
    run(&mut s, "shape.draw", json!({"kind": "arc", "points": [[1.0, 1.0], [3.0, 1.0]]}));
    let page = s.page().unwrap();
    let arc = page.shapes.values().next_back().unwrap();
    assert!(shape_bounds(&s.doc, page, arc).height() > 0.2);
    let mut s = Session::new();
    run(&mut s, "shape.draw", json!({"kind": "line", "points": [[1.0, 1.0], [3.0, 1.0]]}));
    let v = run(&mut s, "report.shapes", json!({}));
    assert!((v["rows"][0]["width"].as_f64().unwrap() - 50.8).abs() < 0.2, "{v}");
}

/// New shapes take the theme's colours, with ink that can be read on whatever fill comes later;
/// their masters stay as they were, so older drawings keep their look.
#[test]
fn new_shapes_follow_the_theme_and_stay_readable() {
    let mut s = Session::new();
    let id = run(&mut s, "shape.add", json!({"master": "basic.rectangle", "text": "Casa"}))["id"].as_u64().unwrap();
    let color = |s: &Session, c: &str| s.doc.value(s.shape(ShapeId(id)).unwrap(), c).text();
    assert_eq!((color(&s, "FillForegnd").as_str(), color(&s, "Char.Color").as_str()), ("#DCE8F7", "#1B1F24"));
    run(&mut s, "format.fill", json!({"ids": [id], "color": "#FFFF00"}));
    assert_eq!(color(&s, "Char.Color"), "#1B1F24");
    run(&mut s, "format.fill", json!({"ids": [id], "color": "#000000"}));
    assert_eq!(color(&s, "Char.Color"), "#FFFFFF");
    run(&mut s, "format.fill", json!({"ids": [id], "color": "none"}));
    assert_eq!(color(&s, "Char.Color"), "#1B1F24");
    run(&mut s, "edit.undo", json!({}));
    run(&mut s, "edit.undo", json!({}));
    run(&mut s, "edit.undo", json!({}));
    run(&mut s, "design.theme", json!({"name": "Coral"}));
    assert_eq!((color(&s, "FillForegnd").as_str(), color(&s, "Char.Color").as_str()), ("#FDE7DF", "#1B1F24"));
    assert!(!s.doc.masters["basic.rectangle"].shape.cells.contains_key("FillForegnd"));
    // Lines, text and notations with their own colours are left alone.
    for m in ["basic.line", "basic.text", "bpmn.task", "board.sticky"] {
        let id = run(&mut s, "shape.add", json!({"master": m}))["id"].as_u64().unwrap();
        assert!(!s.shape(ShapeId(id)).unwrap().cells.contains_key("FillForegnd"), "{m}");
    }
}

/// A Visio file has no place for our theme: reopening one recoloured its shapes.
#[test]
fn a_visio_file_keeps_the_theme() {
    let mut s = Session::new();
    run(&mut s, "shape.add", json!({"master": "flow.process", "text": "Uno"}));
    run(&mut s, "design.theme", json!({"name": "Petróleo"}));
    run(&mut s, "design.variant", json!({"variant": 1}));
    let bytes = visiocraft_formats::vsdx::write(&s.doc).unwrap();
    let back = visiocraft_formats::vsdx::read(&bytes).unwrap();
    assert_eq!((&back.theme.name, back.theme.variant), (&s.doc.theme.name, 1));
}

/// The first tile of the File page: a drawing with one outline of each kind.
#[test]
fn the_basic_template_has_its_shapes() {
    let doc = crate::sample::template("basic").unwrap();
    let page = &doc.pages[0];
    assert_eq!(page.shapes.len(), 4);
    assert!(page.shapes.values().all(|x| doc.value(x, "Width").num() > 1.8), "at the size asked for");
}

/// Every control of the Format Shape pane changes what is drawn, in pixels, SVG and PDF, and
/// survives a Visio file.
#[test]
fn every_effect_is_seen_and_kept() {
    let looks = [
        ("format.fill", json!({"gradient": {"from": "#FF0000", "to": "#0000FF", "angle": 90}})),
        ("format.fill", json!({"gradient": {"from": "#FF0000", "to": "#0000FF", "shape": "radial"}, "transparency": 0.3})),
        ("format.fill", json!({"pattern": 3, "color": "#FF0000", "background": "#FFFF00"})),
        ("format.line", json!({"weight": 12, "compound": 1})),
        ("format.line", json!({"weight": 12, "gradient": {"from": "#FF0000", "to": "#0000FF"}})),
        ("format.line", json!({"weight": 12, "transparency": 0.6})),
        ("format.shadow", json!({"blur": 8})),
        ("format.shadow", json!({"size": 1.3})),
        ("format.reflection", json!({"size": 0.5, "blur": 2, "distance": 3, "transparency": 0.2})),
        ("format.glow", json!({"size": 10, "transparency": 0.2})),
        ("format.softEdges", json!({"size": 10})),
        ("format.bevel", json!({"top": 1, "top_width": 12, "top_height": 12})),
        ("format.bevel", json!({"contour": 6, "contour_color": "#FF0000"})),
        ("format.rotate3d", json!({"x": 40, "y": 20})),
        ("format.rotate3d", json!({"x": 40, "perspective": 80})),
    ];
    let mut plain = Session::new();
    run(&mut plain, "shape.add", json!({"master": "basic.rectangle", "text": "Casa", "width": 3, "height": 2}));
    let png = |s: &Session| visiocraft_export::png(&s.doc, s.page().unwrap(), 40.0).unwrap();
    let before = png(&plain);
    for (cmd, p) in looks {
        let mut s = Session::new();
        run(&mut s, "shape.add", json!({"master": "basic.rectangle", "text": "Casa", "width": 3, "height": 2}));
        run(&mut s, cmd, p.clone());
        let now = png(&s);
        assert_ne!(now, before, "{cmd} {p} is not seen");
        let bytes = visiocraft_formats::vsdx::write(&s.doc).unwrap();
        let back = visiocraft_formats::vsdx::read(&bytes).unwrap();
        assert_eq!(visiocraft_export::png(&back, &back.pages[0], 40.0).unwrap(), now, "{cmd} {p} is lost in a Visio file");
        assert!(visiocraft_export::svg(&s.doc, s.page().unwrap()).contains("Casa"));
        assert!(visiocraft_export::pdf(&s.doc, &[s.page().unwrap()], None, 0.0).ends_with(b"%%EOF\n"));
        run(&mut s, "edit.undo", json!({}));
        assert_eq!(png(&s), before, "{cmd} {p} is not undone");
    }
}

/// Depth shows once the shape is turned, and taking everything away leaves it as it was.
#[test]
fn depth_needs_a_turn_and_reset_clears() {
    let mut s = Session::new();
    run(&mut s, "shape.add", json!({"master": "basic.star", "width": 3, "height": 2}));
    let png = |s: &Session| visiocraft_export::png(&s.doc, s.page().unwrap(), 40.0).unwrap();
    let before = png(&s);
    run(&mut s, "format.rotate3d", json!({"x": 35, "y": -20}));
    let turned = png(&s);
    run(&mut s, "format.bevel", json!({"depth": 40, "depth_color": "#C0662B"}));
    assert_ne!(png(&s), turned);
    run(&mut s, "format.bevel", json!({"reset": true}));
    assert_eq!(png(&s), turned);
    run(&mut s, "format.rotate3d", json!({"reset": true}));
    assert_eq!(png(&s), before);
}

/// Changing one value of a shadow put back the others.
#[test]
fn a_shadow_keeps_what_is_not_given() {
    let mut s = Session::new();
    let id = run(&mut s, "shape.add", json!({"master": "basic.rectangle"}))["id"].as_u64().unwrap();
    run(&mut s, "format.shadow", json!({"dx": 0.2, "color": "#FF0000"}));
    run(&mut s, "format.shadow", json!({"transparency": 0.1}));
    let v = |c: &str| s.doc.value(s.shape(ShapeId(id)).unwrap(), c);
    assert_eq!((v("ShdwOffsetX").num(), v("ShdwForegnd").text().as_str()), (0.2, "#FF0000"));
}

/// The sides of a shape turned in 3-D came out black without a colour of their own, and so did
/// the paper of a pattern.
#[test]
fn sides_and_paper_have_a_colour_without_one_set() {
    let darkest = |cmd: &str, p: serde_json::Value| {
        let mut s = Session::new();
        run(&mut s, "shape.add", json!({"master": "basic.rectangle", "width": 3, "height": 2}));
        run(&mut s, "format.line", json!({"color": "none"}));
        run(&mut s, "format.rotate3d", json!({"x": 40}));
        run(&mut s, cmd, p);
        let png = visiocraft_export::png(&s.doc, s.page().unwrap(), 40.0).unwrap();
        let (_, _, px) = visiocraft_render::decode_png(&png).unwrap();
        px.as_chunks::<4>().0.iter().map(|c| c[2]).min().unwrap()
    };
    assert!(darkest("format.bevel", json!({"depth": 40})) > 40);
    assert!(darkest("format.fill", json!({"pattern": 6, "color": "#C0D0FF"})) > 40);
}

/// A gradient of two colours began in black, and white words were lost on a light pattern.
#[test]
fn gradients_keep_to_their_colours_and_words_are_read_on_patterns() {
    let mut s = Session::new();
    let id = run(&mut s, "shape.add", json!({"master": "basic.rectangle", "width": 3, "height": 2}))["id"].as_u64().unwrap();
    run(&mut s, "format.line", json!({"color": "none"}));
    run(&mut s, "format.fill", json!({"gradient": {"from": "#2F5D8A", "to": "#9FC3EA", "angle": 270}}));
    let png = visiocraft_export::png(&s.doc, s.page().unwrap(), 40.0).unwrap();
    let (_, _, px) = visiocraft_render::decode_png(&png).unwrap();
    assert!(px.as_chunks::<4>().0.iter().all(|c| c[2] > 130), "darker than its darkest colour");
    run(&mut s, "format.fill", json!({"pattern": 4, "color": "#2F5D8A"}));
    assert_eq!(s.doc.value(s.shape(ShapeId(id)).unwrap(), "Char.Color").text(), "#1B1F24");
}
