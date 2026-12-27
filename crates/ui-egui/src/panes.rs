//! The shapes panel (stencils with search and rendered thumbnails), the task panes on the
//! right, the page tabs and the status bar.

use std::collections::HashMap;

use egui::{Align2, Color32, Rect, Sense, Stroke, TextureHandle, Ui, pos2, vec2};
use serde_json::{Value, json};
use visiocraft_engine::Session;
use visiocraft_engine::doc::kurbo::Rect as PRect;
use visiocraft_engine::doc::{ShapeId, shape_bounds};
use visiocraft_render::{Paint, SceneOptions, View, build, rasterize};

use crate::canvas::MasterDrag;
use crate::i18n::tl;
use crate::theme::{Tokens, regular};
use crate::{Pane, VisioApp};

/// State of the panes (edit buffers, thumbnails).
#[derive(Default)]
pub struct PaneState {
    thumbs: HashMap<String, TextureHandle>,
    /// The theme and variant they were drawn with.
    thumbs_of: Option<(String, u32)>,
    pub data_mode: String,
    /// The columns chosen for a flowchart from a table.
    pub(crate) columns: std::collections::BTreeMap<&'static str, String>,
    pub cell_name: String,
    pub cell_formula: String,
    pub field_name: String,
    pub field_value: String,
    pub layer_name: String,
    templates: HashMap<&'static str, TextureHandle>,
    pub(crate) format: crate::panes_format::FormatState,
    pub(crate) fonts: crate::menus::FontList,
}

/// Pixels of a shape's picture, drawn at [`THUMB_SCALE`] times its size on screen.
const THUMB: (u32, u32) = (76, 64);
const THUMB_SCALE: f32 = 2.0;

impl PaneState {
    pub fn reset_textures(&mut self) {
        self.thumbs.clear();
        self.templates.clear();
        self.format.reset_textures();
        self.fonts.reset_textures();
        self.thumbs_of = None;
    }
}

/// Size in pixels of a template's preview.
const TEMPLATE_THUMB: (u32, u32) = (216, 216);

/// A template as it opens, drawn small. One is drawn per frame, so the page opens at once.
pub(crate) fn template_thumb(app: &mut VisioApp, ctx: &egui::Context, id: &'static str) -> Option<TextureHandle> {
    if let Some(t) = app.panes.templates.get(id) {
        return Some(t.clone());
    }
    let frame = ctx.cumulative_pass_nr();
    let key = egui::Id::unique("template-thumb-pass");
    if ctx.data(|d| d.get_temp::<u64>(key)) == Some(frame) {
        ctx.request_repaint();
        return None;
    }
    ctx.data_mut(|d| d.insert_temp(key, frame));
    let mut s = Session::new();
    s.run("file.new", &json!({"template": id})).ok()?;
    let page = s.page()?;
    let scene = build(&s.doc, page, &SceneOptions::default());
    let r = scene.content_bounds().unwrap_or(PRect::new(0.0, 0.0, page.width, page.height));
    let v = View::fit(r, TEMPLATE_THUMB.0, TEMPLATE_THUMB.1, 14.0);
    let pm = rasterize(&scene, &v, None)?;
    let img = egui::ColorImage::from_rgba_premultiplied([pm.width() as usize, pm.height() as usize], pm.data());
    let tex = ctx.load_texture(format!("template-{id}"), img, egui::TextureOptions::LINEAR);
    app.panes.templates.insert(id, tex.clone());
    Some(tex)
}

/// The picture of a shape of the galleries, once drawn.
pub(crate) fn thumb(app: &VisioApp, master: &str) -> Option<TextureHandle> {
    app.panes.thumbs.get(master).cloned()
}

/// The name of a gallery.
pub(crate) fn stencil_name(id: &str) -> &'static str {
    visiocraft_engine::doc::stencils::STENCILS.iter().find(|s| s.0 == id).map_or("", |(_, en, es)| crate::i18n::l(en, es))
}

pub(crate) fn build_thumbs(app: &mut VisioApp, ctx: &egui::Context) {
    // In the colours a shape will have when it is dropped.
    let look = (app.session.doc.theme.name.clone(), app.session.doc.theme.variant);
    if app.panes.thumbs_of.as_ref() == Some(&look) {
        return;
    }
    app.panes.thumbs_of = Some(look);
    let ids: Vec<String> = app.session.doc.masters.keys().cloned().collect();
    let mut s = Session::new();
    s.doc.theme = app.session.doc.theme.clone();
    let mut placed = Vec::new();
    for (i, m) in ids.iter().enumerate() {
        let x = (i % 12) as f64 * 12.0;
        let y = (i / 12) as f64 * 12.0;
        if let Ok(v) = s.run("shape.add", &json!({"master": m, "x": x, "y": y}))
            && let Some(id) = v.get("id").and_then(Value::as_u64)
        {
            let id = ShapeId(id);
            // At this size the outline would be thinner than a pixel.
            if s.shape(id).is_some_and(|x| x.cells.contains_key("FillForegnd")) {
                let side = s.num(id, "Width").max(s.num(id, "Height"));
                let _ = s.run("shape.setCell", &json!({"id": id.0, "name": "LineWeight", "value": side * 0.014}));
            }
            placed.push((m.clone(), id));
        }
    }
    let Some(page) = s.page() else { return };
    let scene = build(&s.doc, page, &SceneOptions { line_jumps: false, ..SceneOptions::default() });
    for (m, id) in placed {
        let Some(sh) = page.shape(id) else { continue };
        let mut r = shape_bounds(&s.doc, page, sh);
        if r.height() < 0.05 {
            r = PRect::new(r.x0, r.y0 - 0.3, r.x1, r.y1 + 0.3);
        }
        let v = View::fit(r, THUMB.0, THUMB.1, 3.0);
        let Some(pm) = rasterize(&scene, &v, None) else { continue };
        let img = egui::ColorImage::from_rgba_premultiplied([pm.width() as usize, pm.height() as usize], pm.data());
        app.panes.thumbs.insert(m.clone(), ctx.load_texture(format!("thumb-{m}"), img, egui::TextureOptions::LINEAR));
    }
}

/// The shapes panel on the left: its galleries and, below, the shapes of the chosen one.
pub fn shapes_panel(app: &mut VisioApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    if !app.ui.shapes_panel {
        // A strip to bring it back.
        egui::Panel::left("shapes-closed").exact_size(24.0).resizable(false).show_separator_line(false).frame(egui::Frame::NONE.fill(t.panel)).show(
            ui,
            |ui| {
                ui.add_space(8.0);
                let name = crate::i18n::l("Show the Shapes panel", "Mostrar el panel Formas");
                if crate::widgets::icon_button(ui, "chevronRight", name, "", 22.0, false).clicked() {
                    let _ = app.run("ui.shapesPanel", json!({"value": true}));
                }
            },
        );
        return;
    }
    build_thumbs(app, ui.ctx());
    let frame = egui::Frame::NONE.fill(t.panel).inner_margin(egui::Margin { left: 8, right: 6, top: 6, bottom: 4 });
    egui::Panel::left("shapes").resizable(true).default_size(264.0).size_range(170.0..=520.0).show_separator_line(false).frame(frame).show(
        ui,
        |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(tl("Shapes")).size(21.0).color(t.blue));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let name = crate::i18n::l("Hide this panel", "Ocultar este panel");
                    if crate::widgets::icon_button(ui, "chevronLeft", name, "", 22.0, false).clicked() {
                        let _ = app.run("ui.shapesPanel", json!({"value": false}));
                    }
                });
            });
            ui.add_space(8.0);
            if app.ui.prefs.settings.show_search {
                shape_search(app, ui, &t);
                ui.add_space(10.0);
            } else {
                app.ui.stencil_search.clear();
            }
            let es = crate::i18n::language() == "es";
            let q = app.ui.stencil_search.trim().to_lowercase();
            let words: Vec<&str> = q.split_whitespace().collect();
            let any = app.ui.prefs.settings.search_any;
            let mut list: Vec<Listed> = app
                .session
                .doc
                .masters
                .values()
                .filter(|m| {
                    if q.is_empty() {
                        return m.stencil == app.ui.stencil;
                    }
                    let has = |w: &&str| {
                        m.name.to_lowercase().contains(w)
                            || m.name_es.to_lowercase().contains(w)
                            || m.id.contains(w)
                            || m.keywords.iter().any(|k| k.to_lowercase().contains(w))
                    };
                    if any { words.iter().any(has) } else { words.iter().all(has) }
                })
                .map(|m| Listed { id: m.id.clone(), name: if es { m.name_es.clone() } else { m.name.clone() } })
                .collect();
            list.sort_by_key(|m| visiocraft_engine::doc::stencils::place(&m.id));
            if q.is_empty() {
                galleries(app, ui, &t);
                ui.add_space(6.0);
                ui.separator();
            }
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                if list.is_empty() {
                    ui.label(crate::i18n::l("There are no shapes here.", "Aquí no hay formas."));
                }
                master_grid(app, ui, &list);
            });
        },
    );
}

/// A shape of the panel.
struct Listed {
    id: String,
    name: String,
}

/// The search box: what to find, the galleries' menu and the magnifier (or a cross to clear).
fn shape_search(app: &mut VisioApp, ui: &mut Ui, t: &Tokens) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
    ui.painter().rect_filled(r, 3.0, t.ribbon);
    ui.painter().rect_stroke(r, 3.0, Stroke::new(1.0, t.edge), egui::StrokeKind::Inside);
    let field = Rect::from_min_max(r.min + vec2(3.0, 1.0), pos2(r.max.x - 50.0, r.max.y - 1.0));
    let edit = egui::TextEdit::singleline(&mut app.ui.stencil_search)
        .hint_text(tl("Search in shapes"))
        .frame(egui::Frame::NONE)
        .margin(egui::Margin::symmetric(3, 4));
    ui.put(field, edit);
    let slot = |k: f32| Rect::from_center_size(pos2(r.max.x - 13.0 - 23.0 * k, r.center().y), vec2(22.0, 22.0));
    let busy = !app.ui.stencil_search.is_empty();
    for (k, icon, name) in [
        (
            0.0,
            if busy { "close" } else { "search" },
            if busy { crate::i18n::l("Clear the search", "Borrar la búsqueda") } else { tl("Search in shapes") },
        ),
        (1.0, "chevronDown", tl("More shapes")),
    ] {
        let at = slot(k);
        let resp = ui.interact(at, ui.scope_id().with(("shape-search", icon)), Sense::click());
        if resp.hovered() {
            ui.painter().rect_filled(at.shrink(1.0), 3.0, t.hover);
        }
        crate::icons::paint(ui.painter(), Rect::from_center_size(at.center(), vec2(14.0, 14.0)), icon, t.icon, t.icon);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
        let resp = resp.on_hover_text(name);
        if k == 1.0 {
            egui::Popup::menu(&resp).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| more_shapes(app, ui));
        } else if resp.clicked() {
            app.ui.stencil_search.clear();
        }
    }
}

/// Every gallery, with a check on the listed ones.
fn more_shapes(app: &mut VisioApp, ui: &mut Ui) {
    ui.set_min_width(250.0);
    for (id, en, es) in visiocraft_engine::doc::stencils::STENCILS {
        let listed = app.ui.open_stencils.iter().any(|s| s == id);
        if crate::widgets::menu_row(ui, if listed { "check" } else { "" }, crate::i18n::l(en, es), "", true) {
            if !listed {
                app.ui.open_stencils.push(id.to_string());
            }
            app.ui.stencil = id.to_string();
            app.ui.stencil_search.clear();
        }
    }
}

/// The list of galleries; the chosen one in bold in a box, with a cross to take it off the list.
fn galleries(app: &mut VisioApp, ui: &mut Ui, t: &Tokens) {
    ui.spacing_mut().item_spacing.y = 1.0;
    let row = |ui: &mut Ui, name: &str, on: bool| {
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::click());
        if on {
            ui.painter().rect_filled(r, 4.0, t.ribbon);
            ui.painter().rect_stroke(r, 4.0, Stroke::new(1.0, t.border), egui::StrokeKind::Inside);
        } else if resp.hovered() {
            ui.painter().rect_filled(r, 4.0, t.hover);
        }
        for dx in if on { [0.0, 0.5] } else { [0.0, 0.0] } {
            ui.painter().text(pos2(r.min.x + 6.0 + dx, r.center().y), Align2::LEFT_CENTER, name, regular(12.5), t.text);
        }
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, name));
        (r, resp)
    };
    let (r, resp) = row(ui, tl("More shapes"), false);
    crate::icons::paint(ui.painter(), Rect::from_center_size(pos2(r.max.x - 12.0, r.center().y), vec2(11.0, 11.0)), "chevronRight", t.icon, t.icon);
    let side = egui::RectAlign::RIGHT_START;
    egui::Popup::menu(&resp).align(side).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| more_shapes(app, ui));
    let shown: Vec<String> = app.ui.open_stencils.clone();
    for id in shown {
        let Some((_, en, es)) = visiocraft_engine::doc::stencils::STENCILS.iter().find(|s| s.0 == id) else { continue };
        let on = app.ui.stencil == id;
        let (r, resp) = row(ui, crate::i18n::l(en, es), on);
        if resp.clicked() {
            app.ui.stencil = id.clone();
        }
        if on && app.ui.open_stencils.len() > 1 {
            let x = Rect::from_center_size(pos2(r.max.x - 13.0, r.center().y), vec2(18.0, 18.0));
            let close = ui.interact(x, ui.scope_id().with("close-gallery"), Sense::click());
            let ink = if close.hovered() { t.text } else { t.text_dim };
            crate::icons::paint(ui.painter(), Rect::from_center_size(x.center(), vec2(10.0, 10.0)), "close", ink, ink);
            let name = crate::i18n::l("Take this gallery off the list", "Quitar esta galería de la lista");
            close.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
            if close.on_hover_text(name).clicked() {
                app.ui.open_stencils.retain(|s| *s != id);
                app.ui.stencil = app.ui.open_stencils.first().cloned().unwrap_or_default();
            }
        }
    }
}

/// The name of a shape of the panel, with its drawing large if asked for.
fn shape_card(app: &VisioApp, resp: egui::Response, m: &Listed) -> egui::Response {
    let s = &app.ui.prefs.settings;
    let tex = app.panes.thumbs.get(&m.id).filter(|_| s.shape_preview).cloned();
    if !s.shapes_tips && tex.is_none() {
        return resp;
    }
    let name = s.shapes_tips.then(|| m.name.clone());
    resp.on_hover_ui(move |ui| {
        if let Some(tex) = tex {
            // On paper: the shapes are drawn for a white page.
            egui::Frame::NONE.fill(Color32::WHITE).corner_radius(4.0).inner_margin(6.0).show(ui, |ui| {
                ui.image((tex.id(), vec2(THUMB.0 as f32, THUMB.1 as f32) * 1.25));
            });
        }
        if let Some(n) = name {
            ui.label(n);
        }
    })
}

/// Shapes in columns: the drawing at the left and its name beside it.
fn master_grid(app: &mut VisioApp, ui: &mut Ui, list: &[Listed]) {
    let t = Tokens::get(ui.ctx());
    // Room for the letters and lines asked for beside each drawing.
    let (chars, lines) = (app.ui.prefs.settings.label_chars, app.ui.prefs.settings.label_lines);
    let cols = ((ui.available_width() / (42.0 + 6.33 * chars as f32)).floor() as usize).max(1);
    let cell = vec2((ui.available_width() - 4.0) / cols as f32, 39.0 + 15.0 * lines.saturating_sub(2) as f32);
    ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
    for line in list.chunks(cols) {
        ui.horizontal(|ui| {
            for m in line {
                let (r, resp) = ui.allocate_exact_size(cell, Sense::click_and_drag());
                if !ui.is_rect_visible(r) {
                    continue;
                }
                if resp.hovered() {
                    ui.painter().rect_filled(r, 4.0, t.hover);
                }
                if let Some(tex) = app.panes.thumbs.get(&m.id) {
                    let ir = Rect::from_center_size(pos2(r.min.x + 19.0, r.center().y), vec2(THUMB.0 as f32, THUMB.1 as f32) / THUMB_SCALE);
                    ui.painter().image(tex.id(), ir, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                }
                let mut job = egui::text::LayoutJob::single_section(m.name.clone(), egui::text::TextFormat::simple(regular(12.0), t.text));
                job.wrap = egui::text::TextWrapping {
                    max_width: cell.x - 42.0,
                    max_rows: lines as usize,
                    break_anywhere: false,
                    overflow_character: Some('…'),
                };
                let g = ui.painter().layout_job(job);
                ui.painter().galley(pos2(r.min.x + 40.0, r.center().y - g.size().y / 2.0), g, t.text);
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &m.name));
                let resp = shape_card(app, resp, m);
                resp.dnd_set_drag_payload(MasterDrag(m.id.clone()));
                if resp.clicked() {
                    // Click: add next to the drawing (a drag puts it where it is dropped).
                    let _ = app.run("shape.add", json!({"master": m.id}));
                }
            }
        });
    }
}

/// Page tabs along the bottom of the canvas and, at their right, its horizontal scroll bar.
pub fn page_tabs(app: &mut VisioApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    let frame = egui::Frame::NONE.fill(t.ribbon).inner_margin(egui::Margin { left: 10, right: 2, top: 0, bottom: 0 });
    egui::Panel::bottom("pages").exact_size(28.0).show_separator_line(false).frame(frame).show(ui, |ui| {
        let full = ui.max_rect();
        let room = (full.width() * 0.62).max(full.width() - 460.0).max(120.0);
        let bar = Rect::from_min_max(pos2(full.min.x + room, full.min.y + 7.0), pos2(full.max.x - 2.0, full.max.y - 7.0));
        let tabs = Rect::from_min_max(full.min, pos2(bar.min.x - 14.0, full.max.y));
        for k in -1..=1 {
            ui.painter().circle_filled(pos2(bar.min.x - 7.0, full.center().y + 4.0 * k as f32), 1.0, t.text_dim);
        }
        crate::canvas::scroll_bar(app, ui, bar, false);
        let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(tabs).layout(egui::Layout::left_to_right(egui::Align::Center)));
        ui.spacing_mut().item_spacing.x = 2.0;
        // The list of pages and the button to add one stay in view: only the tabs scroll.
        let all = crate::i18n::l("All", "Todos");
        let all_w = ui.fonts_mut(|f| f.layout_no_wrap(all.to_string(), regular(12.5), t.text).size().x) + 30.0;
        let room = (tabs.width() - all_w - PAGE_BUTTONS).max(40.0);
        // The tab of the page in view is brought into sight when the page, the tabs or the room change.
        let now = (app.session.page, app.session.doc.pages.len(), room.round() as i32);
        let seen = ui.scope_id().with("page-in-view");
        let bring = ui.data(|d| d.get_temp(seen)) != Some(now);
        ui.data_mut(|d| d.insert_temp(seen, now));
        // The wheel moves the tabs too, without Shift.
        ui.style_mut().always_scroll_the_only_direction = true;
        egui::ScrollArea::horizontal().max_width(room).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(
            &mut ui,
            |ui| {
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    tabs_row(app, ui, &t, bring);
                });
            },
        );
        page_buttons(app, &mut ui, &t, all, all_w);
    });
}

/// Two separators, the button to add a page and the gaps between them.
const PAGE_BUTTONS: f32 = 48.0;

fn tabs_row(app: &mut VisioApp, ui: &mut Ui, t: &Tokens, bring: bool) {
    let pages: Vec<(u32, String, bool)> = app.session.doc.pages.iter().map(|p| (p.id, p.name.clone(), p.background)).collect();
    for (id, name, bg) in &pages {
        if app.ui.page_name.as_ref().is_some_and(|(p, _)| p == id) {
            rename_tab(app, ui);
            continue;
        }
        let label = if *bg { format!("[{name}]") } else { name.clone() };
        let on = *id == app.session.page;
        let w = ui.fonts_mut(|f| f.layout_no_wrap(label.clone(), regular(12.5), t.text).size().x) + 18.0;
        let (r, resp) = ui.allocate_exact_size(vec2(w, 27.0), Sense::click());
        #[cfg(test)]
        crate::widgets::PAGE_TABS.with(|v| v.borrow_mut().push((format!("tab {id}"), r)));
        if on && bring {
            resp.scroll_to_me_animation(None, egui::style::ScrollAnimation::none());
        }
        if resp.hovered() && !on {
            ui.painter().rect_filled(r.shrink2(vec2(0.0, 3.0)), 3.0, t.hover);
        }
        crate::titlebar::centred(ui.painter(), r, &label, 12.5, t.text, on);
        if on {
            let u = Rect::from_center_size(pos2(r.center().x, r.max.y - 4.0), vec2(w - 14.0, 2.0));
            ui.painter().rect_filled(u, 1.0, t.blue);
        }
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, on, &label));
        if resp.clicked() {
            go_to_page(app, *id);
        }
        if resp.double_clicked() {
            app.ui.page_name = Some((*id, name.clone()));
        }
        resp.context_menu(|ui| {
            if ui.button(crate::i18n::l("Rename", "Cambiar nombre")).clicked() {
                app.ui.page_name = Some((*id, name.clone()));
                ui.close();
            }
            if ui.button(tl("Duplicate")).clicked() {
                let _ = app.run("page.duplicate", json!({"id": id}));
                ui.close();
            }
            if ui.button(tl("Delete")).clicked() {
                let _ = app.run("page.delete", json!({"id": id}));
                ui.close();
            }
        });
    }
}

/// Every page, to find one when the tabs don't fit, and the button that adds one.
fn page_buttons(app: &mut VisioApp, ui: &mut Ui, t: &Tokens, all: &str, w: f32) {
    let pages: Vec<(u32, String)> = app.session.doc.pages.iter().map(|p| (p.id, p.name.clone())).collect();
    ui.separator();
    let (r, resp) = ui.allocate_exact_size(vec2(w, 24.0), Sense::click());
    #[cfg(test)]
    crate::widgets::PAGE_TABS.with(|v| v.borrow_mut().push(("all pages".into(), r)));
    if resp.hovered() {
        ui.painter().rect_filled(r, 3.0, t.hover);
    }
    ui.painter().text(pos2(r.min.x + 6.0, r.center().y), Align2::LEFT_CENTER, all, regular(12.5), t.text);
    let c = pos2(r.max.x - 11.0, r.center().y);
    ui.painter().add(egui::Shape::convex_polygon(vec![c + vec2(-4.0, 2.5), c + vec2(0.0, -2.5), c + vec2(4.0, 2.5)], t.blue, Stroke::NONE));
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, crate::i18n::l("All the pages", "Todas las páginas")));
    egui::Popup::menu(&resp).align(egui::RectAlign::TOP_START).show(|ui| {
        ui.set_min_width(200.0);
        egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
            for (id, name) in &pages {
                if crate::widgets::menu_row(ui, if *id == app.session.page { "check" } else { "" }, name, "", true) {
                    go_to_page(app, *id);
                }
            }
        });
    });
    ui.separator();
    let add = crate::widgets::icon_button(ui, "plus", tl("Add page"), "", 22.0, false);
    #[cfg(test)]
    crate::widgets::PAGE_TABS.with(|v| v.borrow_mut().push(("add page".into(), add.rect)));
    if add.clicked() {
        let _ = app.run("page.add", json!({}));
        app.canvas.fit_next = true;
    }
}

fn go_to_page(app: &mut VisioApp, id: u32) {
    let _ = app.run("page.select", json!({"id": id}));
    app.canvas.fit_next = true;
}

/// The tab whose name is being written: Enter or a click elsewhere keeps it, Esc does not.
fn rename_tab(app: &mut VisioApp, ui: &mut Ui) {
    let Some((id, mut name)) = app.ui.page_name.take() else { return };
    let r = ui.add(egui::TextEdit::singleline(&mut name).id(egui::Id::unique("page-name")).desired_width(150.0).char_limit(200));
    if r.lost_focus() {
        if !ui.input(|i| i.key_pressed(egui::Key::Escape)) && !name.trim().is_empty() {
            let _ = app.run("page.rename", json!({"id": id, "name": name}));
        }
        return;
    }
    if !r.has_focus() {
        r.scroll_to_me(None);
    }
    r.request_focus();
    app.ui.page_name = Some((id, name));
}

/// The status bar.
pub fn status_bar(app: &mut VisioApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    egui::Panel::bottom("status").exact_size(24.0).frame(egui::Frame::NONE.fill(t.status_bar).inner_margin(egui::Margin::symmetric(8, 2))).show(
        ui,
        |ui| {
            ui.horizontal_centered(|ui| {
                let pages = app.session.doc.pages.iter().filter(|p| !p.background).count();
                let idx = app.session.doc.pages.iter().position(|p| p.id == app.session.page).map(|i| i + 1).unwrap_or(1);
                let place = if crate::i18n::language() == "es" { format!("{idx} de {pages} Página") } else { format!("Page {idx} of {pages}") };
                ui.label(place);
                ui.separator();
                if let Some(id) = app.selected() {
                    // In the millimetres of the rulers.
                    let mm = |v: f64| (v.abs() * 254.0).round() / 10.0;
                    let (w, h) = (mm(app.session.num(id, "Width")), mm(app.session.num(id, "Height")));
                    let rad = app.ui.prefs.settings.angle_unit == "rad";
                    let angle = app.session.num(id, "Angle");
                    let turn = if rad { (angle * 1000.0).round() / 1000.0 } else { (angle.to_degrees() * 10.0).round() / 10.0 };
                    let turn = if turn == 0.0 { 0.0 } else { turn };
                    ui.label(format!("{}: {w} mm", tl("Width")));
                    ui.label(format!("{}: {h} mm", tl("Height")));
                    ui.label(format!("{}: {turn} {}", tl("Angle"), if rad { "rad" } else { crate::i18n::l("deg", "grad") }));
                    ui.separator();
                }
                let lang = ui.add(egui::Button::new(crate::i18n::l("English", "Español (España)")).frame(false));
                egui::Popup::menu(&lang).align(egui::RectAlign::TOP_START).show(|ui| {
                    for (name, code) in [("Español", "es"), ("English", "en")] {
                        crate::widgets::mi(ui, app, name, "ui.language", json!({"language": code}));
                    }
                });
                let recording = app.recording.is_some();
                let name = if recording {
                    crate::i18n::l("Stop recording", "Detener la grabación")
                } else {
                    crate::i18n::l("Record a macro", "Grabar una macro")
                };
                let about = crate::tips::about("ui.macroRecord").unwrap_or("");
                if crate::widgets::icon_button(ui, "macroRecord", name, about, 22.0, recording).clicked() {
                    let _ = app.run("ui.macroRecord", json!({}));
                }
                ui.separator();
                ui.label(format!("{} {}", app.session.page().map(|p| p.shapes.len()).unwrap_or(0), tl("shapes")));
                if let Some(p) = app.canvas.cursor {
                    ui.separator();
                    ui.label(format!("x {:.0}  y {:.0} mm", p.x * 25.4, p.y * 25.4));
                }
                #[cfg(not(target_arch = "wasm32"))]
                if let Some(end) = app.session.doc.board.timer_end {
                    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(end);
                    let left = (end - now).max(0.0);
                    ui.separator();
                    ui.colored_label(
                        if left < 30.0 { t.red } else { t.text },
                        format!("{} {:02}:{:02}", tl("Timer"), (left / 60.0) as u32, (left % 60.0) as u32),
                    );
                    ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
                }
                if app.session.doc.board.voting {
                    ui.separator();
                    ui.colored_label(t.green, format!("{} ({})", tl("Vote"), app.session.doc.board.votes_per_person));
                }
                if !app.ui.status.is_empty() {
                    ui.separator();
                    let ink = if app.ui.status == app.ui.error { t.red } else { t.text };
                    ui.add(egui::Label::new(egui::RichText::new(&app.ui.status).color(ink)).truncate()).on_hover_text(&app.ui.status);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    zoom_controls(app, ui, &t);
                });
            });
        },
    );
}

/// At the right end of the status bar (right to left): percentage, zoom, and three views.
fn zoom_controls(app: &mut VisioApp, ui: &mut Ui, t: &Tokens) {
    let pct = app.canvas.scale / crate::canvas::PX_PER_IN * 100.0;
    let label = ui.add_sized([46.0, 20.0], egui::Button::new(format!("{pct:.0} %")).frame(false)).on_hover_text(tl("Zoom"));
    if label.clicked() {
        let _ = app.run("ui.zoomDialog", json!({}));
    }
    if crate::widgets::icon_button(ui, "plus", tl("Zoom in"), "", 20.0, false).clicked() {
        app.canvas.zoom_by(1.1);
    }
    // 10 % to 800 %, with 100 % marked.
    let (r, resp) = ui.allocate_exact_size(vec2(104.0, 20.0), Sense::click_and_drag());
    let at = |p: f64| r.min.x + 5.0 + (r.width() - 10.0) * ((p.clamp(10.0, 800.0) / 10.0).ln() / 80f64.ln()) as f32;
    ui.painter().line_segment([pos2(r.min.x, r.center().y), pos2(r.max.x, r.center().y)], Stroke::new(1.0, t.edge));
    ui.painter().line_segment([pos2(at(100.0), r.center().y - 4.0), pos2(at(100.0), r.center().y + 4.0)], Stroke::new(1.0, t.edge));
    ui.painter().rect_filled(
        Rect::from_center_size(pos2(at(pct), r.center().y), vec2(4.5, 11.0)),
        1.0,
        if resp.hovered() || resp.dragged() { t.accent } else { t.icon },
    );
    if (resp.clicked() || resp.dragged())
        && let Some(p) = resp.interact_pointer_pos()
    {
        let k = f64::from((p.x - r.min.x - 5.0) / (r.width() - 10.0)).clamp(0.0, 1.0);
        app.canvas.zoom_to(10.0 * (k * 80f64.ln()).exp() / 100.0 * crate::canvas::PX_PER_IN);
    }
    resp.widget_info(|| egui::WidgetInfo::slider(true, pct, tl("Zoom")));
    if crate::widgets::icon_button(ui, "minus", tl("Zoom out"), "", 20.0, false).clicked() {
        app.canvas.zoom_by(1.0 / 1.1);
    }
    ui.add_space(8.0);
    for (icon, name, id, on) in [
        ("present", "Presentation\nMode", "present.start", false),
        ("navPane", "Pan & Zoom", "view.panZoom", app.session.view.pan_zoom),
        ("fitWindow", "Fit to window", "ui.zoomFit", false),
    ] {
        let about = crate::tips::about(id).unwrap_or("");
        if crate::widgets::icon_button(ui, icon, &tl(name).replace('\n', " "), about, 22.0, on).clicked() {
            let _ = app.run(id, json!({}));
        }
    }
}

/// The bar shown while presenting frames.
pub fn presentation_bar(app: &mut VisioApp, ui: &mut Ui) {
    egui::Panel::top("present").exact_size(34.0).frame(egui::Frame::NONE.fill(Color32::from_gray(20)).inner_margin(6.0)).show(ui, |ui| {
        ui.horizontal_centered(|ui| {
            let n = visiocraft_engine::cmd::board::slides(&app.session).len();
            let i = app.session.view.presenting.unwrap_or(0);
            if ui.button("<").clicked() {
                let _ = app.run("present.prev", json!({}));
            }
            ui.colored_label(Color32::WHITE, format!("{} / {n}", i + 1));
            if ui.button(">").clicked() {
                let _ = app.run("present.next", json!({}));
            }
            if ui.button(tl("Close")).clicked() {
                let _ = app.run("present.stop", json!({}));
            }
        });
    });
}

/// Find & replace bar (Ctrl+F).
pub fn find_bar(app: &mut VisioApp, ctx: &egui::Context) {
    let Some(mut text) = app.ui.find.clone() else { return };
    let mut open = true;
    egui::Window::new(tl("Find")).open(&mut open).collapsible(false).resizable(false).default_pos(pos2(400.0, 160.0)).show(ctx, |ui| {
        ui.horizontal(|ui| {
            ui.text_edit_singleline(&mut text);
            if ui.button(tl("Find")).clicked() && !text.is_empty() {
                let _ = app.run("edit.replace", json!({"find": text}));
            }
        });
        ui.horizontal(|ui| {
            ui.label("→");
            ui.text_edit_singleline(&mut app.ui.replace_with);
            if ui.button(crate::i18n::l("Replace all", "Reemplazar todo")).clicked() && !text.is_empty() {
                let rep = app.ui.replace_with.clone();
                let _ = app.run("edit.replace", json!({"find": text, "replace": rep}));
            }
        });
    });
    app.ui.find = if open { Some(text) } else { None };
}

fn heading(ui: &mut Ui, s: &str) {
    ui.label(egui::RichText::new(tl(s)).strong().size(14.0));
    ui.add_space(4.0);
}

fn shape_pane(app: &mut VisioApp, ui: &mut Ui) {
    heading(ui, "Size & Position");
    let Some(id) = app.selected() else {
        ui.label(tl("Nothing selected"));
        return;
    };
    let vals = [("PinX", "X"), ("PinY", "Y"), ("Width", "Width"), ("Height", "Height")].map(|(c, l)| (c, l, app.session.num(id, c)));
    let mut angle = app.session.num(id, "Angle").to_degrees();
    egui::Grid::new("sizepos").num_columns(2).show(ui, |ui| {
        for (cell, label, v) in &vals {
            ui.label(tl(label));
            let mut mm = *v * 25.4;
            if ui.add(egui::DragValue::new(&mut mm).speed(0.25).suffix(" mm").max_decimals(2)).changed() {
                let _ = app.run("shape.setCell", json!({"id": id.0, "name": cell, "value": mm / 25.4}));
            }
            ui.end_row();
        }
        ui.label(tl("Angle"));
        let rad = app.ui.prefs.settings.angle_unit == "rad";
        let mut shown = if rad { angle.to_radians() } else { angle };
        let (speed, suffix) = if rad { (0.02, " rad") } else { (1.0, "°") };
        if ui.add(egui::DragValue::new(&mut shown).speed(speed).suffix(suffix)).changed() {
            angle = if rad { shown.to_degrees() } else { shown };
            let _ = app.run("shape.rotate", json!({"ids": [id.0], "degrees": angle}));
        }
        ui.end_row();
    });
    ui.separator();
    heading(ui, "Shape Data");
    let props: Vec<(String, String)> = app
        .session
        .shape(id)
        .map(|s| s.props().map(|(k, _)| (k.to_string(), app.session.doc.value(s, &format!("Prop.{k}")).text())).collect())
        .unwrap_or_default();
    egui::Grid::new("props").num_columns(2).striped(true).show(ui, |ui| {
        for (k, v) in props {
            ui.label(&k);
            let mut v2 = v.clone();
            if ui.text_edit_singleline(&mut v2).lost_focus() && v2 != v {
                let _ = app.run("shape.setData", json!({"ids": [id.0], "name": k, "value": v2}));
            }
            ui.end_row();
        }
    });
    ui.horizontal(|ui| {
        ui.add(egui::TextEdit::singleline(&mut app.panes.field_name).hint_text(tl("Name")).desired_width(80.0));
        ui.add(egui::TextEdit::singleline(&mut app.panes.field_value).hint_text(tl("Value")).desired_width(80.0));
        if ui.button("+").on_hover_text(tl("Add field")).clicked() && !app.panes.field_name.trim().is_empty() {
            let (n, v) = (app.panes.field_name.clone(), app.panes.field_value.clone());
            let _ = app.run("shape.setData", json!({"ids": [id.0], "name": n, "value": v}));
            app.panes.field_name.clear();
            app.panes.field_value.clear();
        }
    });
}

fn sheet_pane(app: &mut VisioApp, ui: &mut Ui) {
    heading(ui, "Shape Sheet");
    match app.selected() {
        Some(id) => sheet_of(app, ui, id),
        None => {
            ui.label(tl("Nothing selected"));
        }
    }
}

/// Sheets in windows of their own (File › Options: all in the same window or not).
pub(crate) fn sheet_windows(app: &mut VisioApp, ctx: &egui::Context) {
    for id in app.ui.sheets.clone() {
        let id = ShapeId(id);
        let mut open = app.session.shape(id).is_some();
        if open {
            let text: String = app.session.shape(id).map(|s| app.session.doc.text(s).chars().take(30).collect()).unwrap_or_default();
            let title = format!("{} — {} {}", tl("Shape Sheet"), id, text.replace('\n', " "));
            egui::Window::new(title).id(egui::Id::unique(("sheet-window", id.0))).open(&mut open).default_size([330.0, 420.0]).show(ctx, |ui| {
                sheet_of(app, ui, id);
            });
        }
        if !open {
            app.ui.sheets.retain(|x| *x != id.0);
        }
    }
}

/// What a cell holds, as it is edited: lengths of text and angles in the units of the options.
fn cell_text(app: &VisioApp, name: &str, c: &Value) -> String {
    if let Some(f) = c.get("formula").and_then(Value::as_str) {
        return format!("={f}");
    }
    let v = c.get("value").and_then(Value::as_str).unwrap_or("").to_string();
    let factor = |u: &str| match u {
        "pt" => 72.0,
        "mm" => 25.4,
        "px" => 96.0,
        "deg" => 180.0 / std::f64::consts::PI,
        _ => 1.0,
    };
    match (crate::settings::default_unit(name, &app.ui.prefs.settings), v.parse::<f64>()) {
        (Some(u), Ok(n)) => format!("{} {u}", (n * factor(u) * 1e4).round() / 1e4),
        _ => v,
    }
}

/// Functions and cells that begin as the last word of a formula.
fn completions(formula: &str, cells: &[String]) -> Vec<String> {
    let start = formula.rfind(|c: char| !(c.is_alphanumeric() || matches!(c, '.' | '_'))).map_or(0, |i| i + 1);
    let word = formula.get(start..).unwrap_or("").to_uppercase();
    if word.is_empty() || word.starts_with(|c: char| c.is_ascii_digit()) {
        return Vec::new();
    }
    let functions = visiocraft_cells::parse::FUNCS.iter().map(|f| format!("{}(", f.0));
    let mut out: Vec<String> =
        functions.chain(cells.iter().cloned()).filter(|n| n.to_uppercase().starts_with(&word) && n.to_uppercase() != word).collect();
    out.sort();
    out.dedup();
    out.truncate(6);
    let head = formula.get(..start).unwrap_or("");
    out.into_iter().map(|n| format!("{head}{n}")).collect()
}

fn sheet_of(app: &mut VisioApp, ui: &mut Ui, id: ShapeId) {
    let Ok(v) = app.session.run("sheet.get", &json!({"id": id.0})) else { return };
    let sections = v.get("sections").and_then(Value::as_object).cloned().unwrap_or_default();
    let mut pick = |app: &mut VisioApp, name: &str, c: &Value| {
        app.panes.cell_name = name.to_string();
        app.panes.cell_formula = cell_text(app, name, c);
    };
    let cell_row = |ui: &mut Ui, app: &mut VisioApp, name: &str, c: &Value, pick: &mut dyn FnMut(&mut VisioApp, &str, &Value)| {
        ui.label(egui::RichText::new(name).monospace().size(11.0));
        let value = c.get("value").and_then(Value::as_str).unwrap_or("");
        let local = c.get("local").and_then(Value::as_bool).unwrap_or(false);
        let shown = match c.get("formula").and_then(Value::as_str) {
            Some(f) => format!("={f}"),
            None => value.to_string(),
        };
        let color = if local { Color32::from_rgb(0x1F, 0x4F, 0xA0) } else { Color32::from_gray(110) };
        if ui.add(egui::Button::new(egui::RichText::new(shown).size(10.5).color(color)).frame(false)).on_hover_text(value).clicked() {
            pick(app, name, c);
        }
        ui.end_row();
    };
    egui::ScrollArea::vertical().max_height((ui.available_height() - 130.0).max(120.0)).show(ui, |ui| {
        let order = [
            "Shape Transform",
            "User",
            "Prop",
            "Controls",
            "Connections",
            "Actions",
            "Fill Format",
            "Line Format",
            "Character",
            "Paragraph",
            "Text Block",
            "Protection",
            "Miscellaneous",
        ];
        for sec in order {
            let Some(cells) = sections.get(sec).and_then(Value::as_object) else { continue };
            egui::CollapsingHeader::new(format!("{} ({})", tl(sec), cells.len())).default_open(sec == "Shape Transform" || sec == "Prop").show(
                ui,
                |ui| {
                    egui::Grid::new(("sheet", sec)).num_columns(2).striped(true).show(ui, |ui| {
                        for (name, c) in cells {
                            cell_row(ui, app, name, c, &mut pick);
                        }
                    });
                    if matches!(sec, "User" | "Prop" | "Controls" | "Connections") && ui.small_button(format!("+ {}", tl("Insert Row"))).clicked() {
                        let n = cells.len() + 1;
                        let _ = app.run("sheet.addRow", json!({"id": id.0, "section": sec, "name": format!("Row_{n}")}));
                    }
                },
            );
        }
        let geo = sections.get("Geometry").and_then(Value::as_array).cloned().unwrap_or_default();
        for g in &geo {
            let sec = g.get("section").and_then(Value::as_str).unwrap_or("Geometry");
            egui::CollapsingHeader::new(sec).id_salt(sec).show(ui, |ui| {
                egui::Grid::new(("geo", sec)).num_columns(2).striped(true).show(ui, |ui| {
                    for row in g.get("rows").and_then(Value::as_array).cloned().unwrap_or_default() {
                        let r = row.get("row").and_then(Value::as_u64).unwrap_or(0);
                        let kind = row.get("kind").and_then(Value::as_str).unwrap_or("");
                        ui.label(egui::RichText::new(format!("{r} {kind}")).strong().size(11.0));
                        if ui.small_button("−").on_hover_text(tl("Delete Row")).clicked() {
                            let _ = app.run("sheet.deleteRow", json!({"id": id.0, "section": sec, "row": r}));
                        }
                        ui.end_row();
                        for p in ["X", "Y", "A", "B", "C", "D"] {
                            if let Some(c) = row.get(p) {
                                cell_row(ui, app, &format!("{sec}.{p}{r}"), c, &mut pick);
                            }
                        }
                    }
                });
                if ui.small_button(format!("+ {}", tl("Insert Row"))).clicked() {
                    let _ = app.run("sheet.addRow", json!({"id": id.0, "section": sec, "kind": "LineTo"}));
                }
            });
        }
        if ui.small_button(format!("+ {}", tl("Geometry"))).clicked() {
            let _ = app.run("sheet.addRow", json!({"id": id.0, "section": "Geometry", "kind": "LineTo", "cells": {"X": "=Width", "Y": "=Height"}}));
        }
    });
    ui.separator();
    ui.horizontal(|ui| {
        ui.add(egui::TextEdit::singleline(&mut app.panes.cell_name).hint_text(tl("Name")).desired_width(100.0));
        ui.add(egui::TextEdit::singleline(&mut app.panes.cell_formula).hint_text(tl("Formula")).desired_width(140.0));
        if ui.button("OK").clicked() && !app.panes.cell_name.is_empty() {
            let (n, f) = (app.panes.cell_name.clone(), app.panes.cell_formula.clone());
            let mut f = f.strip_prefix('=').unwrap_or(&f).trim().to_string();
            // A bare number is in the units of the options.
            if let (Some(u), Ok(_)) = (crate::settings::default_unit(&n, &app.ui.prefs.settings), f.parse::<f64>()) {
                f = format!("{f} {u}");
            }
            let _ = app.run("shape.setCell", json!({"id": id.0, "name": n, "formula": f}));
        }
    });
    if app.ui.prefs.settings.complete_formulas {
        let cells: Vec<String> = sections.values().filter_map(Value::as_object).flat_map(|o| o.keys().cloned()).collect();
        let list = completions(&app.panes.cell_formula, &cells);
        ui.horizontal_wrapped(|ui| {
            for whole in list {
                let start = whole.rfind(|c: char| !(c.is_alphanumeric() || matches!(c, '.' | '_' | '('))).map_or(0, |i| i + 1);
                if ui.small_button(whole.get(start..).unwrap_or(&whole)).clicked() {
                    app.panes.cell_formula = whole;
                }
            }
        });
    }
}

fn layers_pane(app: &mut VisioApp, ui: &mut Ui) {
    heading(ui, "Layers");
    let layers = app.session.page().map(|p| p.layers.clone()).unwrap_or_default();
    for (i, l) in layers.iter().enumerate() {
        ui.horizontal(|ui| {
            let mut vis = l.visible;
            if ui.checkbox(&mut vis, "").on_hover_text(tl("Visible")).changed() {
                let _ = app.run("layer.set", json!({"layer": i, "visible": vis}));
            }
            let mut lock = l.locked;
            if ui.checkbox(&mut lock, "Bloq.").on_hover_text(tl("Locked")).changed() {
                let _ = app.run("layer.set", json!({"layer": i, "locked": lock}));
            }
            ui.label(&l.name);
            if ui.small_button("+").on_hover_text("Asignar selección").clicked() {
                let _ = app.run("layer.assign", json!({"layer": i}));
            }
        });
    }
    ui.horizontal(|ui| {
        ui.add(egui::TextEdit::singleline(&mut app.panes.layer_name).hint_text(tl("New layer")).desired_width(140.0));
        if ui.button("+").clicked() && !app.panes.layer_name.trim().is_empty() {
            let n = app.panes.layer_name.clone();
            let _ = app.run("layer.add", json!({"name": n}));
            app.panes.layer_name.clear();
        }
    });
}

/// Puts a suggestion in the place of a word of a shape, and checks again.
pub(crate) fn replace_word(app: &mut VisioApp, issue: &Value, word: &str, by: &str) {
    if let Some(pg) = issue.get("page").and_then(Value::as_u64) {
        let _ = app.run("page.select", json!({"id": pg}));
    }
    let Some(id) = issue.get("id").and_then(Value::as_u64).map(ShapeId) else { return };
    let Some(text) = app.session.shape(id).map(|s| app.session.doc.text(s).to_string()) else { return };
    let m = visiocraft_engine::cmd::spell::check(&text, &app.session.spell, &app.session.doc.meta.dictionary)
        .into_iter()
        .find(|m| m.word == word && issue.get("kind").and_then(Value::as_str) == Some(m.kind));
    let Some(m) = m else { return };
    // With the capital it had.
    let capital = word.starts_with(char::is_uppercase) && !by.starts_with(char::is_uppercase);
    let by: String = if capital { by.chars().take(1).flat_map(char::to_uppercase).chain(by.chars().skip(1)).collect() } else { by.into() };
    let before = text.get(..m.range.start).unwrap_or("");
    let before = if by.is_empty() { before.trim_end() } else { before };
    let new = format!("{before}{by}{}", text.get(m.range.end..).unwrap_or(""));
    let _ = app.run("shape.setText", json!({"id": id.0, "text": new}));
    let _ = app.run("review.spelling", json!({}));
}

fn issues_pane(app: &mut VisioApp, ui: &mut Ui) {
    heading(ui, "Issues");
    if let Some((what, v)) = app.ui.review.clone() {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(tl(if what == "review.spelling" { "Spelling" } else { "Accessibility" })).strong());
            if ui.small_button("×").clicked() {
                app.ui.review = None;
            }
        });
        let list = v.get("issues").and_then(Value::as_array).cloned().unwrap_or_default();
        if list.is_empty() {
            ui.colored_label(Tokens::get(ui.ctx()).green, tl("No issues found"));
        }
        for i in list.iter().take(300) {
            let msg = i.get("message").and_then(Value::as_str).unwrap_or("");
            let resp = ui.add(egui::Label::new(format!("• {msg}")).sense(Sense::click()));
            let suggest: Vec<&str> = i.get("suggestions").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).collect();
            if i.get("kind").and_then(Value::as_str) == Some("repeated") {
                ui.horizontal(|ui| {
                    ui.add_space(12.0);
                    if ui.small_button(crate::i18n::l("Delete the repeated word", "Eliminar la palabra repetida")).clicked() {
                        replace_word(app, i, i.get("word").and_then(Value::as_str).unwrap_or(""), "");
                    }
                });
            }
            if !suggest.is_empty() || i.get("kind").and_then(Value::as_str) == Some("unknown") {
                ui.horizontal_wrapped(|ui| {
                    ui.add_space(12.0);
                    let word = i.get("word").and_then(Value::as_str).unwrap_or("");
                    for s in suggest {
                        if ui.small_button(s).clicked() {
                            replace_word(app, i, word, s);
                        }
                    }
                    if ui.small_button(crate::i18n::l("Add to dictionary", "Agregar al diccionario")).clicked() {
                        app.ui.prefs.settings.words.push(word.to_string());
                        app.ui.prefs = app.ui.prefs.clone().sanitized();
                        app.session.spell = app.ui.prefs.settings.spell_rules();
                        crate::canvas::forget_spelling(app);
                        let _ = app.run("review.spelling", json!({}));
                    }
                });
            }
            if resp.clicked()
                && let Some(id) = i.get("id").and_then(Value::as_u64)
            {
                if let Some(pg) = i.get("page").and_then(Value::as_u64) {
                    let _ = app.run("page.select", json!({"id": pg}));
                }
                let _ = app.run("select.set", json!({"ids": [id]}));
            }
        }
        ui.separator();
    }
    let Ok(v) = app.session.run("diagram.validate", &json!({})) else { return };
    let kind = v.get("type").and_then(Value::as_str).unwrap_or("");
    let kind = match kind {
        "flowchart" => crate::i18n::l("flowchart", "flujograma"),
        "crossFunctional" => crate::i18n::l("cross-functional flowchart", "flujograma multifuncional"),
        "uml.class" => crate::i18n::l("UML classes", "clases UML"),
        "uml.state" => crate::i18n::l("UML states", "estados UML"),
        "uml.sequence" => crate::i18n::l("UML sequence", "secuencia UML"),
        "er" => crate::i18n::l("entities and relationships", "entidades y relaciones"),
        "org" => crate::i18n::l("organization chart", "organigrama"),
        "mindmap" => crate::i18n::l("mind map", "mapa mental"),
        "network" => crate::i18n::l("network", "red"),
        "whiteboard" => crate::i18n::l("whiteboard", "pizarra"),
        "general" => "general",
        other => other,
    };
    ui.label(format!("{}: {kind}", tl("Diagram")));
    if let Some(n) = v.get("ignored").and_then(Value::as_u64).filter(|n| *n > 0) {
        ui.horizontal(|ui| {
            ui.label(format!("{n} {}", crate::i18n::l("ignored", "omitidos")));
            if ui.small_button(crate::i18n::l("Show them again", "Volver a mostrarlos")).clicked() {
                let _ = app.run("diagram.unignore", json!({}));
            }
        });
    }
    let issues = v.get("issues").and_then(Value::as_array).cloned().unwrap_or_default();
    if issues.is_empty() {
        ui.colored_label(Tokens::get(ui.ctx()).green, tl("No issues found"));
    }
    for i in issues {
        let msg = i.get("message").and_then(Value::as_str).unwrap_or("");
        let sev = i.get("severity").and_then(Value::as_str).unwrap_or("");
        let icon = if sev == "error" { "(!)" } else { "(?)" };
        let key = (i.get("rule").and_then(Value::as_str).unwrap_or("").to_string(), i.get("shape").and_then(Value::as_u64));
        let msg = crate::messages::shown(msg);
        let mut text = egui::RichText::new(format!("{icon} {msg}"));
        if app.ui.issue.as_ref() == Some(&key) {
            text = text.strong().background_color(Tokens::get(ui.ctx()).checked);
        }
        let resp = ui.add(egui::Label::new(text).sense(Sense::click()));
        if resp.clicked() {
            if let Some(id) = key.1 {
                let _ = app.run("select.set", json!({"ids": [id]}));
            }
            app.ui.issue = Some(key);
        }
        if let Some(fix) = i.get("fix").and_then(Value::as_array)
            && let (Some(cmd), Some(p)) = (fix.first().and_then(Value::as_str), fix.get(1))
            && ui.small_button(crate::i18n::l("Fix", "Corregir")).clicked()
        {
            let _ = app.run(cmd, p.clone());
        }
    }
}

fn commands_pane(app: &mut VisioApp, ui: &mut Ui) {
    heading(ui, "Commands");
    egui::ScrollArea::vertical().show(ui, |ui| {
        let list: Vec<(String, String, String)> =
            app.session.registry.all().iter().map(|c| (c.id.to_string(), c.label_es.to_string(), c.description.to_string())).collect();
        for (id, label, desc) in list {
            ui.label(egui::RichText::new(&id).monospace().size(11.0)).on_hover_text(format!("{label}\n{desc}"));
        }
    });
}

/// Panes provided by later modules (comments, code, data, assistant) register here.
pub type PaneFn = fn(&mut VisioApp, &mut Ui);

thread_local! {
    static EXTRA: std::cell::RefCell<HashMap<&'static str, PaneFn>> = std::cell::RefCell::new(HashMap::new());
}

/// Lets the app shell supply a pane's contents (e.g. the assistant, which lives above the UI).
pub fn register_pane(name: &'static str, f: PaneFn) {
    EXTRA.with(|e| e.borrow_mut().insert(name, f));
}

fn extra(name: &'static str) -> Option<PaneFn> {
    EXTRA.with(|e| e.borrow().get(name).copied())
}

/// The right-hand task pane.
pub fn right_pane(app: &mut VisioApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    let Some(pane) = app.ui.pane else { return };
    let paper = if pane == Pane::Format { t.ribbon } else { t.panel };
    egui::Panel::right("pane").resizable(true).default_size(320.0).frame(egui::Frame::NONE.fill(paper).inner_margin(8.0)).show(ui, |ui| {
        // The assistant has its own header.
        if pane == Pane::Assistant && extra("assistant").is_none() {
            crate::assistant::pane(app, ui);
            return;
        }
        if pane == Pane::Format {
            crate::panes_format::pane(app, ui);
            return;
        }
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if crate::widgets::icon_button(ui, "close", tl("Close"), "", 22.0, false).clicked() {
                    app.ui.pane = None;
                }
            });
        });
        match pane {
            Pane::Shape => shape_pane(app, ui),
            Pane::Sheet => sheet_pane(app, ui),
            Pane::Layers => layers_pane(app, ui),
            Pane::Issues => issues_pane(app, ui),
            Pane::Commands => commands_pane(app, ui),
            Pane::Comments => crate::panes_more::comments(app, ui),
            Pane::Code => crate::panes_more::code(app, ui),
            Pane::Data => crate::panes_more::data(app, ui),
            Pane::Live => crate::live::pane(app, ui),
            Pane::Format => {}
            Pane::Fields => crate::panes_ribbon::fields(app, ui),
            Pane::Report => crate::panes_ribbon::report(app, ui),
            Pane::Macros => crate::panes_ribbon::macros(app, ui),
            Pane::Assistant => match extra("assistant") {
                Some(f) => f(app, ui),
                None => crate::assistant::pane(app, ui),
            },
        }
    });
    let _ = (Align2::CENTER_CENTER, Stroke::NONE, Paint::WHITE);
}
