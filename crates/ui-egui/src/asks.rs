//! Questions some options turn on: opening a file of another program or an old text, saving in
//! another format, the units of a new drawing, its properties and the copies to recover.

use egui::{Ui, vec2};
use serde_json::{Value, json};

use crate::i18n::l;
use crate::settings::{LANGUAGES, encoding_of};
use crate::theme::Tokens;
use crate::{VisioApp, prefs::name_and_folder};

#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    /// A file: whether to tell that it is another program's, and the language of its text, to
    /// choose.
    Open {
        path: String,
        foreign: bool,
        language: Option<String>,
    },
    /// A command that writes another format.
    Save {
        id: String,
        params: Value,
    },
    Units,
    Properties {
        title: String,
        author: String,
        about: String,
    },
    #[cfg(not(target_arch = "wasm32"))]
    Recover(Vec<crate::recovery::Left>),
}

/// The language list of a box to choose one.
pub(crate) fn language_box(ui: &mut Ui, id: &str, code: &mut String) {
    let name = crate::settings::language_name(code);
    egui::ComboBox::from_id_salt(id).width(230.0).selected_text(name).show_ui(ui, |ui| {
        let mut list: Vec<(&str, &str)> = LANGUAGES.iter().map(|x| (x.0, l(x.1, x.2))).collect();
        list.sort_by_key(|x| x.1.to_lowercase());
        for (c, name) in list {
            ui.selectable_value(code, c.to_string(), name);
        }
    });
}

impl VisioApp {
    /// What has to be asked before opening this file.
    pub(crate) fn before_opening(&self, path: &str) -> Option<Ask> {
        let s = &self.ui.prefs.settings;
        let foreign = s.warn_open && !path.to_lowercase().ends_with(".vcraft");
        let bytes = (s.text_mode == "ask").then(|| visiocraft_engine::cmd::file::read_file(path).ok()).flatten();
        let language = bytes.filter(|b| visiocraft_engine::cmd::io::undeclared(path, b)).map(|_| s.text_language.clone());
        (foreign || language.is_some()).then(|| Ask::Open { path: path.to_string(), foreign, language })
    }

    /// Runs a command that writes a file, telling first what another format may lose.
    pub(crate) fn save_checked(&mut self, id: &str, params: Value) -> bool {
        let path = params.get("path").and_then(Value::as_str).map(str::to_string).or_else(|| self.session.path.clone()).unwrap_or_default();
        if self.ui.prefs.settings.warn_save && !path.to_lowercase().ends_with(".vcraft") {
            self.ask = Some(Ask::Save { id: id.to_string(), params });
            return false;
        }
        self.save_now(id, params)
    }

    fn save_now(&mut self, id: &str, params: Value) -> bool {
        // An imported file is still a drawing that was never saved.
        let first = id == "file.save" && !self.session.path.as_deref().is_some_and(|p| p.ends_with(".vcraft") || p.ends_with(".vsdx"));
        let Ok(v) = self.run(id, params) else { return false };
        let path = v.get("path").and_then(Value::as_str).unwrap_or("").to_string();
        self.ui.status = format!("{} {path}", l("Saved in", "Guardado en"));
        if first && self.ui.prefs.settings.ask_properties {
            self.ask_properties();
        }
        true
    }

    pub(crate) fn ask_properties(&mut self) {
        let m = &self.session.doc.meta;
        let author = if m.author.is_empty() { self.ui.prefs.user_name.trim().to_string() } else { m.author.clone() };
        let title = if m.title.is_empty() { name_and_folder(self.session.path.as_deref().unwrap_or("")).0 } else { m.title.clone() };
        let title = title.trim_end_matches(".vcraft").trim_end_matches(".vsdx").to_string();
        self.ask = Some(Ask::Properties { title, author, about: m.description.clone() });
    }
}

fn accept(ui: &mut Ui, text: &str) -> bool {
    let t = Tokens::get(ui.ctx());
    ui.add(egui::Button::new(egui::RichText::new(text).color(t.on_accent)).fill(t.accent).min_size(vec2(92.0, 28.0))).clicked()
}

fn cancel(ui: &mut Ui) -> bool {
    ui.add(egui::Button::new(l("Cancel", "Cancelar")).min_size(vec2(92.0, 28.0))).clicked()
}

pub fn show(app: &mut VisioApp, ctx: &egui::Context) {
    let Some(mut ask) = app.ask.take() else { return };
    let mut open = true;
    let modal = egui::Modal::new(egui::Id::unique("ask")).show(ctx, |ui| {
        ui.set_width(440.0);
        open = question(app, ui, &mut ask);
    });
    if open && !modal.should_close() {
        app.ask = Some(ask);
    } else {
        app.canvas.want_focus = true;
    }
}

fn title(ui: &mut Ui, text: &str) {
    ui.label(egui::RichText::new(text).size(17.0).strong());
    ui.add_space(8.0);
}

/// Draws a question; false once it is answered.
fn question(app: &mut VisioApp, ui: &mut Ui, ask: &mut Ask) -> bool {
    let mut open = true;
    match ask {
        Ask::Open { path, foreign, language } => {
            title(ui, &format!("{} «{}»", l("Open", "Abrir"), name_and_folder(path).0));
            if *foreign {
                ui.label(l(
                    "This file is from another program: it is converted to open it, and what VisioCraft doesn't know may look different. It may also hold links and data from others: open it only if you trust who sent it.",
                    "Este archivo es de otro programa: se convierte al abrirlo y lo que VisioCraft no conozca puede verse distinto. También puede traer vínculos y datos ajenos: ábralo solo si confía en quien lo envió.",
                ));
                ui.add_space(8.0);
            }
            if let Some(code) = language {
                ui.label(l(
                    "Its text doesn't say its encoding. In what language is it written?",
                    "Su texto no indica la codificación. ¿En qué idioma está escrito?",
                ));
                ui.add_space(4.0);
                language_box(ui, "ask-language", code);
                ui.add_space(8.0);
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if accept(ui, l("Open", "Abrir")) {
                    open = false;
                    let encoding = language.as_ref().map(|c| encoding_of(c).to_string());
                    app.open_now(path, encoding);
                }
                open &= !cancel(ui);
            });
        }
        Ask::Save { id, params } => {
            title(ui, l("Save in another format?", "¿Guardar en otro formato?"));
            ui.label(l(
                "Only .vcraft keeps everything. Other programs' formats may lose what is only VisioCraft's: comments, votes and timers of the board, data sources and some effects. Keep a .vcraft too if you will go on editing it here.",
                "Solo .vcraft conserva todo. Los formatos de otros programas pueden perder lo que es propio de VisioCraft: comentarios, votos y temporizadores de la pizarra, orígenes de datos y algunos efectos. Guarde también un .vcraft si va a seguir editándolo aquí.",
            ));
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                if accept(ui, l("Save", "Guardar")) {
                    open = false;
                    if app.save_now(id, params.clone()) {
                        app.ui.backstage = false;
                    }
                }
                open &= !cancel(ui);
            });
        }
        Ask::Units => {
            title(ui, l("Units of the new drawing", "Unidades del dibujo nuevo"));
            ui.horizontal(|ui| {
                for (name, w, h) in [
                    (l("Metric (A4 paper)", "Métricas (papel A4)"), 210.0, 297.0),
                    (l("United States (Letter paper)", "Estados Unidos (papel Carta)"), 215.9, 279.4),
                ] {
                    if ui.add(egui::Button::new(name).min_size(vec2(200.0, 34.0))).clicked() {
                        open = false;
                        let wide = app.session.page().is_some_and(|p| p.width >= p.height);
                        let (w, h) = if wide { (h, w) } else { (w, h) };
                        let _ = app.run("page.setSize", json!({"width": format!("{w} mm"), "height": format!("{h} mm")}));
                        app.session.dirty = false;
                        app.canvas.fit_next = true;
                    }
                }
            });
        }
        Ask::Properties { title: named, author, about } => {
            title(ui, l("Properties of the drawing", "Propiedades del dibujo"));
            egui::Grid::new("properties").num_columns(2).spacing(vec2(16.0, 8.0)).show(ui, |ui| {
                for (label, v) in [(l("Title", "Título"), &mut *named), (l("Author", "Autor"), &mut *author)] {
                    ui.label(label);
                    ui.add(egui::TextEdit::singleline(v).char_limit(200).desired_width(320.0));
                    ui.end_row();
                }
                ui.label(l("Description", "Descripción"));
                ui.add(egui::TextEdit::multiline(about).char_limit(2000).desired_rows(3).desired_width(320.0));
                ui.end_row();
            });
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if accept(ui, l("Accept", "Aceptar")) {
                    open = false;
                    let set = app.run("file.properties", json!({"title": named, "author": author, "description": about})).is_ok();
                    if set && app.session.path.is_some() {
                        let _ = app.run("file.save", json!({}));
                    }
                }
                open &= !cancel(ui);
            });
        }
        #[cfg(not(target_arch = "wasm32"))]
        Ask::Recover(list) => {
            title(ui, l("Drawings to recover", "Dibujos por recuperar"));
            ui.label(l(
                "VisioCraft closed with changes that were not saved. These copies were kept:",
                "VisioCraft se cerró con cambios sin guardar. Se conservaron estas copias:",
            ));
            ui.add_space(8.0);
            let mut chosen = None;
            egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                for (i, x) in list.iter().enumerate() {
                    ui.horizontal(|ui| {
                        let name =
                            if x.from.is_empty() { l("Drawing without a name", "Dibujo sin nombre").to_string() } else { name_and_folder(&x.from).0 };
                        ui.add_sized(
                            vec2(230.0, 26.0),
                            egui::Label::new(format!("{name} · {}", crate::backstage::ago(x.age.as_secs() / 60))).truncate(),
                        );
                        if ui.button(l("Open", "Abrir")).clicked() {
                            chosen = Some((i, true));
                        }
                        if ui.button(l("Delete", "Eliminar")).clicked() {
                            chosen = Some((i, false));
                        }
                    });
                }
            });
            if let Some((i, keep)) = chosen {
                let x = list.remove(i);
                if keep {
                    open = false;
                    app.recover(&x);
                } else {
                    crate::recovery::delete(&x.path);
                }
                open &= !list.is_empty();
            }
            ui.add_space(10.0);
            if ui.button(l("Later", "Más tarde")).clicked() {
                open = false;
            }
        }
    }
    open
}
