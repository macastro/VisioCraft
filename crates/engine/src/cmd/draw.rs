//! Drawing by hand: rectangles, ellipses, lines, arcs and freeform outlines from points; the
//! glow effect; charts made of shapes; CAD drawings (DXF) and files as objects.

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use visiocraft_doc::kurbo::{Affine, BezPath, PathEl, Point, Rect, Shape as _};
use visiocraft_doc::{Cell, GeomSection, RowKind, Shape, ShapeId, ShapeKind, geom_cell, names};

use super::shape::{AddParams, add_master};
use super::{NoParams, ok};
use crate::registry::{Registry, m};
use crate::{CmdError, Op, Session, fail};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DrawParams {
    /// `rectangle`, `ellipse`, `line`, `arc` or `freeform`.
    pub kind: String,
    /// Points `[x, y]` in page inches: two opposite corners, two ends, or the whole outline.
    pub points: Vec<Vec<f64>>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GlowParams {
    #[serde(default)]
    pub ids: Option<Vec<u64>>,
    /// Width in points (0 removes the glow; a new one is 8).
    #[serde(default)]
    pub size: Option<f64>,
    #[serde(default)]
    pub color: Option<String>,
    /// 0–1.
    #[serde(default)]
    pub transparency: Option<f64>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChartParams {
    /// `column` (default), `bar`, `line` or `pie`.
    #[serde(default)]
    pub kind: Option<String>,
    /// CSV with a heading row: names in the first column, numbers in the second.
    #[serde(default)]
    pub csv: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub x: Option<f64>,
    #[serde(default)]
    pub y: Option<f64>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CadParams {
    /// A DXF file (native) …
    #[serde(default)]
    pub path: Option<String>,
    /// … or its text.
    #[serde(default)]
    pub dxf: Option<String>,
    /// Width on the page in inches (default: real size if it fits, else the page's).
    #[serde(default)]
    pub width: Option<f64>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ObjectParams {
    /// The file the object opens.
    pub path: String,
}

/// Adds a shape with its own outline from paths in page coordinates; the flag marks the ones
/// that are never filled.
pub fn add_path(s: &mut Session, paths: &[(BezPath, bool)], name: &str) -> Result<ShapeId, CmdError> {
    let bounds = paths.iter().filter(|p| !p.0.is_empty()).map(|p| p.0.bounding_box()).reduce(|a, b| a.union(b));
    let Some(b) = bounds.filter(|b| b.is_finite() && b.width().max(b.height()) > 1e-6 && b.x0.abs().max(b.y0.abs()) < 1e6) else {
        return Err(CmdError::Params("the outline needs two or more different points".into()));
    };
    let (w, h) = (b.width().max(0.001), b.height().max(0.001));
    let rel = |p: Point| (((p.x - b.x0) / w), ((p.y - b.y0) / h));
    let id = ShapeId(s.doc.next_id);
    s.apply(Op::SetNextId { next: id.0 + 1 })?;
    let mut sh = Shape::new(id, ShapeKind::Shape);
    sh.name = format!("{name}.{}", id.0);
    for (n, v) in [(names::PIN_X, b.x0 + w / 2.0), (names::PIN_Y, b.y0 + h / 2.0), (names::WIDTH, w), (names::HEIGHT, h)] {
        sh.set(n, v);
    }
    let mut sections = Vec::new();
    for (path, no_fill) in paths.iter().take(64) {
        let mut sec = GeomSection { rows: Vec::new(), no_fill: *no_fill, no_line: false, shade: 0 };
        let n = sections.len() + 1;
        let (mut start, mut at) = (Point::ZERO, Point::ZERO);
        for el in path.elements().iter().take(4096) {
            let (kind, pts) = match *el {
                PathEl::MoveTo(p) => {
                    start = p;
                    (RowKind::RelMoveTo, vec![p])
                }
                PathEl::LineTo(p) => (RowKind::RelLineTo, vec![p]),
                PathEl::QuadTo(c, p) => (RowKind::RelCubBezTo, vec![p, at + (c - at) * (2.0 / 3.0), p + (c - p) * (2.0 / 3.0)]),
                PathEl::CurveTo(c1, c2, p) => (RowKind::RelCubBezTo, vec![p, c1, c2]),
                PathEl::ClosePath => (RowKind::RelLineTo, vec![start]),
            };
            sec.rows.push(kind);
            let values = pts.iter().flat_map(|p| <[f64; 2]>::from(rel(*p)));
            for (name, v) in kind.params().iter().zip(values) {
                sh.set(&geom_cell(n, name, sec.rows.len()), v);
            }
            at = pts.first().copied().unwrap_or(at);
        }
        sections.push(sec);
    }
    if paths.iter().all(|p| p.1) {
        sh.set(names::FILL_PATTERN, 0.0);
    }
    sh.geometry = Some(sections);
    for (i, (x, y)) in [(0.5, 1.0), (1.0, 0.5), (0.5, 0.0), (0.0, 0.5)].iter().enumerate() {
        sh.cells.insert(format!("Connections.X{}", i + 1), Cell::formula(format!("Width*{x}")));
        sh.cells.insert(format!("Connections.Y{}", i + 1), Cell::formula(format!("Height*{y}")));
    }
    sh.connections = Some(4);
    s.apply(Op::AddShape { page: s.page, shape: Box::new(sh) })?;
    Ok(id)
}

/// A master placed in a rectangle.
pub fn place(s: &mut Session, master: &str, r: Rect, text: &str) -> Result<ShapeId, CmdError> {
    let c = r.center();
    let p = AddParams {
        master: master.into(),
        x: Some(c.x),
        y: Some(c.y),
        width: Some(r.width()),
        height: Some(r.height()),
        text: Some(text.to_string()),
        container: None,
        select: Some(false),
    };
    add_master(s, &p)
}

/// Text on its own, `pt` points tall.
pub fn label(s: &mut Session, r: Rect, text: &str, pt: f64) -> Result<ShapeId, CmdError> {
    let id = place(s, "basic.text", r, text)?;
    s.set_cell(id, names::CHAR_SIZE, Cell::value(pt / 72.0))?;
    s.set_cell(id, names::LEFT_MARGIN, Cell::value(0.02))?;
    Ok(id)
}

/// Groups shapes and selects the group.
pub fn grouped(s: &mut Session, ids: &[ShapeId]) -> Result<ShapeId, CmdError> {
    if let [one] = ids {
        s.selection = vec![*one];
        return Ok(*one);
    }
    s.finish_public()?;
    s.selection = ids.to_vec();
    s.run("arrange.group", &json!({"ids": ids.iter().map(|i| i.0).collect::<Vec<_>>()}))?;
    s.selection.first().copied().ok_or_else(|| CmdError::Failed("no shape".into()))
}

/// Points nearer than `tol` to the line between their neighbours are dropped (Douglas–Peucker).
fn simplify(pts: &[Point], tol: f64) -> Vec<Point> {
    let n = pts.len();
    if n < 3 {
        return pts.to_vec();
    }
    let mut keep = vec![false; n];
    keep[0] = true;
    keep[n - 1] = true;
    let mut todo = vec![(0, n - 1)];
    while let Some((a, b)) = todo.pop() {
        let (p, q) = (pts[a], pts[b]);
        let d = q - p;
        let len = d.hypot();
        let far = (a + 1..b)
            .map(|i| {
                let v = pts[i] - p;
                (i, if len < 1e-9 { v.hypot() } else { (d.x * v.y - d.y * v.x).abs() / len })
            })
            .max_by(|x, y| x.1.total_cmp(&y.1));
        if let Some((i, dist)) = far
            && dist > tol
        {
            keep[i] = true;
            todo.push((a, i));
            todo.push((i, b));
        }
    }
    pts.iter().zip(keep).filter(|x| x.1).map(|x| *x.0).collect()
}

/// A smooth curve through the points.
fn smooth(pts: &[Point], closed: bool) -> BezPath {
    let mut path = BezPath::new();
    let n = pts.len() as isize;
    let at = |i: isize| {
        let i = if closed { i.rem_euclid(n) } else { i.clamp(0, n - 1) };
        pts.get(i as usize).copied().unwrap_or(Point::ZERO)
    };
    path.move_to(at(0));
    for i in 0..if closed { n } else { n - 1 } {
        let (a, b, c, d) = (at(i - 1), at(i), at(i + 1), at(i + 2));
        path.curve_to(b + (c - a) / 6.0, c - (d - b) / 6.0, c);
    }
    path
}

fn draw(s: &mut Session, p: &DrawParams) -> Result<ShapeId, CmdError> {
    let pts: Vec<Point> = p
        .points
        .iter()
        .take(20_000)
        .filter_map(|q| match q.as_slice() {
            [x, y, ..] if x.is_finite() && y.is_finite() && x.abs() < 1e5 && y.abs() < 1e5 => Some(Point::new(*x, *y)),
            _ => None,
        })
        .collect();
    let (Some(a), Some(b)) = (pts.first().copied(), pts.last().copied()) else {
        return Err(CmdError::Params("the outline needs two or more different points".into()));
    };
    let r = Rect::from_points(a, b);
    let id = match p.kind.as_str() {
        "rectangle" | "ellipse" if r.width() > 0.01 && r.height() > 0.01 => place(s, &format!("basic.{}", p.kind), r, "")?,
        "line" if (b - a).hypot() > 0.01 => {
            let id = place(s, "basic.line", Rect::from_center_size(r.center(), (1.0, 0.0)), "")?;
            s.set_nums(id, &[(names::BEGIN_X, a.x), (names::BEGIN_Y, a.y), (names::END_X, b.x), (names::END_Y, b.y)])?;
            id
        }
        "arc" => {
            // A quarter of an ellipse that leaves the first point going up or down.
            let k = 0.552_284_75;
            let mut path = BezPath::new();
            path.move_to(a);
            let d = b - a;
            if d.x.abs().min(d.y.abs()) < 0.05 * d.hypot() {
                // Level or upright, that quarter would be a straight line: a bow to one side.
                let up = visiocraft_doc::kurbo::Vec2::new(-d.y, d.x) * if d.x < 0.0 { -0.35 } else { 0.35 };
                path.curve_to(a + d * 0.2 + up, a + d * 0.8 + up, b);
            } else {
                path.curve_to(Point::new(a.x, a.y + d.y * k), Point::new(b.x - d.x * k, b.y), b);
            }
            add_path(s, &[(path, true)], "Arco")?
        }
        "freeform" => {
            let size = pts.iter().fold(Rect::from_points(a, b), |r, p| r.union_pt(*p));
            let closed = pts.len() > 4 && (a - b).hypot() < 0.15 * size.width().max(size.height()).max(0.2);
            let mut line = simplify(&pts, 0.015);
            if closed && line.len() > 3 {
                line.pop();
            }
            let path = if line.len() > 2 { smooth(&line, closed) } else { BezPath::from_vec(vec![PathEl::MoveTo(a), PathEl::LineTo(b)]) };
            add_path(s, &[(path, !closed)], "Forma")?
        }
        "rectangle" | "ellipse" | "line" => return Err(CmdError::Params("the outline needs two or more different points".into())),
        other => return Err(CmdError::Params(format!("kind must be rectangle, ellipse, line, arc or freeform, not `{other}`"))),
    };
    super::format::themed(s, id)?;
    s.selection = vec![id];
    Ok(id)
}

const SAMPLE: &str = "categoría,valor\nNorte,12\nSur,19\nEste,8\nOeste,15";

/// Names and values of a chart from its CSV.
fn chart_rows(csv: &str) -> Result<(String, Vec<(String, f64)>), CmdError> {
    let src = visiocraft_formats::data::read_csv("grafico", csv)?;
    let number = |v: &str| v.trim().replace(',', ".").parse::<f64>().ok().filter(|x| x.is_finite() && x.abs() < 1e15);
    let rows: Vec<(String, f64)> =
        src.rows.iter().filter_map(|r| Some((r.first()?.chars().take(40).collect(), number(r.get(1)?)?))).take(60).collect();
    if rows.is_empty() {
        return Err(CmdError::Params("a chart needs a column of names and one of numbers".into()));
    }
    Ok((src.columns.get(1).map(|c| c.0.clone()).unwrap_or_default(), rows))
}

fn paint_with(s: &mut Session, id: ShapeId, i: usize) -> Result<(), CmdError> {
    let accent = &s.doc.theme.accent;
    let c = accent.get(i % accent.len().max(1)).cloned().unwrap_or_else(|| s.doc.theme.line.clone());
    s.set_cell(id, names::FILL_FOREGND, Cell::value(c.as_str()))?;
    s.set_cell(id, names::LINE_COLOR, Cell::value("#FFFFFF"))
}

fn shown(v: f64) -> String {
    let t = format!("{v:.2}");
    if t.contains('.') { t.trim_end_matches('0').trim_end_matches('.').to_string() } else { t }
}

fn chart(s: &mut Session, p: &ChartParams) -> Result<ShapeId, CmdError> {
    let kind = p.kind.as_deref().unwrap_or("column");
    if !matches!(kind, "column" | "bar" | "line" | "pie") {
        return Err(CmdError::Params(format!("kind must be column, bar, line or pie, not `{kind}`")));
    }
    let (series, rows) = chart_rows(p.csv.as_deref().unwrap_or(SAMPLE))?;
    let fin = |v: Option<f64>, d: f64| v.filter(|x| x.is_finite() && x.abs() < 1e5).unwrap_or(d);
    let page = s.page().map(|p| (p.width / 2.0, p.height / 2.0)).unwrap_or((4.0, 4.0));
    let (cx, cy) = (fin(p.x, page.0), fin(p.y, page.1));
    let (w, h) = (4.4_f64, 2.8_f64);
    let area = Rect::from_center_size((cx, cy), (w, h));
    let title: String = p.title.clone().unwrap_or(series).chars().take(80).collect();
    let mut ids = Vec::new();
    if !title.trim().is_empty() {
        ids.push(label(s, Rect::new(area.x0, area.y1 + 0.05, area.x1, area.y1 + 0.35), &title, 13.0)?);
    }
    if kind == "pie" {
        ids.extend(pie(s, area, &rows)?);
        return grouped(s, &ids);
    }
    let top = rows.iter().map(|r| r.1).fold(0.0, f64::max);
    let low = rows.iter().map(|r| r.1).fold(0.0, f64::min);
    let span = (top - low).max(1e-9);
    let n = rows.len() as f64;
    let mut axes = BezPath::new();
    axes.move_to(Point::new(area.x0, area.y1));
    axes.line_to(Point::new(area.x0, area.y0));
    axes.line_to(Point::new(area.x1, area.y0));
    ids.push(add_path(s, &[(axes, true)], "Ejes")?);
    let mut line = BezPath::new();
    for (i, (name, v)) in rows.iter().enumerate() {
        let at = i as f64;
        let len = |v: f64, room: f64| (v - low) / span * room;
        if kind == "bar" {
            let step = h / n;
            let y = area.y1 - step * (at + 0.5);
            let zero = area.x0 + len(0.0, w * 0.88);
            let end = area.x0 + len(*v, w * 0.88);
            let r = Rect::from_points((zero, y - step * 0.32), (end, y + step * 0.32));
            ids.push(bar(s, r, 0)?);
            ids.push(label(s, Rect::new(area.x0 - 1.05, y - 0.12, area.x0 - 0.05, y + 0.12), name, 9.0)?);
            ids.push(label(s, Rect::from_center_size((r.x1 + 0.3, y), (0.5, 0.22)), &shown(*v), 9.0)?);
            continue;
        }
        let step = w / n;
        let x = area.x0 + step * (at + 0.5);
        let y = area.y0 + len(*v, h * 0.88);
        if kind == "column" {
            let zero = area.y0 + len(0.0, h * 0.88);
            ids.push(bar(s, Rect::from_points((x - step * 0.32, zero), (x + step * 0.32, y)), 0)?);
        } else if i == 0 {
            line.move_to(Point::new(x, y));
        } else {
            line.line_to(Point::new(x, y));
        }
        ids.push(label(s, Rect::from_center_size((x, area.y0 - 0.15), (step.max(0.4), 0.22)), name, 9.0)?);
        ids.push(label(s, Rect::from_center_size((x, y + 0.13), (0.7, 0.2)), &shown(*v), 9.0)?);
    }
    if kind == "line" && rows.len() > 1 {
        let id = add_path(s, &[(line.clone(), true)], "Serie")?;
        s.set_cell(id, names::LINE_WEIGHT, Cell::value(2.25 / 72.0))?;
        ids.push(id);
        for el in line.elements() {
            if let PathEl::MoveTo(p) | PathEl::LineTo(p) = el {
                let dot = place(s, "basic.circle", Rect::from_center_size(*p, (0.1, 0.1)), "")?;
                paint_with(s, dot, 0)?;
                ids.push(dot);
            }
        }
    }
    grouped(s, &ids)
}

fn bar(s: &mut Session, r: Rect, color: usize) -> Result<ShapeId, CmdError> {
    let r = Rect::from_center_size(r.center(), (r.width().max(0.01), r.height().max(0.01)));
    let id = place(s, "basic.rectangle", r, "")?;
    paint_with(s, id, color)?;
    Ok(id)
}

fn pie(s: &mut Session, area: Rect, rows: &[(String, f64)]) -> Result<Vec<ShapeId>, CmdError> {
    use visiocraft_doc::kurbo::CircleSegment;
    let total: f64 = rows.iter().map(|r| r.1.max(0.0)).sum();
    if total <= 0.0 {
        return Err(CmdError::Params("a chart needs a column of names and one of numbers".into()));
    }
    let r = area.height() / 2.0;
    let c = Point::new(area.x0 + r, area.center().y);
    let mut at = std::f64::consts::FRAC_PI_2;
    let mut ids = Vec::new();
    for (i, (name, v)) in rows.iter().enumerate().filter(|x| x.1.1 > 0.0) {
        let sweep = -v / total * std::f64::consts::TAU;
        let path = if sweep.abs() > std::f64::consts::TAU - 1e-3 {
            visiocraft_doc::kurbo::Circle::new(c, r).to_path(1e-3)
        } else {
            CircleSegment::new(c, r, 0.0, at, sweep).to_path(1e-3)
        };
        let id = add_path(s, &[(path, false)], "Sector")?;
        paint_with(s, id, i)?;
        ids.push(id);
        at += sweep;
        let y = area.y1 - 0.15 - i as f64 * 0.26;
        let key = place(s, "basic.square", Rect::from_center_size((area.x0 + 2.0 * r + 0.3, y), (0.14, 0.14)), "")?;
        paint_with(s, key, i)?;
        ids.push(key);
        let text = format!("{name}: {} ({:.0} %)", shown(*v), v / total * 100.0);
        let id = label(s, Rect::new(area.x0 + 2.0 * r + 0.42, y - 0.11, area.x0 + 2.0 * r + 2.4, y + 0.11), &text, 9.0)?;
        s.set_cell(id, names::PARA_HORZ_ALIGN, Cell::value(0.0))?;
        ids.push(id);
    }
    Ok(ids)
}

fn cad(s: &mut Session, p: &CadParams) -> Result<Value, CmdError> {
    let text = match (&p.path, &p.dxf) {
        (Some(path), _) => String::from_utf8_lossy(&crate::cmd::file::read_file(path)?).into_owned(),
        (None, Some(t)) => t.clone(),
        _ => return Err(CmdError::Params("give `path` or `dxf`".into())),
    };
    let d = visiocraft_formats::dxf::read(&text)?;
    let Some(b) = d.bounds() else { return fail("the CAD drawing has nothing that can be drawn") };
    let page = s.page().map(|p| (p.width, p.height)).unwrap_or((11.0, 8.5));
    let real = d.inches_per_unit;
    let fit = ((page.0 - 1.0).max(1.0) / b.width().max(1e-9)).min((page.1 - 1.0).max(1.0) / b.height().max(1e-9));
    let k = match p.width.filter(|w| w.is_finite() && *w > 0.01 && *w < 1e4) {
        Some(w) => w / b.width().max(b.height()).max(1e-9),
        None if real * b.width() <= page.0 && real * b.height() <= page.1 && real * b.width().max(b.height()) > 0.5 => real,
        None => fit,
    };
    let c = b.center();
    let t = Affine::translate((page.0 / 2.0, page.1 / 2.0)) * Affine::scale(k) * Affine::translate((-c.x, -c.y));
    // Many lines per section, within what a shape holds.
    let mut sections: Vec<(BezPath, bool)> = vec![(BezPath::new(), true)];
    let mut left_out = 0usize;
    for path in &d.paths {
        let n = path.elements().len();
        if sections.last().is_some_and(|x| x.0.elements().len() + n > 4000) {
            if sections.len() >= 64 {
                left_out += 1;
                continue;
            }
            sections.push((BezPath::new(), true));
        }
        if let Some(last) = sections.last_mut() {
            last.0.extend((t * path.clone()).elements().iter().copied());
        }
    }
    let mut ids = Vec::new();
    if !d.paths.is_empty() {
        let id = add_path(s, &sections, "CAD")?;
        s.set_cell(id, names::LINE_COLOR, Cell::value("#1B1F24"))?;
        ids.push(id);
    }
    for (at, height, text) in d.texts.iter().take(500) {
        let pt = (height * k * 72.0 / 0.7).clamp(1.0, 400.0);
        let at = t * *at;
        let wide = (visiocraft_text::measure(text, pt / 72.0) + 0.1).max(0.1);
        let id = label(s, Rect::new(at.x, at.y - 0.02, at.x + wide, at.y + pt / 72.0 * 1.2), text, pt)?;
        s.set_cell(id, names::PARA_HORZ_ALIGN, Cell::value(0.0))?;
        ids.push(id);
    }
    let id = grouped(s, &ids)?;
    Ok(json!({"id": id.0, "lines": d.paths.len(), "texts": d.texts.len(), "leftOut": left_out, "scale": k / real}))
}

pub fn register(r: &mut Registry) {
    for (id, label, es) in [
        ("tool.rectangle", "Rectangle", "Rectángulo"),
        ("tool.ellipse", "Ellipse", "Elipse"),
        ("tool.line", "Line", "Línea"),
        ("tool.arc", "Arc", "Arco"),
        ("tool.freeform", "Freeform", "Forma libre"),
        ("tool.connectionPoint", "Connection Point", "Punto de conexión"),
        ("tool.textBlock", "Text Block", "Bloque de texto"),
    ] {
        let name = id.trim_start_matches("tool.");
        r.add(m(id, label, es, "Home", "Tools").ro(), move |s, _: NoParams| {
            s.view.tool = name.to_string();
            Ok(json!({"tool": name}))
        });
    }
    r.add(
        m("shape.draw", "Draw a shape", "Dibujar una forma", "Home", "Tools")
            .doc("Adds a rectangle, ellipse, line, arc or freeform outline from points."),
        |s, p: DrawParams| Ok(json!({"id": draw(s, &p)?.0})),
    );
    r.add(m("format.glow", "Glow", "Resplandor", "Home", "Shape Styles"), |s, p: GlowParams| {
        use super::effects::{Sheet, within};
        let given = p.size.map(|v| within(v, 0.0, 100.0)).transpose()?;
        for id in s.targets(&p.ids) {
            let now = s.num(id, "GlowSize").max(s.num(id, "User.GlowSize")) * 72.0;
            let size = given.unwrap_or(if now > 0.0 { now } else { 8.0 });
            let mut c = Sheet::default();
            let fresh = s.num(id, "GlowSize") <= 0.0;
            // The cells older drawings used.
            c.clear(&["User.GlowSize", "User.GlowColor"]);
            if size > 0.0 {
                c.points("GlowSize", Some(size), 100.0)?;
                c.color("GlowColor", &p.color.clone().or(fresh.then(|| "#4A90D9".into())))?;
                c.num("GlowColorTrans", p.transparency.or(fresh.then_some(0.4)), 1.0, 0.0, 1.0)?;
            } else {
                c.clear(&["GlowSize", "GlowColor", "GlowColorTrans"]);
            }
            c.write(s, &[id])?;
        }
        ok()
    });
    r.add(
        m("insert.chart", "Chart", "Gráfico", "Insert", "Illustrations")
            .doc("Draws a column, bar, line or pie chart from CSV as editable shapes (without data: a sample)."),
        |s, p: ChartParams| Ok(json!({"id": chart(s, &p)?.0})),
    );
    r.add(
        m("insert.cad", "CAD Drawing", "Dibujo de CAD", "Insert", "Illustrations")
            .doc("Inserts a DXF drawing: lines, polylines, arcs, circles, ellipses, splines, blocks and texts."),
        |s, p: CadParams| cad(s, &p),
    );
    r.add(
        m("insert.object", "Object", "Objeto", "Insert", "Text").doc("Adds a file as an object: its name on a document shape, linked to the file."),
        |s, p: ObjectParams| {
            let path = p.path.trim();
            let name: String = path.rsplit(['/', '\\']).next().unwrap_or("").chars().take(120).collect();
            if name.is_empty() || path.len() > 4096 {
                return Err(CmdError::Params("give the path of a file".into()));
            }
            let at = s.page().map(|p| (p.width / 2.0, p.height / 2.0)).unwrap_or((4.0, 4.0));
            let id = place(s, "flow.document", Rect::from_center_size(at, (1.5, 0.95)), &name)?;
            s.finish_public()?;
            s.run("shape.setLink", &json!({"id": id.0, "target": path}))?;
            s.selection = vec![id];
            Ok(json!({"id": id.0}))
        },
    );
}
