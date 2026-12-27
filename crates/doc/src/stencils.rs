//! Built-in stencils: masters drawn **by this project from each notation's specification**
//! (ANSI/ISO 5807 flowchart symbols, BPMN 2.0, UML 2.5, Chen and crow's-foot ER, IEC 60617
//! basics). Geometry is written as shape-sheet formulas in terms of `Width`/`Height`, so every
//! master is parametric. Nothing here is traced from any product's stencils (plan §2.2, §3.5).

mod more;

use crate::cell::names;
use crate::shape::{ContainerKind, GeomSection, RowKind, Shape, ShapeId, ShapeKind, geom_cell};
use crate::{Master, parse_literal};

/// One geometry row: kind and its parameter literals (X, Y[, A, B, C, D]).
type Row<'a> = (RowKind, &'a [&'a str]);

struct B {
    m: Master,
}

fn master(id: &str, stencil: &str, name: &str, name_es: &str, role: &str, w: f64, h: f64) -> B {
    let mut shape = Shape::new(ShapeId(0), ShapeKind::Shape);
    shape.set(names::WIDTH, w);
    shape.set(names::HEIGHT, h);
    B {
        m: Master {
            id: id.to_string(),
            name: name.to_string(),
            name_es: name_es.to_string(),
            stencil: stencil.to_string(),
            keywords: Vec::new(),
            shape,
            role: role.to_string(),
        },
    }
}

impl B {
    fn kind(mut self, k: ShapeKind) -> B {
        self.m.shape.kind = k;
        self
    }
    fn cell(mut self, name: &str, v: &str) -> B {
        self.m.shape.cells.insert(name.to_string(), parse_literal(v));
        self
    }
    fn text(mut self, t: &str) -> B {
        self.m.shape.text = Some(t.to_string());
        self
    }
    fn kw(mut self, words: &[&str]) -> B {
        self.m.keywords.extend(words.iter().map(|w| w.to_string()));
        self
    }
    fn container(mut self, k: ContainerKind) -> B {
        self.m.shape.kind = ShapeKind::Container;
        self.m.shape.container = Some(k);
        self
    }
    /// Adds a geometry section.
    fn geom(mut self, rows: &[Row<'_>], no_fill: bool) -> B {
        let sections = self.m.shape.geometry.get_or_insert_with(Vec::new);
        let s = sections.len() + 1;
        let mut sec = GeomSection { rows: Vec::new(), no_fill, no_line: false, shade: 0 };
        for (ri, (kind, params)) in rows.iter().enumerate() {
            sec.rows.push(*kind);
            for (p, v) in kind.params().iter().zip(params.iter()) {
                self.m.shape.cells.insert(geom_cell(s, p, ri + 1), parse_literal(v));
            }
        }
        sections.push(sec);
        self
    }
    /// A closed polygon through points given as fractions of Width/Height: relative rows with
    /// constant parameters, so instances carry no geometry formulas (cheap at 100k shapes).
    fn poly(self, pts: &[(f64, f64)], no_fill: bool) -> B {
        let mut rows: Vec<(RowKind, Vec<String>)> = Vec::new();
        for (i, (x, y)) in pts.iter().enumerate() {
            rows.push((if i == 0 { RowKind::RelMoveTo } else { RowKind::RelLineTo }, vec![x.to_string(), y.to_string()]));
        }
        if let Some((x, y)) = pts.first() {
            rows.push((RowKind::RelLineTo, vec![x.to_string(), y.to_string()]));
        }
        self.rows_owned(&rows, no_fill)
    }
    fn rows_owned(self, rows: &[(RowKind, Vec<String>)], no_fill: bool) -> B {
        let refs: Vec<Vec<&str>> = rows.iter().map(|(_, v)| v.iter().map(String::as_str).collect()).collect();
        let rows: Vec<Row<'_>> = rows.iter().zip(refs.iter()).map(|((k, _), v)| (*k, v.as_slice())).collect();
        self.geom(&rows, no_fill)
    }
    fn rect(self) -> B {
        self.poly(&[(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)], false)
    }
    fn ellipse(self) -> B {
        self.geom(&[(RowKind::Ellipse, &["=Width*0.5", "=Height*0.5", "=Width", "=Height*0.5", "=Width*0.5", "=Height"])], false)
    }
    /// Connection points as fractions of Width/Height.
    fn conns(mut self, pts: &[(f64, f64)]) -> B {
        for (i, (x, y)) in pts.iter().enumerate() {
            let n = i + 1;
            self.m.shape.cells.insert(format!("{}X{n}", names::CONNECTION_PREFIX), parse_literal(&format!("=Width*{x}")));
            self.m.shape.cells.insert(format!("{}Y{n}", names::CONNECTION_PREFIX), parse_literal(&format!("=Height*{y}")));
        }
        self.m.shape.connections = Some(pts.len());
        self
    }
    fn sides(self) -> B {
        self.conns(&[(0.5, 1.0), (1.0, 0.5), (0.5, 0.0), (0.0, 0.5)])
    }
    fn control(mut self, x: &str, y: &str) -> B {
        let n = self.m.shape.controls.unwrap_or(0) + 1;
        self.m.shape.cells.insert(format!("{}X{n}", names::CONTROL_PREFIX), parse_literal(x));
        self.m.shape.cells.insert(format!("{}Y{n}", names::CONTROL_PREFIX), parse_literal(y));
        self.m.shape.controls = Some(n);
        self
    }
    fn done(self) -> Master {
        self.m
    }
}

use RowKind::{ArcTo, LineTo, MoveTo};

fn stadium(b: B) -> B {
    b.geom(
        &[
            (MoveTo, &["=Height*0.5", "0"]),
            (LineTo, &["=Width-Height*0.5", "0"]),
            (ArcTo, &["=Width-Height*0.5", "=Height", "=-Height*0.5"]),
            (LineTo, &["=Height*0.5", "=Height"]),
            (ArcTo, &["=Height*0.5", "0", "=-Height*0.5"]),
        ],
        false,
    )
}

/// The name goes under the drawing, as in network and process diagrams.
fn under(b: B) -> B {
    b.cell("TxtPinX", "=Width*0.5")
        .cell("TxtPinY", "=-0.26")
        .cell("TxtWidth", "=Width+0.9")
        .cell("TxtHeight", "=0.5")
        .cell(names::VERTICAL_ALIGN, "0")
}

fn rounded(b: B, r: &str) -> B {
    b.cell("User.r", r).geom(
        &[
            (MoveTo, &["=User.r", "0"]),
            (LineTo, &["=Width-User.r", "0"]),
            (ArcTo, &["=Width", "=User.r", "=-User.r*0.2929"]),
            (LineTo, &["=Width", "=Height-User.r"]),
            (ArcTo, &["=Width-User.r", "=Height", "=-User.r*0.2929"]),
            (LineTo, &["=User.r", "=Height"]),
            (ArcTo, &["0", "=Height-User.r", "=-User.r*0.2929"]),
            (LineTo, &["0", "=User.r"]),
            (ArcTo, &["=User.r", "0", "=-User.r*0.2929"]),
        ],
        false,
    )
}

fn flowchart() -> Vec<Master> {
    let s = "flowchart";
    vec![
        master("flow.process", s, "Process", "Proceso", "process", 1.0, 0.75).rect().sides().kw(&["step", "paso", "action"]).done(),
        master("flow.decision", s, "Decision", "Decisión", "decision", 1.0, 0.75)
            .poly(&[(0.5, 0.0), (1.0, 0.5), (0.5, 1.0), (0.0, 0.5)], false)
            .sides()
            .kw(&["if", "si", "branch", "condición"])
            .done(),
        stadium(master("flow.terminator", s, "Start/End", "Inicio/Fin", "terminator", 1.0, 0.5))
            .sides()
            .kw(&["start", "end", "inicio", "fin"])
            .done(),
        master("flow.data", s, "Data", "Datos", "data", 1.0, 0.75)
            .poly(&[(0.2, 0.0), (1.0, 0.0), (0.8, 1.0), (0.0, 1.0)], false)
            .conns(&[(0.6, 1.0), (0.9, 0.5), (0.4, 0.0), (0.1, 0.5)])
            .kw(&["input", "output", "entrada", "salida"])
            .done(),
        master("flow.document", s, "Document", "Documento", "document", 1.0, 0.75)
            .geom(
                &[
                    (MoveTo, &["0", "=Height*0.12"]),
                    (RowKind::RelCubBezTo, &["1", "0.12", "0.35", "-0.15", "0.65", "0.38"]),
                    (LineTo, &["=Width", "=Height"]),
                    (LineTo, &["0", "=Height"]),
                    (LineTo, &["0", "=Height*0.12"]),
                ],
                false,
            )
            .sides()
            .kw(&["report", "informe"])
            .done(),
        master("flow.predefined", s, "Predefined process", "Proceso predefinido", "subprocess", 1.0, 0.75)
            .rect()
            .geom(&[(MoveTo, &["=Width*0.1", "0"]), (LineTo, &["=Width*0.1", "=Height"])], true)
            .geom(&[(MoveTo, &["=Width*0.9", "0"]), (LineTo, &["=Width*0.9", "=Height"])], true)
            .sides()
            .kw(&["subprocess", "subproceso"])
            .done(),
        master("flow.manualInput", s, "Manual input", "Entrada manual", "data", 1.0, 0.75)
            .poly(&[(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 0.7)], false)
            .sides()
            .done(),
        master("flow.preparation", s, "Preparation", "Preparación", "process", 1.0, 0.6)
            .poly(&[(0.0, 0.5), (0.2, 0.0), (0.8, 0.0), (1.0, 0.5), (0.8, 1.0), (0.2, 1.0)], false)
            .sides()
            .done(),
        master("flow.database", s, "Database", "Base de datos", "data", 0.8, 0.9)
            .geom(
                &[
                    (MoveTo, &["0", "=Height*0.85"]),
                    (LineTo, &["0", "=Height*0.15"]),
                    (RowKind::EllipticalArcTo, &["=Width", "=Height*0.15", "=Width*0.5", "0", "0", "=Height*0.15/(Width*0.5)"]),
                    (LineTo, &["=Width", "=Height*0.85"]),
                    (RowKind::EllipticalArcTo, &["0", "=Height*0.85", "=Width*0.5", "=Height", "0", "=Height*0.15/(Width*0.5)"]),
                ],
                false,
            )
            .geom(
                &[
                    (MoveTo, &["0", "=Height*0.85"]),
                    (RowKind::EllipticalArcTo, &["=Width", "=Height*0.85", "=Width*0.5", "=Height*0.7", "0", "=Height*0.15/(Width*0.5)"]),
                ],
                true,
            )
            .sides()
            .kw(&["db", "storage", "almacenamiento"])
            .done(),
        master("flow.onPage", s, "On-page reference", "Referencia en página", "reference", 0.4, 0.4).ellipse().sides().done(),
        master("flow.offPage", s, "Off-page reference", "Referencia a otra página", "reference", 0.5, 0.5)
            .poly(&[(0.0, 1.0), (1.0, 1.0), (1.0, 0.35), (0.5, 0.0), (0.0, 0.35)], false)
            .sides()
            .done(),
        master("flow.delay", s, "Delay", "Retraso", "process", 1.0, 0.6)
            .geom(
                &[
                    (MoveTo, &["0", "0"]),
                    (LineTo, &["=Width-Height*0.5", "0"]),
                    (ArcTo, &["=Width-Height*0.5", "=Height", "=-Height*0.5"]),
                    (LineTo, &["0", "=Height"]),
                    (LineTo, &["0", "0"]),
                ],
                false,
            )
            .sides()
            .done(),
    ]
}

fn basic() -> Vec<Master> {
    let s = "basic";
    vec![
        master("basic.rectangle", s, "Rectangle", "Rectángulo", "", 1.0, 0.75).rect().sides().kw(&["box", "caja"]).done(),
        rounded(master("basic.roundedRectangle", s, "Rounded rectangle", "Rectángulo redondeado", "", 1.0, 0.75), "=MIN(Width,Height)*0.15")
            .sides()
            .done(),
        master("basic.square", s, "Square", "Cuadrado", "", 0.75, 0.75).rect().sides().cell(names::LOCK_HEIGHT, "1").done(),
        master("basic.ellipse", s, "Ellipse", "Elipse", "", 1.0, 0.75).ellipse().sides().kw(&["oval", "óvalo"]).done(),
        master("basic.circle", s, "Circle", "Círculo", "", 0.75, 0.75).ellipse().sides().done(),
        master("basic.triangle", s, "Triangle", "Triángulo", "", 1.0, 0.85).poly(&[(0.0, 0.0), (1.0, 0.0), (0.5, 1.0)], false).sides().done(),
        master("basic.pentagon", s, "Pentagon", "Pentágono", "", 1.0, 0.95)
            .poly(&[(0.19, 0.0), (0.81, 0.0), (1.0, 0.62), (0.5, 1.0), (0.0, 0.62)], false)
            .sides()
            .done(),
        master("basic.hexagon", s, "Hexagon", "Hexágono", "", 1.0, 0.87)
            .poly(&[(0.25, 0.0), (0.75, 0.0), (1.0, 0.5), (0.75, 1.0), (0.25, 1.0), (0.0, 0.5)], false)
            .sides()
            .done(),
        master("basic.star", s, "Star", "Estrella", "", 1.0, 0.95)
            .poly(
                &[
                    (0.5, 1.0),
                    (0.62, 0.65),
                    (1.0, 0.65),
                    (0.69, 0.42),
                    (0.81, 0.05),
                    (0.5, 0.28),
                    (0.19, 0.05),
                    (0.31, 0.42),
                    (0.0, 0.65),
                    (0.38, 0.65),
                ],
                false,
            )
            .sides()
            .done(),
        // A parametric block arrow: the handle moves the head start (X) and the shaft thickness (Y).
        master("basic.arrowRight", s, "Block arrow", "Flecha de bloque", "", 1.5, 0.75)
            .control("=Width*0.65", "=Height*0.75")
            .geom(
                &[
                    (MoveTo, &["0", "=Height-Controls.Y1"]),
                    (LineTo, &["=Controls.X1", "=Height-Controls.Y1"]),
                    (LineTo, &["=Controls.X1", "0"]),
                    (LineTo, &["=Width", "=Height*0.5"]),
                    (LineTo, &["=Controls.X1", "=Height"]),
                    (LineTo, &["=Controls.X1", "=Controls.Y1"]),
                    (LineTo, &["0", "=Controls.Y1"]),
                    (LineTo, &["0", "=Height-Controls.Y1"]),
                ],
                false,
            )
            .conns(&[(0.0, 0.5), (1.0, 0.5)])
            .kw(&["arrow", "flecha"])
            .done(),
        master("basic.text", s, "Text", "Texto", "text", 1.0, 0.3)
            .kind(ShapeKind::Text)
            .cell(names::LINE_PATTERN, "0")
            .cell(names::FILL_PATTERN, "0")
            .text("Texto")
            .done(),
        master("basic.callout", s, "Callout", "Globo", "note", 1.5, 0.8)
            .poly(&[(0.0, 0.25), (0.15, 0.25), (0.05, 0.0), (0.35, 0.25), (1.0, 0.25), (1.0, 1.0), (0.0, 1.0)], false)
            // Inside the box, not over its tail.
            .cell("TxtPinX", "=Width*0.5")
            .cell("TxtPinY", "=Height*0.625")
            .cell("TxtWidth", "=Width")
            .cell("TxtHeight", "=Height*0.75")
            .cell(names::FILL_FOREGND, "#FFF6D5")
            .text("Nota")
            .kw(&["callout", "globo", "nota", "annotation"])
            .done(),
        master("basic.line", s, "Line", "Línea", "", 1.0, 0.0).kind(ShapeKind::Connector).cell(names::ROUTE_STYLE, "2").done(),
        master("basic.connector", s, "Dynamic connector", "Conector dinámico", "edge", 1.0, 0.0)
            .kind(ShapeKind::Connector)
            .cell(names::END_ARROW, "1")
            .cell(names::ROUTE_STYLE, "1")
            .kw(&["arrow", "edge", "flecha", "conector"])
            .done(),
        master("basic.curvedConnector", s, "Curved connector", "Conector curvo", "edge", 1.0, 0.0)
            .kind(ShapeKind::Connector)
            .cell(names::END_ARROW, "1")
            .cell(names::ROUTE_STYLE, "3")
            .done(),
    ]
}

/// A vertical header band on the left (lanes, pools): the text runs up the band.
fn header_band(b: B, band: &str) -> B {
    b.cell("TxtPinX", &format!("={band}*0.5"))
        .cell("TxtPinY", "=Height*0.5")
        .cell("TxtWidth", "=Height")
        .cell("TxtHeight", band)
        .cell(names::TXT_ANGLE, "1.5707963267948966")
}

fn containers() -> Vec<Master> {
    let s = "containers";
    vec![
        master("container.plain", s, "Container", "Contenedor", "container", 4.0, 3.0)
            .container(ContainerKind::Plain)
            .rect()
            .cell(names::FILL_FOREGND, "#F3F6FA")
            .cell(names::VERTICAL_ALIGN, "0")
            .text("Contenedor")
            .done(),
        header_band(master("container.swimlane", s, "Swimlane", "Carril", "lane", 6.0, 1.5), "0.35")
            .container(ContainerKind::Swimlane)
            .rect()
            .geom(&[(MoveTo, &["=0.35", "0"]), (LineTo, &["=0.35", "=Height"])], true)
            .cell(names::FILL_FOREGND, "#F7F9FC")
            .text("Carril")
            .done(),
        master("container.list", s, "List", "Lista", "list", 2.0, 3.0)
            .container(ContainerKind::List)
            .rect()
            .cell(names::VERTICAL_ALIGN, "0")
            .text("Lista")
            .done(),
        header_band(master("bpmn.pool", "bpmn", "Pool", "Grupo (pool)", "pool", 7.0, 2.5), "0.4")
            .container(ContainerKind::Pool)
            .rect()
            .geom(&[(MoveTo, &["=0.4", "0"]), (LineTo, &["=0.4", "=Height"])], true)
            .text("Participante")
            .done(),
    ]
}

fn bpmn() -> Vec<Master> {
    let s = "bpmn";
    let event = |id: &str, name: &str, es: &str, role: &str, weight: &str| {
        under(master(id, s, name, es, role, 0.45, 0.45)).ellipse().sides().cell(names::LINE_WEIGHT, weight).done()
    };
    vec![
        rounded(master("bpmn.task", s, "Task", "Tarea", "task", 1.2, 0.8), "=MIN(Width,Height)*0.12").sides().kw(&["activity", "actividad"]).done(),
        rounded(master("bpmn.subprocess", s, "Collapsed sub-process", "Subproceso contraído", "subprocess", 1.2, 0.8), "=MIN(Width,Height)*0.12")
            .geom(
                &[
                    (MoveTo, &["=Width*0.5-0.08", "0.04"]),
                    (LineTo, &["=Width*0.5+0.08", "0.04"]),
                    (LineTo, &["=Width*0.5+0.08", "0.2"]),
                    (LineTo, &["=Width*0.5-0.08", "0.2"]),
                    (LineTo, &["=Width*0.5-0.08", "0.04"]),
                    (MoveTo, &["=Width*0.5", "0.06"]),
                    (LineTo, &["=Width*0.5", "0.18"]),
                    (MoveTo, &["=Width*0.5-0.06", "0.12"]),
                    (LineTo, &["=Width*0.5+0.06", "0.12"]),
                ],
                true,
            )
            .sides()
            .done(),
        event("bpmn.startEvent", "Start event", "Evento de inicio", "start", "0.01"),
        event("bpmn.endEvent", "End event", "Evento de fin", "end", "0.04"),
        under(master("bpmn.intermediateEvent", s, "Intermediate event", "Evento intermedio", "event", 0.45, 0.45))
            .ellipse()
            .geom(&[(RowKind::Ellipse, &["=Width*0.5", "=Height*0.5", "=Width*0.9", "=Height*0.5", "=Width*0.5", "=Height*0.9"])], true)
            .sides()
            .done(),
        under(master("bpmn.exclusiveGateway", s, "Exclusive gateway", "Compuerta exclusiva", "gateway", 0.6, 0.6))
            .poly(&[(0.5, 0.0), (1.0, 0.5), (0.5, 1.0), (0.0, 0.5)], false)
            .geom(
                &[
                    (MoveTo, &["=Width*0.36", "=Height*0.36"]),
                    (LineTo, &["=Width*0.64", "=Height*0.64"]),
                    (MoveTo, &["=Width*0.36", "=Height*0.64"]),
                    (LineTo, &["=Width*0.64", "=Height*0.36"]),
                ],
                true,
            )
            .sides()
            .kw(&["xor"])
            .done(),
        under(master("bpmn.parallelGateway", s, "Parallel gateway", "Compuerta paralela", "gateway", 0.6, 0.6))
            .poly(&[(0.5, 0.0), (1.0, 0.5), (0.5, 1.0), (0.0, 0.5)], false)
            .geom(
                &[
                    (MoveTo, &["=Width*0.5", "=Height*0.3"]),
                    (LineTo, &["=Width*0.5", "=Height*0.7"]),
                    (MoveTo, &["=Width*0.3", "=Height*0.5"]),
                    (LineTo, &["=Width*0.7", "=Height*0.5"]),
                ],
                true,
            )
            .sides()
            .kw(&["and", "fork", "join"])
            .done(),
        under(master("bpmn.dataObject", s, "Data object", "Objeto de datos", "data", 0.5, 0.65))
            .poly(&[(0.0, 0.0), (1.0, 0.0), (1.0, 0.75), (0.75, 1.0), (0.0, 1.0)], false)
            .sides()
            .done(),
        under(master("bpmn.inclusiveGateway", s, "Inclusive gateway", "Compuerta inclusiva", "gateway", 0.6, 0.6))
            .poly(&[(0.5, 0.0), (1.0, 0.5), (0.5, 1.0), (0.0, 0.5)], false)
            .geom(&[(RowKind::Ellipse, &["=Width*0.5", "=Height*0.5", "=Width*0.72", "=Height*0.5", "=Width*0.5", "=Height*0.72"])], true)
            .sides()
            .kw(&["or"])
            .done(),
        under(master("bpmn.eventGateway", s, "Event-based gateway", "Compuerta basada en eventos", "gateway", 0.6, 0.6))
            .poly(&[(0.5, 0.0), (1.0, 0.5), (0.5, 1.0), (0.0, 0.5)], false)
            .geom(&[(RowKind::Ellipse, &["=Width*0.5", "=Height*0.5", "=Width*0.75", "=Height*0.5", "=Width*0.5", "=Height*0.75"])], true)
            .geom(&[(RowKind::Ellipse, &["=Width*0.5", "=Height*0.5", "=Width*0.7", "=Height*0.5", "=Width*0.5", "=Height*0.7"])], true)
            .geom(
                &[
                    (MoveTo, &["=Width*0.5", "=Height*0.62"]),
                    (LineTo, &["=Width*0.61", "=Height*0.54"]),
                    (LineTo, &["=Width*0.57", "=Height*0.41"]),
                    (LineTo, &["=Width*0.43", "=Height*0.41"]),
                    (LineTo, &["=Width*0.39", "=Height*0.54"]),
                    (LineTo, &["=Width*0.5", "=Height*0.62"]),
                ],
                true,
            )
            .sides()
            .done(),
        under(master("bpmn.complexGateway", s, "Complex gateway", "Compuerta compleja", "gateway", 0.6, 0.6))
            .poly(&[(0.5, 0.0), (1.0, 0.5), (0.5, 1.0), (0.0, 0.5)], false)
            .geom(
                &[
                    (MoveTo, &["=Width*0.5", "=Height*0.3"]),
                    (LineTo, &["=Width*0.5", "=Height*0.7"]),
                    (MoveTo, &["=Width*0.3", "=Height*0.5"]),
                    (LineTo, &["=Width*0.7", "=Height*0.5"]),
                    (MoveTo, &["=Width*0.36", "=Height*0.36"]),
                    (LineTo, &["=Width*0.64", "=Height*0.64"]),
                    (MoveTo, &["=Width*0.36", "=Height*0.64"]),
                    (LineTo, &["=Width*0.64", "=Height*0.36"]),
                ],
                true,
            )
            .sides()
            .done(),
        under(master("bpmn.timerEvent", s, "Timer event", "Evento de temporizador", "event", 0.45, 0.45))
            .ellipse()
            .geom(&[(RowKind::Ellipse, &["=Width*0.5", "=Height*0.5", "=Width*0.9", "=Height*0.5", "=Width*0.5", "=Height*0.9"])], true)
            .geom(&[(RowKind::Ellipse, &["=Width*0.5", "=Height*0.5", "=Width*0.78", "=Height*0.5", "=Width*0.5", "=Height*0.78"])], true)
            .geom(
                &[(MoveTo, &["=Width*0.5", "=Height*0.72"]), (LineTo, &["=Width*0.5", "=Height*0.5"]), (LineTo, &["=Width*0.66", "=Height*0.5"])],
                true,
            )
            .sides()
            .kw(&["clock", "reloj", "time"])
            .done(),
        under(master("bpmn.messageEvent", s, "Message event", "Evento de mensaje", "event", 0.45, 0.45))
            .ellipse()
            .geom(
                &[
                    (MoveTo, &["=Width*0.27", "=Height*0.34"]),
                    (LineTo, &["=Width*0.73", "=Height*0.34"]),
                    (LineTo, &["=Width*0.73", "=Height*0.66"]),
                    (LineTo, &["=Width*0.27", "=Height*0.66"]),
                    (LineTo, &["=Width*0.27", "=Height*0.34"]),
                    (MoveTo, &["=Width*0.27", "=Height*0.66"]),
                    (LineTo, &["=Width*0.5", "=Height*0.48"]),
                    (LineTo, &["=Width*0.73", "=Height*0.66"]),
                ],
                true,
            )
            .sides()
            .kw(&["mail", "correo", "envelope"])
            .done(),
        under(master("bpmn.errorEndEvent", s, "Error end event", "Evento de fin con error", "end", 0.45, 0.45))
            .ellipse()
            .cell(names::LINE_WEIGHT, "0.04")
            .geom(
                &[
                    (MoveTo, &["=Width*0.3", "=Height*0.28"]),
                    (LineTo, &["=Width*0.42", "=Height*0.62"]),
                    (LineTo, &["=Width*0.56", "=Height*0.44"]),
                    (LineTo, &["=Width*0.7", "=Height*0.74"]),
                ],
                true,
            )
            .sides()
            .done(),
        rounded(master("bpmn.callActivity", s, "Call activity", "Actividad de llamada", "subprocess", 1.2, 0.8), "=MIN(Width,Height)*0.12")
            .cell(names::LINE_WEIGHT, "0.04")
            .sides()
            .done(),
        under(master("bpmn.dataStore", s, "Data store", "Almacén de datos", "data", 0.7, 0.6))
            .geom(
                &[
                    (MoveTo, &["0", "=Height*0.85"]),
                    (LineTo, &["0", "=Height*0.15"]),
                    (RowKind::EllipticalArcTo, &["=Width", "=Height*0.15", "=Width*0.5", "0", "0", "=Width/(Height*0.3)"]),
                    (LineTo, &["=Width", "=Height*0.85"]),
                    (RowKind::EllipticalArcTo, &["0", "=Height*0.85", "=Width*0.5", "=Height", "0", "=Width/(Height*0.3)"]),
                ],
                false,
            )
            .geom(
                &[
                    (MoveTo, &["0", "=Height*0.85"]),
                    (RowKind::EllipticalArcTo, &["=Width", "=Height*0.85", "=Width*0.5", "=Height*0.7", "0", "=Width/(Height*0.3)"]),
                ],
                true,
            )
            .sides()
            .kw(&["database", "base de datos"])
            .done(),
        master("bpmn.annotation", s, "Text annotation", "Anotación de texto", "note", 1.2, 0.6)
            .geom(&[(MoveTo, &["0.15", "0"]), (LineTo, &["0", "0"]), (LineTo, &["0", "=Height"]), (LineTo, &["0.15", "=Height"])], true)
            .cell(names::FILL_PATTERN, "0")
            .cell(names::LINE_PATTERN, "1")
            .cell(names::PARA_HORZ_ALIGN, "0")
            .text("Anotación")
            .done(),
        rounded(master("bpmn.group", s, "Group", "Grupo", "group", 2.0, 1.5), "0.1")
            .cell(names::FILL_PATTERN, "0")
            .cell(names::LINE_PATTERN, "4")
            .done(),
        master("bpmn.association", s, "Association", "Asociación", "edge", 1.0, 0.0).kind(ShapeKind::Connector).cell(names::LINE_PATTERN, "3").done(),
        master("bpmn.sequenceFlow", s, "Sequence flow", "Flujo de secuencia", "edge", 1.0, 0.0)
            .kind(ShapeKind::Connector)
            .cell(names::END_ARROW, "1")
            .done(),
        master("bpmn.messageFlow", s, "Message flow", "Flujo de mensaje", "message", 1.0, 0.0)
            .kind(ShapeKind::Connector)
            .cell(names::END_ARROW, "2")
            .cell(names::LINE_PATTERN, "2")
            .done(),
    ]
}

fn uml() -> Vec<Master> {
    let s = "uml";
    vec![
        master("uml.class", s, "Class", "Clase", "class", 1.6, 1.2)
            .rect()
            .geom(&[(MoveTo, &["0", "=Height-0.3"]), (LineTo, &["=Width", "=Height-0.3"])], true)
            .geom(&[(MoveTo, &["0", "=Height*0.4"]), (LineTo, &["=Width", "=Height*0.4"])], true)
            .cell(names::VERTICAL_ALIGN, "0")
            .text("Clase")
            .sides()
            .done(),
        master("uml.interface", s, "Interface", "Interfaz", "class", 1.6, 0.9)
            .rect()
            .geom(&[(MoveTo, &["0", "=Height-0.4"]), (LineTo, &["=Width", "=Height-0.4"])], true)
            .cell(names::VERTICAL_ALIGN, "0")
            .text("«interface»\nInterfaz")
            .sides()
            .done(),
        master("uml.actor", s, "Actor", "Actor", "actor", 0.5, 1.0)
            .geom(&[(RowKind::Ellipse, &["=Width*0.5", "=Height*0.85", "=Width*0.68", "=Height*0.85", "=Width*0.5", "=Height"])], false)
            .geom(
                &[
                    (MoveTo, &["=Width*0.5", "=Height*0.7"]),
                    (LineTo, &["=Width*0.5", "=Height*0.35"]),
                    (LineTo, &["0", "0"]),
                    (MoveTo, &["=Width*0.5", "=Height*0.35"]),
                    (LineTo, &["=Width", "0"]),
                    (MoveTo, &["0", "=Height*0.55"]),
                    (LineTo, &["=Width", "=Height*0.55"]),
                ],
                true,
            )
            .cell(names::VERTICAL_ALIGN, "2")
            .sides()
            .done(),
        master("uml.useCase", s, "Use case", "Caso de uso", "usecase", 1.4, 0.7).ellipse().sides().done(),
        master("uml.note", s, "Note", "Nota", "note", 1.2, 0.8)
            .poly(&[(0.0, 0.0), (1.0, 0.0), (1.0, 0.8), (0.82, 1.0), (0.0, 1.0)], false)
            .cell(names::FILL_FOREGND, "#FFF8D6")
            .sides()
            .done(),
        master("uml.component", s, "Component", "Componente", "component", 1.4, 0.9)
            .rect()
            .geom(
                &[
                    (MoveTo, &["=Width-0.3", "=Height-0.1"]),
                    (LineTo, &["=Width-0.1", "=Height-0.1"]),
                    (LineTo, &["=Width-0.1", "=Height-0.3"]),
                    (LineTo, &["=Width-0.3", "=Height-0.3"]),
                    (LineTo, &["=Width-0.3", "=Height-0.1"]),
                ],
                true,
            )
            .sides()
            .done(),
        rounded(master("uml.state", s, "State", "Estado", "state", 1.2, 0.7), "=MIN(Width,Height)*0.3").sides().done(),
        master("uml.initial", s, "Initial state", "Estado inicial", "start", 0.3, 0.3).ellipse().cell(names::FILL_FOREGND, "#1B1F24").sides().done(),
        master("uml.final", s, "Final state", "Estado final", "end", 0.35, 0.35)
            .ellipse()
            .geom(&[(RowKind::Ellipse, &["=Width*0.5", "=Height*0.5", "=Width*0.8", "=Height*0.5", "=Width*0.5", "=Height*0.8"])], false)
            .sides()
            .done(),
        master("uml.lifeline", s, "Lifeline", "Línea de vida", "lifeline", 1.2, 4.0)
            .geom(
                &[
                    (MoveTo, &["0", "=Height-0.5"]),
                    (LineTo, &["=Width", "=Height-0.5"]),
                    (LineTo, &["=Width", "=Height"]),
                    (LineTo, &["0", "=Height"]),
                    (LineTo, &["0", "=Height-0.5"]),
                ],
                false,
            )
            .geom(&[(MoveTo, &["=Width*0.5", "=Height-0.5"]), (LineTo, &["=Width*0.5", "0"])], true)
            .cell(names::LINE_PATTERN, "1")
            .cell(names::VERTICAL_ALIGN, "0")
            .conns(&[(0.5, 1.0), (0.5, 0.75), (0.5, 0.5), (0.5, 0.25), (0.5, 0.0)])
            .done(),
        master("uml.package", s, "Package", "Paquete", "package", 1.6, 1.1)
            .poly(&[(0.0, 0.0), (1.0, 0.0), (1.0, 0.82), (0.0, 0.82)], false)
            .poly(&[(0.0, 0.82), (0.4, 0.82), (0.4, 1.0), (0.0, 1.0)], false)
            .sides()
            .done(),
        master("uml.association", s, "Association", "Asociación", "edge", 1.0, 0.0).kind(ShapeKind::Connector).done(),
        master("uml.inheritance", s, "Generalization", "Generalización", "inherits", 1.0, 0.0)
            .kind(ShapeKind::Connector)
            .cell(names::END_ARROW, "3")
            .done(),
        master("uml.dependency", s, "Dependency", "Dependencia", "depends", 1.0, 0.0)
            .kind(ShapeKind::Connector)
            .cell(names::END_ARROW, "1")
            .cell(names::LINE_PATTERN, "2")
            .done(),
        master("uml.enumeration", s, "Enumeration", "Enumeración", "class", 1.4, 1.1)
            .rect()
            .geom(&[(MoveTo, &["0", "=Height-0.5"]), (LineTo, &["=Width", "=Height-0.5"])], true)
            .cell(names::VERTICAL_ALIGN, "0")
            .text("«enumeration»\nEnum")
            .sides()
            .done(),
        master("uml.object", s, "Object", "Objeto", "class", 1.4, 0.6).rect().text("objeto : Clase").sides().done(),
        master("uml.node", s, "Node", "Nodo", "node", 1.4, 1.0)
            .poly(&[(0.0, 0.0), (0.85, 0.0), (0.85, 0.85), (0.0, 0.85)], false)
            .poly(&[(0.0, 0.85), (0.15, 1.0), (1.0, 1.0), (0.85, 0.85)], false)
            .poly(&[(0.85, 0.0), (1.0, 0.15), (1.0, 1.0), (0.85, 0.85)], false)
            .sides()
            .kw(&["server", "servidor", "deployment", "despliegue"])
            .done(),
        master("uml.artifact", s, "Artifact", "Artefacto", "artifact", 1.2, 0.7)
            .rect()
            .geom(
                &[(MoveTo, &["=Width-0.25", "=Height-0.08"]), (LineTo, &["=Width-0.25", "=Height-0.32"]), (LineTo, &["=Width-0.08", "=Height-0.32"])],
                true,
            )
            .text("«artifact»\narchivo")
            .sides()
            .done(),
        rounded(master("uml.action", s, "Action", "Acción", "process", 1.2, 0.6), "=MIN(Width,Height)*0.4")
            .sides()
            .kw(&["activity", "actividad"])
            .done(),
        master("uml.decision", s, "Decision / merge", "Decisión / fusión", "decision", 0.5, 0.5)
            .poly(&[(0.5, 0.0), (1.0, 0.5), (0.5, 1.0), (0.0, 0.5)], false)
            .sides()
            .done(),
        master("uml.fork", s, "Fork / join", "Bifurcación / unión", "fork", 1.5, 0.08)
            .rect()
            .cell(names::FILL_FOREGND, "#000000")
            .conns(&[(0.25, 0.0), (0.5, 0.0), (0.75, 0.0), (0.25, 1.0), (0.5, 1.0), (0.75, 1.0)])
            .done(),
        master("uml.activation", s, "Activation", "Activación", "activation", 0.15, 1.0).rect().cell(names::FILL_FOREGND, "#FFFFFF").sides().done(),
        master("uml.composition", s, "Composition", "Composición", "edge", 1.0, 0.0).kind(ShapeKind::Connector).cell("BeginArrow", "7").done(),
        master("uml.aggregation", s, "Aggregation", "Agregación", "edge", 1.0, 0.0).kind(ShapeKind::Connector).cell("BeginArrow", "6").done(),
        master("uml.realization", s, "Realization", "Realización", "inherits", 1.0, 0.0)
            .kind(ShapeKind::Connector)
            .cell(names::END_ARROW, "3")
            .cell(names::LINE_PATTERN, "2")
            .done(),
        master("uml.message", s, "Message", "Mensaje", "message", 1.0, 0.0)
            .kind(ShapeKind::Connector)
            .cell(names::END_ARROW, "4")
            .cell(names::ROUTE_STYLE, "2")
            .done(),
    ]
}

fn er() -> Vec<Master> {
    let s = "er";
    vec![
        master("er.entity", s, "Entity (Chen)", "Entidad (Chen)", "entity", 1.2, 0.6).rect().sides().done(),
        master("er.weakEntity", s, "Weak entity", "Entidad débil", "entity", 1.2, 0.6)
            .rect()
            .poly(&[(0.05, 0.1), (0.95, 0.1), (0.95, 0.9), (0.05, 0.9)], true)
            .sides()
            .done(),
        master("er.attribute", s, "Attribute", "Atributo", "attribute", 1.0, 0.5).ellipse().sides().done(),
        master("er.relationship", s, "Relationship", "Relación", "relationship", 1.2, 0.7)
            .poly(&[(0.5, 0.0), (1.0, 0.5), (0.5, 1.0), (0.0, 0.5)], false)
            .sides()
            .done(),
        master("er.table", s, "Table (crow's foot)", "Tabla (pata de gallo)", "table", 1.8, 1.4)
            .rect()
            .geom(&[(MoveTo, &["0", "=Height-0.3"]), (LineTo, &["=Width", "=Height-0.3"])], true)
            .cell(names::VERTICAL_ALIGN, "0")
            .cell(names::PARA_HORZ_ALIGN, "0")
            .text("tabla")
            .conns(&[(0.0, 0.5), (1.0, 0.5), (0.5, 1.0), (0.5, 0.0)])
            .done(),
        master("er.oneToMany", s, "One to many", "Uno a muchos", "edge", 1.0, 0.0)
            .kind(ShapeKind::Connector)
            .cell(names::BEGIN_ARROW, "10")
            .cell(names::END_ARROW, "11")
            .done(),
    ]
}

fn org_mind() -> Vec<Master> {
    vec![
        rounded(master("org.position", "org", "Position", "Puesto", "position", 1.5, 0.7), "0.06")
            .cell(names::FILL_FOREGND, "#E8F0FA")
            .text("Nombre\nCargo")
            .sides()
            .kw(&["employee", "empleado", "manager"])
            .done(),
        rounded(master("mind.topic", "mindmap", "Topic", "Tema", "topic", 1.4, 0.55), "=Height*0.5")
            .cell(names::FILL_FOREGND, "#E6F4EA")
            .sides()
            .done(),
        rounded(master("mind.central", "mindmap", "Central topic", "Tema central", "central", 2.0, 0.9), "=Height*0.5")
            .cell(names::FILL_FOREGND, "#2F5D8A")
            .cell(names::CHAR_COLOR, "#FFFFFF")
            .sides()
            .done(),
        master("mind.branch", "mindmap", "Branch", "Rama", "edge", 1.0, 0.0)
            .kind(ShapeKind::Connector)
            .cell(names::ROUTE_STYLE, "3")
            .cell(names::LINE_WEIGHT, "0.025")
            .done(),
    ]
}

fn network() -> Vec<Master> {
    let s = "network";
    vec![
        under(master("net.server", s, "Server", "Servidor", "device", 0.6, 1.0))
            .rect()
            .geom(
                &[
                    (MoveTo, &["=Width*0.15", "=Height*0.75"]),
                    (LineTo, &["=Width*0.85", "=Height*0.75"]),
                    (MoveTo, &["=Width*0.15", "=Height*0.5"]),
                    (LineTo, &["=Width*0.85", "=Height*0.5"]),
                ],
                true,
            )
            .sides()
            .done(),
        under(master("net.workstation", s, "Workstation", "Estación de trabajo", "device", 0.9, 0.8))
            .poly(&[(0.0, 0.3), (1.0, 0.3), (1.0, 1.0), (0.0, 1.0)], false)
            .poly(&[(0.3, 0.0), (0.7, 0.0), (0.6, 0.3), (0.4, 0.3)], false)
            .sides()
            .done(),
        master("net.cloud", s, "Cloud", "Nube", "network", 1.4, 0.9)
            .geom(
                &[
                    (MoveTo, &["=Width*0.2", "0"]),
                    (LineTo, &["=Width*0.8", "0"]),
                    (ArcTo, &["=Width*0.85", "=Height*0.53", "=-Width*0.12"]),
                    (ArcTo, &["=Width*0.5", "=Height*0.82", "=-Width*0.15"]),
                    (ArcTo, &["=Width*0.15", "=Height*0.47", "=-Width*0.13"]),
                    (ArcTo, &["=Width*0.2", "0", "=-Width*0.1"]),
                ],
                false,
            )
            .sides()
            .kw(&["internet"])
            .done(),
        under(master("net.router", s, "Router", "Enrutador", "device", 0.8, 0.5))
            .ellipse()
            .geom(&[(MoveTo, &["=Width*0.25", "=Height*0.5"]), (LineTo, &["=Width*0.75", "=Height*0.5"])], true)
            .sides()
            .done(),
        under(master("net.firewall", s, "Firewall", "Cortafuegos", "device", 0.8, 0.8))
            .rect()
            .geom(
                &[
                    (MoveTo, &["0", "=Height*0.33"]),
                    (LineTo, &["=Width", "=Height*0.33"]),
                    (MoveTo, &["0", "=Height*0.66"]),
                    (LineTo, &["=Width", "=Height*0.66"]),
                ],
                true,
            )
            .cell(names::FILL_FOREGND, "#F6D7CF")
            .sides()
            .done(),
        master("block.block", "blocks", "Block", "Bloque", "block", 1.2, 0.8).rect().sides().done(),
        master("timeline.milestone", "timeline", "Milestone", "Hito", "milestone", 0.4, 0.4)
            .poly(&[(0.5, 0.0), (1.0, 0.5), (0.5, 1.0), (0.0, 0.5)], false)
            .sides()
            .done(),
        master("timeline.bar", "timeline", "Timeline", "Escala de tiempo", "timeline", 6.0, 0.25).rect().cell(names::FILL_FOREGND, "#2F5D8A").done(),
    ]
}

fn plans() -> Vec<Master> {
    let s = "floorplan";
    vec![
        master("plan.wall", s, "Wall", "Muro", "wall", 3.0, 0.15).rect().cell(names::FILL_FOREGND, "#B9B4AA").done(),
        master("plan.door", s, "Door", "Puerta", "door", 0.9, 0.9)
            .geom(&[(MoveTo, &["0", "0"]), (LineTo, &["0", "=Height"]), (ArcTo, &["=Width", "0", "=-Width*0.2929"])], true)
            .done(),
        master("plan.window", s, "Window", "Ventana", "window", 1.0, 0.15)
            .rect()
            .geom(&[(MoveTo, &["0", "=Height*0.5"]), (LineTo, &["=Width", "=Height*0.5"])], true)
            .done(),
        master("plan.table", s, "Table", "Mesa", "furniture", 1.2, 0.8).rect().done(),
        master("plan.chair", s, "Chair", "Silla", "furniture", 0.45, 0.45)
            .rect()
            .poly(&[(0.0, 0.8), (1.0, 0.8), (1.0, 1.0), (0.0, 1.0)], false)
            .done(),
        master("iec.resistor", "electrical", "Resistor", "Resistencia", "component", 1.0, 0.25)
            .geom(
                &[
                    (MoveTo, &["0", "=Height*0.5"]),
                    (LineTo, &["=Width*0.25", "=Height*0.5"]),
                    (MoveTo, &["=Width*0.75", "=Height*0.5"]),
                    (LineTo, &["=Width", "=Height*0.5"]),
                ],
                true,
            )
            .poly(&[(0.25, 0.0), (0.75, 0.0), (0.75, 1.0), (0.25, 1.0)], false)
            .conns(&[(0.0, 0.5), (1.0, 0.5)])
            .done(),
        master("iec.capacitor", "electrical", "Capacitor", "Condensador", "component", 0.8, 0.5)
            .geom(
                &[
                    (MoveTo, &["0", "=Height*0.5"]),
                    (LineTo, &["=Width*0.45", "=Height*0.5"]),
                    (MoveTo, &["=Width*0.45", "0"]),
                    (LineTo, &["=Width*0.45", "=Height"]),
                    (MoveTo, &["=Width*0.55", "0"]),
                    (LineTo, &["=Width*0.55", "=Height"]),
                    (MoveTo, &["=Width*0.55", "=Height*0.5"]),
                    (LineTo, &["=Width", "=Height*0.5"]),
                ],
                true,
            )
            .conns(&[(0.0, 0.5), (1.0, 0.5)])
            .done(),
        master("iec.ground", "electrical", "Ground", "Tierra", "component", 0.5, 0.5)
            .geom(
                &[
                    (MoveTo, &["=Width*0.5", "=Height"]),
                    (LineTo, &["=Width*0.5", "=Height*0.5"]),
                    (MoveTo, &["0", "=Height*0.5"]),
                    (LineTo, &["=Width", "=Height*0.5"]),
                    (MoveTo, &["=Width*0.2", "=Height*0.3"]),
                    (LineTo, &["=Width*0.8", "=Height*0.3"]),
                    (MoveTo, &["=Width*0.4", "=Height*0.1"]),
                    (LineTo, &["=Width*0.6", "=Height*0.1"]),
                ],
                true,
            )
            .conns(&[(0.5, 1.0)])
            .done(),
    ]
}

fn whiteboard() -> Vec<Master> {
    let s = "whiteboard";
    vec![
        master("board.sticky", s, "Sticky note", "Nota adhesiva", "sticky", 1.5, 1.5)
            .kind(ShapeKind::Sticky)
            .rect()
            .cell(names::FILL_FOREGND, "#FFE98A")
            .cell(names::LINE_PATTERN, "0")
            .kw(&["post-it", "nota", "idea"])
            .done(),
        master("board.frame", s, "Frame", "Marco", "frame", 8.0, 4.5)
            .kind(ShapeKind::Frame)
            .rect()
            .cell(names::FILL_FOREGND, "#FFFFFF")
            .cell(names::LINE_COLOR, "#9AA4B2")
            .cell(names::VERTICAL_ALIGN, "0")
            .cell(names::PARA_HORZ_ALIGN, "0")
            .text("Marco")
            .done(),
        rounded(master("board.card", s, "Card", "Tarjeta", "card", 2.2, 1.1), "0.06")
            .kind(ShapeKind::Card)
            .cell(names::FILL_FOREGND, "#FFFFFF")
            .cell(names::PARA_HORZ_ALIGN, "0")
            .cell(names::VERTICAL_ALIGN, "0")
            .sides()
            .done(),
        master("board.ink", s, "Pen stroke", "Trazo", "ink", 1.0, 1.0)
            .kind(ShapeKind::Ink)
            .cell(names::LINE_WEIGHT, "0.03")
            .cell(names::FILL_PATTERN, "0")
            .done(),
    ]
}

/// The basic shapes a gallery shows first, in this order; the rest follow as they were defined.
const FIRST: &[&str] = &[
    "basic.rectangle",
    "basic.square",
    "basic.circle",
    "basic.ellipse",
    "basic.rightTriangle",
    "basic.triangle",
    "basic.turnedTriangle",
    "basic.pentagon",
    "basic.hexagon",
    "basic.heptagon",
    "basic.octagon",
    "basic.decagon",
    "basic.cylinder",
    "basic.parallelogram",
    "basic.trapezoid",
    "basic.rhombus",
    "basic.cross",
    "basic.chevron",
    "basic.cube",
    "basic.drop",
    "basic.halfCircle",
    "basic.halfEllipse",
    "basic.cone",
    "basic.truncatedCone",
];

/// Where a master goes in its gallery (the person's own shapes, last).
pub fn place(id: &str) -> usize {
    use std::collections::HashMap;
    use std::sync::OnceLock;
    static PLACES: OnceLock<HashMap<String, usize>> = OnceLock::new();
    let places = PLACES.get_or_init(|| {
        let ids = all().into_iter().map(|m| m.id).filter(|id| !FIRST.contains(&id.as_str()));
        FIRST.iter().map(|f| f.to_string()).chain(ids).enumerate().map(|(i, id)| (id, i)).collect()
    });
    places.get(id).copied().unwrap_or(usize::MAX)
}

/// Every built-in master.
pub fn all() -> Vec<Master> {
    let mut v = Vec::new();
    v.extend(flowchart());
    v.extend(basic());
    v.extend(more::basic());
    v.extend(more::arrows());
    v.extend(more::decorative());
    v.extend(more::math());
    v.extend(containers());
    v.extend(bpmn());
    v.extend(uml());
    v.extend(er());
    v.extend(org_mind());
    v.extend(network());
    v.extend(plans());
    v.extend(whiteboard());
    v
}

/// Stencil ids with display names (English, Spanish).
pub const STENCILS: &[(&str, &str, &str)] = &[
    ("flowchart", "Basic flowchart", "Flujograma básico"),
    ("basic", "Basic shapes", "Formas básicas"),
    ("arrows", "Arrow shapes", "Formas de flecha"),
    ("decorative", "Decorative shapes", "Formas decorativas"),
    ("math", "Math and chart shapes", "Formas matemáticas y gráficos"),
    ("containers", "Containers and lanes", "Contenedores y carriles"),
    ("bpmn", "BPMN 2.0", "BPMN 2.0"),
    ("uml", "UML", "UML"),
    ("er", "Entity relationship", "Entidad-relación"),
    ("org", "Organization chart", "Organigrama"),
    ("mindmap", "Mind map", "Mapa mental"),
    ("network", "Network", "Redes"),
    ("blocks", "Blocks", "Bloques"),
    ("timeline", "Timeline", "Escala de tiempo"),
    ("floorplan", "Floor plan", "Planos"),
    ("electrical", "Electrical (IEC)", "Eléctrico (IEC)"),
    ("whiteboard", "Whiteboard", "Pizarra"),
    ("user", "My shapes", "Mis formas"),
];
