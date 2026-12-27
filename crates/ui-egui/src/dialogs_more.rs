//! The windows of the redesigned ribbon: zoom, screen tip, synonyms, chart, page setup, view and
//! layout options, and those of the Help tab.

use egui::{Ui, vec2};
use serde_json::{Value, json};

use crate::i18n::{l, tl};
use crate::theme::Tokens;
use crate::{Dialog, VisioApp, canvas};

/// What is being written in these windows and in the new panes.
pub struct Forms {
    zoom: f64,
    tip: String,
    word: String,
    chart: String,
    chart_title: String,
    chart_csv: String,
    page: (f64, f64),
    algo: String,
    direction: String,
    gaps: (f64, f64),
    help: String,
    pub report_all: bool,
    pub rule: Rule,
    paste_as: String,
    spacing: (f64, f64),
    distribute: (String, String),
    /// The layers ticked, and the name of a new one.
    layers: Vec<bool>,
    new_layer: String,
    /// What "Select by Type" looks for: kinds of shape and layers.
    by_layer: bool,
    kinds: Vec<bool>,
    in_layers: Vec<bool>,
}

/// A data graphic being written.
pub struct Rule {
    pub column: String,
    pub kind: String,
    pub op: String,
    pub value: String,
    pub arg: String,
}

impl Default for Forms {
    fn default() -> Self {
        Forms {
            zoom: 100.0,
            tip: String::new(),
            word: String::new(),
            chart: "column".into(),
            chart_title: String::new(),
            chart_csv: String::new(),
            page: (279.4, 215.9),
            algo: "layered".into(),
            direction: "TB".into(),
            gaps: (0.5, 0.75),
            help: String::new(),
            report_all: false,
            paste_as: "shapes".into(),
            spacing: (12.7, 12.7),
            distribute: ("horizontal".into(), "space".into()),
            layers: Vec::new(),
            new_layer: String::new(),
            by_layer: false,
            kinds: vec![true; KINDS.len()],
            in_layers: Vec::new(),
            rule: Rule { column: String::new(), kind: "text".into(), op: String::new(), value: String::new(), arg: String::new() },
        }
    }
}

/// Fills a window with what the drawing has now.
pub fn prepare(app: &mut VisioApp, d: Dialog) {
    match d {
        Dialog::Zoom => app.ui.forms.zoom = (app.canvas.scale / canvas::PX_PER_IN * 100.0).round(),
        Dialog::ScreenTip => {
            app.ui.forms.tip =
                app.selected().and_then(|id| app.session.shape(id)).map(|s| app.session.doc.value(s, "Comment").text()).unwrap_or_default();
        }
        Dialog::Synonyms => {
            let words = app.selected().and_then(|id| app.session.shape(id)).map(|s| app.session.doc.text(s).to_string()).unwrap_or_default();
            app.ui.forms.word = words.split_whitespace().next().unwrap_or("").trim_matches(|c: char| !c.is_alphanumeric()).to_string();
        }
        Dialog::PageSetup => {
            if let Some(p) = app.session.page() {
                app.ui.forms.page = (p.width * 25.4, p.height * 25.4);
            }
        }
        Dialog::Spacing => {
            let kept = app.session.page().and_then(|p| p.spacing).unwrap_or((0.5, 0.5));
            app.ui.forms.spacing = (kept.0 * 25.4, kept.1 * 25.4);
        }
        Dialog::AssignLayer => {
            let n = app.session.page().map_or(0, |p| p.layers.len());
            // Ticked, those every selected shape is in.
            let all = |i: usize| {
                let sel = &app.session.selection;
                !sel.is_empty() && sel.iter().all(|s| app.session.shape(*s).is_some_and(|s| s.layers.iter().any(|l| usize::try_from(*l) == Ok(i))))
            };
            app.ui.forms.layers = (0..n).map(all).collect();
            app.ui.forms.new_layer.clear();
        }
        Dialog::SelectType => app.ui.forms.in_layers = vec![true; app.session.page().map_or(0, |p| p.layers.len())],
        _ => {}
    }
}

/// Kinds of shape to select, by the name `select.by` knows.
const KINDS: [(&str, &str, &str); 9] = [
    ("shape", "Shapes", "Formas"),
    ("connector", "Connectors", "Conectores"),
    ("group", "Groups", "Grupos"),
    ("container", "Containers", "Contenedores"),
    ("text", "Text boxes", "Cuadros de texto"),
    ("image", "Pictures", "Imágenes"),
    ("ink", "Ink", "Trazos de lápiz"),
    ("sticky", "Sticky notes", "Notas adhesivas"),
    ("frame", "Frames", "Marcos"),
];

fn paste_special(app: &mut VisioApp, ui: &mut Ui) {
    for (how, en, es, about) in [
        (
            "shapes",
            "Shapes",
            "Formas",
            l("As they were copied, with data, links and connections.", "Como se copiaron, con sus datos, vínculos y conexiones."),
        ),
        (
            "unlinked",
            "Shapes without data",
            "Formas sin datos",
            l("Without their data, links or connections.", "Sin sus datos, vínculos ni conexiones."),
        ),
        ("picture", "Picture", "Imagen", l("One picture that cannot be edited.", "Una sola imagen que no se puede modificar.")),
        ("text", "Text only", "Solo el texto", l("The words of the shapes, in one text box.", "Las palabras de las formas, en un cuadro de texto.")),
        (
            "format",
            "Format only",
            "Solo el formato",
            l("Gives the selected shapes the look of the copied one.", "Da a las formas seleccionadas el aspecto de la copiada."),
        ),
    ] {
        ui.radio_value(&mut app.ui.forms.paste_as, how.to_string(), l(en, es));
        ui.indent(how, |ui| ui.label(egui::RichText::new(about).size(11.5).color(Tokens::get(ui.ctx()).text_dim)));
    }
    if ok(ui, l("Paste", "Pegar")) {
        let r = app.run("edit.pasteSpecial", json!({"as": app.ui.forms.paste_as}));
        done(app, r);
    }
}

fn spacing(app: &mut VisioApp, ui: &mut Ui) {
    let f = &mut app.ui.forms;
    egui::Grid::new("spacing").num_columns(2).spacing(vec2(16.0, 8.0)).show(ui, |ui| {
        for (name, v) in [(l("Horizontal", "Horizontal"), &mut f.spacing.0), (l("Vertical", "Vertical"), &mut f.spacing.1)] {
            ui.label(name);
            ui.add(egui::DragValue::new(v).range(0.0..=500.0).suffix(" mm").max_decimals(1));
            ui.end_row();
        }
    });
    ui.label(l("The page keeps it for the next automatic spacing.", "La página lo recuerda para los próximos espaciados automáticos."));
    if ok(ui, l("Apply", "Aplicar")) {
        let (h, v) = app.ui.forms.spacing;
        let r = app.run("arrange.autoSpace", json!({"horizontal": h / 25.4, "vertical": v / 25.4}));
        done(app, r);
    }
}

fn distribute(app: &mut VisioApp, ui: &mut Ui) {
    let f = &mut app.ui.forms.distribute;
    for (axis, name, ways) in [
        (
            "horizontal",
            l("Horizontal distribution", "Distribución horizontal"),
            [
                ("space", l("Even space between shapes", "Mismo espacio entre las formas")),
                ("start", l("By their left edges", "Por sus bordes izquierdos")),
                ("center", l("By their centres", "Por sus centros")),
                ("end", l("By their right edges", "Por sus bordes derechos")),
            ],
        ),
        (
            "vertical",
            l("Vertical distribution", "Distribución vertical"),
            [
                ("space", l("Even space between shapes", "Mismo espacio entre las formas")),
                ("end", l("By their top edges", "Por sus bordes superiores")),
                ("center", l("By their centres", "Por sus centros")),
                ("start", l("By their bottom edges", "Por sus bordes inferiores")),
            ],
        ),
    ] {
        ui.strong(name);
        for (by, text) in ways {
            if ui.radio(f.0 == axis && f.1 == by, text).clicked() {
                *f = (axis.to_string(), by.to_string());
            }
        }
        ui.add_space(6.0);
    }
    if ok(ui, l("Apply", "Aplicar")) {
        let (axis, by) = app.ui.forms.distribute.clone();
        let r = app.run("arrange.distribute", json!({"axis": axis, "by": by}));
        done(app, r);
    }
}

fn layer_names(app: &VisioApp) -> Vec<String> {
    app.session.page().map(|p| p.layers.iter().map(|l| l.name.clone()).collect()).unwrap_or_default()
}

/// A ticked list, with All and None below.
fn ticks(ui: &mut Ui, names: &[String], on: &mut Vec<bool>) {
    on.resize(names.len(), false);
    egui::ScrollArea::vertical().max_height(240.0).show(ui, |ui| {
        for (name, on) in names.iter().zip(on.iter_mut()) {
            ui.checkbox(on, name);
        }
    });
    ui.horizontal(|ui| {
        if ui.button(l("All", "Todos")).clicked() {
            on.fill(true);
        }
        if ui.button(l("None", "Ninguno")).clicked() {
            on.fill(false);
        }
    });
}

fn assign_layer(app: &mut VisioApp, ui: &mut Ui) {
    let names = layer_names(app);
    ui.label(if app.session.selection.is_empty() {
        l("Select the shapes to put in a layer.", "Seleccione las formas que quiere poner en una capa.")
    } else {
        l("The selected shapes are in these layers:", "Las formas seleccionadas están en estas capas:")
    });
    if names.is_empty() {
        ui.label(l("The page has no layers yet.", "La página todavía no tiene capas."));
    } else {
        ticks(ui, &names, &mut app.ui.forms.layers);
    }
    ui.horizontal(|ui| {
        let f = &mut app.ui.forms;
        ui.add(egui::TextEdit::singleline(&mut f.new_layer).hint_text(l("New layer", "Capa nueva")).desired_width(200.0).char_limit(80));
        let some = !f.new_layer.trim().is_empty();
        if ui.add_enabled(some, egui::Button::new(l("Add", "Agregar"))).clicked() {
            let name = f.new_layer.trim().to_string();
            if app.run("layer.add", json!({"name": name})).is_ok() {
                app.ui.forms.new_layer.clear();
                app.ui.forms.layers.push(true);
            }
        }
    });
    if ok(ui, l("Apply", "Aplicar")) {
        let since = app.session.undo_depth();
        let mut r = Ok(json!({}));
        for (i, on) in app.ui.forms.layers.clone().into_iter().enumerate() {
            if r.is_ok() && !app.session.selection.is_empty() {
                r = app.run("layer.assign", json!({"layer": i, "remove": !on}));
            }
        }
        if app.session.undo_depth() > since {
            app.session.merge_undo_since(since, "Assign to layer");
        }
        done(app, r);
    }
}

fn select_type(app: &mut VisioApp, ui: &mut Ui) {
    let names = layer_names(app);
    let f = &mut app.ui.forms;
    ui.horizontal(|ui| {
        ui.radio_value(&mut f.by_layer, false, l("Kind of shape", "Tipo de forma"));
        ui.add_enabled_ui(!names.is_empty(), |ui| ui.radio_value(&mut f.by_layer, true, l("Layer", "Capa")));
    });
    ui.add_space(6.0);
    let by_layer = f.by_layer && !names.is_empty();
    if by_layer {
        ticks(ui, &names, &mut f.in_layers);
    } else {
        let kinds: Vec<String> = KINDS.iter().map(|k| l(k.1, k.2).to_string()).collect();
        ticks(ui, &kinds, &mut f.kinds);
    }
    if ok(ui, l("Select", "Seleccionar")) {
        let f = &app.ui.forms;
        let p = if by_layer {
            json!({"layers": f.in_layers.iter().enumerate().filter(|x| *x.1).map(|x| x.0).collect::<Vec<_>>()})
        } else {
            json!({"kinds": KINDS.iter().zip(&f.kinds).filter(|x| *x.1).map(|x| x.0.0).collect::<Vec<_>>()})
        };
        let r = app.run("select.by", p);
        done(app, r);
    }
}

pub fn title(d: Dialog) -> &'static str {
    match d {
        Dialog::Zoom => l("Zoom", "Zoom"),
        Dialog::ScreenTip => l("ScreenTip", "Información en pantalla"),
        Dialog::Synonyms => l("Thesaurus", "Sinónimos"),
        Dialog::Chart => l("Chart", "Gráfico"),
        Dialog::PageSetup => l("Page setup", "Configurar página"),
        Dialog::ViewOptions => l("Ruler, grid and visual aids", "Regla, cuadrícula y ayudas visuales"),
        Dialog::LayoutOptions => l("Layout", "Diseño del diagrama"),
        Dialog::PasteSpecial => l("Paste Special", "Pegado especial"),
        Dialog::Spacing => l("Spacing Options", "Opciones de espaciado"),
        Dialog::Distribute => l("Distribute Shapes", "Distribuir formas"),
        Dialog::AssignLayer => l("Assign to Layer", "Asignar a capa"),
        Dialog::SelectType => l("Select by Type", "Seleccionar por tipo"),
        Dialog::Help => l("Help", "Ayuda"),
        Dialog::Support => l("Contact support", "Ponerse en contacto con el soporte técnico"),
        Dialog::Feedback => l("Feedback", "Comentarios sobre VisioCraft"),
        Dialog::Learn => l("Training", "Aprendizaje"),
        _ => "",
    }
}

/// The accept button; the window's Close is always below.
fn ok(ui: &mut Ui, text: &str) -> bool {
    let t = Tokens::get(ui.ctx());
    ui.add_space(8.0);
    let button = egui::Button::new(egui::RichText::new(text).color(t.on_accent)).fill(t.accent);
    ui.allocate_ui_with_layout(vec2(96.0, 28.0), egui::Layout::centered_and_justified(egui::Direction::LeftToRight), |ui| ui.add(button).clicked())
        .inner
}

fn done(app: &mut VisioApp, r: Result<Value, String>) {
    if r.is_ok() {
        app.ui.dialog = None;
        app.canvas.want_focus = true;
    }
}

pub fn show(app: &mut VisioApp, ui: &mut Ui, d: Dialog) {
    ui.set_width(430.0);
    match d {
        Dialog::Zoom => zoom(app, ui),
        Dialog::ScreenTip => screen_tip(app, ui),
        Dialog::Synonyms => synonyms(app, ui),
        Dialog::Chart => chart(app, ui),
        Dialog::PageSetup => page_setup(app, ui),
        Dialog::ViewOptions => view_options(app, ui),
        Dialog::LayoutOptions => layout_options(app, ui),
        Dialog::PasteSpecial => paste_special(app, ui),
        Dialog::Spacing => spacing(app, ui),
        Dialog::Distribute => distribute(app, ui),
        Dialog::AssignLayer => assign_layer(app, ui),
        Dialog::SelectType => select_type(app, ui),
        Dialog::Help => help(app, ui),
        Dialog::Support => support(ui),
        Dialog::Feedback => feedback(ui),
        Dialog::Learn => learn(app, ui),
        _ => {}
    }
}

fn zoom(app: &mut VisioApp, ui: &mut Ui) {
    ui.horizontal_wrapped(|ui| {
        for pct in [400.0, 200.0, 150.0, 100.0, 75.0, 50.0] {
            ui.selectable_value(&mut app.ui.forms.zoom, pct, format!("{pct} %"));
        }
    });
    ui.horizontal(|ui| {
        ui.label(l("Percentage", "Porcentaje"));
        ui.add(egui::DragValue::new(&mut app.ui.forms.zoom).range(5.0..=800.0).suffix(" %"));
    });
    ui.horizontal(|ui| {
        if ui.button(l("Whole page", "Toda la página")).clicked() {
            let r = app.run("ui.zoomFit", json!({}));
            done(app, r);
        }
        if ui.button(l("Page width", "Ancho de página")).clicked() {
            let r = app.run("ui.zoomWidth", json!({}));
            done(app, r);
        }
    });
    if ok(ui, l("Apply", "Aplicar")) {
        let r = app.run("ui.zoom", json!({"to": app.ui.forms.zoom / 100.0}));
        done(app, r);
    }
}

fn screen_tip(app: &mut VisioApp, ui: &mut Ui) {
    ui.label(l(
        "Shown when the pointer rests on the shape. Empty, there is none.",
        "Se muestra cuando el puntero se detiene sobre la forma. Vacío, no hay ninguna.",
    ));
    ui.add(egui::TextEdit::multiline(&mut app.ui.forms.tip).desired_rows(4).desired_width(f32::INFINITY).char_limit(1000));
    if ok(ui, l("Apply", "Aplicar")) {
        let r = app.run("shape.screenTip", json!({"text": app.ui.forms.tip}));
        done(app, r);
    }
}

fn synonyms(app: &mut VisioApp, ui: &mut Ui) {
    ui.add(egui::TextEdit::singleline(&mut app.ui.forms.word).hint_text(l("Word", "Palabra")).desired_width(f32::INFINITY).char_limit(60));
    let word = app.ui.forms.word.trim().to_string();
    let found = app.session.run("review.synonyms", &json!({"word": word})).ok();
    let list: Vec<String> = found
        .and_then(|v| v.get("synonyms").and_then(Value::as_array).cloned())
        .unwrap_or_default()
        .iter()
        .filter_map(|v| v.as_str().map(str::to_string))
        .collect();
    ui.add_space(6.0);
    if list.is_empty() {
        ui.label(if word.is_empty() {
            l("Write a word or select a shape with text.", "Escriba una palabra o seleccione una forma con texto.")
        } else {
            l(
                "It is not in VisioCraft's list, which covers the terms of diagrams.",
                "No está en la lista de VisioCraft, que reúne los términos de los diagramas.",
            )
        });
        return;
    }
    ui.label(l("Choose one to put it in the shape:", "Elija uno para ponerlo en la forma:"));
    ui.horizontal_wrapped(|ui| {
        for w in list {
            if ui.button(&w).clicked()
                && let Some(id) = app.selected()
                && let Some(text) = app.session.shape(id).map(|s| app.session.doc.text(s).to_string())
            {
                // Only the first time the word appears.
                let at = text.to_lowercase().find(&word.to_lowercase()).filter(|i| text.is_char_boundary(*i));
                if let Some((before, after)) = at.and_then(|i| Some((text.get(..i)?, text.get(i + word.len()..)?))) {
                    let r = app.run("shape.setText", json!({"id": id.0, "text": format!("{before}{w}{after}")}));
                    done(app, r);
                }
            }
        }
    });
}

fn chart(app: &mut VisioApp, ui: &mut Ui) {
    ui.horizontal(|ui| {
        for (en, es, k) in [("Columns", "Columnas", "column"), ("Bars", "Barras", "bar"), ("Line", "Líneas", "line"), ("Pie", "Circular", "pie")] {
            ui.selectable_value(&mut app.ui.forms.chart, k.to_string(), l(en, es));
        }
    });
    let f = &mut app.ui.forms;
    ui.add(egui::TextEdit::singleline(&mut f.chart_title).hint_text(l("Title", "Título")).desired_width(f32::INFINITY).char_limit(200));
    let hint = l("month,sales\nJanuary,12\nFebruary,18\n(empty: a sample)", "mes,ventas\nEnero,12\nFebrero,18\n(vacío: un ejemplo)");
    ui.add(egui::TextEdit::multiline(&mut f.chart_csv).hint_text(hint).code_editor().desired_rows(7).desired_width(f32::INFINITY));
    if ok(ui, l("Insert", "Insertar")) {
        let f = &app.ui.forms;
        let csv = Some(f.chart_csv.clone()).filter(|c| !c.trim().is_empty());
        let head = Some(f.chart_title.clone()).filter(|c| !c.trim().is_empty());
        let r = app.run("insert.chart", json!({"kind": f.chart, "csv": csv, "title": head}));
        done(app, r);
    }
}

fn page_setup(app: &mut VisioApp, ui: &mut Ui) {
    let Some(auto) = app.session.page().map(|p| p.auto_size.is_some()) else { return };
    egui::Grid::new("page-setup").num_columns(2).spacing(vec2(16.0, 8.0)).show(ui, |ui| {
        ui.label(l("Width", "Ancho"));
        ui.add(egui::DragValue::new(&mut app.ui.forms.page.0).range(10.0..=20_000.0).suffix(" mm").max_decimals(1));
        ui.end_row();
        ui.label(l("Height", "Alto"));
        ui.add(egui::DragValue::new(&mut app.ui.forms.page.1).range(10.0..=20_000.0).suffix(" mm").max_decimals(1));
        ui.end_row();
        ui.label(l("Orientation", "Orientación"));
        ui.horizontal(|ui| {
            let (w, h) = app.ui.forms.page;
            if ui.selectable_label(w < h, l("Portrait", "Vertical")).clicked() {
                app.ui.forms.page = (w.min(h), w.max(h));
            }
            if ui.selectable_label(w >= h, l("Landscape", "Horizontal")).clicked() {
                app.ui.forms.page = (w.max(h), w.min(h));
            }
        });
        ui.end_row();
    });
    let mut grow = auto;
    if ui.checkbox(&mut grow, l("Grow the page with the drawing", "Ajustar automáticamente el tamaño al dibujo")).changed() {
        let _ = app.run("page.autoExpand", json!({"value": grow}));
    }
    if ok(ui, l("Apply", "Aplicar")) {
        let (w, h) = app.ui.forms.page;
        let r = app.run("page.setSize", json!({"width": w / 25.4, "height": h / 25.4}));
        app.canvas.fit_next = true;
        done(app, r);
    }
}

fn view_options(app: &mut VisioApp, ui: &mut Ui) {
    let v = app.session.view.clone();
    for (en, es, id, on) in [
        ("Rulers in millimetres", "Reglas en milímetros", "view.rulers", v.rulers),
        ("Grid", "Cuadrícula", "view.grid", v.grid),
        ("Guides", "Guías", "view.guides", v.guides),
        ("Page breaks and margins", "Saltos de página y márgenes", "view.pageBreaks", v.page_breaks),
        ("Snap to the grid", "Ajustar a la cuadrícula", "view.snap", v.snap),
        ("Line up with other shapes while dragging", "Alinear con las demás formas al arrastrar", "view.dynamicGrid", v.dynamic_grid),
        ("Arrows to add the next shape", "Flechas para agregar la forma siguiente", "view.autoConnect", v.auto_connect),
        ("Connection points", "Puntos de conexión", "view.connectionPoints", v.connection_points),
        ("Glue connectors to shapes", "Pegar los conectores a las formas", "view.glue", v.glue_to_shapes),
        ("Line jumps where connectors cross", "Saltos donde se cruzan los conectores", "view.lineJumps", v.line_jumps),
        ("Pan & zoom window", "Ventana de panorámica y zoom", "view.panZoom", v.pan_zoom),
        ("Lay the page out again after each change", "Volver a ordenar la página con cada cambio", "view.dynamicLayout", v.dynamic_layout),
    ] {
        let mut x = on;
        if ui.checkbox(&mut x, l(en, es)).changed() {
            let _ = app.run(id, json!({}));
        }
    }
}

fn layout_options(app: &mut VisioApp, ui: &mut Ui) {
    let f = &mut app.ui.forms;
    let algos = [
        ("layered", "Flowchart", "Flujograma"),
        ("tree", "Tree", "Árbol"),
        ("compactTree", "Compact tree", "Árbol compacto"),
        ("radial", "Radial", "Radial"),
        ("circular", "Circular", "Circular"),
        ("force", "Force-directed", "Dirigido por fuerzas"),
        ("mindMap", "Mind map", "Mapa mental"),
    ];
    ui.horizontal_wrapped(|ui| {
        for (id, en, es) in algos {
            ui.selectable_value(&mut f.algo, id.to_string(), l(en, es));
        }
    });
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.label(l("Direction", "Dirección"));
        for (id, en, es) in [("TB", "Down", "Abajo"), ("BT", "Up", "Arriba"), ("LR", "Right", "Derecha"), ("RL", "Left", "Izquierda")] {
            ui.selectable_value(&mut f.direction, id.to_string(), l(en, es));
        }
    });
    ui.horizontal(|ui| {
        for (en, es, v) in [("Between shapes", "Entre formas", &mut f.gaps.0), ("Between levels", "Entre niveles", &mut f.gaps.1)] {
            ui.label(l(en, es));
            let mut mm = *v * 25.4;
            if ui.add(egui::DragValue::new(&mut mm).range(1.0..=250.0).suffix(" mm").max_decimals(1)).changed() {
                *v = mm / 25.4;
            }
        }
    });
    if ok(ui, l("Apply", "Aplicar")) {
        let f = &app.ui.forms;
        let p = json!({"algo": f.algo, "direction": f.direction, "nodeGap": f.gaps.0, "layerGap": f.gaps.1});
        let r = app.run("layout.apply", p);
        app.canvas.fit_next = true;
        done(app, r);
    }
}

/// Answers of the built-in help: question and answer, in English and Spanish.
const TOPICS: &[(&str, &str, &str, &str)] = &[
    (
        "Add a shape",
        "Drag it from the Shapes panel to the page, or click it. The search at the top looks in every gallery.",
        "Agregar una forma",
        "Arrástrela del panel Formas a la página o haga clic en ella. La búsqueda de arriba mira en todas las galerías.",
    ),
    (
        "Join shapes",
        "Use the arrows around a shape, or Home › Connector and drag from one shape to another. The line follows them.",
        "Unir formas",
        "Use las flechas que rodean una forma, o Inicio › Conector y arrastre de una forma a otra. La línea las sigue.",
    ),
    (
        "Write in a shape",
        "Select it and type, press F2 or double-click it. Ctrl+Enter or a click outside ends.",
        "Escribir en una forma",
        "Selecciónela y escriba, pulse F2 o haga doble clic. Ctrl+Entrar o un clic fuera termina.",
    ),
    (
        "Tidy a diagram",
        "Design › Re-Layout Page places the shapes again; Home › Align and Position act on the selection.",
        "Ordenar un diagrama",
        "Diseño › Redistribuir página vuelve a colocar las formas; Inicio › Alinear y Posición actúan sobre la selección.",
    ),
    (
        "Change colours at once",
        "Choose a theme and a variant in Design. Shapes with their own colour keep it.",
        "Cambiar los colores de una vez",
        "Elija un tema y una variante en Diseño. Las formas con color propio lo conservan.",
    ),
    (
        "Bring in data",
        "Data › Quick Import reads a CSV or XLSX and links its rows to shapes with the same text; the gallery beside it chooses how they show.",
        "Traer datos",
        "Datos › Importación rápida lee un CSV o XLSX y vincula sus filas con las formas que tienen el mismo texto; la galería de al lado elige cómo se ven.",
    ),
    (
        "Check a process",
        "Process › Check Diagram lists loose steps and other problems; clicking one takes you to its shape.",
        "Comprobar un proceso",
        "Proceso › Comprobar diagrama enumera pasos sueltos y otros problemas; al pulsar uno se va a su forma.",
    ),
    (
        "Draw by hand",
        "Review › Ink opens the pen's tab. Handwritten capitals and digits can become text, and outlines, shapes.",
        "Dibujar a mano",
        "Revisar › Lápiz abre la pestaña del lápiz. Las mayúsculas y cifras a mano pueden pasar a texto, y los contornos, a formas.",
    ),
    (
        "Work with others",
        "Review › Share Live starts a session; send the invitation to whoever should join.",
        "Trabajar con otras personas",
        "Revisar › Compartir en vivo inicia una sesión; envíe la invitación a quien deba entrar.",
    ),
    (
        "Save, export and print",
        "File has them all: VisioCraft and VSDX drawings, SVG, PDF, PNG and printing.",
        "Guardar, exportar e imprimir",
        "Todo está en Archivo: dibujos de VisioCraft y VSDX, SVG, PDF, PNG e impresión.",
    ),
    (
        "Repeat a task",
        "Record it with the button of the status bar and run it from View › Macros.",
        "Repetir una tarea",
        "Grábela con el botón de la barra de estado y ejecútela desde Vista › Macros.",
    ),
];

fn help(app: &mut VisioApp, ui: &mut Ui) {
    ui.add(egui::TextEdit::singleline(&mut app.ui.forms.help).hint_text(l("Search in the help", "Buscar en la ayuda")).desired_width(f32::INFINITY));
    ui.add_space(6.0);
    let q = app.ui.forms.help.trim().to_lowercase();
    egui::ScrollArea::vertical().max_height(380.0).show(ui, |ui| {
        let mut any = false;
        for (en, a_en, es, a_es) in TOPICS {
            let (name, answer) = (l(en, es), l(a_en, a_es));
            if !q.is_empty() && !name.to_lowercase().contains(&q) && !answer.to_lowercase().contains(&q) {
                continue;
            }
            any = true;
            egui::CollapsingHeader::new(name).default_open(!q.is_empty()).show(ui, |ui| {
                ui.add(egui::Label::new(answer).wrap());
            });
        }
        if !any {
            ui.label(l("Nothing found. Try other words.", "No se encontró nada. Pruebe con otras palabras."));
        }
    });
    if ui.button(l("Search the commands (Alt+Q)", "Buscar en los comandos (Alt+Q)")).clicked() {
        let text = app.ui.forms.help.clone();
        let _ = app.run("ui.search", json!({"text": text}));
    }
}

/// What a report of a problem needs. Nothing of the drawing or the person.
fn system() -> String {
    format!("VisioCraft {}\n{} {}", env!("CARGO_PKG_VERSION"), std::env::consts::OS, std::env::consts::ARCH)
}

fn issues_link(ui: &mut Ui) {
    let url = concat!(env!("CARGO_PKG_REPOSITORY"), "/issues");
    ui.hyperlink_to(l("Open the project's page", "Abrir la página del proyecto"), url).on_hover_text(url);
}

fn support(ui: &mut Ui) {
    ui.label(l(
        "Problems are handled on the project's page. Say what you did, what you expected and what happened, and add these lines:",
        "Los problemas se atienden en la página del proyecto. Cuente qué hizo, qué esperaba y qué ocurrió, y agregue estas líneas:",
    ));
    ui.add_space(4.0);
    ui.code(system());
    ui.horizontal(|ui| {
        if ui.button(l("Copy", "Copiar")).clicked() {
            ui.ctx().copy_text(system());
        }
        issues_link(ui);
    });
    ui.add_space(4.0);
    ui.label(l("Don't attach drawings with private data: that page is public.", "No adjunte dibujos con datos privados: esa página es pública."));
}

fn feedback(ui: &mut Ui) {
    ui.label(l(
        "Tell us what you like, what you miss or what gets in your way. VisioCraft sends nothing by itself: you write it on the project's page, which is public.",
        "Cuéntenos qué le gusta, qué echa en falta o qué le estorba. VisioCraft no envía nada por su cuenta: usted lo escribe en la página del proyecto, que es pública.",
    ));
    ui.add_space(4.0);
    issues_link(ui);
}

/// The guided examples: a template to open and what to try on it.
const LESSONS: &[(&str, &str, &str, &str, &str)] = &[
    (
        "flowchart",
        "A flowchart",
        "Un flujograma",
        "Move a step and see its lines follow; then try Design › Re-Layout Page.",
        "Mueva un paso y vea cómo lo siguen sus líneas; después pruebe Diseño › Redistribuir página.",
    ),
    (
        "bpmn",
        "A process with lanes",
        "Un proceso con carriles",
        "Use Process › Check Diagram and fix what it finds.",
        "Use Proceso › Comprobar diagrama y corrija lo que encuentre.",
    ),
    ("org", "An organization chart", "Un organigrama", "Change the theme and the variant in Design.", "Cambie el tema y la variante en Diseño."),
    (
        "mindmap",
        "A mind map",
        "Un mapa mental",
        "Select a topic and press Tab to add a branch.",
        "Seleccione un tema y pulse Tab para agregar una rama.",
    ),
];

fn learn(app: &mut VisioApp, ui: &mut Ui) {
    ui.label(l("Open an example and try what it proposes.", "Abra un ejemplo y pruebe lo que propone."));
    ui.add_space(6.0);
    let known: Vec<&str> = visiocraft_engine::sample::TEMPLATES.iter().map(|t| t.0).collect();
    for (id, en, es, do_en, do_es) in LESSONS.iter().filter(|x| known.contains(&x.0)) {
        ui.horizontal(|ui| {
            if ui.button(l(en, es)).clicked() {
                app.ui.dialog = None;
                let ctx = ui.ctx().clone();
                app.request(crate::Pending::New(id.to_string()), &ctx);
                app.ui.status = l(do_en, do_es).to_string();
            }
        });
        ui.label(egui::RichText::new(l(do_en, do_es)).size(12.0));
        ui.add_space(4.0);
    }
    if ui.button(tl("Keyboard\nShortcuts").replace('\n', " ")).clicked() {
        let _ = app.run("ui.shortcuts", json!({}));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lessons_are_templates_that_exist() {
        for l in LESSONS {
            assert!(visiocraft_engine::sample::TEMPLATES.iter().any(|t| t.0 == l.0), "{} is not a template", l.0);
        }
    }

    #[test]
    fn the_project_page_is_the_one_of_the_manifest() {
        assert!(env!("CARGO_PKG_REPOSITORY").starts_with("https://"));
    }
}
