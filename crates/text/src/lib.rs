//! VisioCraft text (L1): metrics, line breaking and glyph outlines for shape text blocks.
//!
//! One built-in open face (Ubuntu, from `epaint_default_fonts`) is used for measuring and
//! drawing, so text lays out identically on every platform and in the browser. Sizes are in
//! inches (the document's unit); outlines come out y-up, like the shape sheet.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

use ab_glyph::{Font, FontRef, OutlineCurve};
use visiocraft_geom::kurbo::{BezPath, Point};

/// Horizontal alignment.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Align {
    Left,
    #[default]
    Center,
    Right,
}

impl Align {
    /// From the shape sheet's `Para.HorzAlign` (0 left, 1 centre, 2 right).
    pub fn from_cell(v: f64) -> Align {
        match v.round() as i64 {
            0 => Align::Left,
            2 => Align::Right,
            _ => Align::Center,
        }
    }
}

/// The built-in face.
pub fn face() -> Option<FontRef<'static>> {
    FontRef::try_from_slice(epaint_default_fonts::UBUNTU_LIGHT).ok()
}

/// Line height as a multiple of the font size.
pub const LINE_HEIGHT: f64 = 1.2;

/// Maximum characters laid out per block (longer text is cut).
pub const MAX_CHARS: usize = 20_000;

/// Advance width of `text` at `size`.
pub fn measure(text: &str, size: f64) -> f64 {
    let Some(f) = face() else { return text.chars().count() as f64 * size * 0.5 };
    let em = f.units_per_em().unwrap_or(1000.0) as f64;
    let mut w = 0.0;
    let mut prev = None;
    for c in text.chars().take(MAX_CHARS) {
        let g = f.glyph_id(c);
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
    let size = if size.is_finite() && size > 0.0 { size.min(100.0) } else { 0.15 };
    let max_width = if max_width.is_finite() && max_width > size { max_width } else { f64::INFINITY };
    let text: String = text.chars().take(MAX_CHARS).collect();
    let mut lines: Vec<String> = Vec::new();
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
    }
    let ascent = face().map(|f| f.ascent_unscaled() as f64 / f.units_per_em().unwrap_or(1000.0) as f64).unwrap_or(0.8);
    let lh = size * LINE_HEIGHT;
    let mut block = Block { size, ..Block::default() };
    for (i, l) in lines.into_iter().enumerate() {
        let width = measure(&l, size);
        block.width = block.width.max(width);
        block.lines.push(Line { text: l, width, baseline: i as f64 * lh + ascent * size + (lh - size) * 0.5 });
    }
    block.height = block.lines.len() as f64 * lh;
    block
}

/// The outline of `text` at `size` with its baseline starting at `origin`, y-up.
pub fn outline(text: &str, size: f64, origin: Point) -> BezPath {
    let mut path = BezPath::new();
    let Some(f) = face() else { return path };
    let em = f.units_per_em().unwrap_or(1000.0) as f64;
    let k = size / em;
    let mut x = 0.0;
    let mut prev = None;
    for c in text.chars().take(MAX_CHARS) {
        let g = f.glyph_id(c);
        if let Some(p) = prev {
            x += f.kern_unscaled(p, g) as f64;
        }
        if let Some(o) = f.outline(g) {
            let pt = |p: ab_glyph::Point| Point::new(origin.x + (x + p.x as f64) * k, origin.y + p.y as f64 * k);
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
        x += f.h_advance_unscaled(g) as f64;
        prev = Some(g);
    }
    path
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert!(!outline("Ab", 0.2, Point::ZERO).elements().is_empty());
    }
}
