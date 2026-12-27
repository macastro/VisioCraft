//! The pages of File › Options that are lists (the ribbon, the quick access toolbar and the
//! add-ins) and the small windows the options open.

use egui::{Rect, Sense, Ui, pos2, vec2};
use serde_json::{Value, json};

use crate::VisioApp;
use crate::i18n::{l, tl};
use crate::options::{Draft, button, button_if, check, framed_list, icon_list, info, list_row, note, paint_box, section};
use crate::prefs::Prefs;
use crate::settings::{GROUPS, GroupPref, Look, MOST_COMMANDS, MOST_GROUPS, MOST_TABS, OWN_TABS, RibbonPrefs, SEPARATOR, TabPref, clean_bar};
use crate::theme::Tokens;
use crate::{catalog, icons};

/// What is chosen in the tree of the ribbon.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Place {
    Tab(String),
    /// One of the program's groups: `Home/Font`.
    Own(String),
    /// One of the person's groups, by its position.
    Group(usize),
    Command(usize, usize),
}

/// A small window over the options.
pub(crate) enum Sub {
    Message(String),
    AutoCorrect {
        from: String,
        to: String,
    },
    Dictionaries {
        word: String,
    },
    Places,
    /// Another name for what is chosen in the tree.
    Rename(String),
    /// Icon and name of a button.
    Button {
        key: String,
        look: Look,
    },
    DeleteDrafts(usize),
    Assistant,
    Manage,
}

#[cfg(all(not(test), not(target_arch = "wasm32")))]
mod system {
    pub fn pick_folder() -> Option<String> {
        rfd::FileDialog::new().pick_folder().map(|p| p.to_string_lossy().to_string())
    }

    pub fn pick_file(kind: &str, ext: &[&str]) -> Option<String> {
        rfd::FileDialog::new().add_filter(kind, ext).pick_file().map(|p| p.to_string_lossy().to_string())
    }

    pub fn pick_save(name: &str, ext: &str) -> Option<String> {
        rfd::FileDialog::new().add_filter(ext, &[ext]).set_file_name(name).save_file().map(|p| p.to_string_lossy().to_string())
    }
}

/// Neither the tests nor the browser open the system's windows.
#[cfg(any(test, target_arch = "wasm32"))]
mod system {
    pub fn pick_folder() -> Option<String> {
        None
    }

    pub fn pick_file(_kind: &str, _ext: &[&str]) -> Option<String> {
        None
    }

    pub fn pick_save(_name: &str, _ext: &str) -> Option<String> {
        None
    }
}

pub(crate) use system::pick_folder;

/// The ribbon and the quick access toolbar as a file to take to another computer.
pub fn export_bars(p: &Prefs) -> String {
    let s = &p.settings;
    let v = json!({"visiocraftBars": 1, "ribbon": s.ribbon, "qat": p.qat, "qatBelow": s.qat_below, "qatLooks": s.qat_looks});
    serde_json::to_string_pretty(&v).unwrap_or_default()
}

/// Reads such a file.
pub fn import_bars(p: &mut Prefs, text: &str) -> Result<(), String> {
    let wrong = || l("This file has no customizations of VisioCraft", "Este archivo no tiene personalizaciones de VisioCraft").to_string();
    let v: Value = serde_json::from_str(text).map_err(|_| wrong())?;
    if v.get("visiocraftBars").and_then(Value::as_u64) != Some(1) {
        return Err(wrong());
    }
    fn part<T: serde::de::DeserializeOwned>(v: &Value, k: &str) -> Option<T> {
        v.get(k).and_then(|x| serde_json::from_value(x.clone()).ok())
    }
    let ribbon: RibbonPrefs = part(&v, "ribbon").ok_or_else(wrong)?;
    let qat: Vec<String> = part(&v, "qat").ok_or_else(wrong)?;
    p.settings.ribbon = ribbon.sanitized();
    p.qat = clean_bar(qat);
    p.settings.qat_below = part(&v, "qatBelow").unwrap_or(false);
    p.settings.qat_looks = part(&v, "qatLooks").unwrap_or_default();
    p.settings = p.settings.clone().sanitized();
    Ok(())
}

/// The commands to choose from, on the left of both pages; the one clicked twice.
fn commands(app: &VisioApp, ui: &mut Ui, d: &mut Draft, t: &Tokens, size: egui::Vec2) -> Option<String> {
    ui.horizontal(|ui| {
        ui.label(l("Choose commands from:", "Comandos disponibles en:"));
        info(
            ui,
            l("The commands of each tab, those on none, and your macros.", "Los comandos de cada pestaña, los que no están en ninguna y sus macros."),
        );
    });
    let sources = catalog::sources();
    let now = sources.iter().find(|s| s.0 == d.source).map(|s| s.1.clone()).unwrap_or_default();
    egui::ComboBox::from_id_salt("commands-from").width(size.x - 10.0).height(360.0).selected_text(now).show_ui(ui, |ui| {
        for (code, name) in sources {
            ui.selectable_value(&mut d.source, code.to_string(), name);
        }
    });
    let list = catalog::from(app, &d.source);
    let mut rows: Vec<(String, String)> = Vec::with_capacity(list.len() + 1);
    let mut keys: Vec<String> = Vec::with_capacity(list.len() + 1);
    if d.page == crate::options::Page::QuickAccess {
        rows.push((String::new(), l("<Separator>", "<Separador>").to_string()));
        keys.push(SEPARATOR.into());
    }
    for e in list {
        rows.push((if e.icon.is_empty() { "dot".into() } else { e.icon.to_string() }, e.label));
        keys.push(e.key);
    }
    let mut at = d.command.as_ref().and_then(|c| keys.iter().position(|k| k == c)).unwrap_or(usize::MAX);
    let twice = icon_list(ui, t, "commands", size, &rows, &mut at);
    d.command = keys.get(at).cloned();
    twice.and_then(|i| keys.get(i).cloned())
}

/// The two lists, with the buttons between them; `left` and `right` get their size.
fn columns(ui: &mut Ui) -> (f32, f32) {
    let middle = 96.0;
    let side = 40.0;
    let w = ((ui.available_width() - middle - side - 14.0) / 2.0).max(110.0);
    let h = (ui.ctx().content_rect().height() - 390.0).clamp(150.0, 430.0);
    (w, h)
}

/// Buttons in the middle: whether each was pressed.
fn between(ui: &mut Ui, h: f32, add: bool, remove: bool) -> (bool, bool) {
    let mut hit = (false, false);
    ui.allocate_ui_with_layout(vec2(104.0, h + 50.0), egui::Layout::top_down(egui::Align::Center), |ui| {
        ui.add_space(h / 2.0);
        hit.0 = button_if(ui, add, l("Add >>", "Agregar >>"));
        hit.1 = button_if(ui, remove, l("<< Remove", "<< Quitar"));
    });
    hit
}

/// Up and down, at the right of a list: -1, 1 or 0.
fn up_down(ui: &mut Ui, h: f32) -> i32 {
    let mut by = 0;
    ui.vertical(|ui| {
        ui.add_space(h / 2.0 + 10.0);
        for (icon, name, n) in [("chevronUp", l("Move up", "Subir"), -1), ("chevronDown", l("Move down", "Bajar"), 1)] {
            let r = crate::widgets::icon_button(ui, icon, name, "", 28.0, false);
            note(&r, name);
            if r.clicked() {
                by = n;
            }
        }
    });
    by
}

/// Swaps an element with its neighbour; where it ends.
fn shift<T>(list: &mut [T], at: usize, by: i32) -> usize {
    let to = if by < 0 { at.checked_sub(1) } else { at.checked_add(1) };
    match to.filter(|t| at < list.len() && *t < list.len() && by != 0) {
        Some(t) => {
            list.swap(at, t);
            t
        }
        None => at,
    }
}

fn reset_and_files(ui: &mut Ui, d: &mut Draft, only: &str, reset: impl FnOnce(&mut Prefs)) {
    ui.horizontal_wrapped(|ui| {
        ui.label(l("Customizations:", "Personalizaciones:"));
        let mut one = false;
        let mut all = false;
        let r = ui.menu_button(format!("{} ⏷", l("Reset", "Restablecer")), |ui| {
            one = ui.button(only).clicked();
            all = ui.button(l("Reset all customizations", "Restablecer todas las personalizaciones")).clicked();
        });
        note(&r.response, l("Reset", "Restablecer"));
        info(ui, l("Nothing is lost until you accept.", "No se pierde nada hasta que acepte."));
        if one {
            reset(&mut d.prefs);
        }
        if all {
            let new = Prefs::default();
            d.prefs.qat = new.qat;
            let s = &mut d.prefs.settings;
            (s.ribbon, s.qat_below) = (RibbonPrefs::default(), false);
            s.qat_looks.clear();
            s.qat_files.clear();
        }
        ui.menu_button(format!("{} ⏷", l("Import/Export", "Importar o exportar")), |ui| {
            if ui.button(l("Import customization file…", "Importar archivo de personalización…")).clicked()
                && let Some(p) = system::pick_file("json", &["json"])
            {
                let small = std::fs::metadata(&p).is_ok_and(|m| m.len() < 2_000_000);
                let text = if small { std::fs::read_to_string(&p).unwrap_or_default() } else { String::new() };
                d.note = match import_bars(&mut d.prefs, &text) {
                    Ok(()) => l("Imported: press Accept to keep it.", "Importado: pulse Aceptar para conservarlo.").into(),
                    Err(e) => e,
                };
            }
            if ui.button(l("Export all customizations…", "Exportar todas las personalizaciones…")).clicked()
                && let Some(p) = system::pick_save("VisioCraft.json", "json")
            {
                d.note = match std::fs::write(&p, export_bars(&d.prefs)) {
                    Ok(()) => format!("{} {p}", l("Saved in", "Guardado en")),
                    Err(e) => e.to_string(),
                };
            }
        });
    });
    if !d.note.is_empty() {
        ui.label(&d.note);
    }
}

pub(crate) fn ribbon(app: &VisioApp, ui: &mut Ui, d: &mut Draft, t: &Tokens) {
    let (w, h) = columns(ui);
    let mut add = false;
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width(w);
            add = commands(app, ui, d, t, vec2(w, h)).is_some();
        });
        let into = target(d);
        let hit = between(ui, h, d.command.is_some(), removable(d));
        if add || hit.0 {
            match into {
                Some(g) => add_command(d, g),
                None => {
                    d.note = l(
                        "Commands go in groups of yours: choose one, or press New Group.",
                        "Los comandos van en grupos suyos: elija uno o pulse Nuevo grupo.",
                    )
                    .into()
                }
            }
        }
        if hit.1 {
            remove(d);
        }
        ui.vertical(|ui| {
            ui.set_width(w);
            ui.horizontal(|ui| {
                ui.label(l("Customize the ribbon:", "Personalizar la cinta de opciones:"));
                info(
                    ui,
                    l(
                        "The boxes show or hide each tab and group. File is always there.",
                        "Las casillas muestran u ocultan cada pestaña y grupo. Archivo está siempre.",
                    ),
                );
            });
            let kinds =
                [("all", "All Tabs", "Todas las pestañas"), ("main", "Main Tabs", "Pestañas principales"), ("own", "Your Tabs", "Sus pestañas")];
            let now = kinds.iter().find(|k| k.0 == d.tabs_shown).map_or("", |k| l(k.1, k.2));
            egui::ComboBox::from_id_salt("tabs-shown").width(w - 10.0).selected_text(now).show_ui(ui, |ui| {
                for (k, en, es) in kinds {
                    ui.selectable_value(&mut d.tabs_shown, k, l(en, es));
                }
            });
            tree(app, ui, d, t, vec2(w, h));
        });
        let by = up_down(ui, h);
        if by != 0 {
            move_place(d, by);
        }
    });
    ui.horizontal_wrapped(|ui| {
        if button_if(ui, d.prefs.settings.ribbon.tabs.len() < MOST_TABS, l("New Tab", "Nueva pestaña")) {
            new_tab(d);
        }
        if button_if(ui, d.prefs.settings.ribbon.groups.len() < MOST_GROUPS, l("New Group", "Nuevo grupo")) {
            new_group(d);
        }
        if button_if(ui, !matches!(d.place, Place::Command(..)), l("Rename…", "Cambiar nombre…")) {
            d.sub = Some(Sub::Rename(name_of(d)));
        }
    });
    reset_and_files(ui, d, l("Reset only the ribbon", "Restablecer solo la cinta de opciones"), |p| p.settings.ribbon = RibbonPrefs::default());
}

/// The tab of what is chosen.
fn tab_of(d: &Draft) -> String {
    let groups = &d.prefs.settings.ribbon.groups;
    match &d.place {
        Place::Tab(t) => t.clone(),
        Place::Own(k) => k.split('/').next().unwrap_or("Home").to_string(),
        Place::Group(g) | Place::Command(g, _) => groups.get(*g).map_or_else(|| "Home".into(), |g| g.tab.clone()),
    }
}

/// The group that gets the command: the one chosen, or the last of the person's in that tab.
fn target(d: &Draft) -> Option<usize> {
    let groups = &d.prefs.settings.ribbon.groups;
    match &d.place {
        Place::Group(g) | Place::Command(g, _) if *g < groups.len() => Some(*g),
        _ => {
            let tab = tab_of(d);
            groups.iter().rposition(|g| g.tab == tab)
        }
    }
}

fn add_command(d: &mut Draft, g: usize) {
    let Some(key) = d.command.clone() else { return };
    let Some(group) = d.prefs.settings.ribbon.groups.get_mut(g) else { return };
    if !group.commands.contains(&key) && group.commands.len() < MOST_COMMANDS {
        group.commands.push(key);
        d.place = Place::Command(g, group.commands.len() - 1);
        d.note.clear();
    }
}

fn removable(d: &Draft) -> bool {
    match &d.place {
        Place::Tab(t) => t.starts_with("user-"),
        Place::Own(k) => !d.prefs.settings.ribbon.hidden.contains(k),
        _ => true,
    }
}

fn remove(d: &mut Draft) {
    let r = &mut d.prefs.settings.ribbon;
    match d.place.clone() {
        Place::Tab(t) if t.starts_with("user-") => {
            r.tabs.retain(|x| x.id != t);
            r.groups.retain(|g| g.tab != t);
            d.place = Place::Tab("Home".into());
        }
        Place::Tab(_) => {}
        // One of the program's is only hidden: its box brings it back.
        Place::Own(k) => {
            if !r.hidden.contains(&k) {
                r.hidden.push(k);
            }
        }
        Place::Group(g) => {
            if g < r.groups.len() {
                let tab = r.groups.remove(g).tab;
                d.place = Place::Tab(tab);
            }
        }
        Place::Command(g, c) => {
            if let Some(group) = r.groups.get_mut(g)
                && c < group.commands.len()
            {
                group.commands.remove(c);
                d.place = if group.commands.is_empty() { Place::Group(g) } else { Place::Command(g, c.min(group.commands.len() - 1)) };
            }
        }
    }
}

fn move_place(d: &mut Draft, by: i32) {
    let r = &mut d.prefs.settings.ribbon;
    match d.place.clone() {
        Place::Tab(t) => {
            if let Some(i) = r.tabs.iter().position(|x| x.id == t) {
                shift(&mut r.tabs, i, by);
            }
        }
        Place::Group(g) => {
            // Its neighbour of the same tab may be further in the list.
            let Some(tab) = r.groups.get(g).map(|x| x.tab.clone()) else { return };
            let same = |x: &(usize, &GroupPref)| x.1.tab == tab;
            let to = if by < 0 { r.groups.iter().enumerate().take(g).rfind(same) } else { r.groups.iter().enumerate().skip(g + 1).find(same) };
            if let Some(to) = to.map(|x| x.0) {
                r.groups.swap(g, to);
                d.place = Place::Group(to);
            }
        }
        Place::Command(g, c) => {
            if let Some(group) = r.groups.get_mut(g) {
                d.place = Place::Command(g, shift(&mut group.commands, c, by));
            }
        }
        Place::Own(_) => d.note = l("The program's groups keep their order.", "Los grupos del programa conservan su orden.").into(),
    }
}

fn new_tab(d: &mut Draft) {
    let r = &mut d.prefs.settings.ribbon;
    let id = r.fresh();
    let after = match &d.place {
        Place::Tab(t) => r.tabs.iter().position(|x| x.id == *t),
        _ => None,
    };
    let at = after.map_or(r.tabs.len(), |i| i + 1);
    r.tabs.insert(at, TabPref { id: id.clone(), name: l("New Tab", "Nueva pestaña").into(), on: true });
    d.open_tabs.push(id.clone());
    d.place = Place::Tab(id);
    if d.tabs_shown == "main" {
        d.tabs_shown = "all";
    }
    new_group(d);
}

fn new_group(d: &mut Draft) {
    let tab = tab_of(d);
    if d.prefs.settings.ribbon.groups.len() >= MOST_GROUPS {
        return;
    }
    if !d.open_tabs.contains(&tab) {
        d.open_tabs.push(tab.clone());
    }
    let r = &mut d.prefs.settings.ribbon;
    r.groups.push(GroupPref { tab, name: l("New Group", "Nuevo grupo").into(), commands: Vec::new() });
    d.place = Place::Group(r.groups.len() - 1);
}

fn name_of(d: &Draft) -> String {
    let r = &d.prefs.settings.ribbon;
    match &d.place {
        Place::Tab(t) => r.name(t),
        Place::Own(k) => r.names.get(k).cloned().unwrap_or_else(|| tl(k.split('/').nth(1).unwrap_or("")).to_string()),
        Place::Group(g) | Place::Command(g, _) => r.groups.get(*g).map(|g| g.name.clone()).unwrap_or_default(),
    }
}

fn rename(d: &mut Draft, name: &str) {
    let name: String = name.trim().chars().take(40).collect();
    let r = &mut d.prefs.settings.ribbon;
    match &d.place {
        Place::Tab(t) => {
            if let Some(x) = r.tabs.iter_mut().find(|x| x.id == *t) {
                // Its own name is not kept: it changes with the language.
                x.name = if name == tl(&x.id) { String::new() } else { name };
            }
        }
        Place::Own(k) => {
            r.names.insert(k.clone(), name);
        }
        Place::Group(g) => {
            if let Some(x) = r.groups.get_mut(*g) {
                x.name = name;
            }
        }
        Place::Command(..) => {}
    }
}

/// The box of a row of the tree, at `x`; whether it was clicked.
fn tree_box(ui: &mut Ui, t: &Tokens, row: &egui::Response, x: f32, on: bool, name: &str) -> bool {
    let r = Rect::from_center_size(pos2(row.rect.min.x + x, row.rect.center().y), vec2(14.0, 14.0));
    let resp = ui.interact(r.expand(3.0), row.id.with("box"), Sense::click());
    paint_box(ui, r, on, true, t);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, name));
    note(&resp, &format!("☑ {name}"));
    resp.clicked()
}

fn tree(app: &VisioApp, ui: &mut Ui, d: &mut Draft, t: &Tokens, size: egui::Vec2) {
    framed_list(ui, t, "tree", size, |ui| {
        egui::ScrollArea::vertical().id_salt("tree").auto_shrink([false, false]).show(ui, |ui| {
            let tabs = d.prefs.settings.ribbon.tabs.clone();
            for tab in tabs {
                let own = OWN_TABS.contains(&tab.id.as_str());
                if (d.tabs_shown == "main" && !own) || (d.tabs_shown == "own" && own) {
                    continue;
                }
                let name = d.prefs.settings.ribbon.name(&tab.id);
                let open = d.open_tabs.contains(&tab.id);
                let row = list_row(ui, t, "", &name, 42.0, d.place == Place::Tab(tab.id.clone()));
                let arrow = Rect::from_center_size(pos2(row.rect.min.x + 10.0, row.rect.center().y), vec2(16.0, 16.0));
                icons::paint(ui.painter(), arrow.shrink(2.0), if open { "chevronDown" } else { "chevronRight" }, t.icon, t.accent);
                let fold = ui.interact(arrow, row.id.with("fold"), Sense::click()).clicked() || row.double_clicked();
                if fold {
                    if open {
                        d.open_tabs.retain(|x| *x != tab.id);
                    } else {
                        d.open_tabs.push(tab.id.clone());
                    }
                }
                if row.clicked() {
                    d.place = Place::Tab(tab.id.clone());
                }
                if tree_box(ui, t, &row, 28.0, tab.on, &name) {
                    d.prefs.settings.ribbon.show(&tab.id, !tab.on);
                }
                if open {
                    branch(app, ui, d, t, &tab.id);
                }
            }
        });
    });
}

/// The groups of a tab, and the commands of those that the person made.
fn branch(app: &VisioApp, ui: &mut Ui, d: &mut Draft, t: &Tokens, tab: &str) {
    for g in GROUPS.iter().filter(|g| g.0 == tab).flat_map(|g| g.1.iter()) {
        let key = format!("{tab}/{g}");
        let r = &d.prefs.settings.ribbon;
        let name = r.names.get(&key).filter(|n| !n.is_empty()).cloned().unwrap_or_else(|| tl(g).to_string());
        let on = !r.hidden.contains(&key);
        let row = list_row(ui, t, "", &name, 62.0, d.place == Place::Own(key.clone()));
        if row.clicked() {
            d.place = Place::Own(key.clone());
        }
        if tree_box(ui, t, &row, 48.0, on, &name) {
            let hidden = &mut d.prefs.settings.ribbon.hidden;
            if on { hidden.push(key) } else { hidden.retain(|h| *h != key) }
        }
    }
    for g in 0..d.prefs.settings.ribbon.groups.len() {
        let Some(group) = d.prefs.settings.ribbon.groups.get(g).filter(|x| x.tab == tab).cloned() else { continue };
        let name = format!("{} {}", group.name, l("(Custom)", "(personalizado)"));
        if list_row(ui, t, "", &name, 48.0, d.place == Place::Group(g)).clicked() {
            d.place = Place::Group(g);
        }
        for (c, key) in group.commands.iter().enumerate() {
            let (icon, name) = catalog::shown(app, key);
            if list_row(ui, t, &icon, &name, 80.0, d.place == Place::Command(g, c)).clicked() {
                d.place = Place::Command(g, c);
            }
        }
    }
}

pub(crate) fn quick_access(app: &VisioApp, ui: &mut Ui, d: &mut Draft, t: &Tokens) {
    let (w, h) = columns(ui);
    let path = app.session.path.clone();
    d.here &= path.is_some();
    ui.horizontal_top(|ui| {
        let mut twice = None;
        ui.vertical(|ui| {
            ui.set_width(w);
            twice = commands(app, ui, d, t, vec2(w, h));
        });
        let filled = !bar(d, path.as_deref()).is_empty();
        let hit = between(ui, h, d.command.is_some(), filled);
        let key = twice.or_else(|| d.command.clone().filter(|_| hit.0));
        let at = d.bar_at;
        let list = bar(d, path.as_deref());
        let at = at.min(list.len().saturating_sub(1));
        let mut now = at;
        if let Some(k) = key
            && (k == SEPARATOR || !list.contains(&k))
            && list.len() < MOST_COMMANDS
        {
            now = (at + 1).min(list.len());
            list.insert(now, k);
        }
        if hit.1 && at < list.len() {
            list.remove(at);
            now = at.saturating_sub(usize::from(at >= list.len()));
        }
        d.bar_at = now;
        ui.vertical(|ui| {
            ui.set_width(w);
            ui.horizontal(|ui| {
                ui.label(l("Customize the toolbar:", "Personalizar barra de herramientas:"));
                info(ui, l("For every drawing, or more buttons only for this one.", "Para todos los dibujos, o más botones solo para este."));
            });
            let name = path.as_deref().map(|p| crate::prefs::name_and_folder(p).0).unwrap_or_default();
            let (all, this) = (l("For all documents", "Para todos los documentos").to_string(), format!("{} {name}", l("Only for", "Solo para")));
            egui::ComboBox::from_id_salt("bar-of").width(w - 10.0).selected_text(if d.here { &this } else { &all }).show_ui(ui, |ui| {
                ui.selectable_value(&mut d.here, false, &all);
                if path.is_some() {
                    ui.selectable_value(&mut d.here, true, &this);
                } else {
                    ui.weak(l("Save the drawing to give it buttons of its own", "Guarde el dibujo para darle botones propios"));
                }
            });
            let rows: Vec<(String, String)> = bar(d, path.as_deref())
                .clone()
                .iter()
                .map(|k| if k == SEPARATOR { (String::new(), l("<Separator>", "<Separador>").to_string()) } else { draft_look(app, d, k) })
                .collect();
            icon_list(ui, t, "bar", vec2(w, h), &rows, &mut d.bar_at);
        });
        let by = up_down(ui, h);
        let at = d.bar_at;
        d.bar_at = shift(bar(d, path.as_deref()), at, by);
    });
    ui.horizontal_wrapped(|ui| {
        let at = d.bar_at;
        let key = bar(d, path.as_deref()).get(at).filter(|k| *k != SEPARATOR).cloned();
        if button_if(ui, key.is_some(), l("Modify…", "Modificar…"))
            && let Some(key) = key
        {
            let (icon, name) = draft_look(app, d, &key);
            d.sub = Some(Sub::Button { key, look: Look { icon, name } });
        }
        check(ui, &mut d.prefs.settings.qat_below, l("Show the toolbar below the ribbon", "Mostrar la barra por debajo de la cinta de opciones"));
    });
    reset_and_files(ui, d, l("Reset only the Quick Access Toolbar", "Restablecer solo la barra de acceso rápido"), |p| {
        p.qat = Prefs::default().qat;
        p.settings.qat_looks.clear();
        p.settings.qat_files.clear();
    });
}

/// The toolbar being changed: everyone's or this drawing's.
fn bar<'a>(d: &'a mut Draft, path: Option<&str>) -> &'a mut Vec<String> {
    match path.filter(|_| d.here) {
        Some(p) => d.prefs.settings.qat_files.entry(p.to_string()).or_default(),
        None => &mut d.prefs.qat,
    }
}

/// Icon and name of a button with the changes not accepted yet.
fn draft_look(app: &VisioApp, d: &Draft, key: &str) -> (String, String) {
    let list = catalog::all(app);
    let own = list.iter().find(|e| e.key == key).map(|e| (e.icon.to_string(), e.label.clone())).unwrap_or_else(|| (String::new(), key.to_string()));
    let look = d.prefs.settings.qat_looks.get(key);
    let pick = |a: Option<&String>, b: String| a.filter(|x| !x.is_empty()).cloned().unwrap_or(b);
    let icon = pick(look.map(|l| &l.icon), own.0);
    (if icons::known(&icon) { icon } else { "dot".into() }, pick(look.map(|l| &l.name), own.1))
}

/// Where a plugin is kept.
fn plugin_place(name: &str) -> String {
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(p) = visiocraft_engine::cmd::plugin::plugin_dir().map(|d| d.join(format!("{name}.wasm"))).filter(|p| p.exists()) {
        return p.to_string_lossy().to_string();
    }
    let _ = name;
    l("Only this session", "Solo esta sesión").to_string()
}

pub(crate) fn add_ins(ui: &mut Ui, d: &mut Draft, t: &Tokens) {
    section(ui, l("Add-ins", "Complementos"));
    let off = d.prefs.settings.plugins_off.clone();
    let kind = l("WASM add-in", "Complemento WASM");
    // Rows in blocks: (name, place, kind, which plugin).
    let mut blocks: Vec<(&str, Vec<(String, String, &str, Option<usize>)>)> = Vec::new();
    for (title, on) in [
        (l("Active application add-ins", "Complementos de aplicaciones activas"), true),
        (l("Disabled application add-ins", "Complementos de aplicaciones deshabilitados"), false),
    ] {
        let list = d.plugins.iter().enumerate().filter(|(_, p)| off.contains(&p.0) != on);
        blocks.push((title, list.map(|(i, p)| (p.0.clone(), plugin_place(&p.0), kind, Some(i))).collect()));
    }
    let macros = d.prefs.macros.iter().map(|m| (m.name.clone(), l("Preferences", "Preferencias").to_string(), "Macro", None)).collect();
    blocks.push((l("Macros of this computer", "Macros de este equipo"), macros));
    blocks.push((l("Document related add-ins", "Complementos relacionados con documentos"), Vec::new()));
    let w = ui.available_width();
    let h = (ui.ctx().content_rect().height() - 480.0).clamp(130.0, 330.0);
    let col = [w * 0.34, w * 0.42];
    framed_list(ui, t, "addins", vec2(w, h), |ui| {
        egui::ScrollArea::vertical().id_salt("addins").auto_shrink([false, false]).show(ui, |ui| {
            let head = [l("Name", "Nombre"), l("Location", "Ubicación"), l("Type", "Tipo")];
            cells(ui, t, head.map(String::from), col, true);
            for (title, rows) in blocks {
                ui.add_space(4.0);
                ui.label(egui::RichText::new(title).strong());
                if rows.is_empty() {
                    ui.label(egui::RichText::new(l("   None", "   Ninguno")).weak());
                }
                for (name, place, kind, i) in rows {
                    let r = cells(ui, t, [name, place, kind.to_string()], col, i.is_some_and(|i| i == d.plugin_at));
                    if let Some(i) = i.filter(|_| r.clicked()) {
                        d.plugin_at = i;
                    }
                }
            }
        });
    });
    if let Some((name, bytes)) = d.plugins.get(d.plugin_at) {
        egui::Grid::new("addin").num_columns(2).spacing(vec2(16.0, 4.0)).show(ui, |ui| {
            let size = format!("{:.1} KB", *bytes as f64 / 1024.0);
            for (k, v) in [
                (l("Add-in:", "Complemento:"), name.clone()),
                (l("Publisher:", "Editor:"), l("Not stated by the file", "El archivo no lo indica").to_string()),
                (
                    l("Compatibility:", "Compatibilidad:"),
                    l("Compatible: VisioCraft checked it on loading", "Compatible: VisioCraft lo comprobó al cargarlo").to_string(),
                ),
                (l("Location:", "Ubicación:"), plugin_place(name)),
                (
                    l("Description:", "Descripción:"),
                    format!("{} ({size})", l("Runs in a sandbox, without files or network", "Se ejecuta aislado, sin archivos ni red")),
                ),
            ] {
                ui.label(egui::RichText::new(k).weak());
                ui.add(egui::Label::new(v).wrap());
                ui.end_row();
            }
        });
    } else {
        ui.label(l("There are no add-ins. Install one on Developer › Code.", "No hay complementos. Instale uno en Programador › Código."));
    }
    ui.horizontal(|ui| {
        ui.label(l("Manage:", "Administrar:"));
        let kinds = [("plugins", l("Add-ins", "Complementos")), ("macros", "Macros")];
        let now = kinds.iter().find(|k| k.0 == d.manage).map_or("", |k| k.1);
        egui::ComboBox::from_id_salt("manage").width(190.0).selected_text(now).show_ui(ui, |ui| {
            for (k, name) in kinds {
                ui.selectable_value(&mut d.manage, k, name);
            }
        });
        if button(ui, l("Go…", "Ir…")) {
            d.sub = Some(Sub::Manage);
        }
    });
}

/// A row of the table of add-ins.
fn cells(ui: &mut Ui, t: &Tokens, text: [String; 3], col: [f32; 2], marked: bool) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::click());
    if marked || resp.hovered() {
        ui.painter().rect_filled(r, 0.0, if marked { t.checked } else { t.hover });
    }
    let mut x = r.min.x + 6.0;
    for (s, w) in text.iter().zip([col[0], col[1], r.width() - col[0] - col[1]]) {
        let mut job = egui::text::LayoutJob::simple_singleline(s.clone(), crate::theme::regular(12.0), t.text);
        job.wrap = egui::text::TextWrapping::truncate_at_width((w - 10.0).max(10.0));
        let g = ui.painter().layout_job(job);
        ui.painter().galley(pos2(x, r.center().y - g.size().y / 2.0), g, t.text);
        x += w;
    }
    note(&resp, &text[0]);
    resp
}

/// The small window that is open, if any.
pub(crate) fn show_sub(app: &mut VisioApp, ctx: &egui::Context, d: &mut Draft) {
    let Some(mut sub) = d.sub.take() else { return };
    let mut open = true;
    let t = Tokens::get(ctx);
    let frame = egui::Frame::NONE.fill(t.ribbon).stroke(egui::Stroke::new(1.0, t.edge)).corner_radius(8.0).inner_margin(16.0);
    let modal = egui::Modal::new(egui::Id::unique("options-sub")).frame(frame).show(ctx, |ui| {
        ui.visuals_mut().widgets.noninteractive.fg_stroke.color = t.text;
        ui.set_width(450.0_f32.min(ctx.content_rect().width() - 60.0));
        ui.spacing_mut().item_spacing.y = 7.0;
        ui.push_id("sub", |ui| open = small(app, ui, d, &t, &mut sub));
    });
    let escape = modal.is_top_modal && !modal.any_popup_open && ctx.input(|i| i.key_pressed(egui::Key::Escape));
    if open && !escape {
        d.sub = Some(sub);
    }
}

fn sub_title(ui: &mut Ui, text: &str) {
    ui.label(egui::RichText::new(text).size(15.5).strong());
}

/// Draws a small window; false when it is done.
fn small(app: &mut VisioApp, ui: &mut Ui, d: &mut Draft, t: &Tokens, sub: &mut Sub) -> bool {
    let mut open = true;
    let s = &mut d.prefs.settings;
    match sub {
        Sub::Message(text) => {
            sub_title(ui, l("Options", "Opciones"));
            ui.label(text.as_str());
        }
        Sub::AutoCorrect { from, to } => {
            sub_title(ui, l("AutoCorrect", "Autocorrección"));
            check(ui, &mut s.fix_two_capitals, l("Correct TWo INitial CApitals", "Corregir DOs MAyúsculas SEguidas"));
            check(ui, &mut s.fix_first_letter, l("Capitalize the first letter of the text", "Poner en mayúscula la primera letra del texto"));
            check(ui, &mut s.fix_replace, l("Replace text as you type", "Reemplazar texto mientras escribe"));
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(from).hint_text(l("Replace", "Reemplazar")).char_limit(40).desired_width(110.0));
                ui.add(egui::TextEdit::singleline(to).hint_text(l("With", "Con")).char_limit(200).desired_width(170.0));
                let new = !from.trim().is_empty() && !from.contains(char::is_whitespace) && s.replacements.len() < 500;
                if button_if(ui, new, l("Add", "Agregar")) {
                    s.replacements.retain(|r| r[0] != *from);
                    s.replacements.insert(0, [std::mem::take(from), std::mem::take(to)]);
                }
            });
            let mut gone = None;
            framed_list(ui, t, "replacements", vec2(ui.available_width(), 190.0), |ui| {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show_rows(ui, 26.0, s.replacements.len(), |ui, range| {
                    for i in range {
                        let Some(r) = s.replacements.get(i) else { continue };
                        ui.horizontal(|ui| {
                            ui.set_height(26.0);
                            ui.add_sized(vec2(120.0, 20.0), egui::Label::new(&r[0]).truncate());
                            ui.add_sized(vec2(200.0, 20.0), egui::Label::new(&r[1]).truncate());
                            if crate::widgets::icon_button(ui, "delete", l("Delete", "Eliminar"), "", 22.0, false).clicked() {
                                gone = Some(i);
                            }
                        });
                    }
                });
            });
            if let Some(i) = gone {
                s.replacements.remove(i);
            }
        }
        Sub::Dictionaries { word } => {
            sub_title(ui, l("Custom dictionaries", "Diccionarios personalizados"));
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(word).hint_text(l("Word", "Palabra")).char_limit(60).desired_width(200.0));
                if button_if(ui, !word.trim().is_empty() && s.words.len() < 5000, l("Add", "Agregar")) {
                    let w = std::mem::take(word).trim().to_string();
                    if !s.words.contains(&w) {
                        s.words.push(w);
                    }
                }
            });
            let mut gone = None;
            framed_list(ui, t, "words", vec2(ui.available_width(), 130.0), |ui| {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show_rows(ui, 26.0, s.words.len(), |ui, range| {
                    for i in range {
                        let Some(w) = s.words.get(i) else { continue };
                        ui.horizontal(|ui| {
                            if crate::widgets::icon_button(ui, "delete", l("Delete", "Eliminar"), "", 22.0, false).clicked() {
                                gone = Some(i);
                            }
                            ui.label(w);
                        });
                    }
                });
            });
            if let Some(i) = gone {
                s.words.remove(i);
            }
            ui.label(l(
                "Dictionary files (.dic with its .aff, or a list of words):",
                "Archivos de diccionario (.dic con su .aff, o una lista de palabras):",
            ));
            let mut gone = None;
            for (i, f) in s.dictionaries.iter().enumerate() {
                ui.horizontal(|ui| {
                    if crate::widgets::icon_button(ui, "delete", l("Remove from the list", "Quitar de la lista"), "", 22.0, false).clicked() {
                        gone = Some(i);
                    }
                    ui.add(egui::Label::new(f).truncate());
                });
            }
            if let Some(i) = gone {
                s.dictionaries.remove(i);
            }
            if button_if(ui, s.dictionaries.len() < 20, l("Add file…", "Agregar archivo…"))
                && let Some(p) = system::pick_file("dic", &["dic", "txt"])
                && !s.dictionaries.contains(&p)
            {
                s.dictionaries.push(p);
            }
        }
        Sub::Places => {
            sub_title(ui, l("File locations", "Ubicación de archivos"));
            for (name, v) in [
                (l("Drawings:", "Dibujos:"), &mut s.save_folder),
                (l("Templates:", "Plantillas:"), &mut s.template_folder),
                (l("Drafts:", "Borradores:"), &mut s.drafts_folder),
            ] {
                ui.label(name);
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(v).char_limit(4096).desired_width((ui.available_width() - 110.0).max(100.0)));
                    ui.push_id(name, |ui| {
                        if ui.button(l("Browse…", "Examinar…")).clicked()
                            && let Some(p) = pick_folder()
                        {
                            *v = p;
                        }
                    });
                });
            }
            ui.label(l("Add-ins and settings:", "Complementos y configuración:"));
            #[cfg(not(target_arch = "wasm32"))]
            for p in [visiocraft_engine::cmd::plugin::plugin_dir(), Some(crate::prefs::file())].into_iter().flatten() {
                ui.add(egui::Label::new(egui::RichText::new(p.to_string_lossy()).weak()).wrap());
            }
        }
        Sub::Rename(name) => {
            sub_title(ui, l("Rename", "Cambiar nombre"));
            ui.add(egui::TextEdit::singleline(name).char_limit(40).desired_width(280.0)).request_focus();
            let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
            return buttons(ui, enter, |yes| {
                if yes {
                    rename(d, name);
                }
            });
        }
        Sub::Button { key, look } => {
            sub_title(ui, l("Modify button", "Modificar botón"));
            egui::ScrollArea::vertical().max_height(230.0).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(2.0, 2.0);
                    for i in icons::ALL.iter().chain(crate::icons_ribbon::NAMES) {
                        if crate::widgets::icon_button(ui, i, i, "", 30.0, look.icon == *i).clicked() {
                            look.icon = (*i).to_string();
                        }
                    }
                });
            });
            ui.horizontal(|ui| {
                ui.label(l("Display name:", "Nombre para mostrar:"));
                ui.add(egui::TextEdit::singleline(&mut look.name).char_limit(60).desired_width(240.0));
            });
            return buttons(ui, false, |yes| {
                if yes {
                    s.qat_looks.insert(key.clone(), look.clone());
                }
            });
        }
        Sub::DeleteDrafts(n) => {
            sub_title(ui, l("Delete the drafts?", "¿Eliminar los borradores?"));
            ui.label(format!(
                "{} {n}. {}",
                l("Drafts of drawings that were not saved:", "Borradores de dibujos que no se guardaron:"),
                l("They can't be brought back.", "No se pueden recuperar después.")
            ));
            return buttons(ui, false, |yes| {
                #[cfg(not(target_arch = "wasm32"))]
                if yes {
                    crate::recovery::delete_all(&crate::recovery::folder(app));
                }
                let _ = (yes, &app);
            });
        }
        Sub::Assistant => {
            // `options::show` does it.
            return false;
        }
        Sub::Manage if d.manage == "macros" => {
            sub_title(ui, "Macros");
            let names: Vec<String> = d.prefs.macros.iter().map(|m| format!("{} ({})", m.name, m.steps.len())).collect();
            if names.is_empty() {
                ui.label(l("There are no macros. Record one on View › Macros.", "No hay macros. Grabe una en Vista › Macros."));
            }
            let mut gone = None;
            for (i, n) in names.iter().enumerate() {
                ui.horizontal(|ui| {
                    if crate::widgets::icon_button(ui, "delete", l("Delete", "Eliminar"), "", 22.0, false).clicked() {
                        gone = Some(i);
                    }
                    ui.label(n);
                });
            }
            if let Some(i) = gone {
                d.prefs.macros.remove(i);
            }
        }
        Sub::Manage => {
            sub_title(ui, l("Add-ins", "Complementos"));
            ui.label(l("Tick the ones that can run:", "Marque los que pueden ejecutarse:"));
            if d.plugins.is_empty() {
                ui.label(egui::RichText::new(l("There are none.", "No hay ninguno.")).weak());
            }
            for (name, _) in &d.plugins {
                let mut on = !s.plugins_off.contains(name);
                if check(ui, &mut on, name).changed() {
                    if on { s.plugins_off.retain(|x| x != name) } else { s.plugins_off.push(name.clone()) }
                }
            }
        }
    }
    ui.add_space(6.0);
    if button(ui, l("Close", "Cerrar")) {
        open = false;
    }
    open
}

/// Accept and Cancel of a small window; false when either was pressed.
fn buttons(ui: &mut Ui, enter: bool, done: impl FnOnce(bool)) -> bool {
    ui.add_space(6.0);
    let mut answer = enter.then_some(true);
    ui.horizontal(|ui| {
        for (name, yes) in [(l("Accept", "Aceptar"), true), (l("Cancel", "Cancelar"), false)] {
            let r = ui.add(egui::Button::new(name).min_size(vec2(88.0, 26.0)));
            note(&r, name);
            if r.clicked() {
                answer = Some(yes);
            }
        }
    });
    let open = answer.is_none();
    if let Some(yes) = answer {
        done(yes);
    }
    open
}
