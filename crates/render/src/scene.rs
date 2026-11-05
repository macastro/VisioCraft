//! Page → scene.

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

/// A stroke.
#[derive(Clone, Debug, PartialEq)]
pub struct Stroke {
    pub paint: Paint,
    /// Width in inches.
    pub width: f64,
    pub dash: Vec<f64>,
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
    fn push(&mut self, item: Item) {
        let b = match &item {
            Item::Path { path, stroke, .. } => {
                let w = stroke.as_ref().map(|s| s.width).unwrap_or(0.0);
                path.bounding_box().inflate(w, w)
            }
            Item::Text { run, .. } => {
                let w = visiocraft_text::measure(&run.text, run.size);
                (run.transform * Rect::new(0.0, -run.size * 0.3, w, run.size).to_path(1e-3)).bounding_box()
            }
            Item::Image { rect, .. } => *rect,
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

fn color_cell(doc: &Document, s: &Shape, name: &str) -> Option<Paint> {
    parse_color(&doc.value(s, name).text())
}

fn num(doc: &Document, s: &Shape, name: &str) -> f64 {
    let v = doc.num(s, name);
    if v.is_finite() { v } else { 0.0 }
}

fn shape_stroke(doc: &Document, s: &Shape) -> Option<Stroke> {
    let pattern = num(doc, s, names::LINE_PATTERN).round() as i64;
    if pattern <= 0 {
        return None;
    }
    let paint = color_cell(doc, s, names::LINE_COLOR)?;
    let width = num(doc, s, names::LINE_WEIGHT).clamp(0.0, 1.0);
    Some(Stroke { paint, width, dash: visiocraft_pathops::dashes(pattern as u32, width) })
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
    let size = num(doc, s, names::CHAR_SIZE).clamp(0.01, 10.0);
    let paint = color_cell(doc, s, names::CHAR_COLOR).unwrap_or(Paint::BLACK);
    let style = num(doc, s, names::CHAR_STYLE) as u32;
    let align = visiocraft_text::Align::from_cell(num(doc, s, names::PARA_HORZ_ALIGN));
    let valign = num(doc, s, names::VERTICAL_ALIGN).round() as i64;
    let margin = num(doc, s, names::LEFT_MARGIN).clamp(0.0, 2.0);
    let (frame, local_to_page, box_rect) = match connector_mid {
        Some((mid, _)) => {
            let block = visiocraft_text::layout(text, size, 2.5);
            let w = block.width + 0.08;
            let h = block.height + 0.04;
            let r = Rect::from_center_size(mid, (w, h));
            (r, Affine::IDENTITY, Some(r))
        }
        None => {
            let w = num(doc, s, names::WIDTH).abs();
            let h = num(doc, s, names::HEIGHT).abs();
            let t = transform(doc, page, s);
            let extra = if matches!(s.kind, ShapeKind::Card) { 0.08 } else { 0.0 };
            // A text block of its own (TxtPinX/Y, TxtWidth/Height), e.g. a lane's vertical header.
            let has = |n: &str| doc.cell(s, n).is_some();
            if has("TxtWidth") && has("TxtHeight") {
                let (tw, th) = (num(doc, s, "TxtWidth").abs(), num(doc, s, "TxtHeight").abs());
                let c = Point::new(num(doc, s, "TxtPinX"), num(doc, s, "TxtPinY"));
                let r = Rect::from_center_size(c, (tw, th));
                (r.inset(-margin), t, None)
            } else {
                (Rect::new(margin + extra, margin, (w - margin - extra).max(margin + 0.05), (h - margin).max(margin)), t, None)
            }
        }
    };
    if let Some(r) = box_rect {
        // Connector labels sit on a small opaque box so the line doesn't run through them.
        scene.push(Item::Path { shape: s.id, path: r.to_path(1e-3), fill: Some(scene.background), stroke: None });
    }
    let block = visiocraft_text::layout(text, size, frame.width());
    let top = match valign {
        0 => frame.y1,
        2 => frame.y0 + block.height,
        _ => frame.center().y + block.height / 2.0,
    };
    let angle = num(doc, s, names::TXT_ANGLE);
    for line in &block.lines {
        let x = match align {
            visiocraft_text::Align::Left => frame.x0,
            visiocraft_text::Align::Center => frame.center().x - line.width / 2.0,
            visiocraft_text::Align::Right => frame.x1 - line.width,
        };
        let y = top - line.baseline;
        let mut t = local_to_page * Affine::translate((x, y));
        if angle != 0.0 {
            let c = frame.center();
            t = local_to_page * Affine::rotate_about(angle, c) * Affine::translate((x, y));
        }
        scene.push(Item::Text {
            shape: s.id,
            run: TextRun {
                text: line.text.clone(),
                size,
                paint,
                transform: t,
                bold: style & 1 != 0,
                italic: style & 2 != 0,
                underline: style & 4 != 0,
            },
        });
    }
}

fn connector(doc: &Document, page: &Page, s: &Shape, scene: &mut Scene, drawn: &mut Vec<Vec<Point>>, jumps: bool) {
    let path = transform(doc, page, s) * visiocraft_doc::local_path(doc, s);
    let pts = visiocraft_pathops::polyline(&path);
    let Some(stroke) = shape_stroke(doc, s) else { return };
    let curved = path.elements().iter().any(|e| matches!(e, visiocraft_doc::kurbo::PathEl::CurveTo(..)));
    let line = if jumps && !curved && !drawn.is_empty() { visiocraft_pathops::with_jumps(&pts, drawn, 0.06) } else { path.clone() };
    scene.push(Item::Path { shape: s.id, path: line, fill: None, stroke: Some(stroke.clone()) });
    let w = stroke.width;
    let ends = [
        (num(doc, s, names::BEGIN_ARROW) as u32, pts.first().copied(), pts.get(1).copied()),
        (num(doc, s, names::END_ARROW) as u32, pts.last().copied(), pts.len().checked_sub(2).and_then(|i| pts.get(i)).copied()),
    ];
    for (kind, tip, from) in ends {
        if let (Some(tip), Some(from)) = (tip, from)
            && let Some(a) = visiocraft_pathops::arrow(kind, tip, tip - from, w)
        {
            let solid = Stroke { dash: vec![], ..stroke.clone() };
            scene.push(Item::Path { shape: s.id, path: a.path, fill: a.filled.then_some(stroke.paint), stroke: Some(solid) });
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
        if i == 0 { p.move_to(pt) } else { p.line_to(pt) }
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
            run: TextRun {
                text: n,
                size: 0.11,
                paint: Paint::WHITE,
                transform: Affine::translate((c.x - w / 2.0, c.y - 0.04)),
                bold: true,
                italic: false,
                underline: false,
            },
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
        scene.push(Item::Text {
            shape: s.id,
            run: TextRun {
                text: t.clone(),
                size: 0.09,
                paint: Paint::WHITE,
                transform: Affine::translate((x + 0.04, r.y0 + 0.09)),
                bold: false,
                italic: false,
                underline: false,
            },
        });
        x += w + 0.04;
    }
    // Card fields under the title.
    if s.kind == ShapeKind::Card && !b.fields.is_empty() {
        let mut y = r.y0 + 0.08;
        for (k, v) in b.fields.iter().take(4) {
            let line = format!("{k}: {v}");
            scene.push(Item::Text {
                shape: s.id,
                run: TextRun {
                    text: line,
                    size: 0.1,
                    paint: Paint { r: 0.35, g: 0.38, b: 0.42, a: 1.0 },
                    transform: Affine::translate((r.x0 + 0.1, y)),
                    bold: false,
                    italic: false,
                    underline: false,
                },
            });
            y += 0.14;
        }
    }
}

fn image(doc: &Document, page: &Page, s: &Shape, scene: &mut Scene) -> bool {
    use base64::Engine;
    let Some(data) = &s.image else { return false };
    let Ok(png) = base64::engine::general_purpose::STANDARD.decode(data.as_bytes()) else { return false };
    scene.push(Item::Image { shape: s.id, rect: shape_bounds(doc, page, s), png });
    true
}

fn shape_items(doc: &Document, page: &Page, s: &Shape, scene: &mut Scene, drawn: &mut Vec<Vec<Point>>, opts: &SceneOptions) {
    match s.kind {
        ShapeKind::Connector => return connector(doc, page, s, scene, drawn, opts.line_jumps),
        ShapeKind::Ink => return ink(doc, page, s, scene),
        ShapeKind::Image if image(doc, page, s, scene) => return,
        _ => {}
    }
    let t = transform(doc, page, s);
    let fill = shape_fill(doc, s);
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
    let sections = local_sections(doc, s);
    if num(doc, s, "ShdwPattern").round() as i64 > 0 {
        // Shadow: the outline, offset and filled with the shadow colour.
        let off = Vec2::new(num(doc, s, "ShdwOffsetX").clamp(-2.0, 2.0), num(doc, s, "ShdwOffsetY").clamp(-2.0, 2.0));
        let base = color_cell(doc, s, "ShdwForegnd").unwrap_or(Paint::BLACK);
        let tr = num(doc, s, "ShdwForegndTrans").clamp(0.0, 1.0) as f32;
        let paint = base.with_alpha(base.a * (1.0 - tr));
        for (path, no_fill, _) in &sections {
            if !no_fill {
                scene.push(Item::Path { shape: s.id, path: Affine::translate(off) * t * path.clone(), fill: Some(paint), stroke: None });
            }
        }
    }
    for (path, no_fill, no_line) in sections {
        let path = t * path;
        scene.push(Item::Path { shape: s.id, path, fill: if no_fill { None } else { fill }, stroke: if no_line { None } else { stroke.clone() } });
    }
    text_runs(doc, page, s, scene, None);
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
