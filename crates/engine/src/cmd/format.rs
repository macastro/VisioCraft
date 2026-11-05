//! Format: fill, line, text, theme, styles, quick styles.

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;
use visiocraft_doc::{Cell, names};

use super::ok;
use crate::registry::{Registry, m};
use crate::{CmdError, DocPart, Op, Session};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FillParams {
    #[serde(default)]
    pub ids: Option<Vec<u64>>,
    /// `#RRGGBB`, a CSS colour name, or `none`.
    pub color: String,
    /// Transparency 0–1.
    #[serde(default)]
    pub transparency: Option<f64>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LineParams {
    #[serde(default)]
    pub ids: Option<Vec<u64>>,
    #[serde(default)]
    pub color: Option<String>,
    /// Weight in points.
    #[serde(default)]
    pub weight: Option<f64>,
    /// 0 none, 1 solid, 2 dash, 3 dot, 4 dash-dot.
    #[serde(default)]
    pub pattern: Option<u32>,
    /// Corner rounding (inches).
    #[serde(default)]
    pub rounding: Option<f64>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FontParams {
    #[serde(default)]
    pub ids: Option<Vec<u64>>,
    /// Size in points.
    #[serde(default)]
    pub size: Option<f64>,
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub bold: Option<bool>,
    #[serde(default)]
    pub italic: Option<bool>,
    #[serde(default)]
    pub underline: Option<bool>,
    #[serde(default)]
    pub font: Option<String>,
    /// `left`, `center`, `right`.
    #[serde(default)]
    pub align: Option<String>,
    /// `top`, `middle`, `bottom`.
    #[serde(default)]
    pub valign: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ThemeParams {
    pub name: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct QuickStyleParams {
    #[serde(default)]
    pub ids: Option<Vec<u64>>,
    /// 1–6: the theme accent used for the fill (lighter) and line.
    pub accent: u32,
}

/// Parses a colour into `#RRGGBB` (or `none`).
pub fn color(c: &str) -> Result<String, CmdError> {
    let c = c.trim();
    if c.eq_ignore_ascii_case("none") || c.eq_ignore_ascii_case("transparent") {
        return Ok("none".into());
    }
    let parsed: visiocraft_doc::Color = serde_json::from_value(json!(c)).map_err(|_| CmdError::Params(format!("`{c}` is not a colour")))?;
    Ok(hex(parsed))
}

pub fn hex(c: visiocraft_doc::Color) -> String {
    let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{:02X}{:02X}{:02X}", b(c.r), b(c.g), b(c.b))
}

/// Mixes a colour towards white (`t` = 0..1).
pub fn lighten(c: &str, t: f64) -> String {
    let parsed: Option<visiocraft_doc::Color> = serde_json::from_value(json!(c)).ok();
    match parsed {
        Some(p) => {
            let mix = |v: f32| v + (1.0 - v) * t as f32;
            hex(visiocraft_doc::Color { r: mix(p.r), g: mix(p.g), b: mix(p.b), a: 1.0 })
        }
        None => c.to_string(),
    }
}

fn set_strs(s: &mut Session, ids: &[visiocraft_doc::ShapeId], cells: &[(&str, Cell)]) -> Result<(), CmdError> {
    for id in ids {
        let list = cells.iter().map(|(n, c)| (n.to_string(), Some(c.clone()))).collect();
        s.apply(Op::SetCells { page: s.page, id: *id, cells: list })?;
    }
    Ok(())
}

pub fn register(r: &mut Registry) {
    r.add(m("format.fill", "Fill", "Relleno", "Home", "Shape Styles"), |s, p: FillParams| {
        let ids = s.targets(&p.ids);
        let c = color(&p.color)?;
        let mut cells = vec![];
        if c == "none" {
            cells.push((names::FILL_PATTERN, Cell::value(0.0)));
        } else {
            cells.push((names::FILL_FOREGND, Cell::value(c.as_str())));
            cells.push((names::FILL_PATTERN, Cell::value(1.0)));
        }
        if let Some(t) = p.transparency {
            cells.push((names::FILL_TRANSPARENCY, Cell::value(if t.is_finite() { t.clamp(0.0, 1.0) } else { 0.0 })));
        }
        set_strs(s, &ids, &cells)?;
        ok()
    });
    r.add(m("format.line", "Line", "Línea", "Home", "Shape Styles"), |s, p: LineParams| {
        let ids = s.targets(&p.ids);
        let mut cells = vec![];
        if let Some(c) = &p.color {
            let c = color(c)?;
            if c == "none" {
                cells.push((names::LINE_PATTERN, Cell::value(0.0)));
            } else {
                cells.push((names::LINE_COLOR, Cell::value(c.as_str())));
            }
        }
        if let Some(w) = p.weight {
            cells.push((names::LINE_WEIGHT, Cell::value(if w.is_finite() { w.clamp(0.0, 72.0) / 72.0 } else { 0.01 })));
        }
        if let Some(pt) = p.pattern {
            cells.push((names::LINE_PATTERN, Cell::value(f64::from(pt.min(23)))));
        }
        if let Some(r) = p.rounding {
            cells.push((names::ROUNDING, Cell::value(if r.is_finite() { r.clamp(0.0, 10.0) } else { 0.0 })));
        }
        set_strs(s, &ids, &cells)?;
        ok()
    });
    r.add(m("format.font", "Font", "Fuente", "Home", "Font"), |s, p: FontParams| {
        let ids = s.targets(&p.ids);
        let mut cells = vec![];
        if let Some(sz) = p.size {
            cells.push((names::CHAR_SIZE, Cell::value(if sz.is_finite() { sz.clamp(1.0, 1000.0) / 72.0 } else { 0.15 })));
        }
        if let Some(c) = &p.color {
            cells.push((names::CHAR_COLOR, Cell::value(color(c)?.as_str())));
        }
        if let Some(f) = &p.font {
            cells.push((names::CHAR_FONT, Cell::value(f.as_str())));
        }
        if let Some(a) = &p.align {
            let v = match a.as_str() {
                "left" => 0.0,
                "center" | "centre" => 1.0,
                "right" => 2.0,
                other => return Err(CmdError::Params(format!("align must be left, center or right, not `{other}`"))),
            };
            cells.push((names::PARA_HORZ_ALIGN, Cell::value(v)));
        }
        if let Some(a) = &p.valign {
            let v = match a.as_str() {
                "top" => 0.0,
                "middle" => 1.0,
                "bottom" => 2.0,
                other => return Err(CmdError::Params(format!("valign must be top, middle or bottom, not `{other}`"))),
            };
            cells.push((names::VERTICAL_ALIGN, Cell::value(v)));
        }
        if p.bold.is_some() || p.italic.is_some() || p.underline.is_some() {
            for id in &ids {
                let mut st = s.num(*id, names::CHAR_STYLE) as u32;
                for (flag, bit) in [(p.bold, 1u32), (p.italic, 2), (p.underline, 4)] {
                    match flag {
                        Some(true) => st |= bit,
                        Some(false) => st &= !bit,
                        None => {}
                    }
                }
                s.set_cell(*id, names::CHAR_STYLE, Cell::value(f64::from(st)))?;
            }
        }
        set_strs(s, &ids, &cells)?;
        ok()
    });
    r.add(m("design.theme", "Theme", "Tema", "Design", "Themes"), |s, p: ThemeParams| {
        let t = visiocraft_doc::themes().into_iter().find(|t| t.name.eq_ignore_ascii_case(&p.name)).ok_or_else(|| {
            CmdError::Params(format!(
                "unknown theme; one of: {}",
                visiocraft_doc::themes().iter().map(|t| t.name.clone()).collect::<Vec<_>>().join(", ")
            ))
        })?;
        s.apply(Op::SetDoc { part: DocPart::Theme, value: serde_json::to_value(&t).unwrap_or_default() })?;
        // Theme colours apply to shapes that don't override them.
        let ids: Vec<_> = s.page().map(|pg| pg.shapes.keys().copied().collect()).unwrap_or_default();
        for id in ids {
            let Some(sh) = s.shape(id).cloned() else { continue };
            if sh.kind.is_one_d() {
                if !sh.cells.contains_key(names::LINE_COLOR) {
                    s.set_cell(id, names::LINE_COLOR, Cell::formula("THEMEVAL(\"line\")"))?;
                }
            } else if matches!(sh.kind, visiocraft_doc::ShapeKind::Shape | visiocraft_doc::ShapeKind::Container)
                && !sh.cells.contains_key(names::FILL_FOREGND)
            {
                let master_fill = s.doc.master_of(&sh).and_then(|m| m.shape.cells.get(names::FILL_FOREGND)).is_some();
                if !master_fill {
                    s.set_cell(id, names::FILL_FOREGND, Cell::formula("THEMEVAL(\"fill\")"))?;
                }
                if !sh.cells.contains_key(names::LINE_COLOR) {
                    s.set_cell(id, names::LINE_COLOR, Cell::formula("THEMEVAL(\"line\")"))?;
                }
            }
        }
        ok()
    });
    r.add(m("design.themes", "Themes", "Temas", "Design", "Themes").ro(), |_, _: super::NoParams| {
        Ok(serde_json::to_value(visiocraft_doc::themes()).unwrap_or_default())
    });
    r.add(m("format.quickStyle", "Quick style", "Estilo rápido", "Home", "Shape Styles"), |s, p: QuickStyleParams| {
        let ids = s.targets(&p.ids);
        let accent = s.doc.theme.accent.get((p.accent.max(1) - 1) as usize).cloned().unwrap_or_else(|| s.doc.theme.line.clone());
        let fill = lighten(&accent, 0.78);
        set_strs(
            s,
            &ids,
            &[
                (names::FILL_FOREGND, Cell::value(fill.as_str())),
                (names::LINE_COLOR, Cell::value(accent.as_str())),
                (names::FILL_PATTERN, Cell::value(1.0)),
            ],
        )?;
        ok()
    });
}
