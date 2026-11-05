//! Tree, compact tree, radial, circular, force-directed and mind-map layouts.

use std::collections::{HashMap, HashSet, VecDeque};

use crate::{Direction, LEdge, LNode, Options, Point};

/// A spanning forest: roots and children (BFS from nodes without incoming edges, then from any
/// node not yet reached).
struct Forest {
    roots: Vec<usize>,
    children: Vec<Vec<usize>>,
}

fn forest(nodes: &[LNode], edges: &[LEdge]) -> Forest {
    let n = nodes.len();
    let index: HashMap<u64, usize> = nodes.iter().enumerate().map(|(i, nd)| (nd.id, i)).collect();
    let mut out = vec![Vec::new(); n];
    let mut indeg = vec![0usize; n];
    for e in edges {
        if let (Some(&a), Some(&b)) = (index.get(&e.from), index.get(&e.to)) {
            if let Some(o) = out.get_mut(a) {
                o.push(b);
            }
            if let Some(d) = indeg.get_mut(b) {
                *d += 1;
            }
        }
    }
    let mut seen = vec![false; n];
    let mut children = vec![Vec::new(); n];
    let mut roots = Vec::new();
    let starts: Vec<usize> = (0..n).filter(|i| indeg.get(*i) == Some(&0)).chain(0..n).collect();
    for s in starts {
        if seen.get(s) != Some(&false) {
            continue;
        }
        roots.push(s);
        if let Some(x) = seen.get_mut(s) {
            *x = true;
        }
        let mut q = VecDeque::from([s]);
        while let Some(u) = q.pop_front() {
            for &v in out.get(u).map(Vec::as_slice).unwrap_or(&[]) {
                if seen.get(v) == Some(&false) {
                    if let Some(x) = seen.get_mut(v) {
                        *x = true;
                    }
                    if let Some(c) = children.get_mut(u) {
                        c.push(v);
                    }
                    q.push_back(v);
                }
            }
        }
    }
    Forest { roots, children }
}

/// Post-order of a subtree (iterative).
fn post_order(root: usize, children: &[Vec<usize>]) -> Vec<usize> {
    let mut out = Vec::new();
    let mut stack = vec![(root, false)];
    while let Some((u, done)) = stack.pop() {
        if done {
            out.push(u);
        } else {
            stack.push((u, true));
            for c in children.get(u).into_iter().flatten().rev() {
                stack.push((*c, false));
            }
        }
    }
    out
}

fn depth_of(root: usize, children: &[Vec<usize>], depth: &mut [usize]) {
    let mut q = VecDeque::from([root]);
    while let Some(u) = q.pop_front() {
        let d = depth.get(u).copied().unwrap_or(0);
        for &c in children.get(u).into_iter().flatten() {
            if let Some(x) = depth.get_mut(c) {
                *x = d + 1;
            }
            q.push_back(c);
        }
    }
}

pub fn tree(nodes: &[LNode], edges: &[LEdge], opts: &Options, compact: bool) -> HashMap<u64, Point> {
    let f = forest(nodes, edges);
    let n = nodes.len();
    let horizontal = opts.direction.horizontal();
    let breadth = |i: usize| nodes.get(i).map(|nd| if horizontal { nd.h } else { nd.w }).unwrap_or(1.0);
    let depth_size = |i: usize| nodes.get(i).map(|nd| if horizontal { nd.w } else { nd.h }).unwrap_or(1.0);
    let is_leaf = |i: usize| f.children.get(i).is_none_or(Vec::is_empty);
    // Compact: a parent whose children are all leaves stacks them in one column.
    let stacked = |i: usize| compact && f.children.get(i).is_some_and(|c| !c.is_empty() && c.iter().all(|c| is_leaf(*c)));
    let mut width = vec![0.0f64; n];
    for &r in &f.roots {
        for u in post_order(r, &f.children) {
            let kids = f.children.get(u).map(Vec::as_slice).unwrap_or(&[]);
            let w = if stacked(u) {
                kids.iter().map(|c| breadth(*c)).fold(0.0, f64::max) + breadth(u) * 0.5 + opts.node_gap
            } else {
                let sum: f64 =
                    kids.iter().map(|c| width.get(*c).copied().unwrap_or(0.0)).sum::<f64>() + opts.node_gap * kids.len().saturating_sub(1) as f64;
                sum
            };
            if let Some(x) = width.get_mut(u) {
                *x = w.max(breadth(u));
            }
        }
    }
    let mut level = vec![0usize; n];
    for &r in &f.roots {
        depth_of(r, &f.children, &mut level);
    }
    let max_level = level.iter().copied().max().unwrap_or(0);
    let mut level_size = vec![0.0f64; max_level + 1];
    for i in 0..n {
        if let Some(s) = level_size.get_mut(level.get(i).copied().unwrap_or(0)) {
            *s = s.max(depth_size(i));
        }
    }
    let mut level_off = Vec::with_capacity(max_level + 1);
    let mut cur = 0.0;
    for s in &level_size {
        level_off.push(cur + s / 2.0);
        cur += s + opts.layer_gap;
    }
    // Breadth positions: centre a parent over its children's span.
    let mut b = vec![0.0f64; n];
    let mut d = vec![0.0f64; n];
    let mut start = 0.0;
    for &r in &f.roots {
        let mut stack = vec![(r, start)];
        while let Some((u, left)) = stack.pop() {
            let w = width.get(u).copied().unwrap_or(0.0);
            if let Some(x) = b.get_mut(u) {
                *x = left + w / 2.0;
            }
            if let Some(x) = d.get_mut(u) {
                *x = level_off.get(level.get(u).copied().unwrap_or(0)).copied().unwrap_or(0.0);
            }
            let kids = f.children.get(u).cloned().unwrap_or_default();
            if stacked(u) {
                // Children in a column, offset to the right of the parent's centre.
                let mut dd = d.get(u).copied().unwrap_or(0.0) + depth_size(u) / 2.0 + opts.layer_gap;
                for c in kids {
                    if let Some(x) = b.get_mut(c) {
                        *x = left + w / 2.0 + breadth(u) * 0.25 + breadth(c) / 2.0 - breadth(u) * 0.25;
                    }
                    if let Some(x) = d.get_mut(c) {
                        *x = dd + depth_size(c) / 2.0;
                    }
                    dd += depth_size(c) + opts.node_gap;
                }
                continue;
            }
            let span: f64 =
                kids.iter().map(|c| width.get(*c).copied().unwrap_or(0.0)).sum::<f64>() + opts.node_gap * kids.len().saturating_sub(1) as f64;
            let mut x = left + (w - span) / 2.0;
            for c in kids {
                stack.push((c, x));
                x += width.get(c).copied().unwrap_or(0.0) + opts.node_gap;
            }
        }
        start += width.get(r).copied().unwrap_or(0.0) + opts.node_gap * 2.0;
    }
    let o = opts.origin;
    nodes
        .iter()
        .enumerate()
        .map(|(i, nd)| {
            let (bb, dd) = (b.get(i).copied().unwrap_or(0.0), d.get(i).copied().unwrap_or(0.0));
            let p = match opts.direction {
                Direction::TopDown => Point::new(o.x + bb, o.y - dd),
                Direction::BottomUp => Point::new(o.x + bb, o.y - cur + dd),
                Direction::LeftRight => Point::new(o.x + dd, o.y - bb),
                Direction::RightLeft => Point::new(o.x + cur - dd, o.y - bb),
            };
            (nd.id, p)
        })
        .collect()
}

pub fn radial(nodes: &[LNode], edges: &[LEdge], opts: &Options) -> HashMap<u64, Point> {
    let f = forest(nodes, edges);
    let n = nodes.len();
    let size = nodes.iter().map(|nd| nd.w.max(nd.h)).fold(0.0, f64::max);
    let ring = size + opts.layer_gap;
    // Leaves under each node decide its angular share.
    let mut leaves = vec![0.0f64; n];
    for &r in &f.roots {
        for u in post_order(r, &f.children) {
            let kids = f.children.get(u).map(Vec::as_slice).unwrap_or(&[]);
            let l = if kids.is_empty() { 1.0 } else { kids.iter().map(|c| leaves.get(*c).copied().unwrap_or(1.0)).sum() };
            if let Some(x) = leaves.get_mut(u) {
                *x = l;
            }
        }
    }
    let mut pos = vec![Point::ZERO; n];
    let mut offset_x = 0.0;
    let mut res = HashMap::new();
    for &r in &f.roots {
        let mut level = vec![0usize; n];
        depth_of(r, &f.children, &mut level);
        let mut stack = vec![(r, 0.0f64, std::f64::consts::TAU)];
        let mut max_r: f64 = 0.0;
        while let Some((u, a0, a1)) = stack.pop() {
            let lv = level.get(u).copied().unwrap_or(0) as f64;
            let rad = lv * ring;
            max_r = max_r.max(rad);
            let mid = (a0 + a1) / 2.0;
            if let Some(p) = pos.get_mut(u) {
                *p = Point::new(rad * mid.cos(), rad * mid.sin());
            }
            let kids = f.children.get(u).cloned().unwrap_or_default();
            let total: f64 = kids.iter().map(|c| leaves.get(*c).copied().unwrap_or(1.0)).sum::<f64>().max(1.0);
            let mut a = a0;
            for c in kids {
                let share = (a1 - a0) * leaves.get(c).copied().unwrap_or(1.0) / total;
                stack.push((c, a, a + share));
                a += share;
            }
        }
        let tree: Vec<usize> = post_order(r, &f.children);
        let cx = opts.origin.x + offset_x + max_r + size / 2.0;
        let cy = opts.origin.y - max_r - size / 2.0;
        for u in tree {
            if let (Some(nd), Some(p)) = (nodes.get(u), pos.get(u)) {
                res.insert(nd.id, Point::new(cx + p.x, cy + p.y));
            }
        }
        offset_x += 2.0 * max_r + size + opts.node_gap * 2.0;
    }
    res
}

pub fn circular(nodes: &[LNode], opts: &Options) -> HashMap<u64, Point> {
    let n = nodes.len().max(1) as f64;
    let perimeter: f64 = nodes.iter().map(|nd| nd.w.max(nd.h) + opts.node_gap).sum();
    let r = (perimeter / std::f64::consts::TAU).max(1.0);
    let c = Point::new(opts.origin.x + r + 1.0, opts.origin.y - r - 1.0);
    nodes
        .iter()
        .enumerate()
        .map(|(i, nd)| {
            let a = std::f64::consts::FRAC_PI_2 - i as f64 / n * std::f64::consts::TAU;
            (nd.id, Point::new(c.x + r * a.cos(), c.y + r * a.sin()))
        })
        .collect()
}

/// Fruchterman–Reingold from a deterministic circular start (same input → same output).
pub fn force(nodes: &[LNode], edges: &[LEdge], opts: &Options) -> HashMap<u64, Point> {
    let start = circular(nodes, opts);
    let n = nodes.len();
    let index: HashMap<u64, usize> = nodes.iter().enumerate().map(|(i, nd)| (nd.id, i)).collect();
    let mut p: Vec<Point> = nodes.iter().map(|nd| start.get(&nd.id).copied().unwrap_or(Point::ZERO)).collect();
    let size = nodes.iter().map(|nd| nd.w.max(nd.h)).fold(0.0, f64::max).max(0.5);
    let k = size + opts.node_gap;
    let es: Vec<(usize, usize)> = edges.iter().filter_map(|e| Some((*index.get(&e.from)?, *index.get(&e.to)?))).collect();
    let iterations = if n > 2000 { 30 } else { 200 };
    let mut temp = k * 2.0;
    for _ in 0..iterations {
        let mut disp = vec![(0.0f64, 0.0f64); n];
        for i in 0..n {
            for j in (i + 1)..n {
                let (Some(a), Some(b)) = (p.get(i).copied(), p.get(j).copied()) else { continue };
                let mut dx = a.x - b.x;
                let mut dy = a.y - b.y;
                let mut d2 = dx * dx + dy * dy;
                if d2 < 1e-9 {
                    dx = 0.01 * (i as f64 - j as f64);
                    dy = 0.01;
                    d2 = dx * dx + dy * dy;
                }
                let d = d2.sqrt();
                let f = k * k / d;
                if let Some(x) = disp.get_mut(i) {
                    x.0 += dx / d * f;
                    x.1 += dy / d * f;
                }
                if let Some(x) = disp.get_mut(j) {
                    x.0 -= dx / d * f;
                    x.1 -= dy / d * f;
                }
            }
        }
        for &(u, v) in &es {
            let (Some(a), Some(b)) = (p.get(u).copied(), p.get(v).copied()) else { continue };
            let (dx, dy) = (a.x - b.x, a.y - b.y);
            let d = (dx * dx + dy * dy).sqrt().max(1e-6);
            let f = d * d / k;
            if let Some(x) = disp.get_mut(u) {
                x.0 -= dx / d * f;
                x.1 -= dy / d * f;
            }
            if let Some(x) = disp.get_mut(v) {
                x.0 += dx / d * f;
                x.1 += dy / d * f;
            }
        }
        for (i, pt) in p.iter_mut().enumerate() {
            let (dx, dy) = disp.get(i).copied().unwrap_or((0.0, 0.0));
            let d = (dx * dx + dy * dy).sqrt();
            if d > 1e-9 && d.is_finite() {
                pt.x += dx / d * d.min(temp);
                pt.y += dy / d * d.min(temp);
            }
        }
        temp *= 0.97;
    }
    // Move to the origin.
    let minx = p.iter().map(|q| q.x).fold(f64::INFINITY, f64::min);
    let maxy = p.iter().map(|q| q.y).fold(f64::NEG_INFINITY, f64::max);
    nodes.iter().zip(p).map(|(nd, q)| (nd.id, Point::new(q.x - minx + opts.origin.x + size, q.y - maxy + opts.origin.y - size))).collect()
}

/// Mind map: the root in the middle, first-level branches alternating right and left, each side
/// laid out as a horizontal tree.
pub fn mind_map(nodes: &[LNode], edges: &[LEdge], opts: &Options) -> HashMap<u64, Point> {
    let f = forest(nodes, edges);
    let Some(&root) = f.roots.first() else { return HashMap::new() };
    let kids = f.children.get(root).cloned().unwrap_or_default();
    let mut res = HashMap::new();
    let (right, left): (Vec<(usize, usize)>, Vec<(usize, usize)>) = kids.iter().copied().enumerate().partition(|(i, _)| i % 2 == 0);
    let root_node = nodes.get(root).copied().unwrap_or(LNode { id: 0, w: 1.0, h: 1.0 });
    let center = Point::new(opts.origin.x + 6.0, opts.origin.y - 4.0);
    res.insert(root_node.id, center);
    for (side, dir) in [(right, Direction::LeftRight), (left, Direction::RightLeft)] {
        if side.is_empty() {
            continue;
        }
        // Collect the side's subtree nodes and edges.
        let mut sub_nodes = Vec::new();
        let mut sub_edges = Vec::new();
        let mut seen = HashSet::new();
        let mut stack: Vec<usize> = side.iter().map(|(_, c)| *c).collect();
        while let Some(u) = stack.pop() {
            if !seen.insert(u) {
                continue;
            }
            if let Some(nd) = nodes.get(u) {
                sub_nodes.push(*nd);
            }
            for &c in f.children.get(u).into_iter().flatten() {
                if let (Some(a), Some(b)) = (nodes.get(u), nodes.get(c)) {
                    sub_edges.push(LEdge { from: a.id, to: b.id });
                }
                stack.push(c);
            }
        }
        sub_nodes.sort_by_key(|nd| nodes.iter().position(|m| m.id == nd.id));
        let o = Options { direction: dir, origin: Point::ZERO, ..*opts };
        let pos = tree(&sub_nodes, &sub_edges, &o, false);
        if pos.is_empty() {
            continue;
        }
        let miny = pos.values().map(|p| p.y).fold(f64::INFINITY, f64::min);
        let maxy = pos.values().map(|p| p.y).fold(f64::NEG_INFINITY, f64::max);
        let (minx, maxx) = (pos.values().map(|p| p.x).fold(f64::INFINITY, f64::min), pos.values().map(|p| p.x).fold(f64::NEG_INFINITY, f64::max));
        let dy = center.y - (miny + maxy) / 2.0;
        let gap = root_node.w / 2.0 + opts.layer_gap + 0.6;
        let dx = if dir == Direction::LeftRight { center.x + gap - minx } else { center.x - gap - maxx };
        for (id, p) in pos {
            res.insert(id, Point::new(p.x + dx, p.y + dy));
        }
    }
    // Unreached nodes (other roots) go below.
    let placed: HashSet<u64> = res.keys().copied().collect();
    let rest: Vec<LNode> = nodes.iter().copied().filter(|nd| !placed.contains(&nd.id)).collect();
    if !rest.is_empty() {
        let o = Options { origin: Point::new(opts.origin.x, center.y - 6.0), ..*opts };
        res.extend(crate::grid(&rest, &o));
    }
    res
}
