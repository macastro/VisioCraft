//! Windows over the drawing: "What do you want to do?" (Alt+Q), keyboard shortcuts, About and
//! the icon gallery.

use egui::{Key, Modifiers, Ui, vec2};
use serde_json::{Value, json};

use crate::i18n::{l, language, tl};
use crate::theme::Tokens;
use crate::widgets::{enabled, menu_row, shown_shortcut};
use crate::{Dialog, VisioApp, icons, messages, ribbon, tips};

/// The command search box.
#[derive(Default)]
pub struct Search {
    pub text: String,
    pub chosen: usize,
}

pub(crate) struct Hit {
    pub icon: &'static str,
    pub label: String,
    about: String,
    pub id: String,
    pub params: Value,
}

/// Lower case without accents, so "diseno" finds "Diseño".
pub(crate) fn fold(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| match c {
            'á' => 'a',
            'é' => 'e',
            'í' => 'i',
            'ó' => 'o',
            'ú' | 'ü' => 'u',
            'ñ' => 'n',
            c => c,
        })
        .collect()
}

/// Everything that runs without more data: tabs, panes, tools and commands.
pub(crate) fn all(app: &VisioApp) -> Vec<Hit> {
    let mut out = Vec::new();
    let mut add = |icon, label: String, about: &str, id: &str, params: Value| {
        out.push(Hit { icon, label, about: about.to_string(), id: id.to_string(), params });
    };
    let tip = |k: &str| tips::about(k).unwrap_or("");
    for c in app.session.registry.all().iter().filter(|c| !c.tab.is_empty()) {
        // One that needs data can't run from a list.
        if c.schema.get("required").and_then(Value::as_array).is_some_and(|r| !r.is_empty()) && !c.id.starts_with("file.") {
            continue;
        }
        let label = if language() == "en" { c.label } else { c.label_es };
        add("", label.replace('\n', " "), tips::about(c.id).unwrap_or(""), c.id, json!({}));
    }
    for (icon, en, es, pane) in [
        ("properties", "Shape Data", "Datos de la forma", "shape"),
        ("table", "Shape Sheet", "Hoja de formas", "sheet"),
        ("layers", "Layers", "Capas", "layers"),
        ("comment", "Comments", "Comentarios", "comments"),
        ("check", "Check Diagram", "Comprobar el diagrama", "issues"),
        ("process", "Diagram as Code", "Diagrama como código", "code"),
        ("table", "Data", "Datos", "data"),
        ("assistant", "Assistant", "Asistente", "assistant"),
        ("share", "Live Session", "Sesión en vivo", "live"),
        ("documentTemplate", "Commands", "Comandos", "commands"),
        ("shapeEffects", "Format Shape", "Formato de forma", "format"),
        ("dataGraphic", "Data Graphic Fields", "Campos del gráfico de datos", "fields"),
        ("reports", "Shape Reports", "Informes de formas", "report"),
        ("macros", "Macros", "Macros", "macros"),
    ] {
        add(icon, l(en, es).into(), tip(&format!("ui.pane:{pane}")), "ui.pane", json!({"pane": pane}));
    }
    for (icon, en, es, tool) in [
        ("pointer", "Pointer Tool", "Herramienta Puntero", "pointer"),
        ("connector", "Connector Tool", "Herramienta Conector", "connector"),
        ("textTool", "Text Tool", "Herramienta Texto", "text"),
        ("pen", "Pen", "Lápiz", "pen"),
        ("sticky", "Sticky Note", "Nota adhesiva", "sticky"),
        ("rectangleTool", "Rectangle", "Rectángulo", "rectangle"),
        ("ellipseTool", "Ellipse", "Elipse", "ellipse"),
        ("lineTool", "Line", "Línea", "line"),
        ("freeform", "Freeform", "Forma libre", "freeform"),
        ("arcTool", "Arc", "Arco", "arc"),
        ("connectionPoint", "Connection Point", "Punto de conexión", "connectionPoint"),
        ("textBlock", "Text Block", "Bloque de texto", "textBlock"),
        ("highlight", "Highlighter", "Marcador de resaltado", "highlighter"),
        ("eraser", "Stroke Eraser", "Borrador de trazos", "eraser"),
    ] {
        add(icon, l(en, es).into(), tip(&format!("ui.tool:{tool}")), "ui.tool", json!({"tool": tool}));
    }
    for (icon, en, es, id) in [
        ("find", "Find and Replace", "Buscar y reemplazar", "ui.find"),
        ("darkMode", "Dark or light theme", "Tema oscuro o claro", "ui.dark"),
        ("zoom", "Fit to window", "Ajustar a la ventana", "ui.zoomFit"),
        ("shapes", "Shapes Panel", "Panel de formas", "ui.shapesPanel"),
        ("documentTemplate", "Keyboard Shortcuts", "Atajos de teclado", "ui.shortcuts"),
        ("info", "About VisioCraft", "Acerca de VisioCraft", "ui.about"),
        ("fitWindow", "Page Width", "Ancho de página", "ui.zoomWidth"),
        ("zoom", "Zoom", "Zoom", "ui.zoomDialog"),
        ("importQuick", "Quick Import", "Importación rápida", "ui.quickImport"),
        ("importCustom", "Custom Import", "Importación personalizada", "ui.importData"),
        ("chart", "Chart", "Gráfico", "ui.chart"),
        ("cad", "CAD Drawing", "Dibujo de CAD", "ui.insertCad"),
        ("object", "Object", "Objeto", "ui.insertObject"),
        ("picture", "Pictures", "Imágenes", "ui.insertPicture"),
        ("screenTip", "ScreenTip", "Información en pantalla", "ui.screenTip"),
        ("synonyms", "Thesaurus", "Sinónimos", "ui.synonyms"),
        ("workflowImport", "Import a workflow", "Importar un flujo de trabajo", "ui.workflowImport"),
        ("workflowExport", "Export the workflow", "Exportar el flujo de trabajo", "ui.workflowExport"),
        ("pen", "Ink", "Entrada de lápiz", "ui.openPen"),
        ("addWindow", "New Window", "Nueva ventana", "ui.newWindow"),
        ("arrangeWindows", "Arrange All", "Organizar todo", "ui.arrangeWindows"),
        ("cascade", "Cascade", "Cascada", "ui.cascadeWindows"),
        ("macroRecord", "Record a macro", "Grabar una macro", "ui.macroRecord"),
        ("size", "Page Setup", "Configurar página", "ui.pageSetup"),
        ("options", "Ruler and grid", "Regla y cuadrícula", "ui.viewOptions"),
        ("relayout", "Layout options", "Opciones de diseño", "ui.layoutOptions"),
        ("help", "Help", "Ayuda", "ui.help"),
        ("support", "Contact Support", "Soporte técnico", "ui.support"),
        ("smile", "Feedback", "Comentarios sobre VisioCraft", "ui.feedback"),
        ("learn", "Training", "Aprendizaje", "ui.learn"),
        ("chevronUp", "Collapse the ribbon", "Contraer la cinta", "ui.collapseRibbon"),
    ] {
        add(icon, l(en, es).into(), tip(id), id, json!({}));
    }
    for (en, es, how) in [
        ("Align Left", "Alinear a la izquierda", "left"),
        ("Align Centers", "Alinear centros", "center"),
        ("Align Right", "Alinear a la derecha", "right"),
        ("Align Top", "Alinear arriba", "top"),
        ("Align Middles", "Alinear al medio", "middle"),
        ("Align Bottom", "Alinear abajo", "bottom"),
    ] {
        add("align", l(en, es).into(), tip("menu:Align"), "arrange.align", json!({"how": how}));
    }
    add(
        "options",
        l("Options", "Opciones").into(),
        l("Language, theme and preferences.", "Idioma, tema y preferencias."),
        "ui.backstage",
        json!({"page": "options"}),
    );
    for tab in ribbon::TABS {
        add("", format!("{} {}", l("Tab", "Pestaña"), tl(tab)), "", "ui.tab", json!({"tab": tab}));
    }
    out
}

fn find(app: &VisioApp, text: &str) -> Vec<Hit> {
    let words: Vec<String> = fold(text).split_whitespace().map(str::to_string).collect();
    let mut found: Vec<(u8, Hit)> = all(app)
        .into_iter()
        .filter_map(|h| {
            let label = fold(&h.label);
            let whole = format!("{label} {}", fold(&h.about));
            if !words.iter().all(|w| whole.contains(w.as_str())) {
                return None;
            }
            let first = words.first().map(String::as_str).unwrap_or("");
            let rank = if label.starts_with(first) {
                0
            } else if label.split_whitespace().any(|w| w.starts_with(first)) {
                1
            } else if label.contains(first) {
                2
            } else {
                3
            };
            Some((rank, h))
        })
        .collect();
    found.sort_by_key(|h| h.0);
    let mut seen = std::collections::BTreeSet::new();
    found.into_iter().map(|h| h.1).filter(|h| seen.insert(fold(&h.label))).take(12).collect()
}

fn search(app: &mut VisioApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    ui.set_width(480.0);
    let (up, down, enter) = ui.input_mut(|i| {
        (i.consume_key(Modifiers::NONE, Key::ArrowUp), i.consume_key(Modifiers::NONE, Key::ArrowDown), i.consume_key(Modifiers::NONE, Key::Enter))
    });
    let edit = egui::TextEdit::singleline(&mut app.ui.search.text)
        .hint_text(l("What do you want to do?", "¿Qué desea hacer?"))
        .desired_width(f32::INFINITY)
        .margin(vec2(8.0, 7.0));
    let resp = ui.add(edit);
    resp.request_focus();
    if resp.changed() {
        app.ui.search.chosen = 0;
    }
    ui.add_space(6.0);
    let hits = find(app, &app.ui.search.text);
    if hits.is_empty() {
        ui.label(egui::RichText::new(l("Nothing found. Try other words.", "No se encontró nada. Pruebe con otras palabras.")).color(t.text_dim));
        return;
    }
    let last = hits.len() - 1;
    let chosen = app.ui.search.chosen;
    let chosen = if up { chosen.saturating_sub(1) } else { chosen.saturating_add(usize::from(down)) }.min(last);
    app.ui.search.chosen = chosen;
    let mut go = None;
    ui.spacing_mut().item_spacing.y = 1.0;
    for (i, h) in hits.iter().enumerate() {
        let on = enabled(app, &h.id);
        let key = app.session.registry.get(&h.id).and_then(|c| c.shortcut).map(shown_shortcut).unwrap_or_default();
        let at = ui.cursor().min;
        if i == chosen {
            ui.painter().rect_filled(egui::Rect::from_min_size(at, vec2(ui.available_width(), 25.0)), 4.0, t.checked);
        }
        if menu_row(ui, h.icon, &h.label, &key, on) || (enter && i == chosen && on) {
            go = Some(i);
        }
    }
    if let Some(h) = hits.get(chosen) {
        ui.add_space(6.0);
        let why = app.session.why_disabled(&h.id).map(|w| messages::shown(&w));
        let text = why.unwrap_or_else(|| h.about.clone());
        ui.label(egui::RichText::new(text).size(12.0).color(t.text_dim));
    }
    if let Some(h) = go.and_then(|i| hits.get(i)) {
        app.ui.dialog = None;
        app.canvas.want_focus = true;
        if h.params.as_object().is_some_and(serde_json::Map::is_empty) {
            app.invoke(&h.id);
        } else {
            let _ = app.run(&h.id, h.params.clone());
        }
    }
}

/// Shortcuts of the window; the commands' own come from the registry.
const KEYS: &[(&str, &str, &str)] = &[
    ("Ctrl+Shift+S", "Save as", "Guardar como"),
    ("Ctrl+F", "Find and replace", "Buscar y reemplazar"),
    ("Ctrl+B / I / U", "Bold, italic, underline", "Negrita, cursiva, subrayado"),
    ("Ctrl + / Ctrl -", "Zoom in, zoom out", "Acercar, alejar"),
    ("Alt+Q", "What do you want to do?", "¿Qué desea hacer?"),
    ("Ctrl+F1", "Show or collapse the ribbon", "Mostrar o contraer la cinta"),
    ("F1", "These shortcuts", "Estos atajos"),
];

fn shortcuts(app: &VisioApp, ui: &mut Ui) {
    let mut rows: Vec<(String, String)> = KEYS.iter().map(|(k, en, es)| (shown_shortcut(k), l(en, es).to_string())).collect();
    for c in app.session.registry.all().iter() {
        // Frame keys only act while presenting.
        if let Some(k) = c.shortcut.filter(|_| !c.id.starts_with("present.") || c.id == "present.start") {
            rows.push((shown_shortcut(k), if language() == "en" { c.label } else { c.label_es }.replace('\n', " ")));
        }
    }
    rows.sort_by(|a, b| a.1.cmp(&b.1));
    egui::ScrollArea::vertical().max_height(440.0).show(ui, |ui| {
        egui::Grid::new("shortcuts").num_columns(4).striped(true).spacing(vec2(18.0, 7.0)).show(ui, |ui| {
            for pair in rows.chunks(2) {
                for (k, name) in pair {
                    ui.label(name);
                    ui.label(egui::RichText::new(k).strong());
                }
                ui.end_row();
            }
        });
    });
}

fn about(ui: &mut Ui) {
    ui.set_width(400.0);
    ui.label(egui::RichText::new(format!("VisioCraft {}", env!("CARGO_PKG_VERSION"))).size(20.0).strong());
    ui.add_space(6.0);
    ui.label(l(
        "Technical diagrams, a shared whiteboard and diagrams connected to data. Written in Rust.",
        "Diagramas técnicos, pizarra compartida y diagramas conectados a datos. Escrito en Rust.",
    ));
    ui.add_space(6.0);
    ui.label(l(
        "Licence: MIT or Apache-2.0. Shapes, icons and templates are our own.",
        "Licencia: MIT o Apache-2.0. Las formas, los iconos y las plantillas son propios.",
    ));
}

fn gallery(ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    egui::ScrollArea::vertical().max_height(520.0).show(ui, |ui| {
        egui::Grid::new("icon-gallery").num_columns(9).spacing(vec2(8.0, 8.0)).show(ui, |ui| {
            for (i, name) in icons::ALL.iter().chain(crate::icons_ribbon::NAMES).enumerate() {
                let (r, resp) = ui.allocate_exact_size(vec2(78.0, 44.0), egui::Sense::hover());
                if resp.hovered() {
                    ui.painter().rect_filled(r, 4.0, t.hover);
                }
                let c = r.center();
                icons::paint(ui.painter(), egui::Rect::from_center_size(c - vec2(16.0, 0.0), vec2(32.0, 32.0)), name, t.icon, t.accent);
                icons::paint(ui.painter(), egui::Rect::from_center_size(c + vec2(18.0, 0.0), vec2(17.0, 17.0)), name, t.icon, t.accent);
                resp.on_hover_text(*name);
                if i % 9 == 8 {
                    ui.end_row();
                }
            }
        });
    });
}

/// Draws the open window, if any.
pub fn show(app: &mut VisioApp, ctx: &egui::Context) {
    let Some(which) = app.ui.dialog else { return };
    if which == Dialog::Options {
        crate::options::show(app, ctx);
        return;
    }
    let modal = egui::Modal::new(egui::Id::unique(("dialog", which as u8))).show(ctx, |ui| {
        if which == Dialog::Search {
            search(app, ui);
            return;
        }
        let title = match which {
            Dialog::Shortcuts => l("Keyboard shortcuts", "Atajos de teclado"),
            Dialog::Icons => l("Icon gallery", "Galería de iconos"),
            Dialog::About => l("About", "Acerca de"),
            other => crate::dialogs_more::title(other),
        };
        ui.label(egui::RichText::new(title).size(16.0).strong());
        ui.add_space(8.0);
        match which {
            Dialog::Shortcuts => shortcuts(app, ui),
            Dialog::Icons => gallery(ui),
            Dialog::About => about(ui),
            other => crate::dialogs_more::show(app, ui, other),
        }
        ui.add_space(10.0);
        if ui.button(tl("Close")).clicked() {
            app.ui.dialog = None;
        }
    });
    // One that opened another window doesn't close it.
    if modal.should_close() && app.ui.dialog == Some(which) {
        app.ui.dialog = None;
        app.canvas.want_focus = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_command_search_ignores_accents_and_finds_the_tools() {
        let app = VisioApp::default();
        assert_eq!(fold("Rediseñar PÁGINA"), "redisenar pagina");
        let hit = |t: &str| find(&app, t).into_iter().map(|h| h.id).collect::<Vec<_>>();
        assert!(hit("deshacer").contains(&"edit.undo".to_string()));
        assert!(hit("capas").contains(&"ui.pane".to_string()));
        assert!(hit("zzzz").is_empty());
        assert!(find(&app, "").len() <= 12);
    }
}
