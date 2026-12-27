//! Format: fill, line, text, theme, styles, quick styles.

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;
use visiocraft_doc::{Cell, names};

use super::effects::{Gradient, Sheet, gradient, no_gradient};
use super::ok;
use super::styles::{COLUMN, Part, ROW, default_color, locked, restyle};
use crate::registry::{Registry, m};
use crate::{CmdError, DocPart, Op, Session};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FillParams {
    #[serde(default)]
    pub ids: Option<Vec<u64>>,
    /// `#RRGGBB`, a CSS colour name, `none`, or `default`: the one the shape would have.
    #[serde(default)]
    pub color: Option<String>,
    /// Transparency 0–1.
    #[serde(default)]
    pub transparency: Option<f64>,
    /// 0 none, 1 solid, 2–24 lines, dots and grids.
    #[serde(default)]
    pub pattern: Option<u32>,
    /// The colour behind a pattern.
    #[serde(default)]
    pub background: Option<String>,
    #[serde(default)]
    pub gradient: Option<Gradient>,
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
    /// Transparency 0–1.
    #[serde(default)]
    pub transparency: Option<f64>,
    /// 0 single, 1 double, 2 thick and thin, 3 thin and thick, 4 triple.
    #[serde(default)]
    pub compound: Option<u32>,
    /// How it ends: 0 round, 1 square, 2 extended.
    #[serde(default)]
    pub cap: Option<u32>,
    /// Size of the arrowheads, from 0 (very small) to 6 (colossal).
    #[serde(default)]
    pub begin_size: Option<u32>,
    #[serde(default)]
    pub end_size: Option<u32>,
    #[serde(default)]
    pub gradient: Option<Gradient>,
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
    pub strike: Option<bool>,
    #[serde(default)]
    pub font: Option<String>,
    /// `left`, `center`, `right`, `justify`.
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
pub struct VariantParams {
    pub variant: u32,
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

/// White on a dark fill and dark on a light one or on none, whatever colour comes later. On a
/// pattern, what counts is the colour behind it.
pub(crate) const INK: &str = "IF(IF(FillPattern>1,140-0.3*RED(FillBkgnd)-0.59*GREEN(FillBkgnd)-0.11*BLUE(FillBkgnd),\
FillPattern*(140-0.3*RED(FillForegnd)-0.59*GREEN(FillForegnd)-0.11*BLUE(FillForegnd)))>0,RGB(255,255,255),RGB(27,31,36))";

/// The colours of the document's theme on a shape just added. Only plain shapes: notations with
/// their own colours (BPMN, UML, plans…) keep them. The cells go on the shape and not on its
/// master, so drawings made before keep their look.
pub fn themed(s: &mut Session, id: visiocraft_doc::ShapeId) -> Result<(), CmdError> {
    let Some(sh) = s.shape(id) else { return Ok(()) };
    let own = |n: &str| sh.cells.contains_key(n);
    if sh.kind.is_one_d() || sh.kind == visiocraft_doc::ShapeKind::Container {
        // As when a theme is put on what is already there.
        if own(names::LINE_COLOR) || own(names::FILL_FOREGND) {
            return Ok(());
        }
        return set_strs(s, &[id], &[(names::LINE_COLOR, Cell::formula("THEMEVAL(\"line\")"))]);
    }
    let master = s.doc.master_of(sh);
    let plain = master.is_none_or(|m| matches!(m.stencil.as_str(), "basic" | "arrows" | "decorative" | "math" | "flowchart"));
    let geometry = sh.geometry.as_ref().or(master.and_then(|m| m.shape.geometry.as_ref()));
    let set = |n: &str| sh.cells.contains_key(n) || master.is_some_and(|m| m.shape.cells.contains_key(n));
    let fills = geometry.is_some_and(|v| v.iter().any(|g| !g.no_fill)) && !set(names::FILL_PATTERN) && !set(names::FILL_FOREGND);
    if !plain || sh.kind != visiocraft_doc::ShapeKind::Shape || !fills {
        return Ok(());
    }
    let mut cells = vec![(names::FILL_FOREGND, Cell::formula("THEMEVAL(\"fill\")"))];
    if !set(names::LINE_COLOR) {
        cells.push((names::LINE_COLOR, Cell::formula("THEMEVAL(\"line\")")));
    }
    if !set(names::CHAR_COLOR) {
        cells.push((names::CHAR_COLOR, Cell::formula(INK)));
    }
    set_strs(s, &[id], &cells)
}

/// Puts a theme on the document: shapes that don't set their own colours follow it.
fn apply_theme(s: &mut Session, t: &visiocraft_doc::Theme) -> Result<serde_json::Value, CmdError> {
    s.apply(Op::SetDoc { part: DocPart::Theme, value: serde_json::to_value(t).unwrap_or_default() })?;
    let ids: Vec<_> = s.page().map(|pg| pg.shapes.keys().copied().collect()).unwrap_or_default();
    for id in ids {
        let Some(sh) = s.shape(id).cloned() else { continue };
        if locked(s, id) || sh.cells.contains_key(ROW) {
            continue;
        }
        let own = |n: &str| sh.cells.contains_key(n);
        let follow = |v: &str| Cell::formula(format!("THEMEVAL(\"{v}\")"));
        if sh.kind.is_one_d() {
            if !own(names::LINE_COLOR) {
                s.set_cell(id, names::LINE_COLOR, follow("line"))?;
            }
            continue;
        }
        if !matches!(sh.kind, visiocraft_doc::ShapeKind::Shape | visiocraft_doc::ShapeKind::Container) {
            continue;
        }
        let from_master = |n: &str| s.doc.master_of(&sh).is_some_and(|m| m.shape.cells.contains_key(n));
        let follows = sh.cells.get(names::FILL_FOREGND).is_some_and(|c| c.formula.as_deref() == Some("THEMEVAL(\"fill\")"));
        let free = !own(names::FILL_FOREGND) && !from_master(names::FILL_FOREGND);
        let text = (free || follows) && !own(names::CHAR_COLOR) && !from_master(names::CHAR_COLOR) && s.num(id, names::FILL_PATTERN) > 0.0;
        if free {
            s.set_cell(id, names::FILL_FOREGND, follow("fill"))?;
        }
        if !own(names::FILL_FOREGND) && !own(names::LINE_COLOR) {
            s.set_cell(id, names::LINE_COLOR, follow("line"))?;
        }
        if text {
            // On a dark fill the default ink could not be read.
            s.set_cell(id, names::CHAR_COLOR, follow("text"))?;
        }
    }
    restyle(s)?;
    ok()
}

pub fn register(r: &mut Registry) {
    r.add(m("format.fill", "Fill", "Relleno", "Home", "Shape Styles"), |s, p: FillParams| {
        let ids = s.targets(&p.ids);
        let mut c = Sheet::default();
        if p.color.is_none() && p.transparency.is_none() && p.pattern.is_none() && p.background.is_none() && p.gradient.is_none() {
            return Err(CmdError::Params("give a colour, a gradient, a pattern or a transparency".into()));
        }
        let mut p = p;
        if p.color.as_deref() == Some("default") {
            p.color = None;
            default_color(s, &ids, Part::Fill)?;
        }
        if p.color.is_some() || p.gradient.is_some() || p.pattern.is_some() {
            c.clear(&[ROW, COLUMN]);
        }
        if let Some(col) = &p.color {
            let col = color(col)?;
            if col == "none" {
                c.0.push((names::FILL_PATTERN.into(), Some(Cell::value(0.0))));
            } else {
                c.0.push((names::FILL_FOREGND.into(), Some(Cell::value(col.as_str()))));
                if p.pattern.is_none() {
                    c.0.push((names::FILL_PATTERN.into(), Some(Cell::value(1.0))));
                }
            }
        }
        if p.gradient.is_none() && (p.color.is_some() || p.pattern.is_some()) {
            no_gradient(&mut c, "Fill");
        }
        c.kind(names::FILL_PATTERN, p.pattern, 24);
        c.color("FillBkgnd", &p.background)?;
        if let Some(g) = &p.gradient {
            gradient(&mut c, "Fill", g)?;
            c.0.push((names::FILL_PATTERN.into(), Some(Cell::value(1.0))));
            // The plain colour is what programs without gradients show, and what the ink is read on.
            c.color(names::FILL_FOREGND, &Some(g.from.clone()))?;
        }
        c.num(names::FILL_TRANSPARENCY, p.transparency, 1.0, 0.0, 1.0)?;
        c.write(s, &ids)?;
        // Without a colour behind it, a pattern would lie on black.
        for id in ids.into_iter().filter(|_| p.pattern.is_some_and(|k| k > 1) && p.background.is_none()) {
            if s.shape(id).is_some_and(|x| s.doc.cell(x, "FillBkgnd").is_none()) {
                s.set_cell(id, "FillBkgnd", Cell::value("#FFFFFF"))?;
            }
        }
        ok()
    });
    r.add(m("format.line", "Line", "Línea", "Home", "Shape Styles"), |s, p: LineParams| {
        let ids = s.targets(&p.ids);
        let mut c = Sheet::default();
        let mut p = p;
        if p.color.as_deref() == Some("default") {
            p.color = None;
            default_color(s, &ids, Part::Line)?;
        }
        if p.color.is_some() || p.gradient.is_some() {
            c.clear(&[ROW, COLUMN]);
        }
        let mut show = p.gradient.is_some();
        if let Some(col) = &p.color {
            let col = color(col)?;
            if col == "none" {
                c.0.push((names::LINE_PATTERN.into(), Some(Cell::value(0.0))));
            } else {
                c.0.push((names::LINE_COLOR.into(), Some(Cell::value(col.as_str()))));
                show = true;
            }
            if p.gradient.is_none() {
                no_gradient(&mut c, "Line");
            }
        }
        if let Some(g) = &p.gradient {
            gradient(&mut c, "Line", g)?;
            c.color(names::LINE_COLOR, &Some(g.from.clone()))?;
        }
        c.points(names::LINE_WEIGHT, p.weight, 72.0)?;
        c.kind(names::LINE_PATTERN, p.pattern, 23);
        c.num(names::ROUNDING, p.rounding, 1.0, 0.0, 10.0)?;
        // The shapes that are round by themselves keep their radius in a cell of their own.
        if let Some(v) = p.rounding.filter(|v| v.is_finite()) {
            for id in &ids {
                if s.shape(*id).is_some_and(|x| s.doc.cell(x, "User.r").is_some()) {
                    let v = v.clamp(0.0, 10.0);
                    s.set_cell(*id, "User.r", Cell::formula(format!("MIN({v},MIN(Width,Height)*0.5)")))?;
                }
            }
        }
        c.num("LineColorTrans", p.transparency, 1.0, 0.0, 1.0)?;
        c.kind("CompoundType", p.compound, 4);
        c.kind("LineCap", p.cap, 2);
        c.kind("BeginArrowSize", p.begin_size, 6);
        c.kind("EndArrowSize", p.end_size, 6);
        c.write(s, &ids)?;
        // Colouring a line that is not drawn draws it.
        for id in ids.into_iter().filter(|_| show && p.pattern.is_none()) {
            if s.num(id, names::LINE_PATTERN) <= 0.0 {
                s.set_cell(id, names::LINE_PATTERN, Cell::value(1.0))?;
            }
        }
        ok()
    });
    r.add(m("format.font", "Font", "Fuente", "Home", "Font"), |s, p: FontParams| {
        let ids = s.targets(&p.ids);
        let mut cells = vec![];
        if let Some(sz) = p.size {
            cells.push((names::CHAR_SIZE, Cell::value(if sz.is_finite() { sz.clamp(1.0, 1000.0) / 72.0 } else { 0.15 })));
        }
        if p.color.as_deref() == Some("default") {
            default_color(s, &ids, Part::Text)?;
        } else if let Some(c) = &p.color {
            for n in [ROW, COLUMN] {
                for id in &ids {
                    if s.shape(*id).is_some_and(|x| x.cells.contains_key(n)) {
                        s.apply(Op::SetCells { page: s.page, id: *id, cells: vec![(n.into(), None)] })?;
                    }
                }
            }
            cells.push((names::CHAR_COLOR, Cell::value(color(c)?.as_str())));
        }
        if let Some(f) = &p.font {
            let f: String = f.trim().chars().filter(|c| !c.is_control()).take(80).collect();
            cells.push((names::CHAR_FONT, Cell::value(if f.is_empty() { "Ubuntu" } else { f.as_str() })));
        }
        if let Some(a) = &p.align {
            let v = match a.as_str() {
                "left" => 0.0,
                "center" | "centre" => 1.0,
                "right" => 2.0,
                "justify" => 3.0,
                other => return Err(CmdError::Params(format!("align must be left, center, right or justify, not `{other}`"))),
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
        if let Some(on) = p.strike {
            cells.push(("Char.Strikethru", Cell::value(if on { 1.0 } else { 0.0 })));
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
        apply_theme(s, &t)
    });
    r.add(
        m("design.variant", "Variants", "Variantes", "Design", "Variants")
            .doc("The look of the current theme: 0 as it is, 1 soft, 2 solid, 3 outline."),
        |s, p: VariantParams| {
            let name = s.doc.theme.name.clone();
            let base = visiocraft_doc::themes().into_iter().find(|t| t.name == name).unwrap_or_default();
            apply_theme(s, &base.variant(p.variant.min(3)))
        },
    );
    r.add(m("design.themes", "Themes", "Temas", "Design", "Themes").ro(), |_, _: super::NoParams| {
        Ok(serde_json::to_value(visiocraft_doc::themes()).unwrap_or_default())
    });
}
