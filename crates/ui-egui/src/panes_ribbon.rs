//! Panes of the redesigned ribbon: format, data graphic fields, shape reports and macros.

use egui::{Ui, vec2};
use serde_json::{Value, json};

use crate::VisioApp;
use crate::i18n::{l, tl};
use crate::theme::Tokens;

fn heading(ui: &mut Ui, s: &str) {
    ui.label(egui::RichText::new(tl(s)).strong().size(14.0));
    ui.add_space(4.0);
}

const KINDS: [(&str, &str, &str); 4] =
    [("text", "Text", "Texto"), ("bar", "Data bar", "Barra"), ("icon", "Flag", "Indicador"), ("color", "Color", "Color")];

/// The data graphics in use, to remove them one by one or write a new one.
pub fn fields(app: &mut VisioApp, ui: &mut Ui) {
    heading(ui, "Data Graphic Fields");
    let Some(source) = app.session.doc.data.last().cloned() else {
        ui.label(l("Import a table first (Data › Quick Import).", "Importe antes una tabla (Datos › Importación rápida)."));
        return;
    };
    let kind_name = |k: &str| KINDS.iter().find(|x| x.0 == k).map_or("", |x| l(x.1, x.2));
    let mut remove = None;
    for (i, r) in app.session.doc.data_rules.iter().enumerate().take(100) {
        ui.horizontal(|ui| {
            if crate::widgets::icon_button(ui, "close", tl("Delete"), "", 20.0, false).clicked() {
                remove = Some(i);
            }
            let when = if r.op.is_empty() { String::new() } else { format!(" ({} {})", r.op, r.value) };
            ui.label(format!("{}: {}{when}", kind_name(&r.kind), r.column));
        });
    }
    if let Some(i) = remove {
        let _ = app.run("data.removeRule", json!({"index": i}));
    }
    if app.session.doc.data_rules.is_empty() {
        ui.label(l("There are no data graphics yet.", "Aún no hay gráficos de datos."));
    }
    ui.separator();
    ui.label(egui::RichText::new(l("New", "Nuevo")).strong());
    let names: Vec<String> = source.columns.iter().map(|c| c.0.clone()).take(200).collect();
    let rule = &mut app.ui.forms.rule;
    if !names.contains(&rule.column) {
        rule.column = names.first().cloned().unwrap_or_default();
    }
    egui::ComboBox::from_id_salt("rule-column").selected_text(&rule.column).show_ui(ui, |ui| {
        for c in &names {
            ui.selectable_value(&mut rule.column, c.clone(), c);
        }
    });
    ui.horizontal(|ui| {
        for (k, en, es) in KINDS {
            ui.selectable_value(&mut rule.kind, k.to_string(), l(en, es));
        }
    });
    if rule.kind != "text" {
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("rule-op")
                .width(90.0)
                .selected_text(if rule.op.is_empty() { l("always", "siempre") } else { &rule.op })
                .show_ui(ui, |ui| {
                    for op in ["", ">", "<", ">=", "<=", "=", "!=", "contains"] {
                        ui.selectable_value(&mut rule.op, op.to_string(), if op.is_empty() { l("always", "siempre") } else { op });
                    }
                });
            ui.add(egui::TextEdit::singleline(&mut rule.value).hint_text(tl("Value")).desired_width(70.0));
            let hint = if rule.kind == "bar" { l("maximum", "máximo") } else { "#C0662B" };
            ui.add(egui::TextEdit::singleline(&mut rule.arg).hint_text(hint).desired_width(70.0));
        });
    }
    if ui.button(tl("Apply")).clicked() {
        let r = &app.ui.forms.rule;
        let p = json!({"source": source.name, "column": r.column, "kind": r.kind, "op": r.op, "value": r.value, "arg": r.arg});
        let _ = app.run("data.addRule", p);
    }
}

/// How many shapes of each kind there are.
pub fn report(app: &mut VisioApp, ui: &mut Ui) {
    heading(ui, "Shape Reports");
    ui.horizontal(|ui| {
        ui.selectable_value(&mut app.ui.forms.report_all, false, l("This page", "Esta página"));
        ui.selectable_value(&mut app.ui.forms.report_all, true, l("Whole drawing", "Todo el dibujo"));
    });
    let all = app.ui.forms.report_all;
    // Counted again only when the drawing changes.
    let key = (all, app.session.page, app.session.journal.len(), app.session.doc.next_id);
    let memo = egui::Id::unique("shape-report");
    let kept = ui.data(|d| d.get_temp::<((bool, u32, usize, u64), Value)>(memo)).filter(|k| k.0 == key).map(|k| k.1);
    let v = match kept {
        Some(v) => v,
        None => {
            let Ok(v) = app.session.run("report.shapes", &json!({"all_pages": all})) else { return };
            ui.data_mut(|d| d.insert_temp(memo, (key, v.clone())));
            v
        }
    };
    let rows = v.get("rows").and_then(Value::as_array).cloned().unwrap_or_default();
    let n = |r: &Value, k: &str| r.get(k).and_then(Value::as_f64).unwrap_or(0.0);
    ui.add_space(4.0);
    let room = (ui.available_height() - 70.0).max(80.0);
    egui::ScrollArea::vertical().max_height(room).show(ui, |ui| {
        egui::Grid::new("report").num_columns(3).striped(true).spacing(vec2(12.0, 5.0)).show(ui, |ui| {
            for h in [l("Shape", "Forma"), l("Count", "Cantidad"), l("Size (mm)", "Tamaño (mm)")] {
                ui.label(egui::RichText::new(h).strong());
            }
            ui.end_row();
            for r in rows.iter().take(500) {
                ui.label(r.get("shape").and_then(Value::as_str).unwrap_or(""));
                ui.label(format!("{}", n(r, "count")));
                ui.label(format!("{} × {}", n(r, "width"), n(r, "height")));
                ui.end_row();
            }
        });
    });
    ui.label(egui::RichText::new(format!("{}: {}", l("Total", "Total"), n(&v, "total"))).strong());
    ui.horizontal(|ui| {
        if ui.button(l("Put it on the page", "Insertar en la página")).clicked() {
            let _ = app.run("report.shapes", json!({"all_pages": all, "insert": true}));
        }
        if ui.button(l("Save as CSV…", "Guardar como CSV…")).clicked() {
            app.ask("ui.saveReport", json!({}));
        }
    });
}

/// The recorded macros.
pub fn macros(app: &mut VisioApp, ui: &mut Ui) {
    heading(ui, "Macros");
    let on = app.recording.as_ref().map(|r| r.steps.len());
    let text = match on {
        Some(n) => format!("{} ({n})", l("Stop recording", "Detener la grabación")),
        None => l("Record a macro", "Grabar una macro").to_string(),
    };
    if ui.button(text).clicked() {
        let _ = app.run("ui.macroRecord", json!({}));
    }
    ui.add_space(4.0);
    ui.label(l(
        "It keeps the changes you make to the drawing and repeats them on what is selected.",
        "Guarda los cambios que haga en el dibujo y los repite sobre lo que esté seleccionado.",
    ));
    ui.separator();
    let t = Tokens::get(ui.ctx());
    let list: Vec<(String, usize)> = app.ui.prefs.macros.iter().map(|m| (m.name.clone(), m.steps.len())).collect();
    if list.is_empty() {
        ui.label(egui::RichText::new(l("There are no macros yet.", "Aún no hay macros.")).color(t.text_dim));
    }
    for (i, (name, steps)) in list.into_iter().enumerate() {
        ui.horizontal(|ui| {
            if ui.button(l("Run", "Ejecutar")).clicked() {
                let _ = app.run("ui.macroRun", json!({"name": name}));
            }
            if let Some(m) = app.ui.prefs.macros.get_mut(i) {
                ui.add(egui::TextEdit::singleline(&mut m.name).desired_width(120.0).char_limit(80));
            }
            ui.label(format!("{steps} {}", l("steps", "pasos")));
            if crate::widgets::icon_button(ui, "delete", tl("Delete"), "", 22.0, false).clicked() {
                let _ = app.run("ui.macroDelete", json!({"name": name}));
            }
        });
    }
}
