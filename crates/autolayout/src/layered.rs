//! Layered (Sugiyama-style) layout.

use std::collections::{HashMap, HashSet};

use crate::{Direction, LEdge, LNode, Options, Point};

/// Removes cycles by reversing DFS back edges; returns the acyclic edge list (u, v).
fn acyclic(n: usize, adj: &[Vec<usize>]) -> Vec<(usize, usize)> {
    let mut state = vec![0u8; n];
    let mut out = Vec::new();
    for start in 0..n {
        if state.get(start) != Some(&0) {
            continue;
        }
        let mut stack: Vec<(usize, usize)> = vec![(start, 0)];
        if let Some(s) = state.get_mut(start) {
            *s = 1;
        }
        while let Some(&mut (u, ref mut i)) = stack.last_mut() {
            let next = adj.get(u).and_then(|a| a.get(*i)).copied();
            *i += 1;
            match next {
                Some(v) => match state.get(v).copied() {
                    Some(0) => {
                        out.push((u, v));
                        if let Some(s) = state.get_mut(v) {
                            *s = 1;
                        }
                        stack.push((v, 0));
                    }
                    Some(1) => out.push((v, u)), // back edge: reversed
                    _ => out.push((u, v)),
                },
                None => {
                    if let Some(s) = state.get_mut(u) {
                        *s = 2;
                    }
                    stack.pop();
                }
            }
        }
    }
    out
}

/// Longest-path layer of every node of the DAG.
fn layering(n: usize, dag: &[(usize, usize)]) -> Vec<usize> {
    let mut indeg = vec![0usize; n];
    let mut out: Vec<Vec<usize>> = vec![Vec::new(); n];
    for &(u, v) in dag {
        if let Some(d) = indeg.get_mut(v) {
            *d += 1;
        }
        if let Some(o) = out.get_mut(u) {
            o.push(v);
        }
    }
    let mut layer = vec![0usize; n];
    let mut queue: Vec<usize> = (0..n).filter(|i| indeg.get(*i) == Some(&0)).collect();
    let mut qi = 0;
    while let Some(&u) = queue.get(qi) {
        qi += 1;
        let lu = layer.get(u).copied().unwrap_or(0);
        for &v in out.get(u).map(Vec::as_slice).unwrap_or(&[]) {
            if let Some(lv) = layer.get_mut(v) {
                *lv = (*lv).max(lu + 1);
            }
            if let Some(d) = indeg.get_mut(v) {
                *d = d.saturating_sub(1);
                if *d == 0 {
                    queue.push(v);
                }
            }
        }
    }
    layer
}

/// The layered virtual graph: real nodes first, then dummy nodes on long edges.
struct Virtual {
    layer: Vec<usize>,
    layers: Vec<Vec<usize>>,
    ups: Vec<Vec<usize>>,
    downs: Vec<Vec<usize>>,
}

fn virtual_graph(layer: &[usize], dag: &[(usize, usize)]) -> Virtual {
    let mut vlayer = layer.to_vec();
    let mut vedges: Vec<(usize, usize)> = Vec::new();
    for &(u, v) in dag {
        let (lu, lv) = (vlayer.get(u).copied().unwrap_or(0), vlayer.get(v).copied().unwrap_or(0));
        let mut prev = u;
        for l in lu + 1..lv {
            let d = vlayer.len();
            vlayer.push(l);
            vedges.push((prev, d));
            prev = d;
        }
        vedges.push((prev, v));
    }
    let vn = vlayer.len();
    let layers_n = vlayer.iter().copied().max().unwrap_or(0) + 1;
    let mut layers: Vec<Vec<usize>> = vec![Vec::new(); layers_n];
    for (i, l) in vlayer.iter().enumerate() {
        if let Some(ly) = layers.get_mut(*l) {
            ly.push(i);
        }
    }
    let mut ups: Vec<Vec<usize>> = vec![Vec::new(); vn];
    let mut downs: Vec<Vec<usize>> = vec![Vec::new(); vn];
    for &(u, v) in &vedges {
        if let Some(d) = downs.get_mut(u) {
            d.push(v);
        }
        if let Some(up) = ups.get_mut(v) {
            up.push(u);
        }
    }
    Virtual { layer: vlayer, layers, ups, downs }
}

fn positions(layers: &[Vec<usize>], vn: usize) -> Vec<f64> {
    let mut pos = vec![0.0f64; vn];
    for ly in layers {
        for (i, v) in ly.iter().enumerate() {
            if let Some(p) = pos.get_mut(*v) {
                *p = i as f64;
            }
        }
    }
    pos
}

fn crossings(layers: &[Vec<usize>], downs: &[Vec<usize>], pos: &[f64]) -> usize {
    let mut c = 0;
    for ly in layers {
        let es: Vec<(f64, f64)> = ly
            .iter()
            .flat_map(|u| downs.get(*u).into_iter().flatten().map(move |v| (*u, *v)))
            .map(|(u, v)| (pos.get(u).copied().unwrap_or(0.0), pos.get(v).copied().unwrap_or(0.0)))
            .collect();
        for (i, a) in es.iter().enumerate() {
            for b in es.iter().skip(i + 1) {
                if (a.0 - b.0) * (a.1 - b.1) < 0.0 {
                    c += 1;
                }
            }
        }
    }
    c
}

/// Barycentre sweeps, keeping the ordering with the fewest crossings.
fn reduce_crossings(g: &Virtual) -> Vec<Vec<usize>> {
    let vn = g.layer.len();
    let layers_n = g.layers.len();
    let mut layers = g.layers.clone();
    let mut pos = positions(&layers, vn);
    let mut best = layers.clone();
    let mut best_c = crossings(&layers, &g.downs, &pos);
    for iter in 0..24 {
        if best_c == 0 {
            break;
        }
        let down = iter % 2 == 0;
        let order: Vec<usize> = if down { (1..layers_n).collect() } else { (0..layers_n.saturating_sub(1)).rev().collect() };
        let nb = if down { &g.ups } else { &g.downs };
        for l in order {
            let Some(ly) = layers.get(l) else { continue };
            let mut keyed: Vec<(f64, usize)> = ly
                .iter()
                .map(|v| {
                    let ns = nb.get(*v).map(Vec::as_slice).unwrap_or(&[]);
                    let own = pos.get(*v).copied().unwrap_or(0.0);
                    let k = if ns.is_empty() { own } else { ns.iter().map(|u| pos.get(*u).copied().unwrap_or(0.0)).sum::<f64>() / ns.len() as f64 };
                    (k, *v)
                })
                .collect();
            keyed.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
            if let Some(slot) = layers.get_mut(l) {
                *slot = keyed.into_iter().map(|(_, v)| v).collect();
            }
            pos = positions(&layers, vn);
        }
        let c = crossings(&layers, &g.downs, &pos);
        if c < best_c {
            best_c = c;
            best = layers.clone();
        }
    }
    best
}

fn median(mut ns: Vec<f64>) -> Option<f64> {
    if ns.is_empty() {
        return None;
    }
    ns.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let m = ns.len() / 2;
    if ns.len() % 2 == 1 { ns.get(m).copied() } else { Some((ns.get(m - 1).copied().unwrap_or(0.0) + ns.get(m).copied().unwrap_or(0.0)) / 2.0) }
}

/// Breadth coordinates: packed, then pulled towards neighbour medians keeping order and gaps.
fn breadth_coords(g: &Virtual, layers: &[Vec<usize>], breadth: &dyn Fn(usize) -> f64, gap: f64) -> Vec<f64> {
    let mut x = vec![0.0f64; g.layer.len()];
    for ly in layers {
        let mut cur = 0.0;
        for v in ly {
            let b = breadth(*v);
            if let Some(xv) = x.get_mut(*v) {
                *xv = cur + b / 2.0;
            }
            cur += b + gap;
        }
    }
    let layers_n = layers.len();
    for iter in 0..8 {
        let down = iter % 2 == 0;
        let order: Vec<usize> = if down { (1..layers_n).collect() } else { (0..layers_n.saturating_sub(1)).rev().collect() };
        let nb = if down { &g.ups } else { &g.downs };
        for l in order {
            let Some(ly) = layers.get(l) else { continue };
            let want: Vec<f64> = ly
                .iter()
                .map(|v| {
                    median(nb.get(*v).into_iter().flatten().map(|u| x.get(*u).copied().unwrap_or(0.0)).collect())
                        .unwrap_or_else(|| x.get(*v).copied().unwrap_or(0.0))
                })
                .collect();
            let mut placed: Vec<f64> = Vec::with_capacity(ly.len());
            let mut right = f64::NEG_INFINITY;
            for (i, v) in ly.iter().enumerate() {
                let b = breadth(*v);
                let c = want.get(i).copied().unwrap_or(0.0).max(right + gap + b / 2.0);
                placed.push(c);
                right = c + b / 2.0;
            }
            // A uniform shift keeps the gaps: centre the layer on what it wanted.
            let err: f64 = placed.iter().zip(&want).map(|(p, w)| p - w).sum::<f64>() / placed.len().max(1) as f64;
            let shift = err.max(0.0);
            for (i, v) in ly.iter().enumerate() {
                if let Some(xv) = x.get_mut(*v) {
                    *xv = placed.get(i).copied().unwrap_or(0.0) - shift;
                }
            }
        }
    }
    x
}

pub fn layout(nodes: &[LNode], edges: &[LEdge], opts: &Options) -> HashMap<u64, Point> {
    let n = nodes.len();
    let index: HashMap<u64, usize> = nodes.iter().enumerate().map(|(i, nd)| (nd.id, i)).collect();
    let mut adj = vec![Vec::new(); n];
    let mut seen = HashSet::new();
    for e in edges {
        if let (Some(&a), Some(&b)) = (index.get(&e.from), index.get(&e.to))
            && seen.insert((a, b))
            && let Some(l) = adj.get_mut(a)
        {
            l.push(b);
        }
    }
    let dag = acyclic(n, &adj);
    let layer = layering(n, &dag);
    let g = virtual_graph(&layer, &dag);
    let layers = reduce_crossings(&g);
    let horizontal = opts.direction.horizontal();
    let breadth = |v: usize| -> f64 { nodes.get(v).map(|nd| if horizontal { nd.h } else { nd.w }).unwrap_or(0.0) };
    let depth = |v: usize| -> f64 { nodes.get(v).map(|nd| if horizontal { nd.w } else { nd.h }).unwrap_or(0.0) };
    let x = breadth_coords(&g, &layers, &breadth, opts.node_gap);
    let min_x = (0..n).map(|v| x.get(v).copied().unwrap_or(0.0) - breadth(v) / 2.0).fold(f64::INFINITY, f64::min);
    let min_x = if min_x.is_finite() { min_x } else { 0.0 };
    let mut layer_off = Vec::with_capacity(layers.len());
    let mut cur = 0.0;
    for ly in &layers {
        let d = ly.iter().filter(|v| **v < n).map(|v| depth(*v)).fold(0.0, f64::max).max(0.2);
        layer_off.push(cur + d / 2.0);
        cur += d + opts.layer_gap;
    }
    let total_depth = cur - opts.layer_gap;
    let o = opts.origin;
    nodes
        .iter()
        .enumerate()
        .map(|(i, nd)| {
            let b = x.get(i).copied().unwrap_or(0.0) - min_x;
            let d = layer_off.get(layer.get(i).copied().unwrap_or(0)).copied().unwrap_or(0.0);
            let p = match opts.direction {
                Direction::TopDown => Point::new(o.x + b, o.y - d),
                Direction::BottomUp => Point::new(o.x + b, o.y - total_depth + d),
                Direction::LeftRight => Point::new(o.x + d, o.y - b),
                Direction::RightLeft => Point::new(o.x + total_depth - d, o.y - b),
            };
            (nd.id, p)
        })
        .collect()
}
