//! VisioCraft desktop: `visiocraft [file] [--sample | --template T] [--control PORT] [--lang en]`.
// Without a console window (a debug build keeps it, for its messages).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

use serde_json::json;
use visiocraft_engine::Session;
use visiocraft_ui_egui::VisioApp;

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!("visiocraft {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    let value = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1).cloned());
    let mut session = Session::new();
    if args.iter().any(|a| a == "--sample") {
        let _ = session.run("file.new", &json!({"template": "flowchart"}));
    } else if let Some(t) = value("--template") {
        let _ = session.run("file.new", &json!({"template": t}));
    }
    let flagged: Vec<String> = ["--template", "--control", "--lang"].iter().filter_map(|f| value(f)).collect();
    let path = args.iter().find(|a| !a.starts_with("--") && !flagged.contains(a));
    let failed = path.and_then(|path| session.run("file.open", &json!({"path": path})).err().map(|e| (path.clone(), e)));
    let blank = path.is_none() && !args.iter().any(|a| a == "--sample" || a == "--template");
    let opened = path.filter(|_| session.path.is_some()).cloned();
    let mut app = VisioApp::new(session).with_saved_prefs();
    app.custom_frame = true;
    if let Some((path, e)) = failed {
        eprintln!("{path}: {e}");
        app.could_not_open(&path, &e.to_string());
    }
    if let Some(p) = opened {
        app.ui.prefs.touch_recent(&p);
    }
    app.ui.backstage = blank && app.ui.prefs.start_on_home;
    let software = app.ui.prefs.settings.no_acceleration;
    if let Some(l) = value("--lang") {
        // For this run only: the saved preference stays.
        visiocraft_ui_egui::i18n::set_language(&l);
        let _ = app.session.run("view.language", &json!({"language": l}));
    }
    if let Some(port) = value("--control").and_then(|p| p.parse::<u16>().ok()) {
        match visiocraft_ui_egui::control::start(port) {
            Ok(s) => {
                eprintln!("control channel on 127.0.0.1:{port} (key in {})", visiocraft_ui_egui::control::key_path(port).display());
                app.control = Some(s);
            }
            Err(e) => eprintln!("control channel: {e}"),
        }
    }
    let mut viewport = eframe::egui::ViewportBuilder::default()
        .with_title("VisioCraft")
        .with_inner_size([1440.0, 900.0])
        .with_min_inner_size([640.0, 400.0])
        .with_decorations(false)
        .with_resizable(true)
        .with_app_id("visiocraft");
    if let Some(rgba) = visiocraft_export::app_icon_rgba(128) {
        viewport = viewport.with_icon(eframe::egui::IconData { rgba, width: 128, height: 128 });
    }
    // File › Options › Advanced: drawing without the graphics card.
    let mut options = eframe::NativeOptions { viewport, ..Default::default() };
    if software {
        options.glow_options.hardware_acceleration = eframe::egui_glow::HardwareAcceleration::Off;
    }
    let r = eframe::run_native("VisioCraft", options, Box::new(|_cc| Ok(Box::new(app))));
    // There may be no console: what keeps the window from opening is said in a dialog.
    if let Err(e) = &r
        && !software
    {
        visiocraft_ui_egui::startup_error(&e.to_string());
    }
    if r.is_err() && software {
        // This computer can't: the program must open the next time.
        let file = visiocraft_ui_egui::prefs::file();
        let mut p = visiocraft_ui_egui::prefs::Prefs::load_from(&file);
        p.settings.no_acceleration = false;
        let _ = p.save_to(&file);
        visiocraft_ui_egui::startup_error(visiocraft_ui_egui::i18n::l(
            "This computer can't draw without the graphics card. The option was turned off: open VisioCraft again.",
            "Este equipo no puede dibujar sin la tarjeta gráfica. La opción se desactivó: vuelva a abrir VisioCraft.",
        ));
    }
    r
}
