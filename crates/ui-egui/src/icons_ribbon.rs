//! Icons of the options added with the ribbon's redesign, drawn in code like the rest (20 × 20
//! units, y down).

use std::f32::consts::TAU;

use crate::icons::Pen;

/// Names of this section, for the gallery and its test.
pub(crate) const NAMES: &[&str] = &[
    "addWindow",
    "arcTool",
    "areaSelect",
    "arrangeWindows",
    "arrowBegin",
    "arrowEnd",
    "assignLayer",
    "autoAlign",
    "autoSize",
    "autoSpace",
    "backgrounds",
    "bullets",
    "cad",
    "callout",
    "cascade",
    "changeShape",
    "chart",
    "closeInk",
    "closePen",
    "colorWheel",
    "commentAdd",
    "compound",
    "configure",
    "connectionPoint",
    "dashes",
    "distributeH",
    "distributeV",
    "duplicate",
    "ellipseTool",
    "field",
    "fitWindow",
    "flipH",
    "flipV",
    "freeform",
    "help",
    "ignoreIssue",
    "importCustom",
    "importQuick",
    "indentLess",
    "indentMore",
    "inkToText",
    "justify",
    "lassoSelect",
    "learn",
    "legend",
    "lineTool",
    "linkExisting",
    "macroRecord",
    "narrower",
    "newDrawing",
    "newSubprocess",
    "noColor",
    "object",
    "offBreaks",
    "pageWidth",
    "paneEffects",
    "paneFill",
    "paneLine",
    "paneSize",
    "panesList",
    "pasteLink",
    "pasteSpecial",
    "quickAccess",
    "rectangleTool",
    "refreshAll",
    "reports",
    "rotateText",
    "roundCorner",
    "screenTip",
    "selectAll",
    "shapesBottom",
    "shapesCenter",
    "shapesLeft",
    "shapesMiddle",
    "shapesRight",
    "shapesTop",
    "smile",
    "spacing",
    "spelling",
    "spinLeft",
    "spinRight",
    "stages",
    "strike",
    "strokeWeight",
    "subFromSelection",
    "support",
    "switchWindows",
    "symbol",
    "synonyms",
    "textAlign",
    "textBlock",
    "turnCcw",
    "turnCw",
    "turnDown",
    "turnLeft",
    "turnRight",
    "turnUp",
    "ungroup",
    "valignBottom",
    "valignMiddle",
    "valignTop",
    "wider",
    "workflowCreate",
    "workflowExport",
    "workflowImport",
];

/// Part of a circle, from `a` to `b` turns.
fn arc(x: f32, y: f32, r: f32, a: f32, b: f32) -> Vec<(f32, f32)> {
    (0..=16)
        .map(|i| {
            let t = (a + (b - a) * i as f32 / 16.0) * TAU;
            (x + r * t.cos(), y - r * t.sin())
        })
        .collect()
}

/// An arrow head at (x, y) pointing along (dx, dy).
fn head(pen: &Pen, x: f32, y: f32, dx: f32, dy: f32, c: egui::Color32) {
    let s = 2.6;
    pen.line_c(&[(x - dx * s - dy * s, y - dy * s + dx * s), (x, y), (x - dx * s + dy * s, y - dy * s - dx * s)], c);
}

pub(crate) fn paint(pen: &Pen, name: &str) -> bool {
    format_pane(pen, name) || text(pen, name) || shapes(pen, name) || data(pen, name) || windows(pen, name) || rest(pen, name) || home(pen, name)
}

/// The controls of the Format Shape pane.
fn format_pane(pen: &Pen, name: &str) -> bool {
    let (c, a) = (pen.c, pen.a);
    // Mirrors a drawing made for the right or for below.
    let flip = |pts: &[(f32, f32)], on: bool| pts.iter().map(|p| if on { (20.0 - p.0, p.1) } else { *p }).collect::<Vec<_>>();
    match name {
        "paneFill" => {
            // A tilted pot pouring to the right.
            pen.fill(&[(3.6, 11.4), (15.0, 11.4), (9.0, 17.0)], a.gamma_multiply(0.45));
            pen.closed(&[(9.0, 4.0), (16.0, 10.8), (9.0, 17.2), (2.4, 10.8)], c);
            pen.line(&[(6.4, 6.4), (6.4, 3.4), (8.0, 2.0), (9.8, 3.2), (9.8, 8.0)]);
            pen.fill(&[(17.4, 11.6), (19.0, 14.6), (17.4, 16.4), (15.8, 14.6)], a);
        }
        "paneLine" => {
            pen.line(&[(10.0, 3.5), (3.0, 3.5), (3.0, 14.5), (13.0, 14.5)]);
            pen.closed(&[(7.0, 12.0), (8.0, 9.0), (15.4, 2.4), (17.6, 4.6), (10.0, 11.4)], a);
        }
        "paneEffects" => {
            pen.fill(&[(10.0, 3.0), (17.0, 8.2), (14.4, 15.0), (5.6, 15.0), (3.0, 8.2)], pen.tint());
            pen.closed(&[(10.0, 3.0), (17.0, 8.2), (14.4, 15.0), (5.6, 15.0), (3.0, 8.2)], a);
            pen.line_c(&[(5.6, 17.6), (14.4, 17.6)], c);
        }
        "paneSize" => {
            pen.line(&[(3.0, 6.0), (3.0, 18.0)]);
            pen.line(&[(1.6, 6.0), (4.4, 6.0)]);
            pen.line(&[(1.6, 18.0), (4.4, 18.0)]);
            pen.line(&[(6.5, 3.0), (18.5, 3.0)]);
            pen.line(&[(6.5, 1.6), (6.5, 4.4)]);
            pen.line(&[(18.5, 1.6), (18.5, 4.4)]);
            pen.rect(6.5, 6.5, 18.5, 18.0, a);
            pen.line_c(&[(12.5, 9.0), (12.5, 15.6)], a);
            pen.line_c(&[(9.2, 12.3), (15.8, 12.3)], a);
        }
        "compound" => {
            pen.frect(3.0, 5.0, 17.0, 6.6, c);
            pen.frect(3.0, 9.0, 17.0, 13.6, a);
        }
        "dashes" => {
            for (y, n, w) in [(5.0, 7, 1.0), (10.0, 5, 1.9), (15.0, 3, 3.6)] {
                let gap = 14.0 / n as f32;
                for i in 0..n {
                    let x = 3.0 + gap * i as f32;
                    pen.line_c(&[(x, y), (x + w, y)], if n == 5 { a } else { c });
                }
            }
        }
        "roundCorner" => pen.line(&[(2.5, 5.0), (8.0, 5.0), (11.2, 5.8), (13.8, 7.6), (15.4, 10.2), (16.0, 13.0), (16.0, 17.0)]),
        "arrowBegin" | "arrowEnd" => {
            let begin = name == "arrowBegin";
            for (y, both) in [(5.0, false), (10.0, true), (15.0, false)] {
                pen.line_c(&[(3.0, y), (17.0, y)], if both { c } else { a });
                let x = if begin { 3.0 } else { 17.0 };
                let d = if begin { 2.8 } else { -2.8 };
                pen.line_c(&[(x + d, y - 2.0), (x, y), (x + d, y + 2.0)], if both { c } else { a });
            }
        }
        "turnRight" | "turnLeft" => {
            let l = name == "turnLeft";
            pen.line_c(&[(10.0, 2.5), (10.0, 17.5)], c);
            pen.line_c(&flip(&[(4.0, 5.0), (3.2, 8.0), (4.4, 11.0), (8.0, 12.6), (17.0, 12.6)], l), a);
            pen.line_c(&flip(&[(13.8, 9.4), (17.0, 12.6), (13.8, 15.8)], l), a);
        }
        "turnDown" | "turnUp" => {
            let l = name == "turnUp";
            pen.line_c(&[(2.5, 10.0), (17.5, 10.0)], c);
            pen.line_c(&flip(&[(15.0, 4.0), (12.0, 3.2), (9.0, 4.4), (7.4, 8.0), (7.4, 17.0)], l), a);
            pen.line_c(&flip(&[(4.2, 13.8), (7.4, 17.0), (10.6, 13.8)], l), a);
        }
        "spinLeft" | "spinRight" => {
            let l = name == "spinRight";
            pen.circle(10.0, 10.0, 1.6, c);
            let turn: Vec<(f32, f32)> = (0..=14)
                .map(|i| {
                    let t = (150.0 - 20.0 * i as f32).to_radians();
                    (10.0 + 7.0 * t.cos(), 10.0 - 7.0 * t.sin())
                })
                .collect();
            pen.line_c(&flip(&turn, l), a);
            pen.line_c(&flip(&[(3.2, 2.6), (3.9, 6.5), (7.8, 6.0)], l), a);
        }
        "narrower" | "wider" => {
            let up = name == "wider";
            let y = |v: f32| if up { 20.0 - v } else { v };
            pen.line_c(&[(10.0, y(3.0)), (10.0, y(17.0))], a);
            pen.line_c(&[(5.0, y(12.0)), (10.0, y(17.0)), (15.0, y(12.0))], a);
        }
        _ => return false,
    }
    true
}

fn text(pen: &Pen, name: &str) -> bool {
    let (c, a) = (pen.c, pen.a);
    match name {
        "strike" => {
            pen.text(10.0, 10.0, 12.0, "ab", c, false);
            pen.line(&[(2.0, 11.0), (18.0, 11.0)]);
        }
        "valignTop" => {
            pen.lines(3.0, 17.0, &[3.0]);
            pen.lines(5.5, 14.5, &[7.0]);
            pen.lines(3.0, 17.0, &[11.0]);
        }
        "newDrawing" => {
            pen.circle(10.0, 10.0, 7.5, pen.c);
            pen.line(&[(10.0, 6.0), (10.0, 14.0)]);
            pen.line(&[(6.0, 10.0), (14.0, 10.0)]);
        }
        "textAlign" => {
            pen.rect(3.0, 3.0, 17.0, 17.0, pen.c);
            pen.line_c(&[(6.0, 8.0), (14.0, 8.0)], pen.a);
            pen.line_c(&[(6.0, 12.0), (14.0, 12.0)], pen.a);
        }
        "valignMiddle" => {
            pen.lines(3.0, 17.0, &[6.0]);
            pen.lines(5.5, 14.5, &[10.0]);
            pen.lines(3.0, 17.0, &[14.0]);
        }
        "valignBottom" => {
            pen.lines(3.0, 17.0, &[9.0]);
            pen.lines(5.5, 14.5, &[13.0]);
            pen.lines(3.0, 17.0, &[17.0]);
        }
        "justify" => pen.lines(3.0, 17.0, &[4.0, 8.0, 12.0, 16.0]),
        "bullets" => {
            for y in [4.0, 10.0, 16.0] {
                pen.frect(2.5, y - 1.3, 5.0, y + 1.3, a);
                pen.line(&[(8.0, y), (17.5, y)]);
            }
        }
        "indentLess" | "indentMore" => {
            pen.lines(3.0, 17.0, &[3.5, 16.5]);
            pen.lines(11.0, 17.0, &[7.8, 12.2]);
            pen.line_c(&[(2.5, 10.0), (8.5, 10.0)], a);
            if name == "indentMore" { head(pen, 8.5, 10.0, 1.0, 0.0, a) } else { head(pen, 2.5, 10.0, -1.0, 0.0, a) }
        }
        "rotateText" => {
            pen.text(7.5, 12.5, 12.0, "A", c, false);
            pen.line_c(&arc(9.0, 13.0, 8.5, 0.02, 0.24), a);
            head(pen, 9.5, 4.5, -1.0, 0.1, a);
        }
        "textBlock" => {
            pen.line_c(&[(3.0, 3.0), (3.0, 7.0), (9.0, 7.0)], a);
            pen.rect(6.0, 7.0, 16.5, 16.0, c);
            for (x, y) in [(6.0, 7.0), (16.5, 7.0), (6.0, 16.0), (16.5, 16.0)] {
                pen.frect(x - 1.3, y - 1.3, x + 1.3, y + 1.3, a);
            }
        }
        "spelling" => {
            pen.text(10.0, 6.0, 9.5, "abc", c, false);
            pen.line_c(&[(5.0, 14.0), (8.5, 17.5), (15.5, 11.0)], pen.green());
        }
        "synonyms" => {
            pen.closed(
                &[(2.5, 4.0), (9.0, 5.2), (10.0, 6.0), (11.0, 5.2), (17.5, 4.0), (17.5, 15.5), (11.0, 16.5), (10.0, 17.2), (9.0, 16.5), (2.5, 15.5)],
                c,
            );
            pen.line(&[(10.0, 6.0), (10.0, 17.0)]);
            pen.line_c(&[(4.5, 8.0), (8.0, 8.6)], a);
            pen.line_c(&[(4.5, 11.0), (8.0, 11.6)], a);
            pen.line_c(&[(15.5, 8.0), (12.0, 8.6)], a);
            pen.line_c(&[(15.5, 11.0), (12.0, 11.6)], a);
        }
        "symbol" => pen.line(
            &[vec![(3.5, 16.5), (7.8, 16.5), (7.8, 14.8)], arc(10.0, 9.0, 6.0, 0.685, -0.185), vec![(12.2, 14.8), (12.2, 16.5), (16.5, 16.5)]]
                .concat(),
        ),
        "field" => {
            pen.line(&[(5.0, 4.0), (2.5, 4.0), (2.5, 16.0), (5.0, 16.0)]);
            pen.line(&[(15.0, 4.0), (17.5, 4.0), (17.5, 16.0), (15.0, 16.0)]);
            pen.rect(5.5, 7.5, 14.5, 12.5, a);
        }
        _ => return false,
    }
    true
}

fn shapes(pen: &Pen, name: &str) -> bool {
    let (c, a) = (pen.c, pen.a);
    match name {
        "rectangleTool" => pen.rect(3.0, 4.5, 17.0, 15.5, c),
        "ellipseTool" => {
            let v: Vec<(f32, f32)> = (0..28).map(|i| i as f32 / 28.0 * TAU).map(|t| (10.0 + 7.5 * t.cos(), 10.0 + 5.5 * t.sin())).collect();
            pen.fill(&v, pen.tint());
            pen.closed(&v, c);
        }
        "lineTool" => pen.line(&[(3.5, 16.5), (16.5, 3.5)]),
        "arcTool" => pen.line(&arc(17.0, 17.0, 14.0, 0.25, 0.5)),
        "freeform" => pen.line(&[(2.5, 14.0), (4.0, 8.0), (7.0, 5.5), (9.5, 8.0), (9.5, 12.5), (12.0, 15.0), (15.0, 12.5), (17.5, 5.5)]),
        "connectionPoint" => {
            pen.line(&[(4.0, 4.0), (16.0, 16.0)]);
            pen.line(&[(16.0, 4.0), (4.0, 16.0)]);
        }
        "changeShape" => {
            pen.rect(2.5, 2.5, 12.0, 12.0, c);
            pen.fcircle(13.0, 13.0, 5.2, a);
            pen.circle(13.0, 13.0, 5.2, c);
        }
        "callout" => pen.closed(&[(3.0, 3.0), (17.0, 3.0), (17.0, 12.0), (10.0, 12.0), (4.0, 18.0), (6.0, 12.0), (3.0, 12.0)], c),
        "commentAdd" => {
            pen.closed(&[(5.0, 5.0), (18.0, 5.0), (18.0, 14.0), (11.0, 14.0), (8.0, 17.5), (8.0, 14.0), (5.0, 14.0)], c);
            pen.line_c(&[(4.5, 1.5), (4.5, 8.5)], pen.green());
            pen.line_c(&[(1.0, 5.0), (8.0, 5.0)], pen.green());
        }
        "screenTip" => {
            pen.fill(&[(9.0, 2.0), (16.0, 8.5), (9.0, 15.0), (2.0, 8.5)], pen.tint());
            pen.closed(&[(9.0, 2.0), (16.0, 8.5), (9.0, 15.0), (2.0, 8.5)], c);
            pen.frect(8.0, 11.0, 18.0, 17.5, if pen.dark { crate::theme::Tokens::dark().ribbon } else { crate::theme::Tokens::light().ribbon });
            pen.rect(8.0, 11.0, 18.0, 17.5, a);
            pen.lines(10.0, 16.0, &[13.3, 15.3]);
        }
        "object" => {
            pen.rect(4.0, 2.5, 17.5, 16.5, c);
            pen.frect(2.0, 6.5, 10.0, 14.0, a);
            pen.line_c(&[(3.2, 9.0), (8.8, 9.0)], egui::Color32::WHITE);
        }
        "cad" => {
            pen.page(3.0, 2.0, 14.0, 17.0);
            pen.frect(8.0, 9.0, 18.0, 18.5, if pen.dark { crate::theme::Tokens::dark().ribbon } else { crate::theme::Tokens::light().ribbon });
            pen.rect(8.5, 9.5, 17.5, 18.0, a);
            pen.line_c(&[(8.5, 13.5), (17.5, 13.5)], a);
            pen.line_c(&[(13.0, 9.5), (13.0, 13.5)], a);
        }
        "chart" => {
            pen.rect(2.5, 10.0, 7.0, 17.5, c);
            pen.frect(8.0, 2.5, 12.0, 17.5, a);
            pen.rect(13.0, 6.5, 17.5, 17.5, c);
        }
        "autoSize" => {
            pen.page(4.0, 2.0, 13.0, 14.0);
            pen.line_c(&[(14.5, 8.0), (19.0, 8.0)], a);
            head(pen, 19.0, 8.0, 0.8, 0.0, a);
            pen.line_c(&[(8.5, 15.5), (8.5, 19.0)], a);
            head(pen, 8.5, 19.0, 0.0, 0.8, a);
        }
        "backgrounds" => {
            pen.page(4.0, 2.0, 16.0, 18.0);
            pen.fill(&[(4.5, 17.5), (4.5, 13.0), (9.0, 10.5), (15.5, 14.0), (15.5, 17.5)], a);
            pen.circle(12.0, 8.0, 1.8, pen.orange());
        }
        "strokeWeight" => {
            for (y, h) in [(2.5, 0.6), (5.5, 1.3), (9.3, 2.2), (14.2, 3.4)] {
                pen.frect(2.5, y, 17.5, y + h, c);
            }
        }
        "closeInk" => pen.line_c(&[(3.0, 11.0), (7.5, 15.5), (17.0, 5.0)], pen.green()),
        "closePen" => {
            pen.rect(3.0, 3.0, 17.0, 17.0, pen.red());
            pen.line_c(&[(6.0, 6.0), (14.0, 14.0)], pen.red());
            pen.line_c(&[(14.0, 6.0), (6.0, 14.0)], pen.red());
        }
        "inkToText" => {
            pen.line(&[(2.5, 9.0), (5.0, 4.0), (8.0, 2.5), (8.0, 6.0), (5.5, 9.5), (9.5, 8.0)]);
            pen.text(14.0, 14.0, 11.0, "a", c, false);
            pen.line_c(&arc(9.5, 10.0, 6.0, 0.55, 0.75), a);
            head(pen, 9.5, 16.0, 1.0, 0.0, a);
        }
        _ => return false,
    }
    true
}

fn cylinder(pen: &Pen, x0: f32, y0: f32, x1: f32, y1: f32, c: egui::Color32) {
    let (cx, r) = ((x0 + x1) / 2.0, (x1 - x0) / 2.0);
    let bend = |y: f32, up: bool| -> Vec<(f32, f32)> {
        (0..=10).map(|i| i as f32 / 10.0 * TAU / 2.0).map(|t| (cx - r * t.cos(), y + if up { -1.5 } else { 1.5 } * t.sin())).collect()
    };
    pen.line_c(&bend(y0, true), c);
    pen.line_c(&bend(y0, false), c);
    pen.line_c(&bend(y1, false), c);
    pen.line_c(&[(x0, y0), (x0, y1)], c);
    pen.line_c(&[(x1, y0), (x1, y1)], c);
}

fn data(pen: &Pen, name: &str) -> bool {
    let (c, a) = (pen.c, pen.a);
    let diamond = |x: f32, y: f32, r: f32, c: egui::Color32| pen.closed(&[(x, y - r), (x + r, y), (x, y + r), (x - r, y)], c);
    match name {
        "importQuick" | "importCustom" => {
            if name == "importQuick" {
                pen.frect(5.0, 1.5, 14.0, 10.0, pen.green());
                pen.line_c(&[(7.5, 3.5), (11.5, 8.0)], egui::Color32::WHITE);
                pen.line_c(&[(11.5, 3.5), (7.5, 8.0)], egui::Color32::WHITE);
            } else {
                cylinder(pen, 5.0, 3.5, 14.0, 9.0, c);
            }
            pen.line_c(&arc(6.5, 11.0, 4.5, 0.45, 0.72), a);
            head(pen, 7.8, 15.6, 1.0, 0.2, a);
            diamond(14.0, 14.5, 4.0, c);
        }
        "refreshAll" => {
            cylinder(pen, 2.5, 3.5, 10.5, 15.0, c);
            pen.line_c(&arc(13.5, 12.5, 4.5, 0.05, 0.42), pen.green());
            pen.line_c(&arc(13.5, 12.5, 4.5, 0.55, 0.92), pen.green());
            head(pen, 17.7, 11.2, 0.3, 1.0, pen.green());
            head(pen, 9.4, 13.9, -0.3, -1.0, pen.green());
        }
        "legend" => {
            pen.rect(2.5, 2.5, 17.5, 17.5, c);
            pen.line(&[(2.5, 6.0), (17.5, 6.0)]);
            for y in [9.0, 13.5] {
                pen.frect(5.0, y - 1.3, 8.0, y + 1.3, a);
                pen.line(&[(10.0, y), (15.0, y)]);
            }
        }
        "configure" => {
            pen.circle(9.0, 9.0, 6.5, c);
            pen.line_c(&[(9.0, 9.0), (9.0, 2.5)], a);
            pen.line_c(&[(9.0, 9.0), (15.0, 11.5)], a);
            pen.line_c(&[(11.0, 18.0), (17.5, 11.5)], pen.orange());
        }
        "spacing" => {
            for (x, y) in [(2.5, 2.5), (12.5, 2.5), (2.5, 12.5), (12.5, 12.5)] {
                pen.rect(x, y, x + 5.0, y + 5.0, c);
            }
            pen.line_c(&[(10.0, 3.0), (10.0, 17.0)], a);
            pen.line_c(&[(3.0, 10.0), (17.0, 10.0)], a);
        }
        "newSubprocess" | "linkExisting" | "subFromSelection" => {
            pen.rect(3.5, 4.0, 16.5, 17.0, c);
            pen.line(&[(6.5, 4.0), (6.5, 17.0)]);
            pen.line(&[(13.5, 4.0), (13.5, 17.0)]);
            match name {
                "newSubprocess" => {
                    pen.line_c(&[(3.5, 0.8), (3.5, 7.2)], pen.green());
                    pen.line_c(&[(0.5, 4.0), (6.7, 4.0)], pen.green());
                }
                "linkExisting" => {
                    pen.circle(12.0, 15.0, 2.4, a);
                    pen.circle(16.2, 15.0, 2.4, a);
                }
                _ => {
                    pen.line_c(&[(10.0, 7.0), (10.0, 14.0)], a);
                    pen.line_c(&[(6.8, 10.5), (13.2, 10.5)], a);
                }
            }
        }
        "ignoreIssue" => {
            pen.closed(&[(9.0, 3.0), (16.0, 15.5), (2.0, 15.5)], pen.yellow());
            pen.line(&[(9.0, 7.0), (9.0, 11.0)]);
            pen.fcircle(9.0, 13.2, 0.8, c);
            pen.line_c(&[(12.5, 12.5), (18.0, 18.0)], pen.red());
            pen.line_c(&[(18.0, 12.5), (12.5, 18.0)], pen.red());
        }
        "workflowImport" | "workflowExport" | "workflowCreate" => {
            for k in 0..3 {
                let from = 0.02 + k as f32 / 3.0;
                pen.line(&arc(9.0, 9.0, 6.8, from, from + 0.2));
            }
            match name {
                "workflowImport" => {
                    pen.line_c(&[(18.5, 14.5), (10.5, 14.5)], a);
                    head(pen, 10.5, 14.5, -1.0, 0.0, a);
                }
                "workflowExport" => {
                    pen.line_c(&[(10.0, 14.5), (18.5, 14.5)], a);
                    head(pen, 18.5, 14.5, 1.0, 0.0, a);
                }
                _ => pen.line_c(&[(9.0, 13.5), (12.5, 17.0), (18.5, 9.5)], pen.green()),
            }
        }
        "stages" => {
            pen.rect(3.0, 2.0, 8.5, 8.0, c);
            pen.line(&[(5.7, 8.0), (5.7, 12.0)]);
            diamond(5.7, 15.0, 3.2, a);
            pen.line(&[(9.0, 15.0), (12.0, 15.0)]);
            pen.rect(12.0, 12.0, 17.5, 18.0, c);
        }
        "reports" => {
            pen.page(3.0, 2.0, 15.0, 17.5);
            pen.lines(5.0, 10.0, &[7.0, 10.0]);
            diamond(13.5, 13.5, 4.3, a);
        }
        _ => return false,
    }
    true
}

fn windows(pen: &Pen, name: &str) -> bool {
    let (c, a) = (pen.c, pen.a);
    let window = |x: f32, y: f32, w: f32, h: f32| {
        pen.rect(x, y, x + w, y + h, c);
        pen.frect(x, y, x + w, y + 2.5, c);
    };
    match name {
        "addWindow" => {
            window(5.0, 5.0, 13.0, 12.0);
            pen.line_c(&[(4.5, 1.0), (4.5, 8.0)], pen.green());
            pen.line_c(&[(1.0, 4.5), (8.0, 4.5)], pen.green());
        }
        "arrangeWindows" => {
            window(2.5, 2.0, 15.0, 7.0);
            window(2.5, 11.0, 15.0, 7.0);
        }
        "cascade" => {
            window(2.0, 2.0, 11.0, 9.0);
            window(5.0, 5.5, 11.0, 9.0);
            window(8.0, 9.0, 11.0, 9.0);
        }
        "switchWindows" => {
            window(6.5, 2.0, 12.0, 10.0);
            pen.line_c(&arc(8.0, 11.0, 5.5, 0.45, 0.75), a);
            head(pen, 8.5, 16.5, 1.0, 0.0, a);
        }
        "panesList" => {
            window(2.5, 3.0, 15.0, 14.0);
            pen.frect(3.2, 6.2, 7.5, 16.3, a);
        }
        "fitWindow" => {
            pen.rect(2.5, 2.5, 17.5, 17.5, a);
            for (x, y, dx, dy) in [(5.0, 5.0, -1.0, -1.0), (15.0, 5.0, 1.0, -1.0), (5.0, 15.0, -1.0, 1.0), (15.0, 15.0, 1.0, 1.0)] {
                pen.line_c(&[(10.0 + dx * 1.5, 10.0 + dy * 1.5), (x, y)], c);
                pen.line_c(&[(x - dx * 3.0, y), (x, y), (x, y - dy * 3.0)], c);
            }
        }
        "pageWidth" => {
            pen.line(&[(4.0, 10.0), (4.0, 2.5), (16.0, 2.5), (16.0, 10.0)]);
            pen.line_c(&[(2.5, 15.0), (17.5, 15.0)], a);
            head(pen, 17.5, 15.0, 1.0, 0.0, a);
            head(pen, 2.5, 15.0, -1.0, 0.0, a);
        }
        _ => return false,
    }
    true
}

fn rest(pen: &Pen, name: &str) -> bool {
    let (c, a) = (pen.c, pen.a);
    match name {
        "help" => {
            pen.circle(10.0, 10.0, 8.0, a);
            pen.text(10.0, 10.2, 12.0, "?", a, false);
        }
        "support" => {
            pen.circle(10.0, 7.5, 4.5, c);
            pen.line(&arc(10.0, 7.5, 6.5, 0.0, 0.5));
            pen.frect(2.6, 6.5, 4.4, 10.0, a);
            pen.frect(15.6, 6.5, 17.4, 10.0, a);
            pen.line(&[(3.0, 18.0), (4.0, 14.5), (7.0, 13.0), (13.0, 13.0), (16.0, 14.5), (17.0, 18.0)]);
        }
        "smile" => {
            pen.circle(10.0, 10.0, 8.0, c);
            pen.fcircle(7.0, 8.0, 1.0, c);
            pen.fcircle(13.0, 8.0, 1.0, c);
            pen.line(&arc(10.0, 10.0, 4.6, 0.56, 0.94));
        }
        "learn" => {
            pen.closed(&[(1.5, 7.5), (10.0, 3.0), (18.5, 7.5), (10.0, 12.0)], c);
            pen.line(&[(5.0, 9.6), (5.0, 14.0), (10.0, 16.5), (15.0, 14.0), (15.0, 9.6)]);
            pen.line_c(&[(18.5, 7.5), (18.5, 13.5)], a);
        }
        "macroRecord" => {
            pen.rect(2.5, 3.5, 17.5, 16.5, c);
            pen.line(&[(2.5, 7.0), (17.5, 7.0)]);
            pen.fcircle(13.5, 13.0, 4.0, pen.red());
        }
        "quickAccess" => {
            pen.line(&[(6.0, 6.5), (14.0, 6.5)]);
            pen.fill(&[(6.5, 10.0), (13.5, 10.0), (10.0, 14.0)], c);
        }
        _ => return false,
    }
    true
}

/// Two boxes against a line, for the alignments: across (`down` false) or down, the line at `k`.
fn aligned(pen: &Pen, down: bool, k: f32) {
    let put = |a: f32, b: f32, c: f32, d: f32, fill: bool| {
        let (x0, y0, x1, y1) = if down { (b, a, d, c) } else { (a, b, c, d) };
        if fill { pen.frect(x0, y0, x1, y1, pen.tint()) } else { pen.rect(x0, y0, x1, y1, pen.c) }
    };
    let at = 3.0 + 14.0 * k;
    for (size, from) in [(12.0, 3.5), (7.0, 11.5)] {
        let lo = at + (0.5 - k) * 1.6 - size * k + if k == 0.5 { 0.0 } else { (0.5 - k) * 1.2 };
        put(lo, from, lo + size, from + 5.0, true);
        put(lo, from, lo + size, from + 5.0, false);
    }
    pen.line_c(&if down { [(1.5, at), (18.5, at)] } else { [(at, 1.5), (at, 18.5)] }, pen.a);
}

/// The menus of the Home tab.
fn home(pen: &Pen, name: &str) -> bool {
    let (c, a) = (pen.c, pen.a);
    let dashed = |x0: f32, y0: f32, x1: f32, y1: f32| {
        let n = 4;
        for i in 0..n {
            let (s, e) = (i as f32 / n as f32 + 0.04, (i as f32 + 0.6) / n as f32 + 0.04);
            for y in [y0, y1] {
                pen.line(&[(x0 + (x1 - x0) * s, y), (x0 + (x1 - x0) * e, y)]);
            }
            for x in [x0, x1] {
                pen.line(&[(x, y0 + (y1 - y0) * s), (x, y0 + (y1 - y0) * e)]);
            }
        }
    };
    match name {
        "pasteSpecial" | "pasteLink" => {
            pen.rect(3.0, 3.5, 14.0, 17.5, c);
            pen.frect(6.0, 2.0, 11.0, 5.0, c);
            if name == "pasteLink" {
                pen.circle(11.5, 14.5, 2.6, a);
                pen.circle(16.0, 14.5, 2.6, a);
            } else {
                pen.page(9.0, 9.0, 18.0, 18.5);
                pen.lines(11.0, 16.0, &[12.0, 14.0, 16.0]);
            }
        }
        "duplicate" => {
            pen.rect(2.5, 2.5, 12.5, 12.5, c);
            pen.frect(7.5, 7.5, 17.5, 17.5, pen.tint());
            pen.rect(7.5, 7.5, 17.5, 17.5, a);
        }
        "selectAll" => {
            dashed(2.0, 2.0, 18.0, 18.0);
            pen.frect(5.0, 5.0, 11.0, 10.0, a);
            pen.fcircle(12.5, 13.0, 2.7, a);
        }
        "areaSelect" => {
            dashed(2.0, 2.5, 15.5, 13.5);
            pen.fill(&[(11.0, 8.0), (18.5, 14.6), (14.8, 14.9), (13.0, 18.6)], a);
        }
        "lassoSelect" => {
            pen.line(&arc(10.0, 7.5, 6.5, -0.2, 0.68));
            pen.line_c(&[(12.0, 13.7), (8.0, 13.6), (6.0, 11.8), (4.4, 13.8), (6.2, 15.4), (8.0, 13.6), (7.4, 18.0)], a);
        }
        "assignLayer" => {
            pen.closed(&[(2.0, 7.0), (10.0, 3.0), (18.0, 7.0), (10.0, 11.0)], a);
            pen.line(&[(2.0, 11.0), (10.0, 15.0), (12.5, 13.8)]);
            pen.line_c(&[(16.0, 18.5), (16.0, 11.5)], c);
            head(pen, 16.0, 11.5, 0.0, -1.0, c);
        }
        "shapesLeft" => aligned(pen, false, 0.0),
        "shapesCenter" => aligned(pen, false, 0.5),
        "shapesRight" => aligned(pen, false, 1.0),
        "shapesTop" => aligned(pen, true, 0.0),
        "shapesMiddle" => aligned(pen, true, 0.5),
        "shapesBottom" => aligned(pen, true, 1.0),
        "autoAlign" => {
            for (x, y) in [(2.5, 3.0), (12.0, 3.0), (2.5, 12.0), (12.0, 12.0)] {
                pen.rect(x, y, x + 5.5, y + 5.0, c);
            }
            pen.line_c(&[(5.2, 1.0), (5.2, 19.0)], a);
            pen.line_c(&[(1.0, 5.5), (19.0, 5.5)], a);
        }
        "autoSpace" => {
            for (x, y) in [(2.0, 2.5), (13.0, 2.5), (2.0, 13.0)] {
                pen.rect(x, y, x + 5.0, y + 4.5, c);
            }
            pen.line_c(&[(8.2, 4.7), (11.8, 4.7)], a);
            pen.line_c(&[(4.5, 8.4), (4.5, 11.6)], a);
            pen.frect(13.0, 13.0, 18.0, 17.5, pen.tint());
            pen.rect(13.0, 13.0, 18.0, 17.5, c);
        }
        "distributeH" => {
            for x in [2.0, 8.0, 14.0] {
                pen.rect(x, 4.0, x + 4.0, 12.0, c);
            }
            pen.line_c(&[(2.0, 16.0), (18.0, 16.0)], a);
            head(pen, 18.0, 16.0, 1.0, 0.0, a);
            head(pen, 2.0, 16.0, -1.0, 0.0, a);
        }
        "distributeV" => {
            for y in [2.0, 8.0, 14.0] {
                pen.rect(4.0, y, 12.0, y + 4.0, c);
            }
            pen.line_c(&[(16.0, 2.0), (16.0, 18.0)], a);
            head(pen, 16.0, 18.0, 0.0, 1.0, a);
            head(pen, 16.0, 2.0, 0.0, -1.0, a);
        }
        "offBreaks" => {
            for y in [2.0, 6.5, 11.0, 15.5] {
                pen.line(&[(6.0, y), (6.0, y + 2.6)]);
            }
            pen.rect(11.0, 6.0, 18.0, 14.0, a);
            pen.line_c(&[(2.0, 10.0), (9.5, 10.0)], a);
            head(pen, 9.5, 10.0, 1.0, 0.0, a);
        }
        "turnCw" | "turnCcw" => {
            let x = |v: f32| if name == "turnCw" { v } else { 20.0 - v };
            pen.closed(&[(x(2.5), 17.0), (x(9.0), 17.0), (x(9.0), 6.0)], c);
            pen.fill(&[(x(11.0), 17.0), (x(18.0), 17.0), (x(11.0), 12.0)], pen.tint());
            pen.closed(&[(x(11.0), 17.0), (x(18.0), 17.0), (x(11.0), 12.0)], a);
            pen.line_c(&[(x(8.0), 3.5), (x(12.0), 3.2), (x(15.0), 5.2), (x(16.0), 9.0)], a);
            head(pen, x(16.0), 9.0, 0.0, 1.0, a);
        }
        "flipV" => {
            pen.closed(&[(4.0, 8.0), (16.0, 8.0), (4.0, 2.0)], c);
            pen.fill(&[(4.0, 12.0), (16.0, 12.0), (4.0, 18.0)], pen.tint());
            pen.closed(&[(4.0, 12.0), (16.0, 12.0), (4.0, 18.0)], a);
            pen.line(&[(1.5, 10.0), (18.5, 10.0)]);
        }
        "flipH" => {
            pen.closed(&[(8.0, 4.0), (8.0, 16.0), (2.0, 16.0)], c);
            pen.fill(&[(12.0, 4.0), (12.0, 16.0), (18.0, 16.0)], pen.tint());
            pen.closed(&[(12.0, 4.0), (12.0, 16.0), (18.0, 16.0)], a);
            pen.line(&[(10.0, 1.5), (10.0, 18.5)]);
        }
        "ungroup" => {
            pen.rect(2.0, 2.0, 10.0, 9.0, c);
            pen.rect(10.0, 11.0, 18.0, 18.0, a);
            pen.line_c(&[(13.0, 3.0), (17.0, 7.0)], a);
            pen.line_c(&[(17.0, 3.0), (13.0, 7.0)], a);
        }
        "noColor" => {
            pen.rect(3.0, 3.0, 17.0, 17.0, c);
            pen.line_c(&[(3.8, 16.2), (16.2, 3.8)], pen.red());
        }
        "colorWheel" => {
            for (i, col) in [pen.red(), pen.orange(), pen.yellow(), pen.green(), a, pen.pink()].into_iter().enumerate() {
                let mut wedge = arc(10.0, 10.0, 8.0, i as f32 / 6.0, (i + 1) as f32 / 6.0);
                wedge.push((10.0, 10.0));
                pen.fill(&wedge, col);
            }
            pen.circle(10.0, 10.0, 8.0, c);
        }
        _ => return false,
    }
    true
}
