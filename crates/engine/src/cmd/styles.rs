//! Quick styles, and how a shape follows the theme or leaves it.

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use visiocraft_doc::{Cell, ShapeId, ShapeKind, Theme, mix, names};

use super::effects::{Gradient, Sheet, gradient, no_gradient};
use super::format::INK;
use super::{Ids, Toggle, ok};
use crate::registry::{Registry, m};
use crate::{CmdError, Session};

/// The style a shape has, to give it again when the theme changes.
pub const ROW: &str = "User.vcStyleRow";
pub const COLUMN: &str = "User.vcStyleColumn";
/// The shape keeps its colours when the theme changes.
pub(crate) const LOCK: &str = "LockThemeColors";

/// The ways of using a colour, from the lightest to the strongest.
pub const ROWS: u32 = 7;

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct QuickStyleParams {
    #[serde(default)]
    pub ids: Option<Vec<u64>>,
    /// 1–7: the colour, one of the theme's. Alone, a pale fill with a line of the accent.
    #[serde(default)]
    pub accent: Option<u32>,
    /// 1–7: how it is used, from only the text to a strong fill.
    #[serde(default)]
    pub row: Option<u32>,
    /// 0–3: the look of one of the theme's variants instead.
    #[serde(default)]
    pub variant: Option<u32>,
}

/// The luminance of `#RRGGBB`, 0–255.
fn light(c: &str) -> f64 {
    let h = c.trim_start_matches('#');
    let p = |i: usize| h.get(i..i + 2).and_then(|x| u8::from_str_radix(x, 16).ok()).map_or(0.0, f64::from);
    0.3 * p(0) + 0.59 * p(2) + 0.11 * p(4)
}

/// The colour as text on white: one too pale is darkened.
fn legible(c: &str) -> String {
    let l = light(c);
    if l > 130.0 { mix(c, "#000000", (1.0 - 115.0 / l).clamp(0.0, 0.7)) } else { c.to_string() }
}

fn base(theme: &Theme) -> Theme {
    visiocraft_doc::themes().into_iter().find(|t| t.name == theme.name).unwrap_or_else(|| theme.clone())
}

fn plain(sheet: &mut Sheet) {
    no_gradient(sheet, "Fill");
    no_gradient(sheet, "Line");
    sheet.0.push((names::FILL_PATTERN.into(), Some(Cell::value(1.0))));
    sheet.0.push((names::LINE_PATTERN.into(), Some(Cell::value(1.0))));
    sheet.clear(&[ROW, COLUMN]);
}

/// What a style looks like, also for the menu that shows them.
pub struct Look {
    pub fill: String,
    /// The fill fades into this one, downwards.
    pub fill_to: Option<String>,
    pub line: String,
    /// The text's; without one it is white or dark by the fill.
    pub text: Option<String>,
}

/// The look of a style: row 0 holds the variants.
pub fn look(theme: &Theme, row: u32, column: u32) -> Look {
    if row == 0 {
        let v = base(theme).variant(column.min(3));
        return Look { fill: v.fill, fill_to: None, line: v.line, text: Some(v.text) };
    }
    let all = theme.palette();
    let a = all.get(column.clamp(1, 7) as usize - 1).cloned().unwrap_or_else(|| theme.line.clone());
    let white = "#FFFFFF".to_string();
    let toward = |c: &str, t: f64| mix(&a, c, t);
    let dark = toward("#000000", 0.22);
    let own = Some(legible(&a));
    let (fill, fill_to, line, text) = match row {
        1 => (white.clone(), None, toward(&white, 0.8), own),
        2 => (white, None, a.clone(), own),
        3 => (white.clone(), Some(toward(&white, 0.78)), a.clone(), own),
        4 => (toward(&white, 0.7), None, a.clone(), None),
        5 => (a.clone(), None, toward(&white, 0.55), None),
        6 => (dark, None, toward("#000000", 0.45), None),
        _ => (a.clone(), Some(dark.clone()), dark, None),
    };
    Look { fill, fill_to, line, text }
}

fn cells(theme: &Theme, row: u32, column: u32) -> Result<Sheet, CmdError> {
    let l = look(theme, row, column);
    let mut c = Sheet::default();
    plain(&mut c);
    c.0.push((names::FILL_FOREGND.into(), Some(Cell::value(l.fill.as_str()))));
    c.0.push((names::LINE_COLOR.into(), Some(Cell::value(l.line.as_str()))));
    c.0.push((names::CHAR_COLOR.into(), Some(l.text.map_or_else(|| Cell::formula(INK), |t| Cell::value(t.as_str())))));
    if let Some(to) = l.fill_to {
        gradient(&mut c, "Fill", &Gradient { from: l.fill, to, shape: None, angle: Some(270.0) })?;
    }
    c.0.push((ROW.into(), Some(Cell::value(f64::from(row)))));
    c.0.push((COLUMN.into(), Some(Cell::value(f64::from(column)))));
    Ok(c)
}

/// The styled shapes of the page in the colours of the theme there is now.
pub(crate) fn restyle(s: &mut Session) -> Result<(), CmdError> {
    let ids: Vec<ShapeId> =
        s.page().map(|p| p.shapes.values().filter(|x| x.cells.contains_key(ROW) && !locked(s, x.id)).map(|x| x.id).collect()).unwrap_or_default();
    let theme = s.doc.theme.clone();
    for id in ids {
        let at = |s: &Session, n: &str| s.num(id, n).clamp(0.0, 9.0) as u32;
        let (row, column) = (at(s, ROW), at(s, COLUMN));
        cells(&theme, row, column)?.write(s, &[id])?;
    }
    Ok(())
}

pub fn locked(s: &Session, id: ShapeId) -> bool {
    s.shape(id).is_some_and(|x| x.cells.contains_key(LOCK)) && s.num(id, LOCK) > 0.0
}

/// Which part of a shape goes back to its own colour.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Part {
    Fill,
    Line,
    Text,
}

/// "Use default": the colour the shape would have if nobody had chosen one.
pub(crate) fn default_color(s: &mut Session, ids: &[ShapeId], part: Part) -> Result<(), CmdError> {
    let (cell, pattern, kind) = match part {
        Part::Fill => (names::FILL_FOREGND, names::FILL_PATTERN, "Fill"),
        Part::Line => (names::LINE_COLOR, names::LINE_PATTERN, "Line"),
        Part::Text => (names::CHAR_COLOR, "", ""),
    };
    for id in ids {
        let Some(sh) = s.shape(*id) else { continue };
        let from_master = s.doc.master_of(sh).is_some_and(|m| m.shape.cells.contains_key(cell));
        let line = sh.kind.is_one_d();
        let follows = matches!(sh.kind, ShapeKind::Shape | ShapeKind::Container) || (line && part == Part::Line);
        let value = match part {
            _ if from_master || !follows => None,
            Part::Fill => Some(Cell::formula("THEMEVAL(\"fill\")")),
            Part::Line => Some(Cell::formula("THEMEVAL(\"line\")")),
            Part::Text => Some(Cell::formula(INK)),
        };
        let mut c = Sheet(vec![(cell.into(), value)]);
        if part != Part::Text {
            no_gradient(&mut c, kind);
            c.clear(&[pattern]);
        }
        c.clear(&[ROW, COLUMN]);
        c.write(s, &[*id])?;
    }
    Ok(())
}

fn quick(s: &mut Session, p: &QuickStyleParams) -> Result<Value, CmdError> {
    let ids = s.targets(&p.ids);
    let theme = s.doc.theme.clone();
    let (row, column) = match (p.variant, p.accent, p.row) {
        (Some(v), _, _) => (0, v.min(3)),
        (None, Some(a), Some(r)) => (r.clamp(1, ROWS), a.clamp(1, 7)),
        (None, Some(a), None) => {
            // As it was before there were rows: the accents only, by their number.
            let accent = theme.accent.get((a.max(1) - 1) as usize).cloned().unwrap_or_else(|| theme.line.clone());
            let mut c = Sheet::default();
            plain(&mut c);
            c.0.push((names::FILL_FOREGND.into(), Some(Cell::value(super::format::lighten(&accent, 0.78).as_str()))));
            c.0.push((names::LINE_COLOR.into(), Some(Cell::value(accent.as_str()))));
            c.write(s, &ids)?;
            return ok();
        }
        _ => return Err(CmdError::Params("give an accent or a variant".into())),
    };
    for id in ids {
        let mut c = cells(&theme, row, column)?;
        if s.shape(id).is_some_and(|x| x.kind.is_one_d()) {
            // A connector has no inside to paint.
            c.0.retain(|(n, _)| !n.starts_with("Fill"));
        }
        c.write(s, &[id])?;
    }
    ok()
}

pub fn register(r: &mut Registry) {
    r.add(
        m("format.quickStyle", "Quick style", "Estilo rápido", "Home", "Shape Styles")
            .doc("Fill, line and text from the theme's colours, or the look of one of its variants."),
        |s, p: QuickStyleParams| quick(s, &p),
    );
    r.add(
        m("format.allowThemes", "Allow Themes", "Permitir temas", "Home", "Shape Styles")
            .doc("Whether the shapes change with the theme; without it they keep the colours they have."),
        |s, p: Toggle| {
            let ids = s.targets(&None);
            let on = p.value.unwrap_or_else(|| ids.first().is_some_and(|i| locked(s, *i)));
            for id in &ids {
                let mut c = Sheet::default();
                if on {
                    c.clear(&[LOCK]);
                } else {
                    c.0.push((LOCK.into(), Some(Cell::value(1.0))));
                    for n in [names::FILL_FOREGND, names::LINE_COLOR, names::CHAR_COLOR] {
                        let follows =
                            s.shape(*id).and_then(|x| x.cells.get(n)).and_then(|x| x.formula.as_deref()).is_some_and(|f| f.contains("THEMEVAL"));
                        if follows {
                            c.0.push((n.into(), Some(Cell::value(s.value(*id, n)))));
                        }
                    }
                }
                c.write(s, &[*id])?;
            }
            Ok(json!({"value": on}))
        },
    );
    r.add(
        m("format.removeTheme", "Remove Theme", "Quitar tema", "Home", "Shape Styles")
            .doc("Leaves the shapes white with a black line, and they no longer change with the theme."),
        |s, p: Ids| {
            for id in s.targets(&p.ids) {
                let mut c = Sheet::default();
                plain(&mut c);
                let filled = s.shape(id).is_some_and(|x| !x.kind.is_one_d());
                if filled {
                    c.0.push((names::FILL_FOREGND.into(), Some(Cell::value("#FFFFFF"))));
                } else {
                    c.0.retain(|(n, _)| !n.starts_with("Fill"));
                }
                c.0.push((names::LINE_COLOR.into(), Some(Cell::value("#000000"))));
                c.0.push((names::CHAR_COLOR.into(), Some(Cell::value("#000000"))));
                c.write(s, &[id])?;
            }
            ok()
        },
    );
}
