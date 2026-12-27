//! Page → scene.

use crate::effects::{self, Part};
use visiocraft_doc::kurbo::{Affine, BezPath, Point, Rect, Shape as _, Vec2};
use visiocraft_doc::{Document, Page, Shape, ShapeId, ShapeKind, local_sections, names, shape_bounds, transform};

/// An RGBA colour (non-premultiplied, 0–1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paint {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Default for Paint {
    fn default() -> Self {
        Paint::WHITE
    }
}

impl Paint {
    pub const BLACK: Paint = Paint { r: 0.0, g: 0.0, b: 0.0, a: 1.0 };
    pub const WHITE: Paint = Paint { r: 1.0, g: 1.0, b: 1.0, a: 1.0 };
    pub fn hex(&self) -> String {
        let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        format!("#{:02X}{:02X}{:02X}", b(self.r), b(self.g), b(self.b))
    }
    pub fn with_alpha(self, a: f32) -> Paint {
        Paint { a, ..self }
    }
}

/// Parses `#RRGGBB`, CSS names, `rgb()` (via the colour crate); `None` for `none`/garbage.
pub fn parse_color(s: &str) -> Option<Paint> {
    let s = s.trim();
    if s.is_empty() || s.eq_ignore_ascii_case("none") {
        return None;
    }
    let c: visiocraft_color::Color = serde_json::from_value(serde_json::Value::String(s.to_string())).ok()?;
    Some(Paint { r: c.r, g: c.g, b: c.b, a: c.a })
}

/// How a line ends.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Cap {
    /// Cut at its end.
    #[default]
    Flat,
    Round,
    /// Cut half its width further.
    Extended,
}

/// A stroke.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stroke {
    pub paint: Paint,
    /// Width in inches.
    pub width: f64,
    pub dash: Vec<f64>,
    pub cap: Cap,
}

/// One line of text, already positioned: `transform` maps text space (baseline origin, y-up,
/// inches) to the page.
#[derive(Clone, Debug, PartialEq)]
pub struct TextRun {
    pub text: String,
    pub size: f64,
    pub paint: Paint,
    pub transform: Affine,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    /// Font family (empty: the built-in one).
    pub font: String,
}

impl TextRun {
    /// A line in the built-in face, without decoration.
    fn plain(text: String, size: f64, paint: Paint, transform: Affine) -> TextRun {
        TextRun { text, size, paint, transform, bold: false, italic: false, underline: false, strike: false, font: String::new() }
    }
}

/// A display-list item.
#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    Path {
        shape: ShapeId,
        path: BezPath,
        fill: Option<Paint>,
        stroke: Option<Stroke>,
    },
    Text {
        shape: ShapeId,
        run: TextRun,
    },
    /// An embedded PNG drawn into `rect` (page coordinates).
    Image {
        shape: ShapeId,
        rect: Rect,
        png: Vec<u8>,
        /// Only this part of it is seen.
        clip: Option<BezPath>,
    },
}

impl Item {
    pub fn shape(&self) -> ShapeId {
        match self {
            Item::Path { shape, .. } | Item::Text { shape, .. } | Item::Image { shape, .. } => *shape,
        }
    }
}

/// The scene of a page.
#[derive(Clone, Debug, Default)]
pub struct Scene {
    pub items: Vec<Item>,
    /// Bounds of each item (page coordinates), for culling.
    pub bounds: Vec<Rect>,
    pub page: Rect,
    pub background: Paint,
}

impl Scene {
    pub fn push(&mut self, item: Item) {
        let b = match &item {
            Item::Path { path, stroke, .. } => {
                let w = stroke.as_ref().map(|s| s.width).unwrap_or(0.0);
                path.bounding_box().inflate(w, w)
            }
            Item::Text { run, .. } => {
                let w = visiocraft_text::measure_in(&run.font, &run.text, run.size);
                (run.transform * Rect::new(0.0, -run.size * 0.3, w, run.size).to_path(1e-3)).bounding_box()
            }
            Item::Image { rect, clip, .. } => clip.as_ref().map_or(*rect, |c| c.bounding_box().intersect(*rect)),
        };
        self.bounds.push(if b.is_finite() { b } else { Rect::ZERO });
        self.items.push(item);
    }

    /// Bounds of everything drawn.
    pub fn content_bounds(&self) -> Option<Rect> {
        self.bounds.iter().copied().filter(|r| r.area() > 0.0 || r.width() > 0.0 || r.height() > 0.0).reduce(|a, b| a.union(b))
    }
}

/// What to include.
#[derive(Clone, Debug)]
pub struct SceneOptions {
    /// Draw the page's background page first.
    pub background: bool,
    /// Skip layers marked not to print (export/print).
    pub printing: bool,
    /// Line jumps where connectors cross.
    pub line_jumps: bool,
    /// Shapes not to draw (being edited in place, dragged…).
    pub hide: Vec<ShapeId>,
}

impl Default for SceneOptions {
    fn default() -> Self {
        SceneOptions { background: true, printing: false, line_jumps: true, hide: Vec::new() }
    }
}

pub(crate) fn color_cell(doc: &Document, s: &Shape, name: &str) -> Option<Paint> {
    parse_color(&doc.value(s, name).text())
}

pub(crate) fn num(doc: &Document, s: &Shape, name: &str) -> f64 {
    let v = doc.num(s, name);
    if v.is_finite() { v } else { 0.0 }
}

fn shape_stroke(doc: &Document, s: &Shape) -> Option<Stroke> {
    let pattern = num(doc, s, names::LINE_PATTERN).round() as i64;
    if pattern <= 0 {
        return None;
    }
    let paint = color_cell(doc, s, names::LINE_COLOR)?;
    let paint = paint.with_alpha(paint.a * (1.0 - num(doc, s, "LineColorTrans").clamp(0.0, 1.0) as f32));
    let width = num(doc, s, names::LINE_WEIGHT).clamp(0.0, 1.0);
    let cap = match doc.cell(s, "LineCap").map(|_| num(doc, s, "LineCap").round() as i64) {
        Some(0) => Cap::Round,
        Some(2) => Cap::Extended,
        _ => Cap::Flat,
    };
    Some(Stroke { paint, width, dash: visiocraft_pathops::dashes(pattern as u32, width), cap })
}

fn shape_fill(doc: &Document, s: &Shape) -> Option<Paint> {
    if num(doc, s, names::FILL_PATTERN).round() as i64 <= 0 {
        return None;
    }
    let p = color_cell(doc, s, names::FILL_FOREGND)?;
    let t = num(doc, s, names::FILL_TRANSPARENCY).clamp(0.0, 1.0) as f32;
    Some(p.with_alpha(p.a * (1.0 - t)))
}

fn text_runs(doc: &Document, page: &Page, s: &Shape, scene: &mut Scene, connector_mid: Option<(Point, Vec2)>) {
    let text = doc.text(s);
    if text.trim().is_empty() || doc.value(s, names::HIDE_TEXT).boolean() {
        return;
    }
    if connector_mid.is_none()
        && let Some(c) = compartments(doc, s)
    {
        let place = transform(doc, page, s);
        for l in c.text {
            let look = TextLook::of(doc, s);
            let run = TextRun {
                bold: l.title || look.style & 1 != 0,
                italic: look.style & 2 != 0,
                underline: look.style & 4 != 0,
                strike: look.strike,
                font: look.font,
                ..TextRun::plain(l.text, look.size, look.paint, place * Affine::translate((l.x, l.y)))
            };
            scene.push(Item::Text { shape: s.id, run });
        }
        return;
    }
    let text = visiocraft_doc::fields::expand(doc, page, s, text);
    let look = TextLook::of(doc, s);
    let size = look.size;
    let valign = num(doc, s, names::VERTICAL_ALIGN).round() as i64;
    let angle = num(doc, s, names::TXT_ANGLE);
    let margin = num(doc, s, names::LEFT_MARGIN).clamp(0.0, 2.0);
    let (frame, local_to_page, box_rect) = match connector_mid {
        Some((mid, _)) => {
            let block = visiocraft_text::layout_in(&look.font, &text, size, 2.5);
            let w = block.width + 0.08;
            let h = block.height + 0.04;
            let r = Rect::from_center_size(mid, (w, h));
            (r, Affine::IDENTITY, Some(r))
        }
        None => (text_frame(doc, s, margin, angle), transform(doc, page, s), None),
    };
    if let Some(r) = box_rect {
        // Connector labels sit on a small opaque box so the line doesn't run through them.
        scene.push(Item::Path { shape: s.id, path: r.to_path(1e-3), fill: Some(scene.background), stroke: None });
    }
    // Indents and bullets take their room from the left.
    let hang = if look.bullet { size * 0.9 } else { 0.0 };
    let inset = (num(doc, s, "Para.IndLeft").clamp(0.0, 10.0) + hang).min((frame.width() - size).max(0.0));
    let frame = Rect::new(frame.x0 + inset, frame.y0, frame.x1, frame.y1);
    let block = visiocraft_text::layout_in(&look.font, &text, size, frame.width());
    let top = match valign {
        0 => frame.y1,
        2 => frame.y0 + block.height,
        _ => frame.center().y + block.height / 2.0,
    };
    let turn = if angle != 0.0 { Affine::rotate_about(angle, frame.center()) } else { Affine::IDENTITY };
    for line in &block.lines {
        let x = match look.align {
            visiocraft_text::Align::Left | visiocraft_text::Align::Justify => frame.x0,
            visiocraft_text::Align::Center => frame.center().x - line.width / 2.0,
            visiocraft_text::Align::Right => frame.x1 - line.width,
        };
        let y = top - line.baseline;
        let mut put = |x: f64, text: String| {
            let run = TextRun {
                text,
                size,
                paint: look.paint,
                transform: local_to_page * turn * Affine::translate((x, y)),
                bold: look.style & 1 != 0,
                italic: look.style & 2 != 0,
                underline: look.style & 4 != 0,
                strike: look.strike,
                font: look.font.clone(),
            };
            scene.push(Item::Text { shape: s.id, run });
        };
        if look.bullet && line.first && !line.text.trim().is_empty() {
            put(x - hang * 0.8, "•".into());
        }
        let words: Vec<&str> = line.text.split(' ').filter(|w| !w.is_empty()).collect();
        if look.align == visiocraft_text::Align::Justify && !line.last && words.len() > 1 {
            // The free room of the line shared among its spaces.
            let widths: Vec<f64> = words.iter().map(|w| visiocraft_text::measure_in(&look.font, w, size)).collect();
            let gap = ((frame.width() - widths.iter().sum::<f64>()) / (words.len() - 1) as f64).max(0.0);
            let mut x = x;
            for (w, wide) in words.iter().zip(widths) {
                put(x, (*w).to_string());
                x += wide + gap;
            }
        } else {
            put(x, line.text.clone());
        }
    }
}

/// The parts of a class or a table: its name, what it has and what it does.
struct Compartments {
    text: Vec<PlacedLine>,
    /// Heights of the lines between the parts.
    lines: Vec<f64>,
}

struct PlacedLine {
    text: String,
    x: f64,
    y: f64,
    title: bool,
}

fn rule(doc: &Document, s: &Shape, y: f64) -> BezPath {
    let mut p = BezPath::new();
    p.move_to(Point::new(0.0, y));
    p.line_to(Point::new(num(doc, s, names::WIDTH), y));
    p
}

/// `None` for the shapes that have no parts, or whose drawing was changed.
fn compartments(doc: &Document, s: &Shape) -> Option<Compartments> {
    const PAD: f64 = 0.06;
    let class = match s.master.as_deref()? {
        "uml.class" | "uml.interface" => true,
        "uml.enumeration" | "er.table" => false,
        _ => return None,
    };
    let (w, h) = (num(doc, s, names::WIDTH), num(doc, s, names::HEIGHT));
    if s.geometry.is_some() || w <= 0.1 || h <= 0.1 || num(doc, s, names::TXT_ANGLE) != 0.0 {
        return None;
    }
    let look = TextLook::of(doc, s);
    let all = doc.text(s);
    let kind = |l: &str| l.starts_with("<<") || l.starts_with('«');
    let mut name: Vec<&str> = all.lines().map(str::trim).filter(|l| kind(l)).collect();
    let mut rest = all.lines().map(str::trim_end).filter(|l| !kind(l.trim()));
    name.extend(rest.next());
    let (does, has): (Vec<&str>, Vec<&str>) = rest.partition(|l| class && l.contains('('));
    let mut out = Compartments { text: Vec::new(), lines: Vec::new() };
    let mut y = h;
    let mut parts = vec![(name, true), (has, false)];
    if class {
        parts.push((does, false));
    }
    let n = parts.len();
    for (i, (lines, title)) in parts.into_iter().enumerate() {
        y -= PAD;
        for l in lines.into_iter().filter(|l| !l.trim().is_empty()) {
            let block = visiocraft_text::layout_in(&look.font, l, look.size, (w - 2.0 * PAD).max(0.05));
            for b in &block.lines {
                let x = if title { (w - b.width) / 2.0 } else { PAD };
                out.text.push(PlacedLine { text: b.text.clone(), x, y: y - b.baseline, title });
            }
            y -= block.height;
        }
        y -= PAD;
        if i + 1 < n && y > 0.0 {
            out.lines.push(y);
        }
    }
    Some(out)
}

/// How a shape's text looks.
struct TextLook {
    size: f64,
    paint: Paint,
    style: u32,
    strike: bool,
    bullet: bool,
    align: visiocraft_text::Align,
    font: String,
}

impl TextLook {
    fn of(doc: &Document, s: &Shape) -> TextLook {
        let font = doc.value(s, names::CHAR_FONT).text();
        // A number is a VSDX's index into its own font list.
        let font = if font == "Ubuntu" || font.starts_with('#') || font.parse::<f64>().is_ok() { String::new() } else { font };
        TextLook {
            size: num(doc, s, names::CHAR_SIZE).clamp(0.01, 10.0),
            paint: color_cell(doc, s, names::CHAR_COLOR).unwrap_or(Paint::BLACK),
            style: num(doc, s, names::CHAR_STYLE) as u32,
            strike: num(doc, s, "Char.Strikethru") != 0.0,
            bullet: num(doc, s, "Para.Bullet") > 0.0,
            align: visiocraft_text::Align::from_cell(num(doc, s, names::PARA_HORZ_ALIGN)),
            font,
        }
    }
}

/// Where a shape's text goes, in its own coordinates.
fn text_frame(doc: &Document, s: &Shape, margin: f64, angle: f64) -> Rect {
    let w = num(doc, s, names::WIDTH).abs();
    let h = num(doc, s, names::HEIGHT).abs();
    let extra = if matches!(s.kind, ShapeKind::Card) { 0.08 } else { 0.0 };
    // A text block of its own (TxtPinX/Y, TxtWidth/Height), e.g. a lane's vertical header.
    let has = |n: &str| doc.cell(s, n).is_some();
    if has("TxtWidth") && has("TxtHeight") {
        let (tw, th) = (num(doc, s, "TxtWidth").abs(), num(doc, s, "TxtHeight").abs());
        let c = Point::new(num(doc, s, "TxtPinX"), num(doc, s, "TxtPinY"));
        return Rect::from_center_size(c, (tw, th)).inset(-margin);
    }
    let r = Rect::new(margin + extra, margin, (w - margin - extra).max(margin + 0.05), (h - margin).max(margin));
    // Text on its side runs along the shape's height.
    if angle.sin().abs() > 0.7 { Rect::from_center_size(r.center(), (r.height().max(0.05), r.width())) } else { r }
}

/// The values of a data graphic next to its shape (`User.dataGraphicPos`), on a small label.
fn graphic_label(doc: &Document, page: &Page, s: &Shape, scene: &mut Scene) {
    let text = doc.value(s, "User.dataGraphic").text();
    let Some(r) = visiocraft_doc::fields::graphic_label_rect(doc, page, s) else { return };
    let line = color_cell(doc, s, names::LINE_COLOR).unwrap_or(Paint::BLACK);
    let path = visiocraft_doc::kurbo::RoundedRect::from_rect(r, 0.04).to_path(1e-3);
    let stroke = Stroke { paint: line, width: 0.007, ..Stroke::default() };
    scene.push(Item::Path { shape: s.id, path, fill: Some(Paint::WHITE), stroke: Some(stroke) });
    for (i, l) in text.lines().take(12).enumerate() {
        let at = Affine::translate((r.x0 + 0.05, r.y1 - 0.13 - i as f64 * 0.14));
        scene.push(Item::Text { shape: s.id, run: TextRun::plain(l.to_string(), 0.11, Paint { r: 0.15, g: 0.17, b: 0.2, a: 1.0 }, at) });
    }
}

/// The corners between straight lines rounded with radius `r` (the `Rounding` cell); subpaths
/// with curves stay as they are.
fn rounded(path: BezPath, r: f64) -> BezPath {
    use visiocraft_doc::kurbo::PathEl;
    if r < 1e-6 {
        return path;
    }
    let mut out = BezPath::new();
    let mut from = 0;
    let els = path.elements();
    while from < els.len() {
        let len = els.iter().skip(from + 1).position(|e| matches!(e, PathEl::MoveTo(_))).map_or(els.len() - from, |i| i + 1);
        let part = els.get(from..from + len).unwrap_or_default();
        from += len;
        let mut pts: Vec<Point> = Vec::new();
        let mut closed = false;
        let mut straight = true;
        for e in part {
            match e {
                PathEl::MoveTo(p) | PathEl::LineTo(p) => {
                    if pts.last().is_none_or(|l| (*l - *p).hypot() > 1e-9) {
                        pts.push(*p);
                    }
                }
                PathEl::ClosePath => closed = true,
                _ => straight = false,
            }
        }
        if let (Some(a), Some(b)) = (pts.first().copied(), pts.last().copied())
            && pts.len() > 3
            && (a - b).hypot() < 1e-9
        {
            pts.pop();
            closed = true;
        }
        let n = pts.len();
        if !straight || n < 3 {
            part.iter().for_each(|e| out.push(*e));
            continue;
        }
        let mut first = true;
        for (i, p) in pts.iter().copied().enumerate() {
            let (Some(prev), Some(next)) = (pts.get((i + n - 1) % n).copied(), pts.get((i + 1) % n).copied()) else { continue };
            let (u, v) = (prev - p, next - p);
            let (lu, lv) = (u.hypot(), v.hypot());
            // Half the angle between the sides says how far from the corner the arc begins.
            let half = (u.cross(v).abs().atan2(u.dot(v)) / 2.0).max(1e-3);
            let cut = (r / half.tan()).min(lu / 2.0).min(lv / 2.0);
            if (!closed && (i == 0 || i + 1 == n)) || cut < 1e-6 {
                if first {
                    out.move_to(p)
                } else {
                    out.line_to(p)
                }
                first = false;
                continue;
            }
            let (a, b) = (p + u / lu * cut, p + v / lv * cut);
            if first {
                out.move_to(a)
            } else {
                out.line_to(a)
            }
            first = false;
            out.curve_to(a + (p - a) * 0.5523, b + (p - b) * 0.5523, b);
        }
        if closed {
            out.close_path();
        }
    }
    out
}

fn connector(doc: &Document, page: &Page, s: &Shape, scene: &mut Scene, drawn: &mut Vec<Vec<Point>>, jumps: bool) {
    let path = transform(doc, page, s) * visiocraft_doc::local_path(doc, s);
    let pts = visiocraft_pathops::polyline(&path);
    let Some(stroke) = shape_stroke(doc, s) else { return };
    let curved = path.elements().iter().any(|e| matches!(e, visiocraft_doc::kurbo::PathEl::CurveTo(..)));
    let line = if jumps && !curved && !drawn.is_empty() { visiocraft_pathops::with_jumps(&pts, drawn, 0.06) } else { path.clone() };
    effects::line_with(doc, s, &line, &stroke, scene);
    let w = stroke.width;
    let ends = [
        (num(doc, s, names::BEGIN_ARROW) as u32, "BeginArrowSize", pts.first().copied(), pts.get(1).copied()),
        (num(doc, s, names::END_ARROW) as u32, "EndArrowSize", pts.last().copied(), pts.len().checked_sub(2).and_then(|i| pts.get(i)).copied()),
    ];
    for (kind, size, tip, from) in ends {
        if let (Some(tip), Some(from)) = (tip, from)
            && let Some(a) = visiocraft_pathops::arrow(kind, tip, tip - from, w)
        {
            let solid = Stroke { dash: vec![], ..stroke.clone() };
            // From very small (0) to colossal (6); medium without the cell.
            let k = match doc.cell(s, size).map(|_| num(doc, s, size).round() as i64) {
                Some(0) => 0.5,
                Some(1) => 0.75,
                Some(3) => 1.4,
                Some(4) => 1.9,
                Some(5) => 2.8,
                Some(6..) => 4.0,
                _ => 1.0,
            };
            let grown = Affine::translate(tip.to_vec2()) * Affine::scale(k) * Affine::translate(-tip.to_vec2());
            scene.push(Item::Path { shape: s.id, path: grown * a.path, fill: a.filled.then_some(stroke.paint), stroke: Some(solid) });
        }
    }
    if !curved {
        drawn.push(pts.clone());
    }
    let mid = visiocraft_pathops::midpoint(&pts);
    if mid.is_some() {
        text_runs(doc, page, s, scene, mid);
    }
}

fn ink(doc: &Document, page: &Page, s: &Shape, scene: &mut Scene) {
    let Some(b) = &s.board else { return };
    if b.ink.len() < 2 {
        return;
    }
    let t = transform(doc, page, s);
    let mut p = BezPath::new();
    for (i, q) in b.ink.iter().enumerate().take(100_000) {
        let pt = t * Point::new(q[0], q[1]);
        // A negative pressure lifts the pen: another stroke of the same drawing begins.
        if i == 0 || q[2] < 0.0 { p.move_to(pt) } else { p.line_to(pt) }
    }
    if let Some(stroke) = shape_stroke(doc, s) {
        scene.push(Item::Path { shape: s.id, path: p, fill: None, stroke: Some(stroke) });
    }
}

fn board_extras(doc: &Document, page: &Page, s: &Shape, scene: &mut Scene) {
    let Some(b) = &s.board else { return };
    let r = shape_bounds(doc, page, s);
    // Votes: a dot badge in the top-right corner.
    if !b.votes.is_empty() {
        let c = Point::new(r.x1 - 0.12, r.y1 - 0.12);
        let accent = parse_color(&doc.theme.line).unwrap_or(Paint::BLACK);
        scene.push(Item::Path { shape: s.id, path: visiocraft_doc::kurbo::Circle::new(c, 0.1).to_path(1e-3), fill: Some(accent), stroke: None });
        let n = b.votes.len().to_string();
        let w = visiocraft_text::measure(&n, 0.11);
        scene.push(Item::Text {
            shape: s.id,
            run: TextRun { bold: true, ..TextRun::plain(n, 0.11, Paint::WHITE, Affine::translate((c.x - w / 2.0, c.y - 0.04))) },
        });
    }
    // Tags: chips along the bottom edge.
    let mut x = r.x0 + 0.06;
    for t in b.tags.iter().take(6) {
        let w = visiocraft_text::measure(t, 0.09) + 0.08;
        let chip = Rect::new(x, r.y0 + 0.05, x + w, r.y0 + 0.2);
        scene.push(Item::Path {
            shape: s.id,
            path: visiocraft_doc::kurbo::RoundedRect::from_rect(chip, 0.05).to_path(1e-3),
            fill: Some(Paint { r: 0.2, g: 0.36, b: 0.54, a: 0.85 }),
            stroke: None,
        });
        scene.push(Item::Text { shape: s.id, run: TextRun::plain(t.clone(), 0.09, Paint::WHITE, Affine::translate((x + 0.04, r.y0 + 0.09))) });
        x += w + 0.04;
    }
    // Card fields under the title.
    if s.kind == ShapeKind::Card && !b.fields.is_empty() {
        // Above the tags, when there are.
        let mut y = r.y0 + if b.tags.is_empty() { 0.08 } else { 0.27 };
        for (k, v) in b.fields.iter().take(4) {
            let line = format!("{k}: {v}");
            scene.push(Item::Text {
                shape: s.id,
                run: TextRun::plain(line, 0.1, Paint { r: 0.35, g: 0.38, b: 0.42, a: 1.0 }, Affine::translate((r.x0 + 0.1, y))),
            });
            y += 0.14;
        }
    }
}

fn image(doc: &Document, page: &Page, s: &Shape) -> Option<Item> {
    use base64::Engine;
    let png = base64::engine::general_purpose::STANDARD.decode(s.image.as_ref()?.as_bytes()).ok()?;
    Some(Item::Image { shape: s.id, rect: shape_bounds(doc, page, s), png, clip: None })
}

fn shape_items(doc: &Document, page: &Page, s: &Shape, scene: &mut Scene, drawn: &mut Vec<Vec<Point>>, opts: &SceneOptions) {
    let fancy = effects::has_effects(doc, s);
    let picture = match s.kind {
        ShapeKind::Connector => return connector(doc, page, s, scene, drawn, opts.line_jumps),
        ShapeKind::Ink => return ink(doc, page, s, scene),
        ShapeKind::Image => image(doc, page, s),
        _ => None,
    };
    let framed = num(doc, s, "ShdwPattern") > 0.0;
    if let Some(p) = picture {
        if !fancy && !framed {
            return scene.push(p);
        }
        let path = shape_bounds(doc, page, s).to_path(1e-3);
        let parts = vec![Part { path, no_fill: false, no_line: true, shade: 0 }];
        return effects::shape(doc, s, parts, Some(p), None, |_| {}, scene);
    }
    let t = transform(doc, page, s);
    let stroke = shape_stroke(doc, s);
    if s.kind == ShapeKind::Sticky {
        // A soft shadow lifts the note off the board.
        let r = shape_bounds(doc, page, s);
        scene.push(Item::Path {
            shape: s.id,
            path: r.with_origin(r.origin() + Vec2::new(0.03, -0.04)).to_path(1e-3),
            fill: Some(Paint { r: 0.0, g: 0.0, b: 0.0, a: 0.12 }),
            stroke: None,
        });
    }
    let rounding = num(doc, s, names::ROUNDING).clamp(0.0, 10.0);
    let sections = local_sections(doc, s);
    let sections = match compartments(doc, s) {
        // Only the box: the lines go where the text leaves room.
        Some(c) => sections.into_iter().take(1).chain(c.lines.iter().map(|y| (rule(doc, s, *y), true, false, 0))).collect(),
        None => sections,
    };
    let parts: Vec<Part> =
        sections.into_iter().map(|(path, no_fill, no_line, shade)| Part { path: t * rounded(path, rounding), no_fill, no_line, shade }).collect();
    if fancy || (2..=24).contains(&(num(doc, s, names::FILL_PATTERN).round() as i64)) {
        effects::shape(doc, s, parts, None, stroke, |scene| text_runs(doc, page, s, scene, None), scene);
    } else {
        let fill = shape_fill(doc, s);
        let line = stroke.as_ref().map(|s| s.paint);
        effects::glow(doc, s, &parts, scene);
        effects::shadow(doc, s, &parts, scene);
        for p in parts {
            let fill = fill.filter(|_| !p.no_fill).map(|f| effects::shaded(f, line, p.shade));
            scene.push(Item::Path { shape: s.id, path: p.path, fill, stroke: if p.no_line { None } else { stroke.clone() } });
        }
        text_runs(doc, page, s, scene, None);
    }
    if s.cells.contains_key("User.dataGraphicPos") {
        graphic_label(doc, page, s, scene);
    }
    board_extras(doc, page, s, scene);
}

fn add_page(doc: &Document, page: &Page, scene: &mut Scene, opts: &SceneOptions) {
    let mut drawn = Vec::new();
    for id in page.paint_order() {
        if opts.hide.contains(&id) {
            continue;
        }
        let Some(s) = page.shape(id) else { continue };
        if s.kind == ShapeKind::Group && s.geometry.is_none() && s.master.is_none() {
            text_runs(doc, page, s, scene, None);
            continue;
        }
        let (visible, _) = page.layer_state(s);
        let printable = s.layers.iter().all(|l| page.layers.get(*l as usize).is_none_or(|x| x.print));
        if !visible || (opts.printing && !printable) {
            continue;
        }
        shape_items(doc, page, s, scene, &mut drawn, opts);
    }
}

/// Builds the scene of a page (its background page first).
pub fn build(doc: &Document, page: &Page, opts: &SceneOptions) -> Scene {
    let mut scene = Scene { page: Rect::new(0.0, 0.0, page.width, page.height), background: Paint::WHITE, ..Scene::default() };
    if opts.background
        && let Some(bg) = page.background_page.and_then(|b| doc.page(b))
        && bg.id != page.id
    {
        add_page(doc, bg, &mut scene, opts);
    }
    add_page(doc, page, &mut scene, opts);
    scene
}
