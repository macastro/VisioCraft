//! VisioCraft engine (L5).
//!
//! A [`Session`] holds the document, the current page, the selection and the undo history.
//! **Everything is a command** ([`registry`]): the ribbon, shortcuts, CLI, control channel, MCP and
//! the assistant all call [`Session::run`] with a command id and JSON params.
//!
//! Every document change goes through [`Session::apply`] as a collaboration [`Op`]: the journal
//! replays to the same document, undo applies the recorded inverse operations, and the AI
//! preview is a branch of operations. After each command the cells are recalculated
//! incrementally, container membership refreshed and affected connectors re-routed.
//!
//! [`Session::run`] is guarded: an escaped panic becomes an error and the document is restored.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

pub mod catalog;
pub mod cmd;
pub mod corpus;
pub mod live;
pub mod registry;
mod route;
pub mod sample;

use std::collections::BTreeSet;
use std::rc::Rc;

use serde::Serialize;
use serde_json::Value;
use visiocraft_cells::{Key, Recalc};
pub use visiocraft_collab::{DocPart, End, Op};
pub use visiocraft_doc as doc;
use visiocraft_doc::{Cell, CellValue, Document, Page, Shape, ShapeId};
pub use visiocraft_graph::Graph;

pub use registry::{CommandSpec, Registry};

/// Command errors.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum CmdError {
    #[error("unknown command `{0}`")]
    Unknown(String),
    #[error("bad parameters: {0}")]
    Params(String),
    #[error("{0}")]
    Failed(String),
    #[error("not available: {0}")]
    Disabled(String),
    #[error("internal error (the document was restored): {0}")]
    Internal(String),
}

impl From<visiocraft_collab::OpError> for CmdError {
    fn from(e: visiocraft_collab::OpError) -> Self {
        CmdError::Failed(e.to_string())
    }
}

impl From<visiocraft_formats::FormatError> for CmdError {
    fn from(e: visiocraft_formats::FormatError) -> Self {
        CmdError::Failed(e.to_string())
    }
}

/// Shorthand for a failed command.
pub fn fail<T>(msg: impl Into<String>) -> Result<T, CmdError> {
    Err(CmdError::Failed(msg.into()))
}

/// One undo step.
#[derive(Debug, Clone)]
struct Step {
    label: String,
    ops: Vec<Op>,
    inverse: Vec<Op>,
    page: u32,
    selection: Vec<ShapeId>,
}

/// View state (per session, not in the document, not undoable).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct View {
    pub zoom: f64,
    pub grid: bool,
    pub snap: bool,
    pub guides: bool,
    pub rulers: bool,
    pub connection_points: bool,
    pub page_breaks: bool,
    pub glue_to_shapes: bool,
    pub dynamic_layout: bool,
    pub line_jumps: bool,
    pub language: String,
    /// The presenting frame (whiteboard presentation), if presenting.
    pub presenting: Option<usize>,
    /// Followed collaborator, if any.
    pub following: Option<String>,
    /// The active drawing tool (`pointer`, `connector`, `text`, `pen`, `highlighter`, `eraser`).
    pub tool: String,
    /// The pan & zoom window is shown.
    pub pan_zoom: bool,
    /// Shapes line up with their neighbours while they are dragged.
    pub dynamic_grid: bool,
    /// Arrows around a shape add the next one.
    pub auto_connect: bool,
    /// Presenting whole pages, because there are no frames.
    pub presenting_pages: bool,
}

impl Default for View {
    fn default() -> Self {
        View {
            zoom: 1.0,
            grid: false,
            snap: true,
            guides: true,
            rulers: true,
            connection_points: true,
            page_breaks: true,
            glue_to_shapes: true,
            dynamic_layout: false,
            line_jumps: true,
            language: "es".into(),
            presenting: None,
            following: None,
            tool: "pointer".into(),
            pan_zoom: false,
            dynamic_grid: true,
            auto_connect: true,
            presenting_pages: false,
        }
    }
}

/// An AI preview: changes proposed on a branch, shown over the canvas until applied or
/// discarded.
#[derive(Debug, Clone)]
pub struct Branch {
    pub label: String,
    pub base: Document,
    pub ops: Vec<Op>,
    pub preview: Document,
}

/// The editing session.
pub struct Session {
    pub doc: Document,
    pub page: u32,
    pub selection: Vec<ShapeId>,
    pub path: Option<String>,
    pub dirty: bool,
    pub user: String,
    pub view: View,
    /// Every operation applied since the document was opened.
    pub journal: Vec<Op>,
    pub registry: Rc<Registry>,
    pub clipboard: Vec<Shape>,
    /// The page it was copied from.
    pub clipboard_page: Option<u32>,
    pub branch: Option<Branch>,
    /// How far the last commands moved the drawing to make room on the page (for the canvas).
    pub page_shift: (f64, f64),
    /// Commands the assistant may not run.
    pub vetoed: BTreeSet<&'static str>,
    /// Live collaboration, when in a session.
    pub live: Option<Box<live::Live>>,
    /// Format picked up by the format painter.
    pub painter: Option<Vec<(String, Cell)>>,
    /// An assistant request queued by `ai.run`, for the app's assistant to pick up.
    pub ai_request: Option<(String, String)>,
    /// Installed WASM plugins (name → module).
    pub plugins: std::collections::BTreeMap<String, Vec<u8>>,
    /// Plugins that stay installed but don't run.
    pub plugins_off: BTreeSet<String>,
    /// Plugins may run at all.
    pub automation: bool,
    /// What the spelling check looks at.
    pub spell: cmd::spell::SpellRules,
    /// Changes that can be taken back.
    pub undo_limit: usize,
    undo: Vec<Step>,
    redo: Vec<Step>,
    tx_ops: Vec<Op>,
    tx_inverse: Vec<Op>,
    touched_shapes: BTreeSet<(u32, ShapeId)>,
    touched_cells: Vec<(u32, Key)>,
    touched_pages: BTreeSet<u32>,
    recalc: Recalc,
    graph: Option<(u32, usize, Graph)>,
    depth: usize,
}

impl std::fmt::Debug for Session {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Session").field("page", &self.page).field("shapes", &self.doc.shape_count()).finish()
    }
}

impl Default for Session {
    fn default() -> Self {
        Session::new()
    }
}

impl Session {
    /// A session on a new, empty document.
    pub fn new() -> Session {
        Session::with_document(Document::new())
    }

    /// A session on a document (recalculated, connectors routed).
    pub fn with_document(doc: Document) -> Session {
        let page = doc.pages.first().map(|p| p.id).unwrap_or(1);
        let mut s = Session {
            doc,
            page,
            selection: Vec::new(),
            path: None,
            dirty: false,
            user: "yo".into(),
            view: View::default(),
            journal: Vec::new(),
            registry: Rc::new(cmd::registry()),
            clipboard: Vec::new(),
            clipboard_page: None,
            branch: None,
            page_shift: (0.0, 0.0),
            vetoed: cmd::AI_VETOED.iter().copied().collect(),
            live: None,
            painter: None,
            ai_request: None,
            plugins: std::collections::BTreeMap::new(),
            plugins_off: BTreeSet::new(),
            automation: true,
            spell: cmd::spell::SpellRules::default(),
            undo_limit: 500,
            undo: Vec::new(),
            redo: Vec::new(),
            tx_ops: Vec::new(),
            tx_inverse: Vec::new(),
            touched_shapes: BTreeSet::new(),
            touched_cells: Vec::new(),
            touched_pages: BTreeSet::new(),
            recalc: Recalc::new(),
            graph: None,
            depth: 0,
        };
        s.recalc_all();
        s
    }

    /// Recalculates every page and re-routes every connector (after loading).
    pub fn recalc_all(&mut self) {
        let ids: Vec<u32> = self.doc.pages.iter().map(|p| p.id).collect();
        for id in &ids {
            self.recalc.full(&mut self.doc, *id);
        }
        for id in ids {
            let conns: Vec<ShapeId> =
                self.doc.page(id).map(|p| p.shapes.iter().filter(|(_, s)| s.kind.is_one_d()).map(|(k, _)| *k).collect()).unwrap_or_default();
            for c in conns {
                let ops = route::reroute(&self.doc, id, c);
                for op in ops {
                    let _ = visiocraft_collab::apply(&mut self.doc, &op);
                }
            }
            self.recalc.full(&mut self.doc, id);
        }
        self.graph = None;
    }

    /// Runs a command by id. Mutating commands get one undo step; on error or panic the
    /// document is left exactly as it was.
    pub fn run(&mut self, id: &str, params: &Value) -> Result<Value, CmdError> {
        let reg = self.registry.clone();
        let spec = reg.get(id).ok_or_else(|| CmdError::Unknown(id.to_string()))?;
        if let Some(why) = self.why_disabled(id) {
            return Err(CmdError::Disabled(why));
        }
        // Nested runs (a command calling another) share the outer step.
        if self.depth > 0 {
            self.depth += 1;
            let r = spec.call(self, params.clone());
            self.depth -= 1;
            return r;
        }
        let snapshot = (self.doc.clone(), self.page, self.selection.clone(), self.journal.len());
        self.depth = 1;
        self.tx_ops.clear();
        self.tx_inverse.clear();
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let v = spec.call(self, params.clone())?;
            self.finish()?;
            if !self.tx_ops.is_empty() {
                cmd::graphics::auto_size(self)?;
                self.finish()?;
            }
            Ok(v)
        }));
        self.depth = 0;
        let result = match result {
            Ok(r) => r,
            Err(p) => {
                let msg = p.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| p.downcast_ref::<String>().cloned()).unwrap_or_default();
                Err(CmdError::Internal(format!("{id}: {msg}")))
            }
        };
        match result {
            Ok(v) => {
                if !self.tx_ops.is_empty() {
                    let step = Step {
                        label: spec.label.to_string(),
                        ops: std::mem::take(&mut self.tx_ops),
                        inverse: std::mem::take(&mut self.tx_inverse),
                        page: snapshot.1,
                        selection: snapshot.2,
                    };
                    self.undo.push(step);
                    let extra = self.undo.len().saturating_sub(self.undo_limit.max(1));
                    self.undo.drain(..extra);
                    self.redo.clear();
                    self.dirty = true;
                    self.graph = None;
                }
                Ok(v)
            }
            Err(e) => {
                self.doc = snapshot.0;
                self.page = snapshot.1;
                self.selection = snapshot.2;
                self.journal.truncate(snapshot.3);
                self.tx_ops.clear();
                self.tx_inverse.clear();
                self.clear_touched();
                for p in self.doc.pages.iter().map(|p| p.id).collect::<Vec<_>>() {
                    self.recalc.invalidate(p);
                }
                self.graph = None;
                Err(e)
            }
        }
    }

    /// Convenience: run with params given as a JSON string.
    pub fn run_str(&mut self, id: &str, params: &str) -> Result<Value, CmdError> {
        let v: Value =
            if params.trim().is_empty() { Value::Null } else { serde_json::from_str(params).map_err(|e| CmdError::Params(e.to_string()))? };
        self.run(id, &v)
    }

    /// Why a command can't run now, if it can't.
    pub fn why_disabled(&self, id: &str) -> Option<String> {
        let has_sel = !self.selection.is_empty();
        match id {
            "edit.undo" if self.undo.is_empty() => Some("nothing to undo".into()),
            "edit.redo" if self.redo.is_empty() => Some("nothing to redo".into()),
            "edit.copy" | "edit.cut" | "shape.delete" | "arrange.group" if !has_sel => Some("select shapes first".into()),
            "edit.paste" | "edit.pasteSpecial" | "edit.pasteLink" if self.clipboard.is_empty() => Some("the clipboard is empty".into()),
            "plugin.run" if !self.automation => Some("plugins are turned off in the options".into()),
            "ai.apply" | "ai.discard" if self.branch.is_none() => Some("no proposal to apply".into()),
            _ => None,
        }
    }

    /// What the next undo steps would take back, the last one first.
    pub fn undo_labels(&self, most: usize) -> Vec<&str> {
        self.undo.iter().rev().take(most).map(|s| s.label.as_str()).collect()
    }

    /// How many undo steps there are (to merge an assistant turn into one).
    pub fn undo_depth(&self) -> usize {
        self.undo.len()
    }

    /// Merges the undo steps added since `depth` into one labelled step.
    pub fn merge_undo_since(&mut self, depth: usize, label: &str) {
        if self.undo.len() <= depth + 1 {
            let exactly_one = self.undo.len() == depth + 1;
            if let Some(last) = self.undo.last_mut().filter(|_| exactly_one) {
                last.label = label.to_string();
            }
            return;
        }
        let steps: Vec<Step> = self.undo.drain(depth..).collect();
        let first_page = steps.first().map(|s| s.page).unwrap_or(self.page);
        let first_sel = steps.first().map(|s| s.selection.clone()).unwrap_or_default();
        let mut ops = Vec::new();
        let mut inverse = Vec::new();
        for st in steps {
            ops.extend(st.ops);
            let mut inv = st.inverse;
            inv.append(&mut inverse);
            inverse = inv;
        }
        self.undo.push(Step { label: label.to_string(), ops, inverse, page: first_page, selection: first_sel });
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
    pub fn undo_label(&self) -> Option<&str> {
        self.undo.last().map(|s| s.label.as_str())
    }

    /// Applies one operation (the only way commands change the document).
    pub fn apply(&mut self, op: Op) -> Result<(), CmdError> {
        let inv = visiocraft_collab::inverse(&self.doc, &op);
        visiocraft_collab::apply(&mut self.doc, &op)?;
        self.touch(&op);
        let mut inv = inv;
        inv.append(&mut self.tx_inverse);
        self.tx_inverse = inv;
        self.journal.push(op.clone());
        self.tx_ops.push(op);
        Ok(())
    }

    fn touch(&mut self, op: &Op) {
        match op {
            Op::AddShape { page, shape } => {
                self.touched_shapes.insert((*page, shape.id));
            }
            Op::RemoveShape { page, id } | Op::SetText { page, id, .. } | Op::SetGlue { page, id, .. } => {
                self.touched_shapes.insert((*page, *id));
            }
            Op::SetShape { page, shape } => {
                self.touched_shapes.insert((*page, shape.id));
            }
            Op::SetCell { page, id, name, .. } => self.touched_cells.push((*page, (id.0, name.clone()))),
            Op::SetCells { page, id, cells } => {
                for (n, _) in cells {
                    self.touched_cells.push((*page, (id.0, n.clone())));
                }
            }
            Op::Reorder { .. } | Op::SetNextId { .. } => {}
            Op::AddPage { page, .. } => {
                self.touched_pages.insert(page.id);
            }
            Op::RemovePage { .. } => {}
            Op::SetPage { page } => {
                self.touched_pages.insert(page.id);
            }
            Op::SetDoc { .. } => {
                for p in self.doc.pages.iter() {
                    self.touched_pages.insert(p.id);
                }
            }
        }
    }

    fn clear_touched(&mut self) {
        self.touched_shapes.clear();
        self.touched_cells.clear();
        self.touched_pages.clear();
    }

    /// After a command: recalculate, refresh containers, re-route connectors.
    fn finish(&mut self) -> Result<(), CmdError> {
        for _round in 0..3 {
            if self.touched_shapes.is_empty() && self.touched_cells.is_empty() && self.touched_pages.is_empty() {
                break;
            }
            let shapes = std::mem::take(&mut self.touched_shapes);
            let cells = std::mem::take(&mut self.touched_cells);
            let pages = std::mem::take(&mut self.touched_pages);
            let mut by_page: std::collections::BTreeMap<u32, (Vec<Key>, Vec<ShapeId>)> = Default::default();
            for (p, k) in cells {
                by_page.entry(p).or_default().0.push(k);
            }
            for (p, id) in &shapes {
                by_page.entry(*p).or_default().1.push(*id);
            }
            for p in &pages {
                self.recalc.full(&mut self.doc, *p);
            }
            let mut moved: Vec<(u32, ShapeId)> = Vec::new();
            for (p, (keys, ids)) in by_page {
                if !pages.contains(&p) {
                    self.recalc.incremental(&mut self.doc, p, &keys, &ids);
                }
                moved.extend(keys.iter().map(|k| (p, ShapeId(k.0))));
                moved.extend(ids.iter().map(|i| (p, *i)));
            }
            moved.sort();
            moved.dedup();
            // Connectors to re-route: touched connectors and those glued to touched shapes.
            let mut conns: BTreeSet<(u32, ShapeId)> = BTreeSet::new();
            for page in &self.doc.pages {
                let all = pages.contains(&page.id);
                for (id, s) in page.shapes.iter().filter(|(_, s)| s.kind.is_one_d()) {
                    let hit = |g: Option<visiocraft_doc::Glue>| g.is_some_and(|g| moved.contains(&(page.id, g.shape)));
                    if all || moved.contains(&(page.id, *id)) || hit(s.begin_glue) || hit(s.end_glue) {
                        conns.insert((page.id, *id));
                    }
                }
            }
            for (p, c) in conns {
                for op in route::reroute(&self.doc, p, c) {
                    // Rerouting doesn't feed back into itself.
                    let inv = visiocraft_collab::inverse(&self.doc, &op);
                    visiocraft_collab::apply(&mut self.doc, &op)?;
                    let mut inv = inv;
                    inv.append(&mut self.tx_inverse);
                    self.tx_inverse = inv;
                    self.journal.push(op.clone());
                    self.tx_ops.push(op);
                }
                self.recalc.incremental(&mut self.doc, p, &[], &[c]);
            }
        }
        self.clear_touched();
        Ok(())
    }

    /// Recalculates and re-routes what the current command touched (for nested work that needs
    /// final geometry before it returns, e.g. a proposal branch).
    pub fn finish_public(&mut self) -> Result<(), CmdError> {
        self.finish()
    }

    /// Undoes the last step.
    pub fn undo(&mut self) -> Result<(), CmdError> {
        let Some(step) = self.undo.pop() else { return fail("nothing to undo") };
        for op in &step.inverse {
            visiocraft_collab::apply(&mut self.doc, op)?;
            self.touch(op);
            self.journal.push(op.clone());
        }
        self.finish_untracked();
        self.page = if self.doc.page(step.page).is_some() { step.page } else { self.first_page() };
        self.selection = step.selection.clone();
        self.redo.push(step);
        self.dirty = true;
        Ok(())
    }

    /// Redoes the last undone step.
    pub fn redo(&mut self) -> Result<(), CmdError> {
        let Some(step) = self.redo.pop() else { return fail("nothing to redo") };
        for op in &step.ops {
            visiocraft_collab::apply(&mut self.doc, op)?;
            self.touch(op);
            self.journal.push(op.clone());
        }
        self.finish_untracked();
        self.undo.push(step);
        self.dirty = true;
        Ok(())
    }

    /// Recalculates after undo/redo without recording new operations.
    fn finish_untracked(&mut self) {
        let pages: Vec<u32> = self.doc.pages.iter().map(|p| p.id).collect();
        let cells = std::mem::take(&mut self.touched_cells);
        let shapes = std::mem::take(&mut self.touched_shapes);
        let full = std::mem::take(&mut self.touched_pages);
        for p in pages {
            if full.contains(&p) {
                self.recalc.full(&mut self.doc, p);
                continue;
            }
            let keys: Vec<Key> = cells.iter().filter(|(pp, _)| *pp == p).map(|(_, k)| k.clone()).collect();
            let ids: Vec<ShapeId> = shapes.iter().filter(|(pp, _)| *pp == p).map(|(_, i)| *i).collect();
            if !keys.is_empty() || !ids.is_empty() {
                self.recalc.incremental(&mut self.doc, p, &keys, &ids);
            }
        }
        self.graph = None;
    }

    pub fn first_page(&self) -> u32 {
        self.doc.pages.iter().find(|p| !p.background).or(self.doc.pages.first()).map(|p| p.id).unwrap_or(1)
    }

    /// The current page.
    pub fn page(&self) -> Option<&Page> {
        self.doc.page(self.page)
    }

    /// A shape on the current page.
    pub fn shape(&self, id: ShapeId) -> Option<&Shape> {
        self.page().and_then(|p| p.shape(id))
    }

    /// Sets a local cell on the current page.
    pub fn set_cell(&mut self, id: ShapeId, name: &str, cell: Cell) -> Result<(), CmdError> {
        self.apply(Op::SetCell { page: self.page, id, name: name.to_string(), cell: Some(cell) })
    }

    /// Sets several numeric cells, respecting `GUARD()`ed formulas (those are left alone).
    pub fn set_nums(&mut self, id: ShapeId, cells: &[(&str, f64)]) -> Result<(), CmdError> {
        let Some(shape) = self.shape(id) else { return fail(format!("no shape {id}")) };
        let mut list = Vec::new();
        for (name, v) in cells {
            if !v.is_finite() {
                return Err(CmdError::Params(format!("{name} must be a finite number")));
            }
            let guarded = self.doc.cell(shape, name).and_then(|c| c.formula.clone()).is_some_and(|f| visiocraft_cells::is_guarded(&f));
            if !guarded {
                list.push((name.to_string(), Some(Cell::value(*v))));
            }
        }
        if list.is_empty() {
            return Ok(());
        }
        self.apply(Op::SetCells { page: self.page, id, cells: list })
    }

    /// The value of a cell.
    pub fn value(&self, id: ShapeId, name: &str) -> CellValue {
        self.shape(id).map(|s| self.doc.value(s, name)).unwrap_or_default()
    }

    pub fn num(&self, id: ShapeId, name: &str) -> f64 {
        self.value(id, name).num()
    }

    /// The derived graph of the current page (cached until the next change).
    pub fn graph(&mut self) -> &Graph {
        let fresh = self.graph.as_ref().is_some_and(|(p, n, _)| *p == self.page && *n == self.journal.len());
        if !fresh {
            let g = self.page().map(|p| Graph::build(&self.doc, p)).unwrap_or_default();
            self.graph = Some((self.page, self.journal.len(), g));
        }
        match &self.graph {
            Some((_, _, g)) => g,
            None => &EMPTY_GRAPH,
        }
    }

    /// The selection, or every shape when nothing is selected and `all` is set.
    pub fn targets(&self, ids: &Option<Vec<u64>>) -> Vec<ShapeId> {
        match ids {
            Some(v) if !v.is_empty() => v.iter().map(|i| ShapeId(*i)).filter(|i| self.shape(*i).is_some()).collect(),
            _ => self.selection.iter().copied().filter(|i| self.shape(*i).is_some()).collect(),
        }
    }

    /// Clears undo history (after open/new).
    pub fn reset_history(&mut self) {
        self.undo.clear();
        self.redo.clear();
        self.journal.clear();
        self.dirty = false;
        self.branch = None;
        self.graph = None;
    }
}

/// Replays operations onto a document (for applying an assistant's work done on a copy).
pub fn visiocraft_collab_replay(doc: &mut Document, ops: &[Op]) -> Result<(), CmdError> {
    Ok(visiocraft_collab::replay(doc, ops)?)
}

static EMPTY_GRAPH: std::sync::LazyLock<Graph> = std::sync::LazyLock::new(Graph::default);

#[cfg(test)]
mod ribbon_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_advanced;
#[cfg(test)]
mod tests_home;
