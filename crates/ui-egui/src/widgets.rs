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
pub const CONTENT_H: f32 = 66.0;
/// Height of the group title row under the content.
pub const LABEL_H: f32 = 18.0;
pub const BIG_ICON_Y: f32 = 18.0;
pub const BIG_LABEL_Y: f32 = 36.0;
pub const LABEL_PITCH: f32 = 13.0;
pub const DROPDOWN: f32 = 10.0;

/// Whether a command exists and can run now.
pub fn enabled(app: &VisioApp, id: &str) -> bool {
    match app.session.registry.get(id) {
        Some(_) => app.session.why_disabled(id).is_none(),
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
        ui.painter().rect_stroke(r, CornerRadius::same(4), Stroke::new(1.0, t.accent.linear_multiply(0.5)), egui::StrokeKind::Inside);
    }
}

/// The tooltip: the label, the shortcut, and why the command is disabled.
fn tooltip(app: &VisioApp, resp: Response, label: &str, id: &str) -> Response {
    let mut text = label.to_string();
    if let Some(k) = app.session.registry.get(id).and_then(|c| c.shortcut).filter(|k| !k.is_empty()) {
        text.push_str(&format!(" ({k})"));
    }
    if let Some(why) = app.session.why_disabled(id) {
        text.push_str(&format!("\n{}", why));
    }
    resp.on_hover_text(text)
}

/// Runs a ribbon command; the canvas gets keyboard focus back.
pub(crate) fn run_from_ribbon(app: &mut VisioApp, id: &str, params: Value) {
    let _ = app.run(id, params);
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
    ui.fonts_mut(|f| f.layout_no_wrap(s.to_string(), regular(11.5), Color32::WHITE).size().x)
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
    let w = (galley_w + 12.0).max(44.0);
    let (r, resp) = ui.allocate_exact_size(vec2(w, CONTENT_H), Sense::click());
    let on = enabled(app, id);
    bg(ui, r, &resp, checked, &t);
    let ic = Rect::from_center_size(pos2(r.center().x, r.min.y + BIG_ICON_Y), vec2(32.0, 32.0));
    let (c, a) = if on { (t.icon, t.accent) } else { (t.text_disabled, t.text_disabled) };
    icons::paint(ui.painter(), ic, icon, c, a);
    let mut y = r.min.y + BIG_LABEL_Y;
    for l in label.split('\n') {
        label_line(ui, r.center().x, y, l, regular(11.5), if on { t.text } else { t.text_disabled }, false);
        y += LABEL_PITCH;
    }
    let resp = tooltip(app, resp, &label.replace('\n', " "), id);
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
    let (r, resp) = ui.allocate_exact_size(vec2(24.0 + tw, 22.0), Sense::click());
    let on = enabled(app, id);
    bg(ui, r, &resp, checked, &t);
    let ic = Rect::from_center_size(pos2(r.min.x + 12.0, r.center().y), vec2(17.0, 17.0));
    let (c, a) = if on { (t.icon, t.accent) } else { (t.text_disabled, t.text_disabled) };
    icons::paint(ui.painter(), ic, icon, c, a);
    if let Some(l) = &label {
        ui.painter().text(pos2(r.min.x + 24.0, r.center().y), Align2::LEFT_CENTER, l, regular(11.5), if on { t.text } else { t.text_disabled });
    }
    let resp = tooltip(app, resp, &tip, id);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, on, &tip));
    if resp.clicked() && on {
        run_from_ribbon(app, id, params);
    }
    resp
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
    let (r, resp) = ui.allocate_exact_size(vec2(24.0, 22.0), Sense::click());
    let (ar, aresp) = ui.allocate_exact_size(vec2(11.0, 22.0), Sense::click());
    let on = enabled(app, id);
    bg(ui, r, &resp, false, &t);
    bg(ui, ar, &aresp, false, &t);
    let (c, a) = if on { (t.icon, t.accent) } else { (t.text_disabled, t.text_disabled) };
    icons::paint(ui.painter(), Rect::from_center_size(r.center(), vec2(17.0, 17.0)), icon, c, a);
    if let Some(sw) = swatch {
        let bar = Rect::from_min_max(pos2(r.min.x + 4.0, r.max.y - 5.0), pos2(r.max.x - 4.0, r.max.y - 2.0));
        ui.painter().rect_filled(bar, 0.0, if on { sw } else { t.text_disabled });
    }
    icons::paint(ui.painter(), Rect::from_center_size(ar.center(), vec2(DROPDOWN, DROPDOWN)), "dropdown", c, a);
    let resp = tooltip(app, resp, &tip, id);
    if resp.clicked() && on {
        run_from_ribbon(app, id, params);
    }
    let aresp = aresp.on_hover_text(format!("{tip} …"));
    if on {
        egui::Popup::menu(&aresp).show(|ui| {
            ui.set_min_width(180.0);
            menu(ui, app);
        });
    }
}

/// A button that only opens a menu (icon + label + drop-down marker), large or small.
pub fn menu_button(ui: &mut Ui, app: &mut VisioApp, icon: &str, label: &str, big_btn: bool, id: &str, menu: impl FnOnce(&mut Ui, &mut VisioApp)) {
    let label = tl(label).to_string();
    let t = Tokens::get(ui.ctx());
    let on = id.is_empty() || enabled(app, id);
    let (c, a, text) = if on { (t.icon, t.accent, t.text) } else { (t.text_disabled, t.text_disabled, t.text_disabled) };
    let resp = if big_btn {
        let w = (label.split('\n').map(|l| text_w(ui, l)).fold(0.0, f32::max) + 22.0).max(44.0);
        let (r, resp) = ui.allocate_exact_size(vec2(w, CONTENT_H), Sense::click());
        bg(ui, r, &resp, false, &t);
        icons::paint(ui.painter(), Rect::from_center_size(pos2(r.center().x, r.min.y + BIG_ICON_Y), vec2(32.0, 32.0)), icon, c, a);
        let lines: Vec<&str> = label.split('\n').collect();
        let mut y = r.min.y + BIG_LABEL_Y;
        for (i, l) in lines.iter().enumerate() {
            label_line(ui, r.center().x, y, l, regular(11.5), text, i + 1 == lines.len());
            y += LABEL_PITCH;
        }
        resp
    } else {
        let tw = text_w(ui, &label) + 6.0;
        let (r, resp) = ui.allocate_exact_size(vec2(24.0 + tw + 10.0, 22.0), Sense::click());
        bg(ui, r, &resp, false, &t);
        icons::paint(ui.painter(), Rect::from_center_size(pos2(r.min.x + 12.0, r.center().y), vec2(17.0, 17.0)), icon, c, a);
        ui.painter().text(pos2(r.min.x + 24.0, r.center().y), Align2::LEFT_CENTER, &label, regular(11.5), text);
        icons::paint(ui.painter(), Rect::from_center_size(pos2(r.max.x - 6.0, r.center().y), vec2(DROPDOWN, DROPDOWN)), "dropdown", c, c);
        resp
    };
    let resp = resp.on_hover_text(label.replace('\n', " "));
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, on, label.replace('\n', " ")));
    if on {
        egui::Popup::menu(&resp).show(|ui| {
            ui.set_min_width(200.0);
            menu(ui, app);
        });
    }
}

/// A menu item that runs a command.
pub fn mi(ui: &mut Ui, app: &mut VisioApp, label: &str, id: &str, params: Value) {
    let on = enabled(app, id);
    if ui.add_enabled(on, egui::Button::new(tl(label))).clicked() {
        run_from_ribbon(app, id, params);
        ui.close();
    }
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

/// A ribbon group: content, a centred title below, an optional dialog launcher, and a divider.
pub fn group(ui: &mut Ui, title: &str, launcher: Option<&str>, app: &mut VisioApp, add: impl FnOnce(&mut Ui, &mut VisioApp)) {
    let t = Tokens::get(ui.ctx());
    let title = tl(title).to_string();
    let start = ui.cursor().min;
    let label_w = ui.fonts_mut(|f| f.layout_no_wrap(title.clone(), regular(11.0), t.group_label).size().x);
    let inner = ui.vertical(|ui| {
        ui.set_min_width(label_w + if launcher.is_some() { 22.0 } else { 10.0 });
        ui.allocate_ui_with_layout(vec2(ui.available_width(), CONTENT_H), egui::Layout::left_to_right(egui::Align::Min), |ui| {
            ui.spacing_mut().item_spacing = vec2(1.0, 1.0);
            add(ui, app);
        });
    });
    let r = inner.response.rect;
    let row = Rect::from_min_max(pos2(start.x, start.y + CONTENT_H), pos2(r.max.x, start.y + CONTENT_H + LABEL_H));
    ui.painter().text(pos2(row.center().x, row.center().y), Align2::CENTER_CENTER, &title, regular(11.0), t.group_label);
    if let Some(cmd) = launcher {
        let lr = Rect::from_center_size(pos2(row.max.x - 6.0, row.center().y), vec2(11.0, 11.0));
        let resp = ui.interact(lr, ui.scope_id().with(("launch", &title)), Sense::click());
        if resp.hovered() {
            ui.painter().rect_filled(lr.expand(2.0), 2.0, t.hover);
        }
        icons::paint(ui.painter(), lr, "launcher", t.text_dim, t.accent);
        if resp.on_hover_text(format!("{title} …")).clicked() {
            let _ = app.run(cmd, serde_json::json!({}));
        }
    }
    ui.add_space(5.0);
    let x = ui.cursor().min.x;
    ui.painter().line_segment([pos2(x, start.y + 4.0), pos2(x, start.y + CONTENT_H + LABEL_H - 4.0)], Stroke::new(1.0, t.border));
    ui.add_space(6.0);
}
