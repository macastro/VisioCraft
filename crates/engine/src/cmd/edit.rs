//! Edit: undo/redo, clipboard, select, find & replace.

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;
use visiocraft_doc::kurbo::Rect;
use visiocraft_doc::{Shape, ShapeId, shape_bounds};

use super::{Ids, NoParams, ok};
use crate::registry::{Registry, m};
use crate::{CmdError, Op, Session, fail};

/// Copies shapes (with their descendants) to the session clipboard.
pub fn copy(s: &mut Session, ids: &[ShapeId]) {
    let Some(page) = s.page() else { return };
    let mut out: Vec<Shape> = Vec::new();
    let mut stack: Vec<ShapeId> = ids.to_vec();
    while let Some(id) = stack.pop() {
        if out.iter().any(|x| x.id == id) {
            continue;
        }
        if let Some(sh) = page.shape(id) {
            stack.extend(sh.children.iter().copied());
            let mut c = sh.clone();
            c.computed.clear();
            out.push(c);
        }
    }
    out.sort_by_key(|x| x.id);
    s.clipboard = out;
}

/// Pastes the clipboard offset by (dx, dy); ids are remapped, glue between pasted shapes kept.
pub fn paste(s: &mut Session, dx: f64, dy: f64) -> Result<Vec<ShapeId>, CmdError> {
    let clip = s.clipboard.clone();
    if clip.is_empty() {
        return fail("the clipboard is empty");
    }
    let mut map = std::collections::HashMap::new();
    let mut next = s.doc.next_id;
    for sh in &clip {
        map.insert(sh.id, ShapeId(next));
        next += 1;
    }
    s.apply(Op::SetNextId { next })?;
    let mut new_top = Vec::new();
    // Parents first.
    let mut order = clip.clone();
    order.sort_by_key(|x| x.parent.is_some());
    for sh in order {
        let mut c = sh.clone();
        c.id = map.get(&sh.id).copied().unwrap_or(sh.id);
        c.parent = sh.parent.and_then(|p| map.get(&p).copied());
        c.children = sh.children.iter().filter_map(|k| map.get(k).copied()).collect();
        c.member_of = sh.member_of.and_then(|p| map.get(&p).copied());
        for g in [&mut c.begin_glue, &mut c.end_glue] {
            *g = g.and_then(|x| map.get(&x.shape).map(|n| visiocraft_doc::Glue { shape: *n, point: x.point }));
        }
        if c.parent.is_none() {
            if c.kind.is_one_d() {
                for (n, d) in [("BeginX", dx), ("BeginY", dy), ("EndX", dx), ("EndY", dy)] {
                    let v = s.doc.num(&sh, n) + d;
                    c.set(n, v);
                }
            } else {
                let (x, y) = (s.doc.num(&sh, "PinX"), s.doc.num(&sh, "PinY"));
                c.set("PinX", x + dx);
                c.set("PinY", y + dy);
            }
            new_top.push(c.id);
        }
        // Children are attached through the parent's list when the parent is added.
        let kids = std::mem::take(&mut c.children);
        let id = c.id;
        s.apply(Op::AddShape { page: s.page, shape: Box::new(c) })?;
        if !kids.is_empty()
            && let Some(mut p) = s.shape(id).cloned()
        {
            p.children = kids;
            s.apply(Op::SetShape { page: s.page, shape: Box::new(p) })?;
        }
    }
    s.selection = new_top.clone();
    Ok(new_top)
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PasteParams {
    #[serde(default)]
    pub dx: Option<f64>,
    #[serde(default)]
    pub dy: Option<f64>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SelectParams {
    #[serde(default)]
    pub ids: Vec<u64>,
    /// Add to the selection instead of replacing it.
    #[serde(default)]
    pub add: bool,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct SelectByParams {
    /// Semantic role (`decision`, `task`…).
    #[serde(default)]
    pub role: Option<String>,
    #[serde(default)]
    pub master: Option<String>,
    /// Text contains (case-insensitive).
    #[serde(default)]
    pub text: Option<String>,
    /// `shape`, `connector`, `sticky`, `frame`, `container`…
    #[serde(default)]
    pub kind: Option<String>,
    /// Region (x0, y0, x1, y1).
    #[serde(default)]
    pub region: Option<[f64; 4]>,
    #[serde(default)]
    pub layer: Option<u32>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ReplaceParams {
    pub find: String,
    #[serde(default)]
    pub replace: Option<String>,
    #[serde(default)]
    pub match_case: bool,
}

/// Shapes matching a filter on the current page.
pub fn filter(s: &Session, p: &SelectByParams) -> Vec<ShapeId> {
    let Some(page) = s.page() else { return vec![] };
    let region = p.region.map(|r| Rect::new(r[0], r[1], r[2], r[3]).abs());
    page.paint_order()
        .into_iter()
        .filter(|id| {
            let Some(sh) = page.shape(*id) else { return false };
            if let Some(r) = &p.role
                && !s.doc.role(sh).eq_ignore_ascii_case(r)
            {
                return false;
            }
            if let Some(mm) = &p.master
                && sh.master.as_deref() != Some(mm.as_str())
            {
                return false;
            }
            if let Some(t) = &p.text
                && !s.doc.text(sh).to_lowercase().contains(&t.to_lowercase())
            {
                return false;
            }
            if let Some(k) = &p.kind
                && !format!("{:?}", sh.kind).eq_ignore_ascii_case(k)
            {
                return false;
            }
            if let Some(l) = p.layer
                && !sh.layers.contains(&l)
            {
                return false;
            }
            if let Some(r) = region {
                let b = shape_bounds(&s.doc, page, sh);
                if !(r.contains(b.origin()) && r.contains(b.origin() + b.size().to_vec2())) {
                    return false;
                }
            }
            true
        })
        .collect()
}

pub fn register(r: &mut Registry) {
    r.add(m("edit.undo", "Undo", "Deshacer", "Home", "Undo").key("Ctrl+Z").ro(), |s, _: NoParams| {
        s.undo()?;
        ok()
    });
    r.add(m("edit.redo", "Redo", "Rehacer", "Home", "Undo").key("Ctrl+Y").ro(), |s, _: NoParams| {
        s.redo()?;
        ok()
    });
    r.add(m("edit.copy", "Copy", "Copiar", "Home", "Clipboard").key("Ctrl+C").ro(), |s, p: Ids| {
        let ids = s.targets(&p.ids);
        copy(s, &ids);
        Ok(json!({"copied": s.clipboard.len()}))
    });
    r.add(m("edit.cut", "Cut", "Cortar", "Home", "Clipboard").key("Ctrl+X"), |s, p: Ids| {
        let ids = s.targets(&p.ids);
        copy(s, &ids);
        for id in ids {
            if s.shape(id).is_some() {
                s.apply(Op::RemoveShape { page: s.page, id })?;
            }
        }
        s.selection.clear();
        ok()
    });
    r.add(m("edit.paste", "Paste", "Pegar", "Home", "Clipboard").key("Ctrl+V"), |s, p: PasteParams| {
        let ids = paste(s, p.dx.unwrap_or(0.25), p.dy.unwrap_or(-0.25))?;
        Ok(json!({"ids": ids.iter().map(|i| i.0).collect::<Vec<_>>()}))
    });
    r.add(m("select.set", "Select", "Seleccionar", "", "").ro(), |s, p: SelectParams| {
        let ids: Vec<ShapeId> = p.ids.iter().map(|i| ShapeId(*i)).filter(|i| s.shape(*i).is_some()).collect();
        if p.add {
            for i in ids {
                if !s.selection.contains(&i) {
                    s.selection.push(i);
                }
            }
        } else {
            s.selection = ids;
        }
        Ok(json!({"selection": s.selection.iter().map(|i| i.0).collect::<Vec<_>>()}))
    });
    r.add(m("select.all", "Select all", "Seleccionar todo", "Home", "Editing").key("Ctrl+A").ro(), |s, _: NoParams| {
        s.selection = s.page().map(|p| p.z.iter().copied().collect()).unwrap_or_default();
        Ok(json!({"count": s.selection.len()}))
    });
    r.add(m("select.none", "Select none", "Quitar selección", "", "").key("Escape").ro(), |s, _: NoParams| {
        s.selection.clear();
        ok()
    });
    r.add(m("select.by", "Select by type", "Seleccionar por tipo", "Home", "Editing").ro(), |s, p: SelectByParams| {
        s.selection = filter(s, &p);
        Ok(json!({"selection": s.selection.iter().map(|i| i.0).collect::<Vec<_>>()}))
    });
    r.add(
        m("edit.replace", "Replace", "Reemplazar", "Home", "Editing").key("Ctrl+H").doc("Finds text in shapes; with `replace`, replaces it."),
        |s, p: ReplaceParams| {
            if p.find.is_empty() {
                return Err(CmdError::Params("`find` is empty".into()));
            }
            let Some(page) = s.page() else { return fail("no page") };
            let mut hits = Vec::new();
            for id in page.paint_order() {
                let Some(sh) = page.shape(id) else { continue };
                let t = s.doc.text(sh).to_string();
                let found = if p.match_case { t.contains(&p.find) } else { t.to_lowercase().contains(&p.find.to_lowercase()) };
                if found {
                    hits.push((id, t));
                }
            }
            if let Some(rep) = &p.replace {
                for (id, t) in &hits {
                    let new = if p.match_case { t.replace(&p.find, rep) } else { replace_ci(t, &p.find, rep) };
                    s.apply(Op::SetText { page: s.page, id: *id, text: Some(new) })?;
                }
            } else {
                s.selection = hits.iter().map(|(i, _)| *i).collect();
            }
            Ok(json!({"matches": hits.len()}))
        },
    );
}

fn replace_ci(t: &str, find: &str, rep: &str) -> String {
    let lower = t.to_lowercase();
    let f = find.to_lowercase();
    if lower.len() != t.len() {
        return t.replace(find, rep);
    }
    let mut out = String::new();
    let mut i = 0;
    while let Some(pos) = lower.get(i..).and_then(|x| x.find(&f)) {
        out.push_str(t.get(i..i + pos).unwrap_or(""));
        out.push_str(rep);
        i += pos + f.len();
    }
    out.push_str(t.get(i..).unwrap_or(""));
    out
}
