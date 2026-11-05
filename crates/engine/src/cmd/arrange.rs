//! Arrange: align, distribute, z-order, group/ungroup.

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;
use visiocraft_doc::kurbo::Rect;
use visiocraft_doc::{Shape, ShapeId, ShapeKind, names, shape_bounds};

use super::{Ids, ok};
use crate::registry::{Registry, m};
use crate::{CmdError, Op, Session, fail};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AlignParams {
    #[serde(default)]
    pub ids: Option<Vec<u64>>,
    /// `left`, `center`, `right`, `top`, `middle` or `bottom`.
    pub how: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DistributeParams {
    #[serde(default)]
    pub ids: Option<Vec<u64>>,
    /// `horizontal` or `vertical`.
    pub axis: String,
}

fn bounds(s: &Session, ids: &[ShapeId]) -> Vec<(ShapeId, Rect)> {
    let Some(page) = s.page() else { return vec![] };
    ids.iter().filter_map(|id| page.shape(*id).filter(|x| !x.kind.is_one_d()).map(|sh| (*id, shape_bounds(&s.doc, page, sh)))).collect()
}

fn reorder(s: &mut Session, ids: &[ShapeId], front: bool, all_the_way: bool) -> Result<(), CmdError> {
    let Some(page) = s.page() else { return Ok(()) };
    let mut p = page.clone();
    let mut list: Vec<ShapeId> = ids.to_vec();
    if front {
        list.reverse();
    }
    for id in list {
        p.reorder(id, front, all_the_way);
    }
    let z: Vec<ShapeId> = p.z.iter().copied().collect();
    if z != page.z.iter().copied().collect::<Vec<_>>() {
        s.apply(Op::Reorder { page: s.page, z })?;
    }
    Ok(())
}

/// Descendants of a shape, parents before children.
fn descendants(s: &Session, id: ShapeId) -> Vec<Shape> {
    let Some(page) = s.page() else { return vec![] };
    let mut out = Vec::new();
    let mut queue: std::collections::VecDeque<ShapeId> = page.shape(id).map(|x| x.children.iter().copied().collect()).unwrap_or_default();
    while let Some(d) = queue.pop_front() {
        if let Some(sh) = page.shape(d) {
            queue.extend(sh.children.iter().copied());
            out.push(sh.clone());
        }
        if out.len() > 100_000 {
            break;
        }
    }
    out
}

pub fn register(r: &mut Registry) {
    r.add(m("arrange.align", "Align", "Alinear", "Home", "Arrange"), |s, p: AlignParams| {
        let ids = s.targets(&p.ids);
        let b = bounds(s, &ids);
        if b.len() < 2 {
            return fail("select two or more shapes");
        }
        // Visio aligns to the first selected shape.
        let anchor = b.first().map(|x| x.1).unwrap_or(Rect::ZERO);
        for (id, r) in b.iter().skip(1) {
            let (dx, dy) = match p.how.as_str() {
                "left" => (anchor.x0 - r.x0, 0.0),
                "center" => (anchor.center().x - r.center().x, 0.0),
                "right" => (anchor.x1 - r.x1, 0.0),
                "top" => (0.0, anchor.y1 - r.y1),
                "middle" => (0.0, anchor.center().y - r.center().y),
                "bottom" => (0.0, anchor.y0 - r.y0),
                other => return Err(CmdError::Params(format!("how must be left, center, right, top, middle or bottom, not `{other}`"))),
            };
            crate::cmd::shape::move_by(s, &[*id], dx, dy)?;
        }
        ok()
    });
    r.add(m("arrange.distribute", "Distribute", "Distribuir", "Home", "Arrange"), |s, p: DistributeParams| {
        let ids = s.targets(&p.ids);
        let mut b = bounds(s, &ids);
        if b.len() < 3 {
            return fail("select three or more shapes");
        }
        let horiz = match p.axis.as_str() {
            "horizontal" | "h" | "x" => true,
            "vertical" | "v" | "y" => false,
            other => return Err(CmdError::Params(format!("axis must be horizontal or vertical, not `{other}`"))),
        };
        b.sort_by(|a, c| {
            let (x, y) = if horiz { (a.1.center().x, c.1.center().x) } else { (a.1.center().y, c.1.center().y) };
            x.partial_cmp(&y).unwrap_or(std::cmp::Ordering::Equal)
        });
        let (first, last) = (b.first().map(|x| x.1).unwrap_or(Rect::ZERO), b.last().map(|x| x.1).unwrap_or(Rect::ZERO));
        let total: f64 = b.iter().map(|x| if horiz { x.1.width() } else { x.1.height() }).sum();
        let span = if horiz { last.x1 - first.x0 } else { last.y1 - first.y0 };
        let gap = (span - total) / (b.len() - 1) as f64;
        let mut cur = if horiz { first.x0 } else { first.y0 };
        for (id, r) in &b {
            let (dx, dy) = if horiz { (cur - r.x0, 0.0) } else { (0.0, cur - r.y0) };
            crate::cmd::shape::move_by(s, &[*id], dx, dy)?;
            cur += if horiz { r.width() } else { r.height() } + gap;
        }
        ok()
    });
    r.add(m("arrange.bringToFront", "Bring to Front", "Traer al frente", "Home", "Arrange").key("Ctrl+Shift+F"), |s, p: Ids| {
        let ids = s.targets(&p.ids);
        reorder(s, &ids, true, true)?;
        ok()
    });
    r.add(m("arrange.sendToBack", "Send to Back", "Enviar al fondo", "Home", "Arrange").key("Ctrl+Shift+B"), |s, p: Ids| {
        let ids = s.targets(&p.ids);
        reorder(s, &ids, false, true)?;
        ok()
    });
    r.add(m("arrange.bringForward", "Bring Forward", "Traer adelante", "Home", "Arrange"), |s, p: Ids| {
        let ids = s.targets(&p.ids);
        reorder(s, &ids, true, false)?;
        ok()
    });
    r.add(m("arrange.sendBackward", "Send Backward", "Enviar atrás", "Home", "Arrange"), |s, p: Ids| {
        let ids = s.targets(&p.ids);
        reorder(s, &ids, false, false)?;
        ok()
    });
    r.add(m("arrange.group", "Group", "Agrupar", "Home", "Arrange").key("Ctrl+G"), |s, p: Ids| {
        let ids: Vec<ShapeId> = s.targets(&p.ids).into_iter().filter(|i| s.shape(*i).is_some_and(|x| x.parent.is_none())).collect();
        let b = bounds(s, &ids);
        if ids.len() < 2 || b.is_empty() {
            return fail("select two or more shapes");
        }
        let r = b.iter().map(|x| x.1).reduce(|a, c| a.union(c)).unwrap_or(Rect::ZERO);
        let gid = ShapeId(s.doc.next_id);
        s.apply(Op::SetNextId { next: gid.0 + 1 })?;
        let mut g = Shape::new(gid, ShapeKind::Group);
        g.name = format!("Grupo.{}", gid.0);
        g.set(names::PIN_X, r.center().x);
        g.set(names::PIN_Y, r.center().y);
        g.set(names::WIDTH, r.width());
        g.set(names::HEIGHT, r.height());
        g.set(names::LINE_PATTERN, 0.0);
        g.set(names::FILL_PATTERN, 0.0);
        s.apply(Op::AddShape { page: s.page, shape: Box::new(g) })?;
        // Children: pins become group-local (origin at the group's bottom-left).
        for id in &ids {
            let Some(mut c) = s.shape(*id).cloned() else { continue };
            let deeper = descendants(s, *id);
            s.apply(Op::RemoveShape { page: s.page, id: *id })?;
            if c.kind.is_one_d() {
                for (n, d) in [(names::BEGIN_X, r.x0), (names::BEGIN_Y, r.y0), (names::END_X, r.x0), (names::END_Y, r.y0)] {
                    let v = s.doc.num(&c, n) - d;
                    c.set(n, v);
                }
            } else {
                let (x, y) = (s.doc.num(&c, names::PIN_X), s.doc.num(&c, names::PIN_Y));
                c.set(names::PIN_X, x - r.x0);
                c.set(names::PIN_Y, y - r.y0);
            }
            c.parent = Some(gid);
            c.computed.clear();
            s.apply(Op::AddShape { page: s.page, shape: Box::new(c) })?;
            for mut d in deeper {
                d.computed.clear();
                s.apply(Op::AddShape { page: s.page, shape: Box::new(d) })?;
            }
        }
        s.selection = vec![gid];
        Ok(json!({"id": gid.0}))
    });
    r.add(m("arrange.ungroup", "Ungroup", "Desagrupar", "Home", "Arrange").key("Ctrl+Shift+U"), |s, p: Ids| {
        let groups: Vec<ShapeId> = s.targets(&p.ids).into_iter().filter(|i| s.shape(*i).is_some_and(|x| x.kind == ShapeKind::Group)).collect();
        let mut out = Vec::new();
        for gid in groups {
            let Some(page) = s.page() else { break };
            let Some(g) = page.shape(gid).cloned() else { continue };
            let t = visiocraft_doc::transform(&s.doc, page, &g);
            let kids: Vec<Shape> = g.children.iter().filter_map(|k| page.shape(*k).cloned()).collect();
            // Deeper descendants (nested groups) are re-added unchanged after their parents.
            let mut deeper: Vec<Shape> = Vec::new();
            let mut stack: Vec<ShapeId> = kids.iter().flat_map(|k| k.children.iter().copied()).collect();
            while let Some(d) = stack.pop() {
                if let Some(sh) = page.shape(d) {
                    stack.extend(sh.children.iter().copied());
                    deeper.push(sh.clone());
                }
            }
            deeper.sort_by_key(|d| d.id);
            let angle = s.doc.num(&g, names::ANGLE);
            s.apply(Op::RemoveShape { page: s.page, id: gid })?;
            for mut c in kids {
                if c.kind.is_one_d() {
                    for (xn, yn) in [(names::BEGIN_X, names::BEGIN_Y), (names::END_X, names::END_Y)] {
                        let p = t * visiocraft_doc::kurbo::Point::new(s.doc.num(&c, xn), s.doc.num(&c, yn));
                        c.set(xn, p.x);
                        c.set(yn, p.y);
                    }
                } else {
                    let p = t * visiocraft_doc::kurbo::Point::new(s.doc.num(&c, names::PIN_X), s.doc.num(&c, names::PIN_Y));
                    let a = s.doc.num(&c, names::ANGLE) + angle;
                    c.set(names::PIN_X, p.x);
                    c.set(names::PIN_Y, p.y);
                    if a != 0.0 {
                        c.set(names::ANGLE, a);
                    }
                }
                c.parent = None;
                c.computed.clear();
                out.push(c.id);
                s.apply(Op::AddShape { page: s.page, shape: Box::new(c) })?;
            }
            // Parents before children.
            let mut pending = deeper;
            for _ in 0..64 {
                if pending.is_empty() {
                    break;
                }
                let (ready, rest): (Vec<Shape>, Vec<Shape>) = pending.into_iter().partition(|d| d.parent.is_some_and(|p| s.shape(p).is_some()));
                for mut d in ready {
                    d.computed.clear();
                    s.apply(Op::AddShape { page: s.page, shape: Box::new(d) })?;
                }
                pending = rest;
            }
        }
        s.selection = out;
        ok()
    });
}
