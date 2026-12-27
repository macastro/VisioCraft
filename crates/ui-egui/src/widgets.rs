//! Ribbon widgets, ported from WordCraft's `widgets/{buttons,groups}.rs` (see ORIGIN.md): large
//! and small buttons, split buttons, menu buttons, groups with a title row and a launcher.
//! Every control runs a command by id; disabled commands grey out and say why.

use egui::{Align2, Color32, CornerRadius, Rect, Response, Sense, Stroke, Ui, pos2, vec2};
use serde_json::Value;

use crate::VisioApp;
use crate::i18n::tl;
use crate::icons;
use crate::theme::{Tokens, regular};

/// Height of the ribbon content area (without group labels).
pub const CONTENT_H: f32 = 75.0;
/// Height of the group title row under the content.
pub const LABEL_H: f32 = 17.0;
/// Height of a row of small controls: three make the content's.
pub const ROW_H: f32 = 25.0;
pub const BIG_ICON_Y: f32 = 20.0;
pub const BIG_LABEL_Y: f32 = 40.0;
pub const LABEL_PITCH: f32 = 15.0;
pub const DROPDOWN: f32 = 10.0;

#[cfg(test)]
thread_local! {
    pub(crate) static GROUPS_SEEN: std::cell::RefCell<Vec<(String, String)>> = const { std::cell::RefCell::new(Vec::new()) };
    /// Buttons and menu rows drawn in this frame, for the test that clicks each one.
    pub(crate) static BUTTONS: std::cell::RefCell<Vec<(String, Rect)>> = const { std::cell::RefCell::new(Vec::new()) };
    pub(crate) static ROWS: std::cell::RefCell<Vec<(String, Rect)>> = const { std::cell::RefCell::new(Vec::new()) };
    /// The page tabs, the list of pages and the button to add one.
    pub(crate) static PAGE_TABS: std::cell::RefCell<Vec<(String, Rect)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Commands that act on the selected shapes: greyed out while there are none. (Only in the
/// window: a command given its `ids` runs without a selection.)
fn needs_selection(id: &str) -> bool {
    // The arrangements of the Position menu work on the whole page too.
    let whole =
        matches!(id, "arrange.autoAlign" | "arrange.autoSpace" | "arrange.offPageBreaks" | "arrange.avoidPageBreaks" | "arrange.rotateDiagram");
    (matches!(id.split('.').next(), Some("format" | "arrange" | "text")) && !whole)
        || matches!(
            id,
            "shape.rotate"
                | "shape.flip"
                | "shape.duplicate"
                | "shape.change"
                | "master.edit"
                | "insert.field"
                | "insert.symbol"
                | "ui.fontStep"
                | "ui.fontToggle"
                | "ui.screenTip"
                | "ui.link"
                | "ui.assignLayer"
                | "edit.pasteLink"
                | "data.link"
                | "process.subprocess"
                | "ink.toText"
                | "ink.toShapes"
        )
}

/// Why a control cannot be used now, in English (see [`crate::messages::shown`]).
fn why_not(app: &VisioApp, id: &str) -> Option<String> {
    if id == "ui.inkClose" && app.ui.ink_open.is_none() {
        return Some("there is no ink shape open".into());
    }
    let ink = |k| k == visiocraft_engine::doc::ShapeKind::Ink;
    if id == "ui.inkToText" && !app.session.page().is_some_and(|p| p.shapes.iter().any(|s| ink(s.1.kind))) {
        return Some("there is no handwriting to convert".into());
    }
    if let Some(why) = wrong_selection(app, id) {
        return Some(why.into());
    }
    let id = if id == "ui.pasteSpecial" { "edit.pasteSpecial" } else { id };
    app.session.why_disabled(id).or_else(|| (needs_selection(id) && app.session.selection.is_empty()).then(|| "select shapes first".to_string()))
}

/// Why what is selected does not do for a command that needs some shapes in particular.
fn wrong_selection(app: &VisioApp, id: &str) -> Option<&'static str> {
    use visiocraft_engine::doc::{Shape, ShapeKind};
    let picked: Vec<&Shape> = app.session.selection.iter().filter_map(|i| app.session.shape(*i)).collect();
    let boxes = picked.iter().filter(|s| !s.kind.is_one_d()).count();
    let group = |s: &&&Shape| s.kind == ShapeKind::Group;
    let (ok, why) = match id {
        "arrange.align" => (boxes >= 2, "select two or more shapes"),
        "arrange.group" => (picked.len() >= 2, "select two or more shapes"),
        "arrange.distribute" | "ui.distribute" => (boxes >= 3, "select three or more shapes"),
        "arrange.ungroup" => (picked.iter().any(|s| group(&s)), "select a group"),
        "arrange.addToGroup" => {
            let outside = picked.iter().filter(|s| s.parent.is_none()).count();
            (outside >= 2 && picked.iter().any(|s| group(&s) && s.parent.is_none()), "select a group and the shapes to add to it")
        }
        "arrange.removeFromGroup" => (picked.iter().any(|s| s.parent.is_some()), "select a shape inside a group"),
        "arrange.toGroup" => (picked.iter().any(|s| s.kind == ShapeKind::Shape), "select a shape"),
        _ => return None,
    };
    (!ok).then_some(why)
}

/// Whether a command exists and can run now.
pub fn enabled(app: &VisioApp, id: &str) -> bool {
    if why_not(app, id).is_some() {
        return false;
    }
    match app.session.registry.get(id) {
        Some(_) => true,
        None => id.starts_with("ui."),
    }
}

pub(crate) fn bg(ui: &Ui, r: Rect, resp: &Response, checked: bool, t: &Tokens) {
    let fill = if resp.is_pointer_button_down_on() {
        t.pressed
    } else if checked {
        t.checked
    } else if resp.hovered() {
        t.hover
    } else {
        return;
    };
    ui.painter().rect_filled(r, CornerRadius::same(4), fill);
    if checked {
        ui.painter().rect_stroke(r, CornerRadius::same(4), Stroke::new(1.0, t.edge.linear_multiply(0.8)), egui::StrokeKind::Inside);
    }
}

/// Hover card: the name in bold with its shortcut, what the control does, and why it is greyed
/// out. `key` finds the description (see [`crate::tips`]); empty: the command's own.
pub(crate) fn tooltip(app: &VisioApp, resp: Response, label: &str, id: &str, key: &str) -> Response {
    let key = if key.is_empty() { id } else { key };
    let about = crate::tips::about(key);
    #[cfg(test)]
    {
        BUTTONS.with(|b| b.borrow_mut().push((key.to_string(), resp.rect)));
        if about.is_none() {
            crate::tips::note_missing(key);
        }
    }
    let keys = app.ui.prefs.settings.tip_shortcuts;
    let shortcut = app.session.registry.get(id).and_then(|c| c.shortcut).filter(|k| keys && !k.is_empty()).map(shown_shortcut);
    let title = match shortcut {
        Some(k) => format!("{label} ({k})"),
        None => label.to_string(),
    };
    let about = about.filter(|_| app.ui.prefs.tips);
    let why = why_not(app, id).map(|w| crate::messages::shown(&w));
    resp.on_hover_ui(move |ui| tip_card(ui, &title, about, why.as_deref()))
}

/// "Ctrl+Shift+F" as the keyboard of the interface's language names it.
pub(crate) fn shown_shortcut(k: &str) -> String {
    if crate::i18n::language() == "en" {
        return k.to_string();
    }
    k.replace("Shift", "Mayús")
        .replace("PageDown", "AvPág")
        .replace("Delete", "Supr")
        .replace("Right", "Derecha")
        .replace("Left", "Izquierda")
        .replace("Escape", "Esc")
}

/// Where the window notes that hover cards only say names.
pub(crate) fn names_only() -> egui::Id {
    egui::Id::unique("tips-names-only")
}

/// The body of a hover card.
pub(crate) fn tip_card(ui: &mut Ui, title: &str, about: Option<&str>, why: Option<&str>) {
    ui.set_max_width(290.0);
    ui.spacing_mut().item_spacing.y = 5.0;
    ui.label(egui::RichText::new(title).strong().size(13.0));
    let brief = ui.data(|d| d.get_temp::<bool>(names_only())).unwrap_or(false);
    if let Some(a) = about.filter(|_| !brief) {
        ui.add(egui::Label::new(egui::RichText::new(a).size(12.5)).wrap());
    }
    if let Some(w) = why {
        let t = Tokens::get(ui.ctx());
        ui.add(egui::Label::new(egui::RichText::new(w).size(11.5).color(t.text_dim)).wrap());
    }
}

/// A frameless icon button (tab row, panes) with its name and hover card.
pub(crate) fn icon_button(ui: &mut Ui, icon: &str, name: &str, about: &str, size: f32, checked: bool) -> Response {
    let t = Tokens::get(ui.ctx());
    let sense = if ui.is_enabled() { Sense::click() } else { Sense::hover() };
    let (r, resp) = ui.allocate_exact_size(vec2(size, size), sense);
    bg(ui, r, &resp, checked, &t);
    let (c, a) = if ui.is_enabled() { (t.icon, t.accent) } else { (t.text_disabled, t.text_disabled) };
    icons::paint(ui.painter(), Rect::from_center_size(r.center(), vec2(size, size) * 0.62), icon, c, a);
    let on = ui.is_enabled();
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, on, checked, name));
    let (name, about) = (name.to_string(), about.to_string());
    resp.on_hover_ui(move |ui| tip_card(ui, &name, Some(about.as_str()).filter(|a| !a.is_empty()), None))
}

/// Runs a ribbon command; the canvas gets keyboard focus back.
pub(crate) fn run_from_ribbon(app: &mut VisioApp, id: &str, params: Value) {
    app.ask(id, params);
    app.canvas.want_focus = true;
}

/// One centred label line (top at `y`); `marker` adds the drop-down icon after it.
pub fn label_line(ui: &Ui, cx: f32, y: f32, text: &str, font: egui::FontId, color: Color32, marker: bool) {
    let galley = ui.painter().layout_no_wrap(text.to_string(), font, color);
    let extra = if marker { DROPDOWN + 3.0 } else { 0.0 };
    let size = galley.size();
    let x = cx - (size.x + extra) / 2.0;
    ui.painter().galley(pos2(x, y), galley, color);
    if marker {
        let c = pos2(x + size.x + 3.0 + DROPDOWN / 2.0, y + size.y / 2.0);
        icons::paint(ui.painter(), Rect::from_center_size(c, vec2(DROPDOWN, DROPDOWN)), "dropdown", color, color);
    }
}

fn text_w(ui: &Ui, s: &str) -> f32 {
    ui.fonts_mut(|f| f.layout_no_wrap(s.to_string(), regular(12.0), Color32::WHITE).size().x)
}

/// A large ribbon button: 32 px icon over a (possibly two-line) label.
pub fn big(ui: &mut Ui, app: &mut VisioApp, icon: &str, label: &str, id: &str, params: Value) -> Response {
    big_button(ui, app, icon, label, id, params, false)
}

/// A large toggle button (`checked` draws it pressed).
pub fn big_toggle(ui: &mut Ui, app: &mut VisioApp, icon: &str, label: &str, id: &str, params: Value, checked: bool) -> Response {
    big_button(ui, app, icon, label, id, params, checked)
}

fn big_button(ui: &mut Ui, app: &mut VisioApp, icon: &str, label: &str, id: &str, params: Value, checked: bool) -> Response {
    let label = tl(label).to_string();
    let t = Tokens::get(ui.ctx());
    let galley_w = label.split('\n').map(|l| text_w(ui, l)).fold(0.0, f32::max);
    let w = (galley_w + 10.0).max(46.0);
    let (r, resp) = ui.allocate_exact_size(vec2(w, CONTENT_H), Sense::click());
    let on = enabled(app, id);
    bg(ui, r, &resp, checked, &t);
    let ic = Rect::from_center_size(pos2(r.center().x, r.min.y + BIG_ICON_Y), vec2(32.0, 32.0));
    let (c, a) = if on { (t.icon, t.accent) } else { (t.text_disabled, t.text_disabled) };
    icons::paint(ui.painter(), ic, icon, c, a);
    let mut y = r.min.y + BIG_LABEL_Y;
    for l in label.split('\n') {
        label_line(ui, r.center().x, y, l, regular(12.0), if on { t.text } else { t.text_disabled }, false);
        y += LABEL_PITCH;
    }
    let resp = tooltip(app, resp, &label.replace('\n', " "), id, &crate::tips::key(id, &params));
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, on, label.replace('\n', " ")));
    if resp.clicked() && on {
        run_from_ribbon(app, id, params);
    }
    resp
}

/// A small button: 16 px icon with an optional label.
#[allow(clippy::too_many_arguments)]
pub fn small(ui: &mut Ui, app: &mut VisioApp, icon: &str, label: Option<&str>, tip: &str, id: &str, params: Value, checked: bool) -> Response {
    let (label, tip) = (label.map(|l| tl(l).to_string()), tl(tip).to_string());
    let t = Tokens::get(ui.ctx());
    let tw = label.as_deref().map(|l| text_w(ui, l) + 6.0).unwrap_or(0.0);
    let (r, resp) = ui.allocate_exact_size(vec2(24.0 + tw, ROW_H), Sense::click());
    let on = enabled(app, id);
    bg(ui, r, &resp, checked, &t);
    let ic = Rect::from_center_size(pos2(r.min.x + 12.0, r.center().y), vec2(17.0, 17.0));
    let (c, a) = if on { (t.icon, t.accent) } else { (t.text_disabled, t.text_disabled) };
    icons::paint(ui.painter(), ic, icon, c, a);
    if let Some(l) = &label {
        ui.painter().text(pos2(r.min.x + 24.0, r.center().y), Align2::LEFT_CENTER, l, regular(12.0), if on { t.text } else { t.text_disabled });
    }
    let resp = tooltip(app, resp, &tip, id, &crate::tips::key(id, &params));
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, on, &tip));
    if resp.clicked() && on {
        run_from_ribbon(app, id, params);
    }
    resp
}

/// A small labelled button whose arrow opens a menu (Bring to Front ▾).
#[allow(clippy::too_many_arguments)]
pub fn small_split(
    ui: &mut Ui,
    app: &mut VisioApp,
    icon: &str,
    label: &str,
    id: &str,
    params: Value,
    swatch: Option<Color32>,
    menu: impl FnOnce(&mut Ui, &mut VisioApp),
) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
        let r = small(ui, app, icon, Some(label), label, id, params, false).rect;
        if let Some(sw) = swatch {
            let t = Tokens::get(ui.ctx());
            let bar = Rect::from_min_max(pos2(r.min.x + 3.0, r.max.y - 6.0), pos2(r.min.x + 21.0, r.max.y - 3.0));
            ui.painter().rect_filled(bar, 0.0, if enabled(app, id) { sw } else { t.text_disabled });
        }
        arrow(ui, app, tl(label), id, menu);
    });
}

/// The arrow of a split button and its menu.
pub(crate) fn arrow(ui: &mut Ui, app: &mut VisioApp, tip: &str, id: &str, menu: impl FnOnce(&mut Ui, &mut VisioApp)) {
    let t = Tokens::get(ui.ctx());
    let on = enabled(app, id);
    let (ar, aresp) = ui.allocate_exact_size(vec2(13.0, ROW_H), Sense::click());
    bg(ui, ar, &aresp, false, &t);
    let c = if on { t.icon } else { t.text_disabled };
    icons::paint(ui.painter(), Rect::from_center_size(ar.center(), vec2(DROPDOWN, DROPDOWN)), "dropdown", c, c);
    aresp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, on, format!("{tip}: {}", crate::i18n::l("options", "opciones"))));
    let aresp = tooltip(app, aresp, &format!("{tip}…"), id, &crate::tips::key(id, &Value::Null));
    if on {
        dropdown(ui, &aresp, 180.0, |ui| menu(ui, app));
    }
}

/// The menu of a button. Inside another menu (the toolbar over the context menu) it is one of
/// its submenus: a popup of its own would close it.
pub(crate) fn dropdown(ui: &Ui, resp: &Response, width: f32, menu: impl FnOnce(&mut Ui)) {
    use egui::containers::menu::{MenuConfig, SubMenu, is_in_menu};
    let close = egui::PopupCloseBehavior::CloseOnClickOutside;
    if is_in_menu(ui) {
        SubMenu::new().config(MenuConfig::new().close_behavior(close)).show(ui, resp, |ui| {
            ui.set_min_width(width);
            // Rows take the whole width, and here nothing else limits it.
            ui.set_max_width(width.max(280.0));
            menu(ui);
        });
    } else {
        egui::Popup::menu(resp).close_behavior(close).show(|ui| {
            ui.set_min_width(width);
            menu(ui);
        });
    }
}

/// An icon with its arrow, both opening the same menu (the toolbar next to the selection).
pub(crate) fn icon_menu(ui: &mut Ui, app: &mut VisioApp, icon: &str, label: &str, id: &str, menu: impl FnOnce(&mut Ui, &mut VisioApp)) {
    let key = format!("menu:{}", label.replace('\n', " "));
    let name = tl(label).replace('\n', " ");
    let t = Tokens::get(ui.ctx());
    let on = id.is_empty() || enabled(app, id);
    let (r, resp) = ui.allocate_exact_size(vec2(37.0, ROW_H), Sense::click());
    bg(ui, r, &resp, false, &t);
    let (c, a) = if on { (t.icon, t.accent) } else { (t.text_disabled, t.text_disabled) };
    icons::paint(ui.painter(), Rect::from_center_size(pos2(r.min.x + 12.0, r.center().y), vec2(17.0, 17.0)), icon, c, a);
    icons::paint(ui.painter(), Rect::from_center_size(pos2(r.max.x - 7.0, r.center().y), vec2(DROPDOWN, DROPDOWN)), "dropdown", c, c);
    let resp = tooltip(app, resp, &name, id, &key);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, on, &name));
    if on {
        dropdown(ui, &resp, 190.0, |ui| menu(ui, app));
    }
}

/// A split button: the left part runs `id`, the arrow opens a menu; `swatch` draws a colour bar.
#[allow(clippy::too_many_arguments)]
pub fn split(
    ui: &mut Ui,
    app: &mut VisioApp,
    icon: &str,
    tip: &str,
    id: &str,
    params: Value,
    swatch: Option<Color32>,
    menu: impl FnOnce(&mut Ui, &mut VisioApp),
) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
        split_inner(ui, app, icon, tip, id, params, swatch, menu);
    });
}

#[allow(clippy::too_many_arguments)]
fn split_inner(
    ui: &mut Ui,
    app: &mut VisioApp,
    icon: &str,
    tip: &str,
    id: &str,
    params: Value,
    swatch: Option<Color32>,
    menu: impl FnOnce(&mut Ui, &mut VisioApp),
) {
    let tip = tl(tip).to_string();
    let t = Tokens::get(ui.ctx());
    let (r, resp) = ui.allocate_exact_size(vec2(24.0, ROW_H), Sense::click());
    let on = enabled(app, id);
    bg(ui, r, &resp, false, &t);
    let (c, a) = if on { (t.icon, t.accent) } else { (t.text_disabled, t.text_disabled) };
    icons::paint(ui.painter(), Rect::from_center_size(r.center(), vec2(17.0, 17.0)), icon, c, a);
    if let Some(sw) = swatch {
        let bar = Rect::from_min_max(pos2(r.min.x + 4.0, r.max.y - 5.0), pos2(r.max.x - 4.0, r.max.y - 2.0));
        ui.painter().rect_filled(bar, 0.0, if on { sw } else { t.text_disabled });
    }
    let resp = tooltip(app, resp, &tip, id, &crate::tips::key(id, &params));
    if resp.clicked() && on {
        run_from_ribbon(app, id, params);
    }
    arrow(ui, app, &tip, id, menu);
}

/// A button that only opens a menu (icon + label + drop-down marker), large or small.
pub fn menu_button(
    ui: &mut Ui,
    app: &mut VisioApp,
    icon: &str,
    label: &str,
    big_btn: bool,
    id: &str,
    menu: impl FnOnce(&mut Ui, &mut VisioApp),
) -> Rect {
    let key = format!("menu:{}", label.replace('\n', " "));
    let key = if key == "menu:Size" && id == "format.font" { format!("{key}:{id}") } else { key };
    let label = tl(label).to_string();
    let t = Tokens::get(ui.ctx());
    let on = id.is_empty() || enabled(app, id);
    let (c, a, text) = if on { (t.icon, t.accent, t.text) } else { (t.text_disabled, t.text_disabled, t.text_disabled) };
    let resp = if big_btn {
        let w = (label.split('\n').map(|l| text_w(ui, l)).fold(0.0, f32::max) + if label.contains('\n') { 20.0 } else { 10.0 }).max(46.0);
        let (r, resp) = ui.allocate_exact_size(vec2(w, CONTENT_H), Sense::click());
        bg(ui, r, &resp, false, &t);
        icons::paint(ui.painter(), Rect::from_center_size(pos2(r.center().x, r.min.y + BIG_ICON_Y), vec2(32.0, 32.0)), icon, c, a);
        let lines: Vec<&str> = label.split('\n').collect();
        let mut y = r.min.y + BIG_LABEL_Y;
        for (i, l) in lines.iter().enumerate() {
            label_line(ui, r.center().x, y, l, regular(12.0), text, i > 0 && i + 1 == lines.len());
            y += LABEL_PITCH;
        }
        if lines.len() == 1 {
            // A name of one line has its arrow below.
            let at = Rect::from_center_size(pos2(r.center().x, y + LABEL_PITCH / 2.0), vec2(DROPDOWN, DROPDOWN));
            icons::paint(ui.painter(), at, "dropdown", text, text);
        }
        resp
    } else {
        let tw = text_w(ui, &label) + 6.0;
        let (r, resp) = ui.allocate_exact_size(vec2(24.0 + tw + 12.0, ROW_H), Sense::click());
        bg(ui, r, &resp, false, &t);
        icons::paint(ui.painter(), Rect::from_center_size(pos2(r.min.x + 12.0, r.center().y), vec2(17.0, 17.0)), icon, c, a);
        ui.painter().text(pos2(r.min.x + 24.0, r.center().y), Align2::LEFT_CENTER, &label, regular(12.0), text);
        icons::paint(ui.painter(), Rect::from_center_size(pos2(r.max.x - 6.0, r.center().y), vec2(DROPDOWN, DROPDOWN)), "dropdown", c, c);
        resp
    };
    let resp = tooltip(app, resp, &label.replace('\n', " "), "", &key);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, on, label.replace('\n', " ")));
    if on {
        dropdown(ui, &resp, 200.0, |ui| menu(ui, app));
    }
    resp.rect
}

/// A larger icon over its name, with the arrow beside the icon, that opens a menu.
pub(crate) fn big_menu_small(ui: &mut Ui, app: &mut VisioApp, icon: &str, name: &str, key: &str, menu: impl FnOnce(&mut Ui, &mut VisioApp)) {
    let t = Tokens::get(ui.ctx());
    let (r, resp) = ui.allocate_exact_size(vec2((text_w(ui, name) + 8.0).max(48.0), 52.0), Sense::click());
    bg(ui, r, &resp, false, &t);
    icons::paint(ui.painter(), Rect::from_center_size(pos2(r.center().x - 4.0, r.min.y + 17.0), vec2(27.0, 27.0)), icon, t.icon, t.accent);
    icons::paint(ui.painter(), Rect::from_center_size(pos2(r.max.x - 7.0, r.min.y + 17.0), vec2(DROPDOWN, DROPDOWN)), "dropdown", t.icon, t.icon);
    label_line(ui, r.center().x, r.min.y + 33.0, name, regular(12.0), t.text, false);
    let resp = tooltip(app, resp, name, "", key);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    dropdown(ui, &resp, 190.0, |ui| menu(ui, app));
}

/// A name with its access letter underlined, centred on the height of `at`.
pub(crate) fn access_text(ui: &Ui, at: egui::Pos2, label: &str, key: char, font: egui::FontId, ink: Color32) {
    let mut job = egui::text::LayoutJob::default();
    let mut marked = false;
    for ch in label.chars() {
        let here = !marked && ch.to_lowercase().eq(key.to_lowercase());
        marked |= here;
        let mut f = egui::text::TextFormat::simple(font.clone(), ink);
        if here {
            f.underline = Stroke::new(1.0, ink);
        }
        job.append(ch.encode_utf8(&mut [0; 4]), 0.0, f);
    }
    let g = ui.painter().layout_job(job);
    ui.painter().galley(pos2(at.x, at.y - g.size().y / 2.0), g, ink);
}

/// Whether the access letter was pressed in this menu: not in a submenu of it, nor while writing.
pub(crate) fn access_typed(ui: &Ui, key: char) -> bool {
    let busy = egui::containers::menu::MenuState::from_ui(ui, |state, _| state.open_item.is_some()) || ui.ctx().text_edit_focused();
    !busy && egui::Key::from_name(&key.to_uppercase().to_string()).is_some_and(|k| ui.input(|i| i.modifiers.is_none() && i.key_pressed(k)))
}

/// The width that the widest row of a menu asks for.
fn wants(ui: &Ui, w: f32) {
    let id = ui.scope_id().with("menu width");
    let grew = ui.data_mut(|d| {
        let kept = d.get_temp_mut_or(id, 0.0_f32);
        let grew = w > *kept;
        *kept = kept.max(w);
        grew
    });
    if grew {
        // The menu takes its width at the next frame, without waiting for the pointer to move.
        ui.ctx().request_repaint();
    }
}

/// Makes a menu as wide as its widest row; without it, the rows take the width egui allows.
pub(crate) fn fit_rows(ui: &mut Ui) {
    let kept: f32 = ui.data(|d| d.get_temp(ui.scope_id().with("menu width"))).unwrap_or(0.0);
    ui.set_max_width(kept.max(ui.min_rect().width()).max(120.0));
}

/// A row of the context menu: its icon, its name with the access key underlined and, for a
/// submenu, an arrow. Returns the response and whether it was chosen by click or key.
pub(crate) fn access_row(ui: &mut Ui, icon: &str, label: &str, key: char, on: bool, submenu: bool) -> (Response, bool) {
    let t = Tokens::get(ui.ctx());
    let w = text_w(ui, label) + 74.0;
    wants(ui, w);
    let w = w.max(ui.available_width());
    let (r, resp) = ui.allocate_exact_size(vec2(w, 27.0), if on { Sense::click() } else { Sense::hover() });
    #[cfg(test)]
    ROWS.with(|v| v.borrow_mut().push((label.to_string(), r)));
    if on && resp.hovered() {
        ui.painter().rect_filled(r, CornerRadius::same(4), t.hover);
    }
    let (c, a, ink) = if on { (t.icon, t.accent, t.text) } else { (t.text_disabled, t.text_disabled, t.text_disabled) };
    icons::paint(ui.painter(), Rect::from_center_size(pos2(r.min.x + 19.0, r.center().y), vec2(18.0, 18.0)), icon, c, a);
    access_text(ui, pos2(r.min.x + 37.0, r.center().y), label, key, regular(12.5), ink);
    if submenu {
        icons::paint(ui.painter(), Rect::from_center_size(pos2(r.max.x - 13.0, r.center().y), vec2(11.0, 11.0)), "chevronRight", c, c);
    }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, on, label));
    let typed = on && access_typed(ui, key);
    let chosen = typed || (on && resp.clicked());
    (resp, chosen)
}

/// The line between the blocks of the context menu; it leaves the icons' column free.
pub(crate) fn access_line(ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 5.0), Sense::hover());
    ui.painter().hline(r.min.x + 34.0..=r.max.x, r.center().y, Stroke::new(1.0, t.border));
}

/// An [`access_row`] that runs a command.
pub(crate) fn access_item(ui: &mut Ui, app: &mut VisioApp, icon: &str, label: &str, key: char, id: &str, params: Value) {
    let on = enabled(app, id);
    let (resp, chosen) = access_row(ui, icon, label, key, on, false);
    let shortcut = app.session.registry.get(id).and_then(|c| c.shortcut).filter(|k| !k.is_empty()).map(shown_shortcut);
    let why = why_not(app, id).map(|w| crate::messages::shown(&w));
    if shortcut.is_some() || why.is_some() {
        let name = label.trim_end_matches('…').to_string();
        resp.on_hover_ui(move |ui| tip_card(ui, &shortcut.map_or(name.clone(), |k| format!("{name} ({k})")), None, why.as_deref()));
    }
    if chosen {
        run_from_ribbon(app, id, params);
        ui.close();
    }
}

/// An [`access_row`] that opens a submenu.
pub(crate) fn access_menu(ui: &mut Ui, app: &mut VisioApp, icon: &str, label: &str, key: char, menu: impl FnOnce(&mut Ui, &mut VisioApp)) {
    use egui::containers::menu::{MenuState, SubMenu};
    let (resp, chosen) = access_row(ui, icon, label, key, true, true);
    if chosen {
        let id = SubMenu::id_from_widget_id(resp.id);
        // A submenu that was not shown just before would be taken for closed.
        MenuState::mark_shown(ui.ctx(), id);
        MenuState::from_ui(ui, |state, _| state.open_item = Some(id));
    }
    dropdown(ui, &resp, 190.0, |ui| menu(ui, app));
}

/// A menu item that runs a command.
pub fn mi(ui: &mut Ui, app: &mut VisioApp, label: &str, id: &str, params: Value) {
    let on = enabled(app, id);
    let resp = ui.add_enabled(on, egui::Button::new(tl(label)));
    #[cfg(test)]
    ROWS.with(|r| r.borrow_mut().push((format!("{label} ({id})"), resp.rect)));
    if resp.clicked() {
        run_from_ribbon(app, id, params);
        ui.close();
    }
}

/// A menu row with an icon and, at the right, the shortcut; true when chosen.
pub(crate) fn menu_row(ui: &mut Ui, icon: &str, label: &str, shortcut: &str, on: bool) -> bool {
    let t = Tokens::get(ui.ctx());
    let w = text_w(ui, label) + text_w(ui, shortcut) + 70.0;
    wants(ui, w);
    let w = w.max(ui.available_width());
    let (r, resp) = ui.allocate_exact_size(vec2(w, 25.0), if on { Sense::click() } else { Sense::hover() });
    #[cfg(test)]
    ROWS.with(|v| v.borrow_mut().push((label.to_string(), r)));
    if on && resp.hovered() {
        ui.painter().rect_filled(r, CornerRadius::same(4), t.hover);
    }
    let (c, a, ink) = if on { (t.icon, t.accent, t.text) } else { (t.text_disabled, t.text_disabled, t.text_disabled) };
    if !icon.is_empty() {
        icons::paint(ui.painter(), Rect::from_center_size(pos2(r.min.x + 15.0, r.center().y), vec2(17.0, 17.0)), icon, c, a);
    }
    ui.painter().text(pos2(r.min.x + 32.0, r.center().y), Align2::LEFT_CENTER, label, regular(12.5), ink);
    if !shortcut.is_empty() {
        ui.painter().text(pos2(r.max.x - 8.0, r.center().y), Align2::RIGHT_CENTER, shortcut, regular(11.0), t.text_dim);
    }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, on, label));
    if on && resp.clicked() {
        ui.close();
        return true;
    }
    false
}

/// [`menu_row`] for a command, with its own shortcut and availability.
pub(crate) fn mi_icon(ui: &mut Ui, app: &mut VisioApp, icon: &str, label: &str, id: &str, params: Value) {
    let shortcut = match id {
        "ui.editText" => "F2".to_string(),
        "ui.link" => "Ctrl+K".to_string(),
        _ => app.session.registry.get(id).and_then(|c| c.shortcut).map(shown_shortcut).unwrap_or_default(),
    };
    let on = enabled(app, id);
    if menu_row(ui, icon, tl(label), &shortcut, on) {
        run_from_ribbon(app, id, params);
    }
}

/// A labelled check box.
pub fn check(ui: &mut Ui, app: &mut VisioApp, label: &str, id: &str, params: Value, checked: bool) -> Response {
    let label = tl(label).to_string();
    let t = Tokens::get(ui.ctx());
    let (r, resp) = ui.allocate_exact_size(vec2(text_w(ui, &label) + 28.0, ROW_H), Sense::click());
    let on = enabled(app, id);
    let b = Rect::from_center_size(pos2(r.min.x + 10.0, r.center().y), vec2(13.0, 13.0));
    if resp.hovered() && on {
        ui.painter().rect_filled(b.expand(3.0), 3.0, t.hover);
    }
    let ink = if on { t.text } else { t.text_disabled };
    ui.painter().rect_stroke(b, 2.0, Stroke::new(1.0, if on { t.edge } else { t.text_disabled }), egui::StrokeKind::Inside);
    if checked {
        let tick = vec![b.min + vec2(3.0, 6.8), b.min + vec2(5.6, 9.4), b.min + vec2(10.2, 3.8)];
        ui.painter().add(egui::Shape::line(tick, Stroke::new(1.5, ink)));
    }
    ui.painter().text(pos2(r.min.x + 22.0, r.center().y), Align2::LEFT_CENTER, &label, regular(12.0), ink);
    let resp = tooltip(app, resp, &label, id, &crate::tips::key(id, &params));
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, on, checked, &label));
    if resp.clicked() && on {
        run_from_ribbon(app, id, params);
    }
    resp
}

/// A box with the current value that opens a list to write or choose another.
#[allow(clippy::too_many_arguments)]
pub fn combo(ui: &mut Ui, app: &mut VisioApp, name: &str, key: &str, value: &str, w: f32, id: &str, menu: impl FnOnce(&mut Ui, &mut VisioApp)) {
    let name = tl(name).to_string();
    let t = Tokens::get(ui.ctx());
    let on = enabled(app, id);
    let (r, resp) = ui.allocate_exact_size(vec2(w, ROW_H), Sense::click());
    let b = r.shrink2(vec2(1.0, 1.5));
    ui.painter().rect_filled(b, 3.0, if resp.hovered() && on { t.hover } else { t.ribbon });
    ui.painter().rect_stroke(b, 3.0, Stroke::new(1.0, if on { t.edge } else { t.border }), egui::StrokeKind::Inside);
    let ink = if on { t.text } else { t.text_disabled };
    let mut job = egui::text::LayoutJob::single_section(value.to_string(), egui::text::TextFormat::simple(regular(12.0), ink));
    job.wrap = egui::text::TextWrapping { max_width: w - 22.0, max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
    let g = ui.painter().layout_job(job);
    ui.painter().galley(pos2(b.min.x + 5.0, b.center().y - g.size().y / 2.0), g, ink);
    icons::paint(ui.painter(), Rect::from_center_size(pos2(b.max.x - 8.0, b.center().y), vec2(DROPDOWN, DROPDOWN)), "dropdown", ink, ink);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, on, format!("{name}: {value}")));
    let resp = tooltip(app, resp, &name, id, key);
    if on {
        egui::Popup::menu(&resp).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            ui.set_min_width(w.max(90.0));
            menu(ui, app);
        });
    }
}

/// One choice of a [`gallery`].
pub struct Choice {
    pub name: String,
    pub id: &'static str,
    pub params: Value,
    pub checked: bool,
}

/// A framed row of small pictures; the button at its end shows them all, with `more` below.
pub fn gallery(
    ui: &mut Ui,
    app: &mut VisioApp,
    shown: usize,
    cell: egui::Vec2,
    items: &[Choice],
    paint: &dyn Fn(&egui::Painter, Rect, usize),
    more: impl FnOnce(&mut Ui, &mut VisioApp),
) {
    let t = Tokens::get(ui.ctx());
    let shown = shown.min(items.len());
    let (outer, _) = ui.allocate_exact_size(vec2(cell.x * shown as f32 + 20.0, cell.y + 6.0), Sense::hover());
    let frame = Rect::from_min_size(outer.min + vec2(0.0, (CONTENT_H - outer.height()) / 2.0 - 3.0), outer.size());
    ui.painter().rect_stroke(frame, 4.0, Stroke::new(1.0, t.border), egui::StrokeKind::Inside);
    let one = |ui: &mut Ui, app: &mut VisioApp, r: Rect, i: usize, item: &Choice, place: &str| -> bool {
        let resp = ui.interact(r, ui.scope_id().with((place, item.id, i)), Sense::click());
        let on = enabled(app, item.id);
        bg(ui, r, &resp, item.checked, &t);
        paint(ui.painter(), r.shrink(4.0), i);
        if !on {
            ui.painter().rect_filled(r.shrink(2.0), 0.0, t.ribbon.gamma_multiply(0.6));
        }
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, on, item.checked, &item.name));
        let resp = tooltip(app, resp, &item.name, item.id, &crate::tips::key(item.id, &item.params));
        if resp.hovered() && on && app.ui.prefs.settings.live_preview {
            app.ui.preview = Some((item.id.to_string(), item.params.clone()));
        }
        let hit = resp.clicked() && on;
        if hit {
            run_from_ribbon(app, item.id, item.params.clone());
        }
        hit
    };
    for (i, item) in items.iter().enumerate().take(shown) {
        let r = Rect::from_min_size(frame.min + vec2(2.0 + cell.x * i as f32, 3.0), cell);
        one(ui, app, r, i, item, "gallery");
    }
    let Some(first) = items.first() else { return };
    let ar = Rect::from_min_max(pos2(frame.max.x - 17.0, frame.min.y + 1.0), frame.max - vec2(1.0, 1.0));
    ui.painter().line_segment([ar.left_top(), ar.left_bottom()], Stroke::new(1.0, t.border));
    let resp = ui.interact(ar, ui.scope_id().with(("gallery-more", first.id)), Sense::click());
    bg(ui, ar, &resp, false, &t);
    icons::paint(ui.painter(), Rect::from_center_size(ar.center(), vec2(12.0, 12.0)), "quickAccess", t.icon, t.icon);
    let name = crate::i18n::l("More", "Más");
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{name}: {}", first.name)));
    let resp = tooltip(app, resp, name, "", first.id);
    egui::Popup::menu(&resp).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        let cols = 4;
        for (n, line) in items.chunks(cols).enumerate() {
            let (r, _) = ui.allocate_exact_size(vec2(cell.x * cols as f32, cell.y + 14.0), Sense::hover());
            for (k, item) in line.iter().enumerate() {
                let c = Rect::from_min_size(r.min + vec2(cell.x * k as f32, 0.0), cell);
                if one(ui, app, c, n * cols + k, item, "all") {
                    ui.close();
                }
                ui.painter().text(pos2(c.center().x, c.max.y + 6.0), Align2::CENTER_CENTER, &item.name, regular(10.5), t.text_dim);
            }
        }
        ui.separator();
        more(ui, app);
    });
}

/// A vertical stack of small buttons.
pub fn stack(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing = vec2(1.0, 0.0);
        add(ui);
    });
}

/// A row of small buttons (inside a stack).
pub fn row(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing = vec2(1.0, 0.0);
        add(ui);
    });
}

/// A small button for any command, as the person put it on the ribbon.
pub(crate) fn command(ui: &mut Ui, app: &mut VisioApp, icon: &str, name: &str, id: &str, params: Value) {
    let t = Tokens::get(ui.ctx());
    let (r, resp) = ui.allocate_exact_size(vec2(30.0 + text_w(ui, name), ROW_H), Sense::click());
    let on = enabled(app, id);
    bg(ui, r, &resp, false, &t);
    let (c, a, ink) = if on { (t.icon, t.accent, t.text) } else { (t.text_disabled, t.text_disabled, t.text_disabled) };
    icons::paint(ui.painter(), Rect::from_center_size(pos2(r.min.x + 12.0, r.center().y), vec2(17.0, 17.0)), icon, c, a);
    ui.painter().text(pos2(r.min.x + 24.0, r.center().y), Align2::LEFT_CENTER, name, regular(12.0), ink);
    let resp = tooltip(app, resp, name, id, &crate::tips::key(id, &params));
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, on, name));
    if resp.clicked() && on {
        launch(app, id, params);
    }
}

/// Runs a command the person put on a bar: the ones that need a file ask for it.
pub(crate) fn launch(app: &mut VisioApp, id: &str, params: Value) {
    if params.as_object().is_none_or(serde_json::Map::is_empty) {
        app.invoke(id);
    } else {
        app.ask(id, params);
    }
    app.canvas.want_focus = true;
}

/// A ribbon group with a name of the person's.
pub(crate) fn named_group(ui: &mut Ui, title: &str, app: &mut VisioApp, add: impl FnOnce(&mut Ui, &mut VisioApp)) {
    framed(ui, title.to_string(), None, app, add);
}

/// A ribbon group: content, a centred title below, an optional dialog launcher, and a divider.
pub fn group(ui: &mut Ui, title: &str, launcher: Option<&str>, app: &mut VisioApp, add: impl FnOnce(&mut Ui, &mut VisioApp)) {
    #[cfg(test)]
    GROUPS_SEEN.with(|g| g.borrow_mut().push((app.ui.tab.clone(), title.to_string())));
    let ribbon = &app.ui.prefs.settings.ribbon;
    let place = format!("{}/{title}", app.ui.tab);
    if ribbon.hidden.contains(&place) {
        return;
    }
    let title = ribbon.names.get(&place).filter(|n| !n.is_empty()).cloned().unwrap_or_else(|| tl(title).to_string());
    framed(ui, title, launcher, app, add);
}

fn framed(ui: &mut Ui, title: String, launcher: Option<&str>, app: &mut VisioApp, add: impl FnOnce(&mut Ui, &mut VisioApp)) {
    let t = Tokens::get(ui.ctx());
    let start = ui.cursor().min;
    let label_w = ui.fonts_mut(|f| f.layout_no_wrap(title.clone(), regular(11.5), t.group_label).size().x);
    let inner = ui.vertical(|ui| {
        ui.set_min_width(label_w + if launcher.is_some() { 22.0 } else { 10.0 });
        ui.allocate_ui_with_layout(vec2(ui.available_width(), CONTENT_H), egui::Layout::left_to_right(egui::Align::Min), |ui| {
            ui.spacing_mut().item_spacing = vec2(1.0, 1.0);
            add(ui, app);
        });
    });
    let r = inner.response.rect;
    let row = Rect::from_min_max(pos2(start.x, start.y + CONTENT_H), pos2(r.max.x, start.y + CONTENT_H + LABEL_H));
    ui.painter().text(pos2(row.center().x, row.center().y), Align2::CENTER_CENTER, &title, regular(11.5), t.group_label);
    if let Some(cmd) = launcher {
        let lr = Rect::from_center_size(pos2(row.max.x - 6.0, row.center().y), vec2(12.0, 12.0));
        let resp = ui.interact(lr.expand(3.0), ui.scope_id().with(("launch", &title)), Sense::click());
        if resp.hovered() {
            ui.painter().rect_filled(lr.expand(2.0), 2.0, t.hover);
        }
        icons::paint(ui.painter(), lr, "launcher", t.text_dim, t.accent);
        if resp.on_hover_text(format!("{title} …")).clicked() {
            let _ = app.run(cmd, serde_json::json!({}));
        }
    }
    ui.add_space(4.0);
    let x = ui.cursor().min.x;
    ui.painter().line_segment([pos2(x, start.y + 4.0), pos2(x, start.y + CONTENT_H + LABEL_H - 4.0)], Stroke::new(1.0, t.border));
    ui.add_space(5.0);
}
