//! The ribbon: WordCraft's tab strip and ribbon panel (see ORIGIN.md) with VisioCraft's tabs and
//! groups. Every control runs a command by id, so what the ribbon does, the CLI, MCP and the
//! assistant can do too.

use egui::{Align2, Color32, Rect, Sense, Stroke, Ui, pos2, vec2};
use serde_json::json;

use crate::i18n::{l, tl};
use crate::theme::{Tokens, medium};
use crate::widgets::{CONTENT_H, LABEL_H, small, split};
use crate::{Pane, VisioApp, icons, menus};

/// The ribbon tabs (File opens the backstage). The last, the pen's, shows only while it is used.
pub const TABS: &[&str] = &["File", "Home", "Insert", "Design", "Data", "Process", "Review", "View", "Developer", "Board", "Help", "Draw"];

/// More swatches, over the chooser of any colour (our own palette).
pub const PALETTE: &[&str] = &[
    "#FFFFFF", "#F2F2F2", "#BFBFBF", "#7F7F7F", "#262626", "#000000", "#DCE8F7", "#9FC3EA", "#2F5D8A", "#184858", "#E3F1E5", "#A7D5B0", "#3C8D5A",
    "#21502F", "#FDE7DF", "#F4B49F", "#C0662B", "#7A3B12", "#F1E4F7", "#C9A6DB", "#8A4FA3", "#4E2A60", "#FFF5CC", "#FFE98A", "#B8A11F", "#E64B3C",
];

/// Sticky-note colours.
pub const STICKY: &[&str] = &["#FFE98A", "#BDE7C6", "#BFD9F7", "#F8C9D4", "#E2D4F5", "#FFD1A6", "#FFFFFF"];

pub fn color32(hex: &str) -> Color32 {
    let h = hex.trim_start_matches('#');
    let p = |i: usize| u8::from_str_radix(h.get(i..i + 2).unwrap_or("00"), 16).unwrap_or(0);
    Color32::from_rgb(p(0), p(2), p(4))
}

/// Height of the row of tabs, and the ribbon card's margins and height.
pub(crate) const TABS_H: f32 = 32.0;
const CARD_H: f32 = CONTENT_H + LABEL_H + 8.0;

/// The rows of a colour menu besides its swatches.
#[derive(Default)]
pub(crate) struct Extra<'a> {
    /// "Use default": the colour the shape would have.
    pub default: Option<String>,
    /// The name of having none.
    pub none: Option<&'a str>,
}

/// The colour menu of a command; choosing one runs `id` with `{key: colour}`.
pub(crate) fn color_grid(ui: &mut Ui, app: &mut VisioApp, id: &str, key: &str) {
    let theme = &app.session.doc.theme;
    let extra = match id {
        "format.fill" => Extra { default: Some(theme.fill.clone()), none: Some(l("No Fill", "Sin relleno")) },
        "format.line" => Extra { default: Some(theme.line.clone()), none: Some(l("No Line", "Sin línea")) },
        "format.font" => Extra { default: Some(theme.text.clone()), none: None },
        _ => Extra::default(),
    };
    ui.data_mut(|d| d.remove_temp::<String>(pointed()));
    let chosen = color_choice(ui, app, (id, key), extra);
    if let Some(c) = ui.data(|d| d.get_temp::<String>(pointed())).filter(|_| app.ui.prefs.settings.live_preview && !app.session.selection.is_empty())
    {
        app.ui.preview = Some((id.to_string(), json!({ key: c })));
    }
    let Some(c) = chosen else { return };
    let _ = app.run(id, json!({ key: c }));
    if !c.starts_with('#') {
        return;
    }
    // The button beside the menu keeps the last colour chosen.
    match id {
        "format.fill" => app.ui.fill_color = c,
        "format.line" => app.ui.line_color = c,
        "format.font" => app.ui.font_color = c,
        _ => {}
    }
}

/// Side of a swatch, and the room each takes.
const SWATCH: f32 = 17.0;
const PITCH: f32 = 22.0;

/// A colour and four or five shades of it: darker those of a pale one, lighter those of a dark one.
fn shades(c: &str) -> [String; 5] {
    let rgb = color32(c);
    let light = 0.3 * f32::from(rgb.r()) + 0.59 * f32::from(rgb.g()) + 0.11 * f32::from(rgb.b());
    let (white, black) = ("#FFFFFF", "#000000");
    let steps = if light > 215.0 {
        [(black, 0.05), (black, 0.15), (black, 0.27), (black, 0.42), (black, 0.6)]
    } else if light < 40.0 {
        [(white, 0.6), (white, 0.45), (white, 0.32), (white, 0.2), (white, 0.1)]
    } else {
        [(white, 0.8), (white, 0.6), (white, 0.4), (black, 0.25), (black, 0.5)]
    };
    steps.map(|(to, t)| visiocraft_engine::doc::mix(c, to, t))
}

/// Colours that don't change with the theme, around the wheel.
const STANDARD: [&str; 10] = ["#A61C2E", "#E23B2E", "#F2911E", "#F6DE3A", "#93C83E", "#2E9E50", "#2BB3C0", "#2F6FD0", "#1B2F6B", "#7A3FA8"];

/// The colour under the pointer in a palette.
fn pointed() -> egui::Id {
    egui::Id::unique("palette-pointed")
}

fn swatch(ui: &Ui, r: Rect, c: &str, salt: egui::Id, on: bool) -> bool {
    let resp = ui.interact(r, salt.with((c, r.min.x as i32, r.min.y as i32)), Sense::click());
    let t = Tokens::get(ui.ctx());
    if resp.hovered() {
        ui.data_mut(|d| d.insert_temp(pointed(), c.to_string()));
    }
    ui.painter().rect_filled(r, 1.0, color32(c));
    let edge = if on || resp.hovered() { Stroke::new(2.0, t.accent) } else { Stroke::new(1.0, Color32::from_gray(165)) };
    ui.painter().rect_stroke(r, 1.0, edge, if on || resp.hovered() { egui::StrokeKind::Outside } else { egui::StrokeKind::Inside });
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, c));
    #[cfg(test)]
    crate::widgets::ROWS.with(|v| v.borrow_mut().push((format!("swatch {c}"), r)));
    resp.on_hover_text(c).clicked()
}

/// A row of swatches; returns the one chosen.
fn swatches(ui: &mut Ui, salt: egui::Id, colors: &[String], now: &str) -> Option<String> {
    let (r, _) = ui.allocate_exact_size(vec2(PITCH * 10.0 + 10.0, PITCH), Sense::hover());
    let at = |i: usize| Rect::from_min_size(r.min + vec2(8.0 + PITCH * i as f32, 3.0), vec2(SWATCH, SWATCH));
    // Every swatch is drawn, also after the one that was clicked.
    let mut chosen = None;
    for (i, c) in colors.iter().enumerate() {
        if swatch(ui, at(i), c, salt, c.eq_ignore_ascii_case(now)) {
            chosen = Some(c.clone());
        }
    }
    chosen
}

/// The colours of the theme with their shades, those of its variants, the standard ones, those
/// already in the drawing and any other; returns the chosen one and closes the menu.
pub(crate) fn color_choice(ui: &mut Ui, app: &mut VisioApp, id: impl std::hash::Hash + std::fmt::Debug, extra: Extra) -> Option<String> {
    use crate::menus::heading;
    let id = egui::Id::unique(id);
    let theme = app.session.doc.theme.clone();
    let mut chosen: Option<String> = None;
    ui.set_width(PITCH * 10.0 + 12.0);
    ui.spacing_mut().item_spacing.y = 0.0;
    let en = crate::i18n::language() == "en";
    if let Some(c) = &extra.default {
        let t = Tokens::get(ui.ctx());
        let top = ui.cursor().min;
        let back = ui.painter().add(egui::Shape::Noop);
        let (resp, picked) = crate::widgets::access_row(ui, "", l("Use Default", "Utilizar predeterminado"), if en { 'd' } else { 'u' }, true, false);
        if !resp.hovered() {
            ui.painter().set(back, egui::Shape::rect_filled(resp.rect, 4.0, t.hover));
        }
        let b = Rect::from_center_size(top + vec2(19.0, 13.5), vec2(17.0, 17.0));
        ui.painter().rect(b, 0.0, color32(c), Stroke::new(1.0, t.edge), egui::StrokeKind::Inside);
        if picked {
            chosen = Some("default".into());
        }
    }
    let base = visiocraft_engine::doc::themes().into_iter().find(|x| x.name == theme.name).unwrap_or_else(|| theme.clone());
    let mut row = |ui: &mut Ui, colors: &[String]| {
        if let Some(c) = swatches(ui, id, colors, "") {
            chosen = Some(c);
        }
    };
    let columns: Vec<String> = ["#FFFFFF".to_string(), "#000000".to_string(), theme.fill.clone()].into_iter().chain(theme.palette()).collect();
    heading(ui, l("Theme Colors", "Colores del tema"));
    row(ui, &columns);
    ui.add_space(5.0);
    let deep: Vec<[String; 5]> = columns.iter().map(|c| shades(c)).collect();
    for k in 0..5 {
        let line: Vec<String> = deep.iter().filter_map(|c| c.get(k).cloned()).collect();
        row(ui, &line);
    }
    ui.add_space(3.0);
    heading(ui, l("Variant Colors", "Colores de variante"));
    let mut variant: Vec<String> = Vec::new();
    let looks = (0..4).map(|n| base.variant(n)).collect::<Vec<_>>();
    for c in
        looks.iter().flat_map(|v| [v.fill.clone(), v.line.clone()]).chain(base.accent.iter().map(|a| visiocraft_engine::doc::mix(a, "#FFFFFF", 0.3)))
    {
        if variant.len() < 7 && !variant.contains(&c) {
            variant.push(c);
        }
    }
    row(ui, &variant);
    ui.add_space(3.0);
    heading(ui, l("Standard Colors", "Colores estándar"));
    let standard = STANDARD.map(String::from);
    row(ui, &standard);
    let shown: Vec<&String> = columns.iter().chain(deep.iter().flatten()).chain(&variant).chain(&standard).collect();
    let used: Vec<String> = used_colors(app).into_iter().filter(|c| !shown.contains(&c)).take(10).collect();
    if !used.is_empty() {
        ui.add_space(3.0);
        heading(ui, l("In This Drawing", "En este dibujo"));
        row(ui, &used);
    }
    ui.add_space(3.0);
    crate::widgets::access_line(ui);
    if let Some(name) = extra.none {
        let key = if en { 'n' } else { 's' };
        if crate::widgets::access_row(ui, "noColor", name, key, true, false).1 {
            chosen = Some("none".into());
        }
    }
    // Any other: closed each time the menu opens.
    let pass = ui.ctx().cumulative_pass_nr();
    let (mut open, seen) = ui.data(|d| d.get_temp::<(bool, u64)>(id)).unwrap_or_default();
    open &= seen + 1 >= pass;
    open ^= crate::menus::more_colors(ui);
    ui.data_mut(|d| d.insert_temp(id, (open, pass)));
    if open && let Some(c) = any_color(ui, app, id) {
        chosen = Some(c);
    }
    if chosen.is_some() {
        ui.close();
    }
    chosen
}

/// Our palette, a chooser of any colour and its code.
fn any_color(ui: &mut Ui, app: &mut VisioApp, id: egui::Id) -> Option<String> {
    let mut chosen = None;
    let own: Vec<String> = PALETTE.iter().map(|c| c.to_string()).collect();
    for line in own.chunks(10) {
        if let Some(c) = swatches(ui, id.with("own"), line, "") {
            chosen = Some(c);
        }
    }
    ui.add_space(4.0);
    let code = |c: &str| {
        let h = c.trim().trim_start_matches('#');
        (h.len() == 6 && h.chars().all(|x| x.is_ascii_hexdigit())).then(|| format!("#{}", h.to_uppercase()))
    };
    let mut c = color32(&code(&app.ui.custom_color).unwrap_or_else(|| app.ui.fill_color.clone()));
    if egui::color_picker::color_picker_color32(ui, &mut c, egui::color_picker::Alpha::Opaque) {
        app.ui.custom_color = format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b());
    }
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        let field = ui.add(egui::TextEdit::singleline(&mut app.ui.custom_color).hint_text("#0F6E6A").desired_width(84.0));
        let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if ui.button(l("Apply", "Aplicar")).clicked() || enter {
            // Six digits without the # are a colour too, and so is a name.
            let c = code(&app.ui.custom_color).unwrap_or_else(|| app.ui.custom_color.trim().to_string());
            if !c.is_empty() {
                chosen = Some(c);
            }
        }
    });
    chosen
}

/// The colours set on the page's shapes, each once.
fn used_colors(app: &VisioApp) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let Some(page) = app.session.page() else { return out };
    for s in page.shapes.values().take(2_000) {
        for cell in ["FillForegnd", "LineColor", "Char.Color"] {
            if s.cells.contains_key(cell) {
                let c = app.session.doc.value(s, cell).text();
                if c.len() == 7 && c.starts_with('#') && !out.contains(&c) {
                    out.push(c);
                }
            }
        }
    }
    out
}

/// Size of the small toolbar next to the selection.
pub(crate) const MINI: egui::Vec2 = vec2(366.0, 62.0);

/// The small toolbar next to the selection and over the context menu: two rows of tools and,
/// at the right, the styles.
pub(crate) fn mini_format(ui: &mut Ui, app: &mut VisioApp) {
    use crate::ribbon_tabs as tabs;
    use crate::widgets::{big_menu_small, icon_menu};
    let t = Tokens::get(ui.ctx());
    let column = |ui: &mut Ui, app: &mut VisioApp, rows: [&mut dyn FnMut(&mut Ui, &mut VisioApp); 2]| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 2.0);
            for row in rows {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                    row(ui, app);
                });
            }
        });
    };
    let bar = |ui: &mut Ui| {
        let (r, _) = ui.allocate_exact_size(vec2(9.0, 52.0), Sense::hover());
        ui.painter().line_segment([r.center_top(), r.center_bottom()], Stroke::new(1.0, t.border));
    };
    ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
    column(
        ui,
        app,
        [&mut |ui, app| icon_menu(ui, app, "textBox", "Text\nBox", "", menus::text_boxes), &mut |ui, app| {
            small(ui, app, "connector", None, "Connector", "ui.tool", json!({"tool": "connector"}), false);
        }],
    );
    bar(ui);
    column(
        ui,
        app,
        [
            &mut |ui, app| {
                small(ui, app, "grow", None, "Grow font", "ui.fontStep", json!({"by": 2}), false);
                small(ui, app, "shrink", None, "Shrink font", "ui.fontStep", json!({"by": -2}), false);
                small(ui, app, "bold", None, "Bold", "ui.fontToggle", json!({"what": "bold"}), tabs::letter(app, 1));
                small(ui, app, "italic", None, "Italic", "ui.fontToggle", json!({"what": "italic"}), tabs::letter(app, 2));
                small(ui, app, "painter", None, "Format Painter", "format.painter", json!({}), app.session.painter.is_some());
                icon_menu(ui, app, "changeShape", "Change\nShape", "shape.change", menus::other_shapes);
            },
            &mut |ui, app| {
                icon_menu(ui, app, "textAlign", "Text Alignment", "format.font", menus::text_alignment);
                icon_menu(ui, app, "align", "Align", "", menus::align_menu);
                icon_menu(ui, app, "bringForward", "Order", "arrange.bringToFront", menus::order_menu);
                icon_menu(ui, app, "group", "Group", "", menus::group_menu);
            },
        ],
    );
    bar(ui);
    // Colours and delete were here before the redesign.
    let (fill, line, font) = (app.ui.fill_color.clone(), app.ui.line_color.clone(), app.ui.font_color.clone());
    column(
        ui,
        app,
        [
            &mut |ui, app| {
                split(ui, app, "pageColor", "Fill", "format.fill", json!({"color": fill}), Some(color32(&fill)), menus::fill);
                split(ui, app, "textOutline", "Line", "format.line", json!({"color": line}), Some(color32(&line)), menus::outline);
            },
            &mut |ui, app| {
                split(ui, app, "fontcolor", "Font color", "format.font", json!({"color": font}), Some(color32(&font)), menus::font_color);
                small(ui, app, "delete", None, "Delete", "shape.delete", json!({}), false);
            },
        ],
    );
    bar(ui);
    big_menu_small(ui, app, "styles", tl("Styles"), "menu:Quick Styles", menus::quick_styles);
}

/// The row of tabs, the "what do you want to do" box and, at the right, the panes everyone
/// uses. It shares the ribbon's surface.
fn tab_strip(app: &mut VisioApp, ui: &mut Ui, t: &Tokens) {
    egui::Panel::top("tabs")
        .exact_size(TABS_H)
        .show_separator_line(false)
        .frame(egui::Frame::NONE.fill(t.tab_strip).inner_margin(egui::Margin { left: 4, right: 12, top: 0, bottom: 0 }))
        .show(ui, |ui| {
            // The right side first, so the tabs get only the room left of it.
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing = vec2(2.0, 0.0);
                right_side(app, ui, t);
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.set_clip_rect(ui.max_rect().intersect(ui.clip_rect()));
                    let pen = app.ui.pen_tab || app.ui.tab == "Draw";
                    tab_button(app, ui, t, "File");
                    let shown: Vec<String> = app.ui.prefs.settings.ribbon.tabs.iter().filter(|t| t.on).map(|t| t.id.clone()).collect();
                    for tab in shown {
                        tab_button(app, ui, t, &tab);
                    }
                    if pen {
                        tab_button(app, ui, t, "Draw");
                    }
                    ui.add_space(22.0);
                    let hint = crate::i18n::l("What do you want to do?", "¿Qué desea hacer?");
                    let w = ui.fonts_mut(|f| f.layout_no_wrap(hint.to_string(), medium(12.5), t.text).size().x) + 38.0;
                    if ui.available_width() >= 34.0 {
                        let wide = ui.available_width() >= w;
                        let (r, resp) = ui.allocate_exact_size(vec2(if wide { w } else { 30.0 }, 24.0), Sense::click());
                        if resp.hovered() {
                            ui.painter().rect_filled(r, 4.0, t.hover);
                        }
                        icons::paint(
                            ui.painter(),
                            Rect::from_center_size(pos2(r.min.x + 14.0, r.center().y), vec2(15.0, 15.0)),
                            "search",
                            t.icon,
                            t.accent,
                        );
                        if wide {
                            ui.painter().text(pos2(r.min.x + 28.0, r.center().y), Align2::LEFT_CENTER, hint, medium(12.5), t.text_dim);
                        }
                        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, hint));
                        if crate::widgets::tooltip(app, resp, &format!("{hint} (Alt+Q)"), "ui.search", "").clicked() {
                            let _ = app.run("ui.search", json!({}));
                        }
                    }
                });
            });
        });
}

fn tab_button(app: &mut VisioApp, ui: &mut Ui, t: &Tokens, tab: &str) {
    let shown = app.ui.prefs.settings.ribbon.name(tab);
    let active = app.ui.tab == tab;
    let w = ui.fonts_mut(|f| f.layout_no_wrap(shown.clone(), medium(13.0), t.text).size().x) + 19.0;
    let (r, resp) = ui.allocate_exact_size(vec2(w, TABS_H), Sense::click());
    if resp.hovered() && !active {
        ui.painter().rect_filled(r.shrink2(vec2(0.0, 4.0)), 4.0, t.hover);
    }
    // The open tab in bold; its width does not change, so the strip never moves.
    crate::titlebar::centred(ui.painter(), r, &shown, 13.0, if tab == "Draw" { t.blue } else { t.text }, active);
    if active && !app.ui.ribbon_collapsed {
        let u = Rect::from_center_size(pos2(r.center().x, r.max.y - 2.0), vec2(w - 19.0, 2.5));
        ui.painter().rect_filled(u, 1.0, t.blue);
    }
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, active, &shown));
    if resp.double_clicked() && tab != "File" {
        app.ui.ribbon_collapsed = !app.ui.ribbon_collapsed;
    } else if resp.clicked() {
        let _ = app.run("ui.tab", json!({"tab": tab}));
    }
}

fn right_side(app: &mut VisioApp, ui: &mut Ui, t: &Tokens) {
    use crate::i18n::l;
    let (icon, name) = if app.ui.ribbon_collapsed {
        ("chevronDown", l("Show the ribbon (Ctrl+F1)", "Mostrar la cinta (Ctrl+F1)"))
    } else {
        ("chevronUp", l("Collapse the ribbon (Ctrl+F1)", "Contraer la cinta (Ctrl+F1)"))
    };
    if crate::widgets::icon_button(ui, icon, name, crate::tips::about("ui.collapseRibbon").unwrap_or(""), 24.0, false).clicked() {
        let _ = app.run("ui.collapseRibbon", json!({}));
    }
    ui.add_space(4.0);
    let share = tl("Export").to_string();
    let w = ui.fonts_mut(|f| f.layout_no_wrap(share.clone(), medium(12.0), t.text).size().x) + 36.0;
    let (r, resp) = ui.allocate_exact_size(vec2(w.max(74.0), 24.0), Sense::click());
    ui.painter().rect_filled(r, 4.0, if resp.hovered() { t.accent_text } else { t.accent });
    icons::paint(ui.painter(), Rect::from_center_size(pos2(r.min.x + 14.0, r.center().y), vec2(14.0, 14.0)), "share", t.on_accent, t.on_accent);
    ui.painter().text(pos2(r.min.x + 26.0, r.center().y), Align2::LEFT_CENTER, &share, medium(12.0), t.on_accent);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &share));
    if crate::widgets::tooltip(app, resp, &share, "file.export", "").clicked() {
        app.invoke("file.export");
    }
    ui.add_space(4.0);
    for (icon, pane, id, name) in [("assistant", Pane::Assistant, "assistant", "Assistant"), ("comment", Pane::Comments, "comments", "Comments")] {
        let about = crate::tips::about(&format!("ui.pane:{id}")).unwrap_or("");
        if crate::widgets::icon_button(ui, icon, tl(name), about, 27.0, app.ui.pane == Some(pane)).clicked() {
            let _ = app.run("ui.pane", json!({"pane": id}));
        }
    }
}

/// A chevron over a ribbon edge that is also a button; true on the frame it is clicked.
fn edge_cue(ui: &mut Ui, r: Rect, icon: &str, name: &str, t: &Tokens) -> bool {
    let resp = ui.interact(r, ui.scope_id().with(icon), Sense::click());
    ui.painter().rect_filled(r, 0.0, if resp.hovered() { t.hover } else { t.ribbon });
    icons::paint(ui.painter(), Rect::from_center_size(r.center(), vec2(12.0, 12.0)), icon, t.icon, t.icon);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    resp.on_hover_text(name).clicked()
}

/// Draws the tab strip and the active tab's ribbon.
pub fn show(app: &mut VisioApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    tab_strip(app, ui, &t);
    if app.ui.ribbon_collapsed {
        return;
    }
    egui::Panel::top("ribbon")
        .exact_size(CARD_H + 5.0)
        .show_separator_line(false)
        .frame(egui::Frame::NONE.fill(t.tab_strip).inner_margin(egui::Margin { left: 5, right: 5, top: 0, bottom: 5 }))
        .show(ui, |ui| {
            // A card over the window: rounded, with a soft shadow.
            let card = ui.max_rect();
            let shadow = egui::Shadow { offset: [0, 1], blur: 5, spread: 0, color: Color32::from_black_alpha(if t.dark { 110 } else { 45 }) };
            ui.painter().add(shadow.as_shape(card, 7.0));
            ui.painter().rect_filled(card, 7.0, t.ribbon);
            let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(card.shrink2(vec2(6.0, 4.0))));
            let ui = &mut ui;
            let pending = egui::Id::unique("ribbon-scroll-to");
            let mut area = egui::ScrollArea::horizontal().id_salt(("ribbon", app.ui.tab.clone()));
            if let Some(x) = ui.data_mut(|d| d.remove_temp::<f32>(pending)) {
                area = area.horizontal_scroll_offset(x);
                ui.ctx().request_repaint();
            }
            let out = area.scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing = vec2(2.0, 2.0);
                    crate::ribbon_tabs::draw_tab(app, ui);
                });
            });
            // The bar is hidden: chevrons say that there is more and scroll to it.
            let r = out.inner_rect;
            let overflow = out.content_size.x - r.width();
            let offset = out.state.clamped_offset().x;
            let mut next = None;
            if offset > 1.0
                && edge_cue(
                    ui,
                    Rect::from_min_max(r.min, pos2(r.min.x + 18.0, r.max.y)),
                    "chevronLeft",
                    crate::i18n::l("Scroll left", "Desplazar a la izquierda"),
                    &t,
                )
            {
                next = Some(offset - 220.0);
            }
            if overflow - offset > 1.0
                && edge_cue(
                    ui,
                    Rect::from_min_max(pos2(r.max.x - 18.0, r.min.y), r.max),
                    "chevronRight",
                    crate::i18n::l("Scroll right", "Desplazar a la derecha"),
                    &t,
                )
            {
                next = Some(offset + 220.0);
            }
            if let Some(x) = next {
                ui.data_mut(|d| d.insert_temp(pending, x.clamp(0.0, overflow.max(0.0))));
                ui.ctx().request_repaint();
            }
        });
}
