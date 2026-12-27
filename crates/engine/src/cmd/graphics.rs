//! Data graphics as a whole (style, position, spacing, legend), page backgrounds and pages that
//! grow with the drawing.

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use visiocraft_doc::kurbo::{Point, Rect};
use visiocraft_doc::{Cell, DataRule, Page, ShapeId, fields, mix, names, shape_bounds};

use super::draw::{add_path, grouped, label, place};
use super::{NoParams, Toggle, ok};
use crate::registry::{Registry, m};
use crate::{CmdError, DocPart, Op, Session, fail};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StyleParams {
    /// `text`, `bar`, `icon`, `color`, `combo` or `none`.
    pub style: String,
    /// Default: the last source imported.
    #[serde(default)]
    pub source: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PositionParams {
    /// `inside` (default), `right`, `left`, `above` or `below`.
    pub position: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct IndexParams {
    pub index: usize,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LegendParams {
    /// `vertical` (default) or `horizontal`.
    #[serde(default)]
    pub orientation: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BackgroundStyle {
    /// `solid`, `bands`, `corner`, `waves`, `frame`, `lines` or `none`.
    pub style: String,
}

/// Page backgrounds, with their English and Spanish names.
pub const BACKGROUNDS: &[(&str, &str, &str)] = &[
    ("solid", "Solid", "Liso"),
    ("bands", "Bands", "Franjas"),
    ("corner", "Corners", "Esquinas"),
    ("waves", "Waves", "Ondas"),
    ("frame", "Frame", "Marco"),
    ("lines", "Lines", "Renglones"),
];

fn set_rules(s: &mut Session, rules: Vec<DataRule>) -> Result<Value, CmdError> {
    s.apply(Op::SetDoc { part: DocPart::DataRules, value: serde_json::to_value(rules).unwrap_or_default() })?;
    Ok(json!({"applied": super::data::apply_rules(s)?}))
}

fn number(v: &str) -> Option<f64> {
    v.trim().replace(',', ".").parse::<f64>().ok().filter(|x| x.is_finite())
}

fn graphic_style(s: &mut Session, p: &StyleParams) -> Result<Value, CmdError> {
    let mut rules = s.doc.data_rules.clone();
    if p.style == "none" {
        return set_rules(s, vec![]);
    }
    if !matches!(p.style.as_str(), "text" | "bar" | "icon" | "color" | "combo") {
        return Err(CmdError::Params(format!("style must be text, bar, icon, color, combo or none, not `{}`", p.style)));
    }
    let src = match &p.source {
        Some(n) => s.doc.source(n).cloned().ok_or_else(|| CmdError::Failed(format!("no data source `{n}`")))?,
        None => s.doc.data.last().cloned().ok_or_else(|| CmdError::Failed("import data first".into()))?,
    };
    rules.retain(|r| !r.source.eq_ignore_ascii_case(&src.name));
    let values = |c: usize| -> Vec<f64> { src.rows.iter().filter_map(|r| number(r.get(c)?)).collect() };
    let rule = |c: &str, kind: &str, op: &str, value: String, arg: &str| DataRule {
        source: src.name.clone(),
        column: c.to_string(),
        kind: kind.into(),
        op: op.into(),
        value,
        arg: arg.into(),
    };
    let others = || src.columns.iter().enumerate().filter(|(i, _)| *i != src.key);
    // The first column with numbers in most of its rows.
    let numeric = others().map(|(i, c)| (c.0.clone(), values(i))).find(|(_, v)| !v.is_empty() && v.len() * 2 >= src.rows.len());
    if matches!(p.style.as_str(), "text" | "combo") {
        let n = if p.style == "combo" { 2 } else { 3 };
        let skip = numeric.as_ref().filter(|_| p.style == "combo").map(|x| x.0.clone());
        rules.extend(others().filter(|(_, c)| Some(&c.0) != skip.as_ref()).take(n).map(|(_, c)| rule(&c.0, "text", "", String::new(), "")));
    }
    if p.style != "text" {
        let Some((c, v)) = numeric else { return fail("this graphic needs a column of numbers") };
        let (lo, hi) = v.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |a, x| (a.0.min(*x), a.1.max(*x)));
        let show = |x: f64| format!("{}", (x * 100.0).round() / 100.0);
        match p.style.as_str() {
            "icon" => rules.push(rule(&c, "icon", ">=", show(v.iter().sum::<f64>() / v.len() as f64), "")),
            "color" => {
                // Three steps of one colour: the later rule wins.
                let line = s.doc.theme.line.clone();
                let (a, b) = (lo + (hi - lo) / 3.0, lo + (hi - lo) * 2.0 / 3.0);
                rules.push(rule(&c, "color", "", String::new(), &mix(&line, "#FFFFFF", 0.88)));
                rules.push(rule(&c, "color", ">=", show(a), &mix(&line, "#FFFFFF", 0.7)));
                rules.push(rule(&c, "color", ">=", show(b), &mix(&line, "#FFFFFF", 0.5)));
            }
            _ => rules.push(rule(&c, "bar", "", String::new(), &show(hi.max(1e-6)))),
        }
    }
    set_rules(s, rules)
}

/// Moves shapes with data graphics apart until neither they nor their labels overlap.
fn spacing(s: &mut Session) -> Result<Value, CmdError> {
    let Some(page) = s.page() else { return fail("no page") };
    let mut boxes: Vec<(ShapeId, Rect, Rect)> = page
        .shapes
        .values()
        .filter(|x| x.parent.is_none() && x.data_link.is_some() && !x.kind.is_one_d())
        .take(400)
        .map(|x| {
            let b = shape_bounds(&s.doc, page, x);
            let b = fields::graphic_label_rect(&s.doc, page, x).map_or(b, |l| b.union(l));
            (x.id, b, b)
        })
        .collect();
    let gap = 0.15;
    for _ in 0..200 {
        let mut moved = false;
        for i in 0..boxes.len() {
            for j in i + 1..boxes.len() {
                let (a, b) = (boxes[i].2, boxes[j].2);
                let dx = a.x1.min(b.x1) - a.x0.max(b.x0) + gap;
                let dy = a.y1.min(b.y1) - a.y0.max(b.y0) + gap;
                if dx <= 1e-6 || dy <= 1e-6 {
                    continue;
                }
                moved = true;
                let to = |p: f64, q: f64| if p <= q { -1.0 } else { 1.0 };
                let v = if dx < dy {
                    visiocraft_doc::kurbo::Vec2::new(dx / 2.0 * to(a.center().x, b.center().x), 0.0)
                } else {
                    visiocraft_doc::kurbo::Vec2::new(0.0, dy / 2.0 * to(a.center().y, b.center().y))
                };
                boxes[i].2 = a + v;
                boxes[j].2 = b - v;
            }
        }
        if !moved {
            break;
        }
    }
    let mut n = 0;
    for (id, from, to) in boxes {
        let d = to.origin() - from.origin();
        if d.hypot() > 1e-6 {
            super::shape::move_by(s, &[id], d.x, d.y)?;
            n += 1;
        }
    }
    Ok(json!({"moved": n}))
}

fn legend(s: &mut Session, p: &LegendParams) -> Result<Value, CmdError> {
    let across = p.orientation.as_deref() == Some("horizontal");
    let rules = s.doc.data_rules.clone();
    if rules.is_empty() {
        return fail("there are no data graphics to explain");
    }
    let old: Vec<ShapeId> =
        s.page().map(|pg| pg.shapes.values().filter(|x| x.cells.contains_key("User.vcLegend")).map(|x| x.id).collect()).unwrap_or_default();
    for id in old {
        if s.shape(id).is_some() {
            s.apply(Op::RemoveShape { page: s.page, id })?;
        }
    }
    let (pw, ph) = s.page().map(|p| (p.width, p.height)).unwrap_or((11.0, 8.5));
    let rows = rules.len().min(20);
    let (cell_w, cell_h) = (2.1, 0.26);
    let (w, h) = if across { (cell_w * rows as f64 + 0.2, cell_h + 0.45) } else { (cell_w + 0.2, cell_h * rows as f64 + 0.45) };
    let r = Rect::new(pw - 0.4 - w, ph - 0.4 - h, pw - 0.4, ph - 0.4);
    let back = place(s, "basic.rectangle", r, "")?;
    s.set_cell(back, names::FILL_FOREGND, Cell::value("#FFFFFF"))?;
    let title = if s.view.language == "en" { "Legend" } else { "Leyenda" };
    let head = label(s, Rect::new(r.x0 + 0.05, r.y1 - 0.32, r.x1 - 0.05, r.y1 - 0.04), title, 10.0)?;
    s.set_cell(head, names::CHAR_STYLE, Cell::value(1.0))?;
    let mut ids = vec![back, head];
    for (i, rule) in rules.iter().take(rows).enumerate() {
        let (cx, cy) = if across { (i as f64, 0.0) } else { (0.0, i as f64) };
        let at = Point::new(r.x0 + 0.1 + cx * cell_w, r.y1 - 0.48 - cy * cell_h);
        let mark = Rect::from_center_size((at.x + 0.15, at.y), (0.24, 0.16));
        if rule.kind == "color" {
            let id = place(s, "basic.rectangle", mark, "")?;
            s.set_cell(id, names::FILL_FOREGND, Cell::value(super::format::color(&rule.arg)?.as_str()))?;
            ids.push(id);
        } else {
            let sign = match rule.kind.as_str() {
                "bar" => "██",
                "icon" => "⚑",
                _ => "Aa",
            };
            ids.push(label(s, mark.inflate(0.03, 0.04), sign, 8.0)?);
        }
        let text = format!("{} {} {}", rule.column, rule.op, rule.value);
        let id = label(s, Rect::new(at.x + 0.32, at.y - 0.12, at.x + cell_w, at.y + 0.12), text.trim(), 9.0)?;
        s.set_cell(id, names::PARA_HORZ_ALIGN, Cell::value(0.0))?;
        ids.push(id);
    }
    let id = grouped(s, &ids)?;
    s.set_cell(id, "User.vcLegend", Cell::value(1.0))?;
    Ok(json!({"id": id.0}))
}

/// Draws the motif of a background on the current page.
fn motif(s: &mut Session, style: &str, w: f64, h: f64) -> Result<(), CmdError> {
    use visiocraft_doc::kurbo::BezPath;
    let line = s.doc.theme.line.clone();
    let accent = s.doc.theme.accent.get(1).cloned().unwrap_or_else(|| line.clone());
    let paint = |s: &mut Session, id: ShapeId, c: &str, soft: f64| -> Result<(), CmdError> {
        s.set_cell(id, names::FILL_FOREGND, Cell::value(mix(c, "#FFFFFF", soft).as_str()))?;
        s.set_cell(id, names::FILL_PATTERN, Cell::value(1.0))?;
        s.set_cell(id, names::LINE_PATTERN, Cell::value(0.0))
    };
    let area = |s: &mut Session, r: Rect, c: &str, soft: f64| -> Result<(), CmdError> {
        let id = place(s, "basic.rectangle", r, "")?;
        paint(s, id, c, soft)
    };
    let full = Rect::new(0.0, 0.0, w, h);
    match style {
        "solid" => area(s, full, &line, 0.9)?,
        "bands" => {
            area(s, Rect::new(0.0, h * 0.93, w, h), &line, 0.55)?;
            area(s, Rect::new(0.0, h * 0.91, w, h * 0.925), &accent, 0.4)?;
            area(s, Rect::new(0.0, 0.0, w, h * 0.04), &line, 0.75)?;
        }
        "corner" => {
            let k = w.min(h) * 0.3;
            let tri = |a: (f64, f64), b: (f64, f64), c: (f64, f64)| {
                let mut p = BezPath::new();
                p.move_to(a);
                p.line_to(b);
                p.line_to(c);
                p.close_path();
                p
            };
            for (path, c, soft) in [
                (tri((w, h), (w - k, h), (w, h - k)), &line, 0.6),
                (tri((w, h), (w - k * 0.6, h), (w, h - k * 0.6)), &accent, 0.45),
                (tri((0.0, 0.0), (k, 0.0), (0.0, k)), &line, 0.75),
            ] {
                let id = add_path(s, &[(path, false)], "Fondo")?;
                paint(s, id, c, soft)?;
            }
        }
        "waves" => {
            for (i, (c, soft)) in [(&line, 0.85), (&accent, 0.8), (&line, 0.65)].into_iter().enumerate() {
                let y = h * (0.2 - 0.055 * i as f64);
                let a = h * 0.05;
                let mut p = BezPath::new();
                p.move_to((0.0, 0.0));
                p.line_to((0.0, y));
                p.curve_to((w * 0.3, y + a * 2.0), (w * 0.6, y - a * 2.0), (w, y + a));
                p.line_to((w, 0.0));
                p.close_path();
                let id = add_path(s, &[(p, false)], "Fondo")?;
                paint(s, id, c, soft)?;
            }
        }
        "frame" => {
            for (inset, weight, c) in [(0.2, 3.0, &line), (0.28, 0.75, &accent)] {
                let id = place(s, "basic.rectangle", full.inset(-inset), "")?;
                s.set_cell(id, names::FILL_PATTERN, Cell::value(0.0))?;
                s.set_cell(id, names::LINE_COLOR, Cell::value(mix(c, "#FFFFFF", 0.25).as_str()))?;
                s.set_cell(id, names::LINE_WEIGHT, Cell::value(weight / 72.0))?;
            }
        }
        _ => {
            let mut p = BezPath::new();
            let step = (h / 200.0).max(0.3);
            let mut y = h - step;
            while y > 0.05 {
                p.move_to((0.0, y));
                p.line_to((w, y));
                y -= step;
            }
            let id = add_path(s, &[(p, true)], "Fondo")?;
            s.set_cell(id, names::LINE_COLOR, Cell::value(mix(&line, "#FFFFFF", 0.78).as_str()))?;
        }
    }
    Ok(())
}

pub(crate) fn set_page(s: &mut Session, id: u32, f: impl FnOnce(&mut Page)) -> Result<(), CmdError> {
    let Some(mut p) = s.doc.page(id).cloned() else { return fail(format!("no page {id}")) };
    f(&mut p);
    s.apply(Op::SetPage { page: Box::new(p) })
}

fn background(s: &mut Session, p: &BackgroundStyle) -> Result<Value, CmdError> {
    let here = s.page;
    if p.style == "none" {
        set_page(s, here, |pg| pg.background_page = None)?;
        return ok();
    }
    if !BACKGROUNDS.iter().any(|b| b.0 == p.style) {
        return Err(CmdError::Params(format!("there is no background `{}`", p.style)));
    }
    let Some(page) = s.page() else { return fail("no page") };
    if page.background {
        return fail("choose a page that is not a background");
    }
    let (w, h) = (page.width, page.height);
    // Only a background drawn by this command is drawn over; the person's own ones stay.
    let ours = page.background_page.and_then(|b| s.doc.page(b)).filter(|b| b.shapes.values().all(|x| x.name.starts_with("vcFondo")));
    let shared = |id: u32| s.doc.pages.iter().filter(|x| x.background_page == Some(id)).count() > 1;
    let reuse = ours.filter(|b| !shared(b.id)).map(|b| (b.id, b.z.iter().copied().collect::<Vec<_>>()));
    let back = match reuse {
        Some((id, old)) => {
            for sh in old {
                s.apply(Op::RemoveShape { page: id, id: sh })?;
            }
            set_page(s, id, |pg| (pg.width, pg.height) = (w, h))?;
            id
        }
        None => {
            let v = s.run("page.add", &json!({"background": true}))?;
            v.get("id").and_then(Value::as_u64).unwrap_or(0) as u32
        }
    };
    s.page = back;
    let drawn = motif(s, &p.style, w, h);
    let ids: Vec<ShapeId> = s.page().map(|pg| pg.shapes.keys().copied().collect()).unwrap_or_default();
    for id in ids {
        if let Some(mut sh) = s.shape(id).cloned() {
            sh.name = format!("vcFondo.{}", id.0);
            sh.computed.clear();
            s.apply(Op::SetShape { page: back, shape: Box::new(sh) })?;
        }
    }
    s.page = here;
    drawn?;
    set_page(s, here, |pg| pg.background_page = Some(back))?;
    Ok(json!({"page": back}))
}

/// Grows or shrinks a page that follows its drawing. The drawing moves when sheets are added or
/// removed below or to the left; the move is added to `Session::page_shift`.
pub fn auto_size(s: &mut Session) -> Result<(), CmdError> {
    let Some(page) = s.page() else { return Ok(()) };
    let Some((tw, th)) = page.auto_size.filter(|t| t.0 > 0.5 && t.1 > 0.5) else { return Ok(()) };
    let all = page.shapes.values().filter(|x| x.parent.is_none()).map(|x| shape_bounds(&s.doc, page, x)).filter(|r| r.is_finite());
    let Some(r) = all.reduce(|a, b| a.union(b)) else { return Ok(()) };
    // Touching the edge is not leaving the page.
    let e = 1e-3;
    let cap = |v: f64| v.clamp(-200.0, 200.0);
    let (x0, y0) = (cap(((r.x0 + e) / tw).floor()), cap(((r.y0 + e) / th).floor()));
    let (x1, y1) = (cap(((r.x1 - e) / tw).ceil()).max(x0 + 1.0), cap(((r.y1 - e) / th).ceil()).max(y0 + 1.0));
    let (w, h) = ((x1 - x0) * tw, (y1 - y0) * th);
    let same = (w - page.width).abs() < 1e-6 && (h - page.height).abs() < 1e-6;
    if same && x0 == 0.0 && y0 == 0.0 {
        return Ok(());
    }
    let ids: Vec<ShapeId> = page.z.iter().copied().collect();
    let id = s.page;
    if x0 != 0.0 || y0 != 0.0 {
        super::shape::move_by(s, &ids, -x0 * tw, -y0 * th)?;
        s.page_shift.0 -= x0 * tw;
        s.page_shift.1 -= y0 * th;
    }
    set_page(s, id, |p| (p.width, p.height) = (w, h))
}

pub fn register(r: &mut Registry) {
    r.add(
        m("data.graphicStyle", "Data Graphics", "Gráficos de datos", "Data", "Data Graphics")
            .doc("Shows the linked data as text, bars, flags, colours or text with bars, in one step."),
        |s, p: StyleParams| graphic_style(s, &p),
    );
    r.add(
        m("data.graphicPosition", "Position", "Posición", "Data", "Data Graphics")
            .doc("Where data graphics go: inside, right, left, above or below."),
        |s, p: PositionParams| {
            let v = match p.position.as_str() {
                "inside" => "",
                x @ ("right" | "left" | "above" | "below") => x,
                other => return Err(CmdError::Params(format!("position must be inside, right, left, above or below, not `{other}`"))),
            };
            let mut meta = s.doc.meta.clone();
            meta.graphic_position = v.into();
            s.apply(Op::SetDoc { part: DocPart::Meta, value: serde_json::to_value(meta).unwrap_or_default() })?;
            Ok(json!({"applied": super::data::apply_rules(s)?}))
        },
    );
    r.add(m("data.removeRule", "Remove one data graphic", "Quitar un gráfico de datos", "Data", "Data Graphics"), |s, p: IndexParams| {
        let mut rules = s.doc.data_rules.clone();
        if p.index >= rules.len() {
            return fail("no such rule");
        }
        rules.remove(p.index);
        set_rules(s, rules)
    });
    r.add(
        m("data.autoSpacing", "Automatic Spacing", "Espaciado automático", "Data", "Data Graphics")
            .doc("Moves the linked shapes apart until their data graphics don't overlap."),
        |s, _: NoParams| spacing(s),
    );
    r.add(
        m("data.legend", "Insert Legend", "Insertar leyenda", "Data", "Display Data")
            .doc("Draws what each data graphic means; again, it replaces the earlier legend."),
        |s, p: LegendParams| legend(s, &p),
    );
    r.add(
        m("page.backgroundStyle", "Backgrounds", "Fondos", "Design", "Backgrounds")
            .doc("Puts a background in the theme's colours: solid, bands, corner, waves, frame, lines or none."),
        |s, p: BackgroundStyle| background(s, &p),
    );
    r.add(
        m("page.autoExpand", "Auto Size", "Ajustar automáticamente el tamaño", "Design", "Page Setup")
            .doc("The page grows and shrinks by whole sheets to hold the drawing."),
        |s, p: Toggle| {
            let Some(page) = s.page() else { return fail("no page") };
            let on = p.value.unwrap_or(page.auto_size.is_none());
            let size = (page.width, page.height);
            let id = s.page;
            set_page(s, id, |pg| pg.auto_size = on.then_some(pg.auto_size.unwrap_or(size)))?;
            Ok(json!({"value": on}))
        },
    );
}
