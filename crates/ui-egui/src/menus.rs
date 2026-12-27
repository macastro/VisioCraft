//! The menus of the Home tab, after the prototypes in `Prototipo/SelectoresMenúInicio`: rows
//! with their icon and access letter, headed blocks and galleries. What the menus had before and
//! the prototypes don't show stays at their end.

use egui::{Align2, Color32, CornerRadius, Rect, Sense, Stroke, TextureHandle, Ui, pos2, vec2};
use serde_json::{Value, json};
use visiocraft_engine::cmd::styles;

use crate::i18n::{l, language, tl};
use crate::panes_format as format;
use crate::ribbon::{color_grid, color32};
use crate::theme::{Tokens, regular, title};
use crate::widgets::{access_item as item, access_line as line, access_menu as sub, access_row, bg, fit_rows, mi};
use crate::{Pane, Tool, VisioApp};

/// The access letter of the language in use.
fn k(en: char, es: char) -> char {
    if language() == "en" { en } else { es }
}

/// The grey band with the name of a block of a menu.
pub(crate) fn heading(ui: &mut Ui, text: &str) {
    let t = Tokens::get(ui.ctx());
    let g = ui.painter().layout_no_wrap(text.to_string(), title(ui.ctx(), 12.5), t.text_dim);
    let (r, _) = ui.allocate_exact_size(vec2((g.size().x + 20.0).max(ui.available_width()), 26.0), Sense::hover());
    ui.painter().rect_filled(r, 0.0, t.hover);
    ui.painter().galley(pos2(r.min.x + 10.0, r.center().y - g.size().y / 2.0), g, t.text_dim);
}

/// Rows close together and no wider than their text, as in the context menu.
fn tight(ui: &mut Ui) {
    fit_rows(ui);
    ui.spacing_mut().item_spacing.y = 0.0;
}

/// A row with a check mark while it is on.
fn toggle(ui: &mut Ui, app: &mut VisioApp, on: bool, label: &str, key: char, id: &str, params: Value) {
    item(ui, app, if on { "check" } else { "" }, label, key, id, params);
}

pub(crate) fn paste(ui: &mut Ui, app: &mut VisioApp) {
    tight(ui);
    item(ui, app, "paste", l("Paste", "Pegar"), 'p', "edit.paste", json!({}));
    item(ui, app, "pasteSpecial", l("Paste Special…", "Pegado especial…"), k('s', 'e'), "ui.pasteSpecial", json!({}));
    item(ui, app, "pasteLink", l("Paste as Hyperlink", "Pegar como hipervínculo"), 'h', "edit.pasteLink", json!({}));
    item(ui, app, "duplicate", l("Duplicate", "Duplicar"), 'd', "shape.duplicate", json!({}));
    line(ui);
    item(ui, app, "undo", l("Undo", "Deshacer"), k('u', 's'), "edit.undo", json!({}));
    item(ui, app, "redo", l("Redo", "Rehacer"), 'r', "edit.redo", json!({}));
}

/// The drawing tools under the rectangle's arrow: icon, name, access letter, tool.
pub(crate) const OUTLINES: [(&str, &str, &str, char, &str, Tool); 5] = [
    ("rectangleTool", "Rectangle", "Rectángulo", 'c', "rectangle", Tool::Rectangle),
    ("ellipseTool", "Ellipse", "Elipse", 'e', "ellipse", Tool::Ellipse),
    ("lineTool", "Line", "Líneas", 'l', "line", Tool::Line),
    ("freeform", "Freeform", "Forma libre", 'm', "freeform", Tool::Freeform),
    ("arcTool", "Arc", "Arco", 'a', "arc", Tool::Arc),
];

pub(crate) fn outlines(ui: &mut Ui, app: &mut VisioApp) {
    tight(ui);
    for (icon, en, es, key, name, _) in OUTLINES {
        item(ui, app, icon, l(en, es), key, "ui.tool", json!({"tool": name}));
    }
    item(ui, app, "pen", l("Pencil", "Lápiz"), k('p', 'z'), "ui.openPen", json!({}));
}

pub(crate) fn find(ui: &mut Ui, app: &mut VisioApp) {
    tight(ui);
    item(ui, app, "find", l("Find…", "Buscar…"), k('f', 'u'), "ui.find", json!({}));
    item(ui, app, "replace", l("Replace…", "Reemplazar…"), k('r', 'z'), "ui.find", json!({"replace": true}));
}

pub(crate) fn layers(ui: &mut Ui, app: &mut VisioApp) {
    tight(ui);
    item(ui, app, "assignLayer", l("Assign to Layer…", "Asignar a capa…"), k('a', 's'), "ui.assignLayer", json!({}));
    item(ui, app, "layers", l("Layer Properties…", "Propiedades de las capas…"), k('l', 'c'), "ui.pane", json!({"pane": "layers"}));
}

pub(crate) fn select(ui: &mut Ui, app: &mut VisioApp) {
    tight(ui);
    item(ui, app, "selectAll", l("Select All", "Seleccionar todo"), k('a', 'e'), "select.all", json!({}));
    item(ui, app, "", l("Select by Type…", "Seleccionar por tipo…"), k('t', 'n'), "ui.selectType", json!({}));
    line(ui);
    let lasso = app.canvas.lasso;
    for (on, icon, label, key, mode) in [
        (!lasso, "areaSelect", l("Area Select", "Selección de área"), k('r', 'a'), "area"),
        (lasso, "lassoSelect", l("Lasso Select", "Selección de lazo"), 'l', "lasso"),
    ] {
        let top = ui.cursor().min;
        item(ui, app, icon, label, key, "ui.selectMode", json!({"mode": mode}));
        if on {
            // The way in use is framed.
            let t = Tokens::get(ui.ctx());
            let r = Rect::from_center_size(top + vec2(19.0, 13.5), vec2(25.0, 25.0));
            ui.painter().rect_stroke(r, 2.0, Stroke::new(1.5, t.edge), egui::StrokeKind::Inside);
        }
    }
    line(ui);
    sub(ui, app, "", l("Quick Selection", "Selección rápida"), k('q', 'i'), |ui, app| {
        for (n, kind) in [("Connectors", "connector"), ("Sticky notes", "sticky"), ("Containers", "container")] {
            mi(ui, app, n, "select.by", json!({"kind": kind}));
        }
    });
    item(ui, app, "", l("Select None", "Quitar selección"), k('n', 'q'), "select.none", json!({}));
}

// ---------------------------------------------------------------------------------------------
// Arrange

pub(crate) fn align_menu(ui: &mut Ui, app: &mut VisioApp) {
    tight(ui);
    heading(ui, l("Align Shapes", "Alinear formas"));
    item(ui, app, "autoAlign", l("Auto Align", "Alineación automática"), k('u', 'a'), "arrange.autoAlign", json!({}));
    line(ui);
    for (icon, en, es, key, how) in [
        ("shapesLeft", "Align Left", "Alinear a la izquierda", k('l', 'z'), "left"),
        ("shapesCenter", "Align Center", "Alinear verticalmente", k('c', 'l'), "center"),
        ("shapesRight", "Align Right", "Alinear a la derecha", k('r', 'd'), "right"),
        ("", "", "", ' ', ""),
        ("shapesTop", "Align Top", "Alinear en la parte superior", k('t', 's'), "top"),
        ("shapesMiddle", "Align Middle", "Alinear horizontalmente", 'm', "middle"),
        ("shapesBottom", "Align Bottom", "Alinear en la parte inferior", k('b', 'f'), "bottom"),
    ] {
        if how.is_empty() {
            line(ui);
        } else {
            item(ui, app, icon, l(en, es), key, "arrange.align", json!({"how": how}));
        }
    }
}

pub(crate) fn position(ui: &mut Ui, app: &mut VisioApp) {
    tight(ui);
    heading(ui, l("Space Shapes", "Espaciar formas"));
    item(ui, app, "autoSpace", l("Auto Space", "Espaciado automático"), k('u', 'p'), "arrange.autoSpace", json!({}));
    let both = l("Auto Align & Space", "Alineación y espaciado automáticos");
    item(ui, app, "autoAlign", both, k('a', 's'), "arrange.autoSpace", json!({"align": true}));
    item(ui, app, "", l("Spacing Options…", "Opciones de espaciado…"), k('s', 'o'), "ui.spacing", json!({}));
    line(ui);
    let (across, down) = (l("Distribute Horizontally", "Distribuir horizontalmente"), l("Distribute Vertically", "Distribuir verticalmente"));
    item(ui, app, "distributeH", across, 'h', "arrange.distribute", json!({"axis": "horizontal"}));
    item(ui, app, "distributeV", down, 'v', "arrange.distribute", json!({"axis": "vertical"}));
    item(ui, app, "", l("More Distribute Options…", "Más opciones de distribución…"), 'm', "ui.distribute", json!({}));
    line(ui);
    let off = l("Move off Page Breaks", "Quitar de saltos de página");
    item(ui, app, "offBreaks", off, k('b', 'q'), "arrange.offPageBreaks", json!({}));
    let on = app.session.page().is_some_and(|p| p.avoid_breaks);
    toggle(ui, app, on, l("Avoid Page Breaks", "Evitar saltos de página"), k('k', 'e'), "arrange.avoidPageBreaks", json!({"value": !on}));
    heading(ui, l("Orient Shapes", "Orientar formas"));
    sub(ui, app, "", l("Rotate Shapes", "Girar formas"), k('r', 'g'), |ui, app| {
        tight(ui);
        item(ui, app, "turnCw", l("Rotate Right 90°", "Girar 90° a la derecha"), k('r', 'd'), "shape.rotate", json!({"degrees": -90, "by": true}));
        item(ui, app, "turnCcw", l("Rotate Left 90°", "Girar 90° a la izquierda"), k('l', 'i'), "shape.rotate", json!({"degrees": 90, "by": true}));
        item(ui, app, "flipV", l("Flip Vertical", "Voltear verticalmente"), 'v', "shape.flip", json!({"axis": "vertical"}));
        item(ui, app, "flipH", l("Flip Horizontal", "Voltear horizontalmente"), 'h', "shape.flip", json!({"axis": "horizontal"}));
    });
    sub(ui, app, "", l("Rotate Diagram", "Girar diagrama"), k('d', 'i'), |ui, app| {
        tight(ui);
        for (icon, en, es, key, how) in [
            ("turnCw", "Rotate Right 90°", "Girar 90° a la derecha", k('r', 'd'), "right"),
            ("turnCcw", "Rotate Left 90°", "Girar 90° a la izquierda", k('l', 'i'), "left"),
            ("flipV", "Flip Vertical", "Voltear verticalmente", 'v', "vertical"),
            ("flipH", "Flip Horizontal", "Voltear horizontalmente", 'h', "horizontal"),
        ] {
            item(ui, app, icon, l(en, es), key, "arrange.rotateDiagram", json!({"how": how}));
        }
    });
    line(ui);
    item(ui, app, "paneSize", l("Size & Position…", "Tamaño y posición…"), k('z', 't'), "ui.pane", json!({"pane": "shape"}));
}

pub(crate) fn order_menu(ui: &mut Ui, app: &mut VisioApp) {
    tight(ui);
    to_front(ui, app);
    line(ui);
    to_back(ui, app);
}

pub(crate) fn to_front(ui: &mut Ui, app: &mut VisioApp) {
    tight(ui);
    item(ui, app, "bringForward", l("Bring to Front", "Traer al frente"), k('f', 't'), "arrange.bringToFront", json!({}));
    item(ui, app, "", l("Bring Forward", "Traer adelante"), k('b', 'd'), "arrange.bringForward", json!({}));
}

pub(crate) fn to_back(ui: &mut Ui, app: &mut VisioApp) {
    tight(ui);
    item(ui, app, "sendBackward", l("Send to Back", "Enviar al fondo"), k('k', 'f'), "arrange.sendToBack", json!({}));
    item(ui, app, "", l("Send Backward", "Enviar atrás"), k('s', 'v'), "arrange.sendBackward", json!({}));
}

pub(crate) fn group_menu(ui: &mut Ui, app: &mut VisioApp) {
    tight(ui);
    item(ui, app, "group", l("Group", "Agrupar"), k('g', 'p'), "arrange.group", json!({}));
    item(ui, app, "ungroup", l("Ungroup", "Desagrupar"), k('u', 'e'), "arrange.ungroup", json!({}));
    line(ui);
    item(ui, app, "", l("Add to Group", "Agregar al grupo"), k('a', 'g'), "arrange.addToGroup", json!({}));
    item(ui, app, "", l("Remove from Group", "Quitar del grupo"), k('r', 'q'), "arrange.removeFromGroup", json!({}));
    item(ui, app, "", l("Convert to Group", "Convertir en grupo"), 'c', "arrange.toGroup", json!({}));
}

/// The shapes of the open gallery, to change the selected one for.
pub(crate) fn other_shapes(ui: &mut Ui, app: &mut VisioApp) {
    const CELL: f32 = 47.0;
    const COLUMNS: usize = 8;
    let t = Tokens::get(ui.ctx());
    let stencil = app.ui.stencil.clone();
    let es = language() == "es";
    let mut list: Vec<(String, String)> = app
        .session
        .doc
        .masters
        .values()
        .filter(|m| m.stencil == stencil && !m.shape.kind.is_one_d())
        .map(|m| (m.id.clone(), if es { m.name_es.clone() } else { m.name.clone() }))
        .collect();
    list.sort_by_key(|m| visiocraft_engine::doc::stencils::place(&m.0));
    crate::panes::build_thumbs(app, ui.ctx());
    ui.set_width(CELL * COLUMNS as f32 + 12.0);
    let name = crate::panes::stencil_name(&stencil);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
    ui.painter().text(pos2(r.max.x - 10.0, r.center().y), Align2::RIGHT_CENTER, name, regular(12.5), t.text);
    ui.painter().hline(r.x_range(), r.max.y - 1.0, Stroke::new(1.0, t.border));
    ui.add_space(3.0);
    ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
    let room = (ui.ctx().content_rect().height() - 230.0).clamp(120.0, 430.0);
    let mut chosen = None;
    egui::ScrollArea::vertical().max_height(room).show(ui, |ui| {
        for line in list.chunks(COLUMNS) {
            ui.horizontal(|ui| {
                for (id, name) in line {
                    let (r, resp) = ui.allocate_exact_size(vec2(CELL, CELL), Sense::click());
                    if resp.hovered() {
                        ui.painter().rect_filled(r.shrink(1.0), CornerRadius::same(4), t.hover);
                    }
                    if let Some(tex) = crate::panes::thumb(app, id) {
                        let to = Rect::from_center_size(r.center(), vec2(42.0, 42.0 * tex.aspect_ratio().recip()));
                        ui.painter().image(tex.id(), to, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                    }
                    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
                    #[cfg(test)]
                    crate::widgets::ROWS.with(|v| v.borrow_mut().push((name.clone(), r)));
                    if resp.on_hover_text(name).clicked() {
                        chosen = Some(id.clone());
                    }
                }
            });
        }
    });
    if let Some(id) = chosen {
        let _ = app.run("shape.change", json!({"master": id}));
        ui.close();
    }
}

// ---------------------------------------------------------------------------------------------
// Styles

/// One style of the gallery; true when clicked.
fn style(ui: &mut Ui, look: &styles::Look, name: &str, on: bool) -> bool {
    let t = Tokens::get(ui.ctx());
    let (r, resp) = ui.allocate_exact_size(vec2(46.0, 40.0), Sense::click());
    bg(ui, r, &resp, on, &t);
    let box_ = Rect::from_center_size(r.center(), vec2(32.0, 30.0));
    let (from, line) = (color32(&look.fill), color32(&look.line));
    let to = look.fill_to.as_deref().map_or(from, color32);
    let p = ui.painter();
    // Its paper: the styles are for a white page.
    p.rect_filled(box_, 5.0, Color32::WHITE);
    p.rect_filled(box_, 5.0, from);
    if to != from {
        // The corners keep the first and the last colour.
        let body = box_.shrink2(vec2(0.0, 4.0));
        p.rect_filled(Rect::from_min_max(pos2(box_.min.x, body.max.y - 6.0), box_.max), CornerRadius { nw: 0, ne: 0, sw: 5, se: 5 }, to);
        let mut mesh = egui::Mesh::default();
        for (at, c) in [(body.left_top(), from), (body.right_top(), from), (body.right_bottom(), to), (body.left_bottom(), to)] {
            mesh.colored_vertex(at, c);
        }
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        p.add(mesh);
    }
    p.rect_stroke(box_, 5.0, Stroke::new(1.0, line), egui::StrokeKind::Inside);
    let lum = 0.3 * f32::from(from.r()) + 0.59 * f32::from(from.g()) + 0.11 * f32::from(from.b());
    let ink = look.text.as_deref().map_or(if lum < 140.0 { Color32::WHITE } else { Color32::from_rgb(27, 31, 36) }, color32);
    p.text(box_.center(), Align2::CENTER_CENTER, "Abc", regular(11.0), ink);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, name));
    #[cfg(test)]
    crate::widgets::ROWS.with(|v| v.borrow_mut().push((name.to_string(), r)));
    resp.on_hover_text(name).clicked()
}

pub(crate) fn quick_styles(ui: &mut Ui, app: &mut VisioApp) {
    ui.set_width(46.0 * 7.0 + 12.0);
    tight(ui);
    ui.spacing_mut().item_spacing.x = 0.0;
    let theme = app.session.doc.theme.clone();
    let id = app.selected();
    let now = id.and_then(|i| {
        let s = app.session.shape(i)?;
        let at = |n: &str| app.session.num(i, n).clamp(0.0, 9.0) as u32;
        s.cells.contains_key(styles::ROW).then(|| (at(styles::ROW), at(styles::COLUMN)))
    });
    let mut run: Option<Value> = None;
    heading(ui, l("Variant Styles", "Estilos de variante"));
    ui.horizontal(|ui| {
        for v in 0..4 {
            let name = format!("{} {}", l("Variant", "Variante"), v + 1);
            if style(ui, &styles::look(&theme, 0, v), &name, now == Some((0, v))) {
                run = Some(json!({"variant": v}));
            }
        }
    });
    heading(ui, l("Theme Styles", "Estilos de temas"));
    let rows = [
        l("Only text", "Solo texto"),
        l("Outline", "Contorno"),
        l("Light outline", "Contorno con tinte"),
        l("Soft", "Suave"),
        l("Solid", "Sólido"),
        l("Intense", "Intenso"),
        l("Shaded", "Degradado"),
    ];
    let room = (ui.ctx().content_rect().height() - 330.0).clamp(90.0, 300.0);
    egui::ScrollArea::vertical().max_height(room).show(ui, |ui| {
        for (row, name) in (1..).zip(rows) {
            ui.horizontal(|ui| {
                for column in 1..=7 {
                    let name = format!("{name} {column}");
                    if style(ui, &styles::look(&theme, row, column), &name, now == Some((row, column))) {
                        run = Some(json!({"accent": column, "row": row}));
                    }
                }
            });
        }
    });
    if let Some(p) = run {
        let _ = app.run("format.quickStyle", p);
        ui.close();
    }
    line(ui);
    let on = id.is_none_or(|i| !styles::locked(&app.session, i));
    toggle(ui, app, on, l("Allow Themes", "Permitir temas"), k('t', 'a'), "format.allowThemes", json!({"value": !on}));
    item(ui, app, "", l("Remove Theme", "Quitar tema"), k('r', 'm'), "format.removeTheme", json!({}));
}

pub(crate) fn fill(ui: &mut Ui, app: &mut VisioApp) {
    color_grid(ui, app, "format.fill", "color");
    line(ui);
    item(ui, app, "paneFill", l("Fill Options…", "Opciones de relleno…"), 'o', "ui.format", json!({"tab": 0, "section": "Fill"}));
}

pub(crate) fn font_color(ui: &mut Ui, app: &mut VisioApp) {
    color_grid(ui, app, "format.font", "color");
}

/// The line's menu: colour, weight, dashes and arrows.
pub(crate) fn outline(ui: &mut Ui, app: &mut VisioApp) {
    color_grid(ui, app, "format.line", "color");
    line(ui);
    let options = |ui: &mut Ui, app: &mut VisioApp| {
        line(ui);
        item(ui, app, "", l("More Lines…", "Más líneas…"), 'm', "ui.format", json!({"tab": 0, "section": "Lines"}));
    };
    let id = app.selected();
    let num = |app: &VisioApp, cell: &str| id.map_or(0.0, |i| app.session.num(i, cell));
    sub(ui, app, "strokeWeight", l("Weight", "Grosor"), k('w', 's'), |ui, app| {
        tight(ui);
        let now = num(app, "LineWeight") * 72.0;
        for w in [0.25, 0.5, 0.75, 1.0, 1.5, 2.25, 3.0, 4.5, 6.0] {
            let name = format!("{w} pt").replace('.', if language() == "es" { "," } else { "." });
            if format::drawn_row(ui, &name, (now - w).abs() < 0.01, |p, r, c| {
                p.hline(r.x_range(), r.center().y, Stroke::new((w as f32 * 1.33).max(0.5), c));
            }) {
                let _ = app.run("format.line", json!({"weight": w}));
            }
        }
        options(ui, app);
    });
    sub(ui, app, "dashes", l("Dashes", "Guiones"), k('d', 'g'), |ui, app| {
        tight(ui);
        let now = num(app, "LinePattern").round() as u32;
        for (p, en, es) in [
            (1, "Solid", "Continua"),
            (2, "Dashed", "Guiones"),
            (3, "Dotted", "Puntos"),
            (4, "Dash-dot", "Guion y punto"),
            (5, "Dash-dot-dot", "Guion y dos puntos"),
            (9, "Short dashes", "Guiones cortos"),
            (16, "Long dashes", "Guiones largos"),
        ] {
            if format::drawn_row(ui, l(en, es), now == p, |q, r, c| format::dash_sample(q, r, c, p)) {
                let _ = app.run("format.line", json!({"pattern": p}));
            }
        }
        options(ui, app);
    });
    sub(ui, app, "arrowEnd", l("Arrows", "Flechas"), k('a', 'e'), |ui, app| {
        tight(ui);
        arrows(ui, app);
        options(ui, app);
    });
    line(ui);
    item(ui, app, "paneLine", l("Line Options…", "Opciones de línea…"), 'o', "ui.format", json!({"tab": 0, "section": "Lines"}));
}

/// The heads of a line, drawn.
pub(crate) fn arrows(ui: &mut Ui, app: &mut VisioApp) {
    let at = |app: &VisioApp, c: &str| app.selected().map_or(0.0, |i| app.session.num(i, c)).round() as u32;
    let now = (at(app, "BeginArrow"), at(app, "EndArrow"));
    for (n, b, e) in
        [("None", 0, 0), ("End", 0, 1), ("Beginning", 1, 0), ("Both", 1, 1), ("Open arrow", 0, 2), ("Hollow", 0, 3), ("One to many", 10, 11)]
    {
        let on = crate::widgets::enabled(app, "connector.arrows");
        ui.add_enabled_ui(on, |ui| {
            if format::drawn_row(ui, tl(n), on && now == (b, e), |p, r, c| {
                p.hline(r.x_range(), r.center().y, Stroke::new(1.5, c));
                for (kind, begin) in [(b, true), (e, false)] {
                    if kind > 0 {
                        format::arrow_sample(p, r, c, kind, begin);
                    }
                }
            }) {
                let _ = app.run("connector.arrows", json!({"begin": b, "end": e}));
            }
        });
    }
}

/// Shadow, reflection, glow, soft edges, bevel and 3-D rotation, each with its gallery.
pub(crate) fn effects(ui: &mut Ui, app: &mut VisioApp) {
    tight(ui);
    for (i, e) in format::EFFECTS.iter().enumerate() {
        effect(ui, app, i, e);
    }
    line(ui);
    sub(ui, app, "roundCorner", l("Corners", "Esquinas"), k('c', 'q'), |ui, app| {
        tight(ui);
        item(ui, app, "roundCorner", l("Rounded corners", "Esquinas redondeadas"), 'r', "format.line", json!({"rounding": 0.0625}));
        item(ui, app, "", l("Square corners", "Esquinas rectas"), k('s', 'c'), "format.line", json!({"rounding": 0.0}));
    });
    sub(ui, app, "", l("Transparency", "Transparencia"), 't', |ui, app| {
        tight(ui);
        for pct in [0, 25, 50, 75] {
            mi(ui, app, &format!("{pct} %"), "ui.transparency", json!({"value": f64::from(pct) / 100.0}));
        }
    });
}

/// A tall row: a sample of the effect, its name and the arrow of its gallery.
fn effect(ui: &mut Ui, app: &mut VisioApp, i: usize, e: &format::Effect) {
    use egui::containers::menu::{MenuState, SubMenu};
    let t = Tokens::get(ui.ctx());
    let sample = format::effect_sample(app, ui.ctx(), i);
    let (r, resp) = ui.allocate_exact_size(vec2(182.0f32.max(ui.available_width()), 46.0), Sense::click());
    let open = MenuState::from_ui(ui, |s, _| s.open_item == Some(SubMenu::id_from_widget_id(resp.id)));
    if resp.hovered() || open {
        ui.painter().rect_filled(r, CornerRadius::same(4), t.hover);
    }
    format::paint_effect(ui, Rect::from_center_size(pos2(r.min.x + 26.0, r.center().y), vec2(40.0, 38.0)), sample.as_ref());
    let (label, key) = (l(e.name.0, e.name.1), k(e.key.0, e.key.1));
    crate::widgets::access_text(ui, pos2(r.min.x + 52.0, r.center().y), label, key, title(ui.ctx(), 13.0), t.text);
    crate::icons::paint(ui.painter(), Rect::from_center_size(pos2(r.max.x - 13.0, r.center().y), vec2(11.0, 11.0)), "chevronRight", t.icon, t.icon);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    #[cfg(test)]
    crate::widgets::ROWS.with(|v| v.borrow_mut().push((label.to_string(), r)));
    if crate::widgets::access_typed(ui, key) {
        let id = SubMenu::id_from_widget_id(resp.id);
        MenuState::mark_shown(ui.ctx(), id);
        MenuState::from_ui(ui, |state, _| state.open_item = Some(id));
    }
    let width = format::shelf_width(e.columns);
    crate::widgets::dropdown(ui, &resp, width, |ui| {
        ui.set_width(width);
        tight(ui);
        let list = format::shelves(app, i);
        let now = format::current(app, i, &list);
        format::shelf_menu(ui, app, &list, e.columns, now);
        line(ui);
        let options = l(e.options.0, e.options.1);
        item(ui, app, "paneEffects", options, 'o', "ui.format", json!({"tab": 1, "section": e.section}));
    });
}

pub(crate) fn text_boxes(ui: &mut Ui, app: &mut VisioApp) {
    tight(ui);
    item(ui, app, "textBox", tl("Horizontal Text Box"), 'h', "insert.text", json!({}));
    item(ui, app, "rotateText", tl("Vertical Text Box"), 'v', "ui.verticalText", json!({}));
    item(ui, app, "textTool", tl("Draw a Text Box"), 'd', "ui.tool", json!({"tool": "text"}));
}

pub(crate) fn text_alignment(ui: &mut Ui, app: &mut VisioApp) {
    use crate::widgets::mi_icon;
    tight(ui);
    for (icon, tip, how) in [
        ("alignLeft", "Align left", "left"),
        ("alignCenter", "Center", "center"),
        ("alignRight", "Align right", "right"),
        ("justify", "Justify", "justify"),
    ] {
        mi_icon(ui, app, icon, tip, "format.font", json!({"align": how}));
    }
    line(ui);
    for (icon, tip, how) in [("valignTop", "Top", "top"), ("valignMiddle", "Middle", "middle"), ("valignBottom", "Bottom", "bottom")] {
        mi_icon(ui, app, icon, tip, "format.font", json!({"valign": how}));
    }
}

// ---------------------------------------------------------------------------------------------
// Fonts

/// Pixels to a point of the names' pictures.
const SHARP: f32 = 2.0;
const NAME_H: f32 = 28.0;

/// The names of the fonts drawn in their own letters, and when the list was last shown.
#[derive(Default)]
pub(crate) struct FontList {
    drawn: std::collections::HashMap<String, Option<TextureHandle>>,
    seen: u64,
}

impl FontList {
    pub fn reset_textures(&mut self) {
        self.drawn.clear();
    }
}

/// White, to be tinted; `None` for the fonts of symbols, whose names could not be read.
fn draw_name(ctx: &egui::Context, family: &str) -> Option<TextureHandle> {
    use visiocraft_engine::doc::ShapeId;
    use visiocraft_engine::doc::kurbo::{Point, Shape as _};
    use visiocraft_render::{Item, Paint, Scene, View, rasterize};
    let size = 15.0;
    let path = visiocraft_text::fonts::sample(family, size)?;
    let b = path.bounding_box();
    if !b.is_finite() || b.width() <= 0.0 {
        return None;
    }
    let scale = f64::from(SHARP);
    let mut scene = Scene { background: Paint::WHITE.with_alpha(0.0), ..Scene::default() };
    scene.push(Item::Path { shape: ShapeId(0), path, fill: Some(Paint::WHITE), stroke: None });
    // The baseline is in the same place in every row, unless the letters are very tall.
    let top = b.y1.clamp(19.0, 24.0);
    let v = View {
        origin: Point::new(b.x0.min(0.0), top),
        scale,
        width: ((b.x1 - b.x0.min(0.0) + 1.0) * scale).clamp(1.0, 640.0) as u32,
        height: (f64::from(NAME_H) * scale) as u32,
    };
    let pm = rasterize(&scene, &v, None)?;
    let img = egui::ColorImage::from_rgba_premultiplied([pm.width() as usize, pm.height() as usize], pm.data());
    Some(ctx.load_texture(format!("font-{family}"), img, egui::TextureOptions::LINEAR))
}

/// The families of the computer, each in its own letters, with a box to find one.
pub(crate) fn families(ui: &mut Ui, app: &mut VisioApp, now: &str) {
    let t = Tokens::get(ui.ctx());
    ui.set_width(316.0);
    let pass = ui.ctx().cumulative_pass_nr();
    let opened = app.panes.fonts.seen + 1 < pass;
    app.panes.fonts.seen = pass;
    let hint = l("Find a font", "Buscar una fuente");
    let search = ui.add(egui::TextEdit::singleline(&mut app.ui.font_search).hint_text(hint).desired_width(f32::INFINITY));
    if opened {
        app.ui.font_search.clear();
        search.request_focus();
    }
    let q = app.ui.font_search.to_lowercase();
    let list: Vec<String> = visiocraft_text::fonts::families().into_iter().filter(|f| q.is_empty() || f.to_lowercase().contains(&q)).collect();
    let mut chosen = None;
    if search.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !q.is_empty() {
        chosen = list.first().cloned();
    }
    ui.spacing_mut().item_spacing.y = 0.0;
    let room = (ui.ctx().content_rect().height() - 200.0).clamp(120.0, 560.0);
    let mut area = egui::ScrollArea::vertical().max_height(room).auto_shrink([false, true]);
    if opened && let Some(i) = list.iter().position(|f| f.eq_ignore_ascii_case(now)) {
        area = area.vertical_scroll_offset((i as f32 * NAME_H - room / 2.0).max(0.0));
    }
    let mut left = 6;
    area.show_rows(ui, NAME_H, list.len(), |ui, range| {
        for f in list.get(range).unwrap_or_default() {
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), NAME_H), Sense::click());
            if f.eq_ignore_ascii_case(now) {
                ui.painter().rect_filled(r, 0.0, t.pressed);
            } else if resp.hovered() {
                ui.painter().rect_filled(r, 0.0, t.hover);
            }
            let fonts = &mut app.panes.fonts.drawn;
            if !fonts.contains_key(f) {
                if left == 0 {
                    ui.ctx().request_repaint();
                } else {
                    left -= 1;
                    if fonts.len() > 300 {
                        fonts.clear();
                    }
                    let tex = draw_name(ui.ctx(), f);
                    fonts.insert(f.clone(), tex);
                }
            }
            match fonts.get(f) {
                Some(Some(tex)) => {
                    let to = Rect::from_min_size(r.min + vec2(10.0, 0.0), tex.size_vec2() / SHARP);
                    ui.painter_at(r).image(tex.id(), to, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), t.text);
                }
                Some(None) => {
                    ui.painter().text(pos2(r.min.x + 10.0, r.center().y), Align2::LEFT_CENTER, f, regular(13.0), t.text);
                }
                None => {}
            }
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, f));
            #[cfg(test)]
            crate::widgets::ROWS.with(|v| v.borrow_mut().push((f.clone(), r)));
            if resp.on_hover_text(f).clicked() {
                chosen = Some(f.clone());
            }
        }
    });
    if let Some(f) = chosen {
        app.ui.font_search.clear();
        let _ = app.run("format.font", json!({"font": f}));
        ui.close();
    }
}

/// Opens the Format Shape pane where the menu says.
pub(crate) fn open_format(app: &mut VisioApp, p: &Value) {
    app.ui.pane = Some(Pane::Format);
    if let Some(tab) = p.get("tab").and_then(Value::as_u64) {
        app.panes.format.tab = tab.min(2) as usize;
    }
    if let Some(name) = p.get("section").and_then(Value::as_str) {
        format::open_section(app, name);
    }
}

/// The row that opens the palette's chooser of any colour.
pub(crate) fn more_colors(ui: &mut Ui) -> bool {
    access_row(ui, "colorWheel", l("More Colors…", "Más colores…"), 'm', true, false).1
}
