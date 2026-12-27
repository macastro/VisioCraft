//! The drawing canvas: renders the page through `visiocraft-render` (tiles retained between
//! frames, one texture per tile), and turns pointer and keyboard input into commands — select,
//! move, resize, rotate, control handles, connect, glue, rubber-band, text editing, drop from the
//! shapes panel, pens, sticky notes and frames.

use std::collections::HashMap;

use egui::{Color32, Pos2, Rect, Sense, Stroke, TextureHandle, Ui, pos2, vec2};
use serde_json::json;
use visiocraft_engine::doc::kurbo::{Point, Rect as PRect};
use visiocraft_engine::doc::{ShapeId, ShapeKind, connection_points, control_points, shape_bounds, transform};
use visiocraft_render::{Scene, SceneOptions, TILE, Tiles, build};

use crate::VisioApp;
use crate::theme::Tokens;

/// Pixels per inch at 100 %.
pub const PX_PER_IN: f64 = 96.0;

/// Canvas tools.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Tool {
    #[default]
    Pointer,
    Connector,
    Text,
    Pen,
    Highlighter,
    Eraser,
    Sticky,
    Frame,
    Pan,
    Rectangle,
    Ellipse,
    Line,
    Arc,
    Freeform,
    ConnectionPoint,
    TextBlock,
}

impl Tool {
    pub fn parse(s: &str) -> Option<Tool> {
        Some(match s {
            "pointer" | "select" => Tool::Pointer,
            "connector" => Tool::Connector,
            "text" => Tool::Text,
            "pen" => Tool::Pen,
            "highlighter" => Tool::Highlighter,
            "eraser" => Tool::Eraser,
            "sticky" => Tool::Sticky,
            "frame" => Tool::Frame,
            "pan" | "hand" => Tool::Pan,
            "rectangle" => Tool::Rectangle,
            "ellipse" => Tool::Ellipse,
            "line" => Tool::Line,
            "arc" => Tool::Arc,
            "freeform" => Tool::Freeform,
            "connectionPoint" => Tool::ConnectionPoint,
            "textBlock" => Tool::TextBlock,
            _ => return None,
        })
    }

    /// What `shape.draw` calls the outline this tool draws.
    fn outline(self) -> Option<&'static str> {
        Some(match self {
            Tool::Rectangle => "rectangle",
            Tool::Ellipse => "ellipse",
            Tool::Line => "line",
            Tool::Arc => "arc",
            Tool::Freeform => "freeform",
            _ => return None,
        })
    }
}

#[derive(Default)]
enum Drag {
    #[default]
    None,
    Move {
        start: Point,
        ids: Vec<ShapeId>,
        bounds: Vec<PRect>,
    },
    Resize {
        id: ShapeId,
        handle: usize,
        orig: PRect,
    },
    Rotate {
        id: ShapeId,
        center: Point,
    },
    Control {
        id: ShapeId,
        index: usize,
    },
    Rubber {
        start: Point,
    },
    /// The outline of a selection made by hand.
    Lasso {
        pts: Vec<Point>,
    },
    Connect {
        from: ShapeId,
        start: Point,
    },
    EndPoint {
        id: ShapeId,
        begin: bool,
    },
    Ink {
        pts: Vec<Point>,
    },
    Frame {
        start: Point,
    },
    /// An outline being drawn: its corners, its ends or, by hand, the whole of it.
    Outline {
        kind: &'static str,
        pts: Vec<Point>,
    },
    /// The text of a shape, moved apart from it.
    TextBlock {
        id: ShapeId,
        start: Point,
    },
    Pan,
}

/// A payload dragged from the shapes panel.
#[derive(Clone, Debug)]
pub struct MasterDrag(pub String);

type SceneKey = (u32, usize, u64, Option<ShapeId>, bool, (String, u32), u64, Option<String>);

/// Texts with something for the spelling check to say, for one state of the drawing.
type Misspelt = (u32, usize, u64, Vec<ShapeId>);

/// Canvas state.
pub struct Canvas {
    pub tool: Tool,
    /// The page point shown at the canvas's top-left (y-up), and pixels per inch.
    pub origin: Point,
    pub scale: f64,
    pub want_focus: bool,
    pub fit_next: bool,
    pub editing: Option<(ShapeId, String)>,
    /// Editing just began: `true` selects the whole text, `false` puts the caret at its end.
    pub edit_start: Option<bool>,
    pub cursor: Option<Point>,
    drag: Drag,
    drag_now: Point,
    drag_began: f64,
    scene: Scene,
    scene_key: Option<SceneKey>,
    version: u64,
    tiles: Tiles,
    textures: HashMap<(i64, i64), TextureHandle>,
    tex_key: (u64, u64),
    rect: Rect,
    /// Overlays drawn by other parts (AI preview, remote cursors): page polylines and a colour.
    pub overlays: Vec<(Vec<Point>, Color32, String)>,
    presented: Option<usize>,
    menu_open: bool,
    /// Dragging on the page selects by hand instead of with a rectangle.
    pub lasso: bool,
    /// What was in view before zooming in to edit a small text; `Some(None)`: no need to.
    before_edit: Option<Option<(Point, f64)>>,
    misspelt: Option<Misspelt>,
    /// When the last stroke of the pen ended, and its shape.
    last_stroke: Option<(f64, u64)>,
    /// The actions of the selected shape, for one state of the drawing.
    actions: Option<((u64, usize), Vec<serde_json::Value>)>,
}

impl Default for Canvas {
    fn default() -> Self {
        Canvas {
            tool: Tool::Pointer,
            origin: Point::new(-0.5, 9.0),
            scale: PX_PER_IN * 0.8,
            want_focus: true,
            fit_next: true,
            editing: None,
            edit_start: None,
            cursor: None,
            drag: Drag::None,
            drag_now: Point::ZERO,
            drag_began: 0.0,
            scene: Scene::default(),
            scene_key: None,
            version: 0,
            tiles: Tiles::default(),
            textures: HashMap::new(),
            tex_key: (0, 0),
            rect: Rect::NOTHING,
            menu_open: false,
            lasso: false,
            overlays: Vec::new(),
            presented: None,
            before_edit: None,
            misspelt: None,
            last_stroke: None,
            actions: None,
        }
    }
}

impl Canvas {
    pub fn rect(&self) -> Rect {
        self.rect
    }

    pub fn reset_textures(&mut self) {
        self.textures.clear();
        self.tex_key = (u64::MAX, u64::MAX);
    }

    pub fn to_screen(&self, p: Point) -> Pos2 {
        pos2(self.rect.min.x + ((p.x - self.origin.x) * self.scale) as f32, self.rect.min.y + ((self.origin.y - p.y) * self.scale) as f32)
    }
    pub fn to_page(&self, p: Pos2) -> Point {
        Point::new(self.origin.x + (p.x - self.rect.min.x) as f64 / self.scale, self.origin.y - (p.y - self.rect.min.y) as f64 / self.scale)
    }
    fn screen_rect(&self, r: PRect) -> Rect {
        Rect::from_two_pos(self.to_screen(Point::new(r.x0, r.y0)), self.to_screen(Point::new(r.x1, r.y1)))
    }
    /// Zooms keeping `anchor` (screen) fixed.
    pub fn zoom_at(&mut self, factor: f64, anchor: Pos2) {
        let before = self.to_page(anchor);
        self.scale = (self.scale * factor).clamp(2.0, 4000.0);
        let after = self.to_page(anchor);
        self.origin.x += before.x - after.x;
        self.origin.y += before.y - after.y;
    }
    pub fn zoom_by(&mut self, factor: f64) {
        let c = self.rect.center();
        self.zoom_at(factor, c);
    }
    #[cfg(test)]
    pub(crate) fn scene_look(&self) -> String {
        format!("{:?}", self.scene)
    }

    /// Puts a point of the page in the middle of the window.
    pub(crate) fn center_on(&mut self, p: Point) {
        let (w, h) = (f64::from(self.rect.width()), f64::from(self.rect.height()));
        self.origin = Point::new(p.x - w / 2.0 / self.scale, p.y + h / 2.0 / self.scale);
    }
    pub fn zoom_to(&mut self, scale: f64) {
        let f = scale / self.scale;
        self.zoom_by(f);
    }
    pub fn fit(&mut self, r: PRect) {
        if self.rect.width() < 10.0 || r.width() <= 0.0 {
            return;
        }
        let m = 30.0;
        let sx = (self.rect.width() as f64 - 2.0 * m) / r.width();
        let sy = (self.rect.height() as f64 - 2.0 * m) / r.height().max(1e-6);
        self.scale = sx.min(sy).clamp(2.0, 4000.0);
        self.origin =
            Point::new(r.center().x - self.rect.width() as f64 / 2.0 / self.scale, r.center().y + self.rect.height() as f64 / 2.0 / self.scale);
    }
}

fn grid_step(scale: f64) -> f64 {
    for s in [0.0625, 0.125, 0.25, 0.5, 1.0, 2.0, 5.0, 10.0, 20.0, 50.0] {
        if s * scale >= 14.0 {
            return s;
        }
    }
    100.0
}

fn snap(v: f64, step: f64) -> f64 {
    (v / step).round() * step
}

/// Pages with more shapes than this are not tried on: each try would take too long.
const MOST_PREVIEWED: usize = 600;

fn refresh_scene(app: &mut VisioApp) {
    let editing = app.canvas.editing.as_ref().map(|e| e.0);
    let key = (
        app.session.page,
        app.session.journal.len(),
        app.session.doc.next_id,
        editing,
        app.session.view.line_jumps,
        (app.session.doc.theme.name.clone(), app.session.doc.theme.variant),
        app.session.live.as_ref().map(|l| l.client.seq.wrapping_add(l.client.pending.len() as u64)).unwrap_or(0),
        app.ui.preview.as_ref().map(|(id, p)| format!("{id} {p} {:?}", app.session.selection)),
    );
    if app.canvas.scene_key.as_ref() == Some(&key) {
        return;
    }
    let Some(page) = app.session.page() else { return };
    let opts = SceneOptions { line_jumps: app.session.view.line_jumps, hide: editing.into_iter().collect(), ..SceneOptions::default() };
    // What the ribbon points at, tried on a copy of the drawing.
    let tried = app.ui.preview.clone().filter(|_| page.shapes.len() <= MOST_PREVIEWED).and_then(|(id, p)| {
        let mut s = visiocraft_engine::Session::with_document(app.session.doc.clone());
        s.page = app.session.page;
        s.selection.clone_from(&app.session.selection);
        s.run(&id, &p).ok()?;
        s.page().map(|page| build(&s.doc, page, &opts))
    });
    app.canvas.scene = tried.unwrap_or_else(|| build(&app.session.doc, page, &opts));
    app.canvas.scene_key = Some(key);
    app.canvas.version = app.canvas.version.wrapping_add(1);
}

fn paint_tiles(app: &mut VisioApp, ui: &Ui) {
    let c = &mut app.canvas;
    let key = (c.version, c.scale.to_bits());
    if key != c.tex_key {
        c.textures.clear();
        c.tex_key = key;
    }
    let tile_in = TILE as f64 / c.scale;
    let view = PRect::new(c.origin.x, c.origin.y - c.rect.height() as f64 / c.scale, c.origin.x + c.rect.width() as f64 / c.scale, c.origin.y);
    let (tx0, tx1) = ((view.x0 / tile_in).floor() as i64, (view.x1 / tile_in).floor() as i64);
    let (ty0, ty1) = ((-view.y1 / tile_in).floor() as i64, (-view.y0 / tile_in).floor() as i64);
    if (tx1 - tx0 + 1) * (ty1 - ty0 + 1) > 400 {
        return;
    }
    let painter = ui.painter_at(c.rect);
    for ty in ty0..=ty1 {
        for tx in tx0..=tx1 {
            let origin = Point::new(tx as f64 * tile_in, -(ty as f64) * tile_in);
            let min = c.to_screen(origin);
            let r = Rect::from_min_size(min, vec2(TILE as f32, TILE as f32));
            if !c.textures.contains_key(&(tx, ty)) {
                let Some(pm) = c.tiles.get(&c.scene, c.version, c.scale, tx, ty) else { continue };
                let img = egui::ColorImage::from_rgba_premultiplied([pm.width() as usize, pm.height() as usize], pm.data());
                let tex = ui.ctx().load_texture(format!("tile-{tx}-{ty}"), img, egui::TextureOptions::LINEAR);
                c.textures.insert((tx, ty), tex);
            }
            if let Some(tex) = c.textures.get(&(tx, ty)) {
                painter.image(tex.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            }
        }
    }
    if c.textures.len() > 500 {
        c.textures.clear();
    }
}

fn paint_page(app: &VisioApp, ui: &Ui, t: &Tokens) {
    let c = &app.canvas;
    let Some(page) = app.session.page() else { return };
    let painter = ui.painter_at(c.rect);
    let pr = if page.infinite { PRect::new(-1e4, -1e4, 1e4, 1e4) } else { PRect::new(0.0, 0.0, page.width, page.height) };
    let sr = c.screen_rect(pr);
    if !page.infinite {
        painter.rect_filled(sr.translate(vec2(2.0, 2.0)), 0.0, t.page_shadow);
    }
    painter.rect_filled(sr, 0.0, Color32::WHITE);
    if !page.infinite {
        painter.rect_stroke(sr, 0.0, Stroke::new(1.0, t.edge.gamma_multiply(0.6)), egui::StrokeKind::Outside);
    }
    if app.session.view.grid {
        let step = grid_step(c.scale);
        let view = PRect::new(c.origin.x, c.origin.y - c.rect.height() as f64 / c.scale, c.origin.x + c.rect.width() as f64 / c.scale, c.origin.y)
            .intersect(pr);
        let mut x = (view.x0 / step).ceil() * step;
        let mut n = 0;
        while x <= view.x1 && n < 600 {
            let major = ((x / step).round() as i64) % 4 == 0;
            let a = c.to_screen(Point::new(x, view.y0));
            let b = c.to_screen(Point::new(x, view.y1));
            painter.line_segment([a, b], Stroke::new(1.0, if major { t.grid } else { t.grid.linear_multiply(0.5) }));
            x += step;
            n += 1;
        }
        let mut y = (view.y0 / step).ceil() * step;
        n = 0;
        while y <= view.y1 && n < 600 {
            let major = ((y / step).round() as i64) % 4 == 0;
            let a = c.to_screen(Point::new(view.x0, y));
            let b = c.to_screen(Point::new(view.x1, y));
            painter.line_segment([a, b], Stroke::new(1.0, if major { t.grid } else { t.grid.linear_multiply(0.5) }));
            y += step;
            n += 1;
        }
    }
}

/// The margin of each sheet and, on a page of several, where one ends and the next begins.
fn paint_breaks(app: &VisioApp, ui: &Ui) {
    let Some(page) = app.session.page().filter(|p| !p.infinite) else { return };
    let c = &app.canvas;
    let painter = ui.painter_at(c.rect);
    let ink = Stroke::new(1.0, Color32::from_gray(0xBE));
    let (w, h) = page.auto_size.filter(|(w, h)| *w > 0.5 && *h > 0.5).unwrap_or((page.width, page.height));
    let count = |all: f64, one: f64| ((all / one).round() as i64).clamp(1, 60);
    let (nx, ny) = (count(page.width, w), count(page.height, h));
    if nx * ny > 1 {
        for i in 1..nx {
            let x = i as f64 * w;
            painter.extend(egui::Shape::dashed_line(&[c.to_screen(Point::new(x, 0.0)), c.to_screen(Point::new(x, page.height))], ink, 7.0, 5.0));
        }
        for i in 1..ny {
            let y = i as f64 * h;
            painter.extend(egui::Shape::dashed_line(&[c.to_screen(Point::new(0.0, y)), c.to_screen(Point::new(page.width, y))], ink, 7.0, 5.0));
        }
    }
    let m = MARGIN.min(page.width / 8.0).min(page.height / 8.0);
    let inner = PRect::new(m, m, page.width - m, page.height - m);
    painter.rect_stroke(c.screen_rect(inner), 0.0, ink, egui::StrokeKind::Middle);
}

/// The page's margin, in inches.
const MARGIN: f64 = 0.25;
/// Width of the rulers and of the scroll bar at the right.
pub(crate) const RULER_W: f32 = 17.0;
pub(crate) const SCROLL_W: f32 = 13.0;

/// Millimetres between the numbers of a ruler, so that they don't touch.
fn ruler_step(px_per_mm: f64) -> f64 {
    for s in [1.0, 2.0, 5.0, 10.0, 20.0, 50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0] {
        if s * px_per_mm >= 26.0 {
            return s;
        }
    }
    10_000.0
}

/// Rulers in millimetres from the page's lower left corner, with a mark where the pointer is.
fn paint_rulers(app: &VisioApp, ui: &Ui, area: Rect, t: &Tokens) {
    let c = &app.canvas;
    let top = Rect::from_min_max(pos2(c.rect.min.x, area.min.y), pos2(c.rect.max.x, c.rect.min.y));
    let left = Rect::from_min_max(pos2(area.min.x, c.rect.min.y), pos2(c.rect.min.x, c.rect.max.y));
    let ink = t.text_dim;
    let line = Stroke::new(1.0, ink.gamma_multiply(0.7));
    let whole = ui.painter_at(area);
    for r in [top, left, Rect::from_min_max(area.min, c.rect.min)] {
        whole.rect_filled(r, 0.0, t.panel);
    }
    whole.line_segment([top.left_bottom(), top.right_bottom()], line);
    whole.line_segment([left.right_top(), left.right_bottom()], line);
    let corner = area.min + (c.rect.min - area.min) / 2.0;
    whole.line_segment([pos2(corner.x, area.min.y + 2.0), pos2(corner.x, c.rect.min.y - 2.0)], line);
    whole.line_segment([pos2(area.min.x + 2.0, corner.y), pos2(c.rect.min.x - 2.0, corner.y)], line);
    let px = c.scale / 25.4;
    if !px.is_finite() || px <= 0.0 {
        return;
    }
    let step = ruler_step(px);
    let font = egui::FontId::proportional(9.5);
    let first = |mm: f64| (mm / step).floor() as i64 - 1;
    let start = first(c.origin.x * 25.4);
    let p = ui.painter_at(top);
    for i in 0..600 {
        let mm = (start + i) as f64 * step;
        let x = c.to_screen(Point::new(mm / 25.4, 0.0)).x;
        if x > top.max.x {
            break;
        }
        p.line_segment([pos2(x, top.min.y + 1.0), pos2(x, top.max.y)], line);
        let half = x + (step * px / 2.0) as f32;
        p.line_segment([pos2(half, top.max.y - 6.0), pos2(half, top.max.y)], line);
        p.text(pos2(x + 3.0, top.min.y + 7.0), egui::Align2::LEFT_CENTER, format!("{mm}"), font.clone(), ink);
    }
    let start = first(c.to_page(left.left_bottom()).y * 25.4);
    let p = ui.painter_at(left);
    for i in 0..600 {
        let mm = (start + i) as f64 * step;
        let y = c.to_screen(Point::new(0.0, mm / 25.4)).y;
        if y < left.min.y {
            break;
        }
        p.line_segment([pos2(left.min.x + 1.0, y), pos2(left.max.x, y)], line);
        let half = y - (step * px / 2.0) as f32;
        p.line_segment([pos2(left.max.x - 6.0, half), pos2(left.max.x, half)], line);
        // Read upwards, beside its line.
        let g = p.layout_no_wrap(format!("{mm}"), font.clone(), ink);
        let at = pos2(left.min.x + 1.0, y - 3.0);
        p.add(egui::epaint::TextShape::new(at, g, ink).with_angle(-std::f32::consts::FRAC_PI_2));
    }
    if let Some(at) = c.cursor.map(|q| c.to_screen(q)) {
        let mark = Stroke::new(1.0, t.blue);
        ui.painter_at(top).line_segment([pos2(at.x, top.min.y), pos2(at.x, top.max.y)], mark);
        ui.painter_at(left).line_segment([pos2(left.min.x, at.y), pos2(left.max.x, at.y)], mark);
    }
}

/// What can be scrolled along one axis, in inches: the page and the drawing with some room
/// around, and always what is in view.
fn extent(app: &VisioApp, vertical: bool) -> (f64, f64, f64, f64) {
    let c = &app.canvas;
    let (w, h) = (f64::from(c.rect.width().max(1.0)) / c.scale, f64::from(c.rect.height().max(1.0)) / c.scale);
    let page = app.session.page().map_or((1.0, 1.0), |p| (p.width, p.height));
    let b = c.scene.content_bounds().unwrap_or(PRect::new(0.0, 0.0, page.0, page.1));
    // Down is more on a vertical bar.
    let (from, len, lo, hi) =
        if vertical { (-c.origin.y, h, -(b.y1.max(page.1)), -(b.y0.min(0.0))) } else { (c.origin.x, w, b.x0.min(0.0), b.x1.max(page.0)) };
    let room = len * 0.5;
    ((lo - room).min(from), (hi + room).max(from + len), from, len)
}

/// A scroll bar of the drawing.
pub(crate) fn scroll_bar(app: &mut VisioApp, ui: &mut Ui, r: Rect, vertical: bool) {
    if app.canvas.rect.width() < 10.0 {
        return;
    }
    let d = bar(ui, r, vertical, extent(app, vertical));
    if vertical { app.canvas.origin.y -= d } else { app.canvas.origin.x += d }
}

/// A scroll bar: arrows at the ends and a thumb to drag. Takes the start and end of everything,
/// where what is seen begins and how long it is; returns how far to move.
pub(crate) fn bar(ui: &mut Ui, r: Rect, vertical: bool, (lo, hi, from, len): (f64, f64, f64, f64)) -> f64 {
    let t = Tokens::get(ui.ctx());
    let long = if vertical { r.height() } else { r.width() };
    if long < 60.0 {
        return 0.0;
    }
    let axis = |v: egui::Vec2| if vertical { v.y } else { v.x };
    let mut by = 0.0;
    let end = 14.0;
    let (track0, track) = (if vertical { r.min.y } else { r.min.x } + end, long - 2.0 * end);
    for (k, sign) in [(0.0, -1.0), (1.0, 1.0)] {
        let c = if vertical {
            pos2(r.center().x, r.min.y + end / 2.0 + k * (long - end))
        } else {
            pos2(r.min.x + end / 2.0 + k * (long - end), r.center().y)
        };
        let resp = ui.interact(Rect::from_center_size(c, vec2(end, end)), ui.scope_id().with(("scroll-end", vertical, sign as i32)), Sense::click());
        let d = 3.5 * sign;
        let tri = if vertical {
            vec![c + vec2(-4.0, -d), c + vec2(0.0, d), c + vec2(4.0, -d)]
        } else {
            vec![c + vec2(-d, -4.0), c + vec2(d, 0.0), c + vec2(-d, 4.0)]
        };
        ui.painter().add(egui::Shape::convex_polygon(tri, if resp.hovered() { t.icon } else { t.edge }, Stroke::NONE));
        if resp.clicked() {
            by = f64::from(sign) * len * 0.1;
        }
    }
    let k = f64::from(track) / (hi - lo).max(1e-6);
    let size = ((len * k) as f32).clamp(24.0, track);
    let at = track0 + (((from - lo) / (hi - lo - len).max(1e-6)).clamp(0.0, 1.0) as f32) * (track - size);
    let band = |a: f32, n: f32, thick: f32| {
        if vertical {
            Rect::from_center_size(pos2(r.center().x, a + n / 2.0), vec2(thick, n))
        } else {
            Rect::from_center_size(pos2(a + n / 2.0, r.center().y), vec2(n, thick))
        }
    };
    let resp = ui.interact(band(track0, track, 12.0), ui.scope_id().with(("scroll", vertical)), Sense::click_and_drag());
    let live = resp.hovered() || resp.dragged();
    ui.painter().rect_filled(band(at, size, 7.0), 3.5, if live { t.icon } else { t.edge });
    if resp.dragged() {
        let run = f64::from((track - size).max(1.0));
        by = f64::from(axis(resp.drag_delta())) / run * (hi - lo - len);
    } else if resp.clicked()
        && let Some(p) = resp.interact_pointer_pos()
    {
        let before = axis(p.to_vec2()) < at;
        by = if before { -len * 0.9 } else { len * 0.9 };
    }
    by
}

/// The page's whole width in the window, from its top.
pub fn fit_width(app: &mut VisioApp) {
    let Some((w, h)) = app.session.page().map(|p| (p.width, p.height)) else { return };
    let c = &mut app.canvas;
    let (cw, m) = (f64::from(c.rect.width()), 16.0);
    if cw < 60.0 || w <= 0.0 {
        return;
    }
    c.scale = ((cw - 2.0 * m) / w).clamp(2.0, 4000.0);
    c.origin = Point::new(-m / c.scale, h + m / c.scale);
}

/// Shapes under `p`, topmost first: candidates from the scene's item bounds (a cheap scan,
/// no cell lookups), then the precise test on those few.
fn hits(app: &VisioApp, p: Point) -> Vec<ShapeId> {
    let tol = 0.08;
    let mut cands: Vec<ShapeId> = Vec::new();
    for (item, b) in app.canvas.scene.items.iter().zip(&app.canvas.scene.bounds).rev() {
        if p.x >= b.x0 - tol && p.x <= b.x1 + tol && p.y >= b.y0 - tol && p.y <= b.y1 + tol {
            let id = item.shape();
            if !cands.contains(&id) {
                cands.push(id);
            }
            if cands.len() > 64 {
                break;
            }
        }
    }
    let Some(page) = app.session.page() else { return vec![] };
    // A text box answers in its whole area, not only on its letters.
    let texts = page.shapes.values().filter(|s| s.kind == ShapeKind::Text && !cands.contains(&s.id));
    let more: Vec<ShapeId> = texts.filter(|s| shape_bounds(&app.session.doc, page, s).contains(p)).map(|s| s.id).collect();
    if !more.is_empty() {
        cands.extend(more);
        let order: std::collections::HashMap<ShapeId, usize> = page.paint_order().into_iter().enumerate().map(|(i, id)| (id, i)).collect();
        cands.sort_by_key(|id| std::cmp::Reverse(order.get(id).copied()));
    }
    hit_test_among(app, page, p, &cands)
}

fn hit_test_among(app: &VisioApp, page: &visiocraft_engine::doc::Page, p: Point, cands: &[ShapeId]) -> Vec<ShapeId> {
    // Keep the paint order of the candidates (topmost first) and test each precisely.
    let doc = &app.session.doc;
    cands
        .iter()
        .copied()
        .filter(|id| {
            page.shape(*id).is_some_and(|s| {
                let b = shape_bounds(doc, page, s);
                if s.kind.is_one_d() {
                    return b.inflate(0.08, 0.08).contains(p) && hit_test_one(doc, page, s, p);
                }
                b.inflate(0.02, 0.02).contains(p)
            })
        })
        .collect()
}

fn hit_test_one(doc: &visiocraft_engine::doc::Document, page: &visiocraft_engine::doc::Page, s: &visiocraft_engine::doc::Shape, p: Point) -> bool {
    visiocraft_engine::doc::distance_to_path(&visiocraft_engine::doc::page_path(doc, page, s), p) < 0.06
}

/// The auto-connect arrows around the hovered shape (pointer tool): (shape, [(page point, dir)]).
fn auto_arrows(app: &VisioApp) -> Option<(ShapeId, Vec<(Point, &'static str)>)> {
    if !app.session.view.auto_connect || app.canvas.tool != Tool::Pointer || !matches!(app.canvas.drag, Drag::None) || app.canvas.editing.is_some() {
        return None;
    }
    let p = app.canvas.cursor?;
    let page = app.session.page()?;
    // The hovered shape, or the one whose arrow ring the pointer is in.
    let gap = 16.0 / app.canvas.scale;
    let within = |ring: f64| {
        page.paint_order().into_iter().rev().take(5000).find(|id| {
            page.shape(*id).is_some_and(|s| {
                !s.kind.is_one_d()
                    && s.parent.is_none()
                    && matches!(s.kind, ShapeKind::Shape)
                    && shape_bounds(&app.session.doc, page, s).inflate(ring, ring).contains(p)
            })
        })
    };
    // The shape under the pointer first: a close neighbour's arrows must not take its click.
    let id = match within(0.0) {
        Some(id) => id,
        // Over something else (a text, a note), no arrows at all.
        None if hits(app, p).iter().any(|h| page.shape(*h).is_some_and(|s| !s.kind.is_one_d())) => return None,
        None => within(gap * 1.6)?,
    };
    let r = shape_bounds(&app.session.doc, page, page.shape(id)?);
    let c = r.center();
    Some((
        id,
        vec![
            (Point::new(c.x, r.y1 + gap), "up"),
            (Point::new(r.x1 + gap, c.y), "right"),
            (Point::new(c.x, r.y0 - gap), "down"),
            (Point::new(r.x0 - gap, c.y), "left"),
        ],
    ))
}

const HANDLES: [(f64, f64); 8] = [(0.0, 1.0), (0.5, 1.0), (1.0, 1.0), (1.0, 0.5), (1.0, 0.0), (0.5, 0.0), (0.0, 0.0), (0.0, 0.5)];

fn handle_points(r: PRect) -> Vec<Point> {
    HANDLES.iter().map(|(fx, fy)| Point::new(r.x0 + r.width() * fx, r.y0 + r.height() * fy)).collect()
}

/// The shape under the pointer that shows its handles without being selected, if asked for.
fn hovered_handles(app: &VisioApp) -> Option<(ShapeId, PRect)> {
    if !app.ui.prefs.settings.more_handles || app.canvas.tool != Tool::Pointer || !matches!(app.canvas.drag, Drag::None) {
        return None;
    }
    let p = app.canvas.cursor?;
    let page = app.session.page()?;
    let ring = 7.0 / app.canvas.scale;
    page.paint_order().into_iter().rev().take(5000).find_map(|id| {
        let s = page.shape(id).filter(|s| !s.kind.is_one_d() && s.parent.is_none() && !app.session.selection.contains(&id))?;
        let r = shape_bounds(&app.session.doc, page, s);
        r.inflate(ring, ring).contains(p).then_some((id, r))
    })
}

/// The wavy line under a word that the spelling check doesn't know.
fn zigzag(p: &egui::Painter, at: Pos2, width: f32, ink: Color32) {
    let n = (width / 3.0) as usize;
    let line = (0..=n).map(|i| at + vec2(i as f32 * 3.0, if i % 2 == 0 { 0.0 } else { 2.5 })).collect();
    p.add(egui::Shape::line(line, Stroke::new(1.2, ink)));
}

/// Looks again at the texts of the page when the drawing changed.
fn check_spelling(app: &mut VisioApp) {
    let s = &app.ui.prefs.settings;
    if !s.check_typing || s.hide_errors {
        app.canvas.misspelt = None;
        return;
    }
    let state = (app.session.page, app.session.journal.len(), app.session.doc.next_id);
    if app.canvas.misspelt.as_ref().is_some_and(|m| (m.0, m.1, m.2) == state) {
        return;
    }
    let own = &app.session.doc.meta.dictionary;
    let bad = |t: &str| !t.trim().is_empty() && !visiocraft_engine::cmd::spell::check(t, &app.session.spell, own).is_empty();
    let list = app.session.page().map(|p| p.shapes.values().take(2000).filter(|s| bad(app.session.doc.text(s))).map(|s| s.id).collect());
    app.canvas.misspelt = Some((state.0, state.1, state.2, list.unwrap_or_default()));
}

#[cfg(test)]
pub(crate) fn refresh_for_tests(app: &mut VisioApp) {
    refresh_scene(app);
}

/// After the options change.
pub(crate) fn forget_spelling(app: &mut VisioApp) {
    app.canvas.misspelt = None;
}

fn selection_bounds(app: &VisioApp) -> Vec<(ShapeId, PRect, bool)> {
    let Some(page) = app.session.page() else { return vec![] };
    app.session.selection.iter().filter_map(|id| page.shape(*id).map(|s| (*id, shape_bounds(&app.session.doc, page, s), s.kind.is_one_d()))).collect()
}

/// The rotation handle: a disc with an arrow turning around it.
fn rotation_mark(p: &egui::Painter, c: Pos2, fill: Color32, ring: Stroke) {
    p.circle_filled(c, 7.0, fill);
    let at = |turn: f32| c + 7.0 * vec2((turn * std::f32::consts::TAU).cos(), (turn * std::f32::consts::TAU).sin());
    p.add(egui::Shape::line((2..=20).map(|i| at(i as f32 / 20.0 * 0.92 + 0.02)).collect(), ring));
    let tip = at(1.0);
    p.add(egui::Shape::convex_polygon(vec![tip + vec2(-4.0, -2.0), tip + vec2(4.0, -2.0), tip + vec2(0.0, 3.5)], ring.color, Stroke::NONE));
    p.circle_filled(c, 2.0, ring.color);
}

fn paint_overlays(app: &VisioApp, ui: &Ui, t: &Tokens) {
    let c = &app.canvas;
    let painter = ui.painter_at(c.rect);
    let Some(page) = app.session.page() else { return };
    let doc = &app.session.doc;
    // Hover outline and connection points.
    if let Some(p) = c.cursor
        && let Some(h) = hits(app, p).first().and_then(|id| page.shape(*id))
    {
        if !app.session.selection.contains(&h.id) && !h.kind.is_one_d() {
            painter.rect_stroke(
                c.screen_rect(shape_bounds(doc, page, h)).expand(1.0),
                2.0,
                Stroke::new(1.0, t.selection.linear_multiply(0.6)),
                egui::StrokeKind::Outside,
            );
        }
        if app.session.view.connection_points && matches!(c.tool, Tool::Connector | Tool::ConnectionPoint)
            || matches!(c.drag, Drag::Connect { .. } | Drag::EndPoint { .. })
        {
            for cp in connection_points(doc, page, h) {
                let s = c.to_screen(cp);
                painter.line_segment([s + vec2(-3.0, -3.0), s + vec2(3.0, 3.0)], Stroke::new(1.5, t.glue));
                painter.line_segment([s + vec2(-3.0, 3.0), s + vec2(3.0, -3.0)], Stroke::new(1.5, t.glue));
            }
        }
    }
    if let Some((_, r)) = hovered_handles(app) {
        for hp in handle_points(r) {
            let p = c.to_screen(hp);
            painter.circle_filled(p, 4.0, t.handle);
            painter.circle_stroke(p, 4.0, Stroke::new(1.2, Color32::from_gray(0x93)));
        }
    }
    if !app.ui.prefs.settings.hide_errors {
        for id in c.misspelt.iter().flat_map(|m| &m.3) {
            let Some(s) = page.shape(*id) else { continue };
            let r = c.screen_rect(shape_bounds(doc, page, s));
            zigzag(&painter, pos2(r.center().x - 9.0, r.max.y - 5.0), 18.0, t.red);
        }
    }
    // Auto-connect arrows.
    if let Some((_, arrows)) = auto_arrows(app) {
        for (pt, dir) in arrows {
            let q = c.to_screen(pt);
            let (a, b, d) = match dir {
                "up" => (vec2(-5.0, 3.0), vec2(5.0, 3.0), vec2(0.0, -5.0)),
                "down" => (vec2(-5.0, -3.0), vec2(5.0, -3.0), vec2(0.0, 5.0)),
                "left" => (vec2(3.0, -5.0), vec2(3.0, 5.0), vec2(-5.0, 0.0)),
                _ => (vec2(-3.0, -5.0), vec2(-3.0, 5.0), vec2(5.0, 0.0)),
            };
            painter.add(egui::Shape::convex_polygon(vec![q + a, q + d, q + b], t.selection.linear_multiply(0.75), Stroke::NONE));
        }
    }
    // Selection.
    let sel = selection_bounds(app);
    for (id, r, one_d) in &sel {
        let Some(s) = page.shape(*id) else { continue };
        if *one_d {
            for (end, glued) in [
                (Point::new(doc.num(s, "BeginX"), doc.num(s, "BeginY")), s.begin_glue.is_some()),
                (Point::new(doc.num(s, "EndX"), doc.num(s, "EndY")), s.end_glue.is_some()),
            ] {
                let p = c.to_screen(end);
                painter.rect_filled(Rect::from_center_size(p, vec2(8.0, 8.0)), 1.0, if glued { t.glue } else { t.handle });
                painter.rect_stroke(Rect::from_center_size(p, vec2(8.0, 8.0)), 1.0, Stroke::new(1.0, t.selection), egui::StrokeKind::Middle);
            }
            continue;
        }
        let sr = c.screen_rect(*r);
        let grey = Color32::from_gray(0x93);
        painter.rect_stroke(sr, 0.0, Stroke::new(1.0, grey), egui::StrokeKind::Outside);
        if sel.len() == 1 {
            let ring = Stroke::new(1.6, grey);
            for hp in handle_points(*r) {
                let p = c.to_screen(hp);
                painter.circle_filled(p, 5.0, t.handle);
                painter.circle_stroke(p, 5.0, ring);
            }
            let top = c.to_screen(Point::new(r.center().x, r.y1));
            let rot = top - vec2(0.0, 22.0);
            painter.line_segment([top, rot], Stroke::new(1.0, grey));
            rotation_mark(&painter, rot, t.handle, ring);
            for cp in control_points(doc, page, s) {
                let p = c.to_screen(cp);
                let d = [p + vec2(0.0, -6.0), p + vec2(6.0, 0.0), p + vec2(0.0, 6.0), p + vec2(-6.0, 0.0)];
                painter.add(egui::Shape::convex_polygon(
                    d.to_vec(),
                    Color32::from_rgb(0xF2, 0xC8, 0x11),
                    Stroke::new(1.0, Color32::from_rgb(0x6B, 0x55, 0x00)),
                ));
            }
        }
    }
    // Drags.
    match &c.drag {
        Drag::Rubber { start } => {
            let r = PRect::from_points(*start, c.drag_now);
            let sr = c.screen_rect(r);
            painter.rect_filled(sr, 0.0, t.selection.linear_multiply(0.12));
            painter.rect_stroke(sr, 0.0, Stroke::new(1.0, t.selection), egui::StrokeKind::Middle);
        }
        Drag::Lasso { pts } => {
            let mut line: Vec<Pos2> = pts.iter().map(|q| c.to_screen(*q)).collect();
            line.push(c.to_screen(c.drag_now));
            painter.add(egui::Shape::closed_line(line, Stroke::new(1.0, t.selection)));
        }
        Drag::Move { start, bounds, .. } => {
            let (dx, dy) = move_delta(app, *start, bounds);
            for b in bounds {
                let r = PRect::new(b.x0 + dx, b.y0 + dy, b.x1 + dx, b.y1 + dy);
                painter.rect_stroke(c.screen_rect(r), 0.0, Stroke::new(1.0, t.selection), egui::StrokeKind::Middle);
            }
            if let Some(g) = guide(app, bounds, dx, dy) {
                let (a, b) = (c.to_screen(g.0), c.to_screen(g.1));
                painter.line_segment([a, b], Stroke::new(1.0, t.guide));
            }
        }
        Drag::Connect { start, .. } => {
            painter.line_segment([c.to_screen(*start), c.to_screen(c.drag_now)], Stroke::new(1.5, t.selection));
        }
        Drag::Ink { pts } => {
            let line: Vec<Pos2> = pts.iter().map(|p| c.to_screen(*p)).collect();
            let (w, col) = if c.tool == Tool::Highlighter {
                (10.0, Color32::from_rgba_unmultiplied(255, 220, 0, 110))
            } else {
                (((app.ui.pen_width / 72.0 * c.scale) as f32).max(1.0), crate::ribbon::color32(&app.ui.pen_color))
            };
            painter.add(egui::Shape::line(line, Stroke::new(w, col)));
        }
        Drag::Outline { kind, pts } => paint_outline(c, &painter, kind, pts, Stroke::new(1.5, t.selection)),
        Drag::TextBlock { id, start } => {
            if let Some(s) = page.shape(*id) {
                let d = c.drag_now - *start;
                painter.rect_stroke(c.screen_rect(shape_bounds(doc, page, s) + d), 0.0, Stroke::new(1.0, t.guide), egui::StrokeKind::Middle);
            }
        }
        Drag::Frame { start } => {
            painter.rect_stroke(c.screen_rect(PRect::from_points(*start, c.drag_now)), 0.0, Stroke::new(1.0, t.text_dim), egui::StrokeKind::Middle);
        }
        Drag::Resize { orig, handle, .. } => {
            painter.rect_stroke(c.screen_rect(resized(*orig, *handle, c.drag_now)), 0.0, Stroke::new(1.0, t.selection), egui::StrokeKind::Middle);
        }
        _ => {}
    }
    // Comment markers at the top-right of their shapes.
    for cm in app.session.doc.comments.iter().filter(|x| x.page == app.session.page && !x.resolved && !app.ui.hide_comments) {
        let at = match cm.shape.and_then(|id| page.shape(id)) {
            Some(s) => {
                let b = shape_bounds(doc, page, s);
                Point::new(b.x1, b.y1)
            }
            None => Point::new(cm.at.0, cm.at.1),
        };
        let q = c.to_screen(at) + vec2(4.0, -4.0);
        let r = Rect::from_center_size(q, vec2(16.0, 13.0));
        painter.rect_filled(r, 3.0, Color32::from_rgb(0xF2, 0xC8, 0x11));
        painter.text(r.center(), egui::Align2::CENTER_CENTER, format!("{}", 1 + cm.replies.len()), egui::FontId::proportional(9.0), Color32::BLACK);
    }
    for (pts, col, label) in &c.overlays {
        let line: Vec<Pos2> = pts.iter().map(|p| c.to_screen(*p)).collect();
        if let Some(first) = line.first() {
            painter.text(*first + vec2(4.0, -10.0), egui::Align2::LEFT_BOTTOM, label, egui::FontId::proportional(11.0), *col);
        }
        painter.add(egui::Shape::closed_line(line, Stroke::new(1.5, *col)));
    }
}

/// An outline while it is drawn.
fn paint_outline(c: &Canvas, painter: &egui::Painter, kind: &str, pts: &[Point], ink: Stroke) {
    let Some(a) = pts.first() else { return };
    let r = c.screen_rect(PRect::from_points(*a, c.drag_now));
    match kind {
        "rectangle" => {
            painter.rect_stroke(r, 0.0, ink, egui::StrokeKind::Middle);
        }
        "ellipse" => {
            painter.add(egui::Shape::ellipse_stroke(r.center(), r.size() / 2.0, ink));
        }
        "freeform" => {
            painter.add(egui::Shape::line(pts.iter().map(|p| c.to_screen(*p)).collect(), ink));
        }
        _ => {
            painter.line_segment([c.to_screen(*a), c.to_screen(c.drag_now)], ink);
        }
    }
}

/// The grid-snapped move of a drag.
fn move_delta(app: &VisioApp, start: Point, bounds: &[PRect]) -> (f64, f64) {
    let c = &app.canvas;
    let (mut dx, mut dy) = (c.drag_now.x - start.x, c.drag_now.y - start.y);
    if app.session.view.snap
        && let Some(b) = bounds.first()
    {
        let step = grid_step(c.scale).max(0.0625);
        dx = snap(b.x0 + dx, step) - b.x0;
        dy = snap(b.y0 + dy, step) - b.y0;
    }
    if let Some(g) = guide_snap(app, bounds, dx, dy) {
        return g;
    }
    (dx, dy)
}

/// Snaps the dragged centre to another shape's centre line within 5 px.
fn guide_snap(app: &VisioApp, bounds: &[PRect], dx: f64, dy: f64) -> Option<(f64, f64)> {
    if !app.session.view.dynamic_grid || bounds.len() != 1 {
        return None;
    }
    let b = bounds.first()?;
    let c = Point::new(b.center().x + dx, b.center().y + dy);
    let tol = 5.0 / app.canvas.scale;
    let page = app.session.page()?;
    let mut out = (dx, dy);
    let mut hit = false;
    for s in page.shapes.values().filter(|s| s.parent.is_none() && !s.kind.is_one_d() && !app.session.selection.contains(&s.id)) {
        let o = shape_bounds(&app.session.doc, page, s).center();
        if (o.x - c.x).abs() < tol {
            out.0 = o.x - b.center().x;
            hit = true;
        }
        if (o.y - c.y).abs() < tol {
            out.1 = o.y - b.center().y;
            hit = true;
        }
    }
    hit.then_some(out)
}

fn guide(app: &VisioApp, bounds: &[PRect], dx: f64, dy: f64) -> Option<(Point, Point)> {
    if !app.session.view.guides {
        return None;
    }
    let b = bounds.first()?;
    let c = Point::new(b.center().x + dx, b.center().y + dy);
    let page = app.session.page()?;
    for s in page.shapes.values().filter(|s| s.parent.is_none() && !s.kind.is_one_d() && !app.session.selection.contains(&s.id)) {
        let o = shape_bounds(&app.session.doc, page, s).center();
        if (o.x - c.x).abs() < 1e-6 {
            return Some((o, c));
        }
        if (o.y - c.y).abs() < 1e-6 {
            return Some((o, c));
        }
    }
    None
}

fn resized(orig: PRect, handle: usize, p: Point) -> PRect {
    let (mut x0, mut y0, mut x1, mut y1) = (orig.x0, orig.y0, orig.x1, orig.y1);
    let (fx, fy) = HANDLES.get(handle).copied().unwrap_or((1.0, 0.0));
    if fx == 0.0 {
        x0 = p.x.min(x1 - 0.05);
    } else if fx == 1.0 {
        x1 = p.x.max(x0 + 0.05);
    }
    if fy == 0.0 {
        y0 = p.y.min(y1 - 0.05);
    } else if fy == 1.0 {
        y1 = p.y.max(y0 + 0.05);
    }
    PRect::new(x0, y0, x1, y1)
}

fn ids_json(ids: &[ShapeId]) -> Vec<u64> {
    ids.iter().map(|i| i.0).collect()
}

/// The nearest point of the grid, when shapes snap to it.
fn on_grid(app: &VisioApp, p: Point) -> Point {
    if !app.session.view.snap {
        return p;
    }
    let step = grid_step(app.canvas.scale).max(0.0625);
    Point::new(snap(p.x, step), snap(p.y, step))
}

/// A finished stroke of the pen or the highlighter.
fn add_stroke(app: &mut VisioApp, pts: &[Point], began: f64, ended: f64) {
    let flat: Vec<[f64; 2]> = pts.iter().map(|q| [q.x, q.y]).collect();
    let hl = app.canvas.tool == Tool::Highlighter;
    let mut p = json!({"points": flat, "highlighter": hl});
    // Strokes that follow each other sooner than this are one drawing.
    let wait = f64::from(10 - app.ui.prefs.settings.pen_speed.min(10)) * 0.15;
    let soon = app.canvas.last_stroke.filter(|(end, _)| app.ui.ink_auto && !hl && began - end <= wait && wait > 0.0).map(|x| x.1);
    let gather = !hl && !app.ui.ink_auto;
    if let Some(o) = p.as_object_mut().filter(|_| !hl) {
        o.insert("color".into(), json!(app.ui.pen_color));
        o.insert("width".into(), json!(app.ui.pen_width));
        // Until it is closed, every stroke goes into the same shape.
        if let Some(id) = app.ui.ink_open.filter(|id| gather && app.session.shape(ShapeId(*id)).is_some()) {
            o.insert("to".into(), json!(id));
        } else if let Some(id) = soon.filter(|id| app.session.shape(ShapeId(*id)).is_some()) {
            o.insert("to".into(), json!(id));
        }
    }
    if let Ok(v) = app.run("ink.add", p) {
        app.canvas.last_stroke = v.get("id").and_then(serde_json::Value::as_u64).filter(|_| !hl).map(|id| (ended, id));
        app.ui.ink_open = v.get("id").and_then(serde_json::Value::as_u64).filter(|_| gather);
    }
}

/// The text of a shape moves with the pointer; the shape stays.
fn move_text(app: &mut VisioApp, id: ShapeId, from: Point, to: Point) {
    let Some(page) = app.session.page() else { return };
    let Some(s) = page.shape(id) else { return };
    let back = transform(&app.session.doc, page, s).inverse();
    let d = back * to - back * from;
    let (w, h) = (app.session.doc.num(s, "Width"), app.session.doc.num(s, "Height"));
    let at = |cell: &str, middle: f64| if s.cells.contains_key(cell) { app.session.doc.num(s, cell) } else { middle };
    let (x, y) = (at("TxtPinX", w / 2.0) + d.x, at("TxtPinY", h / 2.0) + d.y);
    let _ = app.run("text.block", json!({"id": id.0, "x": x, "y": y}));
}

/// Begins a drag at page point `p`.
fn press(app: &mut VisioApp, p: Point, shift: bool) {
    let page_ok = app.session.page().is_some();
    if !page_ok {
        return;
    }
    let c = &app.canvas;
    let tol = 6.0 / c.scale;
    // Handles of the current selection first.
    let sel = selection_bounds(app);
    if sel.len() == 1
        && app.canvas.tool == Tool::Pointer
        && let Some((id, r, one_d)) = sel.first().copied()
    {
        let Some(page) = app.session.page() else { return };
        let Some(s) = page.shape(id) else { return };
        let doc = &app.session.doc;
        if one_d {
            for (begin, e) in
                [(true, Point::new(doc.num(s, "BeginX"), doc.num(s, "BeginY"))), (false, Point::new(doc.num(s, "EndX"), doc.num(s, "EndY")))]
            {
                if (e - p).hypot() < tol {
                    app.canvas.drag = Drag::EndPoint { id, begin };
                    return;
                }
            }
        } else {
            for (i, cp) in control_points(doc, page, s).iter().enumerate() {
                if (*cp - p).hypot() < tol {
                    app.canvas.drag = Drag::Control { id, index: i };
                    return;
                }
            }
            let rot = Point::new(r.center().x, r.y1 + 22.0 / app.canvas.scale);
            if (rot - p).hypot() < tol {
                app.canvas.drag = Drag::Rotate { id, center: r.center() };
                return;
            }
            for (i, hp) in handle_points(r).iter().enumerate() {
                if (*hp - p).hypot() < tol {
                    app.canvas.drag = Drag::Resize { id, handle: i, orig: r };
                    return;
                }
            }
        }
    }
    if let Some((id, r)) = hovered_handles(app)
        && let Some(i) = handle_points(r).iter().position(|hp| (*hp - p).hypot() < tol)
    {
        let _ = app.run("select.set", json!({"ids": [id.0]}));
        app.canvas.drag = Drag::Resize { id, handle: i, orig: r };
        return;
    }
    if app.canvas.tool == Tool::Pointer
        && let Some((id, arrows)) = auto_arrows(app)
        && let Some((_, dir)) = arrows.iter().find(|(pt, _)| (*pt - p).hypot() < 8.0 / app.canvas.scale)
    {
        let _ = app.run("connector.autoConnect", json!({"from": id.0, "direction": dir}));
        return;
    }
    let Some(page) = app.session.page() else { return };
    let hit = hits(app, p).first().copied();
    match app.canvas.tool {
        Tool::Pan => app.canvas.drag = Drag::Pan,
        Tool::Connector => {
            let shape_hit = hits(app, p).into_iter().find(|h| page.shape(*h).is_some_and(|s| !s.kind.is_one_d()));
            if let Some(h) = shape_hit {
                app.canvas.drag = Drag::Connect { from: h, start: p };
            }
        }
        Tool::Pen | Tool::Highlighter => app.canvas.drag = Drag::Ink { pts: vec![p] },
        Tool::Frame => app.canvas.drag = Drag::Frame { start: p },
        Tool::TextBlock => {
            if let Some(h) = hit {
                let _ = app.run("select.set", json!({"ids": [h.0]}));
                app.canvas.drag = Drag::TextBlock { id: h, start: p };
            }
        }
        Tool::ConnectionPoint => add_point(app, p),
        Tool::Rectangle | Tool::Ellipse | Tool::Line | Tool::Arc | Tool::Freeform => {
            if let Some(kind) = app.canvas.tool.outline() {
                let at = if kind == "freeform" { p } else { on_grid(app, p) };
                app.canvas.drag = Drag::Outline { kind, pts: vec![at] };
            }
        }
        Tool::Eraser => {
            if let Some(h) = hit.filter(|h| page.shape(*h).is_some_and(|s| s.kind == ShapeKind::Ink)) {
                let _ = app.run("shape.delete", json!({"ids": [h.0]}));
            }
        }
        Tool::Text | Tool::Sticky => {}
        Tool::Pointer
            if app.session.doc.board.voting
                && hit.is_some_and(|h| page.shape(h).is_some_and(|x| matches!(x.kind, ShapeKind::Sticky | ShapeKind::Card))) =>
        {
            if let Some(h) = hit {
                let _ = app.run("vote.cast", json!({"id": h.0}));
            }
        }
        Tool::Pointer => match hit.map(|h| if app.session.selection.contains(&h) { h } else { outermost(app, h) }) {
            Some(h) => {
                // Clicking inside a container's member picks the member (topmost hit).
                if shift {
                    let _ = app.run("select.set", json!({"ids": [h.0], "add": true}));
                } else if !app.session.selection.contains(&h) {
                    let _ = app.run("select.set", json!({"ids": [h.0]}));
                }
                let ids = app.session.selection.clone();
                let Some(page) = app.session.page() else { return };
                let bounds = ids.iter().filter_map(|i| page.shape(*i).map(|s| shape_bounds(&app.session.doc, page, s))).collect();
                app.canvas.drag = Drag::Move { start: p, ids, bounds };
            }
            None => {
                if !shift {
                    let _ = app.run("select.none", json!({}));
                }
                app.canvas.drag = if app.canvas.lasso { Drag::Lasso { pts: vec![p] } } else { Drag::Rubber { start: p } };
            }
        },
    }
}

/// The group a shape is in, the outer one if there are several; the shape itself out of groups.
fn outermost(app: &VisioApp, id: ShapeId) -> ShapeId {
    let up = |i: &ShapeId| app.session.shape(*i).and_then(|s| s.parent);
    std::iter::successors(Some(id), up).take(64).last().unwrap_or(id)
}

/// A click on a group already selected, or beside a part of it that is, goes to the part.
fn part_of_group(app: &VisioApp, p: Point) -> Option<ShapeId> {
    let hit = hits(app, p).first().copied()?;
    let group = outermost(app, hit);
    let inside = app.session.selection.iter().any(|s| outermost(app, *s) == group);
    (group != hit && inside && app.canvas.tool == Tool::Pointer).then_some(hit)
}

/// The connection point of `id` under the pointer, if any.
fn point_at(app: &VisioApp, id: ShapeId, p: Point) -> Option<usize> {
    let page = app.session.page()?;
    let tol = 7.0 / app.canvas.scale;
    let near = connection_points(&app.session.doc, page, page.shape(id)?).into_iter().enumerate().map(|(i, c)| (i, (c - p).hypot()));
    near.filter(|(_, d)| *d < tol).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(i, _)| i)
}

/// Ctrl+click with the connector tool: a new connection point where the pointer is, on the
/// shape's nearest side, that keeps its place when the shape changes size.
fn add_point(app: &mut VisioApp, p: Point) {
    let Some(id) = hits(app, p).into_iter().find(|h| app.session.shape(*h).is_some_and(|s| !s.kind.is_one_d())) else { return };
    let Some(page) = app.session.page() else { return };
    let Some(s) = page.shape(id) else { return };
    let (w, h) = (app.session.doc.num(s, "Width"), app.session.doc.num(s, "Height"));
    if w.abs() < 1e-6 || h.abs() < 1e-6 {
        return;
    }
    let q = transform(&app.session.doc, page, s).inverse() * p;
    let (mut fx, mut fy) = ((q.x / w).clamp(0.0, 1.0), (q.y / h).clamp(0.0, 1.0));
    let sides = [fx * w, (1.0 - fx) * w, fy * h, (1.0 - fy) * h];
    let nearest = sides.iter().copied().enumerate().min_by(|a, b| a.1.total_cmp(&b.1)).map(|(i, _)| i);
    match nearest {
        Some(0) => fx = 0.0,
        Some(1) => fx = 1.0,
        Some(2) => fy = 0.0,
        _ => fy = 1.0,
    }
    let cells = json!({"X": format!("=Width*{fx:.5}"), "Y": format!("=Height*{fy:.5}")});
    let _ = app.run("sheet.addRow", json!({"id": id.0, "section": "Connections", "cells": cells}));
}

/// A shape left over a connector goes in the middle of it, as one change with `since`.
fn split_connector(app: &mut VisioApp, id: u64, since: usize) {
    if !app.ui.prefs.settings.split_connectors {
        return;
    }
    let cut = app.session.run("connector.split", &json!({"shape": id})).ok();
    if cut.is_some_and(|v| v.get("connector").is_some_and(|c| !c.is_null())) {
        app.session.merge_undo_since(since, "Split connector");
    }
}

/// A freehand outline without the points closer than `tolerance` to the line that joins their
/// neighbours, each then moved `passes` times towards the middle of its neighbours.
fn smoothed(pts: &[Point], tolerance: f64, passes: u32) -> Vec<Point> {
    let mut out: Vec<Point> = Vec::with_capacity(pts.len());
    for (i, p) in pts.iter().enumerate() {
        let keep = match (out.last(), pts.get(i + 1)) {
            (Some(a), Some(b)) => {
                let d = *b - *a;
                let len = d.hypot();
                let off = if len > 1e-9 { ((p.x - a.x) * d.y - (p.y - a.y) * d.x).abs() / len } else { (*p - *a).hypot() };
                off > tolerance * 0.5 || (*p - *a).hypot() > 24.0 * tolerance.max(1e-3)
            }
            _ => true,
        };
        if keep {
            out.push(*p);
        }
    }
    for _ in 0..passes.min(4) {
        let old = out.clone();
        for (i, p) in out.iter_mut().enumerate() {
            if let (Some(a), Some(b)) = (i.checked_sub(1).and_then(|j| old.get(j)), old.get(i + 1)) {
                *p = Point::new((a.x + 2.0 * p.x + b.x) / 4.0, (a.y + 2.0 * p.y + b.y) / 4.0);
            }
        }
    }
    out
}

/// Ends a drag at page point `p`, issuing the command.
fn release(app: &mut VisioApp, p: Point, now: f64) {
    let drag = std::mem::take(&mut app.canvas.drag);
    let tiny = 3.0 / app.canvas.scale;
    let began = std::mem::replace(&mut app.canvas.drag_began, now);
    match drag {
        Drag::Move { start, ids, bounds } => {
            let (dx, dy) = move_delta(app, start, &bounds);
            if dx.abs() > tiny || dy.abs() > tiny {
                let since = app.session.undo_depth();
                let _ = app.run("shape.move", json!({"ids": ids_json(&ids), "dx": dx, "dy": dy}));
                if let [one] = ids.as_slice() {
                    split_connector(app, one.0, since);
                }
            }
        }
        Drag::Resize { id, handle, orig } => {
            let r = resized(orig, handle, p);
            let _ = app.run("shape.resize", json!({"ids": [id.0], "width": r.width(), "height": r.height()}));
            let _ = app.run("shape.setPosition", json!({"ids": [id.0], "x": r.center().x, "y": r.center().y}));
        }
        Drag::Rotate { id, center } => {
            let a = (p.y - center.y).atan2(p.x - center.x).to_degrees() - 90.0;
            let a = (a / 15.0).round() * 15.0;
            let _ = app.run("shape.rotate", json!({"ids": [id.0], "degrees": a}));
        }
        Drag::Control { id, index } => {
            let Some(page) = app.session.page() else { return };
            let Some(s) = page.shape(id) else { return };
            let local = transform(&app.session.doc, page, s).inverse() * p;
            let n = index + 1;
            let _ = app.run("shape.setCell", json!({"id": id.0, "name": format!("Controls.X{n}"), "value": local.x}));
            let _ = app.run("shape.setCell", json!({"id": id.0, "name": format!("Controls.Y{n}"), "value": local.y}));
        }
        Drag::Rubber { start } => {
            let r = PRect::from_points(start, p);
            if r.width() > tiny || r.height() > tiny {
                let _ = app.run("select.by", json!({"region": [r.x0, r.y0, r.x1, r.y1], "partial": app.ui.prefs.settings.select_partial}));
            }
        }
        Drag::Lasso { mut pts } => {
            pts.push(p);
            let flat: Vec<[f64; 2]> = pts.iter().map(|q| [q.x, q.y]).collect();
            if flat.len() > 2 {
                let _ = app.run("select.lasso", json!({"points": flat}));
            }
        }
        Drag::Connect { from, start } => {
            let Some(page) = app.session.page() else { return };
            let to = hits(app, p).into_iter().find(|h| *h != from && page.shape(*h).is_some_and(|s| !s.kind.is_one_d()));
            if let Some(to) = to {
                let (a, b) = (point_at(app, from, start), point_at(app, to, p));
                if let Ok(v) = app.run("connector.add", json!({"from": from.0, "to": to.0, "fromPoint": a, "toPoint": b}))
                    && let Some(id) = v.get("id").and_then(serde_json::Value::as_u64)
                {
                    // Selected, ready to be formatted.
                    let _ = app.run("select.set", json!({"ids": [id]}));
                }
            }
        }
        Drag::EndPoint { id, begin } => {
            let Some(page) = app.session.page() else { return };
            let end = if begin { "begin" } else { "end" };
            let to = hits(app, p).into_iter().find(|h| *h != id && page.shape(*h).is_some_and(|s| !s.kind.is_one_d()));
            match to {
                Some(to) => {
                    let point = point_at(app, to, p);
                    let _ = app.run("connector.glue", json!({"id": id.0, "end": end, "to": to.0, "point": point}));
                }
                None => {
                    let _ = app.run("connector.unglue", json!({"id": id.0, "end": end}));
                    let (xn, yn) = if begin { ("BeginX", "BeginY") } else { ("EndX", "EndY") };
                    let _ = app.run("shape.setCell", json!({"id": id.0, "name": xn, "value": p.x}));
                    let _ = app.run("shape.setCell", json!({"id": id.0, "name": yn, "value": p.y}));
                }
            }
        }
        Drag::Ink { pts } => {
            if pts.len() > 1 {
                add_stroke(app, &pts, began, now);
            }
        }
        Drag::TextBlock { id, start } => {
            if (p - start).hypot() > tiny {
                move_text(app, id, start, p);
            }
        }
        Drag::Outline { kind, mut pts } => {
            if kind != "freeform" {
                pts.truncate(1);
                pts.push(on_grid(app, p));
            }
            if kind == "freeform" {
                let s = &app.ui.prefs.settings;
                pts = smoothed(&pts, f64::from(s.precision) * 0.3 / app.canvas.scale, s.smoothing / 3);
            }
            let far = pts.first().is_some_and(|a| pts.iter().any(|b| (*a - *b).hypot() > tiny));
            if far {
                let flat: Vec<[f64; 2]> = pts.iter().map(|q| [q.x, q.y]).collect();
                let _ = app.run("shape.draw", json!({"kind": kind, "points": flat}));
            }
        }
        Drag::Frame { start } => {
            let r = PRect::from_points(start, p);
            if r.width() > 0.3 && r.height() > 0.3 {
                let _ = app.run(
                    "shape.add",
                    json!({"master": "board.frame", "x": r.center().x, "y": r.center().y, "width": r.width(), "height": r.height()}),
                );
                app.canvas.tool = Tool::Pointer;
            }
        }
        Drag::Pan | Drag::None => {}
    }
}

/// A click without a drag (tools that place things).
fn click(app: &mut VisioApp, p: Point) {
    match app.canvas.tool {
        Tool::Text => {
            if let Ok(v) = app.run("shape.add", json!({"master": "basic.text", "x": p.x, "y": p.y, "text": ""}))
                && let Some(id) = v.get("id").and_then(serde_json::Value::as_u64)
            {
                app.canvas.editing = Some((ShapeId(id), String::new()));
                app.canvas.edit_start = Some(false);
            }
            app.canvas.tool = Tool::Pointer;
        }
        Tool::Sticky => {
            let color = app.ui.sticky_color.clone();
            if let Ok(v) = app.run("shape.add", json!({"master": "board.sticky", "x": p.x, "y": p.y, "text": ""}))
                && let Some(id) = v.get("id").and_then(serde_json::Value::as_u64)
            {
                let _ = app.run("format.fill", json!({"ids": [id], "color": color}));
                app.canvas.editing = Some((ShapeId(id), String::new()));
                app.canvas.edit_start = Some(false);
            }
        }
        _ => {}
    }
}

fn start_editing(app: &mut VisioApp, id: ShapeId) {
    let Some(s) = app.session.shape(id) else { return };
    if !s.kind.is_one_d()
        && !matches!(s.kind, ShapeKind::Shape | ShapeKind::Sticky | ShapeKind::Card | ShapeKind::Text | ShapeKind::Container | ShapeKind::Frame)
    {
        return;
    }
    let text = app.session.doc.text(s).to_string();
    app.canvas.editing = Some((id, text));
    app.canvas.edit_start = Some(true);
}

pub(crate) fn commit_editing(app: &mut VisioApp) {
    if let Some((id, text)) = app.canvas.editing.take() {
        let old = app.session.shape(id).map(|s| app.session.doc.text(s).to_string());
        if old.as_deref() != Some(text.as_str()) {
            let text = app.ui.prefs.settings.corrected(&text);
            let _ = app.run("shape.setText", json!({"id": id.0, "text": text}));
        }
    }
}

fn text_editor(app: &mut VisioApp, ui: &mut Ui) {
    let Some((id, _)) = app.canvas.editing.clone() else { return };
    let Some(page) = app.session.page() else { return };
    let Some(s) = page.shape(id) else {
        app.canvas.editing = None;
        return;
    };
    if app.canvas.before_edit.is_none() {
        // Too small to read: nearer while it is edited.
        let least = f64::from(app.ui.prefs.settings.edit_zoom);
        let shown = app.session.doc.num(s, "Char.Size") * app.canvas.scale * 72.0 / PX_PER_IN;
        let small = least > 0.0 && shown > 0.0 && shown < least - 0.05;
        app.canvas.before_edit = Some(small.then_some((app.canvas.origin, app.canvas.scale)));
        if small {
            let at = shape_bounds(&app.session.doc, page, s).center();
            app.canvas.zoom_to(app.canvas.scale * (least + 2.0) / shown);
            app.canvas.center_on(at);
        }
    }
    let mut r = app.canvas.screen_rect(shape_bounds(&app.session.doc, page, s));
    if r.width() < 120.0 {
        r = Rect::from_center_size(r.center(), vec2(120.0, r.height().max(40.0)));
    }
    let size = (app.session.doc.num(s, "Char.Size") * app.canvas.scale).clamp(9.0, 48.0) as f32;
    // As the shape shows it, so the text stays put when editing ends.
    let align = match app.session.doc.num(s, "Para.HorzAlign").round() as i64 {
        0 => egui::Align2::LEFT_TOP,
        2 => egui::Align2::RIGHT_TOP,
        _ => egui::Align2::CENTER_TOP,
    };
    let editor = egui::Id::unique("shape-text-editor");
    if let (Some(all), Some((_, text))) = (app.canvas.edit_start, &app.canvas.editing) {
        // The caret starts anew for each shape: at the end of what is being typed, or with
        // the whole text selected when an existing one is opened.
        use egui::text::{CCursor, CCursorRange};
        let end = CCursor::new(text.chars().count());
        let mut state = egui::TextEdit::load_state(ui.ctx(), editor).unwrap_or_default();
        state.cursor.set_char_range(Some(if all { CCursorRange::two(CCursor::new(0), end) } else { CCursorRange::one(end) }));
        state.store(ui.ctx(), editor);
        // A field without the focus forgets its selection: again until it has it.
        if ui.memory(|m| m.has_focus(editor)) {
            app.canvas.edit_start = None;
        }
    }
    let mut commit = false;
    egui::Area::new(ui.scope_id().with("text-edit")).fixed_pos(r.min).order(egui::Order::Foreground).show(ui.ctx(), |ui| {
        ui.set_width(r.width());
        // The page is white in the dark theme too.
        *ui.visuals_mut() = egui::Visuals::light();
        let enter = app.ui.prefs.settings.enter_commits;
        // Before the field takes it for a new line (Shift+Enter still makes one).
        if enter && ui.input_mut(|i| i.modifiers.is_none() && i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)) {
            commit = true;
        }
        let (rules, own) = (app.session.spell.clone(), app.session.doc.meta.dictionary.clone());
        let marks = app.ui.prefs.settings.check_typing && !app.ui.prefs.settings.hide_errors;
        let red = Color32::from_rgb(0xC4, 0x2B, 0x1C);
        let mut lay = |ui: &Ui, text: &dyn egui::TextBuffer, wrap: f32| {
            let text = text.as_str();
            let ink = ui.visuals().widgets.inactive.text_color();
            let plain = egui::text::TextFormat::simple(egui::FontId::proportional(size), ink);
            let wrong = egui::text::TextFormat { underline: Stroke::new(1.5, red), ..plain.clone() };
            let mut job = egui::text::LayoutJob { wrap: egui::text::TextWrapping::wrap_at_width(wrap), halign: align.x(), ..Default::default() };
            let list = if marks { visiocraft_engine::cmd::spell::check(text, &rules, &own) } else { Vec::new() };
            let mut at = 0;
            for m in list {
                if let (Some(before), Some(word)) = (text.get(at..m.range.start), text.get(m.range.clone())) {
                    job.append(before, 0.0, plain.clone());
                    job.append(word, 0.0, wrong.clone());
                    at = m.range.end;
                }
            }
            job.append(text.get(at..).unwrap_or(""), 0.0, plain);
            ui.fonts_mut(|f| f.layout_job(job))
        };
        if let Some((_, text)) = app.canvas.editing.as_mut() {
            let te = egui::TextEdit::multiline(text).id(editor).layouter(&mut lay).desired_width(r.width()).desired_rows(2).align(align);
            let resp = ui.add(te);
            resp.request_focus();
            // Escape ends the edit; what was typed stays (Ctrl+Z takes it back).
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                commit = true;
            }
            if ui.input(|i| i.key_pressed(egui::Key::Enter) && (i.modifiers.command || i.modifiers.ctrl)) {
                commit = true;
            }
            if resp.lost_focus() {
                commit = true;
            }
        }
    });
    if commit {
        commit_editing(app);
    }
    if commit {
        // The keyboard goes back to the drawing (F2, arrows, Del, typing).
        app.canvas.want_focus = !ui.input(|i| i.pointer.any_down());
    }
}

/// The next or previous page.
fn step_page(app: &mut VisioApp, by: isize) -> Result<serde_json::Value, String> {
    let pages: Vec<u32> = app.session.doc.pages.iter().map(|p| p.id).collect();
    let at = pages.iter().position(|p| *p == app.session.page).unwrap_or(0);
    let Some(id) = at.checked_add_signed(by).and_then(|i| pages.get(i)) else { return Ok(json!({})) };
    app.canvas.fit_next = true;
    app.run("page.select", json!({"id": id}))
}

/// One topic of a mind map is selected.
fn on_topic(app: &VisioApp) -> bool {
    app.session.selection.len() == 1
        && app.selected().and_then(|id| app.session.shape(id)).and_then(|s| app.session.doc.master_of(s)).is_some_and(|m| m.id.starts_with("mind."))
}

fn keyboard(app: &mut VisioApp, ui: &Ui) {
    if app.canvas.editing.is_some() {
        return;
    }
    let events = ui.input(|i| i.events.clone());
    let step = if app.session.view.snap { grid_step(app.canvas.scale).max(0.0625) } else { 1.0 / 32.0 };
    for e in events {
        match e {
            egui::Event::Key { key, pressed: true, modifiers, .. } => {
                let cmd = modifiers.command || modifiers.ctrl;
                let sel = ids_json(&app.session.selection);
                if app.session.view.presenting.is_some() {
                    let _ = match key {
                        egui::Key::ArrowRight | egui::Key::Space | egui::Key::PageDown => app.run("present.next", json!({})),
                        egui::Key::ArrowLeft | egui::Key::PageUp => app.run("present.prev", json!({})),
                        egui::Key::Escape => app.run("present.stop", json!({})),
                        _ => Ok(json!({})),
                    };
                    continue;
                }
                let r = match (key, cmd, modifiers.shift) {
                    (egui::Key::Delete | egui::Key::Backspace, false, _) if !sel.is_empty() => app.run("shape.delete", json!({})),
                    (egui::Key::Z, true, false) => app.run("edit.undo", json!({})),
                    (egui::Key::Z, true, true) | (egui::Key::Y, true, _) => app.run("edit.redo", json!({})),
                    (egui::Key::D, true, _) => app.run("shape.duplicate", json!({})),
                    (egui::Key::A, true, _) => app.run("select.all", json!({})),
                    (egui::Key::G, true, false) => app.run("arrange.group", json!({})),
                    (egui::Key::G, true, true) | (egui::Key::U, true, true) => app.run("arrange.ungroup", json!({})),
                    (egui::Key::F, true, true) => app.run("arrange.bringToFront", json!({})),
                    (egui::Key::B, true, true) => app.run("arrange.sendToBack", json!({})),
                    (egui::Key::F | egui::Key::H, true, false) => app.run("ui.find", json!({})),
                    (egui::Key::K, true, false) => app.run("ui.link", json!({})),
                    (egui::Key::B, true, false) => app.run("ui.fontToggle", json!({"what": "bold"})),
                    (egui::Key::I, true, false) => app.run("ui.fontToggle", json!({"what": "italic"})),
                    (egui::Key::U, true, false) => app.run("ui.fontToggle", json!({"what": "underline"})),
                    (egui::Key::F5, false, _) => app.run("present.start", json!({})),
                    (egui::Key::PageDown, true, _) => step_page(app, 1),
                    (egui::Key::PageUp, true, _) => step_page(app, -1),
                    (egui::Key::N, false, false) if sel.is_empty() => app.run("ui.tool", json!({"tool": "sticky"})),
                    // On a mind map, Tab adds a branch to the selected topic.
                    (egui::Key::Tab, false, false) if on_topic(app) => app.run("mindmap.addTopic", json!({})),
                    (egui::Key::Escape, _, _) => {
                        let _ = app.run("ui.tool", json!({"tool": "pointer"}));
                        app.run("select.none", json!({}))
                    }
                    (egui::Key::Tab, false, back) => {
                        let r = app.run("select.next", json!({"back": back}));
                        if let Ok(v) = &r {
                            app.ui.status = v.get("description").and_then(serde_json::Value::as_str).unwrap_or("").to_string();
                        }
                        r
                    }
                    (egui::Key::F2, _, _) => {
                        if let Some(id) = app.selected() {
                            start_editing(app, id);
                        }
                        Ok(json!({}))
                    }
                    (egui::Key::ArrowLeft, false, _) if !sel.is_empty() => app.run("shape.move", json!({"dx": -step, "dy": 0})),
                    (egui::Key::ArrowRight, false, _) if !sel.is_empty() => app.run("shape.move", json!({"dx": step, "dy": 0})),
                    (egui::Key::ArrowUp, false, _) if !sel.is_empty() => app.run("shape.move", json!({"dx": 0, "dy": step})),
                    (egui::Key::ArrowDown, false, _) if !sel.is_empty() => app.run("shape.move", json!({"dx": 0, "dy": -step})),
                    (egui::Key::Plus | egui::Key::Equals, true, _) => app.run("ui.zoom", json!({"by": 1.25})),
                    (egui::Key::Minus, true, _) => app.run("ui.zoom", json!({"by": 0.8})),
                    _ => Ok(json!({})),
                };
                let _ = r;
            }
            // The system turns Ctrl+C, X and V into these, never into keys.
            egui::Event::Copy => {
                let _ = app.run("edit.copy", json!({}));
            }
            egui::Event::Cut => {
                let _ = app.run("edit.cut", json!({}));
            }
            egui::Event::Paste(t) => app.paste_text(&t),
            // Typing on a selected shape starts editing its text (as in Visio).
            egui::Event::Text(t) if app.session.selection.len() == 1 && (app.canvas.editing.is_some() || !t.trim().is_empty()) => {
                // Two letters may come in the same frame.
                if let Some((_, text)) = app.canvas.editing.as_mut() {
                    text.push_str(&t);
                } else if let Some(id) = app.selected() {
                    app.canvas.editing = Some((id, t));
                    app.canvas.edit_start = Some(false);
                }
            }
            _ => {}
        }
    }
}

/// A right click acts on the shape under the pointer.
fn right_click(app: &mut VisioApp, resp: &egui::Response) {
    if resp.secondary_clicked()
        && let Some(p) = resp.interact_pointer_pos()
    {
        commit_editing(app);
        let pt = app.canvas.to_page(p);
        match hits(app, pt).first().copied() {
            Some(h) if !app.session.selection.iter().any(|s| *s == h || *s == outermost(app, h)) => {
                let _ = app.run("select.set", json!({"ids": [outermost(app, h).0]}));
            }
            Some(_) => {}
            None => {
                let _ = app.run("select.none", json!({}));
            }
        }
    }
}

/// What the window shows after opening a page, asking for it or changing the slide.
fn fit_view(app: &mut VisioApp, first: bool) {
    if app.canvas.fit_next || first {
        app.canvas.fit_next = false;
        let r = app.session.page().map(|p| {
            if p.infinite {
                app.canvas.scene.content_bounds().unwrap_or(PRect::new(0.0, 0.0, p.width, p.height))
            } else {
                PRect::new(0.0, 0.0, p.width, p.height)
            }
        });
        refresh_scene(app);
        let r = r.map(|r| if app.session.page().is_some_and(|p| p.infinite) { app.canvas.scene.content_bounds().unwrap_or(r) } else { r });
        if let Some(r) = r {
            app.canvas.fit(r);
        }
    }
    if let Some(i) = app.session.view.presenting
        && app.canvas.presented != Some(i)
    {
        app.canvas.presented = Some(i);
        if let Some((_, _, r)) = visiocraft_engine::cmd::board::slides(&app.session).get(i) {
            app.canvas.fit(*r);
        }
    }
    if app.session.view.presenting.is_none() {
        app.canvas.presented = None;
    }
}

/// With the option for it, zooming keeps the selection in the middle.
pub(crate) fn before_zoom(app: &mut VisioApp) -> bool {
    let all = selection_bounds(app);
    let Some(r) = all.iter().map(|b| b.1).reduce(|a, b| a.union(b)).filter(|_| app.ui.prefs.settings.center_zoom) else { return false };
    app.canvas.center_on(r.center());
    true
}

/// The wheel moves the page and, with Ctrl or a pinch, zooms on the pointer.
fn scroll_and_zoom(app: &mut VisioApp, ui: &Ui, resp: &egui::Response, pointer: Option<Pos2>) {
    if resp.hovered() {
        let (scroll, zoom, cmd) = ui.input(|i| (i.smooth_scroll_delta, i.zoom_delta(), i.modifiers.command || i.modifiers.ctrl));
        // The wheel alone zooms if it was asked for; then Ctrl moves the page.
        let wheel = app.ui.prefs.settings.wheel_zoom;
        let zooms = zoom != 1.0 || (cmd != wheel && scroll.y != 0.0);
        if let Some(p) = pointer.map(|p| if zooms && before_zoom(app) { app.canvas.rect.center() } else { p }) {
            if zoom != 1.0 {
                app.canvas.zoom_at(zoom as f64, p);
            } else if cmd != wheel && scroll.y != 0.0 {
                app.canvas.zoom_at((1.0 + scroll.y as f64 * 0.002).clamp(0.5, 2.0), p);
            } else if scroll != egui::Vec2::ZERO {
                app.canvas.origin.x -= scroll.x as f64 / app.canvas.scale;
                app.canvas.origin.y += scroll.y as f64 / app.canvas.scale;
            }
        }
    }
}

/// Drags and clicks on the drawing with the current tool.
fn draw_and_press(app: &mut VisioApp, ui: &Ui, resp: &egui::Response) {
    if resp.drag_started_by(egui::PointerButton::Primary)
        && let Some(p) = resp.interact_pointer_pos()
    {
        commit_editing(app);
        let shift = ui.input(|i| i.modifiers.shift);
        // Where the button went down: a slow drag is only told from a click some points later,
        // and a handle or a short gap would be missed by then.
        let start = app.canvas.to_page(ui.input(|i| i.pointer.press_origin()).unwrap_or(p));
        app.canvas.drag_now = app.canvas.to_page(p);
        app.canvas.drag_began = ui.input(|i| i.time);
        press(app, start, shift);
    }
    if resp.dragged()
        && let Drag::Ink { pts } | Drag::Lasso { pts } | Drag::Outline { kind: "freeform", pts } = &mut app.canvas.drag
    {
        let now = app.canvas.drag_now;
        if pts.last().is_none_or(|l| (*l - now).hypot() > 1.5 / app.canvas.scale) && pts.len() < 20_000 {
            pts.push(now);
        }
    }
    if resp.drag_stopped() {
        let now = app.canvas.drag_now;
        release(app, now, ui.input(|i| i.time));
    }
    if resp.clicked()
        && let Some(p) = resp.interact_pointer_pos()
    {
        commit_editing(app);
        let pt = app.canvas.to_page(p);
        if matches!(app.canvas.tool, Tool::Text | Tool::Sticky) {
            click(app, pt);
        } else {
            let (shift, ctrl) = ui.input(|i| (i.modifiers.shift, i.modifiers.command || i.modifiers.ctrl));
            if ctrl && app.canvas.tool == Tool::Connector {
                add_point(app, pt);
            } else {
                let part = part_of_group(app, pt).filter(|_| !shift);
                press(app, pt, shift);
                if let Some(id) = part {
                    let _ = app.run("select.set", json!({"ids": [id.0]}));
                }
            }
            if let Drag::Outline { kind, .. } = app.canvas.drag
                && kind != "freeform"
            {
                // Without a drag, one of a usual size.
                let (w, h) = (1.0, if kind == "line" { 0.0 } else { 0.75 });
                let points = [[pt.x - w / 2.0, pt.y - h / 2.0], [pt.x + w / 2.0, pt.y + h / 2.0]];
                let _ = app.run("shape.draw", json!({"kind": kind, "points": points}));
            }
            app.canvas.drag = Drag::None;
        }
        app.canvas.want_focus = true;
    }
    if resp.double_clicked()
        && let Some(p) = resp.interact_pointer_pos()
    {
        let pt = app.canvas.to_page(p);
        if let Some(h) = hits(app, pt).first().copied() {
            start_editing(app, h);
        }
    }
}

/// Draws the canvas and handles its input.
pub fn show(app: &mut VisioApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    let (area, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
    let presenting = app.session.view.presenting.is_some();
    // Rulers at the top and the left, a scroll bar at the right (the other is beside the tabs).
    let ruler = if app.session.view.rulers && !presenting { RULER_W } else { 0.0 };
    let bar = if presenting { 0.0 } else { SCROLL_W };
    let rect = Rect::from_min_max(area.min + vec2(ruler, ruler), pos2(area.max.x - bar, area.max.y));
    let resp = ui.interact(rect, ui.scope_id().with("drawing"), Sense::click_and_drag());
    let first = app.canvas.rect == Rect::NOTHING;
    app.canvas.rect = rect;
    if !presenting {
        workspace(ui, area, &t);
    }
    fit_view(app, first);
    if app.canvas.want_focus {
        resp.request_focus();
        app.canvas.want_focus = false;
    }
    if app.canvas.editing.is_none()
        && let Some(Some((origin, scale))) = app.canvas.before_edit.take()
    {
        (app.canvas.origin, app.canvas.scale) = (origin, scale);
    }
    check_spelling(app);
    refresh_scene(app);
    paint_page(app, ui, &t);
    if app.session.view.page_breaks && !presenting {
        paint_breaks(app, ui);
    }
    paint_tiles(app, ui);
    // Input.
    let pointer = ui.input(|i| i.pointer.hover_pos());
    app.canvas.cursor = pointer.filter(|p| rect.contains(*p)).map(|p| app.canvas.to_page(p));
    scroll_and_zoom(app, ui, &resp, pointer);
    if let Some(p) = pointer {
        app.canvas.drag_now = app.canvas.to_page(p);
    }
    let middle = ui.input(|i| i.pointer.middle_down());
    if middle || (resp.dragged() && matches!(app.canvas.drag, Drag::Pan)) {
        let d = ui.input(|i| i.pointer.delta());
        app.canvas.origin.x -= d.x as f64 / app.canvas.scale;
        app.canvas.origin.y += d.y as f64 / app.canvas.scale;
    }
    draw_and_press(app, ui, &resp);
    // Drops from the shapes panel.
    if let Some(payload) = resp.dnd_release_payload::<MasterDrag>()
        && let Some(p) = pointer
    {
        let pt = app.canvas.to_page(p);
        let step = if app.session.view.snap { grid_step(app.canvas.scale).max(0.0625) } else { 1e-9 };
        let since = app.session.undo_depth();
        if let Ok(v) = app.run("shape.add", json!({"master": payload.0, "x": snap(pt.x, step), "y": snap(pt.y, step)}))
            && let Some(id) = v.get("id").and_then(serde_json::Value::as_u64)
        {
            split_connector(app, id, since);
        }
        app.canvas.want_focus = true;
    }
    right_click(app, &resp);
    let clear = egui::Frame::NONE.inner_margin(2.0);
    let close = egui::PopupCloseBehavior::CloseOnClickOutside;
    let menu = egui::Popup::context_menu(&resp).frame(clear).close_behavior(close).show(|ui| context_menu(app, ui)).is_some();
    app.canvas.menu_open = menu;
    // With a menu open the letters are its access keys.
    if resp.has_focus() && !menu && !egui::Popup::is_any_open(ui.ctx()) {
        // Keep Tab and the arrows on the canvas (shape navigation and nudging).
        ui.memory_mut(|m| {
            m.set_focus_lock_filter(resp.id, egui::EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: true, escape: false })
        });
        keyboard(app, ui);
    }
    // Screen readers: the canvas announces the selection.
    let spoken = match app.selected() {
        Some(id) => visiocraft_engine::cmd::visio::describe(&app.session, id),
        None => crate::i18n::tl("Drawing canvas").to_string(),
    };
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, spoken.clone()));
    paint_overlays(app, ui, &t);
    if app.session.view.pan_zoom {
        pan_zoom_window(app, ui);
    }
    if !presenting {
        if ruler > 0.0 {
            paint_rulers(app, ui, area, &t);
        }
        let side = Rect::from_min_max(pos2(rect.max.x, rect.min.y), area.max);
        scroll_bar(app, ui, side, true);
        screen_tip(app, &resp);
    }
    mini_toolbar(app, ui);
    action_tag(app, ui);
    text_editor(app, ui);
}

/// The surface around the page: one colour fading into another.
fn workspace(ui: &Ui, r: Rect, t: &Tokens) {
    let mut m = egui::Mesh::default();
    let mix = t.canvas.lerp_to_gamma(t.canvas_low, 0.35);
    for (p, c) in [(r.left_top(), mix), (r.right_top(), t.canvas), (r.right_bottom(), mix), (r.left_bottom(), t.canvas_low)] {
        m.colored_vertex(p, c);
    }
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    ui.painter_at(r).add(egui::Shape::mesh(m));
}

/// The text someone gave to a shape for when the pointer rests on it.
fn screen_tip(app: &VisioApp, resp: &egui::Response) {
    if !app.ui.prefs.settings.other_tips || app.canvas.editing.is_some() || !matches!(app.canvas.drag, Drag::None) {
        return;
    }
    let Some(s) = app.canvas.cursor.and_then(|p| hits(app, p).first().copied()).and_then(|id| app.session.shape(id)) else { return };
    let text = app.session.doc.value(s, "Comment").text();
    // A shape without one gives the zero of an empty cell.
    if !matches!(text.trim(), "" | "0") {
        resp.clone().on_hover_ui_at_pointer(|ui| {
            ui.set_max_width(320.0);
            ui.label(text);
        });
    }
}

/// The most used formatting, next to the selection while the pointer is near it.
fn mini_toolbar(app: &mut VisioApp, ui: &mut Ui) {
    if !app.ui.prefs.mini_toolbar
        || app.canvas.tool != Tool::Pointer
        || app.canvas.editing.is_some()
        || app.canvas.menu_open
        || app.session.view.presenting.is_some()
        || !matches!(app.canvas.drag, Drag::None)
    {
        return;
    }
    let sel = selection_bounds(app);
    let Some(first) = sel.first() else { return };
    let page = sel.iter().fold(first.1, |r, s| r.union(s.1));
    let around = app.canvas.screen_rect(page);
    let clip = app.canvas.rect;
    let size = crate::ribbon::MINI + vec2(8.0, 0.0);
    // Above the rotation handle; below when there is no room.
    let above = around.min.y - 40.0 - size.y;
    let y = if above >= clip.min.y + 4.0 { above } else { around.max.y + 16.0 };
    if y + size.y > clip.max.y || clip.width() < size.x + 8.0 {
        return;
    }
    let x = (around.center().x - size.x / 2.0).clamp(clip.min.x + 4.0, clip.max.x - size.x - 4.0);
    let bar = Rect::from_min_size(pos2(x, y), size);
    let near = around.union(bar).expand(14.0);
    let popup = egui::Popup::is_any_open(ui.ctx());
    if !popup && !ui.input(|i| i.pointer.hover_pos()).is_some_and(|p| near.contains(p)) {
        return;
    }
    let t = Tokens::get(ui.ctx());
    egui::Area::new(ui.scope_id().with("mini-toolbar")).order(egui::Order::Middle).fixed_pos(bar.min).constrain(false).show(ui.ctx(), |ui| {
        ui.painter().rect_filled(bar, 6.0, t.ribbon);
        ui.painter().rect_stroke(bar, 6.0, Stroke::new(1.0, t.edge), egui::StrokeKind::Inside);
        ui.set_min_size(size);
        ui.horizontal_centered(|ui| {
            ui.add_space(4.0);
            crate::ribbon::mini_format(ui, app);
        });
    });
}

/// A small button beside the selected shape with what it can do, if its sheet has actions.
fn action_tag(app: &mut VisioApp, ui: &mut Ui) {
    if !app.ui.prefs.settings.action_tags
        || app.canvas.editing.is_some()
        || app.session.view.presenting.is_some()
        || !matches!(app.canvas.drag, Drag::None)
    {
        return;
    }
    let all = selection_bounds(app);
    let [(id, r, false)] = all.as_slice() else { return };
    let (id, r) = (*id, app.canvas.screen_rect(*r));
    let state = (id.0, app.session.journal.len());
    if app.canvas.actions.as_ref().is_none_or(|a| a.0 != state) {
        let found = app.session.run("shape.actions", &json!({"id": id.0})).ok();
        let list = found.and_then(|v| v.get("actions").and_then(serde_json::Value::as_array).cloned()).unwrap_or_default();
        app.canvas.actions = Some((state, list));
    }
    let list = app.canvas.actions.as_ref().map(|a| a.1.clone()).unwrap_or_default();
    let at = Rect::from_min_size(r.right_top() + vec2(9.0, -4.0), vec2(22.0, 22.0));
    if list.is_empty() || !app.canvas.rect.contains_rect(at) {
        return;
    }
    let t = Tokens::get(ui.ctx());
    egui::Area::new(ui.scope_id().with("action-tag")).order(egui::Order::Middle).fixed_pos(at.min).constrain(false).show(ui.ctx(), |ui| {
        ui.painter().rect_filled(at, 4.0, t.ribbon);
        ui.painter().rect_stroke(at, 4.0, Stroke::new(1.0, t.edge), egui::StrokeKind::Inside);
        let name = crate::i18n::l("Actions of the shape", "Acciones de la forma");
        let resp = crate::widgets::icon_button(ui, "chevronDown", name, "", 22.0, false);
        egui::Popup::menu(&resp).show(|ui| {
            for a in &list {
                let text = |k: &str| a.get(k).and_then(serde_json::Value::as_str).unwrap_or("").to_string();
                let on = a.get("checked").and_then(serde_json::Value::as_bool).unwrap_or(false);
                if crate::widgets::menu_row(ui, if on { "check" } else { "" }, &text("menu"), "", true) {
                    let _ = app.run("shape.runAction", json!({"id": id.0, "row": a.get("row")}));
                }
            }
        });
    });
}

/// The pan & zoom window: the whole page in miniature with the visible area; click or drag to
/// move the view.
fn pan_zoom_window(app: &mut VisioApp, ui: &mut Ui) {
    let Some(page) = app.session.page() else { return };
    let (pw, ph) = (page.width.max(0.1), page.height.max(0.1));
    let size = vec2(180.0, 140.0);
    let area = Rect::from_min_size(app.canvas.rect.max - size - vec2(12.0, 12.0), size);
    let k = ((size.x - 12.0) as f64 / pw).min((size.y - 12.0) as f64 / ph);
    let o = area.center() - vec2((pw * k) as f32 / 2.0, (ph * k) as f32 / 2.0);
    let map = |p: Point| pos2(o.x + (p.x * k) as f32, o.y + ((ph - p.y) * k) as f32);
    let painter = ui.painter_at(area);
    painter.rect_filled(area, 4.0, Color32::from_rgba_unmultiplied(250, 250, 250, 235));
    painter.rect_stroke(area, 4.0, Stroke::new(1.0, Color32::from_gray(150)), egui::StrokeKind::Inside);
    painter.rect_stroke(
        Rect::from_two_pos(map(Point::new(0.0, 0.0)), map(Point::new(pw, ph))),
        0.0,
        Stroke::new(1.0, Color32::from_gray(120)),
        egui::StrokeKind::Inside,
    );
    let doc = &app.session.doc;
    for s in page.shapes.values().filter(|s| s.parent.is_none()).take(20_000) {
        let b = shape_bounds(doc, page, s);
        painter.rect_filled(Rect::from_two_pos(map(Point::new(b.x0, b.y0)), map(Point::new(b.x1, b.y1))), 0.0, Color32::from_rgb(0x9C, 0xB8, 0xE0));
    }
    let c = &app.canvas;
    let (a, b) = (c.to_page(c.rect.left_top()), c.to_page(c.rect.right_bottom()));
    let view = Rect::from_two_pos(map(a), map(b));
    painter.rect_stroke(view, 0.0, Stroke::new(2.0, Color32::from_rgb(0xD1, 0x3B, 0x3B)), egui::StrokeKind::Middle);
    let resp = ui.interact(area, ui.scope_id().with("vc-panzoom"), Sense::click_and_drag());
    if (resp.clicked() || resp.dragged())
        && let Some(p) = resp.interact_pointer_pos()
    {
        // Centre the view on the clicked point.
        let target = Point::new(f64::from(p.x - o.x) / k, ph - f64::from(p.y - o.y) / k);
        let (w, h) = (b.x - a.x, a.y - b.y);
        app.canvas.origin = Point::new(target.x - w / 2.0, target.y + h / 2.0);
    }
}

/// The toolbar and the menu of a right click: two cards, one over the other.
fn context_menu(app: &mut VisioApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    let card = egui::Frame::NONE.fill(t.ribbon).stroke(Stroke::new(1.0, t.edge)).corner_radius(6.0).inner_margin(4.0).shadow(egui::Shadow {
        offset: [0, 3],
        blur: 8,
        spread: 0,
        color: Color32::from_black_alpha(45),
    });
    let some = !app.session.selection.is_empty();
    ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        if some && app.ui.prefs.mini_toolbar {
            card.show(ui, |ui| {
                ui.allocate_ui_with_layout(crate::ribbon::MINI, egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    crate::ribbon::mini_format(ui, app);
                });
            });
            ui.add_space(10.0);
        }
        card.show(ui, |ui| {
            ui.set_width(212.0);
            ui.with_layout(egui::Layout::top_down_justified(egui::Align::Min), |ui| if some { shape_menu(app, ui) } else { page_menu(app, ui) });
        });
    });
}

fn page_menu(app: &mut VisioApp, ui: &mut Ui) {
    use crate::widgets::mi_icon as mi;
    mi(ui, app, "paste", "Paste", "edit.paste", json!({}));
    mi(ui, app, "select", "Select all", "select.all", json!({}));
    ui.separator();
    mi(ui, app, "process", "Re-Layout Page", "layout.apply", json!({}));
    mi(ui, app, "zoom", "Fit to window", "ui.zoomFit", json!({}));
}

/// What can be done with the selection. Each entry has its access key, underlined.
fn shape_menu(app: &mut VisioApp, ui: &mut Ui) {
    use crate::i18n::l;
    use crate::menus;
    use crate::widgets::{access_item as item, access_line, access_menu as sub, menu_row, mi_icon as mi};
    let en = crate::i18n::language() == "en";
    let k = |e: char, s: char| if en { e } else { s };
    item(ui, app, "cut", l("Cut", "Cortar"), k('t', 'o'), "edit.cut", json!({}));
    item(ui, app, "copy", l("Copy", "Copiar"), 'c', "edit.copy", json!({}));
    item(ui, app, "paste", l("Paste", "Pegar"), 'p', "edit.paste", json!({}));
    item(ui, app, "", l("Duplicate", "Duplicar"), 'u', "shape.duplicate", json!({}));
    item(ui, app, "delete", l("Delete", "Eliminar"), 'l', "shape.delete", json!({}));
    access_line(ui);
    sub(ui, app, "", l("Group", "Agrupar"), k('g', 'a'), menus::group_menu);
    sub(ui, app, "", l("Order", "Ordenar"), 'r', menus::order_menu);
    sub(ui, app, "", l("Container", "Contenedor"), 'n', |ui, app| {
        mi(ui, app, "container", "Container around the selection", "container.add", json!({}));
        mi(ui, app, "", "List", "container.add", json!({"kind": "list"}));
        ui.separator();
        mi(ui, app, "", "Take out of its container", "container.removeMembers", json!({}));
        mi(ui, app, "", "Fit to its contents", "container.fit", json!({}));
    });
    access_line(ui);
    // The shape's own actions (Actions section), with their check marks.
    if let Some(id) = app.selected()
        && let Ok(v) = app.session.run("shape.actions", &json!({"id": id.0}))
        && let Some(list) = v.get("actions").and_then(serde_json::Value::as_array).filter(|l| !l.is_empty())
    {
        for a in list.clone() {
            let menu = a.get("menu").and_then(serde_json::Value::as_str).unwrap_or("").to_string();
            let checked = a.get("checked").and_then(serde_json::Value::as_bool).unwrap_or(false);
            let row = a.get("row").and_then(serde_json::Value::as_u64).unwrap_or(0);
            if menu_row(ui, if checked { "check" } else { "" }, &menu, "", true) {
                let _ = app.run("shape.runAction", json!({"id": id.0, "row": row}));
            }
        }
        access_line(ui);
    }
    item(ui, app, "link", l("Hyperlink…", "Hipervínculo…"), 'h', "ui.link", json!({}));
    item(ui, app, "commentAdd", l("Add a comment", "Agregar comentario"), k('m', 'e'), "ui.comment", json!({}));
    if app.session.selection.len() == 1 {
        item(ui, app, "textTool", l("Edit text", "Modificar texto"), 'x', "ui.editText", json!({}));
    }
    access_line(ui);
    sub(ui, app, "", l("Data", "Datos"), 'd', |ui, app| {
        mi(ui, app, "properties", "Shape Data", "ui.pane", json!({"pane": "shape"}));
        // To the last data read; the first time, it asks for the file.
        match app.session.doc.data.last().map(|d| d.name.clone()) {
            Some(source) => {
                let ids = ids_json(&app.session.selection);
                mi(ui, app, "linkData", "Link Data", "data.link", json!({"source": source, "ids": ids}));
            }
            None => mi(ui, app, "linkData", "Link Data", "ui.importData", json!({})),
        }
        mi(ui, app, "dataGraphic", "Data Graphic Fields", "ui.pane", json!({"pane": "fields"}));
        ui.separator();
        mi(ui, app, "table", "Shape Sheet", "ui.pane", json!({"pane": "sheet"}));
    });
    item(ui, app, "", l("Format Shape", "Formato de forma"), 'f', "ui.format", json!({}));
}

/// Begins editing the selected shape's text (`ui.editText`).
pub fn edit_selected(app: &mut VisioApp) {
    if let Some(id) = app.selected() {
        start_editing(app, id);
    }
}
