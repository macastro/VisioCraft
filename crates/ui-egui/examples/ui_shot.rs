//! Headless screenshot of the interface (no window, no focus stealing):
//! `cargo run -p visiocraft-ui-egui --example ui_shot -- out.png [template] [cmd=json]…`
//! Commands (engine or `ui.*`) run before the shot, e.g. `ui.tab={"tab":"Design"}`.

use serde_json::Value;
use visiocraft_engine::Session;
use visiocraft_ui_egui::VisioApp;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let out = args.first().cloned().unwrap_or_else(|| "ui.png".into());
    let template = args.get(1).cloned().unwrap_or_else(|| "flowchart".into());
    let mut s = Session::new();
    let _ = s.run("file.new", &serde_json::json!({"template": template}));
    let mut app = VisioApp::new(s);
    for c in args.iter().skip(2) {
        let (id, p) = c
            .split_once('=')
            .map(|(a, b)| (a.to_string(), serde_json::from_str::<Value>(b).unwrap_or(Value::Null)))
            .unwrap_or((c.clone(), Value::Null));
        if let Err(e) = app.run(&id, p) {
            eprintln!("{id}: {e}");
        }
    }
    match visiocraft_ui_egui::headless::screenshot(&mut app, 1440, 900) {
        Ok(png) => {
            if let Err(e) = std::fs::write(&out, png) {
                eprintln!("{out}: {e}");
            }
        }
        Err(e) => eprintln!("screenshot: {e}"),
    }
}
