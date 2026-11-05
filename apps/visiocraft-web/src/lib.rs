//! VisioCraft for the web: the desktop UI compiled to WASM, drawing into `<canvas id="visiocraft">`.
//! Files are loaded through `file.load` (text or base64), so nothing leaves the browser.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

use visiocraft_engine::Session;
use visiocraft_ui_egui::VisioApp;

/// The app the page starts with (a sample flowchart).
pub fn app() -> VisioApp {
    let mut s = Session::new();
    let _ = s.run("file.new", &serde_json::json!({"template": "flowchart"}));
    VisioApp::new(s)
}

#[cfg(target_arch = "wasm32")]
mod web {
    use wasm_bindgen::JsCast;
    use wasm_bindgen::prelude::wasm_bindgen;

    /// Called by the page's loader script.
    #[wasm_bindgen(start)]
    pub fn start() {
        wasm_bindgen_futures::spawn_local(async {
            let Some(doc) = web_sys::window().and_then(|w| w.document()) else { return };
            let Some(canvas) = doc.get_element_by_id("visiocraft").and_then(|e| e.dyn_into::<web_sys::HtmlCanvasElement>().ok()) else { return };
            let _ = eframe::WebRunner::new().start(canvas, eframe::WebOptions::default(), Box::new(|_cc| Ok(Box::new(super::app())))).await;
        });
    }
}
