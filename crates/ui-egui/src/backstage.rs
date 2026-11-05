//! The File tab (backstage): new from template, open, save, export, print.

use egui::{Align2, Sense, Ui, pos2, vec2};
use serde_json::json;

use crate::i18n::tl;
use crate::theme::{Tokens, regular, semibold};
use crate::{BackstagePage, VisioApp};

#[cfg(not(target_arch = "wasm32"))]
fn pick_open() -> Option<String> {
    rfd::FileDialog::new()
        .add_filter("Dibujos", &["vcraft", "vsdx", "vdx", "drawio", "svg", "mmd", "puml", "dot", "csv"])
        .pick_file()
        .map(|p| p.to_string_lossy().to_string())
}

#[cfg(not(target_arch = "wasm32"))]
fn pick_save(ext: &str) -> Option<String> {
    rfd::FileDialog::new().add_filter(ext, &[ext]).set_file_name(format!("dibujo.{ext}")).save_file().map(|p| p.to_string_lossy().to_string())
}

#[cfg(target_arch = "wasm32")]
fn pick_open() -> Option<String> {
    None
}

#[cfg(target_arch = "wasm32")]
fn pick_save(_ext: &str) -> Option<String> {
    None
}

pub fn show(app: &mut VisioApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    egui::Panel::left("backstage-nav").exact_size(180.0).frame(egui::Frame::NONE.fill(t.accent).inner_margin(12.0)).show(ui, |ui| {
        if ui.add(egui::Button::new(egui::RichText::new(format!("< {}", tl("Back"))).color(t.on_accent)).frame(false)).clicked() {
            app.ui.backstage = false;
        }
        ui.add_space(12.0);
        for (p, label) in [
            (BackstagePage::New, "New"),
            (BackstagePage::Open, "Open"),
            (BackstagePage::Save, "Save As"),
            (BackstagePage::Export, "Export"),
            (BackstagePage::Print, "Print"),
        ] {
            let sel = app.ui.backstage_page == p;
            let text = egui::RichText::new(tl(label)).size(15.0).color(t.on_accent);
            if ui.add(egui::Button::new(if sel { text.strong() } else { text }).frame(sel).fill(t.accent_text)).clicked() {
                app.ui.backstage_page = p;
            }
            ui.add_space(4.0);
        }
    });
    egui::CentralPanel::default().frame(egui::Frame::NONE.fill(t.ribbon).inner_margin(24.0)).show(ui, |ui| match app.ui.backstage_page {
        BackstagePage::New => {
            ui.label(egui::RichText::new(tl("Templates")).size(22.0));
            ui.add_space(12.0);
            egui::Grid::new("templates").spacing(vec2(14.0, 14.0)).show(ui, |ui| {
                for (i, (id, en, es)) in visiocraft_engine::sample::TEMPLATES.iter().enumerate() {
                    let name = if crate::i18n::language() == "es" { es } else { en };
                    let (r, resp) = ui.allocate_exact_size(vec2(170.0, 110.0), Sense::click());
                    ui.painter().rect_filled(r, 6.0, if resp.hovered() { t.hover } else { t.panel });
                    ui.painter().rect_stroke(r, 6.0, egui::Stroke::new(1.0, t.border), egui::StrokeKind::Inside);
                    let icon = match *id {
                        "flowchart" | "crossFunctional" => "decision",
                        "bpmn" => "process",
                        "org" => "orgChart",
                        "mindmap" => "mindmap",
                        "er" => "erd",
                        "network" => "connector",
                        "blank" => "blankPage",
                        "kanban" => "card",
                        _ => "sticky",
                    };
                    crate::icons::paint(
                        ui.painter(),
                        egui::Rect::from_center_size(pos2(r.center().x, r.min.y + 40.0), vec2(42.0, 42.0)),
                        icon,
                        t.icon,
                        t.accent,
                    );
                    ui.painter().text(pos2(r.center().x, r.max.y - 20.0), Align2::CENTER_CENTER, *name, regular(12.5), t.text);
                    if resp.clicked() {
                        let _ = app.run("file.new", json!({"template": id}));
                        app.ui.backstage = false;
                        app.canvas.fit_next = true;
                    }
                    if (i + 1) % 5 == 0 {
                        ui.end_row();
                    }
                }
            });
        }
        BackstagePage::Open => {
            ui.label(egui::RichText::new(tl("Open")).size(22.0));
            ui.add_space(8.0);
            ui.label("VisioCraft (.vcraft), Visio (.vsdx, .vdx), draw.io, SVG, Mermaid, PlantUML, DOT");
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut app.ui.path_input).hint_text("/ruta/al/dibujo.vsdx").desired_width(420.0));
                if ui.button(tl("Open")).clicked() && !app.ui.path_input.is_empty() {
                    let p = app.ui.path_input.clone();
                    if app.run("file.open", json!({"path": p})).is_ok() {
                        app.ui.backstage = false;
                        app.canvas.fit_next = true;
                    }
                }
            });
            if ui.button("…").clicked()
                && let Some(p) = pick_open()
                && app.run("file.open", json!({"path": p})).is_ok()
            {
                app.ui.backstage = false;
                app.canvas.fit_next = true;
            }
        }
        BackstagePage::Save | BackstagePage::Export | BackstagePage::Print => {
            let title = match app.ui.backstage_page {
                BackstagePage::Save => "Save As",
                BackstagePage::Export => "Export",
                _ => "Print",
            };
            ui.label(egui::RichText::new(tl(title)).size(22.0));
            ui.add_space(8.0);
            ui.add(egui::TextEdit::singleline(&mut app.ui.path_input).hint_text("/ruta/salida").desired_width(420.0));
            let formats: &[(&str, &str)] = match app.ui.backstage_page {
                BackstagePage::Save => &[("vcraft", "VisioCraft"), ("vsdx", "Visio (VSDX)")],
                BackstagePage::Export => &[
                    ("svg", "SVG"),
                    ("pdf", "PDF"),
                    ("png", "PNG"),
                    ("vsdx", "VSDX"),
                    ("drawio", "draw.io"),
                    ("mmd", "Mermaid"),
                    ("puml", "PlantUML"),
                    ("dot", "DOT"),
                    ("dxf", "DXF"),
                ],
                _ => &[("pdf", "PDF (mosaico Carta)")],
            };
            ui.horizontal_wrapped(|ui| {
                for (ext, name) in formats {
                    if ui.add(egui::Button::new(egui::RichText::new(*name).font(semibold(13.0)))).clicked() {
                        let path = if app.ui.path_input.is_empty() { pick_save(ext) } else { Some(with_ext(&app.ui.path_input, ext)) };
                        if let Some(path) = path {
                            let cmd = match app.ui.backstage_page {
                                BackstagePage::Save => "file.save",
                                BackstagePage::Print => "file.print",
                                _ => "file.export",
                            };
                            if app.run(cmd, json!({"path": path})).is_ok() {
                                app.ui.status = format!("OK {path}");
                            }
                        }
                    }
                }
            });
            ui.add_space(8.0);
            ui.label(&app.ui.status);
        }
    });
}

fn with_ext(p: &str, ext: &str) -> String {
    match p.rsplit_once('.') {
        Some((base, e)) if !e.contains('/') => format!("{base}.{ext}"),
        _ => format!("{p}.{ext}"),
    }
}
