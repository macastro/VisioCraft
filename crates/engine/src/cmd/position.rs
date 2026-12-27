//! Position menu: automatic alignment and spacing, page breaks and turning the diagram round.

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use visiocraft_doc::kurbo::{Rect, Vec2};
use visiocraft_doc::{ShapeId, names, shape_bounds};

use super::effects::within;
use super::{Ids, Toggle, ok};
use crate::registry::{Registry, m};
use crate::{CmdError, Session, fail};

/// Room between shapes when the page says nothing (inches).
const GAP: (f64, f64) = (0.5, 0.5);
/// Room between a shape and the edge of the sheet it is moved from.
const EDGE: f64 = 0.1;
/// Shapes an automatic arrangement handles.
const MOST: usize = 2_000;

#[derive(Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct SpaceParams {
    #[serde(default)]
    pub ids: Option<Vec<u64>>,
    /// Lines the shapes up in rows and columns first.
    #[serde(default)]
    pub align: bool,
    /// Room between shapes, across and down, in inches; given, the page keeps it.
    #[serde(default)]
    pub horizontal: Option<f64>,
    #[serde(default)]
    pub vertical: Option<f64>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DiagramParams {
    #[serde(default)]
    pub ids: Option<Vec<u64>>,
    /// `left`, `right` (a quarter turn), `horizontal` or `vertical` (mirrored).
    pub how: String,
}

/// What is arranged: the given shapes, two or more selected, or the whole page. The members of
/// a container go with it.
fn units(s: &Session, ids: &Option<Vec<u64>>) -> Vec<(ShapeId, Rect)> {
    let Some(page) = s.page() else { return vec![] };
    let list: Vec<ShapeId> = match ids {
        Some(v) => v.iter().map(|i| ShapeId(*i)).collect(),
        None if s.selection.len() >= 2 => s.selection.clone(),
        None => page.z.iter().copied().collect(),
    };
    let mut out: Vec<(ShapeId, Rect)> = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for id in list {
        let Some(sh) = page.shape(id) else { continue };
        let carried = sh.member_of.is_some_and(|c| page.shape(c).is_some());
        if sh.kind.is_one_d() || sh.parent.is_some() || carried || !seen.insert(id) {
            continue;
        }
        let r = shape_bounds(&s.doc, page, sh);
        if r.is_finite() && out.len() < MOST {
            out.push((id, r));
        }
    }
    out
}

/// Moves each shape to its new place.
fn put(s: &mut Session, from: &[(ShapeId, Rect)], to: &[Rect]) -> Result<usize, CmdError> {
    let mut n = 0;
    for ((id, a), b) in from.iter().zip(to) {
        let d = b.origin() - a.origin();
        if d.hypot() > 1e-6 {
            super::shape::move_by(s, &[*id], d.x, d.y)?;
            n += 1;
        }
    }
    Ok(n)
}

fn center(r: &Rect, down: bool) -> f64 {
    if down { r.center().y } else { r.center().x }
}

fn side(r: &Rect, down: bool) -> f64 {
    if down { r.height() } else { r.width() }
}

/// The row (or column) each shape is in: those whose centres are close. Rows are numbered along
/// the axis.
fn lines(boxes: &[Rect], down: bool) -> Vec<usize> {
    let mut order: Vec<usize> = (0..boxes.len()).collect();
    let at = |i: usize| boxes.get(i).map_or(0.0, |r| center(r, down));
    order.sort_by(|a, b| at(*a).total_cmp(&at(*b)));
    let mut out = vec![0; boxes.len()];
    let (mut line, mut first, mut small) = (0, f64::NAN, f64::INFINITY);
    for i in order {
        let size = boxes.get(i).map_or(0.0, |r| side(r, down));
        // Half of the smallest shape: beyond it they are in different rows.
        if !first.is_nan() && at(i) - first > small.min(size) * 0.5 {
            line += 1;
            first = f64::NAN;
            small = f64::INFINITY;
        }
        if first.is_nan() {
            first = at(i);
        }
        small = small.min(size);
        if let Some(o) = out.get_mut(i) {
            *o = line;
        }
    }
    out
}

/// Puts the centres of each row and of each column on one line.
fn aligned(boxes: &[Rect]) -> Vec<Rect> {
    let mut now = boxes.to_vec();
    for down in [true, false] {
        let line = lines(&now, down);
        let mut sum: std::collections::BTreeMap<usize, (f64, f64)> = Default::default();
        for (l, r) in line.iter().zip(&now) {
            let e = sum.entry(*l).or_default();
            *e = (e.0 + center(r, down), e.1 + 1.0);
        }
        for i in 0..now.len() {
            let (Some(l), Some(r)) = (line.get(i), now.get(i).copied()) else { continue };
            let Some((all, n)) = sum.get(l) else { continue };
            let d = all / n - center(&r, down);
            let new = r + if down { Vec2::new(0.0, d) } else { Vec2::new(d, 0.0) };
            // Never on top of one it was apart from.
            let meets = |a: &Rect, b: &Rect| a.x0 < b.x1 - 1e-6 && b.x0 < a.x1 - 1e-6 && a.y0 < b.y1 - 1e-6 && b.y0 < a.y1 - 1e-6;
            let hits = now.iter().enumerate().any(|(j, o)| j != i && meets(&new, o) && !meets(&r, o));
            if !hits && let Some(x) = now.get_mut(i) {
                *x = new;
            }
        }
    }
    now
}

/// Leaves the same room between neighbours along an axis. The lines across the axis move whole,
/// so what was in a column stays in it.
fn spaced(boxes: &[Rect], down: bool, gap: f64) -> Vec<Rect> {
    let (cols, rows) = (lines(boxes, down), lines(boxes, !down));
    let count = cols.iter().max().map_or(0, |m| m + 1);
    // Of each line: its middle, half its size and the rows it is in.
    let mut old = vec![(0.0f64, 0.0f64); count];
    let mut half = vec![0.0f64; count];
    let mut inside: Vec<Vec<(usize, f64)>> = vec![Vec::new(); count];
    for ((c, r), b) in cols.iter().zip(&rows).zip(boxes) {
        if let (Some(o), Some(h), Some(v)) = (old.get_mut(*c), half.get_mut(*c), inside.get_mut(*c)) {
            *o = (o.0 + center(b, down), o.1 + 1.0);
            *h = h.max(side(b, down) / 2.0);
            v.push((*r, side(b, down) / 2.0));
        }
    }
    let old: Vec<f64> = old.iter().map(|(a, n)| *a / n.max(1.0)).collect();
    let mut new: Vec<f64> = Vec::with_capacity(count);
    let mut free = vec![false; count];
    for i in 0..count {
        let mut least: Option<f64> = None;
        for j in 0..i {
            for (row, a) in inside.get(i).into_iter().flatten() {
                for (other, b) in inside.get(j).into_iter().flatten() {
                    if row == other {
                        let v = new.get(j).copied().unwrap_or(0.0) + a + b + gap;
                        least = Some(least.map_or(v, |l: f64| l.max(v)));
                    }
                }
            }
        }
        let here = old.get(i).copied().unwrap_or(0.0);
        let at = match (least, i.checked_sub(1)) {
            (Some(v), _) => v,
            (None, None) => here,
            // It shares no row with those before: as far from the last one as it was.
            (None, Some(p)) => {
                if let Some(f) = free.get_mut(i) {
                    *f = true;
                }
                new.get(p).copied().unwrap_or(0.0) + here - old.get(p).copied().unwrap_or(0.0)
            }
        };
        new.push(at.max(new.last().copied().unwrap_or(f64::NEG_INFINITY)));
    }
    // One that nothing holds stays in the same proportion between its neighbours.
    for i in 1..count.saturating_sub(1) {
        let held = (i + 1..count).any(|j| inside.get(j).into_iter().flatten().any(|(r, _)| inside.get(i).into_iter().flatten().any(|(q, _)| q == r)));
        let (Some(a), Some(b), Some(x)) = (old.get(i - 1), old.get(i + 1), old.get(i)) else { continue };
        if free.get(i) == Some(&true) && !held && b - a > 1e-9 {
            let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
            let (p, q) = (new.get(i - 1).copied().unwrap_or(0.0), new.get(i + 1).copied().unwrap_or(0.0));
            if let Some(n) = new.get_mut(i) {
                *n = p + (q - p) * t;
            }
        }
    }
    // The whole stays where it was.
    let mid = |v: &[f64]| (v.first().copied().unwrap_or(0.0) + v.last().copied().unwrap_or(0.0)) / 2.0;
    let back = mid(&old) - mid(&new);
    boxes
        .iter()
        .zip(&cols)
        .map(|(b, c)| {
            let d = new.get(*c).copied().unwrap_or(0.0) - old.get(*c).copied().unwrap_or(0.0) + back;
            *b + if down { Vec2::new(0.0, d) } else { Vec2::new(d, 0.0) }
        })
        .collect()
}

/// The move along an axis that takes `lo..hi` off the edges of sheets of size `one`. `last` is
/// the end of a page that doesn't grow.
fn off_edge(lo: f64, hi: f64, one: f64, last: Option<f64>) -> f64 {
    let size = hi - lo;
    if one <= 0.5 || size + 2.0 * EDGE > one {
        return 0.0;
    }
    let mut at = lo;
    let sheet = (lo / one).floor();
    let next = (sheet + 1.0) * one;
    if hi > next + 1e-9 {
        // To the side with the most of it.
        at = if next - lo >= hi - next { next - EDGE - size } else { next + EDGE };
    }
    if let Some(end) = last {
        if at < 0.0 {
            at = EDGE;
        } else if at + size > end {
            at = end - EDGE - size;
        }
    }
    at - lo
}

/// Moves the shapes that lie across the edge of a sheet to one side of it.
pub(crate) fn off_breaks(s: &mut Session, ids: &Option<Vec<u64>>) -> Result<usize, CmdError> {
    let Some(page) = s.page().filter(|p| !p.infinite) else { return Ok(0) };
    let (w, h) = page.auto_size.unwrap_or((page.width, page.height));
    let grows = page.auto_size.is_some();
    let (right, top) = ((!grows).then_some(page.width), (!grows).then_some(page.height));
    let list = units(s, ids);
    let to: Vec<Rect> = list.iter().map(|(_, r)| *r + Vec2::new(off_edge(r.x0, r.x1, w, right), off_edge(r.y0, r.y1, h, top))).collect();
    put(s, &list, &to)
}

/// [`off_breaks`], when the page asks for it.
pub(crate) fn respect_breaks(s: &mut Session, ids: &Option<Vec<u64>>) -> Result<(), CmdError> {
    if s.page().is_some_and(|p| p.avoid_breaks) {
        off_breaks(s, ids)?;
    }
    Ok(())
}

fn auto_space(s: &mut Session, p: &SpaceParams) -> Result<Value, CmdError> {
    let kept = s.page().and_then(|g| g.spacing).unwrap_or(GAP);
    let gap = (within(p.horizontal.unwrap_or(kept.0), 0.0, 20.0)?, within(p.vertical.unwrap_or(kept.1), 0.0, 20.0)?);
    if p.horizontal.is_some() || p.vertical.is_some() {
        let page = s.page;
        super::graphics::set_page(s, page, |g| g.spacing = Some(gap))?;
    }
    let list = units(s, &p.ids);
    let mut boxes: Vec<Rect> = list.iter().map(|x| x.1).collect();
    if p.align {
        boxes = aligned(&boxes);
    }
    let boxes = spaced(&spaced(&boxes, false, gap.0), true, gap.1);
    let n = put(s, &list, &boxes)?;
    respect_breaks(s, &p.ids)?;
    Ok(json!({"moved": n, "spacing": [gap.0, gap.1]}))
}

fn turn_diagram(s: &mut Session, p: &DiagramParams) -> Result<Value, CmdError> {
    let turn = |d: Vec2| -> Option<Vec2> {
        Some(match p.how.as_str() {
            "left" => Vec2::new(-d.y, d.x),
            "right" => Vec2::new(d.y, -d.x),
            "horizontal" => Vec2::new(-d.x, d.y),
            "vertical" => Vec2::new(d.x, -d.y),
            _ => return None,
        })
    };
    if turn(Vec2::ZERO).is_none() {
        return Err(CmdError::Params("how must be left, right, horizontal or vertical".into()));
    }
    let list = units(s, &p.ids);
    let Some(all) = list.iter().map(|x| x.1).reduce(|a, b| a.union(b)) else { return fail("the page is empty") };
    let c = all.center();
    let to: Vec<Rect> = list
        .iter()
        .map(|(_, r)| {
            let d = r.center() - c;
            *r + (turn(d).unwrap_or(d) - d)
        })
        .collect();
    // The loose ends of the lines turn too.
    let loose: Vec<ShapeId> = match &p.ids {
        Some(v) => v.iter().map(|i| ShapeId(*i)).collect(),
        None if s.selection.len() >= 2 => s.selection.clone(),
        None => s.page().map(|g| g.z.iter().copied().collect()).unwrap_or_default(),
    };
    for id in loose {
        let Some(sh) = s.shape(id).filter(|x| x.kind.is_one_d() && x.parent.is_none()) else { continue };
        let ends = [(sh.begin_glue.is_none(), names::BEGIN_X, names::BEGIN_Y), (sh.end_glue.is_none(), names::END_X, names::END_Y)];
        for (_, x, y) in ends.into_iter().filter(|e| e.0) {
            let d = Vec2::new(s.num(id, x) - c.x, s.num(id, y) - c.y);
            let q = turn(d).unwrap_or(d);
            s.set_nums(id, &[(x, c.x + q.x), (y, c.y + q.y)])?;
        }
    }
    let n = put(s, &list, &to)?;
    respect_breaks(s, &p.ids)?;
    Ok(json!({"moved": n}))
}

pub fn register(r: &mut Registry) {
    r.add(
        m("arrange.autoAlign", "Auto Align", "Alineación automática", "Home", "Arrange")
            .doc("Lines up the shapes that are almost in a row or in a column: the selected ones or the whole page."),
        |s, p: Ids| {
            let list = units(s, &p.ids);
            let boxes: Vec<Rect> = list.iter().map(|x| x.1).collect();
            let n = put(s, &list, &aligned(&boxes))?;
            respect_breaks(s, &p.ids)?;
            Ok(json!({"moved": n}))
        },
    );
    r.add(
        m("arrange.autoSpace", "Auto Space", "Espaciado automático", "Home", "Arrange")
            .doc("Leaves the same room between neighbouring shapes; with `align`, lines them up first."),
        |s, p: SpaceParams| auto_space(s, &p),
    );
    r.add(
        m("arrange.offPageBreaks", "Move off Page Breaks", "Quitar de saltos de página", "Home", "Arrange")
            .doc("Moves the shapes that lie across the edge of a sheet to one side of it."),
        |s, p: Ids| Ok(json!({"moved": off_breaks(s, &p.ids)?})),
    );
    r.add(
        m("arrange.avoidPageBreaks", "Avoid Page Breaks", "Evitar saltos de página", "Home", "Arrange")
            .doc("Automatic arrangements of this page keep the shapes off the edges of its sheets."),
        |s, p: Toggle| {
            let Some(page) = s.page() else { return fail("no page") };
            let (id, on) = (page.id, p.value.unwrap_or(!page.avoid_breaks));
            super::graphics::set_page(s, id, |g| g.avoid_breaks = on)?;
            if on {
                off_breaks(s, &None)?;
            }
            Ok(json!({"value": on}))
        },
    );
    r.add(
        m("arrange.rotateDiagram", "Rotate Diagram", "Girar diagrama", "Home", "Arrange")
            .doc("Turns or mirrors the arrangement; the shapes themselves stay upright."),
        |s, p: DiagramParams| {
            turn_diagram(s, &p)?;
            ok()
        },
    );
}
