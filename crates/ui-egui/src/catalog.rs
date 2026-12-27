//! Every command a person can put on the ribbon or on the quick access toolbar, with its icon
//! and its name. A key is the id of the command and, after a space, its parameters as JSON.

use std::cell::RefCell;
use std::rc::Rc;

use serde_json::{Value, json};

use crate::i18n::{l, language, tl};
use crate::{VisioApp, dialogs};

#[derive(Clone, Debug)]
pub struct Entry {
    pub key: String,
    pub icon: &'static str,
    pub label: String,
    /// The tab it belongs to; empty when it is on none.
    pub tab: &'static str,
}

/// The icon the ribbon gives to each command of the engine.
const ICONS: &[(&str, &str)] = &[
    ("arrange.autoAlign", "autoAlign"),
    ("arrange.autoSpace", "autoSpace"),
    ("arrange.bringToFront", "bringForward"),
    ("arrange.distribute", "distributeH"),
    ("arrange.group", "group"),
    ("arrange.offPageBreaks", "offBreaks"),
    ("arrange.sendToBack", "sendBackward"),
    ("arrange.ungroup", "ungroup"),
    ("board.addCard", "card"),
    ("board.cluster", "cluster"),
    ("connector.reroute", "reroute"),
    ("container.add", "container"),
    ("data.autoSpacing", "spacing"),
    ("data.link", "linkData"),
    ("diagram.unignore", "reroute"),
    ("dimension.add", "scale"),
    ("edit.copy", "copy"),
    ("edit.cut", "cut"),
    ("edit.paste", "paste"),
    ("edit.pasteLink", "pasteLink"),
    ("edit.redo", "redo"),
    ("edit.undo", "undo"),
    ("file.export", "export"),
    ("file.new", "blankPage"),
    ("file.open", "open"),
    ("file.print", "print"),
    ("file.save", "save"),
    ("format.fill", "pageColor"),
    ("format.font", "fontcolor"),
    ("format.line", "textOutline"),
    ("format.painter", "painter"),
    ("format.shadow", "shapeEffects"),
    ("ink.toShapes", "inkToShape"),
    ("insert.callout", "callout"),
    ("insert.text", "textBox"),
    ("layout.apply", "relayout"),
    ("master.edit", "editor"),
    ("master.fromShape", "shapes"),
    ("master.save", "save"),
    ("mindmap.addTopic", "mindmap"),
    ("page.add", "blankPage"),
    ("page.autoExpand", "autoSize"),
    ("page.duplicate", "copy"),
    ("page.title", "pageBorders"),
    ("present.start", "present"),
    ("process.newSubprocess", "newSubprocess"),
    ("process.subprocess", "subFromSelection"),
    ("review.accessibility", "accessibility"),
    ("review.spelling", "spelling"),
    ("select.all", "selectAll"),
    ("shape.delete", "delete"),
    ("shape.duplicate", "duplicate"),
    ("shape.flip", "flipV"),
    ("shape.materialize", "transform"),
    ("shape.rotate", "turnCw"),
    ("text.bullets", "bullets"),
    ("text.rotate", "rotateText"),
    ("timer.start", "timer"),
    ("vote.end", "vote"),
    ("vote.start", "vote"),
    ("workflow.create", "workflowCreate"),
];

/// The ones most people look for.
const COMMON: &[&str] = &[
    "file.new",
    "file.open",
    "file.save",
    "file.print",
    "file.export",
    "edit.undo",
    "edit.redo",
    "edit.cut",
    "edit.copy",
    "edit.paste",
    "format.painter",
    "shape.delete",
    "shape.duplicate",
    "arrange.group",
    "arrange.ungroup",
    "arrange.bringToFront",
    "arrange.sendToBack",
    "arrange.autoAlign",
    "ui.tool {\"tool\":\"pointer\"}",
    "ui.tool {\"tool\":\"connector\"}",
    "ui.tool {\"tool\":\"text\"}",
    "ui.tool {\"tool\":\"rectangle\"}",
    "ui.tool {\"tool\":\"ellipse\"}",
    "ui.tool {\"tool\":\"line\"}",
    "ui.fontStep {\"by\":1}",
    "ui.fontStep {\"by\":-1}",
    "ui.pane {\"pane\":\"format\"}",
    "ui.pane {\"pane\":\"layers\"}",
    "ui.pane {\"pane\":\"assistant\"}",
    "ui.insertPicture",
    "ui.find",
    "ui.zoomFit",
    "review.spelling",
    "present.start",
];

/// The tab of the commands that are the window's own (the engine's say theirs).
const TABS: &[(&str, &[&str])] = &[
    ("Home", &["ui.tool", "ui.find", "pane\":\"format", "pane\":\"layers"]),
    ("Insert", &["ui.insert", "ui.chart", "ui.screenTip", "pane\":\"fields"]),
    ("Design", &["ui.pageSetup", "ui.layoutOptions"]),
    ("Data", &["ui.importData", "ui.quickImport", "ui.dataToFlowchart", "pane\":\"data"]),
    ("Process", &["ui.workflow", "pane\":\"code", "pane\":\"issues"]),
    ("Review", &["ui.synonyms", "pane\":\"comments", "pane\":\"report", "pane\":\"live"]),
    ("View", &["ui.zoom", "ui.dark", "ui.viewOptions", "Windows", "ui.newWindow", "ui.macro", "ui.shapesPanel", "pane\":\"macros"]),
    ("Developer", &["pane\":\"sheet"]),
    ("Help", &["ui.help", "ui.support", "ui.feedback", "ui.learn", "ui.shortcuts", "ui.about", "ui.icons"]),
];

/// The key of a command.
pub fn key(id: &str, params: &Value) -> String {
    match params {
        Value::Object(o) if !o.is_empty() => format!("{id} {params}"),
        _ => id.to_string(),
    }
}

/// The command and parameters of a key.
pub fn split(key: &str) -> (&str, Value) {
    match key.split_once(' ') {
        Some((id, p)) => (id, serde_json::from_str::<Value>(p).ok().filter(Value::is_object).unwrap_or_else(|| json!({}))),
        None => (key, json!({})),
    }
}

/// Whether a key read from a file may be one: `area.name`, with an object after it or nothing.
pub fn plausible(key: &str) -> bool {
    let (id, p) = key.split_once(' ').unwrap_or((key, "{}"));
    let word = |w: &str| !w.is_empty() && w.chars().all(|c| c.is_ascii_alphanumeric());
    key.len() <= 400 && id.split_once('.').is_some_and(|(a, b)| word(a) && word(b)) && serde_json::from_str::<Value>(p).is_ok_and(|v| v.is_object())
}

type Kept = Option<(String, Rc<Vec<Entry>>)>;
thread_local! {
    static KEPT: RefCell<Kept> = const { RefCell::new(None) };
}

/// Every command that runs from a button, by name; made once for each language and set of macros.
pub fn all(app: &VisioApp) -> Rc<Vec<Entry>> {
    let macros: Vec<&str> = app.ui.prefs.macros.iter().map(|m| m.name.as_str()).collect();
    let of = format!("{} {}", language(), macros.join("\n"));
    if let Some(e) = KEPT.with(|k| k.borrow().as_ref().filter(|x| x.0 == of).map(|x| x.1.clone())) {
        return e;
    }
    let mut out: Vec<Entry> = Vec::new();
    let mut add = |key: String, icon: &'static str, label: String, tab: &'static str| {
        if !out.iter().any(|e: &Entry| e.key == key) {
            out.push(Entry { key, icon, label, tab });
        }
    };
    for (id, icon, en, es) in crate::prefs::QAT_CHOICES {
        add((*id).into(), icon, l(en, es).into(), "File");
    }
    for h in dialogs::all(app) {
        let icon = if h.icon.is_empty() { ICONS.iter().find(|i| i.0 == h.id).map_or("", |i| i.1) } else { h.icon };
        let key = key(&h.id, &h.params);
        let own = || TABS.iter().find(|t| t.1.iter().any(|w| key.contains(w))).map_or("", |t| t.0);
        let tab = app.session.registry.get(&h.id).map_or_else(own, |c| c.tab);
        add(key, icon, h.label, tab);
    }
    for (by, en, es, icon) in
        [(1, "Increase font size", "Aumentar tamaño de fuente", "grow"), (-1, "Decrease font size", "Disminuir tamaño de fuente", "shrink")]
    {
        add(key("ui.fontStep", &json!({"by": by})), icon, l(en, es).into(), "Home");
    }
    for m in macros {
        add(key("ui.macroRun", &json!({"name": m})), "macros", format!("Macro: {m}"), "Macros");
    }
    out.sort_by_cached_key(|e| dialogs::fold(&e.label));
    let out = Rc::new(out);
    KEPT.with(|k| *k.borrow_mut() = Some((of, out.clone())));
    out
}

/// The lists to choose from: identifier and name.
pub fn sources() -> Vec<(&'static str, String)> {
    let mut v = vec![
        ("common", l("Popular commands", "Comandos más utilizados").to_string()),
        ("off", l("Commands not on the ribbon", "Comandos que no están en la cinta de opciones").to_string()),
        ("all", l("All commands", "Todos los comandos").to_string()),
        ("Macros", "Macros".to_string()),
        ("File", l("File tab", "Pestaña Archivo").to_string()),
    ];
    v.extend(crate::settings::OWN_TABS.iter().map(|t| (*t, format!("{} {}", l("Tab", "Pestaña"), tl(t)))));
    v
}

pub fn from(app: &VisioApp, source: &str) -> Vec<Entry> {
    let list = all(app);
    let keep = |e: &&Entry| match source {
        "all" => true,
        "common" => COMMON.contains(&e.key.as_str()),
        "off" => e.tab.is_empty(),
        tab => e.tab == tab,
    };
    list.iter().filter(keep).cloned().collect()
}

/// The icon and name of a key, with the changes the person made.
pub fn shown(app: &VisioApp, key: &str) -> (String, String) {
    let list = all(app);
    let e = list.iter().find(|e| e.key == key);
    let look = app.ui.prefs.settings.qat_looks.get(key);
    let icon = look.map(|l| l.icon.clone()).filter(|i| crate::icons::known(i)).or_else(|| e.map(|e| e.icon.to_string())).unwrap_or_default();
    let name = look.map(|l| l.name.clone()).filter(|n| !n.is_empty()).or_else(|| e.map(|e| e.label.clone())).unwrap_or_else(|| {
        let id = split(key).0;
        app.session.registry.get(id).map_or_else(|| id.to_string(), |c| l(c.label, c.label_es).replace('\n', " "))
    });
    (if icon.is_empty() { "dot".into() } else { icon }, name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_name_commands_that_exist() {
        let app = VisioApp::default();
        let list = all(&app);
        assert!(list.len() > 150, "{}", list.len());
        let undrawn: Vec<&str> = list.iter().map(|e| e.icon).filter(|i| !i.is_empty() && !crate::icons::known(i)).collect();
        assert!(undrawn.is_empty(), "{undrawn:?}");
        for e in list.iter() {
            assert!(plausible(&e.key), "{}", e.key);
        }
        for c in COMMON {
            assert!(list.iter().any(|e| e.key == *c), "{c}");
        }
        assert_eq!(from(&app, "common").len(), COMMON.len());
        for (s, name) in sources() {
            assert!(s == "Macros" || !from(&app, s).is_empty(), "{name}");
        }
        let (id, p) = split("ui.tool {\"tool\":\"text\"}");
        assert_eq!((id, p["tool"].as_str(), key(id, &p)), ("ui.tool", Some("text"), "ui.tool {\"tool\":\"text\"}".to_string()));
        for bad in ["", "x", "a.b.c", "a.b [1]", "a.b {", "../x.y"] {
            assert!(!plausible(bad), "{bad}");
        }
        assert_eq!(shown(&app, "edit.undo"), ("undo".to_string(), "Deshacer".to_string()));
    }
}
