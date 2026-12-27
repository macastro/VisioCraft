//! The window's own title bar: the program icon, the Quick Access Toolbar, the drawing's name,
//! a mandala as ornament and the window buttons. Without a system frame, dragging the bar moves
//! the window, a double click maximizes it and the window's edges resize it.

use std::f32::consts::{PI, TAU};

use egui::{Align2, Color32, Painter, Pos2, Rect, Sense, Shape, Stroke, Ui, ViewportCommand, pos2, vec2};
use serde_json::json;

use crate::i18n::l;
use crate::settings::SEPARATOR;
use crate::theme::{Tokens, regular};
use crate::{VisioApp, icons, widgets};

/// Height of the title bar.
pub const TITLE_H: f32 = 48.0;
const BUTTON_W: f32 = 46.0;

/// The drawing's name for the title: the file's, or "Dibujo1" before it is saved.
pub fn document_name(app: &VisioApp) -> String {
    match &app.session.path {
        Some(p) => crate::prefs::name_and_folder(p).0,
        None => l("Drawing1", "Dibujo1").to_string(),
    }
}

pub fn show(app: &mut VisioApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    egui::Panel::top("title")
        .exact_size(TITLE_H)
        .show_separator_line(false)
        .frame(egui::Frame::NONE.fill(t.title_bar).inner_margin(egui::Margin { left: 12, right: 0, top: 0, bottom: 0 }))
        .show(ui, |ui| {
            let bar = ui.max_rect();
            // Under every button: moving and maximizing the window.
            let drag = ui.interact(bar, ui.scope_id().with("title-drag"), Sense::click_and_drag());
            if app.custom_frame {
                if drag.drag_started_by(egui::PointerButton::Primary) {
                    ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
                }
                if drag.double_clicked() {
                    let max = ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false));
                    ui.ctx().send_viewport_cmd(ViewportCommand::Maximized(!max));
                }
            }
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing = vec2(2.0, 0.0);
                let (ir, _) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::hover());
                app_mark(ui.painter(), ir, &t);
                ui.add_space(8.0);
                // The File page shows only the name, as it has every command itself.
                if !app.ui.backstage && !app.ui.prefs.settings.qat_below {
                    // The name and the window's buttons always have room.
                    let room = (bar.max.x - ui.cursor().min.x) * 0.6;
                    let list = buttons(app);
                    let most = ((room - 40.0) / 30.0).max(3.0) as usize;
                    for key in list.iter().take(most) {
                        quick_button(app, ui, &t, key);
                    }
                    customize(app, ui, &t);
                }
                ui.add_space(10.0);
                let name = format!("{}{} - VisioCraft", document_name(app), if app.session.dirty { " *" } else { "" });
                let buttons = if app.custom_frame { 3.0 * BUTTON_W } else { 0.0 };
                let room = (bar.max.x - buttons - ui.cursor().min.x - 12.0).max(40.0);
                let mut job = egui::text::LayoutJob::single_section(name, egui::text::TextFormat::simple(regular(13.0), t.on_title));
                job.wrap = egui::text::TextWrapping { max_width: room, max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
                let title = ui.painter().layout_job(job);
                let (tr, _) = ui.allocate_exact_size(title.size(), Sense::hover());
                ui.painter().galley(tr.min, title, t.on_title);
                if app.ui.prefs.ornament {
                    let band = Rect::from_min_max(pos2(tr.max.x + 32.0, bar.min.y), pos2(bar.max.x - buttons - 32.0, bar.max.y));
                    paint_mandala(&ui.painter_at(bar), band, t.mandala, t.mandala_warm);
                }
                if app.custom_frame {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                        window_buttons(ui, &t);
                    });
                }
            });
        });
}

/// The buttons of the quick access toolbar: everyone's and, after them, this drawing's own.
fn buttons(app: &VisioApp) -> Vec<String> {
    let mut list = app.ui.prefs.qat.clone();
    let own = app.session.path.as_ref().and_then(|p| app.ui.prefs.settings.qat_files.get(p));
    for k in own.into_iter().flatten() {
        if k == SEPARATOR || !list.contains(k) {
            list.push(k.clone());
        }
    }
    list
}

/// The quick access toolbar below the ribbon, when it was put there.
pub fn bar_below(app: &mut VisioApp, ui: &mut Ui) {
    let mut t = Tokens::get(ui.ctx());
    let fill = t.tab_strip;
    // The same buttons, on the colour of the ribbon's surroundings.
    (t.on_title, t.title_hover) = (t.icon, t.hover);
    egui::Panel::top("quick-access")
        .exact_size(30.0)
        .show_separator_line(false)
        .frame(egui::Frame::NONE.fill(fill).inner_margin(egui::Margin { left: 10, right: 10, top: 0, bottom: 3 }))
        .show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing = vec2(2.0, 0.0);
                let most = ((ui.available_width() - 40.0) / 30.0).max(3.0) as usize;
                for key in buttons(app).iter().take(most) {
                    quick_button(app, ui, &t, key);
                }
                customize(app, ui, &t);
            });
        });
}

/// The program's mark: two shapes joined by a connector.
fn app_mark(p: &Painter, r: Rect, t: &Tokens) {
    p.rect_filled(r.shrink(1.0), 4.0, t.on_title);
    let ink = crate::theme::APP_COLOR;
    let at = |x: f32, y: f32| r.min + vec2(x, y) * (r.width() / 22.0);
    p.rect_filled(Rect::from_min_max(at(4.5, 4.5), at(11.0, 9.5)), 1.0, ink);
    p.add(Shape::convex_polygon(vec![at(14.0, 10.8), at(18.2, 14.7), at(14.0, 18.6), at(9.8, 14.7)], ink, Stroke::NONE));
    p.add(Shape::line(vec![at(11.0, 7.0), at(14.0, 7.0), at(14.0, 11.0)], Stroke::new(1.4, ink)));
}

/// A narrow arrow on the title bar that opens a menu.
fn title_arrow(ui: &mut Ui, t: &Tokens, icon: &str, w: f32, on: bool) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(w, 26.0), Sense::click());
    if resp.hovered() && on {
        ui.painter().rect_filled(r, 4.0, t.title_hover);
    }
    let ink = if on { t.on_title } else { t.on_title.gamma_multiply(0.45) };
    icons::paint(ui.painter(), Rect::from_center_size(r.center(), vec2(12.0, 12.0)), icon, ink, ink);
    resp
}

/// The last changes, to take back several at once.
fn undo_list(app: &mut VisioApp, ui: &mut Ui, t: &Tokens) {
    let spanish = crate::i18n::language() == "es";
    let labels: Vec<String> = app
        .session
        .undo_labels(20)
        .into_iter()
        .map(|en| {
            let c = app.session.registry.all().iter().find(|c| c.label == en).filter(|_| spanish);
            c.map_or(en, |c| c.label_es).replace('\n', " ")
        })
        .collect();
    let name = l("Undo several changes", "Deshacer varios cambios");
    let resp = title_arrow(ui, t, "dropdown", 14.0, !labels.is_empty());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, !labels.is_empty(), name));
    let resp = widgets::tooltip(app, resp, name, "", "ui.undoTimes");
    if labels.is_empty() {
        return;
    }
    egui::Popup::menu(&resp).show(|ui| {
        ui.set_min_width(220.0);
        for (i, label) in labels.iter().enumerate() {
            if widgets::menu_row(ui, if i == 0 { "undo" } else { "" }, label, "", true) {
                let _ = app.run("ui.undoTimes", json!({"times": i + 1}));
            }
        }
    });
}

/// Which buttons this bar holds.
fn customize(app: &mut VisioApp, ui: &mut Ui, t: &Tokens) {
    let name = l("Customize this toolbar", "Personalizar esta barra");
    let resp = title_arrow(ui, t, "quickAccess", 22.0, true);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    let resp = widgets::tooltip(app, resp, name, "", "qat");
    egui::Popup::menu(&resp).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        ui.set_min_width(210.0);
        for (id, _, en, es) in crate::prefs::QAT_CHOICES {
            let mut on = app.ui.prefs.qat.iter().any(|q| q == id);
            if ui.checkbox(&mut on, l(en, es)).changed() {
                if on {
                    app.ui.prefs.qat.push(id.to_string());
                } else {
                    app.ui.prefs.qat.retain(|q| q != id);
                }
            }
        }
        ui.separator();
        if widgets::menu_row(ui, "", l("More commands…", "Más comandos…"), "", true) {
            crate::options::open(app, crate::options::Page::QuickAccess);
        }
        let below = app.ui.prefs.settings.qat_below;
        let place =
            if below { l("Show above the ribbon", "Mostrar encima de la cinta") } else { l("Show below the ribbon", "Mostrar debajo de la cinta") };
        if widgets::menu_row(ui, "", place, "", true) {
            app.ui.prefs.settings.qat_below = !below;
        }
    });
}

fn quick_button(app: &mut VisioApp, ui: &mut Ui, t: &Tokens, key: &str) {
    if key == SEPARATOR {
        let (r, _) = ui.allocate_exact_size(vec2(7.0, 26.0), Sense::hover());
        ui.painter().vline(r.center().x, r.shrink2(vec2(0.0, 5.0)).y_range(), Stroke::new(1.0, t.on_title.gamma_multiply(0.5)));
        return;
    }
    let (icon, name) = crate::catalog::shown(app, key);
    let (id, params) = crate::catalog::split(key);
    let on = widgets::enabled(app, id);
    let (r, resp) = ui.allocate_exact_size(vec2(28.0, 26.0), Sense::click());
    if resp.hovered() && on {
        ui.painter().rect_filled(r, 4.0, t.title_hover);
    }
    let ink = if on { t.on_title } else { t.on_title.gamma_multiply(0.45) };
    icons::paint(ui.painter(), Rect::from_center_size(r.center(), vec2(17.0, 17.0)), &icon, ink, ink);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, on, &name));
    if widgets::tooltip(app, resp, &name, id, &crate::tips::key(id, &params)).clicked() && on {
        widgets::launch(app, id, params);
    }
    if key == "edit.undo" {
        undo_list(app, ui, t);
    }
}

/// Close, maximize or restore, minimize (right to left).
fn window_buttons(ui: &mut Ui, t: &Tokens) {
    let ctx = ui.ctx().clone();
    let max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
    for (icon, name, cmd) in [
        ("winClose", l("Close", "Cerrar"), ViewportCommand::Close),
        if max {
            ("winRestore", l("Restore", "Restaurar"), ViewportCommand::Maximized(false))
        } else {
            ("winMax", l("Maximize", "Maximizar"), ViewportCommand::Maximized(true))
        },
        ("winMin", l("Minimize", "Minimizar"), ViewportCommand::Minimized(true)),
    ] {
        let (r, resp) = ui.allocate_exact_size(vec2(BUTTON_W, TITLE_H), Sense::click());
        // The mandala never shows through the buttons.
        let fill = match (resp.hovered(), icon) {
            (true, "winClose") => Color32::from_rgb(0xC4, 0x2B, 0x1C),
            (true, _) => t.title_hover,
            _ => t.title_bar,
        };
        ui.painter().rect_filled(r, 0.0, fill);
        icons::paint(ui.painter(), Rect::from_center_size(r.center(), vec2(12.0, 12.0)), icon, t.on_title, t.on_title);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
        if resp.on_hover_text(name).clicked() {
            ctx.send_viewport_cmd(cmd);
        }
    }
}

/// The title bar's ornament, drawn in code: a mandala unrolled along the bar. Two bundles of
/// threads run without a break from end to end; each opens into nested petals and closes again,
/// and one opens where the other closes, so they weave a single lace with no gaps. The cool
/// bundle carries the drawing, the warm one lights it, and both fade at the ends of the band.
pub(crate) fn paint_mandala(p: &Painter, band: Rect, cool: Color32, warm: Color32) {
    if band.width() < 90.0 {
        return;
    }
    let h = band.height();
    let c = band.center();
    // Half a turn is one petal.
    let period = h * 6.4;
    let reach = h * 0.47;
    let fade_w = (band.width() * 0.16).max(1.0);
    let steps = (band.width() / 2.0).ceil() as usize;
    // Rings of petals, phase, colour and strength of each bundle.
    for (rings, phase, color, strength) in [(4, 0.0, cool, 0.85), (2, PI / 2.0, warm, 0.75)] {
        for i in 1..=rings {
            // The innermost ring keeps its distance from the axis, where threads would blur.
            let k = 0.25 + 0.75 * i as f32 / rings as f32;
            // Outer rings are firmer than those near the axis.
            let ink = color.gamma_multiply(strength * (0.45 + 0.55 * k));
            // Four threads per ring, mirrored both ways. Each ring crosses the axis a little
            // further than the one inside it, so a knot is a lattice and not a blot.
            for (side, lean) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
                let points: Vec<Pos2> = (0..=steps)
                    .map(|j| {
                        let x = band.min.x + band.width() * j as f32 / steps as f32;
                        let turn = TAU * (x - c.x) / period + phase + lean * 0.70 * k;
                        pos2(x, c.y + side * reach * k * turn.cos())
                    })
                    .collect();
                let (x0, x1) = (band.min.x, band.max.x);
                // One stroke whose colour depends on the place: no seams where it fades.
                let stroke = egui::epaint::PathStroke::new_uv(0.8, move |_, at| {
                    let edge = ((at.x - x0).min(x1 - at.x) / fade_w).clamp(0.0, 1.0);
                    ink.gamma_multiply(edge * edge * (3.0 - 2.0 * edge))
                });
                p.add(Shape::line(points, stroke));
            }
        }
    }
}

/// Without a system frame, the window's edges resize it.
pub fn resize_edges(ctx: &egui::Context) {
    use egui::{CursorIcon as C, ResizeDirection as D};
    if ctx.input(|i| i.viewport().maximized.unwrap_or(false) || i.viewport().fullscreen.unwrap_or(false)) {
        return;
    }
    let r = ctx.content_rect();
    let (e, k) = (5.0, 10.0);
    let (x0, x1, y0, y1) = (r.min.x, r.max.x, r.min.y, r.max.y);
    let z = |a: f32, b: f32, c: f32, d: f32| Rect::from_min_max(pos2(a, b), pos2(c, d));
    let zones = [
        (z(x0 + k, y0, x1 - k, y0 + e), D::North, C::ResizeNorth),
        (z(x0 + k, y1 - e, x1 - k, y1), D::South, C::ResizeSouth),
        (z(x0, y0 + k, x0 + e, y1 - k), D::West, C::ResizeWest),
        (z(x1 - e, y0 + k, x1, y1 - k), D::East, C::ResizeEast),
        (z(x0, y0, x0 + k, y0 + k), D::NorthWest, C::ResizeNorthWest),
        (z(x1 - k, y0, x1, y0 + k), D::NorthEast, C::ResizeNorthEast),
        (z(x0, y1 - k, x0 + k, y1), D::SouthWest, C::ResizeSouthWest),
        (z(x1 - k, y1 - k, x1, y1), D::SouthEast, C::ResizeSouthEast),
    ];
    egui::Area::new(egui::Id::unique("window-edges")).order(egui::Order::Foreground).fixed_pos(r.min).show(ctx, |ui| {
        for (i, (zone, dir, cursor)) in zones.into_iter().enumerate() {
            let resp = ui.interact(zone, egui::Id::unique(("window-edge", i)), Sense::drag());
            if resp.hovered() || resp.dragged() {
                ctx.set_cursor_icon(cursor);
            }
            if resp.drag_started() {
                ctx.send_viewport_cmd(ViewportCommand::BeginResize(dir));
            }
        }
    });
}

/// "Unsaved changes": Save, Don't Save or Cancel before the drawing is replaced or the window
/// closes.
pub fn unsaved_dialog(app: &mut VisioApp, ctx: &egui::Context) {
    if ctx.input(|i| i.viewport().close_requested()) && app.session.dirty && !app.closing {
        ctx.send_viewport_cmd(ViewportCommand::CancelClose);
        app.pending = Some(crate::Pending::Close);
    }
    let Some(what) = app.pending.clone() else { return };
    let name = document_name(app);
    let mut answer = None;
    let modal = egui::Modal::new(egui::Id::unique("unsaved")).show(ctx, |ui| {
        ui.set_width(380.0);
        ui.label(egui::RichText::new(l("Save your changes?", "¿Guardar los cambios?")).size(17.0).strong());
        ui.add_space(6.0);
        ui.label(format!("{} «{name}».", l("There are unsaved changes in", "Hay cambios sin guardar en")));
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            let t = Tokens::get(ui.ctx());
            if ui.add(egui::Button::new(egui::RichText::new(l("Save", "Guardar")).color(t.on_accent)).fill(t.accent)).clicked() {
                answer = Some(Some(true));
            }
            if ui.button(l("Don't Save", "No guardar")).clicked() {
                answer = Some(Some(false));
            }
            if ui.button(l("Cancel", "Cancelar")).clicked() {
                answer = Some(None);
            }
        });
    });
    if modal.should_close() {
        answer = Some(None);
    }
    match answer {
        None => {}
        Some(None) => app.pending = None,
        Some(Some(save)) => {
            app.pending = None;
            if save {
                if app.session.path.is_none() {
                    // Never saved: ask where, and stop here.
                    app.invoke("file.save");
                    return;
                }
                if app.run("file.save", json!({})).is_err() {
                    return;
                }
            }
            app.go(what, ctx);
        }
    }
}

/// Text centred in `r`, in bold if asked.
pub(crate) fn centred(p: &Painter, r: Rect, text: &str, size: f32, color: Color32, bold: bool) {
    let font = regular(size);
    if bold {
        // The interface font has one weight: drawn twice, a hair apart.
        p.text(r.center() - vec2(0.35, 0.0), Align2::CENTER_CENTER, text, font.clone(), color);
        p.text(r.center() + vec2(0.35, 0.0), Align2::CENTER_CENTER, text, font, color);
    } else {
        p.text(r.center(), Align2::CENTER_CENTER, text, font, color);
    }
}
