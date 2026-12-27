//! What each tab of the ribbon holds. The groups follow the prototypes in `Prototipo/`; what
//! VisioCraft had and they don't show stays in the menus and groups named in `PlanUXUI.md`.

use egui::{Align2, Color32, Rect, Sense, Stroke, Ui, pos2, vec2};
use serde_json::{Value, json};
use visiocraft_engine::doc::Theme;

use crate::i18n::{l, tl};
use crate::menus::{self, OUTLINES};
use crate::ribbon::{STICKY, color_grid, color32};
use crate::theme::{Tokens, regular};
use crate::widgets::{Choice, big, big_toggle, check, combo, gallery, group, menu_button, mi, mi_icon, row, small, small_split, split, stack};
use crate::{Pane, Tool, VisioApp};

/// A number of the first selected shape.
fn num(app: &VisioApp, cell: &str) -> Option<f64> {
    app.selected().map(|id| app.session.num(id, cell))
}

pub(crate) fn letter(app: &VisioApp, bit: u32) -> bool {
    num(app, "Char.Style").is_some_and(|s| s as u32 & bit != 0)
}

/// Text sizes offered, in points.
const SIZES: [u32; 14] = [8, 9, 10, 11, 12, 14, 16, 18, 20, 24, 28, 36, 48, 72];

/// Symbols offered; the ones the font of the drawing lacks are left out.
const SYMBOLS: &str = "©®™§¶†‡•…–—«»¡¿€£¥¢°±×÷≈≠≤≥∞√∑∏∫∂∆πΩµαβγδθλσφ←↑→↓↔⇒⇔∈∩∪∀∃½¼¾²³¹‰";

pub(crate) fn draw_tab(app: &mut VisioApp, ui: &mut Ui) {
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
        "Help" => help(app, ui),
        "Home" => home(app, ui),
        _ => {}
    }
    own_groups(app, ui);
}

/// The groups the person added to this tab.
fn own_groups(app: &mut VisioApp, ui: &mut Ui) {
    let tab = app.ui.tab.clone();
    let list: Vec<crate::settings::GroupPref> = app.ui.prefs.settings.ribbon.groups.iter().filter(|g| g.tab == tab).cloned().collect();
    for (n, g) in list.into_iter().enumerate() {
        ui.push_id(("own-group", n), |ui| {
            let name = if g.name.is_empty() { l("New Group", "Grupo nuevo").to_string() } else { g.name.clone() };
            crate::widgets::named_group(ui, &name, app, |ui, app| {
                for column in g.commands.chunks(3) {
                    stack(ui, |ui| {
                        for key in column {
                            let (icon, name) = crate::catalog::shown(app, key);
                            let (id, params) = crate::catalog::split(key);
                            crate::widgets::command(ui, app, &icon, &name, id, params);
                        }
                    });
                }
            });
        });
    }
}

fn home(app: &mut VisioApp, ui: &mut Ui) {
    group(ui, "Clipboard", None, app, |ui, app| {
        menu_button(ui, app, "paste", "Paste", true, "", menus::paste);
        stack(ui, |ui| {
            small(ui, app, "cut", Some("Cut"), "Cut", "edit.cut", json!({}), false);
            small(ui, app, "copy", Some("Copy"), "Copy", "edit.copy", json!({}), false);
            let picked = app.session.painter.is_some();
            let sel: Vec<u64> = app.session.selection.iter().map(|s| s.0).collect();
            let p = if picked { json!({"ids": sel}) } else { json!({}) };
            small(ui, app, "painter", Some("Format Painter"), "Format Painter", "format.painter", p, picked);
        });
    });
    group(ui, "Font", Some("ui.format"), app, font);
    group(ui, "Paragraph", Some("ui.format"), app, paragraph);
    group(ui, "Tools", None, app, tools);
    group(ui, "Shape Styles", Some("ui.format"), app, styles);
    group(ui, "Arrange", None, app, arrange);
    group(ui, "Editing", None, app, editing);
}

fn font(ui: &mut Ui, app: &mut VisioApp) {
    stack(ui, |ui| {
        ui.add_space(4.0);
        row(ui, |ui| {
            let id = app.selected();
            let family = id.and_then(|id| app.session.shape(id)).map(|s| app.session.doc.value(s, "Char.Font").text()).unwrap_or_default();
            let family = if family.is_empty() { app.session.doc.theme.font.clone() } else { family };
            combo(ui, app, "Font", "format.font:family", &family, 112.0, "format.font", |ui, app| {
                menus::families(ui, app, &family);
            });
            let size = num(app, "Char.Size").map_or(String::from("12"), |s| format!("{}", (s * 720.0).round() / 10.0));
            combo(ui, app, "Size", "menu:Size:format.font", &format!("{size} pt"), 58.0, "format.font", |ui, app| {
                for s in SIZES {
                    mi(ui, app, &format!("{s} pt"), "format.font", json!({"size": s}));
                }
            });
            small(ui, app, "grow", None, "Grow font", "ui.fontStep", json!({"by": 2}), false);
            small(ui, app, "shrink", None, "Shrink font", "ui.fontStep", json!({"by": -2}), false);
        });
        ui.add_space(6.0);
        row(ui, |ui| {
            for (icon, tip, what, on) in [
                ("bold", "Bold", "bold", letter(app, 1)),
                ("italic", "Italic", "italic", letter(app, 2)),
                ("underline", "Underline", "underline", letter(app, 4)),
                ("strike", "Strikethrough", "strike", num(app, "Char.Strikethru").is_some_and(|v| v > 0.0)),
            ] {
                small(ui, app, icon, None, tip, "ui.fontToggle", json!({"what": what}), on);
            }
            menu_button(ui, app, "case", "Aa", false, "text.case", |ui, app| {
                for (n, m) in [
                    ("Sentence case.", "sentence"),
                    ("lowercase", "lower"),
                    ("UPPERCASE", "upper"),
                    ("Capitalize Each Word", "title"),
                    ("tOGGLE cASE", "toggle"),
                ] {
                    mi(ui, app, n, "text.case", json!({"mode": m}));
                }
            });
            let c = app.ui.font_color.clone();
            split(ui, app, "fontcolor", "Font color", "format.font", json!({"color": c}), Some(color32(&c)), menus::font_color);
        });
    });
}

fn paragraph(ui: &mut Ui, app: &mut VisioApp) {
    let v = num(app, "VerticalAlign").map(|v| v.round() as i64);
    let h = num(app, "Para.HorzAlign").map(|v| v.round() as i64);
    stack(ui, |ui| {
        ui.add_space(4.0);
        row(ui, |ui| {
            for (icon, tip, how, n) in
                [("valignTop", "Top", "top", 0), ("valignMiddle", "Middle", "middle", 1), ("valignBottom", "Bottom", "bottom", 2)]
            {
                small(ui, app, icon, None, tip, "format.font", json!({"valign": how}), v == Some(n));
            }
            let on = num(app, "Para.Bullet").is_some_and(|b| b > 0.0);
            small(ui, app, "bullets", None, "Bullets", "text.bullets", json!({}), on);
            small(ui, app, "rotateText", None, "Rotate Text", "text.rotate", json!({}), false);
        });
        ui.add_space(6.0);
        row(ui, |ui| {
            for (icon, tip, how, n) in [
                ("alignLeft", "Align left", "left", 0),
                ("alignCenter", "Center", "center", 1),
                ("alignRight", "Align right", "right", 2),
                ("justify", "Justify", "justify", 3),
            ] {
                small(ui, app, icon, None, tip, "format.font", json!({"align": how}), h == Some(n));
            }
            small(ui, app, "indentLess", None, "Decrease Indent", "text.indent", json!({"by": -1}), false);
            small(ui, app, "indentMore", None, "Increase Indent", "text.indent", json!({"by": 1}), false);
        });
    });
}

fn tools(ui: &mut Ui, app: &mut VisioApp) {
    let tool = app.canvas.tool;
    stack(ui, |ui| {
        for (icon, label, name, kind) in [
            ("pointer", "Pointer Tool", "pointer", Tool::Pointer),
            ("connector", "Connector", "connector", Tool::Connector),
            ("textTool", "Text", "text", Tool::Text),
        ] {
            small(ui, app, icon, Some(label), label, "ui.tool", json!({"tool": name}), tool == kind);
        }
    });
    stack(ui, |ui| {
        let now = OUTLINES.iter().find(|o| o.5 == tool).or_else(|| OUTLINES.iter().find(|o| o.4 == app.ui.outline_tool)).unwrap_or(&OUTLINES[0]);
        let (icon, label, _, _, name, kind) = *now;
        row(ui, |ui| {
            small(ui, app, icon, None, label, "ui.tool", json!({"tool": name}), tool == kind);
            crate::widgets::arrow(ui, app, tl("Drawing Tools"), "ui.tool", menus::outlines);
        });
        let points = tool == Tool::ConnectionPoint;
        small(ui, app, "connectionPoint", None, "Connection Point", "ui.tool", json!({"tool": "connectionPoint"}), points);
        small(ui, app, "textBlock", None, "Text Block", "ui.tool", json!({"tool": "textBlock"}), tool == Tool::TextBlock);
    });
}

fn styles(ui: &mut Ui, app: &mut VisioApp) {
    menu_button(ui, app, "styles", "Quick\nStyles", true, "format.quickStyle", menus::quick_styles);
    stack(ui, |ui| {
        let c = app.ui.fill_color.clone();
        small_split(ui, app, "pageColor", "Fill", "format.fill", json!({"color": c}), Some(color32(&c)), menus::fill);
        let c = app.ui.line_color.clone();
        small_split(ui, app, "textOutline", "Line", "format.line", json!({"color": c}), Some(color32(&c)), menus::outline);
        menu_button(ui, app, "shapeEffects", "Effects", false, "format.shadow", menus::effects);
    });
}

fn arrange(ui: &mut Ui, app: &mut VisioApp) {
    menu_button(ui, app, "align", "Align", true, "", menus::align_menu);
    menu_button(ui, app, "distribute", "Position", true, "", menus::position);
    stack(ui, |ui| {
        small_split(ui, app, "bringForward", "Bring to Front", "arrange.bringToFront", json!({}), None, menus::to_front);
        small_split(ui, app, "sendBackward", "Send to Back", "arrange.sendToBack", json!({}), None, menus::to_back);
        menu_button(ui, app, "group", "Group", false, "", menus::group_menu);
    });
}

fn editing(ui: &mut Ui, app: &mut VisioApp) {
    menu_button(ui, app, "changeShape", "Change\nShape", true, "shape.change", menus::other_shapes);
    stack(ui, |ui| {
        menu_button(ui, app, "find", "Find", false, "", menus::find);
        menu_button(ui, app, "layers", "Layers", false, "", menus::layers);
        menu_button(ui, app, "select", "Select", false, "", menus::select);
    });
}

fn insert(app: &mut VisioApp, ui: &mut Ui) {
    group(ui, "Pages", None, app, |ui, app| {
        menu_button(ui, app, "pageAdd", "New\nPage", true, "", |ui, app| {
            mi_icon(ui, app, "blankPage", "Blank Page", "page.add", json!({}));
            mi_icon(ui, app, "background", "Background page", "page.add", json!({"background": true}));
            mi_icon(ui, app, "copy", "Duplicate this page", "page.duplicate", json!({}));
        });
    });
    group(ui, "Illustrations", None, app, |ui, app| {
        menu_button(ui, app, "picture", "Pictures", true, "", |ui, app| {
            mi_icon(ui, app, "picture", "From a file…", "ui.insertPicture", json!({}));
            mi_icon(ui, app, "icons", "Shapes from the panel", "ui.shapesPanel", json!({"value": true}));
        });
        big(ui, app, "chart", "Chart", "ui.chart", json!({}));
        big(ui, app, "cad", "CAD\nDrawing", "ui.insertCad", json!({}));
    });
    group(ui, "Diagram Parts", None, app, |ui, app| {
        menu_button(ui, app, "container", "Container", true, "", |ui, app| {
            mi_icon(ui, app, "container", "Container", "container.add", json!({}));
            mi_icon(ui, app, "swimlane", "Swimlane", "lane.add", json!({}));
            mi_icon(ui, app, "multiplePages", "List", "container.add", json!({"kind": "list"}));
        });
        menu_button(ui, app, "callout", "Callout", true, "", |ui, app| {
            mi_icon(ui, app, "callout", "Callout", "insert.callout", json!({}));
            mi_icon(ui, app, "sticky", l("Sticky Note", "Nota adhesiva"), "ui.tool", json!({"tool": "sticky"}));
        });
        let on = app.canvas.tool == Tool::Connector;
        big_toggle(ui, app, "connector", "Connector", "ui.tool", json!({"tool": "connector"}), on);
        let p = match app.selected().map(|s| s.0) {
            Some(id) => json!({"shape": id}),
            None => json!({"from": [1.0, 1.0], "to": [3.0, 1.0]}),
        };
        big(ui, app, "scale", "Dimension", "dimension.add", p);
    });
    group(ui, "Links", None, app, |ui, app| {
        big(ui, app, "link", "Link", "ui.link", json!({}));
        big(ui, app, "commentAdd", "Comment", "ui.comment", json!({}));
    });
    group(ui, "Text", None, app, |ui, app| {
        menu_button(ui, app, "textBox", "Text\nBox", true, "", menus::text_boxes);
        big(ui, app, "screenTip", "ScreenTip", "ui.screenTip", json!({}));
        big(ui, app, "object", "Object", "ui.insertObject", json!({}));
        menu_button(ui, app, "field", "Field", true, "insert.field", |ui, app| {
            for (key, en, es) in visiocraft_engine::doc::fields::FIELDS {
                mi(ui, app, l(en, es), "insert.field", json!({"field": key}));
            }
            let names: Vec<String> =
                app.selected().and_then(|id| app.session.shape(id)).map(|s| s.props().map(|p| p.0.to_string()).collect()).unwrap_or_default();
            if !names.is_empty() {
                ui.separator();
            }
            for n in names.iter().take(40) {
                mi(ui, app, &format!("{}: {n}", l("Data", "Dato")), "insert.field", json!({"field": format!("data:{n}")}));
            }
        });
        menu_button(ui, app, "symbol", "Symbol", true, "insert.symbol", symbols);
    });
}

fn symbols(ui: &mut Ui, app: &mut VisioApp) {
    let t = Tokens::get(ui.ctx());
    let have: Vec<char> = SYMBOLS.chars().filter(|c| visiocraft_text::has_glyph(*c)).collect();
    for line in have.chunks(10) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = vec2(1.0, 1.0);
            for c in line {
                let (r, resp) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::click());
                if resp.hovered() {
                    ui.painter().rect_filled(r, 3.0, t.hover);
                }
                ui.painter().text(r.center(), Align2::CENTER_CENTER, c, regular(15.0), t.text);
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, c.to_string()));
                if resp.clicked() {
                    let _ = app.run("insert.symbol", json!({"symbol": c.to_string()}));
                    ui.close();
                }
            }
        });
    }
}

fn draw(app: &mut VisioApp, ui: &mut Ui) {
    group(ui, "Pen Tools", None, app, |ui, app| {
        let tool = app.canvas.tool;
        big_toggle(ui, app, "pen", "Pen", "ui.tool", json!({"tool": "pen"}), tool == Tool::Pen);
        big_toggle(ui, app, "highlight", "Highlighter", "ui.tool", json!({"tool": "highlighter"}), tool == Tool::Highlighter);
        big_toggle(ui, app, "eraser", "Stroke\nEraser", "ui.tool", json!({"tool": "eraser"}), tool == Tool::Eraser);
        big_toggle(ui, app, "pointer", "Pointer\nTool", "ui.tool", json!({"tool": "pointer"}), tool == Tool::Pointer);
    });
    group(ui, "Pens", None, app, |ui, app| {
        let r = menu_button(ui, app, "pen", "Color", true, "", |ui, app| color_grid(ui, app, "ui.penColor", "color"));
        let bar = Rect::from_center_size(egui::pos2(r.center().x, r.min.y + 36.5), vec2(28.0, 4.0));
        ui.painter().rect_filled(bar, 0.0, crate::ribbon::color32(&app.ui.pen_color));
        menu_button(ui, app, "strokeWeight", "Thickness", true, "", |ui, app| {
            for w in [0.75, 1.5, 2.25, 3.0, 4.5, 6.0, 10.0] {
                let mark = if (app.ui.pen_width - w).abs() < 0.01 { "check" } else { "" };
                mi_icon(ui, app, mark, &format!("{w} pt"), "ui.penWidth", json!({"width": w}));
            }
        });
    });
    group(ui, "Create", None, app, |ui, app| {
        stack(ui, |ui| {
            ui.add_space(8.0);
            small(ui, app, "closeInk", Some("Close Ink Shape"), "Close Ink Shape", "ui.inkClose", json!({}), false);
            ui.add_space(6.0);
            let auto = app.ui.ink_auto;
            check(ui, app, "Automatically Create Ink Shapes", "ui.inkAuto", json!({}), auto);
        });
    });
    group(ui, "Convert", None, app, |ui, app| {
        big(ui, app, "inkToText", "Convert\nto Text", "ui.inkToText", json!({}));
        big(ui, app, "inkToShape", "Convert\nto Shape", "ink.toShapes", json!({}));
    });
    group(ui, "Close", None, app, |ui, app| {
        big(ui, app, "closePen", "Close\nPen Tools", "ui.closePen", json!({}));
    });
}

/// A theme in small: its colour with "Aa" and three joined shapes in its accents.
fn theme_tile(p: &egui::Painter, r: Rect, th: &Theme, letters: bool) {
    let at = |x: f32, y: f32| pos2(r.min.x + r.width() * x, r.min.y + r.height() * y);
    let back = if letters { th.accent.first().map_or(th.line.as_str(), String::as_str) } else { th.fill.as_str() };
    let r_back = Rect::from_min_max(at(0.0, 0.05), at(if letters { 0.86 } else { 1.0 }, 0.95));
    p.rect_filled(r_back, 1.0, color32(back));
    if !letters {
        p.rect_stroke(r_back, 1.0, Stroke::new(1.0, color32(&th.line)), egui::StrokeKind::Inside);
    }
    let edge = Stroke::new(1.0, Color32::WHITE);
    for (i, (x, y)) in [(0.66, 0.42), (0.56, 0.28), (0.42, 0.14)].into_iter().enumerate() {
        let c = th.accent.get(3_usize.saturating_sub(i)).map_or(th.line.as_str(), String::as_str);
        let s = Rect::from_min_max(at(x, y), at(x + 0.32, y + 0.44));
        p.rect_filled(s, 0.0, color32(if letters || i == 0 { c } else { &th.line }));
        p.rect_stroke(s, 0.0, edge, egui::StrokeKind::Inside);
    }
    if letters {
        p.text(at(0.07, 0.62), Align2::LEFT_CENTER, "Aa", regular(12.0), Color32::WHITE);
    }
}

fn design(app: &mut VisioApp, ui: &mut Ui) {
    group(ui, "Page Setup", Some("ui.pageSetup"), app, |ui, app| {
        menu_button(ui, app, "orientation", "Orientation", true, "page.setSize", |ui, app| {
            let (w, h) = app.session.page().map(|p| (p.width, p.height)).unwrap_or((11.0, 8.5));
            mi(ui, app, "Portrait", "page.setSize", json!({"width": w.min(h), "height": w.max(h)}));
            mi(ui, app, "Landscape", "page.setSize", json!({"width": w.max(h), "height": w.min(h)}));
        });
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
        let auto = app.session.page().is_some_and(|p| p.auto_size.is_some());
        big_toggle(ui, app, "autoSize", "Auto\nSize", "page.autoExpand", json!({"value": !auto}), auto);
        menu_button(ui, app, "scale", "Drawing\nScale", true, "page.setScale", |ui, app| {
            for sc in ["none", "1:10", "1:50", "1:100", "1:200", "1/4\" = 1'", "1/8\" = 1'"] {
                mi(ui, app, sc, "page.setScale", json!({"scale": sc}));
            }
        });
    });
    let themes = visiocraft_engine::doc::themes();
    let current = app.session.doc.theme.clone();
    group(ui, "Themes", None, app, |ui, app| {
        let items: Vec<Choice> = themes
            .iter()
            .map(|th| Choice { name: th.name.clone(), id: "design.theme", params: json!({"name": th.name}), checked: th.name == current.name })
            .collect();
        let tile = |p: &egui::Painter, r: Rect, i: usize| {
            if let Some(th) = themes.get(i) {
                theme_tile(p, r, th, true);
            }
        };
        gallery(ui, app, 6, vec2(62.0, 54.0), &items, &tile, |_, _| {});
    });
    group(ui, "Variants", None, app, |ui, app| {
        let base = themes.iter().find(|t| t.name == current.name).cloned().unwrap_or_else(|| current.clone());
        let looks: Vec<Theme> = (0..4).map(|n| base.variant(n)).collect();
        let names = [l("Original", "Original"), l("Soft", "Suave"), l("Solid", "Intensa"), l("Outline", "Contorno")];
        let items: Vec<Choice> = names
            .iter()
            .enumerate()
            .map(|(n, name)| Choice {
                name: name.to_string(),
                id: "design.variant",
                params: json!({"variant": n}),
                checked: usize::try_from(current.variant).is_ok_and(|v| v == n),
            })
            .collect();
        let tile = |p: &egui::Painter, r: Rect, i: usize| {
            if let Some(th) = looks.get(i) {
                theme_tile(p, r, th, false);
            }
        };
        gallery(ui, app, 4, vec2(60.0, 54.0), &items, &tile, |_, _| {});
    });
    group(ui, "Backgrounds", Some("ui.pageSetup"), app, |ui, app| {
        menu_button(ui, app, "backgrounds", "Backgrounds", true, "", |ui, app| {
            for (id, en, es) in visiocraft_engine::cmd::graphics::BACKGROUNDS {
                mi(ui, app, l(en, es), "page.backgroundStyle", json!({"style": id}));
            }
            mi(ui, app, "No background", "page.backgroundStyle", json!({"style": "none"}));
            ui.separator();
            ui.menu_button(tl("Background page"), |ui| {
                mi(ui, app, "None", "page.setBackground", json!({"background": null}));
                let bgs: Vec<(u32, String)> = app.session.doc.pages.iter().filter(|p| p.background).map(|p| (p.id, p.name.clone())).collect();
                for (id, name) in bgs {
                    mi(ui, app, &name, "page.setBackground", json!({"background": id}));
                }
                mi(ui, app, "New background page", "page.add", json!({"background": true}));
            });
        });
        menu_button(ui, app, "pageBorders", "Borders &\nTitles", true, "page.title", |ui, app| {
            mi(ui, app, "Simple", "page.title", json!({"style": "simple"}));
            mi(ui, app, "Band", "page.title", json!({"style": "band"}));
            mi(ui, app, "None", "page.title", json!({"style": "none"}));
        });
    });
    group(ui, "Layout", Some("ui.layoutOptions"), app, |ui, app| {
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
        menu_button(ui, app, "shape.elbowConnector", "Connectors", true, "", |ui, app| {
            for (n, st) in [("Orthogonal", "orthogonal"), ("Straight", "straight"), ("Curved", "curved")] {
                mi(ui, app, n, "connector.setStyle", json!({"style": st}));
            }
            ui.separator();
            let mark = if app.session.view.line_jumps { "check" } else { "" };
            mi_icon(ui, app, mark, "Line Jumps", "view.lineJumps", json!({}));
            mi_icon(ui, app, "reroute", "Reroute", "connector.reroute", json!({}));
            ui.separator();
            ui.menu_button(tl("Arrows"), |ui| menus::arrows(ui, app));
        });
    });
}

/// The ways to show linked data, in small and in grey: text, bar, flag, colour, all.
const GRAPHICS: [(&str, &str, &str); 6] = [
    ("none", "None", "Ninguno"),
    ("text", "Text", "Texto"),
    ("bar", "Data bars", "Barras de datos"),
    ("icon", "Flags", "Indicadores"),
    ("color", "Color by value", "Color por valor"),
    ("combo", "Text and bars", "Texto y barras"),
];

fn graphic_tile(p: &egui::Painter, r: Rect, i: usize) {
    let (soft, dark) = (Color32::from_gray(0xC4), Color32::from_gray(0x8C));
    let at = |x: f32, y: f32| pos2(r.min.x + r.width() * x, r.min.y + r.height() * y);
    let bar = |x0: f32, y0: f32, x1: f32, y1: f32, c: Color32| {
        p.rect_filled(Rect::from_min_max(at(x0, y0), at(x1, y1)), 1.0, c);
    };
    match i {
        0 => {
            p.rect_stroke(Rect::from_min_max(at(0.1, 0.1), at(0.9, 0.9)), 1.0, Stroke::new(1.0, soft), egui::StrokeKind::Inside);
        }
        1 => {
            bar(0.02, 0.32, 0.34, 0.42, soft);
            bar(0.48, 0.28, 0.98, 0.42, dark);
            bar(0.02, 0.62, 0.34, 0.72, soft);
            bar(0.48, 0.58, 0.82, 0.72, dark);
        }
        2 => {
            bar(0.02, 0.2, 0.98, 0.42, soft);
            bar(0.02, 0.2, 0.7, 0.42, dark);
            bar(0.02, 0.58, 0.98, 0.8, soft);
            bar(0.02, 0.58, 0.4, 0.8, dark);
        }
        3 => {
            for (k, c) in
                [(0, Color32::from_rgb(0x5B, 0x9E, 0x6F)), (1, Color32::from_rgb(0xD8, 0xB0, 0x3C)), (2, Color32::from_rgb(0xC7, 0x5B, 0x52))]
            {
                let y = 0.22 + 0.28 * k as f32;
                bar(0.12, y - 0.1, 0.15, y + 0.13, dark);
                p.add(egui::Shape::convex_polygon(vec![at(0.15, y - 0.1), at(0.36, y - 0.03), at(0.15, y + 0.05)], c, Stroke::NONE));
                bar(0.48, y - 0.06, 0.95, y + 0.04, soft);
            }
        }
        4 => {
            for (k, c) in [Color32::from_rgb(0xBF, 0xE0, 0xC8), Color32::from_rgb(0xF3, 0xE1, 0xA6), Color32::from_rgb(0xEC, 0xBE, 0xB6)]
                .into_iter()
                .enumerate()
            {
                let x = 0.03 + 0.33 * k as f32;
                bar(x, 0.25, x + 0.28, 0.75, c);
            }
        }
        _ => {
            bar(0.02, 0.18, 0.98, 0.8, soft);
            bar(0.02, 0.18, 0.12, 0.8, dark);
            bar(0.2, 0.3, 0.6, 0.4, dark);
            bar(0.2, 0.55, 0.85, 0.68, dark);
        }
    }
}

fn data(app: &mut VisioApp, ui: &mut Ui) {
    let last = app.session.doc.data.last().map(|d| d.name.clone());
    group(ui, "External Data", None, app, |ui, app| {
        big(ui, app, "importQuick", "Quick\nImport", "ui.quickImport", json!({}));
        big(ui, app, "importCustom", "Custom\nImport", "ui.importData", json!({}));
        menu_button(ui, app, "refreshAll", "Refresh\nAll", true, "", |ui, app| {
            mi(ui, app, "Refresh All", "data.refresh", json!({}));
            let names: Vec<String> = app.session.doc.data.iter().map(|d| d.name.clone()).take(40).collect();
            for n in names {
                mi(ui, app, &format!("{} {n}", tl("Refresh")), "data.refresh", json!({"source": n}));
            }
        });
    });
    group(ui, "Data Graphics", None, app, |ui, app| {
        let kinds: Vec<String> = app.session.doc.data_rules.iter().map(|r| r.kind.clone()).collect();
        let now = match kinds.as_slice() {
            [] => "none",
            [first, rest @ ..] if rest.iter().all(|k| k == first) => first.as_str(),
            _ => "combo",
        };
        let items: Vec<Choice> = GRAPHICS
            .iter()
            .map(|(id, en, es)| {
                let ready = last.is_some() || *id == "none";
                // Without data there is nothing to show: the import is the first step.
                let (cmd, params) = if ready { ("data.graphicStyle", json!({"style": id})) } else { ("ui.importData", json!({})) };
                Choice { name: l(en, es).to_string(), id: cmd, params, checked: now == *id }
            })
            .collect();
        gallery(ui, app, 5, vec2(68.0, 54.0), &items, &graphic_tile, |_, _| {});
        stack(ui, |ui| {
            menu_button(ui, app, "dataGraphic", "Position", false, "", |ui, app| {
                for (n, p) in [("Inside", "inside"), ("Right", "right"), ("Left", "left"), ("Above", "above"), ("Below", "below")] {
                    let mark = if app.session.doc.meta.graphic_position == p { "check" } else { "" };
                    mi_icon(ui, app, mark, n, "data.graphicPosition", json!({"position": p}));
                }
            });
            small(ui, app, "configure", Some("Configure"), "Configure data graphics", "ui.pane", json!({"pane": "fields"}), false);
            small(ui, app, "spacing", Some("Automatic Spacing"), "Automatic Spacing", "data.autoSpacing", json!({}), false);
        });
    });
    group(ui, "Display Data", None, app, |ui, app| {
        menu_button(ui, app, "legend", "Insert\nLegend", true, "", |ui, app| {
            mi(ui, app, "Horizontal", "data.legend", json!({"orientation": "horizontal"}));
            mi(ui, app, "Vertical", "data.legend", json!({"orientation": "vertical"}));
        });
    });
    group(ui, "Show/Hide", None, app, |ui, app| {
        stack(ui, |ui| {
            for (label, pane, id) in [
                ("Shape Data Window", Pane::Shape, "shape"),
                ("External Data Window", Pane::Data, "data"),
                ("Data Graphic Fields", Pane::Fields, "fields"),
            ] {
                let on = app.ui.pane == Some(pane);
                check(ui, app, label, "ui.pane", json!({"pane": id}), on);
            }
        });
    });
    group(ui, "Advanced Data Linking", None, app, |ui, app| {
        stack(ui, |ui| {
            // The newest table; without one, the pane where it is brought in.
            match last.clone() {
                Some(source) => small(ui, app, "linkData", Some("Link Data"), "Link data", "data.link", json!({"source": source}), false),
                None => small(ui, app, "linkData", Some("Link Data"), "Link data", "ui.importData", json!({}), false),
            };
            menu_button(ui, app, "dataGraphic", "Data Graphics", false, "", |ui, app| {
                mi(ui, app, "New data graphic…", "ui.pane", json!({"pane": "fields"}));
                mi(ui, app, "Remove data graphics", "data.graphicStyle", json!({"style": "none"}));
            });
        });
    });
    group(ui, "Create from Data", None, app, |ui, app| {
        stack(ui, |ui| {
            small(ui, app, "orgChart", Some("Org Chart from CSV"), "Org Chart from CSV", "ui.orgFromCsv", json!({}), false);
            small(ui, app, "erd", Some("ER from SQL"), "ER from SQL", "ui.erFromSql", json!({}), false);
            small(ui, app, "process", Some("Flowchart from Table"), "Flowchart from Table", "ui.dataToFlowchart", json!({}), false);
        });
    });
}

fn process(app: &mut VisioApp, ui: &mut Ui) {
    group(ui, "Subprocess", None, app, |ui, app| {
        big(ui, app, "newSubprocess", "Create\nNew", "process.newSubprocess", json!({}));
        menu_button(ui, app, "linkExisting", "Link to\nExisting", true, "", |ui, app| {
            let here = app.session.page;
            let pages: Vec<String> =
                app.session.doc.pages.iter().filter(|p| !p.background && p.id != here).map(|p| p.name.clone()).take(60).collect();
            if pages.is_empty() {
                ui.label(l("The drawing has no other pages.", "El dibujo no tiene más páginas."));
            }
            for p in pages {
                mi(ui, app, &p, "process.linkPage", json!({"page": p}));
            }
            ui.separator();
            mi(ui, app, "Other link…", "ui.link", json!({}));
        });
        big(ui, app, "subFromSelection", "Create from\nSelection", "process.subprocess", json!({}));
    });
    group(ui, "Diagram Validation", None, app, |ui, app| {
        menu_button(ui, app, "validate", "Check\nDiagram", true, "", |ui, app| {
            mi_icon(ui, app, "validate", "Check Diagram", "ui.checkDiagram", json!({}));
            mi_icon(ui, app, "reroute", "Show ignored issues again", "diagram.unignore", json!({}));
        });
        stack(ui, |ui| {
            ui.add_space(6.0);
            small_split(ui, app, "ignoreIssue", "Ignore This Issue", "ui.ignoreIssue", json!({}), None, |ui, app| {
                mi(ui, app, "Ignore This Issue", "ui.ignoreIssue", json!({}));
                mi(ui, app, "Ignore This Rule", "ui.ignoreIssue", json!({"rule": true}));
                mi(ui, app, "Stop Ignoring Issues", "diagram.unignore", json!({}));
            });
            ui.add_space(6.0);
            let on = app.ui.pane == Some(Pane::Issues);
            check(ui, app, "Issues Window", "ui.pane", json!({"pane": "issues"}), on);
        });
    });
    group(ui, "Workflow", None, app, |ui, app| {
        big(ui, app, "workflowImport", "Import", "ui.workflowImport", json!({}));
        big(ui, app, "workflowExport", "Export", "ui.workflowExport", json!({}));
        big(ui, app, "stages", "Stage\nOutline", "workflow.stages", json!({}));
        big(ui, app, "workflowCreate", "Create\nWorkflow", "workflow.create", json!({}));
    });
    group(ui, "Diagram as Code", None, app, |ui, app| {
        let on = app.ui.pane == Some(Pane::Code);
        big_toggle(ui, app, "code", "Code\nEditor", "ui.pane", json!({"pane": "code"}), on);
    });
}

fn languages(ui: &mut Ui, app: &mut VisioApp) {
    for (name, code) in [("Español", "es"), ("English", "en")] {
        let mark = if crate::i18n::language() == code { "check" } else { "" };
        mi_icon(ui, app, mark, name, "ui.language", json!({"language": code}));
    }
}

fn review(app: &mut VisioApp, ui: &mut Ui) {
    group(ui, "Proofing", None, app, |ui, app| {
        big(ui, app, "spelling", "Spelling", "review.spelling", json!({}));
        big(ui, app, "synonyms", "Thesaurus", "ui.synonyms", json!({}));
    });
    group(ui, "Accessibility", None, app, |ui, app| {
        big(ui, app, "accessibility", "Check\nAccessibility", "review.accessibility", json!({}));
    });
    group(ui, "Language", None, app, |ui, app| {
        menu_button(ui, app, "language", "Language", true, "", languages);
    });
    group(ui, "Comments", None, app, |ui, app| {
        big(ui, app, "commentAdd", "New\nComment", "ui.comment", json!({}));
        menu_button(ui, app, "comment", "Comments\nPane", true, "", |ui, app| {
            mi_icon(ui, app, "showComments", "Comments Pane", "ui.pane", json!({"pane": "comments"}));
            let mark = if app.ui.hide_comments { "" } else { "check" };
            mi_icon(ui, app, mark, "Show comment marks", "ui.commentMarks", json!({}));
        });
        big_toggle(ui, app, "pen", "Ink", "ui.openPen", json!({}), app.ui.pen_tab);
    });
    group(ui, "Reports", None, app, |ui, app| {
        big(ui, app, "reports", "Shape\nReports", "ui.report", json!({}));
    });
    group(ui, "Collaborate", None, app, |ui, app| {
        big(ui, app, "share", "Share\nLive", "ui.pane", json!({"pane": "live"}));
        big(ui, app, "user", "People", "ui.pane", json!({"pane": "live"}));
        big(ui, app, "replay", "Version\nHistory", "ui.pane", json!({"pane": "live"}));
    });
}

/// Every task pane, for Task Panes ▾.
const PANES: [(&str, &str, Pane, &str); 13] = [
    ("properties", "Shape Data", Pane::Shape, "shape"),
    ("shapeEffects", "Format Shape", Pane::Format, "format"),
    ("layers", "Layers", Pane::Layers, "layers"),
    ("comment", "Comments", Pane::Comments, "comments"),
    ("validate", "Issues", Pane::Issues, "issues"),
    ("data", "External Data", Pane::Data, "data"),
    ("dataGraphic", "Data Graphic Fields", Pane::Fields, "fields"),
    ("reports", "Shape Reports", Pane::Report, "report"),
    ("macroRecord", "Macros", Pane::Macros, "macros"),
    ("code", "Diagram as Code", Pane::Code, "code"),
    ("shapeSheet", "Shape Sheet", Pane::Sheet, "sheet"),
    ("share", "Live Session", Pane::Live, "live"),
    ("assistant", "Assistant", Pane::Assistant, "assistant"),
];

fn view(app: &mut VisioApp, ui: &mut Ui) {
    let v = app.session.view.clone();
    group(ui, "Views", None, app, |ui, app| {
        big(ui, app, "present", "Presentation\nMode", "present.start", json!({}));
    });
    group(ui, "Show", Some("ui.viewOptions"), app, |ui, app| {
        stack(ui, |ui| {
            ui.add_space(6.0);
            check(ui, app, "Ruler", "view.rulers", json!({}), v.rulers);
            ui.add_space(6.0);
            check(ui, app, "Grid", "view.grid", json!({}), v.grid);
        });
        stack(ui, |ui| {
            ui.add_space(6.0);
            check(ui, app, "Page Breaks", "view.pageBreaks", json!({}), v.page_breaks);
            ui.add_space(6.0);
            check(ui, app, "Guides", "view.guides", json!({}), v.guides);
        });
        menu_button(ui, app, "panesList", "Task\nPanes", true, "", |ui, app| {
            let mark = if app.ui.shapes_panel { "check" } else { "shapes" };
            mi_icon(ui, app, mark, "Shapes", "ui.shapesPanel", json!({}));
            let mark = if app.session.view.pan_zoom { "check" } else { "navPane" };
            mi_icon(ui, app, mark, "Pan & Zoom", "view.panZoom", json!({}));
            ui.separator();
            for (icon, name, pane, id) in PANES {
                let icon = if app.ui.pane == Some(pane) { "check" } else { icon };
                mi_icon(ui, app, icon, name, "ui.pane", json!({"pane": id}));
            }
        });
    });
    group(ui, "Zoom", None, app, |ui, app| {
        stack(ui, |ui| {
            menu_button(ui, app, "zoom", "Zoom", false, "", |ui, app| {
                mi_icon(ui, app, "zoom", "Zoom…", "ui.zoomDialog", json!({}));
                mi_icon(ui, app, "plus", "Zoom in", "ui.zoom", json!({"by": 1.25}));
                mi_icon(ui, app, "minus", "Zoom out", "ui.zoom", json!({"by": 0.8}));
                for pct in [200, 100, 75, 50] {
                    mi_icon(ui, app, "", &format!("{pct}%"), "ui.zoom", json!({"to": f64::from(pct) / 100.0}));
                }
            });
            small(ui, app, "fitWindow", Some("Fit to Window"), "Fit to Window", "ui.zoomFit", json!({}), false);
            small(ui, app, "pageWidth", Some("Page Width"), "Page Width", "ui.zoomWidth", json!({}), false);
        });
    });
    group(ui, "Visual Aids", Some("ui.viewOptions"), app, |ui, app| {
        stack(ui, |ui| {
            check(ui, app, "Dynamic Grid", "view.dynamicGrid", json!({}), v.dynamic_grid);
            check(ui, app, "AutoConnect", "view.autoConnect", json!({}), v.auto_connect);
            check(ui, app, "Connection Points", "view.connectionPoints", json!({}), v.connection_points);
        });
        stack(ui, |ui| {
            check(ui, app, "Snap to Grid", "view.snap", json!({}), v.snap);
            check(ui, app, "Glue to Shapes", "view.glue", json!({}), v.glue_to_shapes);
        });
    });
    group(ui, "Window", None, app, |ui, app| {
        big(ui, app, "addWindow", "New\nWindow", "ui.newWindow", json!({}));
        big(ui, app, "arrangeWindows", "Arrange\nAll", "ui.arrangeWindows", json!({}));
        big(ui, app, "cascade", "Cascade", "ui.cascadeWindows", json!({}));
        menu_button(ui, app, "switchWindows", "Switch\nWindows", true, "", |ui, app| {
            for i in 0..=app.windows.len() {
                mi(ui, app, &crate::windows::title(app, i), "ui.switchWindow", json!({"index": i}));
            }
        });
    });
    group(ui, "Macros", None, app, |ui, app| {
        big(ui, app, "macros", "Macros", "ui.pane", json!({"pane": "macros"}));
        menu_button(ui, app, "addins", "Plugins", true, "", plugins);
    });
    group(ui, "Appearance", None, app, |ui, app| {
        big_toggle(ui, app, "darkMode", "Dark\nMode", "ui.dark", json!({}), app.ui.dark);
        menu_button(ui, app, "language", "Language", true, "", languages);
    });
}

fn plugins(ui: &mut Ui, app: &mut VisioApp) {
    let list = app.session.run("plugin.list", &json!({})).ok();
    let list = list.and_then(|v| v.get("plugins").and_then(Value::as_array).cloned()).unwrap_or_default();
    for p in list {
        let name = p.get("name").and_then(Value::as_str).unwrap_or("").to_string();
        if p.get("on").and_then(Value::as_bool) == Some(false) {
            continue;
        }
        mi(ui, app, &name, "plugin.run", json!({"name": name}));
    }
    ui.separator();
    mi(ui, app, "Install plugin…", "ui.installPlugin", json!({}));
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
                    // Greyed until a shape made from a master is selected.
                    big(ui, app, "editor", "Edit\nMaster", "master.edit", json!({}));
                }
            }
        }
    });
    group(ui, "Code", None, app, |ui, app| {
        big(ui, app, "documentTemplate", "Commands", "ui.pane", json!({"pane": "commands"}));
        menu_button(ui, app, "addins", "Plugins", true, "", plugins);
    });
}

fn board(app: &mut VisioApp, ui: &mut Ui) {
    group(ui, "Sticky Notes", None, app, |ui, app| {
        let tool = app.canvas.tool;
        big_toggle(ui, app, "sticky", "Sticky\nNote", "ui.tool", json!({"tool": "sticky"}), tool == Tool::Sticky);
        let t = Tokens::get(ui.ctx());
        ui.vertical(|ui| {
            ui.add_space(12.0);
            ui.spacing_mut().item_spacing = vec2(3.0, 3.0);
            for chunk in STICKY.chunks(4) {
                ui.horizontal(|ui| {
                    for c in chunk {
                        let (r, resp) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::click());
                        let chosen = app.ui.sticky_color == *c;
                        ui.painter().rect_filled(r, 2.0, color32(c));
                        ui.painter().rect_stroke(
                            r,
                            2.0,
                            Stroke::new(if chosen { 2.0 } else { 1.0 }, if chosen { t.edge } else { t.border }),
                            egui::StrokeKind::Inside,
                        );
                        let about = l("The colour of new notes and of the selected ones.", "El color de las notas nuevas y de las seleccionadas.");
                        let name = l("Note colour", "Color de nota");
                        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{name} {c}")));
                        let resp = resp.on_hover_ui(|ui| crate::widgets::tip_card(ui, name, Some(about), None));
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

fn help(app: &mut VisioApp, ui: &mut Ui) {
    group(ui, "Help", None, app, |ui, app| {
        big(ui, app, "help", "Help", "ui.help", json!({}));
        big(ui, app, "support", "Contact\nSupport", "ui.support", json!({}));
        big(ui, app, "smile", "Feedback", "ui.feedback", json!({}));
        big(ui, app, "learn", "Show\nTraining", "ui.learn", json!({}));
    });
    group(ui, "Program", None, app, |ui, app| {
        big(ui, app, "documentTemplate", "Keyboard\nShortcuts", "ui.shortcuts", json!({}));
        big(ui, app, "info", "About\nVisioCraft", "ui.about", json!({}));
        big(ui, app, "icons", "Icon\nGallery", "ui.icons", json!({}));
        big_toggle(ui, app, "assistant", "Assistant", "ui.pane", json!({"pane": "assistant"}), app.ui.pane == Some(Pane::Assistant));
    });
}

// Menus shared by the ribbon, the toolbar next to the selection and the context menu.
