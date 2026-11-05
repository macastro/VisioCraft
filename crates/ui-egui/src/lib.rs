//! VisioCraft's egui front end (L6): a thin, swappable UI over the engine.
//!
//! Layout: WordCraft's ribbon (tab strip + groups) on top, the shapes panel on the left, the
//! canvas in the middle, task panes on the right (shape data, shape sheet, layers, comments,
//! issues, diagram code, assistant), page tabs and the status bar at the bottom. Everything the
//! UI does goes through commands (`Session::run`) or `ui.*` commands handled here, so the control
//! channel can drive it and screenshots can be taken headlessly (`headless::screenshot`).
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

pub mod assistant;
pub mod backstage;
pub mod canvas;
#[cfg(not(target_arch = "wasm32"))]
pub mod control;
pub mod headless;
pub mod i18n;
pub mod icons;
mod icons_diagram;
pub mod live;
pub mod panes;
mod panes_more;
pub mod ribbon;
pub mod theme;
pub mod widgets;

use serde_json::{Value, json};
use visiocraft_engine::Session;
use visiocraft_engine::doc::ShapeId;

pub use canvas::{Canvas, Tool};

/// Right-hand task panes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pane {
    Shape,
    Sheet,
    Layers,
    Comments,
    Issues,
    Code,
    Data,
    Assistant,
    Commands,
    Live,
}

impl Pane {
    pub fn parse(s: &str) -> Option<Pane> {
        Some(match s {
            "shape" | "data-shape" => Pane::Shape,
            "sheet" => Pane::Sheet,
            "layers" => Pane::Layers,
            "comments" => Pane::Comments,
            "issues" => Pane::Issues,
            "code" => Pane::Code,
            "data" => Pane::Data,
            "assistant" => Pane::Assistant,
            "commands" => Pane::Commands,
            "live" => Pane::Live,
            _ => return None,
        })
    }
}

/// Backstage (File tab) pages.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum BackstagePage {
    #[default]
    New,
    Open,
    Save,
    Export,
    Print,
}

/// Interface state (not in the document).
pub struct UiState {
    pub tab: String,
    pub backstage: bool,
    pub backstage_page: BackstagePage,
    pub ribbon_collapsed: bool,
    pub dark: bool,
    pub shapes_panel: bool,
    pub pane: Option<Pane>,
    pub stencil_search: String,
    pub open_stencils: Vec<String>,
    pub status: String,
    /// The engine tool last applied to the canvas.
    pub last_tool: String,
    /// The last accessibility or spelling report.
    pub review: Option<(String, Value)>,
    pub sticky_color: String,
    pub find: Option<String>,
    pub code_lang: String,
    pub code_text: String,
    pub comment_draft: String,
    pub data_text: String,
    pub path_input: String,
}

impl Default for UiState {
    fn default() -> Self {
        UiState {
            tab: "Home".into(),
            backstage: false,
            backstage_page: BackstagePage::New,
            ribbon_collapsed: false,
            dark: false,
            shapes_panel: true,
            pane: None,
            stencil_search: String::new(),
            open_stencils: vec!["flowchart".into(), "basic".into()],
            status: String::new(),
            last_tool: "pointer".into(),
            review: None,
            sticky_color: "#FFE98A".into(),
            find: None,
            code_lang: "mermaid".into(),
            code_text: String::new(),
            comment_draft: String::new(),
            data_text: String::new(),
            path_input: String::new(),
        }
    }
}

/// The application.
pub struct VisioApp {
    pub session: Session,
    pub ui: UiState,
    pub canvas: Canvas,
    pub panes: panes::PaneState,
    pub assistant: assistant::State,
    pub live: live::State,
    #[cfg(not(target_arch = "wasm32"))]
    pub control: Option<control::Server>,
    fonts_set: bool,
}

impl Default for VisioApp {
    fn default() -> Self {
        VisioApp::new(Session::new())
    }
}

impl VisioApp {
    pub fn new(session: Session) -> Self {
        VisioApp {
            session,
            ui: UiState::default(),
            canvas: Canvas::default(),
            panes: panes::PaneState::default(),
            assistant: assistant::State::default(),
            live: live::State::default(),
            #[cfg(not(target_arch = "wasm32"))]
            control: None,
            fonts_set: false,
        }
    }

    /// Runs a command (engine or `ui.*`); errors go to the status bar and are returned.
    pub fn run(&mut self, id: &str, params: Value) -> Result<Value, String> {
        let r = if id.starts_with("ui.") { self.run_ui(id, &params) } else { self.session.run(id, &params).map_err(|e| e.to_string()) };
        // Dynamic layout: structural edits re-lay the page out (Visio's "dynamic grid" + re-layout).
        if r.is_ok()
            && self.session.view.dynamic_layout
            && matches!(id, "shape.add" | "connector.add" | "connector.autoConnect" | "shape.delete" | "code.import")
        {
            let _ = self.session.run("layout.apply", &json!({}));
        }
        if let (Ok(v), true) = (&r, matches!(id, "review.accessibility" | "review.spelling")) {
            self.ui.review = Some((id.to_string(), v.clone()));
            self.ui.pane = Some(Pane::Issues);
        }
        match &r {
            Ok(_) => {
                if !id.starts_with("ui.") && !id.starts_with("select.") && !id.starts_with("view.") {
                    self.ui.status = String::new();
                }
            }
            Err(e) => self.ui.status = e.clone(),
        }
        r
    }

    fn run_ui(&mut self, id: &str, p: &Value) -> Result<Value, String> {
        let s = |k: &str| p.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        match id {
            "ui.tab" => {
                let tab = s("tab");
                if tab == "File" {
                    self.ui.backstage = true;
                } else if ribbon::TABS.contains(&tab.as_str()) {
                    self.ui.backstage = false;
                    self.ui.tab = tab;
                } else {
                    return Err(format!("no tab {tab}"));
                }
            }
            "ui.backstage" => self.ui.backstage = p.get("value").and_then(Value::as_bool).unwrap_or(!self.ui.backstage),
            "ui.tool" => {
                self.canvas.tool = Tool::parse(&s("tool")).ok_or_else(|| format!("no tool {}", s("tool")))?;
                self.session.view.tool = s("tool");
                self.ui.last_tool = s("tool");
            }
            "ui.pane" => {
                let pane = Pane::parse(&s("pane")).ok_or_else(|| format!("no pane {}", s("pane")))?;
                self.ui.pane = if self.ui.pane == Some(pane) { None } else { Some(pane) };
            }
            "ui.shapesPanel" => self.ui.shapes_panel = !self.ui.shapes_panel,
            "ui.dark" => self.ui.dark = p.get("value").and_then(Value::as_bool).unwrap_or(!self.ui.dark),
            "ui.language" => {
                i18n::set_language(&s("language"));
                let _ = self.session.run("view.language", &json!({"language": s("language")}));
            }
            "ui.zoom" => {
                if let Some(to) = p.get("to").and_then(Value::as_f64) {
                    self.canvas.zoom_to(to * canvas::PX_PER_IN);
                } else if let Some(by) = p.get("by").and_then(Value::as_f64) {
                    self.canvas.zoom_by(by);
                }
            }
            "ui.zoomFit" => self.canvas.fit_next = true,
            "ui.find" => self.ui.find = Some(String::new()),
            "ui.fontStep" => {
                let by = p.get("by").and_then(Value::as_f64).unwrap_or(1.0);
                let ids = self.session.selection.clone();
                for i in ids {
                    let cur = self.session.num(i, "Char.Size") * 72.0;
                    let _ = self.session.run("format.font", &json!({"ids": [i.0], "size": (cur + by).max(4.0)}));
                }
            }
            "ui.fontToggle" => {
                let what = s("what");
                let bit = match what.as_str() {
                    "bold" => 1,
                    "italic" => 2,
                    _ => 4,
                };
                let on = self.session.selection.first().map(|i| (self.session.num(*i, "Char.Style") as u32) & bit != 0).unwrap_or(false);
                return self.session.run("format.font", &json!({ what: !on })).map_err(|e| e.to_string());
            }
            "ui.editText" => canvas::edit_selected(self),
            "ui.comment" => {
                self.ui.pane = Some(Pane::Comments);
            }
            "ui.link" | "ui.insertPicture" | "ui.importData" | "ui.orgFromCsv" | "ui.erFromSql" | "ui.dataToFlowchart" | "ui.tag" => {
                self.ui.pane = Some(Pane::Data);
                self.panes.data_mode = id.trim_start_matches("ui.").to_string();
            }
            "ui.installPlugin" =>
            {
                #[cfg(not(target_arch = "wasm32"))]
                if let Some(path) = rfd::FileDialog::new().add_filter("WebAssembly", &["wasm"]).pick_file() {
                    let name = path.file_stem().and_then(|n| n.to_str()).unwrap_or("plugin").to_string();
                    let r = self.session.run("plugin.install", &json!({"name": name, "path": path.to_string_lossy()})).map_err(|e| e.to_string())?;
                    self.ui.status = format!("{} {}", i18n::tl("Installed"), name);
                    return Ok(r);
                }
            }
            "ui.state" => {
                return Ok(json!({
                    "tab": self.ui.tab, "backstage": self.ui.backstage, "pane": self.ui.pane.map(|p| format!("{p:?}")),
                    "tool": format!("{:?}", self.canvas.tool), "zoom": self.canvas.scale / canvas::PX_PER_IN, "status": self.ui.status,
                    "selection": self.session.selection.iter().map(|i| i.0).collect::<Vec<_>>(), "language": i18n::language(),
                }));
            }
            _ => return Err(format!("unknown command `{id}`")),
        }
        Ok(json!({"ok": true}))
    }

    /// Drops textures tied to an egui context (before/after a headless screenshot).
    pub fn reset_texture_caches(&mut self) {
        self.canvas.reset_textures();
        self.panes.reset_textures();
    }

    /// The canvas area on screen (last frame).
    pub fn canvas_rect(&self) -> egui::Rect {
        self.canvas.rect()
    }

    pub fn selected(&self) -> Option<ShapeId> {
        self.session.selection.first().copied()
    }

    fn setup(&mut self, ctx: &egui::Context) {
        if self.fonts_set {
            return;
        }
        self.fonts_set = true;
        ctx.global_style_mut(|s| {
            s.spacing.button_padding = egui::vec2(6.0, 3.0);
        });
    }

    /// Files dropped on the window: drawings open, pictures and data are inserted, `.wasm`
    /// plugins are installed. (Native; the web build opens files from the File tab.)
    #[cfg(not(target_arch = "wasm32"))]
    fn open_dropped(&mut self, ctx: &egui::Context) {
        let files = ctx.input(|i| i.raw.dropped_files.clone());
        for f in files.into_iter().take(16) {
            let p = f.path().to_path_buf();
            let path = p.to_string_lossy().to_string();
            let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
            let r = match ext.as_str() {
                "png" => self.run("insert.image", json!({"path": path})),
                "wasm" => {
                    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("plugin").to_string();
                    self.run("plugin.install", json!({"name": stem, "path": path}))
                }
                "csv" | "xlsx" => self.run("data.import", json!({"path": path})),
                _ => self.run("file.open", json!({"path": path})),
            };
            match r {
                Ok(_) => {
                    self.ui.status = format!("{} {path}", i18n::tl("Opened"));
                    self.canvas.fit_next = true;
                }
                Err(e) => self.ui.status = format!("{path}: {e}"),
            }
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn open_dropped(&mut self, _ctx: &egui::Context) {}

    /// One frame of the whole interface.
    pub fn draw(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        self.setup(&ctx);
        ctx.set_visuals(if self.ui.dark { egui::Visuals::dark() } else { egui::Visuals::light() });
        #[cfg(not(target_arch = "wasm32"))]
        control::poll(self, &ctx);
        assistant::poll(self, &ctx);
        live::poll(self, &ctx);
        self.open_dropped(&ctx);
        // Tools chosen through commands (tool.*) reach the canvas.
        if self.session.view.tool != self.ui.last_tool {
            self.ui.last_tool = self.session.view.tool.clone();
            if let Some(t) = Tool::parse(&self.ui.last_tool) {
                self.canvas.tool = t;
            }
        }
        self.canvas.overlays = visiocraft_engine::cmd::ai::preview_outlines(&self.session)
            .into_iter()
            .map(|(r, kind)| {
                let pts = vec![
                    visiocraft_engine::doc::kurbo::Point::new(r[0], r[1]),
                    visiocraft_engine::doc::kurbo::Point::new(r[2], r[1]),
                    visiocraft_engine::doc::kurbo::Point::new(r[2], r[3]),
                    visiocraft_engine::doc::kurbo::Point::new(r[0], r[3]),
                ];
                let (c, label) = match kind {
                    "added" => (egui::Color32::from_rgb(0x2E, 0x8B, 0x57), "+"),
                    "removed" => (egui::Color32::from_rgb(0xD1, 0x3B, 0x3B), "−"),
                    _ => (egui::Color32::from_rgb(0xE0, 0x7B, 0x1F), "~"),
                };
                (pts, c, label.to_string())
            })
            .collect();
        self.canvas.overlays.extend(live::overlays(self));
        if self.session.view.presenting.is_some() {
            panes::presentation_bar(self, ui);
            egui::CentralPanel::default().frame(egui::Frame::NONE.fill(egui::Color32::from_gray(30))).show(ui, |ui| canvas::show(self, ui));
            return;
        }
        ribbon::show(self, ui);
        if self.ui.backstage {
            backstage::show(self, ui);
            return;
        }
        panes::status_bar(self, ui);
        panes::page_tabs(self, ui);
        if self.ui.shapes_panel {
            panes::shapes_panel(self, ui);
        }
        if self.ui.pane.is_some() {
            panes::right_pane(self, ui);
        }
        let t = theme::Tokens::get(&ctx);
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(t.canvas)).show(ui, |ui| canvas::show(self, ui));
        panes::find_bar(self, &ctx);
    }
}

impl eframe::App for VisioApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.draw(ui);
    }
}

#[cfg(test)]
mod tests;
