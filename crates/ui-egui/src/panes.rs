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
    thumbs_built: bool,
    pub data_mode: String,
    pub cell_name: String,
    pub cell_formula: String,
    pub field_name: String,
    pub field_value: String,
    pub layer_name: String,
    /// Assistant pane state, owned by the app shell (the `ai` crate lives above the UI).
    pub assistant: AssistantPane,
}

/// What the assistant pane shows; the desktop app fills `transcript` and handles `submitted`.
#[derive(Default)]
pub struct AssistantPane {
    pub input: String,
    pub transcript: Vec<(String, String)>,
    pub submitted: Option<String>,
    pub busy: bool,
    pub mode: String,
    pub provider: String,
    pub model: String,
}

const THUMB: (u32, u32) = (56, 40);

impl PaneState {
    pub fn reset_textures(&mut self) {
        self.thumbs.clear();
        self.thumbs_built = false;
    }
}

fn build_thumbs(app: &mut VisioApp, ctx: &egui::Context) {
    if app.panes.thumbs_built {
        return;
    }
    app.panes.thumbs_built = true;
    let ids: Vec<String> = app.session.doc.masters.keys().cloned().collect();
    let mut s = Session::new();
    let mut placed = Vec::new();
    for (i, m) in ids.iter().enumerate() {
        let x = (i % 12) as f64 * 12.0;
        let y = (i / 12) as f64 * 12.0;
        if let Ok(v) = s.run("shape.add", &json!({"master": m, "x": x, "y": y}))
            && let Some(id) = v.get("id").and_then(Value::as_u64)
        {
            placed.push((m.clone(), ShapeId(id)));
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

/// The shapes panel on the left.
pub fn shapes_panel(app: &mut VisioApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    build_thumbs(app, ui.ctx());
    egui::Panel::left("shapes").resizable(true).default_size(236.0).frame(egui::Frame::NONE.fill(t.panel).inner_margin(6.0)).show(ui, |ui| {
        ui.label(egui::RichText::new(tl("Shapes")).strong());
        ui.add(egui::TextEdit::singleline(&mut app.ui.stencil_search).hint_text(tl("Search shapes")).desired_width(f32::INFINITY));
        ui.add_space(4.0);
        egui::ScrollArea::vertical().show(ui, |ui| {
            let q = app.ui.stencil_search.to_lowercase();
            let masters: Vec<(String, String, String, String)> = app
                .session
                .doc
                .masters
                .values()
                .map(|m| {
                    (
                        m.id.clone(),
                        if crate::i18n::language() == "es" { m.name_es.clone() } else { m.name.clone() },
                        m.stencil.clone(),
                        m.keywords.join(" "),
                    )
                })
                .collect();
            if !q.is_empty() {
                let hits: Vec<&(String, String, String, String)> = masters
                    .iter()
                    .filter(|(id, name, _, kw)| name.to_lowercase().contains(&q) || id.contains(&q) || kw.to_lowercase().contains(&q))
                    .collect();
                master_grid(app, ui, &hits);
                return;
            }
            for (sid, en, es) in visiocraft_engine::doc::stencils::STENCILS {
                let title = if crate::i18n::language() == "es" { *es } else { *en };
                let open = app.ui.open_stencils.iter().any(|s| s == sid);
                let resp = egui::CollapsingHeader::new(title).id_salt(sid).default_open(open).show(ui, |ui| {
                    let list: Vec<&(String, String, String, String)> = masters.iter().filter(|m| m.2 == *sid).collect();
                    master_grid(app, ui, &list);
                });
                if resp.header_response.clicked() {
                    if open {
                        app.ui.open_stencils.retain(|s| s != sid);
                    } else {
                        app.ui.open_stencils.push(sid.to_string());
                    }
                }
            }
        });
    });
}

fn master_grid(app: &mut VisioApp, ui: &mut Ui, list: &[&(String, String, String, String)]) {
    let t = Tokens::get(ui.ctx());
    let cols = ((ui.available_width() / 72.0).floor() as usize).max(1);
    egui::Grid::new(ui.next_auto_id()).spacing(vec2(4.0, 4.0)).show(ui, |ui| {
        for (i, (id, name, _, _)) in list.iter().enumerate() {
            let (r, resp) = ui.allocate_exact_size(vec2(68.0, 62.0), Sense::click_and_drag());
            if resp.hovered() {
                ui.painter().rect_filled(r, 4.0, t.hover);
            }
            if let Some(tex) = app.panes.thumbs.get(id) {
                let ir = Rect::from_center_size(pos2(r.center().x, r.min.y + 23.0), vec2(THUMB.0 as f32, THUMB.1 as f32));
                ui.painter().image(tex.id(), ir, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            }
            let mut job = egui::text::LayoutJob::single_section(name.clone(), egui::text::TextFormat::simple(regular(10.0), t.text));
            job.wrap = egui::text::TextWrapping { max_width: 66.0, max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
            let g = ui.painter().layout_job(job);
            ui.painter().galley(pos2(r.center().x - g.size().x / 2.0, r.max.y - 15.0), g, t.text);
            let resp = resp.on_hover_text(format!("{name}\n{id}"));
            resp.dnd_set_drag_payload(MasterDrag(id.clone()));
            if resp.double_clicked() || resp.clicked() && ui.input(|i| i.modifiers.is_none()) && false {
                let _ = app.run("shape.add", json!({"master": id}));
            }
            if resp.clicked() {
                // Click: add next to the drawing (Visio adds on drop; a click is a shortcut).
                let _ = app.run("shape.add", json!({"master": id}));
            }
            if (i + 1) % cols == 0 {
                ui.end_row();
            }
        }
    });
}

/// Page tabs along the bottom of the canvas.
pub fn page_tabs(app: &mut VisioApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    egui::Panel::bottom("pages").exact_size(26.0).frame(egui::Frame::NONE.fill(t.tab_strip).inner_margin(egui::Margin::symmetric(6, 2))).show(
        ui,
        |ui| {
            ui.horizontal_centered(|ui| {
                let pages: Vec<(u32, String, bool)> = app.session.doc.pages.iter().map(|p| (p.id, p.name.clone(), p.background)).collect();
                for (id, name, bg) in pages {
                    let label = if bg { format!("[{name}]") } else { name.clone() };
                    let resp = ui.add(egui::Button::new(label).selected(id == app.session.page).frame(id == app.session.page));
                    if resp.clicked() {
                        let _ = app.run("page.select", json!({"id": id}));
                        app.canvas.fit_next = true;
                    }
                    resp.context_menu(|ui| {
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
                if ui.button("+").on_hover_text(tl("Add page")).clicked() {
                    let _ = app.run("page.add", json!({}));
                    app.canvas.fit_next = true;
                }
            });
        },
    );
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
                ui.label(format!("{} {idx}/{pages}", tl("Page")));
                ui.separator();
                ui.label(format!("{} {}", app.session.page().map(|p| p.shapes.len()).unwrap_or(0), tl("shapes")));
                if let Some(id) = app.selected() {
                    ui.separator();
                    let (w, h) = (app.session.num(id, "Width"), app.session.num(id, "Height"));
                    ui.label(format!("{}: {:.2} in  {}: {:.2} in", tl("Width"), w, tl("Height"), h));
                }
                if let Some(p) = app.canvas.cursor {
                    ui.separator();
                    ui.label(format!("x {:.2}  y {:.2}", p.x, p.y));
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
                    ui.colored_label(t.red, &app.ui.status);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let mut zoom = (app.canvas.scale / crate::canvas::PX_PER_IN * 100.0) as f32;
                    let r = ui.add(egui::Slider::new(&mut zoom, 10.0..=800.0).logarithmic(true).suffix(" %").show_value(true));
                    if r.changed() {
                        app.canvas.zoom_to(zoom as f64 / 100.0 * crate::canvas::PX_PER_IN);
                    }
                    if ui.small_button(tl("Fit")).on_hover_text(tl("Fit to window")).clicked() {
                        app.canvas.fit_next = true;
                    }
                });
            });
        },
    );
}

/// The bar shown while presenting frames.
pub fn presentation_bar(app: &mut VisioApp, ui: &mut Ui) {
    egui::Panel::top("present").exact_size(34.0).frame(egui::Frame::NONE.fill(Color32::from_gray(20)).inner_margin(6.0)).show(ui, |ui| {
        ui.horizontal_centered(|ui| {
            let n = visiocraft_engine::cmd::board::frames(&app.session).len();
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
            ui.text_edit_singleline(&mut app.ui.path_input);
            if ui.button("Reemplazar todo").clicked() && !text.is_empty() {
                let rep = app.ui.path_input.clone();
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
    let mut vals = [("PinX", "X"), ("PinY", "Y"), ("Width", "Width"), ("Height", "Height")].map(|(c, l)| (c, l, app.session.num(id, c)));
    let mut angle = app.session.num(id, "Angle").to_degrees();
    egui::Grid::new("sizepos").num_columns(2).show(ui, |ui| {
        for (cell, label, v) in vals.iter_mut() {
            ui.label(tl(label));
            if ui.add(egui::DragValue::new(v).speed(0.01).suffix(" in").max_decimals(3)).changed() {
                let _ = app.run("shape.setCell", json!({"id": id.0, "name": cell, "value": *v}));
            }
            ui.end_row();
        }
        ui.label(tl("Angle"));
        if ui.add(egui::DragValue::new(&mut angle).speed(1.0).suffix("°")).changed() {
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
    let Some(id) = app.selected() else {
        ui.label(tl("Nothing selected"));
        return;
    };
    let Ok(v) = app.session.run("sheet.get", &json!({"id": id.0})) else { return };
    let sections = v.get("sections").and_then(Value::as_object).cloned().unwrap_or_default();
    let mut pick = |app: &mut VisioApp, name: &str, c: &Value| {
        app.panes.cell_name = name.to_string();
        app.panes.cell_formula = match c.get("formula").and_then(Value::as_str) {
            Some(f) => format!("={f}"),
            None => c.get("value").and_then(Value::as_str).unwrap_or("").to_string(),
        };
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
    egui::ScrollArea::vertical().max_height(ui.available_height() - 100.0).show(ui, |ui| {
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
            let f = f.strip_prefix('=').unwrap_or(&f).to_string();
            let _ = app.run("shape.setCell", json!({"id": id.0, "name": n, "formula": f}));
        }
    });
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
    ui.label(format!("{}: {}", tl("Diagram"), v.get("type").and_then(Value::as_str).unwrap_or("")));
    let issues = v.get("issues").and_then(Value::as_array).cloned().unwrap_or_default();
    if issues.is_empty() {
        ui.colored_label(Tokens::get(ui.ctx()).green, tl("No issues found"));
    }
    for i in issues {
        let msg = i.get("message").and_then(Value::as_str).unwrap_or("");
        let sev = i.get("severity").and_then(Value::as_str).unwrap_or("");
        let icon = if sev == "error" { "(!)" } else { "(?)" };
        let resp = ui.add(egui::Label::new(format!("{icon} {msg}")).sense(Sense::click()));
        if resp.clicked()
            && let Some(id) = i.get("shape").and_then(Value::as_u64)
        {
            let _ = app.run("select.set", json!({"ids": [id]}));
        }
        if let Some(fix) = i.get("fix").and_then(Value::as_array)
            && let (Some(cmd), Some(p)) = (fix.first().and_then(Value::as_str), fix.get(1))
            && ui.small_button("Corregir").clicked()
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
    egui::Panel::right("pane").resizable(true).default_size(300.0).frame(egui::Frame::NONE.fill(t.panel).inner_margin(8.0)).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("×").on_hover_text(tl("Close")).clicked() {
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
            Pane::Assistant => match extra("assistant") {
                Some(f) => f(app, ui),
                None => crate::assistant::pane(app, ui),
            },
        }
    });
    let _ = (Align2::CENTER_CENTER, Stroke::NONE, Paint::WHITE);
}
