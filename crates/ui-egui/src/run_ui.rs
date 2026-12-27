//! The `ui.*` commands: what the interface does that is not a change to the drawing. The control
//! channel runs them too; only a person's own click ([`VisioApp::ask`]) opens a system window.

use serde_json::{Value, json};
use visiocraft_engine::doc::ShapeId;

use crate::{BackstagePage, Dialog, Pane, Tool, VisioApp, canvas, dialogs, i18n, macros, ribbon, windows};

/// Kinds of file a button asks for.
#[derive(Clone, Copy)]
enum Kind {
    Picture,
    Cad,
    Table,
    Workflow,
    Plugin,
    Any,
}

impl VisioApp {
    pub(crate) fn run_ui(&mut self, id: &str, p: &Value) -> Result<Value, String> {
        let s = |k: &str| p.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        match id {
            "ui.tab" => {
                let tab = s("tab");
                if tab == "File" {
                    self.ui.backstage = true;
                } else if ribbon::TABS.contains(&tab.as_str()) || self.ui.prefs.settings.ribbon.tabs.iter().any(|t| t.id == tab) {
                    self.ui.backstage = false;
                    self.ui.pen_tab |= tab == "Draw";
                    self.ui.tab = tab;
                } else {
                    return Err(format!("no tab {tab}"));
                }
            }
            "ui.backstage" => {
                if p.get("page").and_then(Value::as_str) == Some("options") {
                    crate::options::open(self, crate::options::Page::General);
                } else if let Some(page) = p.get("page").and_then(Value::as_str) {
                    self.ui.backstage_page = BackstagePage::parse(page).ok_or_else(|| format!("no page {page}"))?;
                    self.ui.backstage = true;
                } else {
                    self.ui.backstage = p.get("value").and_then(Value::as_bool).unwrap_or(!self.ui.backstage);
                }
            }
            "ui.collapseRibbon" => {
                self.ui.ribbon_collapsed = p.get("value").and_then(Value::as_bool).unwrap_or(!self.ui.ribbon_collapsed);
            }
            "ui.search" => {
                self.ui.search = dialogs::Search { text: s("text"), ..dialogs::Search::default() };
                self.ui.dialog = Some(Dialog::Search);
            }
            "ui.shortcuts" => self.ui.dialog = Some(Dialog::Shortcuts),
            "ui.about" => self.ui.dialog = Some(Dialog::About),
            "ui.icons" => self.ui.dialog = Some(Dialog::Icons),
            "ui.closeDialog" => {
                self.ui.dialog = None;
                self.ui.options = None;
            }
            "ui.options" => {
                let page = p.get("page").and_then(Value::as_str).unwrap_or("general");
                crate::options::open(self, crate::options::Page::parse(page).ok_or_else(|| format!("no page {page}"))?);
            }
            "ui.properties" => self.ask_properties(),
            "ui.tool" => {
                self.canvas.tool = Tool::parse(&s("tool")).ok_or_else(|| format!("no tool {}", s("tool")))?;
                self.session.view.tool = s("tool");
                self.ui.last_tool = s("tool");
                if matches!(self.canvas.tool, Tool::Rectangle | Tool::Ellipse | Tool::Line | Tool::Arc | Tool::Freeform) {
                    self.ui.outline_tool = s("tool");
                }
            }
            "ui.pane" => {
                let pane = Pane::parse(&s("pane")).ok_or_else(|| format!("no pane {}", s("pane")))?;
                if pane == Pane::Sheet
                    && !self.ui.prefs.settings.one_sheet
                    && let Some(id) = self.selected()
                {
                    // Each shape's sheet in its own window.
                    if !self.ui.sheets.contains(&id.0) && self.ui.sheets.len() < 12 {
                        self.ui.sheets.push(id.0);
                    }
                    return Ok(json!({"ok": true}));
                }
                self.ui.pane = if self.ui.pane == Some(pane) { None } else { Some(pane) };
            }
            "ui.shapesPanel" => self.ui.shapes_panel = p.get("value").and_then(Value::as_bool).unwrap_or(!self.ui.shapes_panel),
            "ui.dark" => {
                self.ui.dark = p.get("value").and_then(Value::as_bool).unwrap_or(!self.ui.dark);
                self.ui.prefs.theme = if self.ui.dark { "dark" } else { "light" }.into();
            }
            "ui.language" => {
                i18n::set_language(&s("language"));
                self.ui.prefs.language = i18n::language().into();
                self.ui.prefs.put_language_first();
                let _ = self.session.run("view.language", &json!({"language": s("language")}));
            }
            "ui.zoom" => {
                canvas::before_zoom(self);
                if let Some(to) = p.get("to").and_then(Value::as_f64) {
                    self.canvas.zoom_to(to * canvas::PX_PER_IN);
                } else if let Some(by) = p.get("by").and_then(Value::as_f64) {
                    self.canvas.zoom_by(by);
                }
            }
            "ui.zoomFit" => self.canvas.fit_next = true,
            "ui.zoomWidth" => canvas::fit_width(self),
            "ui.find" => self.ui.find = Some(String::new()),
            "ui.fontStep" => {
                let by = p.get("by").and_then(Value::as_f64).unwrap_or(1.0);
                let ids = self.session.selection.clone();
                for i in ids {
                    let cur = self.session.num(i, "Char.Size") * 72.0;
                    let _ = self.session.run("format.font", &json!({"ids": [i.0], "size": (cur + by).max(4.0)}));
                }
            }
            "ui.fontToggle" => {
                let what = s("what");
                let on = self.session.selection.first().is_some_and(|i| match what.as_str() {
                    "strike" => self.session.num(*i, "Char.Strikethru") > 0.0,
                    "italic" => self.session.num(*i, "Char.Style") as u32 & 2 != 0,
                    "underline" => self.session.num(*i, "Char.Style") as u32 & 4 != 0,
                    _ => self.session.num(*i, "Char.Style") as u32 & 1 != 0,
                });
                return self.session.run("format.font", &json!({ what: !on })).map_err(|e| e.to_string());
            }
            "ui.editText" => canvas::edit_selected(self),
            "ui.comment" => {
                self.ui.pane = Some(Pane::Comments);
            }
            "ui.state" => {
                return Ok(json!({
                    "tab": self.ui.tab, "backstage": self.ui.backstage, "pane": self.ui.pane.map(|p| format!("{p:?}")),
                    "tool": format!("{:?}", self.canvas.tool), "zoom": self.canvas.scale / canvas::PX_PER_IN, "status": self.ui.status,
                    "dialog": self.ui.dialog.map(|d| format!("{d:?}")), "ask": self.ask.is_some(), "backstagePage": format!("{:?}", self.ui.backstage_page),
                    "dirty": self.session.dirty, "path": self.session.path,
                    "selection": self.session.selection.iter().map(|i| i.0).collect::<Vec<_>>(), "language": i18n::language(),
                    "canvas": {
                        "rect": [self.canvas.rect().min.x, self.canvas.rect().min.y, self.canvas.rect().max.x, self.canvas.rect().max.y],
                        "origin": [self.canvas.origin.x, self.canvas.origin.y], "scale": self.canvas.scale,
                        "editing": self.canvas.editing.as_ref().map(|(id, _)| id.0),
                    },
                }));
            }
            _ => return self.run_ribbon_ui(id, p),
        }
        Ok(json!({"ok": true}))
    }

    /// The commands of the redesigned ribbon.
    fn run_ribbon_ui(&mut self, id: &str, p: &Value) -> Result<Value, String> {
        let s = |k: &str| p.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        let dialog = match id {
            "ui.zoomDialog" => Some(Dialog::Zoom),
            "ui.screenTip" => Some(Dialog::ScreenTip),
            "ui.synonyms" => Some(Dialog::Synonyms),
            "ui.chart" => Some(Dialog::Chart),
            "ui.pageSetup" => Some(Dialog::PageSetup),
            "ui.viewOptions" => Some(Dialog::ViewOptions),
            "ui.layoutOptions" => Some(Dialog::LayoutOptions),
            "ui.pasteSpecial" => Some(Dialog::PasteSpecial),
            "ui.spacing" => Some(Dialog::Spacing),
            "ui.distribute" => Some(Dialog::Distribute),
            "ui.assignLayer" => Some(Dialog::AssignLayer),
            "ui.selectType" => Some(Dialog::SelectType),
            "ui.help" => Some(Dialog::Help),
            "ui.support" => Some(Dialog::Support),
            "ui.feedback" => Some(Dialog::Feedback),
            "ui.learn" => Some(Dialog::Learn),
            _ => None,
        };
        if let Some(d) = dialog {
            crate::dialogs_more::prepare(self, d);
            self.ui.dialog = Some(d);
            return Ok(json!({"ok": true}));
        }
        match id {
            "ui.format" => crate::menus::open_format(self, p),
            "ui.selectMode" => {
                self.canvas.lasso = match s("mode").as_str() {
                    "area" => false,
                    "lasso" => true,
                    m => return Err(format!("no mode {m}")),
                };
                return self.run_ui("ui.tool", &json!({"tool": "pointer"}));
            }
            "ui.link" | "ui.importData" | "ui.orgFromCsv" | "ui.erFromSql" | "ui.dataToFlowchart" | "ui.tag" => self.data_form(id),
            "ui.insertPicture" => return self.insert_file(id, Kind::Picture, "insert.image"),
            "ui.insertCad" => return self.insert_file(id, Kind::Cad, "insert.cad"),
            "ui.insertObject" => return self.insert_file(id, Kind::Any, "insert.object"),
            "ui.workflowImport" => {
                let r = self.insert_file(id, Kind::Workflow, "workflow.import")?;
                self.canvas.fit_next |= r.get("path").is_some();
                return Ok(r);
            }
            "ui.quickImport" => return self.quick_import(),
            "ui.installPlugin" => {
                if let Some(path) = self.pick(Kind::Plugin) {
                    let name = std::path::Path::new(&path).file_stem().and_then(|n| n.to_str()).unwrap_or("plugin").to_string();
                    let r = self.engine("plugin.install", json!({"name": name, "path": path}))?;
                    self.ui.status = format!("{} {}", i18n::tl("Installed"), name);
                    return Ok(r);
                }
            }
            "ui.workflowExport" => return self.workflow_export(),
            "ui.saveReport" => return self.save_report(),
            "ui.verticalText" => {
                let made = self.engine("insert.text", json!({}))?;
                if let Some(id) = made.get("id").and_then(Value::as_u64) {
                    self.engine("text.rotate", json!({"ids": [id]}))?;
                }
                return Ok(made);
            }
            "ui.transparency" => {
                let t = p.get("value").and_then(Value::as_f64).unwrap_or(0.0);
                self.engine("format.fill", json!({"transparency": t}))?;
            }
            "ui.undoTimes" => {
                for _ in 0..p.get("times").and_then(Value::as_u64).unwrap_or(1).min(100) {
                    self.engine("edit.undo", json!({}))?;
                }
            }
            "ui.report" => {
                self.ui.pane = Some(Pane::Report);
            }
            "ui.checkDiagram" => {
                self.ui.pane = Some(Pane::Issues);
                let v = self.engine("diagram.validate", json!({}))?;
                let n = v.get("issues").and_then(Value::as_array).map_or(0, Vec::len);
                self.ui.status = if n == 0 { i18n::tl("No issues found").into() } else { format!("{}: {n}", i18n::tl("Issues")) };
                return Ok(v);
            }
            "ui.ignoreIssue" => {
                let Some((rule, shape)) = self.ui.issue.take() else {
                    self.ui.pane = Some(Pane::Issues);
                    self.ui.status = i18n::l("Choose the issue to ignore in the pane.", "Elija en el panel el problema que quiere omitir.").into();
                    return Ok(json!({"ok": false}));
                };
                let shape = if p.get("rule").and_then(Value::as_bool) == Some(true) { None } else { shape };
                return self.engine("diagram.ignore", json!({"rule": rule, "shape": shape}));
            }
            "ui.commentMarks" => self.ui.hide_comments = !self.ui.hide_comments,
            _ if id.starts_with("ui.pen") || id.starts_with("ui.ink") || matches!(id, "ui.openPen" | "ui.closePen") => {
                return self.pen_command(id, p);
            }
            "ui.newWindow" => windows::open(self)?,
            "ui.arrangeWindows" => self.place_windows = Some(windows::Place::Tile),
            "ui.cascadeWindows" => self.place_windows = Some(windows::Place::Cascade),
            "ui.switchWindow" => {
                let i = p.get("index").and_then(Value::as_u64).and_then(|i| usize::try_from(i).ok()).unwrap_or(0);
                windows::focus(self, i)?;
            }
            "ui.macroRecord" => macros::toggle(self),
            "ui.macroRun" if !self.ui.prefs.settings.automation => {
                return Err(i18n::l(
                    "Macros are turned off in File › Options › Advanced.",
                    "Las macros están desactivadas en Archivo › Opciones › Avanzadas.",
                )
                .into());
            }
            "ui.macroRun" => {
                let n = macros::run(self, &s("name"))?;
                self.ui.status = format!("{}: {n} {}", s("name"), i18n::l("steps", "pasos"));
            }
            "ui.macroDelete" => {
                let name = s("name");
                self.ui.prefs.macros.retain(|m| m.name != name);
            }
            _ => return Err(format!("unknown command `{id}`")),
        }
        Ok(json!({"ok": true}))
    }

    fn engine(&mut self, id: &str, p: Value) -> Result<Value, String> {
        self.session.run(id, &p).map_err(|e| e.to_string())
    }

    /// The Data pane with the form of a command.
    fn data_form(&mut self, id: &str) {
        self.ui.pane = Some(Pane::Data);
        self.panes.data_mode = id.trim_start_matches("ui.").to_string();
        self.ui.data_text.clear();
    }

    /// Asks for a file, if a person pressed the button (never while testing).
    fn pick(&self, kind: Kind) -> Option<String> {
        if !self.asking {
            return None;
        }
        #[cfg(all(not(target_arch = "wasm32"), not(test)))]
        {
            let d = rfd::FileDialog::new();
            let d = match kind {
                Kind::Picture => d.add_filter("PNG", &["png"]),
                Kind::Cad => d.add_filter("DXF", &["dxf"]),
                Kind::Table => d.add_filter("CSV, XLSX", &["csv", "xlsx"]),
                Kind::Workflow => d.add_filter("JSON", &["json"]),
                Kind::Plugin => d.add_filter("WebAssembly", &["wasm"]),
                Kind::Any => d,
            };
            d.pick_file().map(|p| p.to_string_lossy().to_string())
        }
        #[cfg(any(target_arch = "wasm32", test))]
        {
            let _ = kind;
            None
        }
    }

    /// Whether this build can ask for files at all.
    fn can_pick(&self) -> bool {
        self.asking && cfg!(all(not(target_arch = "wasm32"), not(test)))
    }

    /// Inserts a file chosen now; without that window, the pane asks for its path or text.
    fn insert_file(&mut self, id: &str, kind: Kind, command: &str) -> Result<Value, String> {
        if !self.can_pick() {
            self.data_form(id);
            return Ok(json!({"ok": true}));
        }
        let Some(path) = self.pick(kind) else { return Ok(json!({"ok": false})) };
        let mut r = self.engine(command, json!({"path": path}))?;
        if let Some(o) = r.as_object_mut() {
            o.insert("path".into(), json!(path));
        }
        Ok(r)
    }

    /// A table chosen and brought in at once, linked to the selected shapes (or to all) by text.
    fn quick_import(&mut self) -> Result<Value, String> {
        if !self.can_pick() {
            self.data_form("ui.importData");
            return Ok(json!({"ok": true}));
        }
        let Some(path) = self.pick(Kind::Table) else { return Ok(json!({"ok": false})) };
        let name = std::path::Path::new(&path).file_stem().and_then(|n| n.to_str()).unwrap_or("datos").to_string();
        self.engine("data.import", json!({"path": path, "name": name}))?;
        let linked = self.engine("data.link", json!({"source": name}))?;
        let n = linked.get("linked").and_then(Value::as_u64).unwrap_or(0);
        self.ui.pane = Some(Pane::Data);
        self.ui.status = format!("{name}: {n} {}", i18n::l("shapes linked", "formas vinculadas"));
        Ok(linked)
    }

    /// Writes text to a file chosen now; without that window, it goes to the Data pane to copy.
    fn save_text(&mut self, name: &str, ext: &str, text: String) -> Result<Value, String> {
        #[cfg(all(not(target_arch = "wasm32"), not(test)))]
        if self.asking {
            let Some(path) = rfd::FileDialog::new().set_file_name(format!("{name}.{ext}")).add_filter(ext, &[ext]).save_file() else {
                return Ok(json!({"ok": false}));
            };
            std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.to_string_lossy()))?;
            self.ui.status = format!("{} {}", i18n::l("Saved", "Guardado"), path.to_string_lossy());
            return Ok(json!({"ok": true}));
        }
        self.data_form("ui.text");
        self.ui.data_text = text;
        self.ui.status = format!("{name}.{ext}");
        Ok(json!({"ok": true}))
    }

    fn workflow_export(&mut self) -> Result<Value, String> {
        let v = self.engine("workflow.export", json!({}))?;
        let text = v.get("json").and_then(Value::as_str).unwrap_or("").to_string();
        self.save_text(i18n::l("workflow", "flujo"), "json", text)
    }

    fn save_report(&mut self) -> Result<Value, String> {
        let v = self.engine("report.shapes", json!({"all_pages": self.ui.forms.report_all}))?;
        let text = v.get("csv").and_then(Value::as_str).unwrap_or("").to_string();
        self.save_text(i18n::l("report", "informe"), "csv", text)
    }

    /// The pen's tab: its colour and thickness, and how strokes become shapes.
    fn pen_command(&mut self, id: &str, p: &Value) -> Result<Value, String> {
        match id {
            "ui.openPen" => {
                self.ui.pen_tab = true;
                self.ui.tab = "Draw".into();
                return self.run_ui("ui.tool", &json!({"tool": "pen"}));
            }
            "ui.closePen" => {
                self.ui.pen_tab = false;
                self.ui.ink_open = None;
                if self.ui.tab == "Draw" {
                    self.ui.tab = "Home".into();
                }
                return self.run_ui("ui.tool", &json!({"tool": "pointer"}));
            }
            "ui.penColor" => {
                let c = p.get("color").and_then(Value::as_str).unwrap_or("");
                let ok = c.len() == 7 && c.strip_prefix('#').is_some_and(|h| h.chars().all(|x| x.is_ascii_hexdigit()));
                if !ok {
                    return Err(i18n::l("Write the colour as #RRGGBB.", "Escriba el color como #RRGGBB.").into());
                }
                self.ui.pen_color = c.to_string();
            }
            "ui.penWidth" => {
                let w = p.get("width").and_then(Value::as_f64).filter(|w| w.is_finite()).unwrap_or(1.5);
                self.ui.pen_width = w.clamp(0.25, 40.0);
            }
            "ui.inkAuto" => {
                self.ui.ink_auto = p.get("value").and_then(Value::as_bool).unwrap_or(!self.ui.ink_auto);
                self.ui.ink_open = None;
            }
            "ui.inkClose" => {
                if let Some(id) = self.ui.ink_open.take()
                    && self.session.shape(ShapeId(id)).is_some()
                {
                    return self.engine("select.set", json!({"ids": [id]}));
                }
            }
            "ui.inkToText" => {
                let v = self.engine("ink.toText", json!({}))?;
                self.ui.ink_open = None;
                if let Some(id) = v.get("id").and_then(Value::as_u64) {
                    // Open, to correct what was read wrong.
                    self.engine("select.set", json!({"ids": [id]}))?;
                    self.run_ui("ui.tool", &json!({"tool": "pointer"}))?;
                    canvas::edit_selected(self);
                }
                return Ok(v);
            }
            _ => return Err(format!("unknown command `{id}`")),
        }
        Ok(json!({"ok": true}))
    }
}
