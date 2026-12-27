//! What drawing a real document by hand brought to light, each with a real pointer and
//! keyboard: caret of the text editor, slow drags, small and crowded shapes, connection points,
//! exact colours, page names, and the scripted input of the control channel.

use egui::{Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, vec2};
use serde_json::{Value, json};
use visiocraft_engine::doc::kurbo::Point;

use super::*;

struct Hand {
    ctx: egui::Context,
    app: VisioApp,
    time: f64,
}

impl Hand {
    fn new() -> Hand {
        let mut app = VisioApp::default();
        app.ui.shapes_panel = false;
        app.ui.prefs.mini_toolbar = false;
        let mut h = Hand { ctx: egui::Context::default(), app, time: 1.0 };
        h.frames(2);
        h
    }

    fn frame(&mut self, events: Vec<Event>) {
        self.time += 0.05;
        let screen_rect = Some(Rect::from_min_size(Pos2::ZERO, vec2(1400.0, 900.0)));
        let mut raw = RawInput { screen_rect, events, time: Some(self.time), ..RawInput::default() };
        control::feed(&mut self.app, &mut raw);
        let app = &mut self.app;
        let mut out = self.ctx.run_ui(raw, |ui| app.draw(ui));
        out.textures_delta.clear();
    }

    fn frames(&mut self, n: usize) {
        for _ in 0..n {
            self.frame(vec![]);
        }
    }

    fn shape(&mut self, params: Value) -> u64 {
        let v = self.app.run("shape.add", params).unwrap();
        self.app.run("select.none", json!({})).unwrap();
        self.frames(2);
        v["id"].as_u64().unwrap()
    }

    fn at(&self, x: f64, y: f64) -> Pos2 {
        self.app.canvas.to_screen(Point::new(x, y))
    }

    fn click(&mut self, pos: Pos2, modifiers: Modifiers) {
        // A second click soon after would be a double one.
        self.time += 1.0;
        let ev = |pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers };
        self.frame(vec![Event::ModifiersChanged(modifiers), Event::PointerMoved(pos)]);
        self.frame(vec![ev(true)]);
        self.frame(vec![ev(false)]);
        self.frame(vec![Event::ModifiersChanged(Modifiers::NONE)]);
        self.frames(2);
    }

    /// A drag one point per frame, as a careful hand makes it.
    fn slow_drag(&mut self, from: Pos2, to: Pos2) {
        self.time += 1.0;
        let ev = |pos, pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        self.frame(vec![Event::PointerMoved(from)]);
        self.frame(vec![ev(from, true)]);
        let n = (to - from).length().ceil() as usize;
        for i in 1..=n {
            self.frame(vec![Event::PointerMoved(from + (to - from) * (i as f32 / n as f32))]);
        }
        self.frame(vec![ev(to, false)]);
        self.frames(2);
    }

    fn key(&mut self, key: Key, modifiers: Modifiers) {
        let press = Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers };
        self.frame(vec![Event::ModifiersChanged(modifiers), press]);
        self.frame(vec![Event::ModifiersChanged(Modifiers::NONE)]);
        self.frames(1);
    }

    fn write(&mut self, t: &str) {
        for c in t.chars() {
            self.frame(vec![Event::Text(c.to_string())]);
        }
    }

    fn text(&self, id: u64) -> String {
        self.app.session.doc.text(self.app.session.shape(ShapeId(id)).unwrap()).to_string()
    }

    fn connectors(&self) -> usize {
        self.app.session.page().unwrap().shapes.values().filter(|s| s.kind.is_one_d()).count()
    }
}

const CTRL: Modifiers = Modifiers { ctrl: true, command: true, ..Modifiers::NONE };

#[test]
fn the_caret_starts_anew_for_each_shape() {
    let mut h = Hand::new();
    let a = h.shape(json!({"master": "flow.process", "x": 3, "y": 6}));
    let b = h.shape(json!({"master": "flow.process", "x": 7, "y": 6, "text": "Antiguo"}));
    h.click(h.at(3.0, 6.0), Modifiers::NONE);
    h.write("Planificación");
    h.key(Key::Enter, CTRL);
    assert_eq!(h.text(a), "Planificación");
    // F2 selects what there is: writing replaces it. The keyboard works without another click.
    h.key(Key::F2, Modifiers::NONE);
    h.write("Uno");
    h.key(Key::Enter, CTRL);
    assert_eq!(h.text(a), "Uno");
    h.click(h.at(7.0, 6.0), Modifiers::NONE);
    h.frame(vec![Event::Text("Dos".into()), Event::Text(" y".into())]);
    h.write(" tres");
    h.key(Key::Enter, CTRL);
    assert_eq!(h.text(b), "Dos y tres");
}

#[test]
fn a_slow_drag_starts_where_the_button_went_down() {
    let mut h = Hand::new();
    let a = h.shape(json!({"master": "flow.process", "x": 4, "y": 6, "width": 2, "height": 1}));
    let b = h.shape(json!({"master": "flow.process", "x": 4, "y": 4.6, "width": 2, "height": 1}));
    // From one edge to the other, across a gap of a few points.
    h.app.run("ui.tool", json!({"tool": "connector"})).unwrap();
    h.slow_drag(h.at(4.0, 5.5), h.at(4.0, 5.1));
    assert_eq!(h.connectors(), 1);
    let c = h.app.selected().expect("the new connector is selected");
    let c = h.app.session.shape(c).unwrap();
    assert_eq!((c.begin_glue.unwrap().shape.0, c.end_glue.unwrap().shape.0), (a, b));
    // A corner handle.
    h.app.run("ui.tool", json!({"tool": "pointer"})).unwrap();
    h.click(h.at(4.0, 6.0), Modifiers::NONE);
    h.slow_drag(h.at(5.0, 6.5), h.at(6.0, 7.0));
    assert!((h.app.session.num(ShapeId(a), "Width") - 3.0).abs() < 0.1, "{}", h.app.session.num(ShapeId(a), "Width"));
}

#[test]
fn close_neighbours_do_not_take_the_click() {
    let mut h = Hand::new();
    let gap = 16.0 / h.app.canvas.scale;
    let low = h.shape(json!({"master": "flow.process", "x": 4, "y": 5, "width": 1, "height": 0.4}));
    // Drawn later, just above: its "down" arrow falls on the first one.
    let high = h.shape(json!({"master": "flow.process", "x": 4, "y": 5.2 + 0.2 + 0.02, "width": 1, "height": 0.4}));
    let arrow = h.at(4.0, 5.22 - gap);
    h.click(arrow, Modifiers::NONE);
    assert_eq!(h.app.session.selection, vec![ShapeId(low)]);
    assert_eq!(h.connectors(), 0, "no connector from {high}");
    // A text without fill answers in its whole area, also there.
    let text = h.shape(json!({"master": "basic.text", "x": 7, "y": 5, "width": 2, "height": 0.4, "text": "a"}));
    h.app.run("format.font", json!({"ids": [text], "align": "left"})).unwrap();
    h.frames(2);
    h.click(h.at(7.7, 5.0), Modifiers::NONE);
    assert_eq!(h.app.session.selection, vec![ShapeId(text)]);
}

#[test]
fn connectors_glue_to_the_point_they_are_dropped_on() {
    let mut h = Hand::new();
    let a = h.shape(json!({"master": "flow.process", "x": 2, "y": 6, "width": 1, "height": 1}));
    let b = h.shape(json!({"master": "flow.process", "x": 7, "y": 5, "width": 2, "height": 3}));
    h.app.run("ui.tool", json!({"tool": "connector"})).unwrap();
    // Ctrl+click makes a point on the nearest side.
    let n = h.app.session.doc.connection_count(h.app.session.shape(ShapeId(b)).unwrap());
    h.click(h.at(6.02, 6.0), CTRL);
    let s = h.app.session.shape(ShapeId(b)).unwrap();
    assert_eq!(h.app.session.doc.connection_count(s), n + 1);
    h.slow_drag(h.at(2.5, 6.0), h.at(6.0, 6.0));
    let c = h.app.session.shape(h.app.selected().unwrap()).unwrap();
    assert_eq!(c.begin_glue.unwrap().shape.0, a);
    assert_eq!(c.end_glue.unwrap().point, Some(n));
    let y = h.app.session.num(c.id, "EndY");
    assert!((y - 6.0).abs() < 0.02, "{y}");
}

#[test]
fn pages_are_renamed_on_their_tab() {
    let mut h = Hand::new();
    let id = h.app.session.page;
    h.app.ui.page_name = Some((id, "Página".into()));
    h.frames(2);
    h.key(Key::A, CTRL);
    h.write("Contexto");
    h.key(Key::Enter, Modifiers::NONE);
    assert_eq!(h.app.session.page().unwrap().name, "Contexto");
    assert!(h.app.ui.page_name.is_none());
}

#[test]
fn the_control_channel_moves_the_pointer_and_types() {
    let mut h = Hand::new();
    let a = h.shape(json!({"master": "flow.process", "x": 3, "y": 6}));
    let p = h.at(3.0, 6.0);
    let steps = json!([
        [{"move": [p.x, p.y]}], [{"down": 0}], [{"up": 0}], [], [],
        [{"text": "Hola"}], [], [{"key": "Enter", "mods": "ctrl"}],
        // Nonsense is passed over.
        [{"key": "NoSuchKey"}], [{"move": "x"}], 7, [{"down": -1}], [{"wait": "long"}]
    ]);
    h.app.input = Some(control::Input::new(steps.as_array().unwrap().clone()));
    h.frames(20);
    assert_eq!(h.text(a), "Hola");
}

fn tool(h: &mut Hand, name: &str) {
    h.app.run("ui.tool", json!({"tool": name})).unwrap();
    h.frames(1);
}

/// The drawing tools: each leaves its outline where it was dragged.
#[test]
fn outlines_are_drawn_where_they_are_dragged() {
    let mut h = Hand::new();
    h.app.run("view.snap", json!({"value": false})).unwrap();
    for (i, name) in ["rectangle", "ellipse", "line", "arc", "freeform"].into_iter().enumerate() {
        let x = 1.0 + i as f64 * 1.8;
        tool(&mut h, name);
        let (a, b) = (h.at(x, 6.0), h.at(x + 1.2, 5.0));
        h.slow_drag(a, b);
        assert_eq!(h.app.session.page().unwrap().shapes.len(), i + 1, "{name}");
        let id = *h.app.session.page().unwrap().shapes.keys().max().unwrap();
        let page = h.app.session.page().unwrap();
        let r = visiocraft_engine::doc::shape_bounds(&h.app.session.doc, page, page.shape(id).unwrap());
        assert!((r.x0 - x).abs() < 0.08 && (r.x1 - x - 1.2).abs() < 0.08, "{name}: {r:?}");
        assert!((r.y0 - 5.0).abs() < 0.08 && (r.y1 - 6.0).abs() < 0.08, "{name}: {r:?}");
    }
}

/// The text block tool moves the text and leaves the shape.
#[test]
fn text_moves_apart_from_its_shape() {
    let mut h = Hand::new();
    let id = h.shape(json!({"master": "flow.process", "x": 4.0, "y": 5.0, "text": "Hola"}));
    let pin = |h: &Hand, c: &str| h.app.session.doc.num(h.app.session.shape(ShapeId(id)).unwrap(), c);
    let (x, y) = (pin(&h, "PinX"), pin(&h, "PinY"));
    let middle = pin(&h, "Height") / 2.0;
    tool(&mut h, "textBlock");
    let (a, b) = (h.at(4.0, 5.0), h.at(4.0, 4.0));
    h.slow_drag(a, b);
    assert_eq!((pin(&h, "PinX"), pin(&h, "PinY")), (x, y));
    assert!((pin(&h, "TxtPinY") - (middle - 1.0)).abs() < 0.05, "{}", pin(&h, "TxtPinY"));
}

/// With automatic shapes off, strokes gather in one shape until it is closed.
#[test]
fn strokes_gather_until_the_shape_is_closed() {
    let mut h = Hand::new();
    h.app.run("ui.openPen", json!({})).unwrap();
    h.app.run("ui.inkAuto", json!({})).unwrap();
    h.frames(2);
    let count = |h: &Hand| h.app.session.page().unwrap().shapes.len();
    for x in [2.0, 2.5, 3.0] {
        let (a, b) = (h.at(x, 6.0), h.at(x, 5.0));
        h.slow_drag(a, b);
    }
    assert_eq!(count(&h), 1);
    h.app.run("ui.inkClose", json!({})).unwrap();
    tool(&mut h, "pen");
    let (a, b) = (h.at(6.0, 6.0), h.at(6.0, 5.0));
    h.slow_drag(a, b);
    assert_eq!(count(&h), 2);
}

/// The bar at the right moves the page, and its marks don't take clicks from the drawing.
#[test]
fn the_scroll_bar_moves_the_page() {
    let mut h = Hand::new();
    let before = h.app.canvas.origin;
    let r = h.app.canvas.rect();
    let x = r.max.x + 6.0;
    h.slow_drag(Pos2::new(x, r.center().y), Pos2::new(x, r.center().y + 60.0));
    let after = h.app.canvas.origin;
    assert!(after.y < before.y - 0.2 && after.x == before.x, "{before:?} {after:?}");
}
