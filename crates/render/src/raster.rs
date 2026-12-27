//! Scene → pixels (tiny-skia), with culling, levels of detail and a tile cache.

use std::cell::RefCell;
use std::collections::HashMap;

use tiny_skia::{FillRule, LineCap, LineJoin, Paint as SkPaint, PathBuilder, Pixmap, Shader, StrokeDash, Transform};
use visiocraft_doc::kurbo::{Affine, BezPath, PathEl, Point, Rect};

use crate::scene::{Cap, Item, Paint, Scene, TextRun};

/// What part of the page to draw: `origin` is the page point at the image's top-left (y-up page
/// coordinates), `scale` pixels per inch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub origin: Point,
    pub scale: f64,
    pub width: u32,
    pub height: u32,
}

impl View {
    /// A view that fits `r` (page coordinates) into `width`×`height` with a margin.
    pub fn fit(r: Rect, width: u32, height: u32, margin: f64) -> View {
        let sx = (width as f64 - 2.0 * margin) / r.width().max(1e-6);
        let sy = (height as f64 - 2.0 * margin) / r.height().max(1e-6);
        let scale = sx.min(sy).clamp(1e-3, 1e5);
        let ox = r.center().x - width as f64 / 2.0 / scale;
        let oy = r.center().y + height as f64 / 2.0 / scale;
        View { origin: Point::new(ox, oy), scale, width, height }
    }
    /// The page rectangle this view shows.
    pub fn page_rect(&self) -> Rect {
        Rect::new(self.origin.x, self.origin.y - self.height as f64 / self.scale, self.origin.x + self.width as f64 / self.scale, self.origin.y)
    }
    pub fn to_px(&self, p: Point) -> (f32, f32) {
        (((p.x - self.origin.x) * self.scale) as f32, ((self.origin.y - p.y) * self.scale) as f32)
    }
}

fn sk_path(p: &BezPath, v: &View) -> Option<tiny_skia::Path> {
    let mut b = PathBuilder::new();
    for el in p.elements() {
        match el {
            PathEl::MoveTo(a) => {
                let (x, y) = v.to_px(*a);
                b.move_to(x, y);
            }
            PathEl::LineTo(a) => {
                let (x, y) = v.to_px(*a);
                b.line_to(x, y);
            }
            PathEl::QuadTo(c, a) => {
                let ((cx, cy), (x, y)) = (v.to_px(*c), v.to_px(*a));
                b.quad_to(cx, cy, x, y);
            }
            PathEl::CurveTo(c1, c2, a) => {
                let ((x1, y1), (x2, y2), (x, y)) = (v.to_px(*c1), v.to_px(*c2), v.to_px(*a));
                b.cubic_to(x1, y1, x2, y2, x, y);
            }
            PathEl::ClosePath => b.close(),
        }
    }
    b.finish()
}

fn paint_of(p: Paint) -> SkPaint<'static> {
    let color = tiny_skia::Color::from_rgba(p.r.clamp(0.0, 1.0), p.g.clamp(0.0, 1.0), p.b.clamp(0.0, 1.0), p.a.clamp(0.0, 1.0))
        .unwrap_or(tiny_skia::Color::BLACK);
    SkPaint { shader: Shader::SolidColor(color), anti_alias: true, ..SkPaint::default() }
}

thread_local! {
    static GLYPHS: RefCell<HashMap<(String, String, u64), BezPath>> = RefCell::new(HashMap::new());
}

/// The outline of a text run in its own space, cached.
fn run_outline(run: &TextRun) -> BezPath {
    let key = (run.font.clone(), run.text.clone(), run.size.to_bits());
    GLYPHS.with(|g| {
        let mut g = g.borrow_mut();
        if let Some(p) = g.get(&key) {
            return p.clone();
        }
        let p = visiocraft_text::outline_in(&run.font, &run.text, run.size, Point::ZERO);
        if g.len() > 20_000 {
            g.clear();
        }
        g.insert(key, p.clone());
        p
    })
}

fn draw_text(pm: &mut Pixmap, run: &TextRun, v: &View, bounds: Rect) {
    let px_size = run.size * v.scale;
    if px_size < 2.0 {
        return;
    }
    if px_size < 4.5 {
        // Too small to read: a grey bar stands for the line.
        let r = Rect::new(bounds.x0, bounds.y0 + bounds.height() * 0.3, bounds.x1, bounds.y1 - bounds.height() * 0.3);
        if let Some(p) = sk_path(&visiocraft_doc::kurbo::Shape::to_path(&r, 0.1), v) {
            pm.fill_path(&p, &paint_of(run.paint.with_alpha(run.paint.a * 0.35)), FillRule::Winding, Transform::identity(), None);
        }
        return;
    }
    let mut t = run.transform;
    if run.italic {
        t *= Affine::new([1.0, 0.0, 0.2, 1.0, 0.0, 0.0]);
    }
    let outline = t * run_outline(run);
    if let Some(p) = sk_path(&outline, v) {
        let paint = paint_of(run.paint);
        pm.fill_path(&p, &paint, FillRule::Winding, Transform::identity(), None);
        if run.bold {
            let st = tiny_skia::Stroke { width: (px_size * 0.045) as f32, ..Default::default() };
            pm.stroke_path(&p, &paint, &st, Transform::identity(), None);
        }
    }
    for (on, height) in [(run.underline, -0.12), (run.strike, 0.26)] {
        if !on {
            continue;
        }
        let w = visiocraft_text::measure_in(&run.font, &run.text, run.size);
        let mut l = BezPath::new();
        l.move_to(Point::new(0.0, run.size * height));
        l.line_to(Point::new(w, run.size * height));
        if let Some(p) = sk_path(&(run.transform * l), v) {
            let st = tiny_skia::Stroke { width: (px_size * 0.06).max(1.0) as f32, ..Default::default() };
            pm.stroke_path(&p, &paint_of(run.paint), &st, Transform::identity(), None);
        }
    }
}

/// Draws the scene into `pm` for view `v`.
pub fn draw(pm: &mut Pixmap, scene: &Scene, v: &View) {
    let visible = v.page_rect().inflate(2.0 / v.scale, 2.0 / v.scale);
    for (item, b) in scene.items.iter().zip(&scene.bounds) {
        if b.x1 < visible.x0 || b.x0 > visible.x1 || b.y1 < visible.y0 || b.y0 > visible.y1 {
            continue;
        }
        let tiny = b.width() * v.scale < 2.5 && b.height() * v.scale < 2.5;
        match item {
            Item::Path { path, fill, stroke, .. } => {
                if tiny {
                    // Level of detail: a dot of the shape's colour.
                    let c = fill.or(stroke.as_ref().map(|s| s.paint));
                    if let Some(c) = c
                        && let Some(r) = tiny_skia::Rect::from_xywh(v.to_px(Point::new(b.x0, b.y1)).0, v.to_px(Point::new(b.x0, b.y1)).1, 1.5, 1.5)
                    {
                        pm.fill_rect(r, &paint_of(c), Transform::identity(), None);
                    }
                    continue;
                }
                let Some(p) = sk_path(path, v) else { continue };
                if let Some(f) = fill {
                    pm.fill_path(&p, &paint_of(*f), FillRule::Winding, Transform::identity(), None);
                }
                if let Some(s) = stroke {
                    let w = (s.width * v.scale).max(0.75) as f32;
                    let dash =
                        if s.dash.is_empty() { None } else { StrokeDash::new(s.dash.iter().map(|d| (d * v.scale).max(0.5) as f32).collect(), 0.0) };
                    let cap = match s.cap {
                        Cap::Flat => LineCap::Butt,
                        Cap::Round => LineCap::Round,
                        Cap::Extended => LineCap::Square,
                    };
                    let st = tiny_skia::Stroke { width: w, line_cap: cap, line_join: LineJoin::Round, dash, ..Default::default() };
                    pm.stroke_path(&p, &paint_of(s.paint), &st, Transform::identity(), None);
                }
            }
            Item::Text { run, .. } => draw_text(pm, run, v, *b),
            Item::Image { rect, png, clip, .. } => draw_image(pm, *rect, png, clip.as_ref(), v),
        }
    }
}

thread_local! {
    static PICTURES: RefCell<HashMap<u64, Option<std::rc::Rc<Pixmap>>>> = RefCell::new(HashMap::new());
}

/// A PNG's pixels, kept: each tile of the canvas asks for them again.
fn picture(png: &[u8]) -> Option<std::rc::Rc<Pixmap>> {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    png.hash(&mut h);
    let key = h.finish();
    PICTURES.with(|p| {
        let mut p = p.borrow_mut();
        if p.len() > 200 {
            p.clear();
        }
        p.entry(key).or_insert_with(|| Pixmap::decode_png(png).ok().map(std::rc::Rc::new)).clone()
    })
}

fn draw_image(pm: &mut Pixmap, rect: Rect, png: &[u8], clip: Option<&BezPath>, v: &View) {
    let Some(img) = picture(png) else { return };
    let (x0, y0) = v.to_px(Point::new(rect.x0, rect.y1));
    let sx = (rect.width() * v.scale) as f32 / img.width().max(1) as f32;
    let sy = (rect.height() * v.scale) as f32 / img.height().max(1) as f32;
    let place = Transform::from_row(sx, 0.0, 0.0, sy, x0, y0);
    let smooth = tiny_skia::FilterQuality::Bilinear;
    match clip {
        None => {
            let how = tiny_skia::PixmapPaint { quality: smooth, ..Default::default() };
            pm.draw_pixmap(0, 0, (*img).as_ref(), &how, place, None);
        }
        Some(c) => {
            let Some(p) = sk_path(c, v) else { return };
            let shader = tiny_skia::Pattern::new((*img).as_ref(), tiny_skia::SpreadMode::Pad, smooth, 1.0, place);
            pm.fill_path(&p, &SkPaint { shader, anti_alias: true, ..SkPaint::default() }, FillRule::Winding, Transform::identity(), None);
        }
    }
}

/// Renders the scene for a view onto a background colour (`None` = transparent).
pub fn rasterize(scene: &Scene, v: &View, background: Option<Paint>) -> Option<Pixmap> {
    let w = v.width.clamp(1, 16384);
    let h = v.height.clamp(1, 16384);
    let mut pm = Pixmap::new(w, h)?;
    if let Some(bg) = background {
        pm.fill(tiny_skia::Color::from_rgba(bg.r, bg.g, bg.b, bg.a).unwrap_or(tiny_skia::Color::WHITE));
    }
    draw(&mut pm, scene, &View { width: w, height: h, ..*v });
    Some(pm)
}

/// Tile size in pixels.
pub const TILE: u32 = 256;

/// Renders one tile: tile (tx, ty) at `scale` covers page x from `tx*TILE/scale` and page y down
/// from `-ty*TILE/scale` (tiles are anchored at the page origin, y-up).
pub fn rasterize_tile(scene: &Scene, scale: f64, tx: i64, ty: i64) -> Option<Pixmap> {
    // Drawn with a margin that is then cut off: a stroke that crosses the edge of the picture
    // leaves a speck there.
    const MARGIN: u32 = 32;
    let side = TILE + 2 * MARGIN;
    let m = f64::from(MARGIN) / scale;
    let origin = Point::new(tx as f64 * TILE as f64 / scale - m, -(ty as f64) * TILE as f64 / scale + m);
    let mut pm = Pixmap::new(side, side)?;
    draw(&mut pm, scene, &View { origin, scale, width: side, height: side });
    pm.clone_rect(tiny_skia::IntRect::from_xywh(MARGIN as i32, MARGIN as i32, TILE, TILE)?)
}

/// A retained tile cache: panning reuses tiles; any edit (a new scene version) or a zoom change
/// drops them.
#[derive(Default)]
pub struct Tiles {
    version: u64,
    scale_bits: u64,
    tiles: HashMap<(i64, i64), Pixmap>,
}

impl Tiles {
    /// The tile, rendering it if needed.
    pub fn get(&mut self, scene: &Scene, version: u64, scale: f64, tx: i64, ty: i64) -> Option<&Pixmap> {
        if version != self.version || scale.to_bits() != self.scale_bits {
            self.tiles.clear();
            self.version = version;
            self.scale_bits = scale.to_bits();
        }
        if self.tiles.len() > 600 {
            self.tiles.clear();
        }
        if let std::collections::hash_map::Entry::Vacant(e) = self.tiles.entry((tx, ty)) {
            e.insert(rasterize_tile(scene, scale, tx, ty)?);
        }
        self.tiles.get(&(tx, ty))
    }
    pub fn len(&self) -> usize {
        self.tiles.len()
    }
    pub fn is_empty(&self) -> bool {
        self.tiles.is_empty()
    }
}

/// Decodes a PNG to (width, height, premultiplied RGBA).
pub fn decode_png(png: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let pm = Pixmap::decode_png(png).ok()?;
    Some((pm.width(), pm.height(), pm.data().to_vec()))
}

/// PNG bytes of a pixmap.
pub fn encode_png(pm: &Pixmap) -> Option<Vec<u8>> {
    pm.encode_png().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::{SceneOptions, build};
    use visiocraft_doc::{Document, Glue, Shape, ShapeId, ShapeKind, names};

    #[test]
    fn the_rounding_cell_rounds_corners() {
        let mut d = Document::new();
        let mut a = Shape::new(ShapeId(1), ShapeKind::Shape);
        a.master = Some("flow.process".into());
        for (n, v) in [(names::PIN_X, 2.0), (names::PIN_Y, 2.0), (names::WIDTH, 2.0), (names::HEIGHT, 1.0)] {
            a.set(n, v);
        }
        let curves = |d: &Document| {
            let scene = build(d, &d.pages[0], &SceneOptions::default());
            let Some(crate::scene::Item::Path { path, .. }) = scene.items.first() else { return (0, 0.0) };
            let n = path.elements().iter().filter(|e| matches!(e, visiocraft_doc::kurbo::PathEl::CurveTo(..))).count();
            (n, visiocraft_doc::kurbo::Shape::area(path).abs())
        };
        d.pages[0].add(a.clone());
        assert_eq!(curves(&d), (0, 2.0));
        a.set(names::ROUNDING, 0.1);
        d.pages[0].add(a.clone());
        let (n, area) = curves(&d);
        assert_eq!(n, 4);
        // Four corners less, each r² − πr²/4.
        assert!((area - (2.0 - 0.01 * (4.0 - std::f64::consts::PI))).abs() < 1e-4, "{area}");
        // A radius beyond the shape stops at half its side.
        a.set(names::ROUNDING, 9.0);
        d.pages[0].add(a);
        assert_eq!(curves(&d).0, 4);
    }

    #[test]
    fn the_lines_of_a_class_run_between_its_parts() {
        let mut d = Document::new();
        let mut a = Shape::new(ShapeId(1), ShapeKind::Shape);
        a.master = Some("uml.class".into());
        for (n, v) in [(names::PIN_X, 2.0), (names::PIN_Y, 2.0), (names::WIDTH, 2.0), (names::HEIGHT, 2.0)] {
            a.set(n, v);
        }
        a.text = Some("Pedido\n<<entity>>\n+int numero\n+total() Dinero\n+Date fecha".into());
        d.pages[0].add(a);
        let scene = build(&d, &d.pages[0], &SceneOptions::default());
        let mut lines = Vec::new();
        let mut words = Vec::new();
        for i in &scene.items {
            match i {
                crate::scene::Item::Path { path, .. } => {
                    let r = visiocraft_doc::kurbo::Shape::bounding_box(path);
                    if r.height() < 1e-6 {
                        lines.push(r.y0);
                    }
                }
                crate::scene::Item::Text { run, .. } => words.push((run.text.clone(), run.transform.as_coeffs()[5], run.size, run.bold)),
                crate::scene::Item::Image { .. } => {}
            }
        }
        let order: Vec<&str> = words.iter().map(|w| w.0.as_str()).collect();
        assert_eq!(order, ["<<entity>>", "Pedido", "+int numero", "+Date fecha", "+total() Dinero"]);
        assert_eq!(lines.len(), 2);
        for y in lines {
            assert!(words.iter().all(|(_, base, size, _)| y > base + size * 0.7 || y < base - size * 0.15), "a line through the text: {y} {words:?}");
        }
        assert!(words[1].3 && !words[2].3, "only the name is bold");
    }

    /// A slanted side that crossed from a tile to the next left a speck on the screen.
    #[test]
    fn tiles_together_are_the_whole_picture() {
        let mut d = Document::new();
        let mut a = Shape::new(ShapeId(1), ShapeKind::Shape);
        a.master = Some("flow.data".into());
        a.set(names::PIN_X, 3.25);
        a.set(names::PIN_Y, 6.0);
        d.pages[0].add(a);
        let scene = build(&d, &d.pages[0], &SceneOptions::default());
        let scale = 69.29411764705883;
        let side = TILE * 3;
        let whole = rasterize(&scene, &View { origin: Point::new(0.0, f64::from(side) / scale), scale, width: side, height: side }, None).unwrap();
        let mut worst = 0;
        for (ty, tx) in (0..3).flat_map(|y| (0..3).map(move |x| (y, x))) {
            let tile = rasterize_tile(&scene, scale, tx, ty - 3).unwrap();
            for (i, p) in tile.pixels().iter().enumerate() {
                let (x, y) = (i as u32 % TILE + tx as u32 * TILE, i as u32 / TILE + ty as u32 * TILE);
                worst = worst.max(whole.pixel(x, y).unwrap().alpha().abs_diff(p.alpha()));
            }
        }
        assert!(worst < 40, "{worst}");
    }

    #[test]
    fn renders_a_small_drawing() {
        let mut d = Document::new();
        let mut a = Shape::new(ShapeId(1), ShapeKind::Shape);
        a.master = Some("flow.decision".into());
        a.set(names::PIN_X, 2.0);
        a.set(names::PIN_Y, 2.0);
        a.text = Some("¿Sí?".into());
        let mut b = a.clone();
        b.id = ShapeId(2);
        b.set(names::PIN_X, 5.0);
        let mut c = Shape::new(ShapeId(3), ShapeKind::Connector);
        c.master = Some("basic.connector".into());
        c.begin_glue = Some(Glue { shape: ShapeId(1), point: None });
        c.end_glue = Some(Glue { shape: ShapeId(2), point: None });
        for s in [a, b, c] {
            d.pages[0].add(s);
        }
        let scene = build(&d, &d.pages[0], &SceneOptions::default());
        assert!(scene.items.len() >= 4);
        let v = View::fit(Rect::new(0.0, 0.0, 8.0, 4.0), 400, 200, 10.0);
        let pm = rasterize(&scene, &v, Some(Paint::WHITE)).unwrap();
        // Something other than white was drawn.
        assert!(pm.pixels().iter().any(|p| p.red() < 200));
        assert!(encode_png(&pm).is_some_and(|b| b.len() > 100));
        let mut tiles = Tiles::default();
        assert!(tiles.get(&scene, 1, 50.0, 0, -1).is_some());
        assert_eq!(tiles.len(), 1);
    }
}
