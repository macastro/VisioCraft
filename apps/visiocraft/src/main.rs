//! VisioCraft desktop: `visiocraft [file] [--sample | --template T] [--control PORT] [--lang en]`.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

use serde_json::json;
use visiocraft_engine::Session;
use visiocraft_ui_egui::VisioApp;

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let value = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1).cloned());
    let mut session = Session::new();
    if args.iter().any(|a| a == "--sample") {
        let _ = session.run("file.new", &json!({"template": "flowchart"}));
    } else if let Some(t) = value("--template") {
        let _ = session.run("file.new", &json!({"template": t}));
    }
    let flagged: Vec<String> = ["--template", "--control", "--lang"].iter().filter_map(|f| value(f)).collect();
    let path = args.iter().find(|a| !a.starts_with("--") && !flagged.contains(a));
    if let Some(path) = path
        && let Err(e) = session.run("file.open", &json!({"path": path}))
    {
        eprintln!("{path}: {e}");
    }
    if let Some(l) = value("--lang") {
        visiocraft_ui_egui::i18n::set_language(&l);
    }
    let mut app = VisioApp::new(session);
    if let Some(port) = value("--control").and_then(|p| p.parse::<u16>().ok()) {
        match visiocraft_ui_egui::control::start(port) {
            Ok(s) => {
                eprintln!("control channel on 127.0.0.1:{port} (key in {})", visiocraft_ui_egui::control::key_path(port).display());
                app.control = Some(s);
            }
            Err(e) => eprintln!("control channel: {e}"),
        }
    }
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default().with_title("VisioCraft").with_inner_size([1440.0, 900.0]),
        ..Default::default()
    };
    eframe::run_native("VisioCraft", options, Box::new(|_cc| Ok(Box::new(app))))
}
