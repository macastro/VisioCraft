//! Macros: the commands someone runs, recorded to run them again. A step that made something
//! is remembered, so a later step on it acts on what the macro makes the next time.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::VisioApp;
use crate::i18n::l;

/// At most this many steps in a macro, and macros in the profile.
pub const MOST_STEPS: usize = 500;
pub const MOST_MACROS: usize = 60;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Step {
    pub id: String,
    pub params: Value,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Macro {
    pub name: String,
    pub steps: Vec<Step>,
}

/// A recording in progress.
#[derive(Default)]
pub struct Recording {
    pub steps: Vec<Step>,
    /// Shapes and pages made by a step: (its id, the step).
    made: Vec<(u64, usize)>,
}

/// Commands a macro keeps: those that change the drawing and those that select by kind.
fn kept(app: &VisioApp, id: &str) -> bool {
    if matches!(id, "select.all" | "select.by" | "select.none" | "ui.fontStep" | "ui.fontToggle" | "ui.transparency") {
        return true;
    }
    let family = id.split('.').next().unwrap_or("");
    let outside = matches!(family, "file" | "live" | "ai" | "plugin" | "vote" | "timer" | "present" | "history" | "ui");
    !outside && app.session.registry.get(id).is_some_and(|c| c.mutates)
}

/// Replaces the ids of made things by `$step`, wherever a parameter names one.
fn mark(v: &mut Value, made: &[(u64, usize)], depth: usize) {
    if depth > 6 {
        return;
    }
    match v {
        Value::Array(list) => list.iter_mut().for_each(|x| mark(x, made, depth + 1)),
        Value::Number(n) => {
            if let Some((_, step)) = n.as_u64().and_then(|n| made.iter().rev().find(|m| m.0 == n)) {
                *v = json!(format!("${step}"));
            }
        }
        _ => {}
    }
}

const NAMES_A_SHAPE: [&str; 9] = ["id", "ids", "from", "to", "shape", "shapes", "container", "parent", "background"];

/// Notes a command that just ran.
pub fn note(app: &mut VisioApp, id: &str, params: &Value, before: &[u64], result: &Value) {
    if app.recording.is_none() || !kept(app, id) {
        return;
    }
    let Some(rec) = app.recording.as_mut() else { return };
    if rec.steps.len() >= MOST_STEPS {
        return;
    }
    let mut params = params.clone();
    if let Some(o) = params.as_object_mut() {
        // Said of the selection: it acts on whatever is selected when it runs.
        let same = |v: &Value| v.as_array().is_some_and(|a| !a.is_empty() && a.iter().filter_map(Value::as_u64).eq(before.iter().copied()));
        if o.get("ids").is_some_and(same) {
            o.remove("ids");
        }
        if o.get("id").and_then(Value::as_u64).is_some_and(|n| before == [n]) {
            o.remove("id");
        }
        for k in NAMES_A_SHAPE {
            if let Some(v) = o.get_mut(k) {
                mark(v, &rec.made, 0);
            }
        }
    }
    if let Some(n) = result.get("id").and_then(Value::as_u64) {
        rec.made.push((n, rec.steps.len()));
    }
    rec.steps.push(Step { id: id.to_string(), params });
}

/// Puts what the steps made this time where a parameter names it.
fn resolve(v: &mut Value, made: &[Option<u64>], depth: usize) {
    if depth > 6 {
        return;
    }
    match v {
        Value::Array(list) => list.iter_mut().for_each(|x| resolve(x, made, depth + 1)),
        Value::String(s) => {
            let n = s.strip_prefix('$').and_then(|n| n.parse::<usize>().ok()).and_then(|i| made.get(i).copied().flatten());
            if let Some(n) = n {
                *v = json!(n);
            }
        }
        _ => {}
    }
}

/// Runs a saved macro; it is one step to undo.
pub fn run(app: &mut VisioApp, name: &str) -> Result<usize, String> {
    let m = app.ui.prefs.macros.iter().find(|m| m.name == name).cloned();
    let m = m.ok_or_else(|| format!("{} «{name}».", l("There is no macro", "No existe la macro")))?;
    if app.recording.is_some() {
        return Err(l("Stop recording before running a macro.", "Detenga la grabación antes de ejecutar una macro.").into());
    }
    let depth = app.session.undo_depth();
    let mut made: Vec<Option<u64>> = Vec::new();
    let mut done = 0;
    let mut failed = None;
    for step in m.steps.iter().take(MOST_STEPS) {
        // A profile edited by hand can't reach files or the network this way.
        if !kept(app, &step.id) {
            made.push(None);
            continue;
        }
        let mut p = step.params.clone();
        if let Some(o) = p.as_object_mut() {
            for k in NAMES_A_SHAPE {
                if let Some(v) = o.get_mut(k) {
                    resolve(v, &made, 0);
                }
            }
        }
        match app.run(&step.id, p) {
            Ok(v) => made.push(v.get("id").and_then(Value::as_u64)),
            Err(e) => {
                failed = Some(e);
                break;
            }
        }
        done += 1;
    }
    app.session.merge_undo_since(depth, &m.name);
    match failed {
        Some(e) => Err(e),
        None => Ok(done),
    }
}

/// Starts recording, or stops and keeps what was recorded under a new name.
pub fn toggle(app: &mut VisioApp) {
    let Some(rec) = app.recording.take() else {
        app.recording = Some(Recording::default());
        app.ui.status = l("Recording a macro…", "Grabando una macro…").into();
        return;
    };
    if rec.steps.is_empty() {
        app.ui.status = l("Nothing was recorded.", "No se grabó nada.").into();
        return;
    }
    let list = &mut app.ui.prefs.macros;
    if list.len() >= MOST_MACROS {
        list.remove(0);
    }
    let name = (1..).map(|n| format!("Macro{n}")).find(|n| !list.iter().any(|m| m.name == *n)).unwrap_or_default();
    app.ui.status = format!("{} {name}", l("Saved as", "Guardada como"));
    list.push(Macro { name, steps: rec.steps });
    app.ui.pane = Some(crate::Pane::Macros);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_macro_repeats_what_was_done_on_new_shapes() {
        let mut app = VisioApp::default();
        toggle(&mut app);
        let a = app.run("shape.add", json!({"master": "flow.process", "x": 2, "y": 5})).unwrap()["id"].clone();
        let b = app.run("shape.add", json!({"master": "flow.decision", "x": 5, "y": 5})).unwrap()["id"].clone();
        app.run("connector.add", json!({"from": a, "to": b})).unwrap();
        app.run("format.fill", json!({"ids": [a], "color": "#FFE98A"})).unwrap();
        app.run("ui.tab", json!({"tab": "View"})).unwrap();
        toggle(&mut app);
        let m = app.ui.prefs.macros[0].clone();
        assert_eq!(m.steps.len(), 4, "only what changes the drawing: {:?}", m.steps);
        assert_eq!(m.steps[2].params["from"], json!("$0"));
        let count = app.session.doc.shape_count();
        assert_eq!(run(&mut app, &m.name), Ok(4));
        assert_eq!(app.session.doc.shape_count(), count * 2);
        let page = app.session.page().unwrap();
        let glued: Vec<_> = page.shapes.values().filter_map(|s| s.begin_glue.as_ref()).collect();
        assert_ne!(format!("{:?}", glued[0]), format!("{:?}", glued[1]), "the second connector joins the new shapes");
        app.run("edit.undo", json!({})).unwrap();
        assert_eq!(app.session.doc.shape_count(), count, "one step takes it all back");
    }

    #[test]
    fn a_macro_never_reaches_files_or_the_network() {
        let mut app = VisioApp::default();
        let step = |id: &str| Step { id: id.into(), params: json!({"path": "C:/x.vcraft"}) };
        app.ui.prefs.macros = vec![Macro { name: "m".into(), steps: vec![step("file.save"), step("live.share"), step("ui.quickImport")] }];
        assert_eq!(run(&mut app, "m"), Ok(0));
        assert!(run(&mut app, "otra").is_err());
    }
}
