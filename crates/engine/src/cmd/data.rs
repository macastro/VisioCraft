//! Data: import CSV/XLSX, link rows to shapes, refresh, data graphics and conditional formatting,
//! org charts from CSV, ER diagrams from SQL, flowcharts from a table (Data Visualizer).

use std::collections::{HashMap, HashSet};

use base64::Engine;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;
use visiocraft_doc::{Cell, ColumnKind, DataRule, DataSource, ShapeId, names};

use super::connector::{ConnectParams, connect};
use super::shape::{AddParams, add_master};
use super::{NoParams, ok};
use crate::registry::{Registry, m};
use crate::{CmdError, DocPart, Op, Session, fail};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ImportParams {
    /// Name of the source (default `datos`).
    #[serde(default)]
    pub name: Option<String>,
    /// CSV text …
    #[serde(default)]
    pub csv: Option<String>,
    /// … or a CSV/XLSX file (native) …
    #[serde(default)]
    pub path: Option<String>,
    /// … or XLSX bytes in base64.
    #[serde(default)]
    pub xlsx_base64: Option<String>,
    /// The key column (default: `id`/`clave`, else the first).
    #[serde(default)]
    pub key: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LinkParams {
    pub source: String,
    /// Shapes to link (default: every 2-D shape on the page).
    #[serde(default)]
    pub ids: Option<Vec<u64>>,
    /// Link them to the row with this key instead of looking it up by text.
    #[serde(default)]
    pub row: Option<String>,
    /// Match the key against the shape's text (default) or a shape-data field.
    #[serde(default)]
    pub by_field: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SourceParams {
    #[serde(default)]
    pub source: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RuleParams {
    pub source: String,
    pub column: String,
    /// `color` (fill when the condition holds), `text` (show the value), `bar` (data bar),
    /// `icon` (a flag).
    pub kind: String,
    /// `>`, `<`, `>=`, `<=`, `=`, `!=`, `contains`, or empty (always).
    #[serde(default)]
    pub op: String,
    #[serde(default)]
    pub value: String,
    /// Colour for `color`/`icon`, maximum for `bar`.
    #[serde(default)]
    pub arg: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OrgParams {
    pub csv: String,
    /// Column with the person's name (default `nombre`/`name`, else the first).
    #[serde(default)]
    pub name: Option<String>,
    /// Column with the title.
    #[serde(default)]
    pub title: Option<String>,
    /// Column with the manager's name (default `jefe`/`manager`/`reports_to`).
    #[serde(default)]
    pub manager: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SqlParams {
    pub sql: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TableFlowParams {
    /// Columns: `id`, step text (`paso`/`step`/`texto`), `siguiente`/`next` (ids separated by `,`,
    /// each optionally `id:label`), `tipo`/`type` (start, end, decision, process, data), and
    /// optionally `carril`/`lane`.
    pub csv: String,
    /// The column of each thing, by name, when the table calls them otherwise.
    #[serde(default)]
    pub columns: Option<FlowColumns>,
}

#[derive(Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct FlowColumns {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub next: Option<String>,
    #[serde(default, rename = "type")]
    pub kind: Option<String>,
    #[serde(default)]
    pub lane: Option<String>,
}

/// The column asked for by name, or the one with a usual name.
fn chosen(src: &DataSource, name: &Option<String>, usual: &[&str]) -> Result<Option<usize>, CmdError> {
    match name.as_deref().map(str::trim).filter(|n| !n.is_empty()) {
        Some(n) => src.column(n).map(Some).ok_or_else(|| CmdError::Params(format!("no column `{n}`"))),
        None => Ok(col(src, usual)),
    }
}

fn col(src: &DataSource, names_: &[&str]) -> Option<usize> {
    names_.iter().find_map(|n| src.column(n))
}

fn set_doc_data(s: &mut Session, data: Vec<DataSource>) -> Result<(), CmdError> {
    s.apply(Op::SetDoc { part: DocPart::Data, value: serde_json::to_value(data).unwrap_or_default() })
}

/// Writes a row's values into a shape's data and links it.
fn link_row(s: &mut Session, id: ShapeId, src: &DataSource, row: &[String]) -> Result<(), CmdError> {
    let mut cells = Vec::new();
    for ((name, kind), v) in src.columns.iter().zip(row) {
        let cell = match kind {
            ColumnKind::Number => Cell::value(v.replace(',', ".").parse::<f64>().unwrap_or(0.0)),
            _ => Cell::value(v.as_str()),
        };
        cells.push((format!("Prop.{}", name.replace(' ', "_")), Some(cell)));
    }
    s.apply(Op::SetCells { page: s.page, id, cells })?;
    let Some(mut sh) = s.shape(id).cloned() else { return Ok(()) };
    let key = row.get(src.key).cloned().unwrap_or_default();
    sh.data_link = Some(visiocraft_doc::DataLink { source: src.name.clone(), key });
    sh.computed.clear();
    s.apply(Op::SetShape { page: s.page, shape: Box::new(sh) })
}

fn compare(v: &str, op: &str, target: &str) -> bool {
    let (a, b) = (v.replace(',', ".").parse::<f64>(), target.replace(',', ".").parse::<f64>());
    match (op, a, b) {
        ("" | "always", _, _) => true,
        (">", Ok(a), Ok(b)) => a > b,
        ("<", Ok(a), Ok(b)) => a < b,
        (">=", Ok(a), Ok(b)) => a >= b,
        ("<=", Ok(a), Ok(b)) => a <= b,
        ("=" | "==", Ok(a), Ok(b)) => (a - b).abs() < 1e-9,
        ("=" | "==", _, _) => v.eq_ignore_ascii_case(target),
        ("!=" | "<>", _, _) => !v.eq_ignore_ascii_case(target),
        ("contains", _, _) => v.to_lowercase().contains(&target.to_lowercase()),
        _ => false,
    }
}

/// Applies every data rule to the shapes linked to its source.
pub fn apply_rules(s: &mut Session) -> Result<usize, CmdError> {
    let rules = s.doc.data_rules.clone();
    let mut touched = 0;
    let linked: Vec<(ShapeId, String, String)> = s
        .page()
        .map(|p| p.shapes.values().filter_map(|x| x.data_link.as_ref().map(|l| (x.id, l.source.clone(), l.key.clone()))).collect())
        .unwrap_or_default();
    for (id, source, key) in linked {
        let Some(src) = s.doc.source(&source).cloned() else { continue };
        let Some(row) = src.row_by_key(&key).cloned() else { continue };
        let mut fill: Option<String> = None;
        let mut extra: Vec<String> = Vec::new();
        for r in rules.iter().filter(|r| r.source.eq_ignore_ascii_case(&source)) {
            let Some(ci) = src.column(&r.column) else { continue };
            let v = row.get(ci).cloned().unwrap_or_default();
            if !compare(&v, &r.op, &r.value) {
                continue;
            }
            match r.kind.as_str() {
                "color" => fill = Some(r.arg.clone()),
                "text" => extra.push(format!("{}: {v}", r.column)),
                "bar" => {
                    let max = r.arg.replace(',', ".").parse::<f64>().unwrap_or(100.0).max(1e-9);
                    let x = v.replace(',', ".").parse::<f64>().unwrap_or(0.0);
                    let n = ((x / max).clamp(0.0, 1.0) * 10.0).round() as usize;
                    extra.push(format!("{} {}{}", r.column, "█".repeat(n), "░".repeat(10 - n)));
                }
                "icon" => extra.push(format!("⚑ {}", r.column)),
                _ => {}
            }
        }
        if let Some(f) = fill {
            s.set_cell(id, names::FILL_FOREGND, Cell::value(crate::cmd::format::color(&f)?.as_str()))?;
            touched += 1;
        }
        // Data graphics show as text under the shape's own text (kept in a user cell).
        let graphic = extra.join("\n");
        let cell = |n: &str| s.shape(id).and_then(|x| x.cells.get(n).map(|c| c.value.text())).unwrap_or_default();
        let position = s.doc.meta.graphic_position.clone();
        if graphic != cell("User.dataGraphic") || position != cell("User.dataGraphicPos") {
            let base = s.shape(id).map(|x| s.doc.text(x).split("\n—\n").next().unwrap_or("").to_string()).unwrap_or_default();
            // Outside the shape it is drawn as a label of its own.
            let text = if graphic.is_empty() || !position.is_empty() { base } else { format!("{base}\n—\n{graphic}") };
            s.apply(Op::SetText { page: s.page, id, text: Some(text) })?;
            let cells = vec![
                ("User.dataGraphic".to_string(), Some(Cell::value(graphic.as_str()))),
                ("User.dataGraphicPos".to_string(), (!position.is_empty()).then(|| Cell::value(position.as_str()))),
            ];
            s.apply(Op::SetCells { page: s.page, id, cells })?;
            touched += 1;
        }
    }
    Ok(touched)
}

fn import_source(s: &Session, p: &ImportParams) -> Result<DataSource, CmdError> {
    let name = p.name.clone().unwrap_or_else(|| "datos".into());
    let mut src = match (&p.csv, &p.path, &p.xlsx_base64) {
        (Some(t), _, _) => visiocraft_formats::data::read_csv(&name, t)?,
        (None, Some(path), _) => {
            let bytes = crate::cmd::file::read_file(path)?;
            let mut d = if path.to_lowercase().ends_with(".xlsx") {
                visiocraft_formats::data::read_xlsx(&name, &bytes)?
            } else {
                visiocraft_formats::data::read_csv(&name, &super::io::decode(&bytes, None))?
            };
            d.origin = Some(path.clone());
            d
        }
        (None, None, Some(b)) => {
            let bytes = base64::engine::general_purpose::STANDARD.decode(b.as_bytes()).map_err(|e| CmdError::Params(e.to_string()))?;
            visiocraft_formats::data::read_xlsx(&name, &bytes)?
        }
        _ => return Err(CmdError::Params("give `csv`, `path` or `xlsx_base64`".into())),
    };
    if let Some(k) = &p.key {
        src.key = src.column(k).ok_or_else(|| CmdError::Params(format!("no column `{k}`")))?;
    }
    let _ = s;
    Ok(src)
}

/// Puts a diagram just made (what is not in `before`) at the top left of the page, under what was
/// there or, without room for it, to the right; a page that is too small goes on in more sheets.
pub(crate) fn settle(s: &mut Session, before: &HashSet<ShapeId>) -> Result<(), CmdError> {
    const EDGE: f64 = 0.5;
    let Some(page) = s.page() else { return Ok(()) };
    let bounds = |id: &ShapeId| page.shape(*id).map(|x| visiocraft_doc::shape_bounds(&s.doc, page, x)).filter(|r| r.is_finite());
    let new: Vec<ShapeId> = page.z.iter().copied().filter(|i| !before.contains(i)).collect();
    let (lanes, steps): (Vec<ShapeId>, Vec<ShapeId>) = new
        .iter()
        .copied()
        .filter(|i| page.shape(*i).is_some_and(|x| !x.kind.is_one_d()))
        .partition(|i| page.shape(*i).is_some_and(|x| x.container == Some(visiocraft_doc::ContainerKind::Swimlane)));
    // Lanes end where their steps do.
    let end = steps.iter().filter_map(bounds).map(|r| r.x1).fold(f64::NEG_INFINITY, f64::max) + EDGE;
    let fitted: Vec<(ShapeId, f64, f64)> =
        lanes.iter().filter_map(|l| bounds(l).map(|r| (*l, r.x0, end - r.x0))).filter(|x| x.2.is_finite() && x.2 > 1.0).collect();
    for (l, x0, w) in fitted {
        s.set_nums(l, &[(names::WIDTH, w), (names::PIN_X, x0 + w / 2.0)])?;
    }
    let Some(page) = s.page().filter(|p| !p.infinite) else { return Ok(()) };
    let bounds = |id: &ShapeId| page.shape(*id).map(|x| visiocraft_doc::shape_bounds(&s.doc, page, x)).filter(|r| r.is_finite());
    let solid: Vec<ShapeId> = lanes.iter().chain(&steps).copied().collect();
    let Some(r) = solid.iter().filter_map(bounds).reduce(|a, b| a.union(b)) else { return Ok(()) };
    let old = before.iter().filter_map(bounds).reduce(|a, b| a.union(b));
    let (left, top) = match old {
        None => (EDGE, page.height - EDGE),
        Some(o) if o.y0 - EDGE - r.height() >= 0.0 => (EDGE, o.y0 - EDGE / 2.0),
        Some(o) => (o.x1.max(0.0) + EDGE, page.height - EDGE),
    };
    let (id, w, h, fixed) = (page.id, page.width, page.height, page.auto_size.is_none());
    let (dx, dy) = (left - r.x0, top - r.y1);
    super::shape::move_by(s, &solid, dx, dy)?;
    if fixed && (r.x1 + dx > w || r.y0 + dy < 0.0) {
        super::graphics::set_page(s, id, |p| p.auto_size = Some((w, h)))?;
    }
    Ok(())
}

pub(crate) fn present(s: &Session) -> HashSet<ShapeId> {
    s.page().map(|p| p.shapes.keys().copied().collect()).unwrap_or_default()
}

pub fn register(r: &mut Registry) {
    r.add(m("data.import", "Import data", "Importar datos", "Data", "External Data").doc("Adds a data source from CSV text, a CSV/XLSX file or XLSX bytes."), |s, p: ImportParams| {
        let src = import_source(s, &p)?;
        let mut all = s.doc.data.clone();
        all.retain(|d| !d.name.eq_ignore_ascii_case(&src.name));
        let info = json!({"name": src.name, "rows": src.rows.len(), "columns": src.columns.iter().map(|(n, k)| json!({"name": n, "kind": format!("{k:?}").to_lowercase()})).collect::<Vec<_>>()});
        all.push(src);
        set_doc_data(s, all)?;
        Ok(info)
    });
    r.add(
        m("data.link", "Link Data to Shapes", "Vincular datos a formas", "Data", "External Data")
            .doc("Links rows to shapes whose text (or a data field) equals the row's key; row values become shape data."),
        |s, p: LinkParams| {
            let src = s.doc.source(&p.source).cloned().ok_or_else(|| CmdError::Failed(format!("no data source `{}`", p.source)))?;
            let ids: Vec<ShapeId> = match &p.ids {
                Some(_) => s.targets(&p.ids),
                None => s.page().map(|pg| pg.shapes.values().filter(|x| !x.kind.is_one_d()).map(|x| x.id).collect()).unwrap_or_default(),
            };
            let mut linked = 0;
            for id in ids {
                let Some(sh) = s.shape(id) else { continue };
                let key = match (&p.row, &p.by_field) {
                    (Some(k), _) => k.clone(),
                    (None, Some(f)) => s.doc.value(sh, &format!("Prop.{f}")).text(),
                    (None, None) => s.doc.text(sh).split("\n—\n").next().unwrap_or("").trim().to_string(),
                };
                let row = src
                    .row_by_key(&key)
                    .cloned()
                    .or_else(|| src.rows.iter().find(|r| r.iter().any(|c| c.eq_ignore_ascii_case(&key) && !key.is_empty())).cloned());
                if let Some(row) = row {
                    link_row(s, id, &src, &row)?;
                    linked += 1;
                }
            }
            apply_rules(s)?;
            Ok(json!({"linked": linked}))
        },
    );
    r.add(
        m("data.refresh", "Refresh Data", "Actualizar datos", "Data", "External Data")
            .doc("Re-reads sources loaded from files and updates linked shapes and data graphics."),
        |s, p: SourceParams| {
            let names: Vec<String> =
                s.doc.data.iter().filter(|d| p.source.as_ref().is_none_or(|n| d.name.eq_ignore_ascii_case(n))).map(|d| d.name.clone()).collect();
            let mut all = s.doc.data.clone();
            for d in all.iter_mut().filter(|d| names.contains(&d.name)) {
                let _ = &d; // the web build has no files to re-read
                #[cfg(not(target_arch = "wasm32"))]
                if let Some(path) = d.origin.clone()
                    && let Ok(fresh) =
                        import_source(s, &ImportParams { name: Some(d.name.clone()), csv: None, path: Some(path), xlsx_base64: None, key: None })
                {
                    let key = d.key;
                    *d = fresh;
                    d.key = key.min(d.columns.len().saturating_sub(1));
                }
            }
            set_doc_data(s, all.clone())?;
            let mut updated = 0;
            let linked: Vec<(ShapeId, String, String)> = s
                .page()
                .map(|pg| pg.shapes.values().filter_map(|x| x.data_link.as_ref().map(|l| (x.id, l.source.clone(), l.key.clone()))).collect())
                .unwrap_or_default();
            for (id, source, key) in linked {
                if let Some(src) = all.iter().find(|d| d.name == source && names.contains(&d.name))
                    && let Some(row) = src.row_by_key(&key).cloned()
                {
                    link_row(s, id, src, &row)?;
                    updated += 1;
                }
            }
            apply_rules(s)?;
            Ok(json!({"updated": updated}))
        },
    );
    r.add(
        m("data.addRule", "Data Graphics", "Gráficos de datos", "Data", "Display Data")
            .doc("Conditional formatting / data graphics: colour, text, bar or icon when a column's value meets a condition."),
        |s, p: RuleParams| {
            if !matches!(p.kind.as_str(), "color" | "text" | "bar" | "icon") {
                return Err(CmdError::Params("kind must be color, text, bar or icon".into()));
            }
            if !matches!(p.op.as_str(), "" | "always" | ">" | "<" | ">=" | "<=" | "=" | "==" | "!=" | "<>" | "contains") {
                return Err(CmdError::Params(format!("unknown operator `{}`", p.op)));
            }
            if p.kind == "color" {
                crate::cmd::format::color(&p.arg)?;
            }
            let src = s.doc.source(&p.source).ok_or_else(|| CmdError::Failed(format!("no data source `{}`", p.source)))?;
            if src.column(&p.column).is_none() {
                return fail(format!("no column `{}`", p.column));
            }
            let mut rules = s.doc.data_rules.clone();
            rules.push(DataRule { source: p.source, column: p.column, kind: p.kind, op: p.op, value: p.value, arg: p.arg });
            s.apply(Op::SetDoc { part: DocPart::DataRules, value: serde_json::to_value(rules).unwrap_or_default() })?;
            let n = apply_rules(s)?;
            Ok(json!({"applied": n}))
        },
    );
    r.add(m("data.clearRules", "Remove data graphics", "Quitar gráficos de datos", "Data", "Display Data"), |s, _: NoParams| {
        s.apply(Op::SetDoc { part: DocPart::DataRules, value: json!([]) })?;
        apply_rules(s)?;
        ok()
    });
    r.add(m("org.fromCsv", "Org Chart from data", "Organigrama desde datos", "Data", "Create from Data"), |s, p: OrgParams| {
        let before = present(s);
        let src = visiocraft_formats::data::read_csv("organigrama", &p.csv)?;
        let name = p.name.as_deref().and_then(|n| src.column(n)).or_else(|| col(&src, &["nombre", "name", "empleado", "persona"])).unwrap_or(0);
        let title = p.title.as_deref().and_then(|n| src.column(n)).or_else(|| col(&src, &["cargo", "title", "puesto", "rol"]));
        let manager =
            p.manager.as_deref().and_then(|n| src.column(n)).or_else(|| col(&src, &["jefe", "manager", "reports_to", "reporta_a", "supervisor"]));
        let mut ids: HashMap<String, ShapeId> = HashMap::new();
        for (i, row) in src.rows.iter().enumerate().take(5000) {
            let n = row.get(name).cloned().unwrap_or_default();
            let t = title.and_then(|c| row.get(c)).cloned().unwrap_or_default();
            let text = if t.is_empty() { n.clone() } else { format!("{n}\n{t}") };
            let id = add_master(
                s,
                &AddParams {
                    master: "org.position".into(),
                    x: Some((i % 20) as f64 * 2.0 + 1.0),
                    y: Some(8.0 - (i / 20) as f64),
                    width: None,
                    height: None,
                    text: Some(text),
                    container: None,
                    select: Some(false),
                },
            )?;
            link_row(s, id, &src, row)?;
            ids.insert(n.to_lowercase(), id);
        }
        let mut edges = 0;
        if let Some(mc) = manager {
            for row in &src.rows {
                let (Some(n), Some(mg)) = (row.get(name), row.get(mc)) else { continue };
                if let (Some(a), Some(b)) = (ids.get(&mg.to_lowercase()), ids.get(&n.to_lowercase())) {
                    connect(s, &ConnectParams { from: a.0, to: b.0, text: None, master: None, style: None, from_point: None, to_point: None })?;
                    edges += 1;
                }
            }
        }
        let mut all = s.doc.data.clone();
        all.retain(|d| d.name != src.name);
        all.push(src);
        set_doc_data(s, all)?;
        let mut meta = s.doc.meta.clone();
        meta.diagram_type = "org".into();
        s.apply(Op::SetDoc { part: DocPart::Meta, value: serde_json::to_value(meta).unwrap_or_default() })?;
        let only: Vec<u64> = ids.values().map(|i| i.0).collect();
        crate::cmd::layout::apply(s, &crate::cmd::layout::LayoutParams { algo: Some("tree".into()), ids: Some(only), ..Default::default() })?;
        settle(s, &before)?;
        Ok(json!({"positions": ids.len(), "links": edges}))
    });
    r.add(
        m("er.fromSql", "ER from SQL", "ER desde SQL", "Data", "Create from Data")
            .doc("Reverse-engineers a database: tables from CREATE TABLE, relationships from foreign keys."),
        |s, p: SqlParams| {
            let before = present(s);
            let tables = visiocraft_formats::data::parse_sql(&p.sql)?;
            let mut ids: HashMap<String, ShapeId> = HashMap::new();
            for (i, t) in tables.iter().enumerate().take(2000) {
                let mut lines = vec![t.name.clone()];
                for (c, ty, pk) in &t.columns {
                    let fk = t.foreign.iter().any(|f| f.0 == *c);
                    lines.push(format!("{}{c} {ty}{}", if *pk { "🔑 " } else { "" }, if fk { " FK" } else { "" }).replace("🔑 ", "PK "));
                }
                let h = 0.45 + lines.len() as f64 * 0.21;
                let w = lines.iter().map(|l| visiocraft_text::measure(l, 0.1528)).fold(1.6, f64::max) + 0.3;
                let id = add_master(
                    s,
                    &AddParams {
                        master: "er.table".into(),
                        x: Some((i % 6) as f64 * 3.0 + 1.5),
                        y: Some(9.0 - (i / 6) as f64 * 3.0),
                        width: Some(w),
                        height: Some(h),
                        text: Some(lines.join("\n")),
                        container: None,
                        select: Some(false),
                    },
                )?;
                ids.insert(t.name.to_lowercase(), id);
            }
            let mut rels = 0;
            for t in &tables {
                for (c, rt, _) in &t.foreign {
                    if let (Some(a), Some(b)) = (ids.get(&rt.to_lowercase()), ids.get(&t.name.to_lowercase())) {
                        connect(
                            s,
                            &ConnectParams {
                                from: a.0,
                                to: b.0,
                                text: Some(c.clone()),
                                master: Some("er.oneToMany".into()),
                                style: None,
                                from_point: None,
                                to_point: None,
                            },
                        )?;
                        rels += 1;
                    }
                }
            }
            let mut meta = s.doc.meta.clone();
            meta.diagram_type = "er".into();
            s.apply(Op::SetDoc { part: DocPart::Meta, value: serde_json::to_value(meta).unwrap_or_default() })?;
            let only: Vec<u64> = ids.values().map(|i| i.0).collect();
            // Room between the tables for the names of the relationships.
            let longest = tables.iter().flat_map(|t| &t.foreign).map(|f| visiocraft_text::measure(&f.0, 0.1528)).fold(0.0, f64::max);
            crate::cmd::layout::apply(
                s,
                &crate::cmd::layout::LayoutParams {
                    algo: Some("layered".into()),
                    direction: Some("LR".into()),
                    layer_gap: Some((longest + 0.5).clamp(0.8, 4.0)),
                    ids: Some(only),
                    ..Default::default()
                },
            )?;
            settle(s, &before)?;
            Ok(json!({"tables": tables.len(), "relationships": rels}))
        },
    );
    r.add(
        m("data.toFlowchart", "Flowchart from data", "Flujograma desde datos", "Data", "Create from Data")
            .doc("Data Visualizer: a table of steps (id, text, next, type, lane) becomes a (cross-functional) flowchart."),
        |s, p: TableFlowParams| {
            let before = present(s);
            let src = visiocraft_formats::data::read_csv("proceso", &p.csv)?;
            let given = p.columns.unwrap_or_default();
            let idc = chosen(&src, &given.id, &["id", "paso_id", "step_id"])?.unwrap_or(0);
            let textc = chosen(&src, &given.text, &["paso", "step", "texto", "text", "descripcion", "descripción", "nombre"])?
                .unwrap_or(1.min(src.columns.len().saturating_sub(1)));
            let nextc = chosen(&src, &given.next, &["siguiente", "next", "next_step", "destino"])?;
            let typec = chosen(&src, &given.kind, &["tipo", "type", "forma", "shape"])?;
            let lanec = chosen(&src, &given.lane, &["carril", "lane", "función", "funcion", "function", "rol"])?;
            // Lanes first.
            let mut lanes: Vec<String> = Vec::new();
            if let Some(lc) = lanec {
                for r in &src.rows {
                    if let Some(l) = r.get(lc).filter(|l| !l.is_empty())
                        && !lanes.contains(l)
                    {
                        lanes.push(l.clone());
                    }
                }
            }
            let mut lane_ids: HashMap<String, ShapeId> = HashMap::new();
            for (i, l) in lanes.iter().enumerate() {
                let y = 9.0 - i as f64 * 1.8;
                let id = add_master(
                    s,
                    &AddParams {
                        master: "container.swimlane".into(),
                        x: Some(7.0),
                        y: Some(y),
                        width: Some(13.0),
                        height: Some(1.8),
                        text: Some(l.clone()),
                        container: None,
                        select: Some(false),
                    },
                )?;
                super::format::themed(s, id)?;
                lane_ids.insert(l.clone(), id);
            }
            let mut ids: HashMap<String, ShapeId> = HashMap::new();
            for (i, r) in src.rows.iter().enumerate().take(5000) {
                let key = r.get(idc).cloned().unwrap_or_default();
                let master = match typec.and_then(|c| r.get(c)).map(|t| t.to_lowercase()).as_deref() {
                    Some("start" | "inicio" | "end" | "fin" | "terminator") => "flow.terminator",
                    Some("decision" | "decisión") => "flow.decision",
                    Some("data" | "datos") => "flow.data",
                    Some("document" | "documento") => "flow.document",
                    Some("subprocess" | "subproceso") => "flow.predefined",
                    _ => "flow.process",
                };
                let lane = lanec.and_then(|c| r.get(c)).and_then(|l| lane_ids.get(l)).copied();
                let y = lane.and_then(|l| s.shape(l).map(|_| s.num(l, names::PIN_Y))).unwrap_or(9.0 - i as f64 * 1.2);
                let id = add_master(
                    s,
                    &AddParams {
                        master: master.into(),
                        x: Some(2.0 + i as f64 * 1.6),
                        y: Some(y),
                        width: None,
                        height: None,
                        text: r.get(textc).cloned(),
                        container: lane.map(|l| l.0),
                        select: Some(false),
                    },
                )?;
                super::format::themed(s, id)?;
                link_row(s, id, &src, r)?;
                ids.insert(key, id);
            }
            let mut edges = 0;
            if let Some(nc) = nextc {
                for r in &src.rows {
                    let (Some(k), Some(next)) = (r.get(idc), r.get(nc)) else { continue };
                    let Some(a) = ids.get(k).copied() else { continue };
                    for target in next.split([',', '|']).map(str::trim).filter(|t| !t.is_empty()) {
                        let (t, label) = target.split_once(':').unwrap_or((target, ""));
                        if let Some(b) = ids.get(t.trim()).copied() {
                            connect(
                                s,
                                &ConnectParams {
                                    from: a.0,
                                    to: b.0,
                                    text: (!label.is_empty()).then(|| label.trim().to_string()),
                                    master: None,
                                    style: None,
                                    from_point: None,
                                    to_point: None,
                                },
                            )?;
                            edges += 1;
                        }
                    }
                }
            }
            let mut all = s.doc.data.clone();
            all.retain(|d| d.name != src.name);
            all.push(src);
            set_doc_data(s, all)?;
            let only: Vec<u64> = ids.values().map(|i| i.0).collect();
            crate::cmd::layout::apply(s, &crate::cmd::layout::LayoutParams { ids: Some(only), ..Default::default() })?;
            settle(s, &before)?;
            Ok(json!({"steps": ids.len(), "links": edges, "lanes": lanes.len()}))
        },
    );
}
