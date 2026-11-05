//! Frame time of the whole UI with a large board (headless; tessellation excluded):
//! `cargo run --release -p visiocraft-ui-egui --example frame_bench -- 100000`
use egui::{Event, Pos2, RawInput, Rect, vec2};
use serde_json::json;
use visiocraft_engine::Session;
use visiocraft_ui_egui::VisioApp;

fn main() {
    let n: usize = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(100_000);
    let mut doc = visiocraft_engine::doc::Document::new();
    let cols = (n as f64).sqrt().ceil() as usize;
    for i in 0..n {
        let mut s = visiocraft_engine::doc::Shape::new(visiocraft_engine::doc::ShapeId(i as u64 + 1), visiocraft_engine::doc::ShapeKind::Sticky);
        s.master = Some("board.sticky".into());
        s.set("PinX", (i % cols) as f64 * 2.0);
        s.set("PinY", (i / cols) as f64 * 2.0);
        s.text = Some(format!("Nota {i}"));
        doc.pages[0].add(s);
    }
    doc.next_id = n as u64 + 1;
    doc.pages[0].infinite = true;
    let t = std::time::Instant::now();
    let session = Session::with_document(doc);
    eprintln!("open {n} notes: {:.0} ms", t.elapsed().as_secs_f64() * 1000.0);
    let mut app = VisioApp::new(session);
    app.ui.shapes_panel = false;
    let ctx = egui::Context::default();
    let frame = |app: &mut VisioApp, ev: Vec<Event>| {
        let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1600.0, 1000.0))), events: ev, ..RawInput::default() };
        let t = std::time::Instant::now();
        let mut out = ctx.run_ui(input, |ui| app.draw(ui));
        out.textures_delta.clear();
        t.elapsed().as_secs_f64() * 1000.0
    };
    let first = frame(&mut app, vec![]);
    let _ = app.run("ui.zoom", json!({"to": 1.0}));
    let warm = frame(&mut app, vec![]);
    let mut times = Vec::new();
    for i in 0..60 {
        // Panning: pointer over the canvas and a small scroll each frame.
        let ev = vec![
            Event::PointerMoved(Pos2::new(800.0, 500.0)),
            Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: vec2(0.0, if i % 2 == 0 { -8.0 } else { 8.0 }),
                modifiers: egui::Modifiers::NONE,
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Wheel,
            },
        ];
        times.push(frame(&mut app, ev));
    }
    times.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let median = times[times.len() / 2];
    let p95 = times[times.len() * 95 / 100];
    println!("first frame {first:.0} ms, zoom 100% {warm:.0} ms, panning median {median:.1} ms, p95 {p95:.1} ms ({:.0} fps)", 1000.0 / median);
}
