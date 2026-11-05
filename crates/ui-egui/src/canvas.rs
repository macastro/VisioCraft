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
    Pan,
}

/// A payload dragged from the shapes panel.
#[derive(Clone, Debug)]
pub struct MasterDrag(pub String);

/// Canvas state.
pub struct Canvas {
    pub tool: Tool,
    /// The page point shown at the canvas's top-left (y-up), and pixels per inch.
    pub origin: Point,
    pub scale: f64,
    pub want_focus: bool,
    pub fit_next: bool,
    pub editing: Option<(ShapeId, String)>,
    pub cursor: Option<Point>,
    drag: Drag,
    drag_now: Point,
    scene: Scene,
    scene_key: Option<(u32, usize, u64, Option<ShapeId>, bool, String, u64)>,
    version: u64,
    tiles: Tiles,
    textures: HashMap<(i64, i64), TextureHandle>,
    tex_key: (u64, u64),
    rect: Rect,
    /// Overlays drawn by other parts (AI preview, remote cursors): page polylines and a colour.
    pub overlays: Vec<(Vec<Point>, Color32, String)>,
    presented: Option<usize>,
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
            cursor: None,
            drag: Drag::None,
            drag_now: Point::ZERO,
            scene: Scene::default(),
            scene_key: None,
            version: 0,
            tiles: Tiles::default(),
            textures: HashMap::new(),
            tex_key: (0, 0),
            rect: Rect::NOTHING,
            overlays: Vec::new(),
            presented: None,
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

fn refresh_scene(app: &mut VisioApp) {
    let editing = app.canvas.editing.as_ref().map(|e| e.0);
    let key = (
        app.session.page,
        app.session.journal.len(),
        app.session.doc.next_id,
        editing,
        app.session.view.line_jumps,
        app.session.doc.theme.name.clone(),
        app.session.live.as_ref().map(|l| l.client.seq.wrapping_add(l.client.pending.len() as u64)).unwrap_or(0),
    );
    if app.canvas.scene_key.as_ref() == Some(&key) {
        return;
    }
    let Some(page) = app.session.page() else { return };
    let opts = SceneOptions { line_jumps: app.session.view.line_jumps, hide: editing.into_iter().collect(), ..SceneOptions::default() };
    app.canvas.scene = build(&app.session.doc, page, &opts);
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
        painter.rect_filled(sr.translate(vec2(3.0, 3.0)), 0.0, t.page_shadow);
    }
    painter.rect_filled(sr, 0.0, Color32::WHITE);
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
    if app.canvas.tool != Tool::Pointer || !matches!(app.canvas.drag, Drag::None) || app.canvas.editing.is_some() {
        return None;
    }
    let p = app.canvas.cursor?;
    let page = app.session.page()?;
    // The hovered shape, or the one whose arrow ring the pointer is in.
    let gap = 16.0 / app.canvas.scale;
    let id = page.paint_order().into_iter().rev().take(5000).find(|id| {
        page.shape(*id).is_some_and(|s| {
            !s.kind.is_one_d()
                && s.parent.is_none()
                && matches!(s.kind, ShapeKind::Shape)
                && shape_bounds(&app.session.doc, page, s).inflate(gap * 1.6, gap * 1.6).contains(p)
        })
    })?;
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

fn selection_bounds(app: &VisioApp) -> Vec<(ShapeId, PRect, bool)> {
    let Some(page) = app.session.page() else { return vec![] };
    app.session.selection.iter().filter_map(|id| page.shape(*id).map(|s| (*id, shape_bounds(&app.session.doc, page, s), s.kind.is_one_d()))).collect()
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
        if app.session.view.connection_points && matches!(c.tool, Tool::Connector) || matches!(c.drag, Drag::Connect { .. } | Drag::EndPoint { .. }) {
            for cp in connection_points(doc, page, h) {
                let s = c.to_screen(cp);
                painter.line_segment([s + vec2(-3.0, -3.0), s + vec2(3.0, 3.0)], Stroke::new(1.5, t.glue));
                painter.line_segment([s + vec2(-3.0, 3.0), s + vec2(3.0, -3.0)], Stroke::new(1.5, t.glue));
            }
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
        painter.rect_stroke(sr, 0.0, Stroke::new(1.0, t.selection), egui::StrokeKind::Outside);
        if sel.len() == 1 {
            for hp in handle_points(*r) {
                let p = c.to_screen(hp);
                painter.circle_filled(p, 4.5, t.handle);
                painter.circle_stroke(p, 4.5, Stroke::new(1.2, t.selection));
            }
            let top = c.to_screen(Point::new(r.center().x, r.y1));
            let rot = top - vec2(0.0, 22.0);
            painter.line_segment([top, rot], Stroke::new(1.0, t.selection));
            painter.circle_filled(rot, 5.0, t.handle);
            painter.circle_stroke(rot, 5.0, Stroke::new(1.2, t.selection));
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
            let w = if c.tool == Tool::Highlighter { 10.0 } else { 2.5 };
            let col =
                if c.tool == Tool::Highlighter { Color32::from_rgba_unmultiplied(255, 220, 0, 110) } else { Color32::from_rgb(0x1B, 0x1F, 0x24) };
            painter.add(egui::Shape::line(line, Stroke::new(w, col)));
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
    for cm in app.session.doc.comments.iter().filter(|x| x.page == app.session.page && !x.resolved) {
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
    if !app.session.view.guides || bounds.len() != 1 {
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
        Tool::Pointer => match hit {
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
                app.canvas.drag = Drag::Rubber { start: p };
            }
        },
    }
}

/// Ends a drag at page point `p`, issuing the command.
fn release(app: &mut VisioApp, p: Point) {
    let drag = std::mem::take(&mut app.canvas.drag);
    let tiny = 3.0 / app.canvas.scale;
    match drag {
        Drag::Move { start, ids, bounds } => {
            let (dx, dy) = move_delta(app, start, &bounds);
            if dx.abs() > tiny || dy.abs() > tiny {
                let _ = app.run("shape.move", json!({"ids": ids_json(&ids), "dx": dx, "dy": dy}));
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
                let _ = app.run("select.by", json!({"region": [r.x0, r.y0, r.x1, r.y1]}));
            }
        }
        Drag::Connect { from, .. } => {
            let Some(page) = app.session.page() else { return };
            let to = hits(app, p).into_iter().find(|h| *h != from && page.shape(*h).is_some_and(|s| !s.kind.is_one_d()));
            if let Some(to) = to {
                let _ = app.run("connector.add", json!({"from": from.0, "to": to.0}));
            }
        }
        Drag::EndPoint { id, begin } => {
            let Some(page) = app.session.page() else { return };
            let end = if begin { "begin" } else { "end" };
            let to = hits(app, p).into_iter().find(|h| *h != id && page.shape(*h).is_some_and(|s| !s.kind.is_one_d()));
            match to {
                Some(to) => {
                    let _ = app.run("connector.glue", json!({"id": id.0, "end": end, "to": to.0}));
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
                let flat: Vec<[f64; 2]> = pts.iter().map(|q| [q.x, q.y]).collect();
                let hl = app.canvas.tool == Tool::Highlighter;
                let _ = app.run("ink.add", json!({"points": flat, "highlighter": hl}));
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
}

fn commit_editing(app: &mut VisioApp) {
    if let Some((id, text)) = app.canvas.editing.take() {
        let old = app.session.shape(id).map(|s| app.session.doc.text(s).to_string());
        if old.as_deref() != Some(text.as_str()) {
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
    let mut r = app.canvas.screen_rect(shape_bounds(&app.session.doc, page, s));
    if r.width() < 120.0 {
        r = Rect::from_center_size(r.center(), vec2(120.0, r.height().max(40.0)));
    }
    let size = (app.session.doc.num(s, "Char.Size") * app.canvas.scale).clamp(9.0, 48.0) as f32;
    let mut commit = false;
    let mut cancel = false;
    egui::Area::new(ui.scope_id().with("text-edit")).fixed_pos(r.min).order(egui::Order::Foreground).show(ui.ctx(), |ui| {
        ui.set_width(r.width());
        if let Some((_, text)) = app.canvas.editing.as_mut() {
            let te = egui::TextEdit::multiline(text)
                .font(egui::FontId::proportional(size))
                .desired_width(r.width())
                .desired_rows(2)
                .align(egui::Align2::CENTER_TOP);
            let resp = ui.add(te);
            resp.request_focus();
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                cancel = true;
            }
            if ui.input(|i| i.key_pressed(egui::Key::Enter) && (i.modifiers.command || i.modifiers.ctrl)) {
                commit = true;
            }
            if resp.lost_focus() && !cancel {
                commit = true;
            }
        }
    });
    if cancel {
        app.canvas.editing = None;
    } else if commit {
        commit_editing(app);
    }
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
                    (egui::Key::C, true, _) => app.run("edit.copy", json!({})),
                    (egui::Key::X, true, _) => app.run("edit.cut", json!({})),
                    (egui::Key::V, true, _) => app.run("edit.paste", json!({})),
                    (egui::Key::D, true, _) => app.run("shape.duplicate", json!({})),
                    (egui::Key::A, true, _) => app.run("select.all", json!({})),
                    (egui::Key::G, true, false) => app.run("arrange.group", json!({})),
                    (egui::Key::G, true, true) => app.run("arrange.ungroup", json!({})),
                    (egui::Key::S, true, _) => app.run("file.save", json!({})),
                    (egui::Key::F, true, _) => app.run("ui.find", json!({})),
                    (egui::Key::Escape, _, _) => {
                        app.canvas.tool = crate::Tool::Pointer;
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
            // Typing on a selected shape starts editing its text (as in Visio).
            egui::Event::Text(t) if app.session.selection.len() == 1 && !t.trim().is_empty() => {
                if let Some(id) = app.selected() {
                    app.canvas.editing = Some((id, t));
                }
            }
            _ => {}
        }
    }
}

/// Draws the canvas and handles its input.
pub fn show(app: &mut VisioApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    let (rect, resp) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
    let first = app.canvas.rect == Rect::NOTHING;
    app.canvas.rect = rect;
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
        if let Some((_, r)) = visiocraft_engine::cmd::board::frames(&app.session).get(i) {
            app.canvas.fit(*r);
        }
    }
    if app.session.view.presenting.is_none() {
        app.canvas.presented = None;
    }
    if app.canvas.want_focus {
        resp.request_focus();
        app.canvas.want_focus = false;
    }
    refresh_scene(app);
    paint_page(app, ui, &t);
    paint_tiles(app, ui);
    // Input.
    let pointer = ui.input(|i| i.pointer.hover_pos());
    app.canvas.cursor = pointer.filter(|p| rect.contains(*p)).map(|p| app.canvas.to_page(p));
    if resp.hovered() {
        let (scroll, zoom, cmd) = ui.input(|i| (i.smooth_scroll_delta, i.zoom_delta(), i.modifiers.command || i.modifiers.ctrl));
        if let Some(p) = pointer {
            if zoom != 1.0 {
                app.canvas.zoom_at(zoom as f64, p);
            } else if cmd && scroll.y != 0.0 {
                app.canvas.zoom_at((1.0 + scroll.y as f64 * 0.002).clamp(0.5, 2.0), p);
            } else if scroll != egui::Vec2::ZERO {
                app.canvas.origin.x -= scroll.x as f64 / app.canvas.scale;
                app.canvas.origin.y += scroll.y as f64 / app.canvas.scale;
            }
        }
    }
    if let Some(p) = pointer {
        app.canvas.drag_now = app.canvas.to_page(p);
    }
    let middle = ui.input(|i| i.pointer.middle_down());
    if middle || (resp.dragged() && matches!(app.canvas.drag, Drag::Pan)) {
        let d = ui.input(|i| i.pointer.delta());
        app.canvas.origin.x -= d.x as f64 / app.canvas.scale;
        app.canvas.origin.y += d.y as f64 / app.canvas.scale;
    }
    if resp.drag_started_by(egui::PointerButton::Primary)
        && let Some(p) = resp.interact_pointer_pos()
    {
        commit_editing(app);
        let shift = ui.input(|i| i.modifiers.shift);
        let start = app.canvas.to_page(p - resp.drag_delta());
        app.canvas.drag_now = app.canvas.to_page(p);
        press(app, start, shift);
    }
    if resp.dragged()
        && let Drag::Ink { pts } = &mut app.canvas.drag
    {
        let now = app.canvas.drag_now;
        if pts.last().is_none_or(|l| (*l - now).hypot() > 1.5 / app.canvas.scale) && pts.len() < 20_000 {
            pts.push(now);
        }
    }
    if resp.drag_stopped() {
        let now = app.canvas.drag_now;
        release(app, now);
    }
    if resp.clicked()
        && let Some(p) = resp.interact_pointer_pos()
    {
        commit_editing(app);
        let pt = app.canvas.to_page(p);
        if matches!(app.canvas.tool, Tool::Text | Tool::Sticky) {
            click(app, pt);
        } else {
            let shift = ui.input(|i| i.modifiers.shift);
            press(app, pt, shift);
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
    // Drops from the shapes panel.
    if let Some(payload) = resp.dnd_release_payload::<MasterDrag>()
        && let Some(p) = pointer
    {
        let pt = app.canvas.to_page(p);
        let step = if app.session.view.snap { grid_step(app.canvas.scale).max(0.0625) } else { 1e-9 };
        let _ = app.run("shape.add", json!({"master": payload.0, "x": snap(pt.x, step), "y": snap(pt.y, step)}));
        app.canvas.want_focus = true;
    }
    resp.context_menu(|ui| context_menu(app, ui));
    if resp.has_focus() {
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
    text_editor(app, ui);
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

fn context_menu(app: &mut VisioApp, ui: &mut Ui) {
    use crate::widgets::mi;
    let has = !app.session.selection.is_empty();
    if has {
        mi(ui, app, "Edit text", "ui.editText", json!({}));
        mi(ui, app, "Cut", "edit.cut", json!({}));
        mi(ui, app, "Copy", "edit.copy", json!({}));
        mi(ui, app, "Duplicate", "shape.duplicate", json!({}));
        mi(ui, app, "Delete", "shape.delete", json!({}));
        ui.separator();
        mi(ui, app, "Bring to Front", "arrange.bringToFront", json!({}));
        mi(ui, app, "Send to Back", "arrange.sendToBack", json!({}));
        mi(ui, app, "Group", "arrange.group", json!({}));
        mi(ui, app, "Container", "container.add", json!({}));
        ui.separator();
        // The shape's own actions (Actions section), with their check marks.
        if let Some(id) = app.selected()
            && let Ok(v) = app.session.run("shape.actions", &json!({"id": id.0}))
            && let Some(list) = v.get("actions").and_then(serde_json::Value::as_array).filter(|l| !l.is_empty())
        {
            for a in list.clone() {
                let menu = a.get("menu").and_then(serde_json::Value::as_str).unwrap_or("").to_string();
                let checked = a.get("checked").and_then(serde_json::Value::as_bool).unwrap_or(false);
                let row = a.get("row").and_then(serde_json::Value::as_u64).unwrap_or(0);
                if ui.button(format!("{} {menu}", if checked { "✔" } else { "  " })).clicked() {
                    let _ = app.run("shape.runAction", json!({"id": id.0, "row": row}));
                    ui.close();
                }
            }
            ui.separator();
        }
        mi(ui, app, "Shape Data", "ui.pane", json!({"pane": "shape"}));
        mi(ui, app, "Shape Sheet", "ui.pane", json!({"pane": "sheet"}));
    } else {
        mi(ui, app, "Paste", "edit.paste", json!({}));
        mi(ui, app, "Select all", "select.all", json!({}));
        mi(ui, app, "Re-Layout Page", "layout.apply", json!({}));
    }
}

/// Begins editing the selected shape's text (`ui.editText`).
pub fn edit_selected(app: &mut VisioApp) {
    if let Some(id) = app.selected() {
        start_editing(app, id);
    }
}
