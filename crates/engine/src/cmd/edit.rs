//! Edit: undo/redo, clipboard, select, find & replace.

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;
use visiocraft_doc::kurbo::{BezPath, PathEl, Point, Rect, Shape as _};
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
    s.clipboard_page = Some(s.page);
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
    /// With `region`: also the shapes that are only partly in it.
    #[serde(default)]
    pub partial: bool,
    #[serde(default)]
    pub layer: Option<u32>,
    /// Any of these kinds (`shape`, `connector`, `group`…).
    #[serde(default)]
    pub kinds: Option<Vec<String>>,
    /// In any of these layers, by number.
    #[serde(default)]
    pub layers: Option<Vec<u32>>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LassoParams {
    /// The corners of the outline, in inches.
    pub points: Vec<[f64; 2]>,
    /// Add to the selection instead of replacing it.
    #[serde(default)]
    pub add: bool,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct PasteSpecialParams {
    /// `shapes`, `unlinked` (without their data, link or connections), `picture`, `text` (one
    /// text box) or `format` (only the look, on the selected shapes).
    #[serde(rename = "as")]
    pub how: String,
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
            if let Some(k) = &p.kinds
                && !k.iter().any(|k| format!("{:?}", sh.kind).eq_ignore_ascii_case(k))
            {
                return false;
            }
            if let Some(l) = &p.layers
                && !l.iter().any(|l| sh.layers.contains(l))
            {
                return false;
            }
            // An area takes groups whole.
            if region.is_some() && sh.parent.is_some() {
                return false;
            }
            if let Some(l) = p.layer
                && !sh.layers.contains(&l)
            {
                return false;
            }
            if let Some(r) = region {
                let b = shape_bounds(&s.doc, page, sh);
                let whole = r.contains(b.origin()) && r.contains(b.origin() + b.size().to_vec2());
                let touches = p.partial && b.x0 <= r.x1 && b.x1 >= r.x0 && b.y0 <= r.y1 && b.y1 >= r.y0;
                if !(whole || touches) {
                    return false;
                }
            }
            true
        })
        .collect()
}

/// The page's shapes, groups whole, entirely inside an outline.
fn lasso(s: &Session, pts: &[[f64; 2]]) -> Vec<ShapeId> {
    let Some(page) = s.page() else { return vec![] };
    let mut outline = BezPath::new();
    for (i, p) in pts.iter().enumerate() {
        let p = Point::new(p[0], p[1]);
        if i == 0 { outline.move_to(p) } else { outline.line_to(p) }
    }
    outline.close_path();
    let around = outline.bounding_box();
    let inside = |b: Rect, id: ShapeId| {
        if !around.contains(b.origin()) || !around.contains(b.origin() + b.size().to_vec2()) {
            return false;
        }
        let drawn = page.shape(id).map(|x| visiocraft_doc::page_path(&s.doc, page, x)).unwrap_or_default();
        let mut all = true;
        let mut any = false;
        visiocraft_doc::kurbo::flatten(drawn, 0.02, |e| {
            if let PathEl::MoveTo(p) | PathEl::LineTo(p) = e {
                any = true;
                all = all && outline.winding(p) != 0;
            }
        });
        if any { all } else { [(b.x0, b.y0), (b.x1, b.y0), (b.x1, b.y1), (b.x0, b.y1)].iter().all(|p| outline.winding(Point::from(*p)) != 0) }
    };
    page.z.iter().copied().filter(|id| page.shape(*id).is_some_and(|x| inside(shape_bounds(&s.doc, page, x), *id))).collect()
}

/// What was copied, as something else.
fn paste_special(s: &mut Session, how: &str) -> Result<serde_json::Value, CmdError> {
    if s.clipboard.is_empty() {
        return fail("the clipboard is empty");
    }
    let ids = match how {
        "shapes" => paste(s, 0.25, -0.25)?,
        "unlinked" => {
            let kept = s.clipboard.clone();
            for c in &mut s.clipboard {
                (c.link, c.data_link, c.begin_glue, c.end_glue) = (None, None, None, None);
            }
            let r = paste(s, 0.25, -0.25);
            s.clipboard = kept;
            r?
        }
        "text" => {
            let words: Vec<String> = s.clipboard.iter().map(|x| s.doc.text(x).trim().to_string()).filter(|t| !t.is_empty()).take(500).collect();
            if words.is_empty() {
                return fail("what was copied has no text");
            }
            return s.run("insert.text", &json!({"text": words.join("\n")}));
        }
        "format" => {
            let from = s.clipboard.first().cloned();
            let (Some(from), false) = (from, s.selection.is_empty()) else { return fail("select shapes first") };
            let kept = s.painter.take();
            s.painter = Some(super::visio::look_of(s, &from));
            let ids: Vec<u64> = s.selection.iter().map(|i| i.0).collect();
            let r = s.run("format.painter", &json!({"ids": ids}));
            s.painter = kept;
            return r;
        }
        "picture" => return paste_picture(s),
        _ => return Err(CmdError::Params("as must be shapes, unlinked, picture, text or format".into())),
    };
    Ok(json!({"ids": ids.iter().map(|i| i.0).collect::<Vec<_>>()}))
}

/// A picture of what was copied: drawn on a page of its own that is thrown away.
fn paste_picture(s: &mut Session) -> Result<serde_json::Value, CmdError> {
    use base64::Engine as _;
    let mut other = Session::with_document(visiocraft_doc::Document { pages: vec![visiocraft_doc::Page::new(1, "")], ..s.doc.clone() });
    other.clipboard = s.clipboard.clone();
    other.run("edit.paste", &json!({"dx": 0.0, "dy": 0.0}))?;
    let Some(page) = other.page() else { return fail("no page") };
    let scene = visiocraft_render::build(&other.doc, page, &visiocraft_render::SceneOptions { background: false, ..Default::default() });
    let Some(b) = scene.content_bounds().filter(|b| b.is_finite()) else { return fail("the clipboard is empty") };
    let b = b.inflate(0.02, 0.02);
    let scale = (2_400.0 / b.width().max(b.height())).min(192.0);
    let size = |v: f64| (v * scale).ceil().clamp(1.0, 2_401.0) as u32;
    let view = visiocraft_render::View { origin: Point::new(b.x0, b.y1), scale, width: size(b.width()), height: size(b.height()) };
    let png = visiocraft_render::rasterize(&scene, &view, None).and_then(|pm| visiocraft_render::encode_png(&pm));
    let Some(png) = png else { return fail("the picture could not be drawn") };
    let data = base64::engine::general_purpose::STANDARD.encode(png);
    let c = b.center();
    s.run("insert.image", &json!({"base64": data, "x": c.x + 0.25, "y": c.y - 0.25, "width": b.width()}))
}

pub fn register(r: &mut Registry) {
    r.add(
        m("edit.pasteSpecial", "Paste Special", "Pegado especial", "Home", "Clipboard")
            .doc("Pastes what was copied as shapes, without data or links, as a picture, as text or only its look."),
        |s, p: PasteSpecialParams| paste_special(s, &p.how),
    );
    r.add(
        m("edit.pasteLink", "Paste as Hyperlink", "Pegar como hipervínculo", "Home", "Clipboard")
            .doc("The selected shapes lead to the page of the copied shape."),
        |s, p: Ids| {
            let Some(from) = s.clipboard_page.and_then(|id| s.doc.page(id)).filter(|_| !s.clipboard.is_empty()) else {
                return fail("the clipboard is empty");
            };
            let target = format!("page:{}", from.name);
            let ids = s.targets(&p.ids);
            if ids.is_empty() {
                return fail("select shapes first");
            }
            for id in &ids {
                s.run("shape.setLink", &json!({"id": id.0, "target": target}))?;
            }
            Ok(json!({"target": target, "shapes": ids.len()}))
        },
    );
    r.add(
        m("select.lasso", "Lasso Select", "Selección de lazo", "Home", "Editing").doc("Selects the shapes entirely inside an outline.").ro(),
        |s, p: LassoParams| {
            if p.points.len() < 3 || p.points.len() > 20_000 || p.points.iter().flatten().any(|v| !v.is_finite()) {
                return Err(CmdError::Params("the outline needs three or more points".into()));
            }
            let found = lasso(s, &p.points);
            if !p.add {
                s.selection.clear();
            }
            for id in found {
                if !s.selection.contains(&id) {
                    s.selection.push(id);
                }
            }
            Ok(json!({"selection": s.selection.iter().map(|i| i.0).collect::<Vec<_>>()}))
        },
    );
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
