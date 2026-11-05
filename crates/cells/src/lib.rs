//! VisioCraft reactive cell engine (L2, ADR-1).
//!
//! Every shape property is a cell holding a constant or a formula. This crate compiles formulas
//! to bytecode ([`parse::compile`]), runs them on a bounded stack machine ([`eval::run`]), keeps a
//! dependency graph per page, and recalculates **incrementally**: a change re-evaluates only the
//! cells that depend on it. Results go to [`Shape::computed`](visiocraft_doc::Shape). A property
//! test pins `incremental == full`.
//!
//! Hostile input is bounded: formula length and nesting ([`parse::MAX_DEPTH`]), instructions per
//! evaluation ([`eval::MAX_STEPS`]), dependency-chain depth ([`MAX_CHAIN`]); cycles evaluate to an
//! error value naming the problem instead of looping.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

pub mod eval;
pub mod parse;

use std::hash::{BuildHasherDefault, Hasher};
use std::rc::Rc;

/// A fast, non-cryptographic hasher for the engine's internal maps (keys are our own ids and
/// cell names, not attacker-chosen in a way that matters for a single-user document).
#[derive(Default, Clone, Copy)]
pub struct Fx(u64);

impl Hasher for Fx {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for chunk in bytes.chunks(8) {
            let mut b = [0u8; 8];
            for (d, s) in b.iter_mut().zip(chunk) {
                *d = *s;
            }
            self.write_u64(u64::from_le_bytes(b));
        }
    }
    fn write_u64(&mut self, v: u64) {
        self.0 = (self.0.rotate_left(5) ^ v).wrapping_mul(0x51_7c_c1_b7_27_22_0a_95);
    }
    fn write_u8(&mut self, v: u8) {
        self.write_u64(u64::from(v));
    }
    fn write_usize(&mut self, v: usize) {
        self.write_u64(v as u64);
    }
}

type HashMap<K, V> = std::collections::HashMap<K, V, BuildHasherDefault<Fx>>;
type HashSet<K> = std::collections::HashSet<K, BuildHasherDefault<Fx>>;

use visiocraft_doc::{CellValue, Document, Page, Shape, ShapeId};

pub use parse::{Program, Ref, Sheet, compile};

/// Longest dependency chain evaluated recursively.
pub const MAX_CHAIN: usize = 400;

/// Formula errors.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum FormulaError {
    #[error("syntax error: {0}")]
    Syntax(String),
    #[error("unknown function {0}")]
    UnknownFunction(String),
    #[error("wrong number of arguments for {0}")]
    Arity(String),
    #[error("formula too complex")]
    TooComplex,
}

/// A cell key: shape id (0 = the page sheet) and cell name.
pub type Key = (u64, String);

/// Page-sheet cells (`ThePage!…`).
fn page_cell(page: &Page, name: &str) -> CellValue {
    match name {
        "PageWidth" => CellValue::Num(page.width),
        "PageHeight" => CellValue::Num(page.height),
        "PageScale" => CellValue::Num(page.scale.page),
        "DrawingScale" => CellValue::Num(page.scale.drawing),
        _ => CellValue::Error(format!("no page cell {name}")),
    }
}

/// Whether a stored formula is `GUARD(…)`-protected.
pub fn is_guarded(formula: &str) -> bool {
    compile(formula).map(|p| p.guarded).unwrap_or(false)
}

/// Evaluates a one-off formula for a shape (no caching, no dependency tracking).
pub fn evaluate(doc: &Document, page: &Page, shape: &Shape, formula: &str) -> Result<CellValue, FormulaError> {
    let prog = Rc::new(compile(formula)?);
    let mut r = Recalc::default();
    let mut ev = Evaluator::new(doc, page, &mut r.programs, HashSet::default());
    Ok(ev.run_program(shape.id.0, &prog))
}

/// The per-page dependency index.
#[derive(Default, Debug, Clone)]
struct DepIndex {
    /// cell → formula cells that read it.
    rev: HashMap<u64, HashMap<String, HashSet<Key>>>,
    /// formula cell → cells it reads.
    fwd: HashMap<Key, Vec<Key>>,
}

impl DepIndex {
    fn set_deps(&mut self, k: &Key, deps: Vec<Key>) {
        if let Some(old) = self.fwd.remove(k) {
            for d in old {
                if let Some(m) = self.rev.get_mut(&d.0)
                    && let Some(s) = m.get_mut(&d.1)
                {
                    s.remove(k);
                }
            }
        }
        for d in &deps {
            self.rev.entry(d.0).or_default().entry(d.1.clone()).or_default().insert(k.clone());
        }
        self.fwd.insert(k.clone(), deps);
    }
}

/// Statistics from a recalculation.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Stats {
    pub evaluated: usize,
    pub errors: usize,
}

/// The recalculation engine: a compiled-program cache and a dependency index per page.
#[derive(Default)]
pub struct Recalc {
    programs: HashMap<String, Result<Rc<Program>, FormulaError>>,
    index: HashMap<u32, DepIndex>,
}

impl std::fmt::Debug for Recalc {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Recalc").field("programs", &self.programs.len()).field("pages", &self.index.len()).finish()
    }
}

impl Clone for Recalc {
    fn clone(&self) -> Self {
        Recalc { programs: self.programs.clone(), index: self.index.clone() }
    }
}

/// The formula a shape's cell evaluates (local, master, style or default), if any.
fn formula_of(doc: &Document, shape: &Shape, name: &str) -> Option<String> {
    let c = doc.cell(shape, name)?;
    if c.unsupported {
        return None;
    }
    c.formula.clone()
}

/// Every formula cell of a shape: local, then inherited (master, style, defaults) unless
/// overridden — without building the full name list.
fn formula_cells(doc: &Document, shape: &Shape) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let push = |name: &String, c: &visiocraft_doc::Cell, out: &mut Vec<String>| {
        if c.formula.is_some() && !c.unsupported && !out.contains(name) {
            out.push(name.clone());
        }
    };
    for (n, c) in shape.cells.iter() {
        push(n, c, &mut out);
    }
    let master = shape.master.as_ref().and_then(|m| doc.masters.get(m));
    if let Some(m) = master {
        for (n, c) in m.shape.cells.iter() {
            if !shape.cells.contains_key(n) {
                push(n, c, &mut out);
            }
        }
    }
    let style = shape.style.as_ref().and_then(|s| doc.styles.get(s));
    if let Some(st) = style {
        for (n, c) in st.cells.iter() {
            if !shape.cells.contains_key(n) && master.is_none_or(|m| !m.shape.cells.contains_key(n)) {
                push(n, c, &mut out);
            }
        }
    }
    // Default formulas (the local pin at the centre) are implicit: `Document::value` computes
    // them, and `Evaluator::value` records their dependency on Width/Height.
    out
}

struct Evaluator<'a> {
    doc: &'a Document,
    page: &'a Page,
    programs: &'a mut HashMap<String, Result<Rc<Program>, FormulaError>>,
    affected: HashSet<Key>,
    results: HashMap<Key, CellValue>,
    visiting: HashSet<Key>,
    deps: HashMap<Key, Vec<Key>>,
    current: Vec<Key>,
    names: Option<HashMap<String, u64>>,
    owner: u64,
}

impl<'a> Evaluator<'a> {
    fn new(doc: &'a Document, page: &'a Page, programs: &'a mut HashMap<String, Result<Rc<Program>, FormulaError>>, affected: HashSet<Key>) -> Self {
        Evaluator {
            doc,
            page,
            programs,
            affected,
            results: HashMap::default(),
            visiting: HashSet::default(),
            deps: HashMap::default(),
            current: Vec::new(),
            names: None,
            owner: 0,
        }
    }

    fn program(&mut self, f: &str) -> Result<Rc<Program>, FormulaError> {
        if let Some(p) = self.programs.get(f) {
            return p.clone();
        }
        let p = compile(f).map(Rc::new);
        if self.programs.len() > 100_000 {
            self.programs.clear();
        }
        self.programs.insert(f.to_string(), p.clone());
        p
    }

    fn resolve_name(&mut self, name: &str) -> Option<u64> {
        if self.names.is_none() {
            let mut m = HashMap::default();
            for (id, s) in self.page.shapes.iter() {
                if !s.name.is_empty() {
                    m.insert(s.name.to_ascii_lowercase(), id.0);
                }
            }
            self.names = Some(m);
        }
        self.names.as_ref().and_then(|m| m.get(&name.to_ascii_lowercase()).copied())
    }

    fn run_program(&mut self, owner: u64, p: &Program) -> CellValue {
        let prev = self.owner;
        self.owner = owner;
        let v = eval::run(p, self);
        self.owner = prev;
        v
    }

    /// The value of a cell, evaluating it first when it is an affected formula cell.
    fn value(&mut self, key: &Key) -> CellValue {
        if let Some(cur) = self.current.last().cloned() {
            self.deps.entry(cur).or_default().push(key.clone());
        }
        if key.0 == 0 {
            return page_cell(self.page, &key.1);
        }
        if let Some(v) = self.results.get(key) {
            return v.clone();
        }
        let Some(shape) = self.page.shape(ShapeId(key.0)) else { return CellValue::Error(format!("no shape {}", key.0)) };
        if let Some(base) = visiocraft_doc::implicit_source(self.doc, shape, &key.1) {
            let k = (key.0, base.to_string());
            let size = self.value(&k).num();
            return CellValue::Num(size * 0.5);
        }
        if self.affected.contains(key)
            && let Some(f) = formula_of(self.doc, shape, &key.1)
        {
            return self.eval_formula(key, &f);
        }
        self.doc.value(shape, &key.1)
    }

    fn eval_formula(&mut self, key: &Key, f: &str) -> CellValue {
        if self.visiting.contains(key) {
            return CellValue::Error(format!("circular reference in {}", key.1));
        }
        if self.current.len() >= MAX_CHAIN {
            return CellValue::Error("dependency chain too deep".into());
        }
        let v = match self.program(f) {
            Ok(p) => {
                self.visiting.insert(key.clone());
                self.current.push(key.clone());
                self.deps.insert(key.clone(), Vec::new());
                let v = self.run_program(key.0, &p);
                self.current.pop();
                self.visiting.remove(key);
                v
            }
            Err(e) => {
                self.deps.insert(key.clone(), Vec::new());
                CellValue::Error(e.to_string())
            }
        };
        self.results.insert(key.clone(), v.clone());
        v
    }
}

impl eval::Env for Evaluator<'_> {
    fn get(&mut self, r: &Ref) -> CellValue {
        let id = match &r.sheet {
            Sheet::This => self.owner,
            Sheet::Id(n) => *n,
            Sheet::Page => 0,
            Sheet::Name(n) => match self.resolve_name(n) {
                Some(id) => id,
                None => return CellValue::Error(format!("no shape named {n}")),
            },
        };
        self.value(&(id, r.cell.clone()))
    }
    fn theme(&self, key: &str) -> CellValue {
        let t = &self.doc.theme;
        match key.to_ascii_lowercase().as_str() {
            "fill" | "fillcolor" => CellValue::Str(t.fill.clone()),
            "line" | "linecolor" => CellValue::Str(t.line.clone()),
            "text" | "textcolor" => CellValue::Str(t.text.clone()),
            "font" => CellValue::Str(t.font.clone()),
            k => k
                .strip_prefix("accent")
                .and_then(|n| n.parse::<usize>().ok())
                .and_then(|n| t.accent.get(n.saturating_sub(1)).cloned())
                .map(CellValue::Str)
                .unwrap_or(CellValue::Num(0.0)),
        }
    }
}

impl Recalc {
    pub fn new() -> Recalc {
        Recalc::default()
    }

    /// Forgets a page's index (the next recalculation of it is full).
    pub fn invalidate(&mut self, page: u32) {
        self.index.remove(&page);
    }

    /// Recalculates every formula cell of a page.
    pub fn full(&mut self, doc: &mut Document, page_id: u32) -> Stats {
        let Some(page) = doc.page(page_id) else { return Stats::default() };
        let mut affected = HashSet::default();
        for (id, s) in page.shapes.iter() {
            for n in formula_cells(doc, s) {
                affected.insert((id.0, n));
            }
        }
        let mut index = DepIndex::default();
        let (results, deps) = self.evaluate(doc, page_id, affected);
        for (k, d) in deps {
            index.set_deps(&k, d);
        }
        let stats = write(doc, page_id, results, true);
        self.index.insert(page_id, index);
        stats
    }

    /// Recalculates after `changed` cells and `shapes` (new or with changed formulas) changed:
    /// only the cells depending on them are re-evaluated.
    pub fn incremental(&mut self, doc: &mut Document, page_id: u32, changed: &[Key], shapes: &[ShapeId]) -> Stats {
        if !self.index.contains_key(&page_id) {
            return self.full(doc, page_id);
        }
        let Some(page) = doc.page(page_id) else { return Stats::default() };
        let mut seeds: Vec<Key> = changed.to_vec();
        for id in shapes {
            if let Some(s) = page.shape(*id) {
                for n in formula_cells(doc, s) {
                    seeds.push((id.0, n));
                }
            }
            if let Some(m) = self.index.get(&page_id).and_then(|ix| ix.rev.get(&id.0)) {
                for set in m.values() {
                    seeds.extend(set.iter().cloned());
                }
            }
        }
        // Transitive dependents.
        let mut affected: HashSet<Key> = HashSet::default();
        let mut stack = seeds;
        let index = self.index.get(&page_id);
        while let Some(k) = stack.pop() {
            if let Some(s) = page.shape(ShapeId(k.0))
                && formula_of(doc, s, &k.1).is_some()
            {
                affected.insert(k.clone());
            }
            if let Some(deps) = index.and_then(|ix| ix.rev.get(&k.0)).and_then(|m| m.get(&k.1)) {
                for d in deps {
                    if !affected.contains(d) {
                        stack.push(d.clone());
                    }
                }
            }
        }
        let (results, deps) = self.evaluate(doc, page_id, affected);
        if let Some(ix) = self.index.get_mut(&page_id) {
            for (k, d) in deps {
                ix.set_deps(&k, d);
            }
        }
        write(doc, page_id, results, false)
    }

    fn evaluate(&mut self, doc: &Document, page_id: u32, affected: HashSet<Key>) -> (HashMap<Key, CellValue>, HashMap<Key, Vec<Key>>) {
        let Some(page) = doc.page(page_id) else { return Default::default() };
        let mut keys: Vec<Key> = affected.iter().cloned().collect();
        keys.sort();
        let mut ev = Evaluator::new(doc, page, &mut self.programs, affected);
        for k in keys {
            if !ev.results.contains_key(&k) {
                let _ = ev.value(&k);
            }
        }
        (ev.results, ev.deps)
    }
}

fn write(doc: &mut Document, page_id: u32, results: HashMap<Key, CellValue>, clear: bool) -> Stats {
    let mut stats = Stats::default();
    let Some(page) = doc.page_mut(page_id) else { return stats };
    let mut by_shape: HashMap<u64, Vec<(String, CellValue)>> = HashMap::default();
    for ((id, name), v) in results {
        stats.evaluated += 1;
        if v.is_error() {
            stats.errors += 1;
        }
        by_shape.entry(id).or_default().push((name, v));
    }
    if clear {
        let ids: Vec<ShapeId> =
            page.shapes.iter().filter(|(id, s)| !s.computed.is_empty() && !by_shape.contains_key(&id.0)).map(|(id, _)| *id).collect();
        for id in ids {
            if let Some(s) = page.shape_mut(id) {
                s.computed.clear();
            }
        }
    }
    for (id, list) in by_shape {
        if let Some(s) = page.shape_mut(ShapeId(id)) {
            if clear {
                s.computed = list.into_iter().collect();
            } else {
                for (n, v) in list {
                    s.computed.insert(n, v);
                }
            }
        }
    }
    stats
}

#[cfg(test)]
mod tests;
