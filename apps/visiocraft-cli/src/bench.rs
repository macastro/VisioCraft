//! Performance budgets (§1.2) and the graph-layout quality bench.

use std::time::Instant;

use serde_json::json;
use visiocraft_autolayout::{Algo, LEdge, LNode, Options, Point, Port, Rect, RouteStyle, Side, layout, metrics, route};
use visiocraft_cells::Recalc;
use visiocraft_doc::{Document, Shape, ShapeId, ShapeKind, names};
use visiocraft_engine::Session;

struct Budget {
    name: &'static str,
    ms: f64,
    limit: f64,
}

fn report(b: &[Budget]) -> Result<(), String> {
    let mut failed = Vec::new();
    for x in b {
        let ok = x.ms <= x.limit;
        println!("{:<44} {:>9.1} ms  (budget {:>7.0} ms) {}", x.name, x.ms, x.limit, if ok { "ok" } else { "OVER" });
        if !ok {
            failed.push(x.name);
        }
    }
    if failed.is_empty() { Ok(()) } else { Err(format!("over budget: {}", failed.join(", "))) }
}

fn time<T>(f: impl FnOnce() -> T) -> (T, f64) {
    let t = Instant::now();
    let v = f();
    (v, t.elapsed().as_secs_f64() * 1000.0)
}

/// A page with `n` sticky notes (the whiteboard cell profile).
pub fn board(n: usize) -> Document {
    let mut d = Document::new();
    let cols = (n as f64).sqrt().ceil() as usize;
    for i in 0..n {
        let mut s = Shape::new(ShapeId(i as u64 + 1), ShapeKind::Sticky);
        s.master = Some("board.sticky".into());
        s.set(names::PIN_X, (i % cols) as f64 * 2.0);
        s.set(names::PIN_Y, (i / cols) as f64 * 2.0);
        s.text = Some(format!("Nota {i}"));
        d.pages[0].add(s);
    }
    d.next_id = n as u64 + 1;
    d
}

/// Resident memory (Linux), in MB.
fn rss_mb() -> Option<f64> {
    let statm = std::fs::read_to_string("/proc/self/statm").ok()?;
    let pages: f64 = statm.split_whitespace().nth(1)?.parse().ok()?;
    Some(pages * 4096.0 / 1_048_576.0)
}

pub fn run(fast: bool) -> Result<(), String> {
    let n = if fast { 10_000 } else { 100_000 };
    let mut out = Vec::new();
    // Cells: full recalc of n notes, then one change.
    let (mut d, build) = time(|| board(n));
    eprintln!("(building the {n}-note board took {build:.0} ms)");
    let mut r = Recalc::new();
    let (_, full) = time(|| r.full(&mut d, 1));
    out.push(Budget {
        name: if fast { "recalc 10k notes (full)" } else { "recalc 100k notes (full)" },
        ms: full,
        limit: if fast { 200.0 } else { 1000.0 },
    });
    if let Some(mb) = rss_mb() {
        println!("{:<44} {:>9.0} MB  (budget {:>7.0} MB) {}", "memory with the board loaded", mb, 300.0, if mb <= 300.0 { "ok" } else { "OVER" });
        if mb > 300.0 {
            return Err("memory over budget".into());
        }
    }
    if let Some(s) = d.pages[0].shape_mut(ShapeId(7)) {
        s.set(names::WIDTH, 3.0);
    }
    let (_, one) = time(|| r.incremental(&mut d, 1, &[(7, names::WIDTH.into())], &[]));
    out.push(Budget { name: "recalc one change (incremental)", ms: one, limit: 1.0 });
    // Routing 1000 connectors on a grid of shapes.
    let rects: Vec<Rect> = (0..400).map(|i| Rect::from_center_size(Point::new((i % 20) as f64 * 2.0, (i / 20) as f64 * 2.0), (1.0, 0.6))).collect();
    let routes = if fast { 200 } else { 1000 };
    let (_, ms) = time(|| {
        for i in 0..routes {
            let a = rects[i % 400];
            let b = rects[(i * 7 + 21) % 400];
            let _ = route(
                Port { point: Point::new(a.x1, a.center().y), side: Side::Right },
                Port { point: Point::new(b.x0, b.center().y), side: Side::Left },
                &rects,
                RouteStyle::Orthogonal,
            );
        }
    });
    out.push(Budget { name: if fast { "route 200 connectors" } else { "route 1000 connectors" }, ms, limit: if fast { 400.0 } else { 2000.0 } });
    // Layout of a 500-node layered graph.
    let nodes: Vec<LNode> = (1..=500).map(|id| LNode { id, w: 1.0, h: 0.6 }).collect();
    let edges: Vec<LEdge> = (2..=500u64).map(|i| LEdge { from: i / 2, to: i }).collect();
    let (_, ms) = time(|| layout(&nodes, &edges, Algo::Layered, &Options::default()));
    out.push(Budget { name: "layered layout 500 nodes", ms, limit: 3000.0 });
    // Engine: 300 commands.
    let (_, ms) = time(|| {
        let mut s = Session::new();
        let mut prev = 0;
        for i in 0..150 {
            let id = s
                .run("shape.add", &json!({"master": "flow.process", "x": (i % 10) as f64 * 1.5, "y": (i / 10) as f64 * 1.2}))
                .ok()
                .and_then(|v| v["id"].as_u64())
                .unwrap_or(0);
            if prev != 0 {
                let _ = s.run("connector.add", &json!({"from": prev, "to": id}));
            }
            prev = id;
        }
    });
    out.push(Budget { name: "engine: 300 commands", ms, limit: 20000.0 });
    report(&out)
}

/// Layout quality on a fixed bench of graphs (crossings, overlaps).
pub fn graph_bench() -> Result<(), String> {
    let mut graphs: Vec<(&str, Vec<LNode>, Vec<LEdge>)> = Vec::new();
    let n = |k: u64| (1..=k).map(|id| LNode { id, w: 1.0, h: 0.6 }).collect::<Vec<_>>();
    graphs.push(("chain-20", n(20), (1..20).map(|i| LEdge { from: i, to: i + 1 }).collect()));
    graphs.push(("binary-tree-63", n(63), (2..=63u64).map(|i| LEdge { from: i / 2, to: i }).collect()));
    graphs.push((
        "diamonds",
        n(13),
        vec![(1, 2), (1, 3), (2, 4), (3, 4), (4, 5), (4, 6), (5, 7), (6, 7), (7, 8), (8, 9), (8, 10), (9, 11), (10, 11), (11, 12), (12, 13)]
            .into_iter()
            .map(|(a, b)| LEdge { from: a, to: b })
            .collect(),
    ));
    graphs.push(("bipartite-perm", n(12), (1..=6u64).map(|i| LEdge { from: i, to: 13 - i }).collect()));
    graphs.push((
        "loop-back",
        n(8),
        vec![(1, 2), (2, 3), (3, 4), (4, 2), (4, 5), (5, 6), (6, 7), (7, 8), (8, 5)].into_iter().map(|(a, b)| LEdge { from: a, to: b }).collect(),
    ));
    println!("{:<18} {:>10} {:>10} {:>9}", "graph", "crossings", "overlaps", "length");
    let mut bad = Vec::new();
    for (name, nodes, edges) in &graphs {
        let pos = layout(nodes, edges, Algo::Layered, &Options::default());
        let m = metrics(nodes, edges, &pos);
        println!("{name:<18} {:>10} {:>10} {:>9.1}", m.crossings, m.overlaps, m.total_length);
        // These graphs are planar in layered form: any crossing or overlap is a regression.
        if m.overlaps > 0 || (m.crossings > 0 && *name != "loop-back") {
            bad.push(*name);
        }
    }
    if bad.is_empty() { Ok(()) } else { Err(format!("layout regressions: {}", bad.join(", "))) }
}
