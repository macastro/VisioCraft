//! Pages: add, delete, rename, select, size, background, drawing scale.

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;
use visiocraft_doc::{Page, shape_bounds};
use visiocraft_units::DrawingScale;

use super::ok;
use crate::registry::{Registry, m};
use crate::{CmdError, Op, Session, fail};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AddParams {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub background: bool,
    /// An infinite whiteboard canvas.
    #[serde(default)]
    pub infinite: bool,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PageRef {
    /// Page id; default the current page.
    #[serde(default)]
    pub id: Option<u32>,
    /// Or its name.
    #[serde(default)]
    pub name: Option<String>,
    /// Or its position (0-based).
    #[serde(default)]
    pub index: Option<usize>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RenameParams {
    #[serde(default)]
    pub id: Option<u32>,
    pub name: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SizeParams {
    /// Width and height, as numbers (inches) or measurements (`297mm`).
    pub width: serde_json::Value,
    pub height: serde_json::Value,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BackgroundParams {
    /// Background page id, or null to remove.
    #[serde(default)]
    pub background: Option<u32>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ScaleParams {
    /// `1:100`, `1/4" = 1'`, `1 cm = 2 m`, or `none`.
    pub scale: String,
}

pub fn measure(v: &serde_json::Value) -> Result<f64, CmdError> {
    let x = match v {
        serde_json::Value::Number(n) => n.as_f64().unwrap_or(0.0),
        serde_json::Value::String(s) => {
            visiocraft_units::parse(s, visiocraft_units::Unit::In).map_err(|e| CmdError::Params(e.to_string()))?.internal()
        }
        _ => return Err(CmdError::Params("expected a number or a measurement".into())),
    };
    if x.is_finite() && x > 0.0 && x < 1e5 { Ok(x) } else { Err(CmdError::Params("size out of range".into())) }
}

fn resolve(s: &Session, r: &PageRef) -> Result<u32, CmdError> {
    if let Some(id) = r.id {
        return s.doc.page(id).map(|p| p.id).ok_or_else(|| CmdError::Failed(format!("no page {id}")));
    }
    if let Some(n) = &r.name {
        return s.doc.pages.iter().find(|p| p.name.eq_ignore_ascii_case(n)).map(|p| p.id).ok_or_else(|| CmdError::Failed(format!("no page `{n}`")));
    }
    if let Some(i) = r.index {
        return s.doc.pages.get(i).map(|p| p.id).ok_or_else(|| CmdError::Failed(format!("no page #{i}")));
    }
    Ok(s.page)
}

fn set_page(s: &mut Session, id: u32, f: impl FnOnce(&mut Page)) -> Result<(), CmdError> {
    let Some(p) = s.doc.page(id) else { return fail(format!("no page {id}")) };
    let mut copy = p.clone();
    f(&mut copy);
    s.apply(Op::SetPage { page: Box::new(copy) })
}

pub fn register(r: &mut Registry) {
    r.add(m("page.add", "New page", "Nueva página", "Insert", "Pages"), |s, p: AddParams| {
        let id = s.doc.pages.iter().map(|p| p.id).max().unwrap_or(0) + 1;
        let fg = s.doc.pages.iter().filter(|p| !p.background).count();
        let name = p.name.unwrap_or_else(|| if p.background { format!("Fondo-{id}") } else { format!("Página-{}", fg + 1) });
        let mut page = Page::new(id, &name);
        page.background = p.background;
        page.infinite = p.infinite;
        if let Some(cur) = s.page() {
            page.width = cur.width;
            page.height = cur.height;
        }
        s.apply(Op::AddPage { index: s.doc.pages.len(), page: Box::new(page) })?;
        if !p.background {
            s.page = id;
            s.selection.clear();
        }
        Ok(json!({"id": id}))
    });
    r.add(m("page.delete", "Delete page", "Eliminar página", "Insert", "Pages"), |s, p: PageRef| {
        let id = resolve(s, &p)?;
        if s.doc.pages.iter().filter(|x| !x.background).count() <= 1 && s.doc.page(id).is_some_and(|x| !x.background) {
            return fail("a drawing keeps at least one page");
        }
        // Pages using it as background lose it.
        let users: Vec<Page> = s.doc.pages.iter().filter(|x| x.background_page == Some(id)).cloned().collect();
        for mut u in users {
            u.background_page = None;
            s.apply(Op::SetPage { page: Box::new(u) })?;
        }
        s.apply(Op::RemovePage { id })?;
        if s.page == id {
            s.page = s.first_page();
            s.selection.clear();
        }
        ok()
    });
    r.add(m("page.rename", "Rename page", "Cambiar nombre de página", "", ""), |s, p: RenameParams| {
        let id = p.id.unwrap_or(s.page);
        let name = p.name.trim().to_string();
        if name.is_empty() || name.chars().count() > 200 {
            return Err(CmdError::Params("page names are 1–200 characters".into()));
        }
        set_page(s, id, |pg| pg.name = name)?;
        ok()
    });
    r.add(m("page.select", "Go to page", "Ir a la página", "View", "").key("Ctrl+PageDown").ro(), |s, p: PageRef| {
        s.page = resolve(s, &p)?;
        s.selection.clear();
        Ok(json!({"page": s.page}))
    });
    r.add(m("page.setSize", "Size", "Tamaño", "Design", "Page Setup"), |s, p: SizeParams| {
        let (w, h) = (measure(&p.width)?, measure(&p.height)?);
        let id = s.page;
        set_page(s, id, |pg| {
            pg.width = w;
            pg.height = h;
        })?;
        ok()
    });
    r.add(m("page.autoSize", "Fit to drawing", "Ajustar al dibujo", "Design", "Page Setup"), |s, _: super::NoParams| {
        let Some(page) = s.page() else { return fail("no page") };
        let mut r: Option<visiocraft_doc::kurbo::Rect> = None;
        for sh in page.shapes.values().filter(|x| x.parent.is_none()) {
            let b = shape_bounds(&s.doc, page, sh);
            r = Some(r.map_or(b, |x| x.union(b)));
        }
        let Some(r) = r else { return ok() };
        // Move everything so the drawing starts half an inch in, then size the page.
        let (dx, dy) = (0.5 - r.x0, 0.5 - r.y0);
        let ids: Vec<_> = page.z.iter().copied().collect();
        crate::cmd::shape::move_by(s, &ids, dx, dy)?;
        let id = s.page;
        set_page(s, id, |pg| {
            pg.width = (r.width() + 1.0).max(1.0);
            pg.height = (r.height() + 1.0).max(1.0);
        })?;
        ok()
    });
    r.add(m("page.setBackground", "Background page", "Página de fondo", "Design", "Backgrounds"), |s, p: BackgroundParams| {
        if let Some(b) = p.background {
            match s.doc.page(b) {
                Some(x) if x.background && b != s.page => {}
                _ => return fail(format!("page {b} is not a background page")),
            }
        }
        let id = s.page;
        set_page(s, id, |pg| pg.background_page = p.background)?;
        ok()
    });
    r.add(m("page.setScale", "Drawing scale", "Escala de dibujo", "Design", "Page Setup"), |s, p: ScaleParams| {
        let scale = if p.scale.trim().eq_ignore_ascii_case("none") {
            DrawingScale::default()
        } else {
            DrawingScale::parse(&p.scale).map_err(|e| CmdError::Params(e.to_string()))?
        };
        let id = s.page;
        set_page(s, id, |pg| pg.scale = scale)?;
        Ok(json!({"ratio": scale.ratio()}))
    });
    r.add(m("page.duplicate", "Duplicate page", "Duplicar página", "Insert", "Pages"), |s, p: PageRef| {
        let src = resolve(s, &p)?;
        let Some(orig) = s.doc.page(src).cloned() else { return fail("no page") };
        let id = s.doc.pages.iter().map(|p| p.id).max().unwrap_or(0) + 1;
        let mut page = Page { id, name: format!("{} (2)", orig.name), shapes: Default::default(), z: Default::default(), ..orig.clone() };
        page.preserved_xml = None;
        s.apply(Op::AddPage { index: s.doc.pages.len(), page: Box::new(page) })?;
        let prev = s.page;
        s.page = src;
        let all: Vec<_> = orig.z.iter().copied().collect();
        crate::cmd::edit::copy(s, &all);
        s.page = id;
        if !s.clipboard.is_empty() {
            crate::cmd::edit::paste(s, 0.0, 0.0)?;
        }
        let _ = prev;
        s.selection.clear();
        Ok(json!({"id": id}))
    });
}
