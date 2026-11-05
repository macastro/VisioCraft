use super::*;
use proptest::prelude::*;
use visiocraft_doc::{CellValue, ShapeKind};

fn shape(id: u64) -> Shape {
    let mut s = Shape::new(ShapeId(id), ShapeKind::Shape);
    s.master = Some("flow.process".into());
    s
}

fn op_strategy() -> impl Strategy<Value = (u8, u64, f64)> {
    (0u8..6, 1u64..6, -10.0f64..10.0)
}

fn to_op(kind: u8, id: u64, v: f64) -> Op {
    let page = 1;
    match kind {
        0 => Op::AddShape { page, shape: Box::new(shape(id)) },
        1 => Op::RemoveShape { page, id: ShapeId(id) },
        2 => Op::SetCell { page, id: ShapeId(id), name: "PinX".into(), cell: Some(Cell::value(v)) },
        3 => Op::SetCell { page, id: ShapeId(id), name: "Width".into(), cell: Some(Cell::formula(format!("Height*{}", v.abs()))) },
        4 => Op::SetText { page, id: ShapeId(id), text: Some(format!("t{v:.1}")) },
        _ => Op::Reorder { page, z: vec![ShapeId(id)] },
    }
}

#[test]
fn inverse_undoes() {
    let mut d = Document::new();
    let ops = vec![to_op(0, 1, 0.0), to_op(2, 1, 3.0), to_op(4, 1, 1.0)];
    replay(&mut d, &ops).unwrap();
    let before = d.clone();
    let mut undo = UserUndo::default();
    let batch = vec![to_op(2, 1, 9.0), Op::RemoveShape { page: 1, id: ShapeId(1) }];
    undo.record(&d, &batch);
    replay(&mut d, &batch).unwrap();
    assert!(d.pages[0].shapes.is_empty());
    replay(&mut d, &undo.pop().unwrap()).unwrap();
    assert_eq!(d.pages[0].shapes, before.pages[0].shapes);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// Two clients editing concurrently converge to the server's document.
    #[test]
    fn clients_converge(a in proptest::collection::vec(op_strategy(), 1..10), b in proptest::collection::vec(op_strategy(), 1..10), order in proptest::collection::vec(any::<bool>(), 1..20)) {
        let base = Document::new();
        let mut server = Server::new(base.clone());
        let mut ca = Client::new("a", base.clone());
        let mut cb = Client::new("b", base);
        let (mut ia, mut ib) = (a.into_iter(), b.into_iter());
        for pick in order {
            let (c, it) = if pick { (&mut ca, &mut ia) } else { (&mut cb, &mut ib) };
            if let Some((k, id, v)) = it.next() {
                let l = c.edit(vec![to_op(k, id, v)]);
                let ops = c.pending.iter().find(|(x, _)| *x == l).map(|(_, o)| o.clone()).unwrap_or_default();
                server.submit(&c.id.clone(), l, ops);
            }
        }
        // Drain the rest, then sync both.
        for (k, id, v) in ia { let l = ca.edit(vec![to_op(k, id, v)]); let ops = ca.pending.last().map(|p| p.1.clone()).unwrap_or_default(); server.submit("a", l, ops); }
        for (k, id, v) in ib { let l = cb.edit(vec![to_op(k, id, v)]); let ops = cb.pending.last().map(|p| p.1.clone()).unwrap_or_default(); server.submit("b", l, ops); }
        ca.receive(server.since(0));
        cb.receive(server.since(0));
        prop_assert!(ca.pending.is_empty() && cb.pending.is_empty());
        prop_assert_eq!(&ca.doc.pages, &server.doc.pages);
        prop_assert_eq!(&cb.doc.pages, &server.doc.pages);
    }

    /// Replaying the journal from the start reproduces the snapshot.
    #[test]
    fn replay_equals_snapshot(ops in proptest::collection::vec(op_strategy(), 1..30)) {
        let start = Document::new();
        let mut live = start.clone();
        let mut journal = Vec::new();
        for (k, id, v) in ops {
            let op = to_op(k, id, v);
            if apply(&mut live, &op).is_ok() { journal.push(op); }
        }
        let mut again = start;
        replay(&mut again, &journal).unwrap();
        prop_assert_eq!(again, live);
    }
}

#[test]
fn ops_carry_inputs_not_results() {
    let op = Op::SetCell { page: 1, id: ShapeId(1), name: "Width".into(), cell: Some(Cell::formula("Height*2")) };
    let json = serde_json::to_value(&op).unwrap();
    assert_eq!(json["cell"]["formula"], "Height*2");
    assert!(json["cell"].get("value").is_none());
    let _ = CellValue::Num(0.0);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]
    /// `diff_ops(a, b)` applied to `a` gives `b`.
    #[test]
    fn diff_reaches_the_target(a in proptest::collection::vec(op_strategy(), 0..15), b in proptest::collection::vec(op_strategy(), 0..15)) {
        let mut da = Document::new();
        for (k, id, v) in a { let _ = apply(&mut da, &to_op(k, id, v)); }
        let mut db = da.clone();
        for (k, id, v) in b { let _ = apply(&mut db, &to_op(k, id, v)); }
        let mut x = da.clone();
        replay(&mut x, &diff_ops(&da, &db)).unwrap();
        prop_assert_eq!(serde_json::to_value(&x.pages).unwrap(), serde_json::to_value(&db.pages).unwrap());
    }
}
