//! VisioCraft collaboration core (L2, ADR-3) — no network.
//!
//! Every edit is an [`Op`] with identity: the engine applies documents changes **only** through
//! [`apply`], so the journal of operations replays to the same document (`replay(ops) ==
//! snapshot`), drives the revision history and the AI preview, and is what collaborators send.
//!
//! Operations carry **inputs** (cell constants and formulas), never formula results: every client
//! recalculates with the same deterministic engine, so all converge (plan Anexo B, C2-3).
//!
//! The [`Server`] gives operations a total order; a [`Client`] keeps its unacknowledged operations
//! and rebases them over remote ones (last writer wins per cell / shape field, which converges
//! because every client applies the same server order).
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

use serde::{Deserialize, Serialize};
use serde_json::Value;
use visiocraft_doc::{Cell, Document, Glue, Page, Shape, ShapeId};

/// Which end of a connector.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum End {
    Begin,
    End,
}

/// A document-level part replaced as a whole.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DocPart {
    Meta,
    Theme,
    Styles,
    Masters,
    Data,
    DataRules,
    Comments,
    Board,
}

/// One edit.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase")]
pub enum Op {
    AddShape {
        page: u32,
        shape: Box<Shape>,
    },
    RemoveShape {
        page: u32,
        id: ShapeId,
    },
    /// Sets (or with `None` clears) a local cell.
    SetCell {
        page: u32,
        id: ShapeId,
        name: String,
        cell: Option<Cell>,
    },
    /// Sets (or clears) several local cells of one shape at once.
    SetCells {
        page: u32,
        id: ShapeId,
        cells: Vec<(String, Option<Cell>)>,
    },
    SetText {
        page: u32,
        id: ShapeId,
        text: Option<String>,
    },
    SetGlue {
        page: u32,
        id: ShapeId,
        end: End,
        glue: Option<Glue>,
    },
    /// Replaces a shape's non-cell fields (kind, geometry, children, board…) keeping its cells.
    SetShape {
        page: u32,
        shape: Box<Shape>,
    },
    /// The top-level z-order.
    Reorder {
        page: u32,
        z: Vec<ShapeId>,
    },
    AddPage {
        index: usize,
        page: Box<Page>,
    },
    RemovePage {
        id: u32,
    },
    /// Page fields other than shapes (name, size, scale, layers, background…).
    SetPage {
        page: Box<Page>,
    },
    SetDoc {
        part: DocPart,
        value: Value,
    },
    /// Moves the id allocator forward (so replicas allocate the same ids).
    SetNextId {
        next: u64,
    },
}

/// Errors applying an operation.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum OpError {
    #[error("no page {0}")]
    NoPage(u32),
    #[error("no shape {0}")]
    NoShape(ShapeId),
    #[error("bad value: {0}")]
    BadValue(String),
}

fn page_mut(doc: &mut Document, id: u32) -> Result<&mut Page, OpError> {
    doc.page_mut(id).ok_or(OpError::NoPage(id))
}

/// Applies one operation.
pub fn apply(doc: &mut Document, op: &Op) -> Result<(), OpError> {
    match op {
        Op::AddShape { page, shape } => {
            let p = page_mut(doc, *page)?;
            if p.shapes.contains_key(&shape.id) {
                return Err(OpError::BadValue(format!("shape {} exists", shape.id)));
            }
            let mut s = (**shape).clone();
            s.children.clear();
            p.add(s);
            // Children listed on the shape that already exist are re-attached in order.
            let kids: Vec<ShapeId> = shape.children.iter().copied().filter(|c| p.shapes.contains_key(c)).collect();
            if let Some(s) = p.shape_mut(shape.id) {
                for k in kids {
                    if !s.children.contains(&k) {
                        s.children.push(k);
                    }
                }
            }
            if doc.next_id <= shape.id.0 {
                doc.next_id = shape.id.0.saturating_add(1);
            }
        }
        Op::RemoveShape { page, id } => {
            let p = page_mut(doc, *page)?;
            if p.remove(*id).is_empty() {
                return Err(OpError::NoShape(*id));
            }
        }
        Op::SetCell { page, id, name, cell } => {
            let s = page_mut(doc, *page)?.shape_mut(*id).ok_or(OpError::NoShape(*id))?;
            match cell {
                Some(c) => {
                    s.cells.insert(name.clone(), c.clone());
                }
                None => {
                    s.cells.remove(name);
                }
            }
            s.computed.remove(name);
        }
        Op::SetCells { page, id, cells } => {
            let s = page_mut(doc, *page)?.shape_mut(*id).ok_or(OpError::NoShape(*id))?;
            for (name, cell) in cells {
                match cell {
                    Some(c) => {
                        s.cells.insert(name.clone(), c.clone());
                    }
                    None => {
                        s.cells.remove(name);
                    }
                }
                s.computed.remove(name);
            }
        }
        Op::SetText { page, id, text } => {
            page_mut(doc, *page)?.shape_mut(*id).ok_or(OpError::NoShape(*id))?.text = text.clone();
        }
        Op::SetGlue { page, id, end, glue } => {
            let s = page_mut(doc, *page)?.shape_mut(*id).ok_or(OpError::NoShape(*id))?;
            match end {
                End::Begin => s.begin_glue = *glue,
                End::End => s.end_glue = *glue,
            }
        }
        Op::SetShape { page, shape } => {
            let p = page_mut(doc, *page)?;
            let old = p.shape_mut(shape.id).ok_or(OpError::NoShape(shape.id))?;
            let cells = old.cells.clone();
            let computed = std::mem::take(&mut old.computed);
            *old = (**shape).clone();
            old.cells = cells;
            old.computed = computed;
        }
        Op::Reorder { page, z } => {
            let p = page_mut(doc, *page)?;
            let mut seen = std::collections::HashSet::new();
            let mut nz: imbl::Vector<ShapeId> = z.iter().copied().filter(|id| p.shapes.contains_key(id) && seen.insert(*id)).collect();
            // Anything top-level that the op didn't mention stays, on top.
            for id in p.z.iter() {
                if !seen.contains(id) {
                    nz.push_back(*id);
                }
            }
            p.z = nz;
        }
        Op::AddPage { index, page } => {
            if doc.page(page.id).is_some() {
                return Err(OpError::BadValue(format!("page {} exists", page.id)));
            }
            let i = (*index).min(doc.pages.len());
            doc.pages.insert(i, (**page).clone());
        }
        Op::RemovePage { id } => {
            let before = doc.pages.len();
            doc.pages.retain(|p| p.id != *id);
            if doc.pages.len() == before {
                return Err(OpError::NoPage(*id));
            }
        }
        Op::SetPage { page } => {
            let p = page_mut(doc, page.id)?;
            let shapes = p.shapes.clone();
            let z = p.z.clone();
            *p = (**page).clone();
            p.shapes = shapes;
            p.z = z;
        }
        Op::SetDoc { part, value } => {
            let bad = |e: serde_json::Error| OpError::BadValue(e.to_string());
            let v = value.clone();
            match part {
                DocPart::Meta => doc.meta = serde_json::from_value(v).map_err(bad)?,
                DocPart::Theme => doc.theme = serde_json::from_value(v).map_err(bad)?,
                DocPart::Styles => doc.styles = serde_json::from_value(v).map_err(bad)?,
                DocPart::Masters => doc.masters = serde_json::from_value(v).map_err(bad)?,
                DocPart::Data => doc.data = serde_json::from_value(v).map_err(bad)?,
                DocPart::DataRules => doc.data_rules = serde_json::from_value(v).map_err(bad)?,
                DocPart::Comments => doc.comments = serde_json::from_value(v).map_err(bad)?,
                DocPart::Board => doc.board = serde_json::from_value(v).map_err(bad)?,
            }
        }
        Op::SetNextId { next } => doc.next_id = doc.next_id.max(*next),
    }
    Ok(())
}

/// Replays operations onto a document.
pub fn replay(doc: &mut Document, ops: &[Op]) -> Result<(), OpError> {
    for op in ops {
        apply(doc, op)?;
    }
    Ok(())
}

/// A document part as an operation value.
pub fn doc_part(doc: &Document, part: DocPart) -> Value {
    let r = match part {
        DocPart::Meta => serde_json::to_value(&doc.meta),
        DocPart::Theme => serde_json::to_value(&doc.theme),
        DocPart::Styles => serde_json::to_value(&doc.styles),
        DocPart::Masters => serde_json::to_value(&doc.masters),
        DocPart::Data => serde_json::to_value(&doc.data),
        DocPart::DataRules => serde_json::to_value(&doc.data_rules),
        DocPart::Comments => serde_json::to_value(&doc.comments),
        DocPart::Board => serde_json::to_value(&doc.board),
    };
    r.unwrap_or(Value::Null)
}

/// The inverse of an operation against the document **before** it was applied (for per-user
/// undo in a shared document).
pub fn inverse(before: &Document, op: &Op) -> Vec<Op> {
    match op {
        Op::AddShape { page, shape } => vec![Op::RemoveShape { page: *page, id: shape.id }],
        Op::RemoveShape { page, id } => {
            let Some(p) = before.page(*page) else { return vec![] };
            // The shape, its descendants, and the glue of connectors that pointed at them.
            let mut ops = Vec::new();
            let mut stack = vec![*id];
            let mut gone = Vec::new();
            while let Some(s) = stack.pop() {
                if let Some(sh) = p.shape(s) {
                    gone.push(s);
                    stack.extend(sh.children.iter().copied());
                    let mut copy = sh.clone();
                    copy.computed.clear();
                    ops.push(Op::AddShape { page: *page, shape: Box::new(copy) });
                }
            }
            for (cid, c) in p.shapes.iter() {
                for (end, g) in [(End::Begin, c.begin_glue), (End::End, c.end_glue)] {
                    if let Some(g) = g
                        && gone.contains(&g.shape)
                        && !gone.contains(cid)
                    {
                        ops.push(Op::SetGlue { page: *page, id: *cid, end, glue: Some(g) });
                    }
                }
            }
            ops.push(Op::Reorder { page: *page, z: p.z.iter().copied().collect() });
            ops
        }
        Op::SetCell { page, id, name, .. } => {
            let old = before.page(*page).and_then(|p| p.shape(*id)).and_then(|s| s.cells.get(name)).cloned();
            vec![Op::SetCell { page: *page, id: *id, name: name.clone(), cell: old }]
        }
        Op::SetCells { page, id, cells } => {
            let s = before.page(*page).and_then(|p| p.shape(*id));
            let old = cells.iter().map(|(n, _)| (n.clone(), s.and_then(|s| s.cells.get(n)).cloned())).collect();
            vec![Op::SetCells { page: *page, id: *id, cells: old }]
        }
        Op::SetText { page, id, .. } => {
            let old = before.page(*page).and_then(|p| p.shape(*id)).and_then(|s| s.text.clone());
            vec![Op::SetText { page: *page, id: *id, text: old }]
        }
        Op::SetGlue { page, id, end, .. } => {
            let s = before.page(*page).and_then(|p| p.shape(*id));
            let old = s.and_then(|s| if *end == End::Begin { s.begin_glue } else { s.end_glue });
            vec![Op::SetGlue { page: *page, id: *id, end: *end, glue: old }]
        }
        Op::SetShape { page, shape } => match before.page(*page).and_then(|p| p.shape(shape.id)) {
            Some(s) => vec![Op::SetShape { page: *page, shape: Box::new(s.clone()) }],
            None => vec![],
        },
        Op::Reorder { page, .. } => {
            before.page(*page).map(|p| vec![Op::Reorder { page: *page, z: p.z.iter().copied().collect() }]).unwrap_or_default()
        }
        Op::AddPage { page, .. } => vec![Op::RemovePage { id: page.id }],
        Op::RemovePage { id } => {
            let index = before.pages.iter().position(|p| p.id == *id).unwrap_or(0);
            before.page(*id).map(|p| vec![Op::AddPage { index, page: Box::new(p.clone()) }]).unwrap_or_default()
        }
        Op::SetPage { page } => before.page(page.id).map(|p| vec![Op::SetPage { page: Box::new(p.clone()) }]).unwrap_or_default(),
        Op::SetDoc { part, .. } => vec![Op::SetDoc { part: *part, value: doc_part(before, *part) }],
        Op::SetNextId { .. } => vec![],
    }
}

/// An operation stamped by the server.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stamped {
    pub seq: u64,
    pub client: String,
    /// The client's own counter, so it recognises its operations coming back.
    pub local: u64,
    pub ops: Vec<Op>,
}

/// The ordering server (network-free): applies batches in arrival order and stamps them.
#[derive(Debug, Default, Clone)]
pub struct Server {
    pub doc: Document,
    pub log: Vec<Stamped>,
}

impl Server {
    pub fn new(doc: Document) -> Server {
        Server { doc, log: Vec::new() }
    }

    /// Accepts a batch: ops that fail against the current document are dropped (the client
    /// will see the server's state on its next pull).
    pub fn submit(&mut self, client: &str, local: u64, ops: Vec<Op>) -> Stamped {
        let mut kept = Vec::new();
        for op in ops {
            let mut trial = self.doc.clone();
            if apply(&mut trial, &op).is_ok() {
                self.doc = trial;
                kept.push(op);
            }
        }
        let st = Stamped { seq: self.log.len() as u64 + 1, client: client.to_string(), local, ops: kept };
        self.log.push(st.clone());
        st
    }

    /// Everything after `seq`.
    pub fn since(&self, seq: u64) -> &[Stamped] {
        let start = (seq as usize).min(self.log.len());
        self.log.get(start..).unwrap_or(&[])
    }
}

/// A client replica: the confirmed document from the server plus its own pending batches.
#[derive(Debug, Clone)]
pub struct Client {
    pub id: String,
    /// The server state as of `seq`.
    pub confirmed: Document,
    pub seq: u64,
    /// Local batches not yet acknowledged.
    pub pending: Vec<(u64, Vec<Op>)>,
    next_local: u64,
    /// What the user sees: confirmed + pending.
    pub doc: Document,
}

impl Client {
    pub fn new(id: &str, doc: Document) -> Client {
        Client { id: id.to_string(), confirmed: doc.clone(), seq: 0, pending: Vec::new(), next_local: 1, doc }
    }

    /// A local edit: applied right away, queued for the server. Returns its local id.
    pub fn edit(&mut self, ops: Vec<Op>) -> u64 {
        let ok: Vec<Op> = ops.into_iter().filter(|op| apply(&mut self.doc, op).is_ok()).collect();
        let id = self.next_local;
        self.next_local += 1;
        self.pending.push((id, ok));
        id
    }

    /// Takes the batches to send.
    pub fn outbox(&self) -> Vec<(u64, Vec<Op>)> {
        self.pending.clone()
    }

    /// Receives stamped batches (in order): own ones are acknowledged, others applied; then the
    /// pending batches are rebased on top.
    pub fn receive(&mut self, batches: &[Stamped]) {
        for b in batches {
            if b.seq <= self.seq {
                continue;
            }
            let _ = replay(&mut self.confirmed, &b.ops);
            self.seq = b.seq;
            if b.client == self.id {
                self.pending.retain(|(l, _)| *l != b.local);
            }
        }
        let mut view = self.confirmed.clone();
        for (_, ops) in &self.pending {
            for op in ops {
                let _ = apply(&mut view, op);
            }
        }
        self.doc = view;
    }
}

/// Per-user undo stack for a shared document: each entry is the inverse of one user's batch.
#[derive(Debug, Default, Clone)]
pub struct UserUndo {
    stack: Vec<Vec<Op>>,
}

impl UserUndo {
    /// Records a batch about to be applied to `before`.
    pub fn record(&mut self, before: &Document, ops: &[Op]) {
        let mut doc = before.clone();
        let mut inv = Vec::new();
        for op in ops {
            let mut i = inverse(&doc, op);
            let _ = apply(&mut doc, op);
            i.extend(inv);
            inv = i;
        }
        self.stack.push(inv);
    }
    /// The operations that undo this user's last batch (others' later edits stay).
    pub fn pop(&mut self) -> Option<Vec<Op>> {
        self.stack.pop()
    }
}

#[cfg(test)]
mod tests;

/// The operations that turn `from` into `to` (pages, shapes, cells, text, glue, z-order, document
/// parts). Used to restore a revision as an ordinary, undoable, shareable change.
pub fn diff_ops(from: &Document, to: &Document) -> Vec<Op> {
    let mut ops = Vec::new();
    for part in
        [DocPart::Meta, DocPart::Theme, DocPart::Styles, DocPart::Masters, DocPart::Data, DocPart::DataRules, DocPart::Comments, DocPart::Board]
    {
        let (a, b) = (doc_part(from, part), doc_part(to, part));
        if a != b {
            ops.push(Op::SetDoc { part, value: b });
        }
    }
    for p in &from.pages {
        if to.page(p.id).is_none() {
            ops.push(Op::RemovePage { id: p.id });
        }
    }
    for (index, tp) in to.pages.iter().enumerate() {
        let Some(fp) = from.page(tp.id) else {
            let mut empty = tp.clone();
            empty.shapes = Default::default();
            empty.z = Default::default();
            ops.push(Op::AddPage { index, page: Box::new(empty) });
            let fresh = Page { shapes: Default::default(), z: Default::default(), ..tp.clone() };
            page_diff(&fresh, tp, &mut ops);
            continue;
        };
        let mut a = fp.clone();
        a.shapes = Default::default();
        a.z = Default::default();
        let mut b = tp.clone();
        b.shapes = Default::default();
        b.z = Default::default();
        if a != b {
            ops.push(Op::SetPage { page: Box::new(tp.clone()) });
        }
        page_diff(fp, tp, &mut ops);
    }
    ops
}

fn page_diff(fp: &Page, tp: &Page, ops: &mut Vec<Op>) {
    let page = tp.id;
    for id in fp.shapes.keys() {
        if !tp.shapes.contains_key(id) && fp.shape(*id).is_some_and(|s| s.parent.is_none_or(|p| tp.shapes.contains_key(&p))) {
            ops.push(Op::RemoveShape { page, id: *id });
        }
    }
    // Parents before children.
    let mut added: Vec<&Shape> = tp.shapes.values().filter(|s| !fp.shapes.contains_key(&s.id)).collect();
    added.sort_by_key(|s| {
        let mut d = 0;
        let mut cur = s.parent;
        while let Some(p) = cur {
            d += 1;
            cur = tp.shape(p).and_then(|x| x.parent);
            if d > 64 {
                break;
            }
        }
        d
    });
    for s in added {
        let mut c = s.clone();
        c.computed.clear();
        ops.push(Op::AddShape { page, shape: Box::new(c) });
    }
    for (id, t) in tp.shapes.iter() {
        let Some(f) = fp.shape(*id) else { continue };
        let mut cells: Vec<(String, Option<Cell>)> = Vec::new();
        for (n, c) in t.cells.iter() {
            if f.cells.get(n) != Some(c) {
                cells.push((n.clone(), Some(c.clone())));
            }
        }
        for n in f.cells.keys() {
            if !t.cells.contains_key(n) {
                cells.push((n.clone(), None));
            }
        }
        if !cells.is_empty() {
            ops.push(Op::SetCells { page, id: *id, cells });
        }
        let mut fa = f.clone();
        let mut ta = t.clone();
        fa.cells = Default::default();
        ta.cells = Default::default();
        fa.computed = Default::default();
        ta.computed = Default::default();
        if fa != ta {
            ops.push(Op::SetShape { page, shape: Box::new(ta) });
        }
    }
    if fp.z != tp.z {
        ops.push(Op::Reorder { page, z: tp.z.iter().copied().collect() });
    }
}

/// Messages between collaborators and the server (JSON over WebSocket).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "camelCase")]
pub enum Wire {
    /// Client → server: join a room with an invite token.
    Hello {
        room: String,
        token: String,
        name: String,
    },
    /// Server → client: welcome, the room's state and your role.
    Welcome {
        client: String,
        role: Role,
        seq: u64,
        doc: Box<Document>,
    },
    /// Client → server: a batch of local operations.
    Ops {
        local: u64,
        ops: Vec<Op>,
    },
    /// Server → everyone: an ordered batch.
    Stamped(Stamped),
    /// Presence: pointer, page, selection, visible area.
    Presence(Presence),
    /// Server → client: everyone in the room.
    Peers {
        peers: Vec<Presence>,
    },
    /// Client → server: an invite link for a role (owners only).
    Invite {
        role: Role,
    },
    InviteLink {
        token: String,
        role: Role,
    },
    /// Client → server: the revision list; server → client: revisions.
    History,
    Revisions {
        revisions: Vec<Revision>,
    },
    /// Client → server: bring the room back to a revision (as a new batch).
    Restore {
        seq: u64,
    },
    /// Server → client: something was refused.
    Refused {
        reason: String,
    },
    /// Client → server: send me the whole document (after a conflict).
    Snapshot,
}

/// A collaborator's permission.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Role {
    Owner,
    Editor,
    Commenter,
    Viewer,
}

impl Role {
    /// Whether this role may send these operations.
    pub fn allows(self, ops: &[Op]) -> bool {
        match self {
            Role::Owner | Role::Editor => true,
            Role::Commenter => ops.iter().all(|o| matches!(o, Op::SetDoc { part: DocPart::Comments, .. })),
            Role::Viewer => false,
        }
    }
}

/// Where a collaborator is.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
pub struct Presence {
    pub client: String,
    pub name: String,
    pub color: String,
    pub page: u32,
    #[serde(default)]
    pub cursor: Option<(f64, f64)>,
    #[serde(default)]
    pub selection: Vec<ShapeId>,
    /// Visible page area (x0, y0, x1, y1), for "follow".
    #[serde(default)]
    pub view: Option<[f64; 4]>,
}

/// A revision in the room's history.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Revision {
    pub seq: u64,
    pub client: String,
    pub ops: usize,
    pub time: f64,
}
