//! View settings (session state, not undoable).

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;

use super::Toggle;
use crate::registry::{Registry, m};
use crate::{CmdError, Session};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ZoomParams {
    /// 1 = 100 %.
    pub value: f64,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LangParams {
    /// `es` or `en`.
    pub language: String,
}

fn flag(s: &mut Session, p: Toggle, get: fn(&mut Session) -> &mut bool) -> Result<serde_json::Value, CmdError> {
    let f = get(s);
    *f = p.value.unwrap_or(!*f);
    Ok(json!({"value": *f}))
}

pub fn register(r: &mut Registry) {
    r.add(m("view.zoom", "Zoom", "Zoom", "View", "Zoom").ro(), |s, p: ZoomParams| {
        s.view.zoom = if p.value.is_finite() { p.value.clamp(0.02, 40.0) } else { 1.0 };
        Ok(json!({"zoom": s.view.zoom}))
    });
    r.add(m("view.grid", "Grid", "Cuadrícula", "View", "Show").ro(), |s, p: Toggle| flag(s, p, |s| &mut s.view.grid));
    r.add(m("view.snap", "Snap", "Ajustar", "View", "Visual Aids").ro(), |s, p: Toggle| flag(s, p, |s| &mut s.view.snap));
    r.add(m("view.guides", "Guides", "Guías", "View", "Show").ro(), |s, p: Toggle| flag(s, p, |s| &mut s.view.guides));
    r.add(m("view.rulers", "Rulers", "Reglas", "View", "Show").ro(), |s, p: Toggle| flag(s, p, |s| &mut s.view.rulers));
    r.add(m("view.connectionPoints", "Connection Points", "Puntos de conexión", "View", "Visual Aids").ro(), |s, p: Toggle| {
        flag(s, p, |s| &mut s.view.connection_points)
    });
    r.add(m("view.pageBreaks", "Page Breaks", "Saltos de página", "View", "Show").ro(), |s, p: Toggle| flag(s, p, |s| &mut s.view.page_breaks));
    r.add(m("view.dynamicGrid", "Dynamic Grid", "Cuadrícula dinámica", "View", "Visual Aids").ro(), |s, p: Toggle| {
        flag(s, p, |s| &mut s.view.dynamic_grid)
    });
    r.add(m("view.autoConnect", "AutoConnect", "Autoconexión", "View", "Visual Aids").ro(), |s, p: Toggle| flag(s, p, |s| &mut s.view.auto_connect));
    r.add(m("view.glue", "Glue", "Pegar", "View", "Visual Aids").ro(), |s, p: Toggle| flag(s, p, |s| &mut s.view.glue_to_shapes));
    r.add(m("view.lineJumps", "Line Jumps", "Saltos de línea", "Design", "Layout").ro(), |s, p: Toggle| flag(s, p, |s| &mut s.view.line_jumps));
    r.add(m("view.dynamicLayout", "Dynamic layout", "Diseño dinámico", "Design", "Layout").ro(), |s, p: Toggle| {
        flag(s, p, |s| &mut s.view.dynamic_layout)
    });
    r.add(m("view.language", "Language", "Idioma", "View", "").ro(), |s, p: LangParams| {
        s.view.language = if p.language.starts_with("en") { "en".into() } else { "es".into() };
        Ok(json!({"language": s.view.language}))
    });
}
