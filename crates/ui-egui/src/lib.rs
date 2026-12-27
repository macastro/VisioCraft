//! VisioCraft's egui front end (L6): a thin, swappable UI over the engine.
//!
//! Layout: WordCraft's ribbon (tab strip + groups) on top, the shapes panel on the left, the
//! canvas in the middle, task panes on the right (shape data, shape sheet, layers, comments,
//! issues, diagram code, assistant), page tabs and the status bar at the bottom. Everything the
//! UI does goes through commands (`Session::run`) or `ui.*` commands handled here, so the control
//! channel can drive it and screenshots can be taken headlessly (`headless::screenshot`).
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

pub mod asks;
pub mod assistant;
pub mod backstage;
pub mod canvas;
pub mod catalog;
#[cfg(not(target_arch = "wasm32"))]
pub mod control;
pub mod dialogs;
mod dialogs_more;
pub mod headless;
pub mod i18n;
pub mod icons;
mod icons_diagram;
mod icons_ribbon;
pub mod live;
pub mod macros;
mod menus;
pub mod messages;
pub mod options;
mod options_lists;
pub mod panes;
mod panes_format;
mod panes_more;
mod panes_ribbon;
pub mod prefs;
#[cfg(not(target_arch = "wasm32"))]
pub mod recovery;
pub mod ribbon;
mod ribbon_tabs;
mod run_ui;
pub mod settings;
pub mod theme;
pub mod tips;
pub mod titlebar;
pub mod widgets;
pub mod windows;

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
    Format,
    Fields,
    Report,
    Macros,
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
            "format" => Pane::Format,
            "fields" => Pane::Fields,
            "report" => Pane::Report,
            "macros" => Pane::Macros,
            _ => return None,
        })
    }
}

/// Backstage (File tab) pages.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum BackstagePage {
    #[default]
    Home,
    New,
    Open,
    Info,
    Save,
    Export,
    Print,
    Account,
}

impl BackstagePage {
    pub fn parse(s: &str) -> Option<BackstagePage> {
        Some(match s {
            "home" => BackstagePage::Home,
            "new" => BackstagePage::New,
            "open" => BackstagePage::Open,
            "info" => BackstagePage::Info,
            "save" => BackstagePage::Save,
            "export" => BackstagePage::Export,
            "print" => BackstagePage::Print,
            "account" => BackstagePage::Account,
            _ => return None,
        })
    }
}

/// Windows over the drawing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dialog {
    Shortcuts,
    About,
    Icons,
    /// "What do you want to do?".
    Search,
    Zoom,
    ScreenTip,
    Synonyms,
    Chart,
    PageSetup,
    ViewOptions,
    LayoutOptions,
    PasteSpecial,
    Spacing,
    Distribute,
    AssignLayer,
    SelectType,
    Help,
    Support,
    Feedback,
    Learn,
    /// File › Options.
    Options,
}

/// What waits for the answer to "save your changes?".
#[derive(Clone, Debug, PartialEq)]
pub enum Pending {
    /// A new drawing from this template.
    New(String),
    /// Another file.
    Open(String),
    /// The window closes.
    Close,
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
    /// Galleries listed in the shapes panel, and the one shown.
    pub open_stencils: Vec<String>,
    pub stencil: String,
    /// The last colours chosen for fill, line and text.
    pub fill_color: String,
    pub line_color: String,
    pub font_color: String,
    pub font_search: String,
    /// The outline tool shown on the ribbon.
    pub outline_tool: String,
    /// The pen's tab is shown.
    pub pen_tab: bool,
    pub pen_color: String,
    pub pen_width: f64,
    /// Each stroke is a shape; else they gather in one until it is closed.
    pub ink_auto: bool,
    pub ink_open: Option<u64>,
    /// The problem chosen in the Issues pane: its rule and shape.
    pub issue: Option<(String, Option<u64>)>,
    pub hide_comments: bool,
    pub forms: dialogs_more::Forms,
    pub status: String,
    /// The last error shown in the status bar (it is drawn in red while it is there).
    pub error: String,
    pub prefs: prefs::Prefs,
    pub dialog: Option<Dialog>,
    /// The options being changed, until they are accepted.
    pub options: Option<Box<options::Draft>>,
    /// What the ribbon points at, to show it on the drawing before choosing it.
    pub preview: Option<(String, Value)>,
    /// Shape sheets in windows of their own.
    pub sheets: Vec<u64>,
    pub search: dialogs::Search,
    pub print: backstage::PrintForm,
    /// The engine tool last applied to the canvas.
    pub last_tool: String,
    /// The last accessibility or spelling report.
    pub review: Option<(String, Value)>,
    pub sticky_color: String,
    /// The colour code being written under a palette.
    pub custom_color: String,
    /// The page whose tab is being renamed.
    pub page_name: Option<(u32, String)>,
    pub find: Option<String>,
    pub replace_with: String,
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
            backstage_page: BackstagePage::Home,
            ribbon_collapsed: false,
            dark: false,
            shapes_panel: true,
            pane: None,
            stencil_search: String::new(),
            open_stencils: ["basic", "flowchart", "arrows", "decorative", "math"].map(String::from).to_vec(),
            stencil: "basic".into(),
            fill_color: "#DCE8F7".into(),
            line_color: "#2F5D8A".into(),
            font_color: "#C0662B".into(),
            font_search: String::new(),
            outline_tool: "rectangle".into(),
            pen_tab: false,
            pen_color: "#1D55A8".into(),
            pen_width: 1.5,
            ink_auto: true,
            ink_open: None,
            issue: None,
            hide_comments: false,
            forms: dialogs_more::Forms::default(),
            status: String::new(),
            error: String::new(),
            prefs: prefs::Prefs::default(),
            dialog: None,
            options: None,
            preview: None,
            sheets: Vec::new(),
            search: dialogs::Search::default(),
            print: backstage::PrintForm::default(),
            last_tool: "pointer".into(),
            review: None,
            sticky_color: "#FFE98A".into(),
            custom_color: String::new(),
            page_name: None,
            find: None,
            replace_with: String::new(),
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
    /// Pointer and keyboard sent through the control channel.
    #[cfg(not(target_arch = "wasm32"))]
    pub input: Option<control::Input>,
    #[cfg(not(target_arch = "wasm32"))]
    pub input_at: egui::Pos2,
    /// The app draws its own title bar and window edges (desktop, no system frame).
    pub custom_frame: bool,
    /// Preferences are read from and saved to the profile (desktop only).
    pub persist: bool,
    /// Waiting for the answer to "save your changes?".
    pub pending: Option<Pending>,
    /// A question some option turned on.
    pub ask: Option<asks::Ask>,
    /// The copy to recover of this window.
    #[cfg(not(target_arch = "wasm32"))]
    pub draft: Option<recovery::Draft>,
    /// The window is closing for good.
    pub closing: bool,
    saved_prefs: prefs::Prefs,
    /// Other windows on this drawing.
    pub windows: Vec<windows::Extra>,
    next_window: u64,
    focus_main: bool,
    place_windows: Option<windows::Place>,
    /// The macro being recorded.
    pub recording: Option<macros::Recording>,
    /// A person pressed the button: only then may a command open a system window.
    asking: bool,
    /// Text for the system clipboard after a copy.
    clipboard_out: Option<String>,
    /// What was put there last: pasting it pastes the shapes.
    copied_text: String,
    last_autosave: f64,
}

impl Default for VisioApp {
    fn default() -> Self {
        VisioApp::new(Session::new())
    }
}

impl VisioApp {
    pub fn new(session: Session) -> Self {
        let mut app = VisioApp {
            session,
            ui: UiState::default(),
            canvas: Canvas::default(),
            panes: panes::PaneState::default(),
            assistant: assistant::State::default(),
            live: live::State::default(),
            #[cfg(not(target_arch = "wasm32"))]
            control: None,
            #[cfg(not(target_arch = "wasm32"))]
            input: None,
            #[cfg(not(target_arch = "wasm32"))]
            input_at: egui::Pos2::ZERO,
            custom_frame: false,
            persist: false,
            pending: None,
            ask: None,
            #[cfg(not(target_arch = "wasm32"))]
            draft: None,
            closing: false,
            saved_prefs: prefs::Prefs::default(),
            windows: Vec::new(),
            next_window: 0,
            focus_main: false,
            place_windows: None,
            recording: None,
            asking: false,
            clipboard_out: None,
            copied_text: String::new(),
            last_autosave: 0.0,
        };
        app.apply_settings();
        app
    }

    /// Reads the person's preferences and keeps them saved from now on (the desktop app).
    pub fn with_saved_prefs(mut self) -> Self {
        self.persist = true;
        let mut p = prefs::Prefs::load_from(&prefs::file());
        if p.settings.display.first().is_some_and(|d| d == "system") {
            p.language = p.settings.display_language().into();
        }
        self.use_prefs(p);
        self.apply_settings();
        self.saved_prefs = self.ui.prefs.clone();
        #[cfg(not(target_arch = "wasm32"))]
        {
            let list = recovery::left(&recovery::folder(&self), self.ui.prefs.settings.cache_days);
            if !list.is_empty() {
                self.ask = Some(asks::Ask::Recover(list));
            }
        }
        self
    }

    /// Puts preferences into effect.
    pub fn use_prefs(&mut self, p: prefs::Prefs) {
        self.ui.prefs = p.sanitized();
        self.ui.dark = self.ui.prefs.theme == "dark";
        let language = self.ui.prefs.language.clone();
        i18n::set_language(&language);
        let _ = self.session.run("view.language", &json!({"language": language}));
        self.apply_user_name();
    }

    pub(crate) fn apply_user_name(&mut self) {
        let name = self.ui.prefs.user_name.trim();
        self.session.user = if name.is_empty() { "yo".into() } else { name.into() };
    }

    /// What a button, a shortcut or the command search does with a command: the ones that need
    /// a place or a choice open the File page that asks for it. (Programmatic calls use
    /// [`VisioApp::run`], which never asks.)
    pub fn invoke(&mut self, id: &str) {
        let page = match id {
            "file.new" => BackstagePage::New,
            "file.open" => BackstagePage::Open,
            "file.print" => BackstagePage::Print,
            "file.export" => BackstagePage::Export,
            "file.save" => {
                canvas::commit_editing(self);
                // Only a drawing or a Visio file is saved over itself; an imported picture or
                // code asks where to keep the drawing.
                let own = self.session.path.as_deref().is_some_and(|p| p.ends_with(".vcraft") || p.ends_with(".vsdx"));
                if own {
                    if self.save_checked(id, json!({})) {
                        self.ui.status = format!("{} {}", i18n::l("Saved", "Guardado"), titlebar::document_name(self));
                    }
                    return;
                }
                BackstagePage::Save
            }
            _ => {
                self.ask(id, json!({}));
                return;
            }
        };
        self.ui.backstage = true;
        self.ui.backstage_page = page;
    }

    /// Runs a command from a button: it may ask for a file.
    pub(crate) fn ask(&mut self, id: &str, params: Value) {
        self.asking = true;
        let _ = self.run(id, params);
        self.asking = false;
    }

    /// Replaces the drawing or closes, asking first when there are unsaved changes.
    pub fn request(&mut self, what: Pending, ctx: &egui::Context) {
        canvas::commit_editing(self);
        if self.session.dirty {
            self.pending = Some(what);
        } else {
            self.go(what, ctx);
        }
    }

    pub(crate) fn go(&mut self, what: Pending, ctx: &egui::Context) {
        let r = match what {
            Pending::Close => {
                self.closing = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                return;
            }
            Pending::New(template) => {
                // One of the person's own is a drawing: a copy of it, without its name.
                let own = template.contains(['/', '\\']);
                let r = if own {
                    let r = self.session.run("file.open", &json!({"path": template})).map_err(|e| e.to_string());
                    (self.session.path, self.session.dirty) = (None, false);
                    r
                } else {
                    self.run("file.new", json!({"template": template}))
                };
                if r.is_ok() && !own && self.ui.prefs.settings.ask_units && self.session.page().is_some_and(|p| !p.infinite) {
                    self.ask = Some(asks::Ask::Units);
                }
                r
            }
            Pending::Open(path) => {
                let gone = cfg!(not(target_arch = "wasm32")) && !std::path::Path::new(&path).exists();
                if gone {
                    self.ui.prefs.recent.retain(|p| *p != path);
                    self.ui.prefs.favorites.retain(|p| *p != path);
                    self.ui.status = format!("{} {path}", i18n::l("This file no longer exists:", "Este archivo ya no existe:"));
                    self.ui.error = self.ui.status.clone();
                    return;
                }
                if let Some(ask) = self.before_opening(&path) {
                    self.ask = Some(ask);
                    return;
                }
                let encoding = self.ui.prefs.settings.encoding().map(String::from);
                self.open_now(&path, encoding);
                return;
            }
        };
        self.opened(r.is_ok());
    }

    /// Opens a file, in this encoding if its text doesn't tell its own.
    pub(crate) fn open_now(&mut self, path: &str, encoding: Option<String>) {
        let mut p = json!({"path": path});
        if let (Some(o), Some(e)) = (p.as_object_mut(), encoding) {
            o.insert("encoding".into(), json!(e));
        }
        let r = self.run("file.open", p);
        self.opened(r.is_ok());
    }

    /// Opens a copy to recover as the drawing it was, with its changes still to be saved.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn recover(&mut self, copy: &recovery::Left) {
        let path = copy.path.to_string_lossy().to_string();
        let ok = self.session.run("file.open", &json!({"path": path})).is_ok();
        if ok {
            // Over a Visio file it would lose what only .vcraft keeps: that asks for a name.
            self.session.path = Some(copy.from.clone()).filter(|p| p.ends_with(".vcraft"));
            self.session.dirty = true;
            recovery::delete(&copy.path);
        } else {
            self.ui.status = format!("{}: {path}", i18n::l("This copy could not be read", "No se pudo leer esta copia"));
            self.ui.error = self.ui.status.clone();
        }
        self.opened(ok);
    }

    fn opened(&mut self, ok: bool) {
        if ok {
            self.ui.backstage = false;
            self.canvas.fit_next = true;
            self.canvas.want_focus = true;
        }
    }

    /// Runs a command (engine or `ui.*`); errors go to the status bar and are returned.
    pub fn run(&mut self, id: &str, mut params: Value) -> Result<Value, String> {
        if id == "shape.delete" && self.ui.prefs.settings.delete_connectors {
            if params.is_null() {
                params = json!({});
            }
            if let Some(o) = params.as_object_mut() {
                o.entry("connectors").or_insert(json!(true));
            }
        }
        let before: Vec<u64> = if self.recording.is_some() { self.session.selection.iter().map(|i| i.0).collect() } else { Vec::new() };
        let noted = self.recording.is_some().then(|| params.clone());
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
        if r.is_ok() && matches!(id, "edit.copy" | "edit.cut") {
            self.clipboard_out = Some(self.copied_words());
        }
        if r.is_ok()
            && matches!(id, "file.open" | "file.save")
            && let Some(p) = self.session.path.clone()
        {
            self.ui.prefs.touch_recent(&p);
        }
        if let (Ok(v), Some(p)) = (&r, noted) {
            macros::note(self, id, &p, &before, v);
        }
        match &r {
            Ok(_) => {
                if !id.starts_with("ui.") && !id.starts_with("select.") && !id.starts_with("view.") {
                    self.ui.status = String::new();
                }
            }
            Err(e) => {
                self.ui.status = messages::shown(e);
                self.ui.error = self.ui.status.clone();
            }
        }
        r
    }

    /// The words of the copied shapes, for the system clipboard.
    fn copied_words(&self) -> String {
        let words: Vec<String> =
            self.session.clipboard.iter().map(|s| self.session.doc.text(s).trim().to_string()).filter(|t| !t.is_empty()).take(500).collect();
        if words.is_empty() { "VisioCraft".into() } else { words.join("\n") }
    }

    /// Ctrl+V: the copied shapes, or a text box with the text another program copied.
    pub(crate) fn paste_text(&mut self, text: &str) {
        let ours = !self.session.clipboard.is_empty() && text == self.copied_text;
        if ours || text.trim().is_empty() {
            let _ = self.run("edit.paste", json!({}));
            return;
        }
        let text: String = text.trim().chars().take(20_000).collect();
        let at = self.canvas.cursor;
        let _ = self.run("insert.text", json!({"text": text, "x": at.map(|p| p.x), "y": at.map(|p| p.y)}));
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

    /// Fonts and theme, per egui context (a headless screenshot has its own).
    fn setup(&mut self, ctx: &egui::Context) {
        if self.ui.prefs.theme == "system" {
            self.ui.dark = ctx.input(|i| i.raw.system_theme) == Some(egui::Theme::Dark);
        }
        let key = egui::Id::unique("visiocraft-setup");
        let done = ctx.data(|d| d.get_temp::<bool>(key));
        if done.is_none() {
            theme::install_fallbacks(ctx);
            ctx.all_styles_mut(|s| s.spacing.button_padding = egui::vec2(6.0, 3.0));
        }
        let s = &self.ui.prefs.settings;
        let look = (self.ui.dark, s.no_tips, s.transitions);
        let looked = egui::Id::unique("visiocraft-look");
        if done.is_none() || ctx.data(|d| d.get_temp::<(bool, bool, bool)>(looked)) != Some(look) {
            theme::apply(ctx, self.ui.dark);
            let usual = egui::Style::default();
            ctx.all_styles_mut(|s| {
                s.animation_time = if look.2 { usual.animation_time } else { 0.0 };
                // Longer than anyone rests the pointer.
                s.interaction.tooltip_delay = if look.1 { 1e6 } else { usual.interaction.tooltip_delay };
            });
            ctx.data_mut(|d| {
                d.insert_temp(key, self.ui.dark);
                d.insert_temp(looked, look);
            });
        }
        let names_only = !self.ui.prefs.tips;
        ctx.data_mut(|d| d.insert_temp(widgets::names_only(), names_only));
    }

    /// Preferences that changed go to the profile; a drawing with a file is saved every so often
    /// if the person asked for it.
    fn keep(&mut self, ctx: &egui::Context) {
        if let Some(text) = self.clipboard_out.take() {
            self.copied_text = text.clone();
            ctx.copy_text(text);
        }
        if !self.persist {
            return;
        }
        if self.saved_prefs != self.ui.prefs && !ctx.input(|i| i.pointer.any_down()) {
            self.saved_prefs = self.ui.prefs.clone();
            if let Err(e) = self.ui.prefs.save_to(&prefs::file()) {
                self.ui.status = format!("{}: {e}", i18n::l("The preferences could not be saved", "No se pudieron guardar las preferencias"));
                self.ui.error = self.ui.status.clone();
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        recovery::tick(self, ctx);
        let every = f64::from(self.ui.prefs.autosave_minutes) * 60.0;
        let now = ctx.input(|i| i.time);
        // Only our own format: saving over a Visio file is always the person's decision.
        let own = self.session.path.as_deref().is_some_and(|p| p.ends_with(".vcraft"));
        if every > 0.0 && own && self.session.dirty && self.canvas.editing.is_none() {
            if now - self.last_autosave >= every {
                self.last_autosave = now;
                let _ = self.run("file.save", json!({}));
            } else {
                ctx.request_repaint_after(std::time::Duration::from_secs(5));
            }
        }
    }

    /// Shortcuts that work wherever the focus is.
    fn global_keys(&mut self, ctx: &egui::Context) {
        use egui::{Key, KeyboardShortcut as K, Modifiers as M};
        if self.pending.is_some() || self.ask.is_some() || self.ui.dialog.is_some() || self.session.view.presenting.is_some() {
            return;
        }
        const KEYS: &[(K, &str)] = &[
            (K::new(M::COMMAND.plus(M::SHIFT), Key::S), "saveAs"),
            (K::new(M::COMMAND, Key::S), "file.save"),
            (K::new(M::COMMAND, Key::N), "file.new"),
            (K::new(M::COMMAND, Key::O), "file.open"),
            (K::new(M::COMMAND, Key::P), "file.print"),
            (K::new(M::COMMAND, Key::F1), "ui.collapseRibbon"),
            (K::new(M::ALT, Key::Q), "ui.search"),
            (K::new(M::NONE, Key::F1), "ui.shortcuts"),
        ];
        for (k, id) in KEYS {
            if ctx.input_mut(|i| i.consume_shortcut(k)) {
                if matches!(*id, "saveAs" | "file.open" | "file.save") && backstage::direct(self, id, ctx) {
                    return;
                }
                if *id == "saveAs" {
                    canvas::commit_editing(self);
                    self.ui.backstage = true;
                    self.ui.backstage_page = BackstagePage::Save;
                } else {
                    self.invoke(id);
                }
                return;
            }
        }
        if self.ui.backstage && ctx.input_mut(|i| i.consume_key(M::NONE, Key::Escape)) {
            self.ui.backstage = false;
            self.canvas.want_focus = true;
        }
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
                "dxf" => self.run("insert.cad", json!({"path": path})),
                "csv" | "xlsx" => self.run("data.import", json!({"path": path})),
                _ => {
                    self.request(Pending::Open(path), ctx);
                    continue;
                }
            };
            match r {
                Ok(_) => {
                    self.ui.status = format!("{} {path}", i18n::tl("Opened"));
                    self.canvas.fit_next = true;
                }
                Err(e) => {
                    self.ui.status = format!("{path}: {}", messages::shown(&e));
                    self.ui.error = self.ui.status.clone();
                }
            }
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn open_dropped(&mut self, _ctx: &egui::Context) {}

    /// One frame of the whole interface.
    pub fn draw(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        self.setup(&ctx);
        #[cfg(not(target_arch = "wasm32"))]
        control::poll(self, &ctx);
        assistant::poll(self, &ctx);
        live::poll(self, &ctx);
        self.open_dropped(&ctx);
        self.global_keys(&ctx);
        self.keep(&ctx);
        self.ui.preview = None;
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
        titlebar::show(self, ui);
        if self.custom_frame {
            titlebar::resize_edges(&ctx);
        }
        titlebar::unsaved_dialog(self, &ctx);
        asks::show(self, &ctx);
        dialogs::show(self, &ctx);
        windows::show(self, &ctx);
        if self.ui.backstage {
            backstage::show(self, ui);
            return;
        }
        ribbon::show(self, ui);
        if self.ui.prefs.settings.qat_below {
            titlebar::bar_below(self, ui);
        }
        panes::status_bar(self, ui);
        panes::page_tabs(self, ui);
        panes::shapes_panel(self, ui);
        if self.ui.pane.is_some() {
            panes::right_pane(self, ui);
        }
        let t = theme::Tokens::get(&ctx);
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(t.canvas)).show(ui, |ui| canvas::show(self, ui));
        panes::find_bar(self, &ctx);
        panes::sheet_windows(self, &ctx);
    }
}

impl VisioApp {
    /// The file given when starting could not be read: it is said in the status bar.
    pub fn could_not_open(&mut self, path: &str, error: &str) {
        self.ui.status = format!("{path}: {}", messages::shown(error));
        self.ui.error = self.ui.status.clone();
    }
}

/// The window could not be opened: said in a dialog of the system and in the console.
#[cfg(not(target_arch = "wasm32"))]
pub fn startup_error(text: &str) {
    eprintln!("{text}");
    rfd::MessageDialog::new().set_level(rfd::MessageLevel::Error).set_title("VisioCraft").set_description(text).show();
}

impl eframe::App for VisioApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.draw(ui);
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if let Some(d) = self.draft.take() {
            d.end();
        }
        if self.persist && self.ui.prefs.settings.cache_on_close {
            recovery::delete_all(&recovery::folder(self));
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn raw_input_hook(&mut self, _ctx: &egui::Context, raw: &mut egui::RawInput) {
        control::feed(self, raw);
    }
}

#[cfg(test)]
mod drawing_tests;
#[cfg(test)]
mod options_tests;
#[cfg(test)]
mod sweep_tests;
#[cfg(test)]
mod tests;
