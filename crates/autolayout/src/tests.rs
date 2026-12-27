use super::*;

fn chain(n: u64) -> (Vec<LNode>, Vec<LEdge>) {
    let nodes = (1..=n).map(|id| LNode { id, w: 1.0, h: 0.6 }).collect();
    let edges = (1..n).map(|i| LEdge { from: i, to: i + 1 }).collect();
    (nodes, edges)
}

#[test]
fn every_algorithm_places_every_node_without_overlap() {
    let (nodes, mut edges) = chain(12);
    edges.push(LEdge { from: 1, to: 5 });
    edges.push(LEdge { from: 3, to: 9 });
    edges.push(LEdge { from: 9, to: 2 }); // a cycle
    for algo in Algo::ALL {
        let pos = layout(&nodes, &edges, algo, &Options::default());
        assert_eq!(pos.len(), nodes.len(), "{algo:?}");
        assert!(pos.values().all(|p| p.is_finite()), "{algo:?}");
        let m = metrics(&nodes, &edges, &pos);
        if !matches!(algo, Algo::Force) {
            assert_eq!(m.overlaps, 0, "{algo:?} overlaps");
        }
    }
}

#[test]
fn layered_flows_downwards_and_avoids_crossings() {
    // A diamond with a tail: no crossings needed.
    let nodes: Vec<LNode> = (1..=6).map(|id| LNode { id, w: 1.0, h: 0.6 }).collect();
    let edges = vec![
        LEdge { from: 1, to: 2 },
        LEdge { from: 1, to: 3 },
        LEdge { from: 2, to: 4 },
        LEdge { from: 3, to: 4 },
        LEdge { from: 4, to: 5 },
        LEdge { from: 4, to: 6 },
    ];
    let pos = layout(&nodes, &edges, Algo::Layered, &Options::default());
    assert!(pos[&1].y > pos[&2].y && pos[&2].y > pos[&4].y && pos[&4].y > pos[&5].y);
    assert_eq!(metrics(&nodes, &edges, &pos).crossings, 0);
    let lr = layout(&nodes, &edges, Algo::Layered, &Options { direction: Direction::LeftRight, ..Options::default() });
    assert!(lr[&1].x < lr[&4].x);
}

#[test]
fn bipartite_crossing_reduction() {
    // K2,2-free bipartite graph drawn badly by input order.
    let nodes: Vec<LNode> = (1..=8).map(|id| LNode { id, w: 0.8, h: 0.5 }).collect();
    let edges = vec![LEdge { from: 1, to: 8 }, LEdge { from: 2, to: 7 }, LEdge { from: 3, to: 6 }, LEdge { from: 4, to: 5 }];
    let pos = layout(&nodes, &edges, Algo::Layered, &Options::default());
    assert_eq!(metrics(&nodes, &edges, &pos).crossings, 0);
}

#[test]
fn orthogonal_route_avoids_obstacles() {
    let a = Rect::new(0.0, 0.0, 1.0, 1.0);
    let b = Rect::new(6.0, 0.0, 7.0, 1.0);
    let wall = Rect::new(3.0, -2.0, 4.0, 3.0);
    let pts = route(
        Port { point: Point::new(1.0, 0.5), side: Side::Right },
        Port { point: Point::new(6.0, 0.5), side: Side::Left },
        &[a, b, wall],
        RouteStyle::Orthogonal,
    );
    assert!(pts.len() >= 4, "{pts:?}");
    for w in pts.windows(2) {
        let (p, q) = (w[0], w[1]);
        assert!((p.x - q.x).abs() < 1e-9 || (p.y - q.y).abs() < 1e-9, "orthogonal");
        assert!(!blocks_test(&wall, p, q), "{p:?}->{q:?} crosses the wall");
    }
}

fn blocks_test(r: &Rect, a: Point, b: Point) -> bool {
    let steps = 50;
    (0..=steps).any(|i| {
        let t = i as f64 / steps as f64;
        let p = a.lerp(b, t);
        p.x > r.x0 + 1e-6 && p.x < r.x1 - 1e-6 && p.y > r.y0 + 1e-6 && p.y < r.y1 - 1e-6
    })
}

#[test]
fn hostile_inputs_are_safe() {
    let nodes = vec![LNode { id: 1, w: f64::NAN, h: f64::INFINITY }, LNode { id: 2, w: -3.0, h: 1e300 }];
    let edges = vec![LEdge { from: 1, to: 1 }, LEdge { from: 1, to: 99 }, LEdge { from: 2, to: 1 }];
    for algo in Algo::ALL {
        let pos = layout(&nodes, &edges, algo, &Options { node_gap: f64::NAN, ..Options::default() });
        assert!(pos.values().all(|p| p.is_finite()));
    }
    assert!(
        route(Port { point: Point::new(f64::NAN, 0.0), side: Side::Any }, Port { point: Point::ZERO, side: Side::Any }, &[], RouteStyle::Orthogonal)
            .is_empty()
    );
}

fn ortho(a: (f64, f64, Side), b: (f64, f64, Side), obs: &[Rect]) -> Vec<Point> {
    let port = |p: (f64, f64, Side)| Port { point: Point::new(p.0, p.1), side: p.2 };
    route(port(a), port(b), obs, RouteStyle::Orthogonal)
}

#[test]
fn an_elbow_turns_halfway() {
    let p = ortho((0.0, 0.0, Side::Right), (4.0, 2.0, Side::Left), &[]);
    assert_eq!(p, vec![Point::new(0.0, 0.0), Point::new(2.0, 0.0), Point::new(2.0, 2.0), Point::new(4.0, 2.0)]);
}

#[test]
fn a_narrow_gap_is_crossed_without_zigzag() {
    let boxes = [Rect::new(0.0, 2.0, 1.0, 3.0), Rect::new(1.14, 0.0, 2.14, 1.0)];
    let p = ortho((1.0, 2.5, Side::Right), (1.14, 0.5, Side::Left), &boxes);
    assert_eq!(p.len(), 4, "{p:?}");
    assert!((p[1].x - 1.07).abs() < 1e-6, "{p:?}");
}

#[test]
fn a_backdrop_is_not_an_obstacle() {
    // A lane with a shape in it lies between the two ends: straight through, not around.
    let obs = [Rect::new(-5.0, 1.0, 5.0, 3.0), Rect::new(2.0, 1.5, 3.0, 2.5)];
    let p = ortho((0.0, 0.0, Side::Top), (0.0, 4.0, Side::Bottom), &obs);
    assert_eq!(p, vec![Point::new(0.0, 0.0), Point::new(0.0, 4.0)]);
}
