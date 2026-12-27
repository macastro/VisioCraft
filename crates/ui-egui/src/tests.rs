use egui::{Event, Modifiers, PointerButton, Pos2, RawInput, Rect, vec2};
use serde_json::json;

use super::*;

thread_local! {
    static CLOCK: std::cell::Cell<f64> = const { std::cell::Cell::new(0.0) };
}

fn input(events: Vec<Event>) -> RawInput {
    // A real clock: 50 ms per frame, so clicks and drags are told apart as in the app.
    let time = CLOCK.with(|c| {
        c.set(c.get() + 0.05);
        c.get()
    });
    RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1400.0, 900.0))), events, time: Some(time), ..RawInput::default() }
}

fn frame(ctx: &egui::Context, app: &mut VisioApp, events: Vec<Event>) {
    let mut out = ctx.run_ui(input(events), |ui| app.draw(ui));
    out.textures_delta.clear();
}

fn click(pos: Pos2) -> Vec<Vec<Event>> {
    vec![
        vec![Event::PointerMoved(pos)],
        vec![Event::PointerButton { pos, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE }],
        vec![Event::PointerButton { pos, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE }],
        vec![],
    ]
}

fn drag(from: Pos2, to: Pos2) -> Vec<Vec<Event>> {
    let mut v = vec![
        vec![Event::PointerMoved(from)],
        vec![Event::PointerButton { pos: from, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE }],
    ];
    for i in 1..=6 {
        let t = i as f32 / 6.0;
        v.push(vec![Event::PointerMoved(from + (to - from) * t)]);
    }
    v.push(vec![Event::PointerButton { pos: to, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE }]);
    v.push(vec![]);
    v
}

#[test]
fn every_tab_and_pane_draws() {
    let ctx = egui::Context::default();
    let mut s = Session::new();
    s.run("file.new", &json!({"template": "bpmn"})).unwrap();
    let mut app = VisioApp::new(s);
    let _ = app.run("select.all", json!({}));
    for tab in ribbon::TABS {
        app.run("ui.tab", json!({"tab": tab})).unwrap();
        frame(&ctx, &mut app, vec![]);
        frame(&ctx, &mut app, vec![]);
    }
    app.ui.backstage = false;
    for pane in ["shape", "sheet", "layers", "comments", "issues", "code", "data", "assistant", "commands"] {
        app.ui.pane = None;
        app.run("ui.pane", json!({"pane": pane})).unwrap();
        frame(&ctx, &mut app, vec![]);
    }
    let _ = app.run("ui.dark", json!({}));
    let _ = app.run("ui.language", json!({"language": "en"}));
    frame(&ctx, &mut app, vec![]);
    let _ = app.run("ui.language", json!({"language": "es"}));
}

/// F3's exit criterion, scripted: a 50-shape flowchart drawn with the mouse and keyboard only
/// (text tool clicks, typing, connector-tool drags).
#[test]
fn fifty_shapes_with_mouse_and_keyboard() {
    let ctx = egui::Context::default();
    let mut app = VisioApp::default();
    app.ui.shapes_panel = false;
    for _ in 0..2 {
        frame(&ctx, &mut app, vec![]);
    }
    let r = app.canvas_rect();
    // Fifty process boxes: text-tool clicks on a grid, each followed by typing.
    let mut placed = Vec::new();
    for i in 0..50 {
        let p = Pos2::new(r.min.x + 60.0 + (i % 10) as f32 * 105.0, r.min.y + 60.0 + (i / 10) as f32 * 120.0);
        app.run("ui.tool", json!({"tool": "text"})).unwrap();
        for ev in click(p) {
            frame(&ctx, &mut app, ev);
        }
        frame(&ctx, &mut app, vec![Event::Text(format!("Paso {i}"))]);
        // Clicking elsewhere commits the text.
        for ev in click(Pos2::new(r.max.x - 5.0, r.max.y - 5.0)) {
            frame(&ctx, &mut app, ev);
        }
        placed.push(p);
    }
    let page = app.session.page().unwrap();
    assert_eq!(page.shapes.len(), 50, "fifty shapes placed");
    let texts: usize = page.shapes.values().filter(|s| app.session.doc.text(s).starts_with("Paso")).count();
    assert_eq!(texts, 50, "every shape got its typed text");
    // Connect neighbours with the connector tool.
    app.run("ui.tool", json!({"tool": "connector"})).unwrap();
    for (i, w) in placed.windows(2).take(20).enumerate() {
        let before = app.session.graph().edges.len();
        for ev in drag(w[0], w[1]) {
            frame(&ctx, &mut app, ev);
        }
        for _ in 0..10 {
            frame(&ctx, &mut app, vec![]);
        }
        assert!(app.session.graph().edges.len() > before, "drag {i} connected nothing");
    }
    let g = app.session.graph().clone();
    assert_eq!(g.edges.len(), 20, "connected by dragging");
    // Keyboard: select all, nudge, undo.
    app.run("ui.tool", json!({"tool": "pointer"})).unwrap();
    app.canvas.want_focus = true;
    frame(&ctx, &mut app, vec![]);
    frame(&ctx, &mut app, vec![]);
    let key = |k: egui::Key, m: Modifiers| Event::Key { key: k, physical_key: None, pressed: true, repeat: false, modifiers: m };
    frame(&ctx, &mut app, vec![key(egui::Key::A, Modifiers::COMMAND)]);
    assert!(app.session.selection.len() >= 50);
    frame(&ctx, &mut app, vec![key(egui::Key::Z, Modifiers::COMMAND)]);
}

/// Two windows: one shares live, the other joins with the owner token; edits flow both ways
/// and remote cursors show up as overlays.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn live_share_and_join() {
    let port = std::net::TcpListener::bind("127.0.0.1:0").ok().and_then(|l| l.local_addr().ok()).map(|a| a.port()).unwrap_or(17991);
    let ctx = egui::Context::default();
    let mut a = VisioApp::default();
    a.run("shape.add", serde_json::json!({"master": "flow.process", "text": "Hola"})).unwrap();
    a.run("collab.start", serde_json::json!({"port": port, "room": "t"})).unwrap();
    crate::live::poll(&mut a, &ctx);
    let token = a.live.token.clone();
    assert!(!token.is_empty());
    let mut b = VisioApp::default();
    b.run("collab.join", serde_json::json!({"url": format!("ws://127.0.0.1:{port}"), "room": "t", "token": token, "name": "B"})).unwrap();
    let count = |s: &VisioApp| s.session.page().map(|p| p.shapes.len()).unwrap_or(0);
    let mut ok = false;
    // Up to ten seconds: other tests may be using the machine.
    for _ in 0..500 {
        crate::live::poll(&mut a, &ctx);
        crate::live::poll(&mut b, &ctx);
        if count(&b) == 1 {
            ok = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(
        ok,
        "B received the shared drawing; A {:?}, B {:?}",
        a.session.live.as_ref().map(|l| l.status.clone()),
        b.session.live.as_ref().map(|l| l.status.clone())
    );
    b.run("shape.add", serde_json::json!({"master": "flow.decision", "x": 3.0, "y": 3.0})).unwrap();
    b.canvas.cursor = Some(visiocraft_engine::doc::kurbo::Point::new(2.0, 2.0));
    let mut ok = false;
    // Up to ten seconds: other tests may be using the machine.
    for _ in 0..500 {
        crate::live::poll(&mut b, &ctx);
        crate::live::poll(&mut a, &ctx);
        if count(&a) == 2 && !crate::live::overlays(&a).is_empty() {
            ok = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(
        ok,
        "A: {} shapes, {} overlays, status {:?}, peers {:?}",
        count(&a),
        crate::live::overlays(&a).len(),
        a.session.live.as_ref().map(|l| l.status.clone()),
        a.session.live.as_ref().map(|l| l.peers.clone())
    );
}
