//! The File tab (backstage): home with templates and recent drawings, new, open, information,
//! save, export, print and options.

use egui::{Align2, Rect, Sense, Stroke, Ui, pos2, vec2};
use serde_json::json;

use crate::i18n::l;
use crate::prefs::name_and_folder;
use crate::theme::{Tokens, medium, regular};
use crate::widgets::icon_button;
use crate::{BackstagePage, Pending, VisioApp, icons, messages, titlebar};

/// What the Print page asks.
pub struct PrintForm {
    pub paper: usize,
    pub landscape: bool,
    pub current: bool,
    pub pages: String,
    /// 0: actual size, 1: percent, 2: fit on sheets.
    pub sizing: usize,
    pub percent: f64,
    pub across: u32,
    pub down: u32,
    pub margin: f64,
    pub header: String,
    pub footer: String,
    pub gridlines: bool,
    /// Resolution of an exported PNG.
    pub dpi: u32,
    /// "3 days ago" per recent file, read once each time the page opens.
    ages: std::collections::HashMap<String, String>,
    favorites: bool,
    /// The templates of the first page, folded.
    folded: bool,
    /// Where to save, chosen among the recent folders.
    folder: Option<String>,
    /// The person's own templates, read when the page opens.
    own: Option<Vec<String>>,
}

impl Default for PrintForm {
    fn default() -> Self {
        PrintForm {
            paper: 0,
            landscape: false,
            current: false,
            pages: String::new(),
            sizing: 0,
            percent: 100.0,
            across: 1,
            down: 1,
            margin: 0.25,
            header: String::new(),
            footer: String::new(),
            gridlines: false,
            dpi: 150,
            ages: std::collections::HashMap::new(),
            favorites: false,
            folded: false,
            folder: None,
            own: None,
        }
    }
}

const PAPERS: [(&str, &str, &str); 5] =
    [("letter", "Letter", "Carta"), ("a4", "A4", "A4"), ("a3", "A3", "A3"), ("legal", "Legal", "Oficio"), ("tabloid", "Tabloid", "Tabloide")];

#[cfg(not(target_arch = "wasm32"))]
fn pick_open(folder: &str) -> Option<String> {
    let d = rfd::FileDialog::new().add_filter(l("Drawings", "Dibujos"), &["vcraft", "vsdx", "vdx", "drawio", "svg", "mmd", "puml", "dot", "csv"]);
    let d = if std::path::Path::new(folder).is_dir() { d.set_directory(folder) } else { d };
    d.pick_file().map(|p| p.to_string_lossy().to_string())
}

#[cfg(not(target_arch = "wasm32"))]
fn pick_save(name: &str, ext: &str, folder: &str) -> Option<String> {
    let d = rfd::FileDialog::new().add_filter(ext, &[ext]).set_file_name(format!("{name}.{ext}"));
    let d = if std::path::Path::new(folder).is_dir() { d.set_directory(folder) } else { d };
    d.save_file().map(|p| with_ext(&p.to_string_lossy(), ext))
}

#[cfg(target_arch = "wasm32")]
fn pick_open(_folder: &str) -> Option<String> {
    None
}

#[cfg(target_arch = "wasm32")]
fn pick_save(_name: &str, _ext: &str, _folder: &str) -> Option<String> {
    None
}

/// Where the system's windows begin: the folder of the options, or wherever they were last.
fn start_folder(app: &VisioApp) -> String {
    let s = &app.ui.prefs.settings;
    let documents = || ["USERPROFILE", "HOME"].iter().find_map(|v| std::env::var(v).ok()).map(|h| format!("{h}/Documents"));
    match (s.save_here, s.save_folder.is_empty()) {
        (true, false) => s.save_folder.clone(),
        (true, true) => documents().unwrap_or_default(),
        _ => String::new(),
    }
}

/// Ctrl+O, Ctrl+S and Ctrl+Shift+S straight to the system's window, if the options say so.
pub(crate) fn direct(app: &mut VisioApp, id: &str, ctx: &egui::Context) -> bool {
    // Tests never open the system's windows.
    if !app.ui.prefs.settings.direct_files || cfg!(any(test, target_arch = "wasm32")) {
        return false;
    }
    let own = app.session.path.as_deref().is_some_and(|p| p.ends_with(".vcraft") || p.ends_with(".vsdx"));
    match id {
        "file.open" => {
            if let Some(p) = pick_open(&start_folder(app)) {
                app.request(Pending::Open(p), ctx);
            }
        }
        "file.save" if own => return false,
        _ => {
            let ext = app.ui.prefs.settings.format.clone();
            write(app, "file.save", &ext, json!({}), false);
        }
    }
    true
}

/// Folders of the recent drawings, each once.
fn recent_folders(app: &VisioApp, most: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for p in &app.ui.prefs.recent {
        let f = name_and_folder(p).1;
        if !f.is_empty() && !out.contains(&f) && out.len() < most {
            out.push(f);
        }
    }
    out
}

/// Rows with folders; the one chosen.
fn folder_rows(ui: &mut Ui, t: &Tokens, list: &[String]) -> Option<String> {
    let mut chosen = None;
    for f in list {
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width().min(700.0), 30.0), Sense::click());
        if resp.hovered() {
            ui.painter().rect_filled(r, 5.0, t.hover);
        }
        icons::paint(ui.painter(), Rect::from_center_size(pos2(r.min.x + 18.0, r.center().y), vec2(18.0, 18.0)), "open", t.icon, t.accent);
        ui.painter().with_clip_rect(r).text(pos2(r.min.x + 36.0, r.center().y), Align2::LEFT_CENTER, f, regular(12.5), t.text);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, f));
        if resp.clicked() {
            chosen = Some(f.clone());
        }
    }
    chosen
}

/// The path with this extension.
fn with_ext(p: &str, ext: &str) -> String {
    let (name, _) = name_and_folder(p);
    match name.rsplit_once('.') {
        Some((base, e)) if !base.is_empty() => format!("{}{ext}", p.get(..p.len() - e.len()).unwrap_or(p)),
        _ => format!("{p}.{ext}"),
    }
}

/// What a line of the File menu does: open a page, or act at once.
#[derive(Clone, Copy, PartialEq)]
enum Nav {
    Page(BackstagePage),
    Save,
    Close,
    /// The window of the options, over the page.
    Options,
}

/// The File menu: the pages with an icon, the commands of the drawing and, at the bottom, the
/// program's own.
const NAV: [&[(Nav, &str, &str, &str)]; 3] = [
    &[
        (Nav::Page(BackstagePage::Home), "homeFolder", "Home", "Inicio"),
        (Nav::Page(BackstagePage::New), "newDrawing", "New", "Nuevo"),
        (Nav::Page(BackstagePage::Open), "open", "Open", "Abrir"),
    ],
    &[
        (Nav::Page(BackstagePage::Info), "", "Info", "Información"),
        (Nav::Save, "", "Save", "Guardar"),
        (Nav::Page(BackstagePage::Save), "", "Save As", "Guardar como"),
        (Nav::Page(BackstagePage::Print), "", "Print", "Imprimir"),
        (Nav::Page(BackstagePage::Export), "", "Export", "Exportar"),
        (Nav::Close, "", "Close", "Cerrar"),
    ],
    &[(Nav::Page(BackstagePage::Account), "", "Account", "Cuenta"), (Nav::Options, "", "Options", "Opciones")],
];

fn nav_row(ui: &mut Ui, t: &Tokens, icon: &str, label: &str, on: bool, height: f32) -> bool {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
    if resp.hovered() || resp.has_focus() {
        ui.painter().rect_filled(r, 0.0, t.hover);
    }
    if on {
        ui.painter().rect_filled(Rect::from_min_size(r.min + vec2(4.0, 4.0), vec2(2.5, height - 8.0)), 0.0, t.blue);
    }
    let ink = if on { t.blue } else { t.text };
    icons::paint(ui.painter(), Rect::from_center_size(pos2(r.min.x + 26.0, r.center().y), vec2(17.0, 17.0)), icon, t.icon, t.icon);
    ui.painter().text(pos2(r.min.x + 43.0, r.center().y), Align2::LEFT_CENTER, label, regular(12.5), ink);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, label));
    resp.clicked()
}

fn nav(app: &mut VisioApp, ui: &mut Ui, t: &Tokens) {
    let area = ui.max_rect();
    if !t.dark {
        // A cool grey that warms up towards the bottom.
        let mut mesh = egui::Mesh::default();
        let (top, low) = (egui::Color32::from_rgb(0xE4, 0xE8, 0xEC), egui::Color32::from_rgb(0xE8, 0xE8, 0xE9));
        for (at, c) in [(area.left_top(), top), (area.right_top(), top), (area.right_bottom(), low), (area.left_bottom(), low)] {
            mesh.colored_vertex(at, c);
        }
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        ui.painter().add(mesh);
    }
    ui.spacing_mut().item_spacing.y = 0.0;
    // Shorter rows in a low window, so that every entry stays in it.
    let row = ((area.height() - 34.0) / 12.0).clamp(24.0, 40.0);
    let (r, resp) = ui.allocate_exact_size(vec2(area.width(), row), Sense::click());
    let c = pos2(r.min.x + 25.5, r.center().y);
    ui.painter().circle(c, 10.5, if resp.hovered() { t.hover } else { egui::Color32::TRANSPARENT }, Stroke::new(1.2, t.icon));
    let ink = Stroke::new(1.3, t.icon);
    ui.painter().line_segment([c - vec2(5.5, 0.0), c + vec2(5.5, 0.0)], ink);
    ui.painter().add(egui::Shape::line(vec![c + vec2(-1.5, -4.0), c - vec2(5.5, 0.0), c + vec2(-1.5, 4.0)], ink));
    let back = l("Back to the drawing", "Volver al dibujo");
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, back));
    if resp.on_hover_text(back).clicked() {
        app.ui.backstage = false;
        app.canvas.want_focus = true;
    }
    let line = |ui: &mut Ui| {
        let (r, _) = ui.allocate_exact_size(vec2(area.width(), 10.0), Sense::hover());
        ui.painter().hline(r.min.x + 20.0..=r.max.x - 20.0, r.center().y, Stroke::new(1.0, t.border));
    };
    for (i, rows) in NAV.iter().enumerate() {
        if i == 2 {
            ui.add_space((area.max.y - ui.cursor().min.y - 14.0 - row * rows.len() as f32).max(0.0));
        }
        if i > 0 {
            line(ui);
        }
        for (what, icon, en, es) in *rows {
            let on = *what == Nav::Page(app.ui.backstage_page);
            if !nav_row(ui, t, icon, l(en, es), on, row) {
                continue;
            }
            match what {
                Nav::Page(p) => {
                    app.ui.backstage_page = *p;
                    app.ui.print.ages.clear();
                    app.ui.print.own = None;
                }
                Nav::Save => {
                    app.ui.backstage = false;
                    app.invoke("file.save");
                }
                // Closing a drawing leaves a blank one; it asks first when there are changes.
                Nav::Close => app.request(Pending::New("blank".into()), ui.ctx()),
                Nav::Options => crate::options::open(app, crate::options::Page::General),
            }
        }
    }
}

pub fn show(app: &mut VisioApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    egui::Panel::left("backstage-nav").exact_size(140.0).resizable(false).frame(egui::Frame::NONE.fill(t.panel)).show(ui, |ui| nav(app, ui, &t));
    egui::CentralPanel::default()
        .frame(egui::Frame::NONE.fill(t.panel).inner_margin(egui::Margin { left: 48, right: 40, top: 12, bottom: 12 }))
        .show(ui, |ui| {
            if !app.ui.status.is_empty() {
                egui::Panel::bottom("backstage-status").show_separator_line(false).frame(egui::Frame::NONE).show(ui, |ui| {
                    let ink = if app.ui.status == app.ui.error { t.red } else { t.text };
                    ui.label(egui::RichText::new(&app.ui.status).color(ink));
                });
            }
            egui::ScrollArea::vertical().auto_shrink([false, false]).id_salt(app.ui.backstage_page as u8).show(ui, |ui| {
                match app.ui.backstage_page {
                    BackstagePage::Home => home(app, ui, &t),
                    BackstagePage::New => {
                        title(ui, l("New", "Nuevo"));
                        templates(app, ui, &t, false);
                        own_templates(app, ui, &t);
                    }
                    BackstagePage::Open => open(app, ui, &t),
                    BackstagePage::Info => info(app, ui, &t),
                    BackstagePage::Save => save(app, ui, &t),
                    BackstagePage::Export => export(app, ui, &t),
                    BackstagePage::Print => print(app, ui, &t),
                    BackstagePage::Account => account(app, ui, &t),
                }
            });
        });
}

fn title(ui: &mut Ui, text: &str) {
    ui.label(egui::RichText::new(text).size(24.0));
    ui.add_space(12.0);
}

fn section(ui: &mut Ui, text: &str) {
    ui.add_space(12.0);
    ui.label(egui::RichText::new(text).size(15.0).strong());
    ui.add_space(4.0);
}

fn primary(ui: &mut Ui, t: &Tokens, text: &str) -> bool {
    ui.add(egui::Button::new(egui::RichText::new(text).size(13.5).color(t.on_accent)).fill(t.accent).min_size(vec2(120.0, 32.0))).clicked()
}

/// The greeting for an hour of the day.
fn greeting(hour: u32) -> &'static str {
    match hour {
        5..=11 => l("Good morning", "Buenos días"),
        12..=18 => l("Good afternoon", "Buenas tardes"),
        _ => l("Good evening", "Buenas noches"),
    }
}

/// A link at the right end, with an arrow.
fn more_link(ui: &mut Ui, t: &Tokens, text: &str) -> bool {
    let size = vec2(ui.available_width(), 24.0);
    ui.allocate_ui_with_layout(size, egui::Layout::right_to_left(egui::Align::Center), |ui| {
        let w = ui.fonts_mut(|f| f.layout_no_wrap(text.to_string(), medium(12.5), t.blue).size().x);
        let (r, resp) = ui.allocate_exact_size(vec2(w + 28.0, 24.0), Sense::click());
        ui.painter().text(r.left_center(), Align2::LEFT_CENTER, text, medium(12.5), t.blue);
        let (a, b) = (pos2(r.max.x - 19.0, r.center().y), pos2(r.max.x - 3.0, r.center().y));
        let ink = Stroke::new(1.3, t.blue);
        ui.painter().line_segment([a, b], ink);
        ui.painter().add(egui::Shape::line(vec![b + vec2(-5.0, -5.0), b, b + vec2(-5.0, 5.0)], ink));
        if resp.hovered() {
            ui.painter().hline(r.min.x..=r.min.x + w, r.max.y - 4.0, Stroke::new(1.0, t.blue));
        }
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, text));
        resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
    })
    .inner
}

fn home(app: &mut VisioApp, ui: &mut Ui, t: &Tokens) {
    use chrono::Timelike;
    let name = app.ui.prefs.user_name.trim().to_string();
    let hello = greeting(chrono::Local::now().hour());
    ui.label(egui::RichText::new(if name.is_empty() { hello.to_string() } else { format!("{hello}, {name}") }).size(20.0).strong());
    ui.add_space(14.0);
    // The heading folds the templates away.
    let folded = app.ui.print.folded;
    let new = l("New", "Nueva");
    let (r, resp) = ui.allocate_exact_size(vec2(120.0, 26.0), Sense::click());
    let arrow = if folded { "chevronRight" } else { "chevronDown" };
    icons::paint(
        &ui.painter().with_clip_rect(r.expand(24.0)),
        Rect::from_center_size(pos2(r.min.x - 16.0, r.center().y), vec2(12.0, 12.0)),
        arrow,
        t.icon,
        t.icon,
    );
    ui.put(r, |ui: &mut Ui| {
        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.add(egui::Label::new(egui::RichText::new(new).size(18.0).strong()).selectable(false).sense(Sense::hover()))
        })
        .inner
    });
    let fold = ui.interact(r.with_min_x(r.min.x - 24.0), ui.scope_id().with("fold-new"), Sense::click());
    fold.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, !folded, new));
    if fold.clicked() || resp.clicked() {
        app.ui.print.folded = !folded;
    }
    if !folded {
        ui.add_space(12.0);
        templates(app, ui, t, true);
    }
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 17.0), Sense::hover());
    ui.painter().hline(r.x_range(), r.center().y, Stroke::new(1.0, t.border));
    if more_link(ui, t, l("More templates", "Más plantillas")) {
        app.ui.backstage_page = BackstagePage::New;
    }
    ui.add_space(20.0);
    files(app, ui, t);
    ui.add_space(8.0);
    if more_link(ui, t, l("More drawings", "Más dibujos")) {
        app.ui.backstage_page = BackstagePage::Open;
    }
}

/// Tiles to begin a drawing: the first ones in a single row, or all of them.
fn templates(app: &mut VisioApp, ui: &mut Ui, t: &Tokens, first: bool) {
    // Two of them are not drawings: a table turned into a flowchart, and the examples.
    let tour = [("#data", "Flowchart from a table", "Flujograma desde una tabla"), ("#tour", "Take a tour", "Dé un paseo")];
    let mut all: Vec<(&'static str, &str, &str)> = visiocraft_engine::sample::TEMPLATES.to_vec();
    all.splice(3.min(all.len())..3.min(all.len()), tour);
    let width = ui.available_width();
    let cols = ((width / 176.0).floor() as usize).clamp(2, 6);
    let tile = vec2(width / cols as f32, 138.0);
    let take = if first { cols } else { all.len() };
    for line in all.chunks(cols).take(take.div_ceil(cols)) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            for (id, en, es) in line {
                template_tile(app, ui, t, id, l(en, es), tile);
            }
        });
    }
}

fn template_tile(app: &mut VisioApp, ui: &mut Ui, t: &Tokens, id: &'static str, name: &str, tile: egui::Vec2) {
    let (r, resp) = ui.allocate_exact_size(tile, Sense::click());
    // Drawings are on paper: white in both themes.
    let paper = Rect::from_center_size(pos2(r.center().x, r.min.y + 52.0), vec2(93.0, 93.0));
    if resp.hovered() {
        ui.painter().rect_filled(r.shrink(3.0), 6.0, t.hover);
    }
    ui.painter().rect_filled(paper, 0.0, egui::Color32::WHITE);
    let ink = Tokens::light();
    let source = if id == "#data" { "flowchart" } else { id };
    let inside = if id == "#data" { Rect::from_min_max(paper.min + vec2(14.0, 26.0), paper.max - vec2(2.0, 2.0)) } else { paper.shrink(2.0) };
    if id == "#tour" {
        let band = Rect::from_min_max(pos2(paper.min.x, paper.max.y - 24.0), paper.max);
        ui.painter().rect_filled(band, 0.0, crate::ribbon::color32("#184858"));
        icons::paint(ui.painter(), Rect::from_center_size(paper.center() - vec2(0.0, 13.0), vec2(42.0, 42.0)), "learn", ink.icon, ink.accent);
        ui.painter().circle_filled(band.right_center() - vec2(18.0, 0.0), 8.5, egui::Color32::WHITE);
        icons::paint(
            ui.painter(),
            Rect::from_center_size(band.right_center() - vec2(18.0, 0.0), vec2(10.0, 10.0)),
            "chevronRight",
            ink.icon,
            ink.icon,
        );
    } else if id != "blank"
        && let Some(tex) = crate::panes::template_thumb(app, ui.ctx(), source)
    {
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        let side = inside.width().min(inside.height());
        ui.painter().image(tex.id(), Rect::from_center_size(inside.center(), vec2(side, side)), uv, egui::Color32::WHITE);
    }
    if id == "#data" {
        icons::paint(ui.painter(), Rect::from_min_size(paper.min + vec2(6.0, 6.0), vec2(24.0, 24.0)), "table", ink.icon, ink.accent);
    }
    ui.painter().rect_stroke(paper, 0.0, Stroke::new(1.0, if resp.hovered() { t.blue } else { t.border }), egui::StrokeKind::Outside);
    let mut job = egui::text::LayoutJob::single_section(name.to_string(), egui::text::TextFormat::simple(medium(12.5), t.text));
    job.wrap = egui::text::TextWrapping { max_width: tile.x - 8.0, max_rows: 1, break_anywhere: false, overflow_character: Some('…') };
    let g = ui.painter().layout_job(job);
    ui.painter().galley(pos2(r.center().x - g.size().x / 2.0, paper.max.y + 12.0), g, t.text);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    if !resp.on_hover_text(name).clicked() {
        return;
    }
    match id {
        "#data" | "#tour" => {
            app.ui.backstage = false;
            app.ask(if id == "#tour" { "ui.learn" } else { "ui.dataToFlowchart" }, json!({}));
        }
        _ => app.request(Pending::New(id.to_string()), ui.ctx()),
    }
}

/// Who draws: nothing here needs an account.
fn account(app: &mut VisioApp, ui: &mut Ui, t: &Tokens) {
    title(ui, l("Account", "Cuenta"));
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(56.0, 56.0), Sense::hover());
        ui.painter().circle_filled(r.center(), 28.0, t.accent);
        let initials = app.ui.prefs.initials();
        if initials.is_empty() {
            icons::paint(ui.painter(), Rect::from_center_size(r.center(), vec2(28.0, 28.0)), "user", t.on_accent, t.on_accent);
        } else {
            ui.painter().text(r.center(), Align2::CENTER_CENTER, initials, regular(20.0), t.on_accent);
        }
        ui.vertical(|ui| {
            ui.add_space(6.0);
            ui.label(l("Your name in comments, votes and live sessions", "Su nombre en comentarios, votos y sesiones en vivo"));
            let before = app.ui.prefs.clone();
            let hint = l("Write your name", "Escriba su nombre");
            ui.add(egui::TextEdit::singleline(&mut app.ui.prefs.user_name).hint_text(hint).char_limit(80).desired_width(280.0));
            if app.ui.prefs != before {
                let p = app.ui.prefs.clone();
                app.use_prefs(p);
            }
        });
    });
    ui.add_space(8.0);
    let text = l(
        "VisioCraft needs no account: your drawings and preferences stay on this computer.",
        "VisioCraft no necesita ninguna cuenta: sus dibujos y sus preferencias se quedan en este equipo.",
    );
    ui.label(egui::RichText::new(text).color(t.text_dim));
    section(ui, l("Connected services", "Servicios conectados"));
    ui.horizontal_wrapped(|ui| {
        if ui.button(l("Assistant settings…", "Ajustes del asistente…")).clicked() {
            app.ui.pane = Some(crate::Pane::Assistant);
            crate::assistant::open_settings(app);
            app.ui.backstage = false;
        }
        if ui.button(l("Live session…", "Sesión en vivo…")).clicked() {
            app.ui.pane = Some(crate::Pane::Live);
            app.ui.backstage = false;
        }
    });
    section(ui, l("This program", "Este programa"));
    ui.label(format!("VisioCraft {}", env!("CARGO_PKG_VERSION")));
    ui.horizontal_wrapped(|ui| {
        for (en, es, id) in [("About VisioCraft", "Acerca de VisioCraft", "ui.about"), ("Contact support", "Soporte técnico", "ui.support")] {
            if ui.button(l(en, es)).clicked() {
                app.ui.backstage = false;
                let _ = app.run(id, json!({}));
            }
        }
    });
}

/// How long ago a file changed, in words.
fn age(path: &str) -> String {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let Ok(when) = std::fs::metadata(path).and_then(|m| m.modified()) else {
            return l("not found", "no se encuentra").to_string();
        };
        let minutes = when.elapsed().map(|d| d.as_secs() / 60).unwrap_or(0);
        ago(minutes)
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = path;
        String::new()
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn ago(minutes: u64) -> String {
    let (n, one, many) = match minutes {
        0..=1 => return l("just now", "ahora mismo").to_string(),
        2..=59 => (minutes, l("minute", "minuto"), l("minutes", "minutos")),
        60..=1439 => (minutes / 60, l("hour", "hora"), l("hours", "horas")),
        1440..=43_199 => (minutes / 1440, l("day", "día"), l("days", "días")),
        43_200..=525_599 => (minutes / 43_200, l("month", "mes"), l("months", "meses")),
        _ => (minutes / 525_600, l("year", "año"), l("years", "años")),
    };
    let unit = if n == 1 { one } else { many };
    if crate::i18n::language() == "en" { format!("{n} {unit} ago") } else { format!("hace {n} {unit}") }
}

/// Recent and pinned drawings.
fn files(app: &mut VisioApp, ui: &mut Ui, t: &Tokens) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        for (name, pinned) in [(l("Recent", "Recientes"), false), (l("Pinned", "Favoritos"), true)] {
            let on = app.ui.print.favorites == pinned;
            let w = ui.fonts_mut(|f| f.layout_no_wrap(name.to_string(), regular(14.5), t.text).size().x);
            let (r, resp) = ui.allocate_exact_size(vec2(w + 12.0, 30.0), Sense::click());
            titlebar::centred(ui.painter(), r, name, 14.5, t.text, on);
            if on || resp.hovered() {
                let line = Rect::from_center_size(pos2(r.center().x, r.max.y - 2.0), vec2(w + 4.0, 2.5));
                ui.painter().rect_filled(line, 1.0, if on { t.blue } else { t.border });
            }
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, on, name));
            if resp.clicked() {
                app.ui.print.favorites = pinned;
            }
        }
    });
    ui.add_space(8.0);
    let list: Vec<String> = if app.ui.print.favorites {
        app.ui.prefs.favorites.clone()
    } else {
        app.ui.prefs.recent.iter().take(app.ui.prefs.recent_count).cloned().collect()
    };
    if list.is_empty() {
        let text = if app.ui.print.favorites {
            l("Pin a recent drawing to keep it here.", "Fije un dibujo reciente para tenerlo siempre aquí.")
        } else {
            l(
                "No drawings opened recently. Click Open to look for one.",
                "No se han abierto dibujos recientemente. Haga clic en Abrir para buscar uno.",
            )
        };
        ui.label(egui::RichText::new(text).color(t.text_dim));
        return;
    }
    ui.spacing_mut().item_spacing.y = 1.0;
    for path in list {
        let (name, folder) = name_and_folder(&path);
        let when = app.ui.print.ages.entry(path.clone()).or_insert_with(|| age(&path)).clone();
        let pinned = app.ui.prefs.favorites.contains(&path);
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width().min(900.0), 44.0), Sense::click());
        if resp.hovered() {
            ui.painter().rect_filled(r, 5.0, t.hover);
        }
        icons::paint(ui.painter(), Rect::from_center_size(pos2(r.min.x + 20.0, r.center().y), vec2(24.0, 24.0)), "file", t.icon, t.accent);
        // The pin and the date keep their place; long names and folders are cut.
        let room = (r.width() - 40.0 - 190.0).max(60.0);
        for (text, size, color, y) in [(&name, 13.5, t.text, 7.0), (&folder, 11.5, t.text_dim, 25.0)] {
            let mut job = egui::text::LayoutJob::single_section(text.clone(), egui::text::TextFormat::simple(regular(size), color));
            job.wrap = egui::text::TextWrapping { max_width: room, max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
            let g = ui.painter().layout_job(job);
            ui.painter().galley(pos2(r.min.x + 40.0, r.min.y + y), g, color);
        }
        ui.painter().text(pos2(r.max.x - 40.0, r.center().y), Align2::RIGHT_CENTER, when, regular(11.5), t.text_dim);
        let pin = Rect::from_center_size(pos2(r.max.x - 18.0, r.center().y), vec2(26.0, 26.0));
        let label = if pinned { l("Unpin", "Quitar de favoritos") } else { l("Pin", "Fijar en favoritos") };
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(pin).id_salt(("pin", &path)));
        let pin_clicked = icon_button(&mut child, if pinned { "pinned" } else { "pin" }, label, "", 26.0, false).clicked();
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
        if pin_clicked {
            app.ui.prefs.toggle_favorite(&path);
        } else if resp.on_hover_text(&path).clicked() {
            app.request(Pending::Open(path), ui.ctx());
        }
    }
}

/// A typed path as an alternative to the system's window; true when Enter or the button accept.
fn typed_path(app: &mut VisioApp, ui: &mut Ui, action: &str) -> bool {
    let mut go = false;
    ui.horizontal(|ui| {
        let hint = l("or type the path of the file", "o escriba la ruta del archivo");
        let e = ui.add(egui::TextEdit::singleline(&mut app.ui.path_input).hint_text(hint).desired_width(420.0));
        let enter = e.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let ready = !app.ui.path_input.trim().is_empty();
        go = ready && (ui.add_enabled(ready, egui::Button::new(action)).clicked() || enter);
    });
    go
}

fn open(app: &mut VisioApp, ui: &mut Ui, t: &Tokens) {
    title(ui, l("Open", "Abrir"));
    if primary(ui, t, l("Browse…", "Examinar…"))
        && let Some(p) = pick_open(&start_folder(app))
    {
        app.request(Pending::Open(p), ui.ctx());
    }
    ui.add_space(6.0);
    if typed_path(app, ui, l("Open", "Abrir")) {
        let p = app.ui.path_input.trim().to_string();
        app.request(Pending::Open(p), ui.ctx());
    }
    ui.label(
        egui::RichText::new("VisioCraft (.vcraft), Visio (.vsdx, .vdx), draw.io, SVG, Mermaid, PlantUML, DOT, CSV").size(11.5).color(t.text_dim),
    );
    ui.add_space(12.0);
    let folders = app.ui.prefs.settings.recent_folders;
    if folders > 0 {
        section(ui, l("Recent folders", "Carpetas recientes"));
        if let Some(f) = folder_rows(ui, t, &recent_folders(app, folders))
            && let Some(p) = pick_open(&f)
        {
            app.request(Pending::Open(p), ui.ctx());
        }
        ui.add_space(12.0);
    }
    files(app, ui, t);
}

/// The person's own templates: the drawings of the folder of the options.
fn own_templates(app: &mut VisioApp, ui: &mut Ui, t: &Tokens) {
    let folder = app.ui.prefs.settings.template_folder.clone();
    if folder.is_empty() {
        return;
    }
    let list = app.ui.print.own.get_or_insert_with(|| {
        let mut v: Vec<String> = std::fs::read_dir(&folder)
            .map(|rd| rd.flatten().take(2000).map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "vcraft" || e == "vsdx")))
            .map(|it| it.take(200).map(|p| p.to_string_lossy().to_string()).collect())
            .unwrap_or_default();
        v.sort();
        v
    });
    let list = list.clone();
    section(ui, l("Your templates", "Sus plantillas"));
    if list.is_empty() {
        ui.label(egui::RichText::new(format!("{} {folder}", l("There are no drawings in", "No hay dibujos en"))).color(t.text_dim));
    }
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(12.0, 12.0);
        for path in list {
            if card(ui, t, "documentTemplate", &name_and_folder(&path).0, l("A new drawing like this one.", "Un dibujo nuevo como este.")) {
                app.request(Pending::New(path), ui.ctx());
            }
        }
    });
}

fn info(app: &mut VisioApp, ui: &mut Ui, t: &Tokens) {
    title(ui, &titlebar::document_name(app));
    let doc = &app.session.doc;
    let shapes: usize = doc.pages.iter().map(|p| p.shapes.len()).sum();
    let yes = |v: bool| if v { l("Yes", "Sí") } else { l("No", "No") }.to_string();
    let rows = [
        (l("Location", "Ubicación"), app.session.path.clone().unwrap_or_else(|| l("Not saved yet", "Aún sin guardar").into())),
        (l("Unsaved changes", "Cambios sin guardar"), yes(app.session.dirty)),
        (l("Pages", "Páginas"), doc.pages.len().to_string()),
        (l("Shapes", "Formas"), shapes.to_string()),
        (l("Comments", "Comentarios"), doc.comments.len().to_string()),
        (l("Data sources", "Orígenes de datos"), doc.data.len().to_string()),
    ];
    egui::Grid::new("info").num_columns(2).spacing(vec2(28.0, 9.0)).show(ui, |ui| {
        for (k, v) in rows {
            ui.label(egui::RichText::new(k).color(t.text_dim));
            ui.label(v);
            ui.end_row();
        }
    });
    section(ui, l("Before you share it", "Antes de compartirlo"));
    ui.horizontal(|ui| {
        if ui.button(l("Check diagram", "Comprobar el diagrama")).clicked() {
            app.ui.pane = Some(crate::Pane::Issues);
            app.ui.backstage = false;
        }
        if ui.button(l("Properties…", "Propiedades…")).clicked() {
            app.ask_properties();
        }
        if ui.button(l("Check accessibility", "Comprobar la accesibilidad")).clicked() {
            let _ = app.run("review.accessibility", json!({}));
            app.ui.backstage = false;
        }
    });
}

/// A card with a format: icon, name and what it is for.
fn card(ui: &mut Ui, t: &Tokens, icon: &str, name: &str, about: &str) -> bool {
    let (r, resp) = ui.allocate_exact_size(vec2(300.0, 60.0), Sense::click());
    ui.painter().rect_filled(r, 6.0, if resp.hovered() { t.hover } else { t.panel });
    ui.painter().rect_stroke(r, 6.0, Stroke::new(1.0, if resp.hovered() { t.accent } else { t.border }), egui::StrokeKind::Inside);
    icons::paint(ui.painter(), Rect::from_center_size(pos2(r.min.x + 28.0, r.center().y), vec2(28.0, 28.0)), icon, t.icon, t.accent);
    ui.painter().text(pos2(r.min.x + 54.0, r.min.y + 20.0), Align2::LEFT_CENTER, name, regular(13.5), t.text);
    ui.painter().text(pos2(r.min.x + 54.0, r.min.y + 40.0), Align2::LEFT_CENTER, about, regular(11.5), t.text_dim);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    resp.clicked()
}

/// Writes a file chosen in the system's window, or at the typed path; the result goes to the
/// status line. True when it was written.
fn write(app: &mut VisioApp, cmd: &str, ext: &str, mut params: serde_json::Value, typed: bool) -> bool {
    crate::canvas::commit_editing(app);
    let name = titlebar::document_name(app);
    let base = name.rsplit_once('.').map(|(b, _)| b.to_string()).unwrap_or(name);
    let path = if typed {
        let p = with_ext(app.ui.path_input.trim(), ext);
        // The system's window asks before replacing a file; a typed path must not do it silently.
        if std::path::Path::new(&p).exists() {
            app.ui.status = format!(
                "{} {p}",
                l("That file already exists; use the button to replace it:", "Ese archivo ya existe; use el botón para reemplazarlo:")
            );
            app.ui.error = app.ui.status.clone();
            return false;
        }
        Some(p)
    } else if cfg!(target_arch = "wasm32") {
        app.ui.status = messages::shown("files are saved through the browser");
        None
    } else {
        let folder = app.ui.print.folder.take().unwrap_or_else(|| start_folder(app));
        pick_save(&base, ext, &folder)
    };
    let Some(path) = path else { return false };
    if let Some(o) = params.as_object_mut() {
        o.insert("path".into(), json!(path));
    }
    if cmd == "file.export"
        && ext == "svg"
        && app.ui.prefs.settings.svg_drawing
        && let Some(o) = params.as_object_mut()
    {
        o.insert("drawing".into(), json!(true));
    }
    let ok = if cmd == "file.save" {
        app.save_checked(cmd, params)
    } else {
        let ok = app.run(cmd, params).is_ok();
        if ok {
            app.ui.status = format!("{} {path}", l("Saved in", "Guardado en"));
        }
        ok
    };
    if ok {
        app.ui.path_input.clear();
    }
    ok
}

fn save(app: &mut VisioApp, ui: &mut Ui, t: &Tokens) {
    title(ui, l("Save As", "Guardar como"));
    let mut done = false;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(12.0, 12.0);
        let mut kinds = [
            ("save", "VisioCraft (.vcraft)", "vcraft", l("Keeps everything. Recommended.", "Conserva todo. Recomendado.")),
            ("saveAs", "Visio (.vsdx)", "vsdx", l("To open it in Microsoft Visio.", "Para abrirlo en Microsoft Visio.")),
        ];
        // The format of the options goes first.
        kinds.sort_by_key(|k| k.2 != app.ui.prefs.settings.format);
        for (icon, name, ext, about) in kinds {
            if card(ui, t, icon, name, about) {
                done = write(app, "file.save", ext, json!({}), false);
            }
        }
    });
    ui.add_space(10.0);
    if typed_path(app, ui, l("Save", "Guardar")) {
        let typed = app.ui.path_input.trim().to_ascii_lowercase();
        let ext = ["vsdx", "vcraft"].into_iter().find(|e| typed.ends_with(&format!(".{e}"))).map(String::from);
        let ext = ext.unwrap_or_else(|| app.ui.prefs.settings.format.clone());
        done = write(app, "file.save", &ext, json!({}), true);
    }
    if app.ui.prefs.settings.more_places {
        let list = recent_folders(app, 8);
        if !list.is_empty() {
            section(ui, l("Other places: folders of your recent drawings", "Otros sitios: carpetas de sus dibujos recientes"));
        }
        if let Some(f) = folder_rows(ui, t, &list) {
            app.ui.print.folder = Some(f);
            let ext = app.ui.prefs.settings.format.clone();
            done = write(app, "file.save", &ext, json!({}), false);
        }
    }
    if done {
        app.ui.backstage = false;
    }
}

fn export(app: &mut VisioApp, ui: &mut Ui, t: &Tokens) {
    title(ui, l("Export", "Exportar"));
    let formats = [
        ("print", "PDF", "pdf", l("All pages, to read or print.", "Todas las páginas, para leer o imprimir.")),
        ("picture", "PNG", "png", l("A picture of this page.", "Una imagen de esta página.")),
        ("shapes", "SVG", "svg", l("A vector picture for the web.", "Una imagen vectorial para la web.")),
        ("export", "Visio (VSDX)", "vsdx", l("A copy for Microsoft Visio.", "Una copia para Microsoft Visio.")),
        ("export", "draw.io", "drawio", l("To edit it in draw.io.", "Para editarlo en draw.io.")),
        ("export", "DXF", "dxf", l("For CAD programs.", "Para programas de CAD.")),
        ("process", "Mermaid", "mmd", l("The diagram as text.", "El diagrama como texto.")),
        ("process", "PlantUML", "puml", l("The diagram as text.", "El diagrama como texto.")),
        ("process", "DOT", "dot", l("For Graphviz.", "Para Graphviz.")),
    ];
    ui.horizontal(|ui| {
        ui.label(l("PNG resolution", "Resolución del PNG"));
        for d in [96, 150, 300] {
            ui.selectable_value(&mut app.ui.print.dpi, d, format!("{d} ppp"));
        }
    });
    ui.add_space(8.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(12.0, 12.0);
        for (icon, name, ext, about) in formats {
            if card(ui, t, icon, name, about) {
                let params = if ext == "png" { json!({"dpi": app.ui.print.dpi}) } else { json!({}) };
                write(app, "file.export", ext, params, false);
            }
        }
    });
}

fn print(app: &mut VisioApp, ui: &mut Ui, t: &Tokens) {
    title(ui, l("Print", "Imprimir"));
    let f = &mut app.ui.print;
    egui::Grid::new("print").num_columns(2).spacing(vec2(24.0, 10.0)).show(ui, |ui| {
        ui.label(l("Paper", "Papel"));
        ui.horizontal(|ui| {
            let name = PAPERS.get(f.paper).map(|p| l(p.1, p.2)).unwrap_or("");
            egui::ComboBox::from_id_salt("paper").selected_text(name).show_ui(ui, |ui| {
                for (i, p) in PAPERS.iter().enumerate() {
                    ui.selectable_value(&mut f.paper, i, l(p.1, p.2));
                }
            });
            ui.selectable_value(&mut f.landscape, false, l("Portrait", "Vertical"));
            ui.selectable_value(&mut f.landscape, true, l("Landscape", "Horizontal"));
        });
        ui.end_row();
        ui.label(l("Pages", "Páginas"));
        ui.horizontal(|ui| {
            ui.checkbox(&mut f.current, l("Only this one", "Solo esta"));
            let hint = l("All, or 1-3,5", "Todas, o 1-3,5");
            ui.add_enabled(!f.current, egui::TextEdit::singleline(&mut f.pages).hint_text(hint).desired_width(120.0));
        });
        ui.end_row();
        ui.label(l("Size", "Tamaño"));
        ui.horizontal(|ui| {
            ui.radio_value(&mut f.sizing, 0, l("Actual", "Real"));
            ui.radio_value(&mut f.sizing, 1, l("Percent", "Porcentaje"));
            if f.sizing == 1 {
                ui.add(egui::DragValue::new(&mut f.percent).range(5.0..=400.0).suffix(" %"));
            }
            ui.radio_value(&mut f.sizing, 2, l("Fit on", "Ajustar a"));
            if f.sizing == 2 {
                ui.add(egui::DragValue::new(&mut f.across).range(1..=20));
                ui.label("×");
                ui.add(egui::DragValue::new(&mut f.down).range(1..=20));
                ui.label(l("sheets", "hojas"));
            }
        });
        ui.end_row();
        ui.label(l("Margins", "Márgenes"));
        ui.add(egui::DragValue::new(&mut f.margin).speed(0.05).range(0.0..=3.0).max_decimals(2).suffix(" in"));
        ui.end_row();
        ui.label(l("Header", "Encabezado"));
        ui.add(egui::TextEdit::singleline(&mut f.header).hint_text("&f · &g").desired_width(260.0));
        ui.end_row();
        ui.label(l("Footer", "Pie"));
        ui.add(egui::TextEdit::singleline(&mut f.footer).hint_text("&p / &n").desired_width(260.0));
        ui.end_row();
        ui.label("");
        ui.checkbox(&mut f.gridlines, l("Print the grid", "Imprimir la cuadrícula"));
        ui.end_row();
    });
    let hint = l("&p sheet · &n sheets · &f file · &g page", "&p hoja · &n total de hojas · &f archivo · &g página");
    ui.label(egui::RichText::new(hint).size(11.5).color(t.text_dim));
    ui.add_space(12.0);
    if primary(ui, t, l("Create the PDF…", "Crear el PDF…")) {
        let f = &app.ui.print;
        let mut p = json!({
            "paper": PAPERS.get(f.paper).map(|p| p.0).unwrap_or("letter"), "landscape": f.landscape, "current": f.current,
            "margin": f.margin, "header": f.header, "footer": f.footer, "gridlines": f.gridlines,
        });
        if let Some(o) = p.as_object_mut() {
            if !f.current && !f.pages.trim().is_empty() {
                o.insert("pages".into(), json!(f.pages));
            }
            match f.sizing {
                1 => drop(o.insert("scale".into(), json!(f.percent))),
                2 => drop(o.insert("fit".into(), json!([f.across, f.down]))),
                _ => {}
            }
        }
        write(app, "file.print", "pdf", p, false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_greeting_follows_the_clock() {
        assert_eq!(
            [4, 5, 12, 18, 19, 23].map(greeting),
            ["Buenas noches", "Buenos días", "Buenas tardes", "Buenas tardes", "Buenas noches", "Buenas noches"]
        );
    }

    #[test]
    fn extensions_are_replaced_on_every_system() {
        assert_eq!(with_ext("C:\\mis.dibujos\\plano", "pdf"), "C:\\mis.dibujos\\plano.pdf");
        assert_eq!(with_ext("/a/plano.vsdx", "vcraft"), "/a/plano.vcraft");
        assert_eq!(ago(0), "ahora mismo");
        assert_eq!(ago(60 * 24 * 3), "hace 3 días");
    }
}
