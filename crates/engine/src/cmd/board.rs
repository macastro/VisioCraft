//! Whiteboard (the most-used Miro features): sticky notes, frames, pens, cards, tags, voting,
//! timer, presenting by frames, comments with mentions and reactions, clustering notes and
//! turning a board into a diagram.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;
use visiocraft_doc::kurbo::{Point, Rect};
use visiocraft_doc::{Board, Comment, Reaction, ShapeId, ShapeKind, names, shape_bounds};

use super::shape::{AddParams, add_master};
use super::{Ids, NoParams, ok};
use crate::registry::{Registry, m};
use crate::{CmdError, DocPart, Op, Session, fail};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StickyParams {
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub x: Option<f64>,
    #[serde(default)]
    pub y: Option<f64>,
    /// Note colour (`#FFE98A` yellow by default).
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FrameParams {
    #[serde(default)]
    pub title: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct InkParams {
    /// Points `[x, y]` (or `[x, y, pressure]`) in page inches.
    pub points: Vec<Vec<f64>>,
    #[serde(default)]
    pub highlighter: bool,
    #[serde(default)]
    pub color: Option<String>,
    /// Width in points.
    #[serde(default)]
    pub width: Option<f64>,
    /// Adds the stroke to this ink drawing instead of making another.
    #[serde(default)]
    pub to: Option<u64>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CardParams {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub x: Option<f64>,
    #[serde(default)]
    pub y: Option<f64>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetCardParams {
    #[serde(default)]
    pub id: Option<u64>,
    /// Fields such as `{"estado": "En curso", "responsable": "Ana"}`.
    pub fields: BTreeMap<String, String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TagParams {
    #[serde(default)]
    pub ids: Option<Vec<u64>>,
    pub tag: String,
    #[serde(default)]
    pub remove: bool,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TopicParams {
    /// Parent topic (default: the selection).
    #[serde(default)]
    pub parent: Option<u64>,
    #[serde(default)]
    pub text: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct VoteStartParams {
    /// Votes each person may cast (default 3).
    #[serde(default)]
    pub votes: Option<u32>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct VoteParams {
    pub id: u64,
    /// Remove the vote instead.
    #[serde(default)]
    pub remove: bool,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TimerParams {
    pub minutes: f64,
    /// Start time (seconds since the epoch); default: now.
    #[serde(default)]
    pub now: Option<f64>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PresentParams {
    /// Frame index to show (0-based).
    #[serde(default)]
    pub index: Option<usize>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CommentParams {
    pub text: String,
    /// Anchor shape.
    #[serde(default)]
    pub shape: Option<u64>,
    #[serde(default)]
    pub x: Option<f64>,
    #[serde(default)]
    pub y: Option<f64>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReplyParams {
    pub id: u64,
    pub text: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReactParams {
    pub id: u64,
    pub emoji: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CommentIdParams {
    pub id: u64,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ClusterParams {
    #[serde(default)]
    pub ids: Option<Vec<u64>>,
    /// Group by `tag`, `color` or `text` (shared keywords; default).
    #[serde(default)]
    pub by: Option<String>,
}

fn now() -> f64 {
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0)
    }
    #[cfg(target_arch = "wasm32")]
    {
        0.0
    }
}

fn set_board(s: &mut Session, id: ShapeId, f: impl FnOnce(&mut Board)) -> Result<(), CmdError> {
    let Some(mut sh) = s.shape(id).cloned() else { return fail(format!("no shape {id}")) };
    let mut b = sh.board.take().unwrap_or_default();
    f(&mut b);
    sh.board = Some(b);
    sh.computed.clear();
    s.apply(Op::SetShape { page: s.page, shape: Box::new(sh) })
}

fn set_comments(s: &mut Session, comments: Vec<Comment>) -> Result<(), CmdError> {
    s.apply(Op::SetDoc { part: DocPart::Comments, value: serde_json::to_value(comments).unwrap_or_default() })
}

/// Frames in presentation order (by `order`, then top-to-bottom, left-to-right).
pub fn frames(s: &Session) -> Vec<(ShapeId, Rect)> {
    let Some(page) = s.page() else { return vec![] };
    let mut v: Vec<(ShapeId, Rect, u32)> = page
        .shapes
        .values()
        .filter(|x| x.kind == ShapeKind::Frame)
        .map(|x| (x.id, shape_bounds(&s.doc, page, x), x.board.as_ref().and_then(|b| b.order).unwrap_or(u32::MAX)))
        .collect();
    v.sort_by(|a, b| {
        a.2.cmp(&b.2)
            .then((-a.1.y1).partial_cmp(&-b.1.y1).unwrap_or(std::cmp::Ordering::Equal))
            .then(a.1.x0.partial_cmp(&b.1.x0).unwrap_or(std::cmp::Ordering::Equal))
    });
    v.into_iter().map(|(i, r, _)| (i, r)).collect()
}

/// What a presentation shows, in order: the page's frames, or every page.
pub fn slides(s: &Session) -> Vec<(u32, Option<ShapeId>, Rect)> {
    if !s.view.presenting_pages {
        return frames(s).into_iter().map(|(i, r)| (s.page, Some(i), r)).collect();
    }
    let whole = |p: &visiocraft_doc::Page| (p.id, None, Rect::new(0.0, 0.0, p.width, p.height));
    s.doc.pages.iter().filter(|p| !p.background).map(whole).collect()
}

fn present(s: &mut Session, index: usize) -> Result<serde_json::Value, CmdError> {
    let all = slides(s);
    let i = index.min(all.len().saturating_sub(1));
    let Some((page, frame, r)) = all.get(i).copied() else { return fail("add frames to present") };
    s.view.presenting = Some(i);
    if page != s.page {
        s.page = page;
        s.selection.clear();
    }
    Ok(json!({"index": i, "frames": all.len(), "rect": [r.x0, r.y0, r.x1, r.y1], "frame": frame.map(|f| f.0)}))
}

fn words(t: &str) -> Vec<String> {
    const STOP: &[&str] = &[
        "de", "la", "el", "los", "las", "y", "en", "a", "que", "un", "una", "para", "con", "por", "the", "and", "of", "to", "in", "for", "is", "no",
        "se", "es", "del", "al",
    ];
    t.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| w.chars().count() > 2 && !STOP.contains(w)).map(String::from).collect()
}

/// Groups notes: by tag, colour, or shared keywords (single-link on word overlap).
pub fn cluster_keys(s: &Session, ids: &[ShapeId], by: &str) -> Vec<(String, Vec<ShapeId>)> {
    let Some(page) = s.page() else { return vec![] };
    let mut groups: BTreeMap<String, Vec<ShapeId>> = BTreeMap::new();
    match by {
        "tag" | "color" => {
            for id in ids {
                let Some(sh) = page.shape(*id) else { continue };
                let key = if by == "tag" {
                    sh.board.as_ref().and_then(|b| b.tags.first().cloned()).unwrap_or_else(|| "(sin etiqueta)".into())
                } else {
                    s.doc.value(sh, names::FILL_FOREGND).text()
                };
                groups.entry(key).or_default().push(*id);
            }
        }
        _ => {
            let ws: Vec<(ShapeId, Vec<String>)> = ids.iter().filter_map(|id| page.shape(*id).map(|x| (*id, words(s.doc.text(x))))).collect();
            let n = ws.len();
            let mut parent: Vec<usize> = (0..n).collect();
            fn find(p: &mut [usize], i: usize) -> usize {
                let mut r = i;
                let mut guard = 0;
                while p.get(r).is_some_and(|x| *x != r) && guard < 10_000 {
                    r = p.get(r).copied().unwrap_or(r);
                    guard += 1;
                }
                r
            }
            for i in 0..n {
                for j in (i + 1)..n {
                    let shared = ws[i].1.iter().any(|w| ws[j].1.contains(w));
                    if shared {
                        let (a, b) = (find(&mut parent, i), find(&mut parent, j));
                        if let Some(x) = parent.get_mut(a) {
                            *x = b;
                        }
                    }
                }
            }
            let mut by_root: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
            for i in 0..n {
                let r = find(&mut parent, i);
                by_root.entry(r).or_default().push(i);
            }
            for members in by_root.values() {
                // Name the group after its most common word.
                let mut count: BTreeMap<&str, usize> = BTreeMap::new();
                for i in members {
                    for w in &ws[*i].1 {
                        *count.entry(w.as_str()).or_default() += 1;
                    }
                }
                let name = count.iter().max_by_key(|(_, c)| **c).map(|(w, _)| w.to_string()).unwrap_or_else(|| "otros".into());
                let name = if members.len() == 1 { "otros".to_string() } else { name };
                groups.entry(name).or_default().extend(members.iter().map(|i| ws[*i].0));
            }
        }
    }
    groups.into_iter().collect()
}

/// A note's colour by its name is the soft one of the ribbon, on which ink reads well.
fn note_color(name: &str) -> &str {
    match name.trim().to_lowercase().as_str() {
        "yellow" | "amarillo" => "#FFE98A",
        "green" | "verde" => "#BDE7C6",
        "blue" | "azul" => "#BFD9F7",
        "pink" | "red" | "rosa" | "rojo" => "#F8C9D4",
        "purple" | "violet" | "morado" | "violeta" => "#E2D4F5",
        "orange" | "naranja" => "#FFD1A6",
        "white" | "blanco" => "#FFFFFF",
        _ => name,
    }
}

/// Lays out again the mind map a topic belongs to; its central topic stays where it is.
fn tidy_map(s: &mut Session, topic: ShapeId) -> Result<(), CmdError> {
    use std::collections::{HashMap, HashSet};
    use visiocraft_autolayout::{Algo, LEdge, LNode, Options, layout};
    let Some(page) = s.page() else { return Ok(()) };
    let mut parent: HashMap<ShapeId, ShapeId> = HashMap::new();
    let mut lines: Vec<(ShapeId, ShapeId)> = Vec::new();
    for c in page.shapes.values().filter(|c| c.master.as_deref() == Some("mind.branch")) {
        if let (Some(a), Some(b)) = (c.begin_glue, c.end_glue) {
            parent.entry(b.shape).or_insert(a.shape);
            lines.push((a.shape, b.shape));
        }
    }
    let mut root = topic;
    let mut seen = HashSet::from([topic]);
    while let Some(p) = parent.get(&root).copied().filter(|p| seen.insert(*p)) {
        root = p;
    }
    // From the centre outwards, each topic once, in the order they were added.
    let mut order = vec![root];
    let mut known = HashSet::from([root]);
    let mut edges = Vec::new();
    let mut i = 0;
    while let Some(at) = order.get(i).copied() {
        for (a, b) in lines.iter().filter(|l| l.0 == at) {
            if known.insert(*b) {
                order.push(*b);
                edges.push(LEdge { from: a.0, to: b.0 });
            }
        }
        i += 1;
    }
    let box_of = |id: &ShapeId| page.shape(*id).map(|x| shape_bounds(&s.doc, page, x));
    let nodes: Vec<LNode> = order.iter().filter_map(|id| box_of(id).map(|r| LNode { id: id.0, w: r.width(), h: r.height() })).collect();
    let opts = Options { node_gap: 0.25, layer_gap: 0.4, ..Options::default() };
    let pos = layout(&nodes, &edges, Algo::MindMap, &opts);
    let (Some(centre), Some(new)) = (box_of(&root).map(|r| r.center()), pos.get(&root.0)) else { return Ok(()) };
    let (dx, dy) = (centre.x - new.x, centre.y - new.y);
    let moves: Vec<(ShapeId, f64, f64)> = order
        .iter()
        .filter_map(|id| Some((*id, box_of(id)?.center(), pos.get(&id.0)?)))
        .map(|(id, old, p)| (id, p.x + dx - old.x, p.y + dy - old.y))
        .filter(|m| m.1.abs() > 1e-9 || m.2.abs() > 1e-9)
        .collect();
    for (id, x, y) in moves {
        super::shape::move_by(s, &[id], x, y)?;
    }
    Ok(())
}

pub fn register(r: &mut Registry) {
    r.add(m("sticky.add", "Sticky note", "Nota adhesiva", "Board", "Sticky Notes").key("N"), |s, p: StickyParams| {
        let id = add_master(
            s,
            &AddParams {
                master: "board.sticky".into(),
                x: p.x,
                y: p.y,
                width: None,
                height: None,
                text: Some(p.text),
                container: None,
                select: Some(true),
            },
        )?;
        if let Some(c) = &p.color {
            let c = crate::cmd::format::color(note_color(c))?;
            s.set_cell(id, names::FILL_FOREGND, visiocraft_doc::Cell::value(c.as_str()))?;
        }
        if !p.tags.is_empty() {
            let tags = p.tags.clone();
            set_board(s, id, |b| b.tags = tags)?;
        }
        Ok(json!({"id": id.0}))
    });
    r.add(m("frame.add", "Frame", "Marco", "Board", "Board"), |s, p: FrameParams| {
        let n = frames(s).len() as u32;
        let id = add_master(
            s,
            &AddParams {
                master: "board.frame".into(),
                x: Some(p.x),
                y: Some(p.y),
                width: Some(p.width),
                height: Some(p.height),
                text: Some(p.title),
                container: None,
                select: Some(true),
            },
        )?;
        set_board(s, id, |b| b.order = Some(n))?;
        // Frames sit behind what is on them.
        if let Some(page) = s.page() {
            let mut z: Vec<ShapeId> = page.z.iter().copied().filter(|i| *i != id).collect();
            z.insert(0, id);
            s.apply(Op::Reorder { page: s.page, z })?;
        }
        Ok(json!({"id": id.0}))
    });
    r.add(m("ink.add", "Pen stroke", "Trazo", "Draw", "Tools"), |s, p: InkParams| {
        let pts: Vec<[f64; 3]> = p
            .points
            .iter()
            .filter(|q| q.len() >= 2 && q.iter().all(|v| v.is_finite()))
            .take(50_000)
            .map(|q| [q[0], q[1], q.get(2).copied().unwrap_or(0.5)])
            .collect();
        let mut pts = pts;
        if let Some(to) = p.to.map(ShapeId) {
            // The strokes it had, then the new one: a negative pressure lifts the pen.
            let old = s.shape(to).filter(|x| x.kind == ShapeKind::Ink && x.parent.is_none());
            let Some(ink) = old.and_then(|x| x.board.as_ref()).map(|b| b.ink.clone()) else { return fail("no such shape") };
            let r = s.page().and_then(|pg| pg.shape(to).map(|x| shape_bounds(&s.doc, pg, x))).unwrap_or(Rect::ZERO);
            if let Some(q) = pts.first_mut() {
                q[2] = -1.0;
            }
            let before = ink.iter().map(|q| [q[0] + r.x0, q[1] + r.y0, q[2]]);
            pts = before.chain(pts).take(50_000).collect();
            s.apply(Op::RemoveShape { page: s.page, id: to })?;
        }
        let pts = pts;
        if pts.len() < 2 {
            return Err(CmdError::Params("a stroke needs two or more finite points".into()));
        }
        let (mut x0, mut y0, mut x1, mut y1) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
        for q in &pts {
            x0 = x0.min(q[0]);
            y0 = y0.min(q[1]);
            x1 = x1.max(q[0]);
            y1 = y1.max(q[1]);
        }
        let (w, h) = ((x1 - x0).max(0.01), (y1 - y0).max(0.01));
        let id = add_master(
            s,
            &AddParams {
                master: "board.ink".into(),
                x: Some(x0 + w / 2.0),
                y: Some(y0 + h / 2.0),
                width: Some(w),
                height: Some(h),
                text: None,
                container: None,
                select: Some(false),
            },
        )?;
        let local: Vec<[f64; 3]> = pts.iter().map(|q| [q[0] - x0, q[1] - y0, q[2]]).collect();
        set_board(s, id, |b| b.ink = local)?;
        if p.highlighter {
            s.set_cell(id, names::LINE_COLOR, visiocraft_doc::Cell::value("#F2C811"))?;
            s.set_cell(id, names::LINE_WEIGHT, visiocraft_doc::Cell::value(0.12))?;
            s.set_cell(id, "LineTrans", visiocraft_doc::Cell::value(0.5))?;
        } else if let Some(c) = &p.color {
            s.set_cell(id, names::LINE_COLOR, visiocraft_doc::Cell::value(crate::cmd::format::color(c)?.as_str()))?;
        } else {
            s.set_cell(id, names::LINE_COLOR, visiocraft_doc::Cell::value("#1B1F24"))?;
        }
        if let Some(w) = p.width.filter(|w| w.is_finite()) {
            s.set_cell(id, names::LINE_WEIGHT, visiocraft_doc::Cell::value(w.clamp(0.1, 60.0) / 72.0))?;
        }
        Ok(json!({"id": id.0}))
    });
    r.add(
        m("ink.toShapes", "Ink to Shapes", "Tinta a formas", "Draw", "Convert")
            .doc("Recognizes pen strokes as rectangles, ellipses, triangles or lines."),
        |s, p: Ids| {
            let ids: Vec<ShapeId> = match &p.ids {
                Some(_) => s.targets(&p.ids),
                None => s.page().map(|pg| pg.shapes.values().filter(|x| x.kind == ShapeKind::Ink).map(|x| x.id).collect()).unwrap_or_default(),
            };
            let mut made = Vec::new();
            for id in ids {
                let Some(sh) = s.shape(id).cloned() else { continue };
                let Some(b) = &sh.board else { continue };
                let Some(page) = s.page() else { break };
                let r = shape_bounds(&s.doc, page, &sh);
                let master = recognize(&b.ink, r);
                s.apply(Op::RemoveShape { page: s.page, id })?;
                let n = if master == "basic.line" {
                    let first = b.ink.first().map(|q| Point::new(q[0] + r.x0, q[1] + r.y0)).unwrap_or(r.origin());
                    let last = b.ink.last().map(|q| Point::new(q[0] + r.x0, q[1] + r.y0)).unwrap_or(r.origin());
                    let id = add_master(
                        s,
                        &AddParams {
                            master: master.into(),
                            x: Some(r.center().x),
                            y: Some(r.center().y),
                            width: None,
                            height: None,
                            text: None,
                            container: None,
                            select: Some(false),
                        },
                    )?;
                    s.set_nums(id, &[(names::BEGIN_X, first.x), (names::BEGIN_Y, first.y), (names::END_X, last.x), (names::END_Y, last.y)])?;
                    id
                } else {
                    add_master(
                        s,
                        &AddParams {
                            master: master.into(),
                            x: Some(r.center().x),
                            y: Some(r.center().y),
                            width: Some(r.width().max(0.1)),
                            height: Some(r.height().max(0.1)),
                            text: None,
                            container: None,
                            select: Some(false),
                        },
                    )?
                };
                super::format::themed(s, n)?;
                made.push(json!({"id": n.0, "master": master}));
            }
            Ok(json!({"shapes": made}))
        },
    );
    r.add(
        m("ink.toText", "Ink to Text", "Tinta a texto", "Draw", "Convert").doc("Turns separate handwritten capitals and digits into a text shape."),
        |s, p: Ids| {
            let ids: Vec<ShapeId> = match &p.ids {
                Some(_) => s.targets(&p.ids),
                None => s.page().map(|pg| pg.shapes.values().filter(|x| x.kind == ShapeKind::Ink).map(|x| x.id).collect()).unwrap_or_default(),
            };
            let mut strokes: Vec<Vec<Point>> = Vec::new();
            let mut used = Vec::new();
            let mut area: Option<Rect> = None;
            for id in ids {
                let Some((b, r)) = s.page().and_then(|pg| pg.shape(id).and_then(|x| Some((x.board.clone()?, shape_bounds(&s.doc, pg, x))))) else {
                    continue;
                };
                if b.ink.len() < 2 {
                    continue;
                }
                for (i, q) in b.ink.iter().enumerate() {
                    if i == 0 || q[2] < 0.0 {
                        strokes.push(Vec::new());
                    }
                    if let Some(st) = strokes.last_mut() {
                        st.push(Point::new(q[0] + r.x0, q[1] + r.y0));
                    }
                }
                area = Some(area.map_or(r, |a| a.union(r)));
                used.push(id);
            }
            let text = super::handwriting::read(&strokes);
            let (Some(r), false) = (area, text.is_empty()) else { return fail("there is no handwriting to convert") };
            for id in used {
                if s.shape(id).is_some() {
                    s.apply(Op::RemoveShape { page: s.page, id })?;
                }
            }
            let lines = text.lines().count().max(1) as f64;
            let pt = (r.height() / lines * 72.0).clamp(8.0, 72.0);
            let wide = text.lines().map(|l| visiocraft_text::measure(l, pt / 72.0)).fold(0.5, f64::max) + 0.2;
            let high = pt / 72.0 * 1.25 * lines + 0.1;
            let id = super::draw::label(s, Rect::from_center_size(r.center(), (wide, high)), &text, pt)?;
            s.selection = vec![id];
            Ok(json!({"id": id.0, "text": text}))
        },
    );
    r.add(m("board.addCard", "Card", "Tarjeta", "Board", "Board"), |s, p: CardParams| {
        let id = add_master(
            s,
            &AddParams {
                master: "board.card".into(),
                x: p.x,
                y: p.y,
                width: None,
                height: None,
                text: Some(p.title.unwrap_or_else(|| "Tarea".into())),
                container: None,
                select: Some(true),
            },
        )?;
        Ok(json!({"id": id.0}))
    });
    r.add(m("board.setCard", "Card fields", "Campos de tarjeta", "", ""), |s, p: SetCardParams| {
        let id = match p.id {
            Some(i) => ShapeId(i),
            None => s.selection.first().copied().ok_or_else(|| CmdError::Params("give `id`".into()))?,
        };
        if p.fields.len() > 32 {
            return Err(CmdError::Params("too many fields".into()));
        }
        set_board(s, id, |b| {
            for (k, v) in p.fields {
                match b.fields.iter_mut().find(|(n, _)| *n == k) {
                    Some(f) => f.1 = v,
                    None => b.fields.push((k, v)),
                }
            }
        })?;
        ok()
    });
    r.add(m("board.tag", "Tag", "Etiqueta", "Board", "Board"), |s, p: TagParams| {
        let tag = p.tag.trim().to_string();
        if tag.is_empty() || tag.chars().count() > 40 {
            return Err(CmdError::Params("tags are 1–40 characters".into()));
        }
        for id in s.targets(&p.ids) {
            let t = tag.clone();
            set_board(s, id, |b| {
                if p.remove {
                    b.tags.retain(|x| *x != t);
                } else if !b.tags.contains(&t) {
                    b.tags.push(t);
                }
            })?;
        }
        ok()
    });
    r.add(m("mindmap.addTopic", "Add topic", "Agregar tema", "Board", "Mind Map").key("Tab"), |s, p: TopicParams| {
        let parent = match p.parent {
            Some(i) => ShapeId(i),
            None => s.selection.first().copied().ok_or_else(|| CmdError::Params("select a topic".into()))?,
        };
        let Some(page) = s.page() else { return fail("no page") };
        let Some(ps) = page.shape(parent) else { return fail(format!("no shape {parent}")) };
        let pr = shape_bounds(&s.doc, page, ps);
        let siblings = page.shapes.values().filter(|c| c.kind.is_one_d() && c.begin_glue.is_some_and(|g| g.shape == parent)).count();
        let (x, y) = (pr.x1 + 1.4, pr.center().y - siblings as f64 * 0.8);
        let id = add_master(
            s,
            &AddParams {
                master: "mind.topic".into(),
                x: Some(x),
                y: Some(y),
                width: None,
                height: None,
                text: Some(p.text.unwrap_or_else(|| "Tema".into())),
                container: None,
                select: Some(true),
            },
        )?;
        crate::cmd::connector::connect(
            s,
            &crate::cmd::connector::ConnectParams {
                from: parent.0,
                to: id.0,
                text: None,
                master: Some("mind.branch".into()),
                style: None,
                from_point: None,
                to_point: None,
            },
        )?;
        tidy_map(s, id)?;
        s.selection = vec![id];
        Ok(json!({"id": id.0}))
    });
    r.add(m("vote.start", "Vote", "Votar", "Board", "Session"), |s, p: VoteStartParams| {
        let mut b = s.doc.board.clone();
        b.voting = true;
        b.votes_per_person = p.votes.unwrap_or(3).clamp(1, 100);
        s.apply(Op::SetDoc { part: DocPart::Board, value: serde_json::to_value(&b).unwrap_or_default() })?;
        // A new round clears old votes.
        let ids: Vec<ShapeId> = s
            .page()
            .map(|pg| pg.shapes.values().filter(|x| x.board.as_ref().is_some_and(|b| !b.votes.is_empty())).map(|x| x.id).collect())
            .unwrap_or_default();
        for id in ids {
            set_board(s, id, |b| b.votes.clear())?;
        }
        ok()
    });
    r.add(m("vote.cast", "Cast vote", "Emitir voto", "", ""), |s, p: VoteParams| {
        if !s.doc.board.voting {
            return fail("voting is not open");
        }
        let id = ShapeId(p.id);
        if s.shape(id).is_none_or(|x| !matches!(x.kind, ShapeKind::Sticky | ShapeKind::Card | ShapeKind::Shape)) {
            return fail(format!("can't vote on {id}"));
        }
        let me = s.user.clone();
        let used: usize = s
            .page()
            .map(|pg| pg.shapes.values().filter_map(|x| x.board.as_ref()).map(|b| b.votes.iter().filter(|v| **v == me).count()).sum())
            .unwrap_or(0);
        if !p.remove && used >= s.doc.board.votes_per_person as usize {
            return fail(format!("you have used your {} votes", s.doc.board.votes_per_person));
        }
        set_board(s, id, |b| {
            if p.remove {
                if let Some(i) = b.votes.iter().position(|v| *v == me) {
                    b.votes.remove(i);
                }
            } else {
                b.votes.push(me.clone());
            }
        })?;
        ok()
    });
    r.add(m("vote.end", "End voting", "Terminar votación", "Board", "Session"), |s, _: NoParams| {
        let mut b = s.doc.board.clone();
        b.voting = false;
        s.apply(Op::SetDoc { part: DocPart::Board, value: serde_json::to_value(&b).unwrap_or_default() })?;
        let mut results: Vec<(u64, String, usize)> = s
            .page()
            .map(|pg| {
                pg.shapes
                    .values()
                    .filter_map(|x| x.board.as_ref().filter(|b| !b.votes.is_empty()).map(|b| (x.id.0, s.doc.text(x).to_string(), b.votes.len())))
                    .collect()
            })
            .unwrap_or_default();
        results.sort_by_key(|r| std::cmp::Reverse(r.2));
        Ok(json!({"results": results.iter().map(|(id, t, n)| json!({"id": id, "text": t, "votes": n})).collect::<Vec<_>>()}))
    });
    r.add(m("timer.start", "Timer", "Temporizador", "Board", "Session"), |s, p: TimerParams| {
        if !p.minutes.is_finite() || p.minutes <= 0.0 || p.minutes > 600.0 {
            return Err(CmdError::Params("minutes must be between 0 and 600".into()));
        }
        let mut b = s.doc.board.clone();
        let start = p.now.filter(|v| v.is_finite()).unwrap_or_else(now);
        b.timer_seconds = Some(p.minutes * 60.0);
        b.timer_end = Some(start + p.minutes * 60.0);
        s.apply(Op::SetDoc { part: DocPart::Board, value: serde_json::to_value(&b).unwrap_or_default() })?;
        Ok(json!({"ends": b.timer_end}))
    });
    r.add(m("timer.stop", "Stop timer", "Detener temporizador", "Board", "Session"), |s, _: NoParams| {
        let mut b = s.doc.board.clone();
        b.timer_end = None;
        s.apply(Op::SetDoc { part: DocPart::Board, value: serde_json::to_value(&b).unwrap_or_default() })?;
        ok()
    });
    r.add(
        m("present.start", "Present", "Presentar", "Board", "Session")
            .ro()
            .key("F5")
            .doc("Shows the frames of the page one by one, or the pages when there are no frames."),
        |s, p: PresentParams| {
            s.view.presenting_pages = frames(s).is_empty();
            let first = if s.view.presenting_pages { slides(s).iter().position(|x| x.0 == s.page).unwrap_or(0) } else { 0 };
            present(s, p.index.unwrap_or(first))
        },
    );
    r.add(m("present.next", "Next frame", "Marco siguiente", "", "").ro().key("Right"), |s, _: NoParams| {
        let i = s.view.presenting.map_or(0, |i| i.saturating_add(1));
        present(s, i)
    });
    r.add(m("present.prev", "Previous frame", "Marco anterior", "", "").ro().key("Left"), |s, _: NoParams| {
        let i = s.view.presenting.map_or(0, |i| i.saturating_sub(1));
        present(s, i)
    });
    r.add(m("present.stop", "Stop presenting", "Terminar presentación", "", "").ro().key("Escape"), |s, _: NoParams| {
        s.view.presenting = None;
        ok()
    });
    r.add(m("comment.add", "New Comment", "Nuevo comentario", "Review", "Comments"), |s, p: CommentParams| {
        if p.text.trim().is_empty() || p.text.chars().count() > 10_000 {
            return Err(CmdError::Params("comments are 1–10 000 characters".into()));
        }
        let shape = p.shape.map(ShapeId).filter(|i| s.shape(*i).is_some());
        let id = s.doc.comments.iter().map(|c| c.id).max().unwrap_or(0) + 1;
        let c = Comment {
            id,
            page: s.page,
            shape,
            at: (p.x.unwrap_or(0.0), p.y.unwrap_or(0.0)),
            author: s.user.clone(),
            text: p.text,
            time: now().to_string(),
            replies: vec![],
            reactions: vec![],
            resolved: false,
        };
        let mentions = c.mentions();
        let mut all = s.doc.comments.clone();
        all.push(c);
        set_comments(s, all)?;
        Ok(json!({"id": id, "mentions": mentions}))
    });
    r.add(m("comment.reply", "Reply", "Responder", "Review", "Comments"), |s, p: ReplyParams| {
        let mut all = s.doc.comments.clone();
        let user = s.user.clone();
        let Some(c) = all.iter_mut().find(|c| c.id == p.id) else { return fail(format!("no comment {}", p.id)) };
        let rid = c.replies.len() as u64 + 1;
        c.replies.push(Comment {
            id: rid,
            page: c.page,
            shape: c.shape,
            at: c.at,
            author: user,
            text: p.text,
            time: now().to_string(),
            replies: vec![],
            reactions: vec![],
            resolved: false,
        });
        set_comments(s, all)?;
        ok()
    });
    r.add(m("comment.react", "React", "Reaccionar", "", ""), |s, p: ReactParams| {
        if p.emoji.is_empty() || p.emoji.chars().count() > 8 {
            return Err(CmdError::Params("bad reaction".into()));
        }
        let mut all = s.doc.comments.clone();
        let user = s.user.clone();
        let Some(c) = all.iter_mut().find(|c| c.id == p.id) else { return fail(format!("no comment {}", p.id)) };
        match c.reactions.iter().position(|r| r.emoji == p.emoji && r.by == user) {
            Some(i) => {
                c.reactions.remove(i);
            }
            None => c.reactions.push(Reaction { emoji: p.emoji, by: user }),
        }
        set_comments(s, all)?;
        ok()
    });
    r.add(m("comment.resolve", "Resolve", "Resolver", "Review", "Comments"), |s, p: CommentIdParams| {
        let mut all = s.doc.comments.clone();
        let Some(c) = all.iter_mut().find(|c| c.id == p.id) else { return fail(format!("no comment {}", p.id)) };
        c.resolved = !c.resolved;
        set_comments(s, all)?;
        ok()
    });
    r.add(m("comment.delete", "Delete comment", "Eliminar comentario", "Review", "Comments"), |s, p: CommentIdParams| {
        let mut all = s.doc.comments.clone();
        let before = all.len();
        all.retain(|c| c.id != p.id);
        if all.len() == before {
            return fail(format!("no comment {}", p.id));
        }
        set_comments(s, all)?;
        ok()
    });
    r.add(m("board.cluster", "Cluster", "Agrupar notas", "Board", "Board").doc("Groups sticky notes by shared words, tag or colour and lays the groups out side by side."), |s, p: ClusterParams| {
        let ids: Vec<ShapeId> = match &p.ids {
            Some(_) => s.targets(&p.ids),
            None => s.page().map(|pg| pg.shapes.values().filter(|x| x.kind == ShapeKind::Sticky).map(|x| x.id).collect()).unwrap_or_default(),
        };
        if ids.len() < 2 {
            return fail("select two or more sticky notes");
        }
        let groups = cluster_keys(s, &ids, p.by.as_deref().unwrap_or("text"));
        arrange_clusters(s, &groups)?;
        Ok(json!({"groups": groups.iter().map(|(k, v)| json!({"name": k, "ids": v.iter().map(|i| i.0).collect::<Vec<_>>()})).collect::<Vec<_>>()}))
    });
    r.add(
        m("board.toDiagram", "Convert board to diagram", "Convertir pizarra en diagrama", "Board", "Board")
            .doc("Turns sticky notes into process steps connected in reading order (top-left first), then lays them out."),
        |s, p: Ids| {
            let Some(page) = s.page() else { return fail("no page") };
            let mut notes: Vec<(ShapeId, Rect, String)> = s
                .targets(&p.ids)
                .into_iter()
                .chain(if p.ids.is_none() && s.selection.is_empty() {
                    page.shapes.values().filter(|x| x.kind == ShapeKind::Sticky).map(|x| x.id).collect()
                } else {
                    vec![]
                })
                .filter_map(|id| {
                    page.shape(id).filter(|x| x.kind == ShapeKind::Sticky).map(|x| (id, shape_bounds(&s.doc, page, x), s.doc.text(x).to_string()))
                })
                .collect();
            notes.sort_by(|a, b| {
                (-a.1.y1 / 1.5)
                    .round()
                    .partial_cmp(&(-b.1.y1 / 1.5).round())
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then(a.1.x0.partial_cmp(&b.1.x0).unwrap_or(std::cmp::Ordering::Equal))
            });
            notes.dedup_by_key(|n| n.0);
            if notes.is_empty() {
                return fail("no sticky notes");
            }
            let right = page.shapes.values().filter(|x| x.parent.is_none()).map(|x| shape_bounds(&s.doc, page, x).x1).fold(0.0, f64::max) + 2.0;
            let mut prev: Option<ShapeId> = None;
            let mut made = Vec::new();
            for (i, (_, _, text)) in notes.iter().enumerate() {
                let q = text.trim_end().ends_with('?');
                let master = if i == 0 || i + 1 == notes.len() {
                    "flow.terminator"
                } else if q {
                    "flow.decision"
                } else {
                    "flow.process"
                };
                let id = add_master(
                    s,
                    &AddParams {
                        master: master.into(),
                        x: Some(right + 1.0),
                        y: Some(10.0 - i as f64 * 1.2),
                        width: None,
                        height: None,
                        text: Some(text.clone()),
                        container: None,
                        select: Some(false),
                    },
                )?;
                super::format::themed(s, id)?;
                if let Some(a) = prev {
                    crate::cmd::connector::connect(
                        s,
                        &crate::cmd::connector::ConnectParams {
                            from: a.0,
                            to: id.0,
                            text: None,
                            master: None,
                            style: None,
                            from_point: None,
                            to_point: None,
                        },
                    )?;
                }
                prev = Some(id);
                made.push(id);
            }
            crate::cmd::layout::apply(s, &crate::cmd::layout::LayoutParams { ids: Some(made.iter().map(|i| i.0).collect()), ..Default::default() })?;
            s.selection = made.clone();
            Ok(json!({"ids": made.iter().map(|i| i.0).collect::<Vec<_>>()}))
        },
    );
}

/// Lays clusters out as columns, each under a text heading.
pub fn arrange_clusters(s: &mut Session, groups: &[(String, Vec<ShapeId>)]) -> Result<(), CmdError> {
    let Some(page) = s.page() else { return Ok(()) };
    let all: Vec<ShapeId> = groups.iter().flat_map(|g| g.1.iter().copied()).collect();
    let b = all.iter().filter_map(|i| page.shape(*i).map(|x| shape_bounds(&s.doc, page, x))).reduce(|a, c| a.union(c)).unwrap_or(Rect::ZERO);
    let (x0, top) = (b.x0, b.y1);
    let mut x = x0;
    for (name, ids) in groups {
        let heading = add_master(
            s,
            &AddParams {
                master: "basic.text".into(),
                x: Some(x + 0.8),
                y: Some(top + 0.4),
                width: Some(1.6),
                height: None,
                text: Some(name.clone()),
                container: None,
                select: Some(false),
            },
        )?;
        let _ = heading;
        let mut y = top - 0.2;
        for id in ids {
            let Some(page) = s.page() else { break };
            let Some(sh) = page.shape(*id) else { continue };
            let r = shape_bounds(&s.doc, page, sh);
            let (dx, dy) = (x + r.width() / 2.0 - r.center().x, y - r.height() / 2.0 - r.center().y);
            crate::cmd::shape::move_by(s, &[*id], dx, dy)?;
            y -= r.height() + 0.2;
        }
        x += 2.0;
    }
    Ok(())
}

/// Recognizes a stroke (points relative to `r`'s bottom-left) as a master id.
fn recognize(ink: &[[f64; 3]], r: Rect) -> &'static str {
    let (Some(first), Some(last)) = (ink.first(), ink.last()) else { return "basic.rectangle" };
    let (w, h) = (r.width().max(1e-6), r.height().max(1e-6));
    let closed = ((first[0] - last[0]).hypot(first[1] - last[1])) < 0.25 * w.max(h);
    if !closed || w.min(h) < 0.12 * w.max(h) {
        return "basic.line";
    }
    // Corners: sharp turns along the stroke.
    let mut corners = 0;
    let step = (ink.len() / 24).max(1);
    let pts: Vec<(f64, f64)> = ink.iter().step_by(step).map(|q| (q[0], q[1])).collect();
    for wdw in pts.windows(3) {
        let (a, b, c) = (wdw[0], wdw[1], wdw[2]);
        let (u, v) = ((b.0 - a.0, b.1 - a.1), (c.0 - b.0, c.1 - b.1));
        let (lu, lv) = (u.0.hypot(u.1), v.0.hypot(v.1));
        if lu > 1e-9 && lv > 1e-9 {
            let cos = (u.0 * v.0 + u.1 * v.1) / (lu * lv);
            if cos < 0.45 {
                corners += 1;
            }
        }
    }
    // How far points are from the inscribed ellipse.
    let (cx, cy) = (w / 2.0, h / 2.0);
    let ell: f64 =
        ink.iter().map(|q| (((q[0] - cx) / cx).powi(2) + ((q[1] - cy) / cy).powi(2)).sqrt() - 1.0).map(f64::abs).sum::<f64>() / ink.len() as f64;
    if corners <= 1 && ell < 0.15 {
        "basic.ellipse"
    } else if corners == 2 || corners == 3 && ell > 0.25 {
        "basic.triangle"
    } else {
        "basic.rectangle"
    }
}
