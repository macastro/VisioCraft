use super::*;
use visiocraft_doc::{Shape, ShapeKind, names};

struct E;
impl eval::Env for E {
    fn get(&mut self, r: &Ref) -> CellValue {
        match r.cell.as_str() {
            "Width" => CellValue::Num(2.0),
            "Height" => CellValue::Num(1.0),
            _ => CellValue::Error("x".into()),
        }
    }
}

fn ev(f: &str) -> CellValue {
    eval::run(&compile(f).unwrap(), &mut E)
}

#[test]
fn arithmetic_and_units() {
    assert_eq!(ev("1+2*3"), CellValue::Num(7.0));
    assert_eq!(ev("=(1+2)*3"), CellValue::Num(9.0));
    assert_eq!(ev("-Width*0.5"), CellValue::Num(-1.0));
    assert_eq!(ev("2^3^1"), CellValue::Num(8.0));
    assert!(matches!(ev("25.4 mm"), CellValue::Num(v) if (v - 1.0).abs() < 1e-12));
    assert!(matches!(ev("180 deg"), CellValue::Num(v) if (v - std::f64::consts::PI).abs() < 1e-12));
    assert_eq!(ev("50%"), CellValue::Num(0.5));
    assert_eq!(ev("1e2"), CellValue::Num(100.0));
}

#[test]
fn functions_and_logic() {
    assert_eq!(ev("IF(Width>1, \"big\", \"small\")"), CellValue::Str("big".into()));
    assert_eq!(ev("IF(Width<1, 1)"), CellValue::Bool(false));
    assert_eq!(ev("AND(Width>1, Height=1)"), CellValue::Bool(true));
    assert_eq!(ev("OR(Width<1, Height>5)"), CellValue::Bool(false));
    assert_eq!(ev("OR(Width<1, Height=1, 1/0)"), CellValue::Bool(true), "short-circuits");
    assert_eq!(ev("MAX(1, Width, 0.5)"), CellValue::Num(2.0));
    assert_eq!(ev("ROUND(2.71828, 2)"), CellValue::Num(2.72));
    assert_eq!(ev("\"a\" & 1 & TRUE"), CellValue::Str("a1TRUE".into()));
    assert_eq!(ev("RGB(255, 0, 16)"), CellValue::Str("#FF0010".into()));
    assert_eq!(ev("INDEX(1, \"rojo;verde;azul\")"), CellValue::Str("verde".into()));
    assert_eq!(ev("LEN(\"día\")"), CellValue::Num(3.0));
    assert_eq!(ev("GUARD(Width)"), CellValue::Num(2.0));
    assert!(compile("GUARD(Width)").unwrap().guarded);
    assert!(ev("1/0").is_error());
    assert!(ev("SQRT(-1)").is_error());
    assert!(ev("ISERR(1/0)").boolean());
}

#[test]
fn bad_formulas_are_errors_not_panics() {
    for f in ["", "1+", "(", "FOO(1)", "MIN()", "\"abc", "1 ? 2", "IF(1)", ")", "1,2"] {
        assert!(compile(f).is_err(), "{f}");
    }
    let deep = "(".repeat(500) + "1" + &")".repeat(500);
    assert_eq!(compile(&deep), Err(FormulaError::TooComplex));
}

fn page_with(shapes: Vec<Shape>) -> Document {
    let mut d = Document::new();
    for s in shapes {
        d.pages[0].add(s);
    }
    d
}

#[test]
fn parametric_arrow_recalculates() {
    let mut s = Shape::new(ShapeId(1), ShapeKind::Shape);
    s.master = Some("basic.arrowRight".into());
    s.set(names::PIN_X, 3.0);
    s.set(names::PIN_Y, 3.0);
    let mut d = page_with(vec![s]);
    let mut r = Recalc::new();
    let st = r.full(&mut d, 1);
    assert_eq!(st.errors, 0);
    let s = d.pages[0].shape(ShapeId(1)).unwrap();
    assert_eq!(d.num(s, "Controls.X1"), 1.5 * 0.65);
    assert_eq!(d.num(s, "Geometry1.X2"), 1.5 * 0.65);
    // Drag the handle: the shaft follows.
    d.pages[0].shape_mut(ShapeId(1)).unwrap().set("Controls.Y1", 0.6);
    let t = std::time::Instant::now();
    r.incremental(&mut d, 1, &[(1, "Controls.Y1".into())], &[]);
    assert!(t.elapsed().as_millis() < 5, "recalc took {:?}", t.elapsed());
    let s = d.pages[0].shape(ShapeId(1)).unwrap();
    assert!((d.num(s, "Geometry1.Y1") - 0.15).abs() < 1e-12);
}

#[test]
fn cross_sheet_references_and_cycles() {
    let mut a = Shape::new(ShapeId(1), ShapeKind::Shape);
    a.name = "Caja".into();
    a.set(names::WIDTH, 3.0);
    let mut b = Shape::new(ShapeId(2), ShapeKind::Shape);
    b.set_formula(names::WIDTH, "Sheet.1!Width*2");
    b.set_formula(names::HEIGHT, "Caja!Width+ThePage!PageWidth");
    let mut c = Shape::new(ShapeId(3), ShapeKind::Shape);
    c.set_formula(names::WIDTH, "Height");
    c.set_formula(names::HEIGHT, "Width");
    let mut d = page_with(vec![a, b, c]);
    let mut r = Recalc::new();
    r.full(&mut d, 1);
    let p = &d.pages[0];
    assert_eq!(d.num(p.shape(ShapeId(2)).unwrap(), "Width"), 6.0);
    assert_eq!(d.num(p.shape(ShapeId(2)).unwrap(), "Height"), 14.0);
    assert!(d.value(p.shape(ShapeId(3)).unwrap(), "Width").is_error());
    // Change A: B follows incrementally.
    d.pages[0].shape_mut(ShapeId(1)).unwrap().set(names::WIDTH, 4.0);
    let st = r.incremental(&mut d, 1, &[(1, "Width".into())], &[]);
    // B's Width and Height, A's LocPinX, and B's LocPinX/LocPinY (they follow Width/Height).
    assert_eq!(st.evaluated, 5);
    assert_eq!(d.num(d.pages[0].shape(ShapeId(2)).unwrap(), "Width"), 8.0);
}

/// Edits applied in random order: the incremental results always equal a full recalculation.
mod prop {
    use super::*;
    use proptest::prelude::*;

    fn build(n: usize) -> Document {
        let mut shapes = Vec::new();
        for i in 1..=n as u64 {
            let mut s = Shape::new(ShapeId(i), ShapeKind::Shape);
            s.master = Some(if i % 2 == 0 { "basic.arrowRight" } else { "flow.process" }.into());
            if i > 1 {
                s.set_formula(names::WIDTH, &format!("Sheet.{}!Width+0.5", i - 1));
                s.set_formula(names::PIN_X, &format!("Sheet.{}!PinX+Width", i - 1));
            }
            shapes.push(s);
        }
        page_with(shapes)
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(48))]
        #[test]
        fn incremental_equals_full(edits in proptest::collection::vec((1u64..8, 0usize..4, -5.0f64..5.0), 1..12)) {
            let mut d = build(7);
            let mut r = Recalc::new();
            r.full(&mut d, 1);
            for (id, which, v) in edits {
                let name = ["Width", "PinX", "Controls.Y1", "Height"][which];
                let shape = d.pages[0].shape_mut(ShapeId(id)).unwrap();
                if which == 3 && id % 3 == 0 {
                    shape.set_formula(name, "Width*0.5+1");
                    r.incremental(&mut d, 1, &[(id, name.into())], &[ShapeId(id)]);
                } else {
                    shape.set(name, v);
                    r.incremental(&mut d, 1, &[(id, name.into())], &[]);
                }
            }
            let mut full = d.clone();
            Recalc::new().full(&mut full, 1);
            for (id, s) in d.pages[0].shapes.iter() {
                let f = full.pages[0].shape(*id).unwrap();
                prop_assert_eq!(&s.computed, &f.computed);
            }
        }

        #[test]
        fn formulas_never_panic(src in ".{0,60}") {
            if let Ok(p) = compile(&src) {
                let _ = eval::run(&p, &mut E);
            }
        }
    }
}
