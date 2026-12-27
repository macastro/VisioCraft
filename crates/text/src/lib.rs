//! VisioCraft text (L1): metrics, line breaking and glyph outlines for shape text blocks.
//!
//! The built-in open face (Ubuntu, from `epaint_default_fonts`) is the default, so text lays out
//! identically on every platform and in the browser. A shape may name another family: the
//! computer's own fonts are read when it has them ([`fonts`]); nothing is shipped. Sizes are in
//! inches (the document's unit); outlines come out y-up, like the shape sheet.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

pub mod fonts;

use ab_glyph::{Font, FontRef, OutlineCurve};
use visiocraft_geom::kurbo::{BezPath, Point};

/// Horizontal alignment.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Align {
    Left,
    #[default]
    Center,
    Right,
    /// Both edges, except the last line of each paragraph.
    Justify,
}

impl Align {
    /// From the shape sheet's `Para.HorzAlign` (0 left, 1 centre, 2 right, 3 justify).
    pub fn from_cell(v: f64) -> Align {
        match v.round() as i64 {
            0 => Align::Left,
            2 => Align::Right,
            3 => Align::Justify,
            _ => Align::Center,
        }
    }
}

/// The built-in face.
pub fn face() -> Option<FontRef<'static>> {
    FontRef::try_from_slice(epaint_default_fonts::UBUNTU_LIGHT).ok()
}

/// The built-in face for what a font lacks: arrows, mathematics, Greek and other symbols.
struct Spare(Option<FontRef<'static>>);

impl Spare {
    fn new() -> Spare {
        Spare(FontRef::try_from_slice(epaint_default_fonts::HACK_REGULAR).ok())
    }

    /// The face that draws `c`, when the text's own doesn't.
    fn of(&self, c: char) -> Option<&FontRef<'static>> {
        self.0.as_ref().filter(|f| f.glyph_id(c).0 != 0)
    }
}

/// Whether the built-in face draws `c`.
pub fn has_glyph(c: char) -> bool {
    face().is_some_and(|f| f.glyph_id(c).0 != 0)
}

/// Line height as a multiple of the font size.
pub const LINE_HEIGHT: f64 = 1.2;

/// Maximum characters laid out per block (longer text is cut).
pub const MAX_CHARS: usize = 20_000;

/// Advance width of `text` at `size` in the built-in face.
pub fn measure(text: &str, size: f64) -> f64 {
    measure_in("", text, size)
}

/// Advance width of `text` at `size` in a font family.
pub fn measure_in(font: &str, text: &str, size: f64) -> f64 {
    let Some(f) = fonts::face_of(font) else { return text.chars().count() as f64 * size * 0.5 };
    let em = f.units_per_em().unwrap_or(1000.0) as f64;
    let mut w = 0.0;
    let mut prev = None;
    let mut spare = None;
    for c in text.chars().take(MAX_CHARS) {
        let g = f.glyph_id(c);
        if g.0 == 0
            && let Some(o) = spare.get_or_insert_with(Spare::new).of(c)
        {
            w += o.h_advance_unscaled(o.glyph_id(c)) as f64 * em / o.units_per_em().unwrap_or(1000.0) as f64;
            prev = None;
            continue;
        }
        if let Some(p) = prev {
            w += f.kern_unscaled(p, g) as f64;
        }
        w += f.h_advance_unscaled(g) as f64;
        prev = Some(g);
    }
    w / em * size
}

/// One laid-out line.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub text: String,
    pub width: f64,
    /// Baseline offset from the top of the block (positive down).
    pub baseline: f64,
    /// It begins a paragraph …
    pub first: bool,
    /// … and it ends one.
    pub last: bool,
}

/// A laid-out text block.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Block {
    pub lines: Vec<Line>,
    pub width: f64,
    pub height: f64,
    pub size: f64,
}

/// Breaks `text` into lines no wider than `max_width` (words wrap; an overlong word breaks).
pub fn layout(text: &str, size: f64, max_width: f64) -> Block {
    layout_in("", text, size, max_width)
}

/// [`layout`] in a font family.
pub fn layout_in(font: &str, text: &str, size: f64, max_width: f64) -> Block {
    let measure = |t: &str, size: f64| measure_in(font, t, size);
    let size = if size.is_finite() && size > 0.0 { size.min(100.0) } else { 0.15 };
    let max_width = if max_width.is_finite() && max_width > size { max_width } else { f64::INFINITY };
    let text: String = text.chars().take(MAX_CHARS).collect();
    let mut lines: Vec<String> = Vec::new();
    // How many lines there are at the end of each paragraph.
    let mut ends: Vec<usize> = Vec::new();
    for para in text.split('\n') {
        let mut cur = String::new();
        for word in para.split(' ') {
            let candidate = if cur.is_empty() { word.to_string() } else { format!("{cur} {word}") };
            if measure(&candidate, size) <= max_width || cur.is_empty() && measure(word, size) <= max_width {
                cur = candidate;
                continue;
            }
            if !cur.is_empty() {
                lines.push(std::mem::take(&mut cur));
            }
            // Break a word wider than the line.
            let mut piece = String::new();
            for c in word.chars() {
                piece.push(c);
                if measure(&piece, size) > max_width && piece.chars().count() > 1 {
                    piece.pop();
                    lines.push(std::mem::take(&mut piece));
                    piece.push(c);
                }
            }
            cur = piece;
        }
        lines.push(cur);
        ends.push(lines.len());
    }
    let ascent = fonts::face_of(font).map(|f| f.ascent_unscaled() as f64 / f.units_per_em().unwrap_or(1000.0) as f64).unwrap_or(0.8);
    let lh = size * LINE_HEIGHT;
    let mut block = Block { size, ..Block::default() };
    for (i, l) in lines.into_iter().enumerate() {
        let width = measure(&l, size);
        block.width = block.width.max(width);
        let last = ends.binary_search(&(i + 1)).is_ok();
        let first = i == 0 || ends.binary_search(&i).is_ok();
        block.lines.push(Line { text: l, width, baseline: i as f64 * lh + ascent * size + (lh - size) * 0.5, first, last });
    }
    block.height = block.lines.len() as f64 * lh;
    block
}

/// The outline of `text` at `size` with its baseline starting at `origin`, y-up.
pub fn outline(text: &str, size: f64, origin: Point) -> BezPath {
    outline_in("", text, size, origin)
}

/// [`outline`] in a font family.
pub fn outline_in(font: &str, text: &str, size: f64, origin: Point) -> BezPath {
    fonts::face_of(font).map_or_else(BezPath::new, |f| outline_with(&f, text, size, origin))
}

pub(crate) fn outline_with(f: &impl Font, text: &str, size: f64, origin: Point) -> BezPath {
    let mut path = BezPath::new();
    let em = f.units_per_em().unwrap_or(1000.0) as f64;
    let mut x = 0.0;
    let mut prev = None;
    let mut spare = None;
    for c in text.chars().take(MAX_CHARS) {
        let g = f.glyph_id(c);
        if g.0 == 0
            && let Some(o) = spare.get_or_insert_with(Spare::new).of(c)
        {
            let (g, em) = (o.glyph_id(c), o.units_per_em().unwrap_or(1000.0) as f64);
            glyph(&mut path, o, g, size / em, Point::new(origin.x + x, origin.y));
            x += o.h_advance_unscaled(g) as f64 * size / em;
            prev = None;
            continue;
        }
        if let Some(p) = prev {
            x += f.kern_unscaled(p, g) as f64 * size / em;
        }
        glyph(&mut path, f, g, size / em, Point::new(origin.x + x, origin.y));
        x += f.h_advance_unscaled(g) as f64 * size / em;
        prev = Some(g);
    }
    path
}

/// Adds the outline of a glyph, `k` times its size, at `at`.
fn glyph(path: &mut BezPath, f: &impl Font, g: ab_glyph::GlyphId, k: f64, at: Point) {
    let Some(o) = f.outline(g) else { return };
    let pt = |p: ab_glyph::Point| Point::new(at.x + p.x as f64 * k, at.y + p.y as f64 * k);
    let mut last: Option<Point> = None;
    for curve in &o.curves {
        let (start, end) = match curve {
            OutlineCurve::Line(a, b) => (pt(*a), pt(*b)),
            OutlineCurve::Quad(a, _, b) => (pt(*a), pt(*b)),
            OutlineCurve::Cubic(a, _, _, b) => (pt(*a), pt(*b)),
        };
        if last.is_none_or(|l| (l - start).hypot() > 1e-9) {
            if last.is_some() {
                path.close_path();
            }
            path.move_to(start);
        }
        match curve {
            OutlineCurve::Line(_, _) => path.line_to(end),
            OutlineCurve::Quad(_, c1, _) => path.quad_to(pt(*c1), end),
            OutlineCurve::Cubic(_, c1, c2, _) => path.curve_to(pt(*c1), pt(*c2), end),
        }
        last = Some(end);
    }
    if last.is_some() {
        path.close_path();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// AutoCorrect writes arrows, and the default face has none: they were empty boxes.
    #[test]
    fn what_the_font_lacks_comes_from_another() {
        let boxed = outline("\u{e123}", 1.0, Point::ZERO);
        for c in ["→", "←", "⇒", "≤", "Ω"] {
            let o = outline(c, 1.0, Point::ZERO);
            assert!(!o.elements().is_empty() && o != boxed, "{c}");
            assert!((measure(&format!("a{c}b"), 1.0) - measure("a", 1.0) - measure(c, 1.0) - measure("b", 1.0)).abs() < 0.1, "{c}");
        }
    }

    #[test]
    fn measures_and_wraps() {
        assert!(face().is_some());
        let w = measure("Hola mundo", 0.2);
        assert!(w > 0.5 && w < 2.5, "{w}");
        let b = layout("uno dos tres cuatro cinco seis", 0.2, 1.0);
        assert!(b.lines.len() >= 2);
        assert!(b.lines.iter().all(|l| l.width <= 1.0 + 1e-9));
        let b = layout("supercalifragilisticoespialidoso", 0.2, 0.8);
        assert!(b.lines.len() >= 2, "long words break");
        let b = layout("a\nb", 0.2, f64::NAN);
        assert_eq!(b.lines.len(), 2);
        let b = layout("uno dos tres cuatro cinco seis\nfin", 0.2, 1.0);
        let marks: Vec<(bool, bool)> = b.lines.iter().map(|l| (l.first, l.last)).collect();
        assert_eq!(marks.iter().filter(|m| m.0).count(), 2, "two paragraphs begin");
        assert_eq!(marks.last(), Some(&(true, true)));
        assert!(!outline("Ab", 0.2, Point::ZERO).elements().is_empty());
    }
}
