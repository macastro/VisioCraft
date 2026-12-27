//! Diagrams as code: import Mermaid/PlantUML/DOT into the page, export the page as code.

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;
use visiocraft_doc::ShapeId;

use crate::registry::{Registry, m};
use crate::{CmdError, Op, Session, fail};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ImportParams {
    /// `mermaid`, `plantuml` or `dot`.
    pub lang: String,
    pub code: String,
    /// Replace the page's contents (default: add next to them).
    #[serde(default)]
    pub replace: bool,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ExportParams {
    pub lang: String,
}

/// Adds every shape of `src`'s first page to the current page with fresh ids. With `dx` > 0 the
/// new shapes go `dx` to the right and top-aligned with the page's existing content (or the
/// page's top), so they land in view.
pub fn merge_page(s: &mut Session, src: &visiocraft_doc::Document, dx: f64) -> Result<Vec<ShapeId>, CmdError> {
    let Some(page) = src.pages.first() else { return Ok(vec![]) };
    let new_top = page
        .shapes
        .values()
        .filter(|x| x.parent.is_none() && !x.kind.is_one_d())
        .map(|x| src.num(x, "PinY") + src.num(x, "Height") / 2.0)
        .fold(f64::NEG_INFINITY, f64::max);
    let new_left = page
        .shapes
        .values()
        .filter(|x| x.parent.is_none() && !x.kind.is_one_d())
        .map(|x| src.num(x, "PinX") - src.num(x, "Width") / 2.0)
        .fold(f64::INFINITY, f64::min);
    let target_top = s
        .page()
        .map(|pg| {
            let top = pg
                .shapes
                .values()
                .filter(|x| x.parent.is_none())
                .map(|x| visiocraft_doc::shape_bounds(&s.doc, pg, x).y1)
                .fold(f64::NEG_INFINITY, f64::max);
            if top.is_finite() { top } else { pg.height - 0.5 }
        })
        .unwrap_or(10.0);
    let dy = if new_top.is_finite() { target_top - new_top } else { 0.0 };
    let dx = if dx != 0.0 && new_left.is_finite() {
        dx - new_left
    } else if new_left.is_finite() {
        0.5 - new_left.min(0.5)
    } else {
        0.0
    };
    let base = s.doc.next_id;
    let max = page.shapes.keys().map(|k| k.0).max().unwrap_or(0);
    s.apply(Op::SetNextId { next: base + max + 1 })?;
    let map = |id: ShapeId| ShapeId(id.0 + base);
    let mut added = Vec::new();
    // Parents and containers first.
    let mut order: Vec<&visiocraft_doc::Shape> = page.shapes.values().collect();
    order.sort_by_key(|x| (x.parent.is_some(), !matches!(x.kind, visiocraft_doc::ShapeKind::Container), x.kind.is_one_d()));
    for sh in order {
        let mut c = sh.clone();
        c.id = map(sh.id);
        c.parent = sh.parent.map(map);
        c.children = sh.children.iter().map(|k| map(*k)).collect();
        c.member_of = sh.member_of.map(map);
        c.begin_glue = sh.begin_glue.map(|g| visiocraft_doc::Glue { shape: map(g.shape), point: g.point });
        c.end_glue = sh.end_glue.map(|g| visiocraft_doc::Glue { shape: map(g.shape), point: g.point });
        if c.parent.is_none() && !c.kind.is_one_d() {
            let (x, y) = (src.num(sh, "PinX"), src.num(sh, "PinY"));
            c.set("PinX", x + dx);
            c.set("PinY", y + dy);
        }
        c.computed.clear();
        let kids = std::mem::take(&mut c.children);
        let id = c.id;
        s.apply(Op::AddShape { page: s.page, shape: Box::new(c) })?;
        if !kids.is_empty()
            && let Some(mut p) = s.shape(id).cloned()
        {
            p.children = kids;
            s.apply(Op::SetShape { page: s.page, shape: Box::new(p) })?;
        }
        added.push(id);
    }
    Ok(added)
}

pub fn register(r: &mut Registry) {
    r.add(
        m("code.import", "Import diagram code", "Importar código de diagrama", "Process", "Diagram as Code")
            .doc("Builds a laid-out diagram from Mermaid, PlantUML or DOT."),
        |s, p: ImportParams| {
            let spec = visiocraft_formats::code::parse(&p.lang, &p.code)?;
            if spec.nodes.is_empty() {
                return fail("the code has no nodes");
            }
            let doc = visiocraft_formats::code::to_document(&spec);
            let mut dx = 0.0;
            let mut before = super::data::present(s);
            if p.replace {
                let ids: Vec<ShapeId> = s.page().map(|pg| pg.z.iter().copied().collect()).unwrap_or_default();
                for id in ids {
                    if s.shape(id).is_some() {
                        s.apply(Op::RemoveShape { page: s.page, id })?;
                    }
                }
                before.clear();
            } else if let Some(pg) = s.page() {
                let right = pg
                    .shapes
                    .values()
                    .filter(|x| x.parent.is_none())
                    .map(|x| visiocraft_doc::shape_bounds(&s.doc, pg, x).x1)
                    .fold(f64::NEG_INFINITY, f64::max);
                if right.is_finite() {
                    dx = right + 1.0;
                }
            }
            if s.doc.meta.diagram_type.is_empty() || p.replace {
                let mut meta = s.doc.meta.clone();
                meta.diagram_type = doc.meta.diagram_type.clone();
                s.apply(Op::SetDoc { part: crate::DocPart::Meta, value: serde_json::to_value(meta).unwrap_or_default() })?;
            }
            let added = merge_page(s, &doc, dx)?;
            super::data::settle(s, &before)?;
            s.selection = added.clone();
            Ok(json!({"kind": spec.kind, "nodes": spec.nodes.len(), "edges": spec.edges.len(), "shapes": added.len()}))
        },
    );
    r.add(
        m("code.export", "Export diagram code", "Exportar código de diagrama", "Process", "Diagram as Code")
            .ro()
            .doc("The page as Mermaid, PlantUML or DOT."),
        |s, p: ExportParams| {
            let Some(page) = s.page() else { return fail("no page") };
            let spec = visiocraft_formats::code::from_page(&s.doc, page);
            let code = visiocraft_formats::code::emit(&p.lang, &spec)?;
            Ok(json!({"code": code, "kind": spec.kind}))
        },
    );
}
