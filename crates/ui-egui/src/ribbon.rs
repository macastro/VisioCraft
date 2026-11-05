//! The ribbon: WordCraft's tab strip and ribbon panel (see ORIGIN.md) with VisioCraft's tabs and
//! groups. Every control runs a command by id, so what the ribbon does, the CLI, MCP and the
//! assistant can do too.

use egui::{Align2, Color32, Rect, Sense, Stroke, Ui, pos2, vec2};
use serde_json::json;

use crate::i18n::tl;
use crate::theme::{Tokens, medium, semibold};
use crate::widgets::{CONTENT_H, LABEL_H, big, big_toggle, group, menu_button, mi, row, small, split, stack};
use crate::{Pane, Tool, VisioApp, icons};

/// The ribbon tabs (File opens the backstage).
pub const TABS: &[&str] = &["File", "Home", "Insert", "Draw", "Design", "Data", "Process", "Review", "View", "Developer", "Board"];

/// Swatches for fill/line/font colour menus (our own palette).
pub const PALETTE: &[&str] = &[
    "#FFFFFF", "#F2F2F2", "#BFBFBF", "#7F7F7F", "#262626", "#000000", "#DCE8F7", "#9FC3EA", "#2F5D8A", "#1B3A57", "#E3F1E5", "#A7D5B0", "#3C8D5A",
    "#21502F", "#FDE7DF", "#F4B49F", "#C0662B", "#7A3B12", "#F1E4F7", "#C9A6DB", "#8A4FA3", "#4E2A60", "#FFF5CC", "#FFE98A", "#B8A11F", "#E64B3C",
];

/// Sticky-note colours.
pub const STICKY: &[&str] = &["#FFE98A", "#BDE7C6", "#BFD9F7", "#F8C9D4", "#E2D4F5", "#FFD1A6", "#FFFFFF"];

pub fn color32(hex: &str) -> Color32 {
    let h = hex.trim_start_matches('#');
    let p = |i: usize| u8::from_str_radix(h.get(i..i + 2).unwrap_or("00"), 16).unwrap_or(0);
    Color32::from_rgb(p(0), p(2), p(4))
}

/// A grid of colour swatches; clicking one runs `id` with `{key: colour}`.
fn color_grid(ui: &mut Ui, app: &mut VisioApp, id: &str, key: &str, colors: &[&str]) {
    egui::Grid::new(("grid", id, key)).spacing(vec2(3.0, 3.0)).show(ui, |ui| {
        for (i, c) in colors.iter().enumerate() {
            let (r, resp) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::click());
            ui.painter().rect_filled(r, 2.0, color32(c));
            ui.painter().rect_stroke(r, 2.0, Stroke::new(if resp.hovered() { 2.0 } else { 1.0 }, Color32::from_gray(150)), egui::StrokeKind::Inside);
            if resp.on_hover_text(*c).clicked() {
                let _ = app.run(id, json!({ key: c }));
                ui.close();
            }
            if i % 7 == 6 {
                ui.end_row();
            }
        }
    });
}

fn home(app: &mut VisioApp, ui: &mut Ui) {
    group(ui, "Clipboard", None, app, |ui, app| {
        menu_button(ui, app, "paste", "Paste", true, "edit.paste", |ui, app| {
            mi(ui, app, "Paste", "edit.paste", json!({}));
            mi(ui, app, "Duplicate", "shape.duplicate", json!({}));
        });
        stack(ui, |ui| {
            small(ui, app, "cut", Some("Cut"), "Cut", "edit.cut", json!({}), false);
            small(ui, app, "copy", Some("Copy"), "Copy", "edit.copy", json!({}), false);
            small(ui, app, "undo", Some("Undo"), "Undo", "edit.undo", json!({}), false);
        });
        let picked = app.session.painter.is_some();
        let sel: Vec<u64> = app.session.selection.iter().map(|s| s.0).collect();
        small(
            ui,
            app,
            "painter",
            Some("Format Painter"),
            "Format Painter",
            "format.painter",
            if picked { json!({"ids": sel}) } else { json!({}) },
            picked,
        );
    });
    group(ui, "Tools", None, app, |ui, app| {
        let tool = app.canvas.tool;
        big_toggle(ui, app, "pointer", "Pointer\nTool", "ui.tool", json!({"tool": "pointer"}), tool == Tool::Pointer);
        big_toggle(ui, app, "connector", "Connector", "ui.tool", json!({"tool": "connector"}), tool == Tool::Connector);
        stack(ui, |ui| {
            small(ui, app, "textTool", Some("Text"), "Text tool", "ui.tool", json!({"tool": "text"}), tool == Tool::Text);
            small(ui, app, "pen", Some("Pen"), "Pen", "ui.tool", json!({"tool": "pen"}), tool == Tool::Pen);
            small(
                ui,
                app,
                "connectionPoints",
                Some("Points"),
                "Connection Points",
                "view.connectionPoints",
                json!({}),
                app.session.view.connection_points,
            );
        });
    });
    group(ui, "Font", None, app, |ui, app| {
        stack(ui, |ui| {
            row(ui, |ui| {
                menu_button(ui, app, "fontdialog", "Size", false, "", |ui, app| {
                    for s in [8, 9, 10, 11, 12, 14, 16, 18, 20, 24, 28, 36, 48, 72] {
                        mi(ui, app, &format!("{s} pt"), "format.font", json!({"size": s}));
                    }
                });
                small(ui, app, "grow", None, "Grow font", "ui.fontStep", json!({"by": 2}), false);
                small(ui, app, "shrink", None, "Shrink font", "ui.fontStep", json!({"by": -2}), false);
            });
            row(ui, |ui| {
                small(ui, app, "bold", None, "Bold", "ui.fontToggle", json!({"what": "bold"}), false);
                small(ui, app, "italic", None, "Italic", "ui.fontToggle", json!({"what": "italic"}), false);
                small(ui, app, "underline", None, "Underline", "ui.fontToggle", json!({"what": "underline"}), false);
                split(ui, app, "fontcolor", "Font color", "format.font", json!({"color": "#C0662B"}), Some(color32("#C0662B")), |ui, app| {
                    color_grid(ui, app, "format.font", "color", PALETTE)
                });
            });
            row(ui, |ui| {
                small(ui, app, "alignLeft", None, "Align left", "format.font", json!({"align": "left"}), false);
                small(ui, app, "alignCenter", None, "Center", "format.font", json!({"align": "center"}), false);
                small(ui, app, "alignRight", None, "Align right", "format.font", json!({"align": "right"}), false);
                small(ui, app, "chevronUp", None, "Top", "format.font", json!({"valign": "top"}), false);
                small(ui, app, "chevronDown", None, "Bottom", "format.font", json!({"valign": "bottom"}), false);
            });
        });
    });
    group(ui, "Shape Styles", None, app, |ui, app| {
        big(ui, app, "shapeEffects", "Shadow", "format.shadow", json!({}));
        menu_button(ui, app, "styles", "Quick\nStyles", true, "format.quickStyle", |ui, app| {
            for i in 1..=6 {
                let c = app.session.doc.theme.accent.get(i - 1).cloned().unwrap_or_default();
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
                    ui.painter().rect_filled(r, 2.0, color32(&c));
                    mi(ui, app, &format!("{} {i}", tl("Theme")), "format.quickStyle", json!({"accent": i}));
                });
            }
        });
        stack(ui, |ui| {
            split(ui, app, "pageColor", "Fill", "format.fill", json!({"color": "#DCE8F7"}), Some(color32("#DCE8F7")), |ui, app| {
                color_grid(ui, app, "format.fill", "color", PALETTE);
                mi(ui, app, "No fill", "format.fill", json!({"color": "none"}));
            });
            split(ui, app, "textOutline", "Line", "format.line", json!({"color": "#2F5D8A"}), Some(color32("#2F5D8A")), |ui, app| {
                color_grid(ui, app, "format.line", "color", PALETTE);
                ui.separator();
                for w in [0.5, 1.0, 1.5, 2.25, 3.0, 4.5, 6.0] {
                    mi(ui, app, &format!("{w} pt"), "format.line", json!({"weight": w}));
                }
                ui.separator();
                for (n, p) in [("Solid", 1), ("Dashed", 2), ("Dotted", 3), ("Dash-dot", 4)] {
                    mi(ui, app, n, "format.line", json!({"pattern": p}));
                }
                mi(ui, app, "No line", "format.line", json!({"color": "none"}));
            });
            menu_button(ui, app, "arrow", "Arrows", false, "connector.arrows", |ui, app| {
                for (n, b, e) in [("None", 0, 0), ("End", 0, 1), ("Both", 1, 1), ("Open", 0, 2), ("Hollow", 0, 3), ("One to many", 10, 11)] {
                    mi(ui, app, n, "connector.arrows", json!({"begin": b, "end": e}));
                }
            });
        });
    });
    group(ui, "Arrange", None, app, |ui, app| {
        menu_button(ui, app, "align", "Align", true, "arrange.align", |ui, app| {
            for (n, h) in [
                ("Align Left", "left"),
                ("Align Center", "center"),
                ("Align Right", "right"),
                ("Align Top", "top"),
                ("Align Middle", "middle"),
                ("Align Bottom", "bottom"),
            ] {
                mi(ui, app, n, "arrange.align", json!({"how": h}));
            }
        });
        menu_button(ui, app, "distribute", "Position", true, "arrange.distribute", |ui, app| {
            mi(ui, app, "Distribute Horizontally", "arrange.distribute", json!({"axis": "horizontal"}));
            mi(ui, app, "Distribute Vertically", "arrange.distribute", json!({"axis": "vertical"}));
            mi(ui, app, "Rotate Right 90°", "shape.rotate", json!({"degrees": -90, "by": true}));
            mi(ui, app, "Rotate Left 90°", "shape.rotate", json!({"degrees": 90, "by": true}));
            mi(ui, app, "Flip Horizontal", "shape.flip", json!({"axis": "horizontal"}));
            mi(ui, app, "Flip Vertical", "shape.flip", json!({"axis": "vertical"}));
        });
        stack(ui, |ui| {
            small(ui, app, "bringForward", Some("Bring to Front"), "Bring to Front", "arrange.bringToFront", json!({}), false);
            small(ui, app, "sendBackward", Some("Send to Back"), "Send to Back", "arrange.sendToBack", json!({}), false);
            menu_button(ui, app, "group", "Group", false, "", |ui, app| {
                mi(ui, app, "Group", "arrange.group", json!({}));
                mi(ui, app, "Ungroup", "arrange.ungroup", json!({}));
            });
        });
    });
    group(ui, "Editing", None, app, |ui, app| {
        stack(ui, |ui| {
            small(ui, app, "find", Some("Find"), "Find", "ui.find", json!({}), false);
            menu_button(ui, app, "select", "Select", false, "", |ui, app| {
                mi(ui, app, "Select all", "select.all", json!({}));
                for (n, k) in [("Connectors", "connector"), ("Sticky notes", "sticky"), ("Containers", "container")] {
                    mi(ui, app, n, "select.by", json!({"kind": k}));
                }
            });
            small(ui, app, "layers", Some("Layers"), "Layers", "ui.pane", json!({"pane": "layers"}), app.ui.pane == Some(Pane::Layers));
        });
    });
}

fn insert(app: &mut VisioApp, ui: &mut Ui) {
    group(ui, "Pages", None, app, |ui, app| {
        big(ui, app, "pageAdd", "New\nPage", "page.add", json!({}));
        stack(ui, |ui| {
            small(ui, app, "background", Some("Background"), "Background page", "page.add", json!({"background": true}), false);
            small(ui, app, "copy", Some("Duplicate"), "Duplicate page", "page.duplicate", json!({}), false);
        });
    });
    group(ui, "Illustrations", None, app, |ui, app| {
        big(ui, app, "picture", "Picture", "ui.insertPicture", json!({}));
        big(ui, app, "textBox", "Text\nBox", "insert.text", json!({}));
        big(ui, app, "comment", "Callout", "insert.callout", json!({}));
    });
    group(ui, "Diagram Parts", None, app, |ui, app| {
        big(ui, app, "container", "Container", "container.add", json!({}));
        stack(ui, |ui| {
            small(ui, app, "swimlane", Some("Swimlane"), "Swimlane", "lane.add", json!({}), false);
            small(ui, app, "multiplePages", Some("List"), "List", "container.add", json!({"kind": "list"}), false);
            small(ui, app, "connector", Some("Connector"), "Connector", "ui.tool", json!({"tool": "connector"}), false);
        });
        let sel = app.selected().map(|s| s.0);
        big(
            ui,
            app,
            "scale",
            "Dimension",
            "dimension.add",
            match sel {
                Some(id) => json!({"shape": id}),
                None => json!({"from": [1.0, 1.0], "to": [3.0, 1.0]}),
            },
        );
    });
    group(ui, "Links", None, app, |ui, app| {
        big(ui, app, "link", "Link", "ui.link", json!({}));
        big(ui, app, "comment", "Comment", "ui.comment", json!({}));
    });
}

fn draw(app: &mut VisioApp, ui: &mut Ui) {
    group(ui, "Tools", None, app, |ui, app| {
        let tool = app.canvas.tool;
        big_toggle(ui, app, "pointer", "Pointer", "ui.tool", json!({"tool": "pointer"}), tool == Tool::Pointer);
        big_toggle(ui, app, "pen", "Pen", "ui.tool", json!({"tool": "pen"}), tool == Tool::Pen);
        big_toggle(ui, app, "highlight", "Highlighter", "ui.tool", json!({"tool": "highlighter"}), tool == Tool::Highlighter);
        big_toggle(ui, app, "eraser", "Eraser", "ui.tool", json!({"tool": "eraser"}), tool == Tool::Eraser);
    });
    group(ui, "Convert", None, app, |ui, app| {
        big(ui, app, "inkToShape", "Ink to\nShapes", "ink.toShapes", json!({}));
    });
}

fn design(app: &mut VisioApp, ui: &mut Ui) {
    group(ui, "Page Setup", None, app, |ui, app| {
        menu_button(ui, app, "size", "Size", true, "page.setSize", |ui, app| {
            for (n, w, h) in [
                ("Letter (8.5 × 11 in)", 11.0, 8.5),
                ("A4 (297 × 210 mm)", 11.69, 8.27),
                ("A3 (420 × 297 mm)", 16.54, 11.69),
                ("Tabloid (17 × 11 in)", 17.0, 11.0),
            ] {
                mi(ui, app, n, "page.setSize", json!({"width": w, "height": h}));
            }
            ui.separator();
            mi(ui, app, "Fit to drawing", "page.autoSize", json!({}));
        });
        menu_button(ui, app, "orientation", "Orientation", true, "page.setSize", |ui, app| {
            let (w, h) = app.session.page().map(|p| (p.width, p.height)).unwrap_or((11.0, 8.5));
            mi(ui, app, "Landscape", "page.setSize", json!({"width": w.max(h), "height": w.min(h)}));
            mi(ui, app, "Portrait", "page.setSize", json!({"width": w.min(h), "height": w.max(h)}));
        });
        menu_button(ui, app, "scale", "Drawing\nScale", true, "page.setScale", |ui, app| {
            for sc in ["none", "1:10", "1:50", "1:100", "1:200", "1/4\" = 1'", "1/8\" = 1'"] {
                mi(ui, app, sc, "page.setScale", json!({"scale": sc}));
            }
        });
    });
    group(ui, "Themes", None, app, |ui, app| {
        let themes = visiocraft_engine::doc::themes();
        let current = app.session.doc.theme.name.clone();
        for th in themes.iter().take(6) {
            let (r, resp) = ui.allocate_exact_size(vec2(58.0, CONTENT_H), Sense::click());
            let t = Tokens::get(ui.ctx());
            crate::widgets::bg(ui, r, &resp, th.name == current, &t);
            let sw = Rect::from_center_size(pos2(r.center().x, r.min.y + 22.0), vec2(42.0, 28.0));
            ui.painter().rect_filled(sw, 3.0, color32(&th.fill));
            ui.painter().rect_stroke(sw, 3.0, Stroke::new(2.0, color32(&th.line)), egui::StrokeKind::Inside);
            for (i, a) in th.accent.iter().take(4).enumerate() {
                let d = Rect::from_min_size(pos2(sw.min.x + 4.0 + i as f32 * 9.0, sw.max.y - 9.0), vec2(7.0, 5.0));
                ui.painter().rect_filled(d, 1.0, color32(a));
            }
            ui.painter().text(pos2(r.center().x, r.min.y + 50.0), Align2::CENTER_CENTER, &th.name, crate::theme::regular(10.5), t.text);
            if resp.on_hover_text(&th.name).clicked() {
                let _ = app.run("design.theme", json!({"name": th.name}));
            }
        }
    });
    group(ui, "Backgrounds", None, app, |ui, app| {
        menu_button(ui, app, "pageBorders", "Borders &\nTitles", true, "page.title", |ui, app| {
            mi(ui, app, "Simple", "page.title", json!({"style": "simple"}));
            mi(ui, app, "Band", "page.title", json!({"style": "band"}));
            mi(ui, app, "None", "page.title", json!({"style": "none"}));
        });
        menu_button(ui, app, "background", "Background\nPage", true, "page.setBackground", |ui, app| {
            mi(ui, app, "None", "page.setBackground", json!({"background": null}));
            let bgs: Vec<(u32, String)> = app.session.doc.pages.iter().filter(|p| p.background).map(|p| (p.id, p.name.clone())).collect();
            for (id, name) in bgs {
                mi(ui, app, &name, "page.setBackground", json!({"background": id}));
            }
            mi(ui, app, "New background page", "page.add", json!({"background": true}));
        });
    });
    group(ui, "Layout", None, app, |ui, app| {
        menu_button(ui, app, "relayout", "Re-Layout\nPage", true, "layout.apply", |ui, app| {
            mi(ui, app, "Flowchart (top to bottom)", "layout.apply", json!({"algo": "layered", "direction": "TB"}));
            mi(ui, app, "Flowchart (left to right)", "layout.apply", json!({"algo": "layered", "direction": "LR"}));
            mi(ui, app, "Tree", "layout.apply", json!({"algo": "tree"}));
            mi(ui, app, "Compact tree", "layout.apply", json!({"algo": "compactTree"}));
            mi(ui, app, "Radial", "layout.apply", json!({"algo": "radial"}));
            mi(ui, app, "Circular", "layout.apply", json!({"algo": "circular"}));
            mi(ui, app, "Force-directed", "layout.apply", json!({"algo": "force"}));
            mi(ui, app, "Mind map", "layout.apply", json!({"algo": "mindMap"}));
        });
        stack(ui, |ui| {
            menu_button(ui, app, "elbowConnector", "Connectors", false, "connector.setStyle", |ui, app| {
                for (n, st) in [("Orthogonal", "orthogonal"), ("Straight", "straight"), ("Curved", "curved")] {
                    mi(ui, app, n, "connector.setStyle", json!({"style": st}));
                }
            });
            small(ui, app, "jumps", Some("Line Jumps"), "Line jumps", "view.lineJumps", json!({}), app.session.view.line_jumps);
            small(ui, app, "reroute", Some("Reroute"), "Reroute connectors", "connector.reroute", json!({}), false);
        });
    });
}

fn data(app: &mut VisioApp, ui: &mut Ui) {
    group(ui, "External Data", None, app, |ui, app| {
        big(ui, app, "data", "Link Data\nto Shapes", "ui.importData", json!({}));
        stack(ui, |ui| {
            small(ui, app, "redo", Some("Refresh"), "Refresh data", "data.refresh", json!({}), false);
            small(ui, app, "linkData", Some("Link"), "Link data", "data.link", json!({}), false);
        });
    });
    group(ui, "Display Data", None, app, |ui, app| {
        big(ui, app, "dataGraphic", "Data\nGraphics", "ui.pane", json!({"pane": "data"}));
        big(ui, app, "data", "Shape\nData", "ui.pane", json!({"pane": "shape"}));
    });
    group(ui, "Create from Data", None, app, |ui, app| {
        big(ui, app, "orgChart", "Org Chart\nfrom CSV", "ui.orgFromCsv", json!({}));
        big(ui, app, "erd", "ER from\nSQL", "ui.erFromSql", json!({}));
        big(ui, app, "process", "Flowchart\nfrom Table", "ui.dataToFlowchart", json!({}));
    });
}

fn process(app: &mut VisioApp, ui: &mut Ui) {
    group(ui, "Diagram Validation", None, app, |ui, app| {
        big(ui, app, "validate", "Check\nDiagram", "ui.pane", json!({"pane": "issues"}));
    });
    group(ui, "Diagram as Code", None, app, |ui, app| {
        big(ui, app, "code", "Code\nEditor", "ui.pane", json!({"pane": "code"}));
    });
    group(ui, "Subprocess", None, app, |ui, app| {
        big(ui, app, "multiplePages", "Create from\nSelection", "process.subprocess", json!({}));
    });
}

fn review(app: &mut VisioApp, ui: &mut Ui) {
    group(ui, "Comments", None, app, |ui, app| {
        big(ui, app, "comment", "New\nComment", "ui.comment", json!({}));
        big(ui, app, "showComments", "Comments\nPane", "ui.pane", json!({"pane": "comments"}));
    });
    group(ui, "Proofing", None, app, |ui, app| {
        big(ui, app, "accessibility", "Check\nAccessibility", "review.accessibility", json!({}));
        big(ui, app, "checkErrors", "Spelling", "review.spelling", json!({}));
    });
    group(ui, "Collaborate", None, app, |ui, app| {
        big(ui, app, "share", "Share\nLive", "ui.pane", json!({"pane": "live"}));
        big(ui, app, "user", "People", "ui.pane", json!({"pane": "live"}));
        big(ui, app, "replay", "Version\nHistory", "ui.pane", json!({"pane": "live"}));
    });
}

fn view(app: &mut VisioApp, ui: &mut Ui) {
    let v = app.session.view.clone();
    group(ui, "Show", None, app, |ui, app| {
        stack(ui, |ui| {
            small(ui, app, "ruler", Some("Rulers"), "Rulers", "view.rulers", json!({}), v.rulers);
            small(ui, app, "grid", Some("Grid"), "Grid", "view.grid", json!({}), v.grid);
            small(ui, app, "gridlines", Some("Guides"), "Guides", "view.guides", json!({}), v.guides);
        });
        stack(ui, |ui| {
            small(ui, app, "breaks", Some("Page Breaks"), "Page Breaks", "view.pageBreaks", json!({}), v.page_breaks);
            small(ui, app, "data", Some("Shapes"), "Shapes", "ui.shapesPanel", json!({}), app.ui.shapes_panel);
            small(ui, app, "navPane", Some("Pan & Zoom"), "Pan & Zoom", "view.panZoom", json!({}), v.pan_zoom);
        });
    });
    group(ui, "Visual Aids", None, app, |ui, app| {
        stack(ui, |ui| {
            small(ui, app, "snap", Some("Snap"), "Snap", "view.snap", json!({}), v.snap);
            small(ui, app, "connector", Some("Glue"), "Glue", "view.glue", json!({}), v.glue_to_shapes);
            small(
                ui,
                app,
                "connectionPoints",
                Some("Connection Points"),
                "Connection Points",
                "view.connectionPoints",
                json!({}),
                v.connection_points,
            );
        });
    });
    group(ui, "Zoom", None, app, |ui, app| {
        big(ui, app, "zoom", "Fit to\nWindow", "ui.zoomFit", json!({}));
        stack(ui, |ui| {
            small(ui, app, "plus", Some("Zoom in"), "Zoom in", "ui.zoom", json!({"by": 1.25}), false);
            small(ui, app, "minus", Some("Zoom out"), "Zoom out", "ui.zoom", json!({"by": 0.8}), false);
            small(ui, app, "onePage", Some("100%"), "100%", "ui.zoom", json!({"to": 1.0}), false);
        });
    });
    group(ui, "Window", None, app, |ui, app| {
        big_toggle(ui, app, "darkMode", "Dark\nMode", "ui.dark", json!({}), app.ui.dark);
        menu_button(ui, app, "user", "Language", true, "", |ui, app| {
            mi(ui, app, "Español", "ui.language", json!({"language": "es"}));
            mi(ui, app, "English", "ui.language", json!({"language": "en"}));
        });
    });
}

fn developer(app: &mut VisioApp, ui: &mut Ui) {
    group(ui, "Shape Design", None, app, |ui, app| {
        big(ui, app, "shapeSheet", "Shape\nSheet", "ui.pane", json!({"pane": "sheet"}));
        big(ui, app, "transform", "Convert to\nVisioCraft", "shape.materialize", json!({}));
    });
    group(ui, "Masters", None, app, |ui, app| {
        big(ui, app, "shapes", "Create\nMaster", "master.fromShape", json!({}));
        let editing = app.session.page().is_some_and(|p| p.name.starts_with("✎ "));
        if editing {
            big(ui, app, "save", "Save\nMaster", "master.save", json!({}));
        } else {
            let master = app.selected().and_then(|id| app.session.shape(id)).and_then(|s| s.master.clone());
            match master {
                Some(mm) => {
                    big(ui, app, "editor", "Edit\nMaster", "master.edit", json!({"master": mm}));
                }
                None => {
                    ui.add_enabled(false, egui::Button::new(tl("Edit\nMaster")));
                }
            }
        }
    });
    group(ui, "Code", None, app, |ui, app| {
        big(ui, app, "macros", "Commands", "ui.pane", json!({"pane": "commands"}));
        menu_button(ui, app, "addins", "Plugins", true, "plugin.list", |ui, app| {
            let list = app
                .session
                .run("plugin.list", &json!({}))
                .ok()
                .and_then(|v| v.get("plugins").cloned())
                .and_then(|v| v.as_array().cloned())
                .unwrap_or_default();
            for p in list {
                let name = p.get("name").and_then(serde_json::Value::as_str).unwrap_or("").to_string();
                mi(ui, app, &name, "plugin.run", json!({"name": name}));
            }
            ui.separator();
            mi(ui, app, "Install plugin…", "ui.installPlugin", json!({}));
        });
    });
}

fn board(app: &mut VisioApp, ui: &mut Ui) {
    group(ui, "Sticky Notes", None, app, |ui, app| {
        let tool = app.canvas.tool;
        big_toggle(ui, app, "sticky", "Sticky\nNote", "ui.tool", json!({"tool": "sticky"}), tool == Tool::Sticky);
        let t = Tokens::get(ui.ctx());
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing = vec2(2.0, 2.0);
            for chunk in STICKY.chunks(4) {
                ui.horizontal(|ui| {
                    for c in chunk {
                        let (r, resp) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::click());
                        ui.painter().rect_filled(r, 2.0, color32(c));
                        ui.painter().rect_stroke(
                            r,
                            2.0,
                            Stroke::new(if app.ui.sticky_color == *c { 2.0 } else { 1.0 }, t.border),
                            egui::StrokeKind::Inside,
                        );
                        if resp.clicked() {
                            app.ui.sticky_color = c.to_string();
                            if !app.session.selection.is_empty() {
                                let _ = app.run("format.fill", json!({"color": c}));
                            }
                        }
                    }
                });
            }
        });
    });
    group(ui, "Board", None, app, |ui, app| {
        let tool = app.canvas.tool;
        big_toggle(ui, app, "frame", "Frame", "ui.tool", json!({"tool": "frame"}), tool == Tool::Frame);
        big(ui, app, "card", "Card", "board.addCard", json!({}));
        stack(ui, |ui| {
            small(ui, app, "mindmap", Some("Mind Map"), "Add topic", "mindmap.addTopic", json!({}), false);
            small(ui, app, "tag", Some("Tag"), "Tag", "ui.tag", json!({}), false);
            small(ui, app, "cluster", Some("Cluster"), "Cluster notes", "board.cluster", json!({}), false);
        });
    });
    group(ui, "Session", None, app, |ui, app| {
        let voting = app.session.doc.board.voting;
        big_toggle(ui, app, "vote", if voting { "End\nVoting" } else { "Vote" }, if voting { "vote.end" } else { "vote.start" }, json!({}), voting);
        menu_button(ui, app, "timer", "Timer", true, "timer.start", |ui, app| {
            for m in [1, 3, 5, 10, 15] {
                mi(ui, app, &format!("{m} min"), "timer.start", json!({"minutes": m}));
            }
            mi(ui, app, "Stop", "timer.stop", json!({}));
        });
        big(ui, app, "present", "Present", "present.start", json!({}));
    });
}

/// Draws the tab strip and the active tab's ribbon.
pub fn show(app: &mut VisioApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    egui::Panel::top("tabs")
        .exact_size(30.0)
        .frame(egui::Frame::NONE.fill(t.tab_strip).inner_margin(egui::Margin { left: 8, right: 10, top: 0, bottom: 0 }))
        .show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing = vec2(2.0, 0.0);
                for tab in TABS {
                    let shown = tl(tab).to_string();
                    let active = !app.ui.backstage && app.ui.tab == *tab;
                    let w = ui.fonts_mut(|f| f.layout_no_wrap(shown.clone(), medium(12.5), t.text).size().x) + 20.0;
                    let (r, resp) = ui.allocate_exact_size(vec2(w, 30.0), Sense::click());
                    if *tab == "File" {
                        ui.painter().rect_filled(r.shrink2(vec2(0.0, 4.0)), 4.0, if resp.hovered() { t.accent_text } else { t.accent });
                        ui.painter().text(r.center(), Align2::CENTER_CENTER, &shown, medium(12.5), t.on_accent);
                    } else {
                        if resp.hovered() && !active {
                            ui.painter().rect_filled(r.shrink2(vec2(0.0, 4.0)), 4.0, t.hover);
                        }
                        let color = if active { t.accent_text } else { t.text };
                        ui.painter().text(r.center(), Align2::CENTER_CENTER, &shown, if active { semibold(12.5) } else { medium(12.5) }, color);
                        if active {
                            let u = Rect::from_center_size(pos2(r.center().x, r.max.y - 2.0), vec2(w - 16.0, 3.0));
                            ui.painter().rect_filled(u, 2.0, t.accent);
                        }
                    }
                    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, active, &shown));
                    if resp.clicked() {
                        let _ = app.run("ui.tab", json!({"tab": tab}));
                    }
                    if resp.double_clicked() && *tab != "File" {
                        app.ui.ribbon_collapsed = !app.ui.ribbon_collapsed;
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let share = tl("Export");
                    let w = ui.fonts_mut(|f| f.layout_no_wrap(share.to_string(), medium(12.0), t.text).size().x) + 36.0;
                    let (r, resp) = ui.allocate_exact_size(vec2(w.max(74.0), 24.0), Sense::click());
                    ui.painter().rect_filled(r, 4.0, if resp.hovered() { t.accent_text } else { t.accent });
                    icons::paint(
                        ui.painter(),
                        Rect::from_center_size(pos2(r.min.x + 14.0, r.center().y), vec2(14.0, 14.0)),
                        "share",
                        t.on_accent,
                        t.on_accent,
                    );
                    ui.painter().text(pos2(r.min.x + 26.0, r.center().y), Align2::LEFT_CENTER, share, medium(12.0), t.on_accent);
                    if resp.on_hover_text(tl("Export")).clicked() {
                        app.ui.backstage = true;
                        app.ui.backstage_page = crate::BackstagePage::Export;
                    }
                    ui.add_space(6.0);
                    let ai = tl("Assistant");
                    if ui.add(egui::Button::new(ai).selected(app.ui.pane == Some(Pane::Assistant))).clicked() {
                        let _ = app.run("ui.pane", json!({"pane": "assistant"}));
                    }
                    let comments = tl("Comments");
                    if ui.add(egui::Button::new(comments).selected(app.ui.pane == Some(Pane::Comments))).clicked() {
                        let _ = app.run("ui.pane", json!({"pane": "comments"}));
                    }
                });
            });
        });
    if app.ui.ribbon_collapsed || app.ui.backstage {
        return;
    }
    egui::Panel::top("ribbon")
        .exact_size(CONTENT_H + LABEL_H + 10.0)
        .frame(
            egui::Frame::NONE.fill(t.ribbon).inner_margin(egui::Margin { left: 8, right: 8, top: 4, bottom: 4 }).stroke(Stroke::new(1.0, t.border)),
        )
        .show(ui, |ui| {
            egui::ScrollArea::horizontal().scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing = vec2(2.0, 2.0);
                    match app.ui.tab.as_str() {
                        "Insert" => insert(app, ui),
                        "Draw" => draw(app, ui),
                        "Design" => design(app, ui),
                        "Data" => data(app, ui),
                        "Process" => process(app, ui),
                        "Review" => review(app, ui),
                        "View" => view(app, ui),
                        "Developer" => developer(app, ui),
                        "Board" => board(app, ui),
                        _ => home(app, ui),
                    }
                });
            });
        });
}
