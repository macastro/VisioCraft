//! Subprocesses, ignored problems and workflows (a flowchart as exchangeable data).

use std::collections::HashMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use visiocraft_doc::ShapeId;
use visiocraft_doc::kurbo::Rect;

use super::connector::{ConnectParams, connect};
use super::draw::place;
use super::shape::{AddParams, add_master};
use super::{NoParams, ok};
use crate::registry::{Registry, m};
use crate::{CmdError, DocPart, Op, Session, fail};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NewSubprocess {
    #[serde(default)]
    pub name: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LinkPage {
    #[serde(default)]
    pub id: Option<u64>,
    /// Name of the page with the subprocess.
    pub page: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct IgnoreParams {
    /// Rule id of the problem (`diagram.validate`).
    pub rule: String,
    /// Its shape; without it, every problem of the rule.
    #[serde(default)]
    pub shape: Option<u64>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StagesParams {
    /// Names of the stages (default: three).
    #[serde(default)]
    pub names: Option<Vec<String>>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WorkflowText {
    /// A workflow file (native) …
    #[serde(default)]
    pub path: Option<String>,
    /// … or its text.
    #[serde(default)]
    pub json: Option<String>,
}

/// A workflow as a file: `{"format": "visiocraft-workflow", "steps": [...], "links": [...]}`.
#[derive(Serialize, Deserialize)]
struct Workflow {
    format: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    stages: Vec<String>,
    steps: Vec<Step>,
    #[serde(default)]
    links: Vec<Link>,
}

#[derive(Serialize, Deserialize)]
struct Step {
    id: String,
    /// Role: `process`, `decision`, `terminator`, `data`, `document`, `subprocess`…
    #[serde(default, rename = "type")]
    kind: String,
    #[serde(default)]
    text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    stage: Option<String>,
    /// The shape it was drawn with.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    master: String,
}

#[derive(Serialize, Deserialize)]
struct Link {
    from: String,
    to: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    text: String,
}

const FORMAT: &str = "visiocraft-workflow";

fn middle(s: &Session) -> (f64, f64) {
    s.page().map(|p| (p.width / 2.0, p.height / 2.0)).unwrap_or((4.0, 4.0))
}

fn link_to(s: &mut Session, id: ShapeId, page: &str) -> Result<(), CmdError> {
    let Some(mut sh) = s.shape(id).cloned() else { return fail(format!("no shape {id}")) };
    sh.link = Some(format!("page:{page}"));
    sh.computed.clear();
    s.apply(Op::SetShape { page: s.page, shape: Box::new(sh) })
}

/// The subprocess shape to link: the chosen one, or a new one in the middle of the page.
fn subprocess_shape(s: &mut Session, id: Option<u64>, name: &str) -> Result<ShapeId, CmdError> {
    let chosen = id.map(ShapeId).or_else(|| s.selection.first().copied());
    match chosen {
        Some(i) if s.shape(i).is_some_and(|x| !x.kind.is_one_d()) => Ok(i),
        Some(i) if id.is_some() => fail(format!("no shape {i}")),
        _ => {
            let c = middle(s);
            let id = place(s, "flow.predefined", Rect::from_center_size(c, (1.3, 0.85)), name)?;
            super::format::themed(s, id)?;
            Ok(id)
        }
    }
}

fn set_meta(s: &mut Session, f: impl FnOnce(&mut visiocraft_doc::Meta)) -> Result<(), CmdError> {
    let mut meta = s.doc.meta.clone();
    f(&mut meta);
    s.apply(Op::SetDoc { part: DocPart::Meta, value: serde_json::to_value(meta).unwrap_or_default() })
}

/// Whether a problem was marked to be ignored.
pub fn ignored(s: &Session, i: &visiocraft_graph::Issue) -> bool {
    let of = |shape: &str| s.doc.meta.ignored_issues.contains(&format!("{shape}:{}", i.rule));
    of("*") || i.shape.is_some_and(|x| of(&x.0.to_string()))
}

fn export(s: &mut Session) -> Result<Workflow, CmdError> {
    let g = s.graph().clone();
    let steps: Vec<Step> = g
        .nodes
        .values()
        .map(|n| Step {
            id: n.id.0.to_string(),
            kind: n.role.clone(),
            text: n.text.clone(),
            stage: n.container.and_then(|c| s.shape(c)).map(|c| s.doc.text(c).to_string()).filter(|t| !t.is_empty()),
            master: n.master.clone(),
        })
        .collect();
    if steps.is_empty() {
        return fail("the page is empty");
    }
    let mut stages: Vec<(f64, String)> = Vec::new();
    if let Some(page) = s.page() {
        for id in g.containers.keys() {
            if let Some(c) = page.shape(*id) {
                stages.push((visiocraft_doc::shape_bounds(&s.doc, page, c).x0, s.doc.text(c).to_string()));
            }
        }
    }
    stages.sort_by(|a, b| a.0.total_cmp(&b.0));
    let links = g.edges.values().map(|e| Link { from: e.from.0.to_string(), to: e.to.0.to_string(), text: e.text.clone() }).collect();
    let name = s.page().map(|p| p.name.clone()).unwrap_or_default();
    Ok(Workflow { format: FORMAT.into(), name, stages: stages.into_iter().map(|x| x.1).collect(), steps, links })
}

fn master_for(s: &Session, step: &Step) -> String {
    if s.doc.masters.contains_key(&step.master) {
        return step.master.clone();
    }
    match step.kind.as_str() {
        "decision" => "flow.decision",
        "terminator" | "start" | "end" => "flow.terminator",
        "data" => "flow.data",
        "document" => "flow.document",
        "subprocess" => "flow.predefined",
        _ => "flow.process",
    }
    .into()
}

/// Draws a workflow on the current page and lays it out.
fn build(s: &mut Session, w: &Workflow) -> Result<Value, CmdError> {
    if w.steps.is_empty() || w.steps.len() > 5_000 || w.links.len() > 20_000 {
        return Err(CmdError::Params("a workflow has from 1 to 5000 steps".into()));
    }
    let mut ids: HashMap<&str, ShapeId> = HashMap::new();
    let top = s.page().map(|p| p.height).unwrap_or(8.5);
    let mut all = Vec::new();
    for (i, st) in w.steps.iter().enumerate() {
        let text: String = st.text.chars().take(2000).collect();
        let master = master_for(s, st);
        let p = AddParams {
            master,
            x: Some(1.0 + (i % 6) as f64 * 1.6),
            y: Some(top - 1.0 - (i / 6) as f64 * 1.2),
            width: None,
            height: None,
            text: Some(text),
            container: None,
            select: Some(false),
        };
        let id = add_master(s, &p)?;
        super::format::themed(s, id)?;
        ids.insert(&st.id, id);
        all.push(id);
    }
    let mut links = 0;
    for l in &w.links {
        if let (Some(a), Some(b)) = (ids.get(l.from.as_str()), ids.get(l.to.as_str()))
            && a != b
        {
            let text = (!l.text.is_empty()).then(|| l.text.chars().take(200).collect());
            connect(s, &ConnectParams { from: a.0, to: b.0, text, master: None, style: None, from_point: None, to_point: None })?;
            links += 1;
        }
    }
    s.finish_public()?;
    let only: Vec<u64> = all.iter().map(|i| i.0).collect();
    super::layout::apply(
        s,
        &super::layout::LayoutParams { algo: Some("layered".into()), direction: Some("LR".into()), ids: Some(only), ..Default::default() },
    )?;
    s.finish_public()?;
    // Each stage wraps its steps.
    for name in &w.stages {
        let inside: Vec<u64> =
            w.steps.iter().filter(|x| x.stage.as_ref() == Some(name)).filter_map(|x| ids.get(x.id.as_str())).map(|i| i.0).collect();
        if !inside.is_empty() {
            s.run("container.add", &json!({"kind": "plain", "text": name, "ids": inside}))?;
        }
    }
    s.selection = all;
    Ok(json!({"steps": w.steps.len(), "links": links}))
}

pub fn register(r: &mut Registry) {
    r.add(
        m("process.newSubprocess", "Create New", "Crear nuevo", "Process", "Subprocess")
            .doc("Adds an empty page for a subprocess and links it to the chosen shape, or to a new subprocess shape."),
        |s, p: NewSubprocess| {
            let taken = |s: &Session, n: &str| s.doc.pages.iter().any(|x| x.name.eq_ignore_ascii_case(n));
            let typed = p.name.map(|n| n.trim().chars().take(100).collect::<String>()).filter(|n| !n.is_empty());
            let from_shape = s
                .selection
                .first()
                .and_then(|i| s.shape(*i))
                .map(|x| s.doc.text(x).lines().next().unwrap_or("").chars().take(60).collect::<String>());
            let base = typed.or(from_shape.filter(|n| !n.trim().is_empty())).unwrap_or_else(|| "Subproceso".into());
            let mut name = base.clone();
            let mut n = 2;
            while taken(s, &name) && n < 10_000 {
                name = format!("{base} {n}");
                n += 1;
            }
            let id = subprocess_shape(s, None, &name)?;
            link_to(s, id, &name)?;
            let from = s.page;
            let page = s.run("page.add", &json!({"name": name}))?;
            s.page = from;
            s.selection = vec![id];
            Ok(json!({"id": id.0, "page": page.get("id"), "name": name}))
        },
    );
    r.add(
        m("process.linkPage", "Link to Existing", "Vincular a existente", "Process", "Subprocess")
            .doc("Links the chosen shape (or a new subprocess shape) to a page of the drawing."),
        |s, p: LinkPage| {
            let Some(name) = s.doc.pages.iter().find(|x| x.name.eq_ignore_ascii_case(&p.page)).map(|x| x.name.clone()) else {
                return fail(format!("no page `{}`", p.page));
            };
            let id = subprocess_shape(s, p.id, &name)?;
            link_to(s, id, &name)?;
            s.selection = vec![id];
            Ok(json!({"id": id.0}))
        },
    );
    r.add(
        m("diagram.ignore", "Ignore This Issue", "Omitir este problema", "Process", "Diagram Validation")
            .doc("Stops reporting a problem, or all those of its rule."),
        |s, p: IgnoreParams| {
            let rule: String = p.rule.trim().chars().take(80).collect();
            if rule.is_empty() {
                return Err(CmdError::Params("give the rule of the problem".into()));
            }
            let key = format!("{}:{rule}", p.shape.map_or("*".to_string(), |i| i.to_string()));
            set_meta(s, |m| {
                if !m.ignored_issues.contains(&key) && m.ignored_issues.len() < 5_000 {
                    m.ignored_issues.push(key);
                }
            })?;
            ok()
        },
    );
    r.add(m("diagram.unignore", "Stop Ignoring Issues", "Dejar de omitir problemas", "Process", "Diagram Validation"), |s, _: NoParams| {
        set_meta(s, |m| m.ignored_issues.clear())?;
        ok()
    });
    r.add(
        m("workflow.export", "Export", "Exportar", "Process", "Workflow")
            .ro()
            .doc("The page's steps and links as workflow text (JSON), to save or send."),
        |s, _: NoParams| {
            let w = export(s)?;
            let text = serde_json::to_string_pretty(&w).map_err(|e| CmdError::Failed(e.to_string()))?;
            Ok(json!({"json": text, "steps": w.steps.len()}))
        },
    );
    r.add(
        m("workflow.import", "Import", "Importar", "Process", "Workflow").doc("Draws a workflow exported before: steps, links and stages, laid out."),
        |s, p: WorkflowText| {
            let text = match (&p.path, p.json) {
                (Some(path), _) => String::from_utf8_lossy(&super::file::read_file(path)?).into_owned(),
                (None, Some(t)) => t,
                _ => return Err(CmdError::Params("give `path` or `json`".into())),
            };
            let w: Workflow = serde_json::from_str(&text).map_err(|e| CmdError::Params(format!("this is not a workflow: {e}")))?;
            if w.format != FORMAT {
                return Err(CmdError::Params("this is not a workflow".into()));
            }
            build(s, &w)
        },
    );
    r.add(
        m("workflow.stages", "Stage Outline", "Esquema de fases", "Process", "Workflow")
            .doc("Adds one container per stage, side by side, to put the steps in."),
        |s, p: StagesParams| {
            let given: Vec<String> = p
                .names
                .unwrap_or_default()
                .iter()
                .map(|n| n.trim().chars().take(80).collect::<String>())
                .filter(|n| !n.is_empty())
                .take(12)
                .collect();
            let names = if given.is_empty() { (1..=3).map(|i| format!("Fase {i}")).collect() } else { given };
            let (w, h) = s.page().map(|p| (p.width, p.height)).unwrap_or((11.0, 8.5));
            let gap = 0.35;
            let each = ((w - 1.0 - gap * (names.len() - 1) as f64) / names.len() as f64).max(1.0);
            let mut ids: Vec<ShapeId> = Vec::new();
            for (i, n) in names.iter().enumerate() {
                let x = 0.5 + i as f64 * (each + gap);
                let id = place(s, "container.plain", Rect::new(x, 0.8, x + each, (h - 0.8).max(2.0)), n)?;
                if let Some(prev) = ids.last() {
                    connect(s, &ConnectParams { from: prev.0, to: id.0, text: None, master: None, style: None, from_point: None, to_point: None })?;
                }
                ids.push(id);
            }
            // Behind the steps already drawn.
            if let Some(page) = s.page() {
                let rest = page.z.iter().copied().filter(|i| !ids.contains(i));
                let z = ids.iter().copied().chain(rest).collect();
                s.apply(Op::Reorder { page: s.page, z })?;
            }
            Ok(json!({"ids": ids.iter().map(|i| i.0).collect::<Vec<_>>()}))
        },
    );
    r.add(
        m("workflow.create", "Create Workflow", "Crear flujo de trabajo", "Process", "Workflow")
            .doc("A new page with a request and approval flow to adapt."),
        |s, _: NoParams| {
            let n = s.doc.pages.iter().filter(|p| p.name.starts_with("Flujo de trabajo")).count();
            let name = if n == 0 { "Flujo de trabajo".to_string() } else { format!("Flujo de trabajo {}", n + 1) };
            s.run("page.add", &json!({"name": name}))?;
            let step = |id: &str, kind: &str, text: &str, stage: &str| Step {
                id: id.into(),
                kind: kind.into(),
                text: text.into(),
                stage: (!stage.is_empty()).then(|| stage.to_string()),
                master: String::new(),
            };
            let link = |a: &str, b: &str, t: &str| Link { from: a.into(), to: b.into(), text: t.into() };
            let w = Workflow {
                format: FORMAT.into(),
                name,
                stages: vec![],
                steps: vec![
                    step("i", "start", "Inicio", ""),
                    step("s", "process", "Registrar solicitud", ""),
                    step("r", "process", "Revisar", ""),
                    step("d", "decision", "¿Aprobada?", ""),
                    step("e", "process", "Ejecutar", ""),
                    step("n", "document", "Notificar rechazo", ""),
                    step("f", "end", "Fin", ""),
                ],
                links: vec![
                    link("i", "s", ""),
                    link("s", "r", ""),
                    link("r", "d", ""),
                    link("d", "e", "Sí"),
                    link("d", "n", "No"),
                    link("e", "f", ""),
                    link("n", "f", ""),
                ],
            };
            build(s, &w)
        },
    );
}
