//! Panes for comments, diagrams as code, data and the assistant placeholder.

use egui::Ui;
use serde_json::{Value, json};

use crate::VisioApp;
use crate::i18n::tl;
use crate::theme::Tokens;

fn heading(ui: &mut Ui, s: &str) {
    ui.label(egui::RichText::new(tl(s)).strong().size(14.0));
    ui.add_space(4.0);
}

/// Comments with replies, reactions and resolve; anchored to the selected shape.
pub fn comments(app: &mut VisioApp, ui: &mut Ui) {
    heading(ui, "Comments");
    let t = Tokens::get(ui.ctx());
    ui.add(
        egui::TextEdit::multiline(&mut app.ui.comment_draft)
            .hint_text("Escribe un comentario… usa @nombre para mencionar")
            .desired_rows(2)
            .desired_width(f32::INFINITY),
    );
    if ui.button(tl("Send")).clicked() && !app.ui.comment_draft.trim().is_empty() {
        let text = std::mem::take(&mut app.ui.comment_draft);
        let shape = app.selected().map(|s| s.0);
        let _ = app.run("comment.add", json!({"text": text, "shape": shape}));
    }
    ui.separator();
    let comments = app.session.doc.comments.clone();
    let page = app.session.page;
    egui::ScrollArea::vertical().show(ui, |ui| {
        for c in comments.iter().filter(|c| c.page == page) {
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(&c.author).strong());
                    if c.resolved {
                        ui.colored_label(t.green, "OK");
                    }
                    if let Some(s) = c.shape
                        && ui.small_button(format!("#{}", s.0)).clicked()
                    {
                        let _ = app.run("select.set", json!({"ids": [s.0]}));
                    }
                });
                ui.label(&c.text);
                for r in &c.replies {
                    ui.label(format!("   > {}: {}", r.author, r.text));
                }
                ui.horizontal(|ui| {
                    for e in ["+1", "<3", "!"] {
                        let n = c.reactions.iter().filter(|r| r.emoji == e).count();
                        if ui.small_button(format!("{e} {n}")).clicked() {
                            let _ = app.run("comment.react", json!({"id": c.id, "emoji": e}));
                        }
                    }
                    if !c.resolved && ui.small_button(tl("Resolve")).clicked() {
                        let _ = app.run("comment.resolve", json!({"id": c.id}));
                    }
                    if ui.small_button(tl("Reply")).clicked() && !app.ui.comment_draft.trim().is_empty() {
                        let text = std::mem::take(&mut app.ui.comment_draft);
                        let _ = app.run("comment.reply", json!({"id": c.id, "text": text}));
                    }
                });
            });
        }
    });
}

/// Diagrams as code, both ways: edit Mermaid/PlantUML/DOT and import it, or regenerate the code
/// from the drawing.
pub fn code(app: &mut VisioApp, ui: &mut Ui) {
    heading(ui, "Diagram as Code");
    ui.horizontal(|ui| {
        for (l, k) in [("Mermaid", "mermaid"), ("PlantUML", "plantuml"), ("DOT", "dot")] {
            ui.selectable_value(&mut app.ui.code_lang, k.to_string(), l);
        }
    });
    ui.horizontal(|ui| {
        if ui.button("<- Desde el dibujo").clicked() {
            let lang = app.ui.code_lang.clone();
            if let Ok(v) = app.run("code.export", json!({"lang": lang})) {
                app.ui.code_text = v.get("code").and_then(Value::as_str).unwrap_or("").to_string();
            }
        }
        if ui.button("Aplicar al dibujo ->").clicked() {
            let (lang, code) = (app.ui.code_lang.clone(), app.ui.code_text.clone());
            let _ = app.run("code.import", json!({"lang": lang, "code": code, "replace": true}));
            app.canvas.fit_next = true;
        }
    });
    egui::ScrollArea::vertical().show(ui, |ui| {
        ui.add(egui::TextEdit::multiline(&mut app.ui.code_text).code_editor().desired_rows(24).desired_width(f32::INFINITY));
    });
}

/// Data: import CSV/XLSX text, link rows to shapes, data graphics, org chart from CSV, ER from
/// SQL, flowchart from a table.
pub fn data(app: &mut VisioApp, ui: &mut Ui) {
    heading(ui, "Data");
    let mode = app.panes.data_mode.clone();
    let hint = match mode.as_str() {
        "erFromSql" => "CREATE TABLE cliente (id INT PRIMARY KEY, nombre TEXT);",
        "orgFromCsv" => "nombre,cargo,jefe\nAna,Dirección,\nLuis,Tecnología,Ana",
        "dataToFlowchart" => "id,paso,siguiente,tipo,carril\n1,Inicio,2,start,Cliente\n2,Revisar,3,process,Ventas\n3,Fin,,end,Ventas",
        "link" => "https://… o page:Nombre",
        "tag" => "etiqueta",
        _ => "clave,nombre,estado\n1,Servidor,activo",
    };
    ui.label(match mode.as_str() {
        "erFromSql" => "ER desde SQL (CREATE TABLE …)",
        "orgFromCsv" => "Organigrama desde CSV",
        "dataToFlowchart" => "Flujograma desde una tabla",
        "link" => "Vínculo de la forma seleccionada",
        "tag" => "Etiqueta para las notas seleccionadas",
        "insertPicture" => "Imagen (ruta PNG)",
        _ => "Datos (CSV)",
    });
    ui.add(egui::TextEdit::multiline(&mut app.ui.data_text).hint_text(hint).code_editor().desired_rows(10).desired_width(f32::INFINITY));
    if ui.button(tl("Apply")).clicked() {
        let text = app.ui.data_text.clone();
        let r = match mode.as_str() {
            "erFromSql" => app.run("er.fromSql", json!({"sql": text})),
            "orgFromCsv" => app.run("org.fromCsv", json!({"csv": text})),
            "dataToFlowchart" => app.run("data.toFlowchart", json!({"csv": text})),
            "link" => app.run("shape.setLink", json!({"target": text})),
            "tag" => app.run("board.tag", json!({"tag": text})),
            "insertPicture" => app.run("insert.image", json!({"path": text})),
            _ => app.run("data.import", json!({"name": "datos", "csv": text})),
        };
        if r.is_ok() {
            app.canvas.fit_next = matches!(mode.as_str(), "erFromSql" | "orgFromCsv" | "dataToFlowchart");
        }
    }
    ui.separator();
    for d in app.session.doc.data.clone() {
        ui.label(egui::RichText::new(format!("{} ({} filas)", d.name, d.rows.len())).strong());
        ui.horizontal(|ui| {
            if ui.small_button("Vincular por texto").clicked() {
                let _ = app.run("data.link", json!({"source": d.name}));
            }
            if ui.small_button("Actualizar").clicked() {
                let _ = app.run("data.refresh", json!({"source": d.name}));
            }
        });
    }
}

pub fn assistant_placeholder(_app: &mut VisioApp, ui: &mut Ui) {
    heading(ui, "Assistant");
    ui.label("El asistente BYOK se activa en la app de escritorio (visiocraft) o con `visiocraft-cli ai run`.");
}
