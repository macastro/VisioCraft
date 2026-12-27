//! Every button and menu entry of the ribbon clicked with a real pointer, and every page, pane
//! and window drawn small and large: nothing panics, nothing is wired to a command that does not
//! exist or to wrong parameters, every control has its description and its icon.

use egui::{Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, vec2};
use serde_json::json;

use super::*;
use crate::widgets::{BUTTONS, PAGE_TABS, ROWS};

pub(crate) struct Window {
    pub ctx: egui::Context,
    pub app: VisioApp,
    size: egui::Vec2,
    time: f64,
}

impl Window {
    pub fn new(size: egui::Vec2) -> Window {
        let mut s = Session::new();
        s.run("file.new", &json!({"template": "flowchart"})).unwrap();
        s.run("select.all", &json!({})).unwrap();
        s.dirty = false;
        let mut app = VisioApp::new(s);
        app.ui.shapes_panel = false;
        Window { ctx: egui::Context::default(), app, size, time: 1.0 }
    }

    pub fn frame(&mut self, events: Vec<Event>) {
        BUTTONS.with(|b| b.borrow_mut().clear());
        ROWS.with(|b| b.borrow_mut().clear());
        PAGE_TABS.with(|b| b.borrow_mut().clear());
        self.time += 0.05;
        let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)), events, time: Some(self.time), ..RawInput::default() };
        let app = &mut self.app;
        let mut out = self.ctx.run_ui(input, |ui| app.draw(ui));
        out.textures_delta.clear();
    }

    pub fn frames(&mut self, n: usize) {
        for _ in 0..n {
            self.frame(vec![]);
        }
    }

    pub fn press(&mut self, pos: Pos2, button: PointerButton) {
        let ev = |pressed| Event::PointerButton { pos, button, pressed, modifiers: Modifiers::NONE };
        self.frame(vec![Event::PointerMoved(pos)]);
        self.frame(vec![ev(true)]);
        self.frame(vec![ev(false)]);
        self.frames(2);
    }

    pub fn click(&mut self, pos: Pos2) {
        self.press(pos, PointerButton::Primary);
    }

    pub fn key(&mut self, key: Key, modifiers: Modifiers) {
        self.frame(vec![Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }]);
        self.frames(1);
    }
}

pub(crate) fn drawn(list: &'static std::thread::LocalKey<std::cell::RefCell<Vec<(String, Rect)>>>) -> Vec<(String, Rect)> {
    list.with(|b| b.borrow().clone())
}

/// A control wired to something that does not exist, or with wrong parameters.
fn miswired(e: &str) -> bool {
    ["no existe el comando", "no existe el parámetro", "falta «", "tipo equivocado", "no tab", "no pane", "no tool"].iter().any(|w| e.contains(w))
}

fn sweep(tabs: &[&str]) {
    sweep_part(tabs, 0, 1);
}

/// One of the `parts` a long tab is divided into, so that they run at the same time.
fn sweep_part(tabs: &[&str], part: usize, parts: usize) {
    let size = vec2(2600.0, 900.0);
    let (mut clicked, mut rows) = (0, 0);
    for tab in tabs {
        let open = || {
            let mut w = Window::new(size);
            w.app.ui.tab = tab.to_string();
            w.frames(3);
            w
        };
        // Only the ribbon's: the title bar and the tab row are above it.
        let ribbon = |all: Vec<(String, Rect)>| all.into_iter().filter(|b| b.1.min.y >= titlebar::TITLE_H + ribbon::TABS_H).collect::<Vec<_>>();
        let buttons = {
            let _w = open();
            ribbon(drawn(&BUTTONS))
        };
        assert!(buttons.len() >= 3, "{tab}: {} buttons", buttons.len());
        for (name, r) in buttons.iter().skip(part).step_by(parts) {
            let mut w = open();
            w.click(r.center());
            clicked += 1;
            assert!(!miswired(&w.app.ui.error), "{tab} › {name}: {}", w.app.ui.error);
            let menu = drawn(&ROWS);
            for (label, _) in &menu {
                let mut w = open();
                w.click(r.center());
                let Some(at) = drawn(&ROWS).into_iter().find(|m| m.0 == *label) else { continue };
                w.click(at.1.center());
                rows += 1;
                assert!(!miswired(&w.app.ui.error), "{tab} › {name} › {label}: {}", w.app.ui.error);
            }
        }
    }
    crate::tips::MISSING.with(|m| assert!(m.borrow().is_empty(), "without a description in tips.rs: {:?}", m.borrow()));
    crate::icons::UNDRAWN.with(|u| assert!(u.borrow().is_empty(), "icons without a drawing: {:?}", u.borrow()));
    assert!(clicked > 10 / parts && rows > 0, "{clicked} buttons, {rows} menu entries");
}

#[test]
fn every_button_of_home_1() {
    sweep_part(&["Home"], 0, 4);
}

#[test]
fn every_button_of_home_2() {
    sweep_part(&["Home"], 1, 4);
}

#[test]
fn every_button_of_home_3() {
    sweep_part(&["Home"], 2, 4);
}

#[test]
fn every_button_of_home_4() {
    sweep_part(&["Home"], 3, 4);
}

#[test]
fn every_button_of_insert_and_draw() {
    sweep(&["Insert", "Draw"]);
}

#[test]
fn every_button_of_design() {
    sweep(&["Design"]);
}

#[test]
fn every_button_of_data_and_process() {
    sweep(&["Data", "Process"]);
}

#[test]
fn every_button_of_review_and_view() {
    sweep(&["Review", "View"]);
}

#[test]
fn every_button_of_developer_board_and_help() {
    sweep(&["Developer", "Board", "Help"]);
}

/// What the ribbon offered before its redesign is still on it.
#[test]
fn the_redesign_lost_no_option() {
    let now: String = [include_str!("ribbon_tabs.rs"), include_str!("ribbon.rs"), include_str!("menus.rs")].concat().split_whitespace().collect();
    let before = [
        r#""edit.paste""#,
        r#""shape.duplicate""#,
        r#""edit.cut""#,
        r#""edit.copy""#,
        r#""edit.undo""#,
        r#""format.painter""#,
        r#"("pointer","PointerTool","pointer""#,
        r#""tool":"pen""#,
        r#""tool":"highlighter""#,
        r#""tool":"eraser""#,
        r#""tool":"sticky""#,
        r#""tool":"frame""#,
        r#""tool":"text""#,
        r#""view.connectionPoints""#,
        r#""format.font",json!({"size":s})"#,
        r#""ui.fontStep",json!({"by":2})"#,
        r#""ui.fontStep",json!({"by":-2})"#,
        r#""bold""#,
        r#""italic""#,
        r#""underline""#,
        r#"color_grid(ui,app,"format.font""#,
        r#"color_grid(ui,app,"format.fill""#,
        r#"color_grid(ui,app,"format.line""#,
        r#""AlignBottom","Alinearenlaparteinferior",k('b','f'),"bottom""#,
        r#""format.shadow""#,
        r#""format.quickStyle""#,
        r#""format.fill"=>Extra{default:Some(theme.fill.clone()),none:Some("#,
        r#""format.line"=>Extra{default:Some(theme.line.clone()),none:Some("#,
        r#""weight":w"#,
        r#""pattern":p"#,
        r#""rounding":0.0625"#,
        r#""rounding":0.0}"#,
        r#"("Onetomany",10,11)"#,
        r#""arrange.align""#,
        r#""axis":"horizontal""#,
        r#""axis":"vertical""#,
        r#""degrees":-90"#,
        r#""degrees":90"#,
        r#""shape.flip""#,
        r#""arrange.bringToFront""#,
        r#""arrange.sendToBack""#,
        r#""arrange.group""#,
        r#""arrange.ungroup""#,
        r#""ui.find""#,
        r#""select.all""#,
        r#"("Containers","container")"#,
        r#""pane":"layers""#,
        r#""page.add",json!({})"#,
        r#""page.add",json!({"background":true})"#,
        r#""page.duplicate""#,
        r#""ui.insertPicture""#,
        r#""insert.text""#,
        r#""insert.callout""#,
        r#""container.add",json!({})"#,
        r#""kind":"list""#,
        r#""lane.add""#,
        r#""dimension.add""#,
        r#""ui.link""#,
        r#""ui.comment""#,
        r#""ink.toShapes""#,
        r#""page.setSize""#,
        r#""page.autoSize""#,
        r#""page.setScale""#,
        r#""design.theme""#,
        r#""page.title",json!({"style":"simple"})"#,
        r#""page.title",json!({"style":"band"})"#,
        r#""page.title",json!({"style":"none"})"#,
        r#""page.setBackground",json!({"background":null})"#,
        r#""algo":"force""#,
        r#""algo":"mindMap""#,
        r#""algo":"compactTree""#,
        r#""algo":"radial""#,
        r#""algo":"circular""#,
        r#""direction":"LR""#,
        r#""connector.setStyle""#,
        r#""view.lineJumps""#,
        r#""connector.reroute""#,
        r#""ui.importData""#,
        r#""data.refresh""#,
        r#""data.link""#,
        r#""ui.orgFromCsv""#,
        r#""ui.erFromSql""#,
        r#""ui.dataToFlowchart""#,
        r#""process.subprocess""#,
        r#""pane":"code""#,
        r#""pane":"comments""#,
        r#""pane":"issues""#,
        r#""pane":"live""#,
        r#""pane":"sheet""#,
        r#""pane":"commands""#,
        r#""pane":"assistant""#,
        r#""pane":"shape""#,
        r#""review.accessibility""#,
        r#""review.spelling""#,
        r#""view.rulers""#,
        r#""view.grid""#,
        r#""view.guides""#,
        r#""view.pageBreaks""#,
        r#""ui.shapesPanel""#,
        r#""view.panZoom""#,
        r#""view.snap""#,
        r#""view.glue""#,
        r#""ui.zoomFit""#,
        r#""by":1.25"#,
        r#""by":0.8"#,
        r#""ui.zoom",json!({"to""#,
        r#""ui.dark""#,
        r#""ui.language""#,
        r#""shape.materialize""#,
        r#""master.fromShape""#,
        r#""master.save""#,
        r#""master.edit""#,
        r#""plugin.run""#,
        r#""ui.installPlugin""#,
        r#""board.addCard""#,
        r#""mindmap.addTopic""#,
        r#""ui.tag""#,
        r#""board.cluster""#,
        r#""vote.start""#,
        r#""vote.end""#,
        r#""timer.start""#,
        r#""timer.stop""#,
        r#""present.start""#,
        r#""ui.shortcuts""#,
        r#""ui.about""#,
        r#""ui.icons""#,
    ];
    let lost: Vec<&&str> = before.iter().filter(|x| !now.contains(**x)).collect();
    assert!(lost.is_empty(), "{lost:?}");
}

const PANES: [&str; 14] =
    ["shape", "sheet", "layers", "comments", "issues", "code", "data", "assistant", "commands", "live", "format", "fields", "report", "macros"];
const DIALOGS: [&str; 21] = [
    "ui.pasteSpecial",
    "ui.spacing",
    "ui.distribute",
    "ui.assignLayer",
    "ui.selectType",
    "ui.shortcuts",
    "ui.about",
    "ui.icons",
    "ui.search",
    "ui.zoomDialog",
    "ui.screenTip",
    "ui.synonyms",
    "ui.chart",
    "ui.pageSetup",
    "ui.viewOptions",
    "ui.layoutOptions",
    "ui.help",
    "ui.support",
    "ui.feedback",
    "ui.learn",
    "ui.options",
];
const PAGES: [&str; 8] = ["home", "new", "open", "info", "save", "export", "print", "account"];

#[test]
fn pages_panes_and_windows_fit_small_and_large_windows() {
    for size in [vec2(760.0, 480.0), vec2(1440.0, 900.0)] {
        for language in ["es", "en"] {
            let mut w = Window::new(size);
            w.app.custom_frame = true;
            w.app.run("ui.language", json!({"language": language})).unwrap();
            w.app.ui.prefs.recent = vec!["C:/no/existe/un nombre muy largo que no cabe en la fila de recientes de una ventana pequeña.vcraft".into()];
            for page in PAGES {
                w.app.run("ui.backstage", json!({"page": page})).unwrap();
                w.frames(3);
            }
            w.app.ui.backstage = false;
            for pane in PANES {
                w.app.ui.pane = None;
                w.app.run("ui.pane", json!({"pane": pane})).unwrap();
                // A pane whose content does not fit grows frame after frame.
                w.frames(8);
                let left = w.app.canvas_rect().width();
                assert!(left > size.x - 420.0, "{pane} takes too much at {size:?}: {left} left for the canvas");
            }
            crate::assistant::open_settings(&mut w.app);
            w.app.ui.pane = Some(Pane::Assistant);
            w.frames(8);
            assert!(w.app.canvas_rect().width() > size.x - 420.0, "the assistant's settings are too wide");
            for id in DIALOGS {
                w.app.run(id, json!({})).unwrap();
                w.frames(3);
                assert!(w.app.ui.dialog.is_some());
                w.key(Key::Escape, Modifiers::NONE);
                assert!(w.app.ui.dialog.is_none(), "{id}: Escape closes it");
            }
        }
    }
    crate::icons::UNDRAWN.with(|u| assert!(u.borrow().is_empty(), "icons without a drawing: {:?}", u.borrow()));
}

/// Ctrl+C, X and V arrive as clipboard events, not as keys: they did nothing in the window.
#[test]
fn copy_and_paste_with_the_keyboard() {
    let mut w = Window::new(vec2(1400.0, 900.0));
    w.app.canvas.want_focus = true;
    w.frames(3);
    let count = |w: &Window| w.app.session.page().unwrap().shapes.len();
    let before = count(&w);
    w.frame(vec![Event::Copy]);
    w.frames(1);
    let text = w.app.copied_text.clone();
    assert!(!text.is_empty(), "the words go to the system clipboard");
    w.frame(vec![Event::Paste(text)]);
    assert!(count(&w) >= 2 * before, "{before} shapes became {}", count(&w));
    let before = count(&w);
    w.frame(vec![Event::Paste("de otro programa".into())]);
    assert_eq!(count(&w), before + 1, "text from another program becomes a text box");
    w.app.run("select.all", json!({})).unwrap();
    w.frame(vec![Event::Cut]);
    assert_eq!(count(&w), 0);
}

#[test]
fn shortcuts_that_the_tooltips_announce() {
    let mut w = Window::new(vec2(1400.0, 900.0));
    w.app.canvas.want_focus = true;
    w.frames(3);
    for (key, page) in [(Key::N, BackstagePage::New), (Key::O, BackstagePage::Open), (Key::P, BackstagePage::Print), (Key::S, BackstagePage::Save)] {
        w.key(key, Modifiers::COMMAND);
        assert!(w.app.ui.backstage && w.app.ui.backstage_page == page, "{key:?}");
        w.key(Key::Escape, Modifiers::NONE);
        assert!(!w.app.ui.backstage, "Escape goes back to the drawing");
    }
    w.frames(2);
    w.key(Key::H, Modifiers::COMMAND);
    assert!(w.app.ui.find.is_some());
    w.app.ui.find = None;
    w.key(Key::F1, Modifiers::COMMAND);
    assert!(w.app.ui.ribbon_collapsed);
    w.key(Key::Q, Modifiers::ALT);
    assert_eq!(w.app.ui.dialog, Some(Dialog::Search));
    w.frame(vec![Event::Text("seleccionar todo".into())]);
    w.app.session.selection.clear();
    w.key(Key::Enter, Modifiers::NONE);
    assert!(w.app.ui.dialog.is_none() && !w.app.session.selection.is_empty(), "the search runs what it found");
}

#[test]
fn unsaved_changes_are_asked_about() {
    let mut w = Window::new(vec2(1400.0, 900.0));
    w.frames(2);
    let ctx = w.ctx.clone();
    let shapes = w.app.session.doc.shape_count();
    w.app.run("shape.add", json!({"master": "flow.process"})).unwrap();
    w.app.request(Pending::New("blank".into()), &ctx);
    w.frames(2);
    assert_eq!(w.app.pending, Some(Pending::New("blank".into())));
    assert_eq!(w.app.session.doc.shape_count(), shapes + 1, "nothing is lost before the answer");
    w.key(Key::Escape, Modifiers::NONE);
    assert!(w.app.pending.is_none(), "Escape cancels");
    w.app.session.dirty = false;
    w.app.request(Pending::New("blank".into()), &ctx);
    assert_eq!(w.app.session.doc.shape_count(), 0, "without changes there is nothing to ask");
}

#[test]
fn a_right_click_selects_the_shape_and_opens_its_menu() {
    let mut w = Window::new(vec2(1400.0, 900.0));
    w.frames(3);
    w.app.session.selection.clear();
    let id = *w.app.session.page().unwrap().shapes.iter().find(|s| !s.1.kind.is_one_d()).unwrap().0;
    let page = w.app.session.page().unwrap();
    let b = visiocraft_engine::doc::shape_bounds(&w.app.session.doc, page, page.shape(id).unwrap());
    let at = w.app.canvas.to_screen(b.center());
    w.press(at, PointerButton::Secondary);
    assert_eq!(w.app.session.selection, vec![id]);
    let rows = drawn(&ROWS);
    let row = rows.iter().find(|r| r.0 == "Eliminar").expect("the menu is open");
    w.click(row.1.center());
    assert!(w.app.session.shape(id).is_none(), "the menu acts on it");
}

/// Every entry of the context menu and of its toolbar works, by click; and the letters of the
/// menu are its access keys instead of beginning to write in the shape.
#[test]
fn the_context_menu_and_its_toolbar() {
    let open = || {
        let mut w = Window::new(vec2(1400.0, 900.0));
        w.app.session.selection.clear();
        w.frames(3);
        let page = w.app.session.page().unwrap();
        let s = page.shapes.values().find(|s| !s.kind.is_one_d()).unwrap();
        let at = w.app.canvas.to_screen(visiocraft_engine::doc::shape_bounds(&w.app.session.doc, page, s).center());
        w.press(at, PointerButton::Secondary);
        w.frames(3);
        w
    };
    let _w = open();
    let area = Rect::from_min_max(Pos2::new(281.0, 184.0), Pos2::new(1400.0, 850.0));
    let buttons: Vec<_> = drawn(&BUTTONS).into_iter().filter(|b| area.contains_rect(b.1)).collect();
    let rows = drawn(&ROWS);
    assert!(buttons.len() >= 14, "{buttons:?}");
    for name in [
        "Cortar",
        "Copiar",
        "Pegar",
        "Duplicar",
        "Eliminar",
        "Agrupar",
        "Ordenar",
        "Contenedor",
        "Hipervínculo…",
        "Agregar comentario",
        "Modificar texto",
        "Datos",
        "Formato de forma",
    ] {
        assert!(rows.iter().any(|r| r.0 == name), "{name} is not in {rows:?}");
    }
    for (name, r) in rows.iter().chain(&buttons) {
        let mut w = open();
        w.click(r.center());
        w.frames(3);
        assert!(!miswired(&w.app.ui.error), "{name}: {}", w.app.ui.error);
        // What the click opened.
        for (label, at) in drawn(&ROWS).into_iter().filter(|x| !rows.contains(x)).take(12) {
            let mut w = open();
            w.click(r.center());
            w.frames(3);
            w.click(at.center());
            assert!(!miswired(&w.app.ui.error), "{name} › {label}: {}", w.app.ui.error);
        }
    }
    let mut w = open();
    let n = w.app.session.page().unwrap().shapes.len();
    w.key(Key::U, Modifiers::NONE);
    assert_eq!(w.app.session.page().unwrap().shapes.len(), n + 1, "U duplicates");
    let mut w = open();
    w.key(Key::A, Modifiers::NONE);
    w.frames(4);
    assert!(drawn(&ROWS).iter().any(|r| r.0 == "Desagrupar"), "A opens the group submenu: {:?}", drawn(&ROWS));
    crate::tips::MISSING.with(|m| assert!(m.borrow().is_empty(), "without a description in tips.rs: {:?}", m.borrow()));
    crate::icons::UNDRAWN.with(|u| assert!(u.borrow().is_empty(), "icons without a drawing: {:?}", u.borrow()));
}

/// A shot every half pixel would hide it: the mandala stays inside its bar and never reaches
/// the document's name or the window buttons.
#[test]
fn the_mandala_fades_before_the_ends_of_its_band() {
    let ctx = egui::Context::default();
    let mut out = ctx.run_ui(RawInput::default(), |ui| {
        for width in [40.0, 120.0, 500.0, 1600.0] {
            let band = Rect::from_min_size(Pos2::new(100.0, 0.0), vec2(width, 34.0));
            let p = ui.painter().with_clip_rect(Rect::EVERYTHING);
            let first = p.add(egui::Shape::Noop);
            titlebar::paint_mandala(&p, band, egui::Color32::WHITE, egui::Color32::WHITE);
            let last = p.add(egui::Shape::Noop);
            assert_eq!(last.0 > first.0 + 1, width >= 90.0, "width {width}");
            ui.ctx().graphics(|g| {
                let list = g.get(p.layer_id()).unwrap();
                for (i, s) in list.all_entries().enumerate() {
                    let r = s.shape.visual_bounding_rect();
                    if i > first.0 && i < last.0 && r.is_positive() {
                        assert!(r.min.x >= band.min.x - 1.0 && r.max.x <= band.max.x + 1.0, "{width}: {r:?} leaves {band:?}");
                    }
                }
            });
        }
    });
    out.textures_delta.clear();
}

/// Every control of the Format Shape pane, clicked: each menu and each of its entries does
/// something the engine understands, and can be undone.
fn sweep_format(tab: usize, part: usize, parts: usize) {
    let mut w = Window::new(vec2(1500.0, 2600.0));
    let one =
        w.app.session.page().and_then(|p| p.shapes.iter().find(|s| s.1.kind == visiocraft_engine::doc::ShapeKind::Shape).map(|s| *s.0)).unwrap();
    let line = w.app.session.page().and_then(|p| p.shapes.iter().find(|s| s.1.kind == visiocraft_engine::doc::ShapeKind::Connector).map(|s| *s.0));
    let (mut entries, mut turn) = (0, 0);
    for id in std::iter::once(one).chain(line) {
        w.app.session.selection = vec![id];
        w.app.ui.pane = Some(Pane::Format);
        w.app.panes.format.tab = tab;
        w.frames(4);
        let ours = || drawn(&BUTTONS).into_iter().filter(|b| b.0.starts_with("format:")).collect::<Vec<_>>();
        for (name, r) in ours() {
            w.click(r.center());
            let rows = drawn(&ROWS);
            w.key(Key::Escape, Modifiers::NONE);
            for (row, _) in rows {
                turn += 1;
                if turn % parts != part {
                    continue;
                }
                let depth = w.app.session.undo_depth();
                w.click(r.center());
                // The list may have opened elsewhere: look for the entry again.
                let Some(at) = drawn(&ROWS).into_iter().find(|x| x.0 == row) else { continue };
                w.app.ui.status.clear();
                w.click(at.1.center());
                entries += 1;
                assert!(!miswired(&w.app.ui.status), "{name} > {row}: {}", w.app.ui.status);
                while w.app.session.undo_depth() > depth {
                    w.app.run("edit.undo", json!({})).unwrap();
                }
                w.key(Key::Escape, Modifiers::NONE);
                w.frames(1);
            }
        }
    }
    assert!(entries > 10, "{entries} entries");
    crate::icons::UNDRAWN.with(|u| assert!(u.borrow().is_empty(), "icons without a drawing: {:?}", u.borrow()));
}

#[test]
fn every_menu_of_fill_and_line_1() {
    sweep_format(0, 0, 2);
}

#[test]
fn every_menu_of_fill_and_line_2() {
    sweep_format(0, 1, 2);
}

#[test]
fn every_menu_of_the_effects_1() {
    sweep_format(1, 0, 4);
}

#[test]
fn every_menu_of_the_effects_2() {
    sweep_format(1, 1, 4);
}

#[test]
fn every_menu_of_the_effects_3() {
    sweep_format(1, 2, 4);
}

#[test]
fn every_menu_of_the_effects_4() {
    sweep_format(1, 3, 4);
}

/// A number written in the pane is applied as it is written and undone in one step.
#[test]
fn a_number_of_the_pane_is_one_step_to_undo() {
    let mut w = Window::new(vec2(1500.0, 900.0));
    let id = w.app.session.selection[0];
    w.app.session.selection = vec![id];
    w.app.ui.pane = Some(Pane::Format);
    w.app.panes.format.tab = 2;
    w.app.panes.format.closed.insert("Alt Text");
    w.frames(4);
    let (before, depth) = (w.app.session.num(id, "Width"), w.app.session.undo_depth());
    // The first box: the width, in millimetres.
    let pane = w.app.canvas_rect().max.x;
    let y = (120..400).map(|y| y as f32).find(|y| {
        w.click(egui::pos2(w.size.x - 60.0, *y));
        w.ctx.memory(|m| m.focused()).is_some() && *y > 130.0
    });
    assert!(y.is_some(), "no box right of {pane}");
    w.frame(vec![Event::Key { key: Key::A, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::COMMAND }]);
    for c in ["7", "6", ",", "2"] {
        w.frame(vec![Event::Text(c.into())]);
    }
    w.frames(2);
    assert!((w.app.session.num(id, "Width") - 3.0).abs() < 1e-6, "{}", w.app.session.num(id, "Width"));
    assert_eq!(w.app.session.undo_depth(), depth + 1);
    w.app.run("edit.undo", json!({})).unwrap();
    assert!((w.app.session.num(id, "Width") - before).abs() < 1e-9);
}

impl Window {
    /// Opens a button of the Home tab by what its hover card is filed under.
    fn open_home(&mut self, key: &str) {
        self.frames(3);
        let at = drawn(&BUTTONS).into_iter().find(|b| b.0 == key).unwrap_or_else(|| panic!("no {key} in {:?}", drawn(&BUTTONS)));
        self.click(at.1.center());
        self.frames(2);
    }

    fn choose(&mut self, row: &str) {
        let at = drawn(&ROWS).into_iter().find(|b| b.0 == row).unwrap_or_else(|| panic!("no {row} in {:?}", drawn(&ROWS)));
        self.click(at.1.center());
        self.frames(2);
    }
}

fn first_shape(w: &Window) -> ShapeId {
    *w.app.session.page().unwrap().shapes.iter().find(|s| s.1.kind == visiocraft_engine::doc::ShapeKind::Shape).unwrap().0
}

/// Each effect of the menu opens its gallery, whose samples work, and its options in the pane.
#[test]
fn the_effects_menu_opens_its_galleries() {
    for (name, some) in [
        ("Sombra", vec!["Exterior: abajo", "Interior: alrededor", "Perspectiva: debajo, flotante", "Sin sombra"]),
        ("Reflexión", vec!["Corto, pegado", "Completo, separado"]),
        ("Iluminado", vec!["Énfasis 1, 5 pt", "Énfasis 6, 18 pt"]),
        ("Bordes suaves", vec!["2,5 pt", "50 pt"]),
        ("Bisel", vec!["Círculo", "Art déco"]),
        ("Giro 3D", vec!["Isométrico, izquierda", "Inclinada", "Oblicuo: fondo abajo a la derecha"]),
        ("Esquinas", vec!["Esquinas redondeadas"]),
        ("Transparencia", vec!["25 % (ui.transparency)"]),
    ] {
        for row in some {
            let mut w = Window::new(vec2(1700.0, 1100.0));
            w.app.session.selection = vec![first_shape(&w)];
            w.open_home("menu:Effects");
            w.choose(name);
            let depth = w.app.session.undo_depth();
            w.choose(row);
            assert!(w.app.ui.error.is_empty(), "{name} › {row}: {}", w.app.ui.error);
            assert!(row.starts_with("Sin ") || w.app.session.undo_depth() > depth, "{name} › {row} did nothing");
        }
    }
    let mut w = Window::new(vec2(1700.0, 1100.0));
    w.app.session.selection = vec![first_shape(&w)];
    w.app.panes.format.closed.insert("3-D rotation");
    w.open_home("menu:Effects");
    w.choose("Giro 3D");
    w.choose("Opciones de giro 3D…");
    assert_eq!((w.app.ui.pane, w.app.panes.format.tab), (Some(Pane::Format), 1));
    assert!(!w.app.panes.format.closed.contains("3-D rotation"), "the section is open");
}

#[test]
fn the_colour_menus() {
    let mut w = Window::new(vec2(1700.0, 1100.0));
    let id = first_shape(&w);
    w.app.session.selection = vec![id];
    let arrow = |w: &mut Window, cmd: &str| {
        w.frames(3);
        // The second of a split button is its arrow.
        let at = drawn(&BUTTONS).into_iter().filter(|b| b.0 == cmd).nth(1).unwrap();
        w.click(at.1.center());
        w.frames(2);
    };
    arrow(&mut w, "format.fill");
    w.choose("swatch #2F6FD0");
    assert_eq!(w.app.session.value(id, "FillForegnd").text(), "#2F6FD0");
    assert_eq!(w.app.ui.fill_color, "#2F6FD0");
    arrow(&mut w, "format.fill");
    w.choose("Utilizar predeterminado");
    assert_eq!(w.app.session.value(id, "FillForegnd").text(), w.app.session.doc.theme.fill);
    assert_eq!(w.app.ui.fill_color, "#2F6FD0", "the button keeps a colour, not a word");
    arrow(&mut w, "format.fill");
    w.choose("Sin relleno");
    assert_eq!(w.app.session.num(id, "FillPattern"), 0.0);
    // Writing a code does not press the access letters of the menu.
    arrow(&mut w, "format.line");
    w.choose("Más colores…");
    w.app.ui.custom_color.clear();
    w.frames(1);
    let field = w.ctx.memory(|m| m.focused());
    assert!(drawn(&ROWS).iter().any(|r| r.0 == format!("swatch {}", ribbon::PALETTE[8])), "our palette is there: {field:?}");
}

/// Menus of words are as wide as their words, not as wide as egui lets them.
#[test]
fn menus_are_no_wider_than_their_rows() {
    for key in ["menu:Paste", "menu:Align", "menu:Position", "menu:Group", "menu:Find", "menu:Layers", "menu:Select"] {
        let mut w = Window::new(vec2(1700.0, 1100.0));
        w.app.session.selection = vec![first_shape(&w)];
        w.open_home(key);
        w.frames(2);
        let widths: Vec<f32> = drawn(&ROWS).iter().map(|r| r.1.width()).collect();
        assert!(!widths.is_empty() && widths.iter().all(|x| *x < 330.0 && (*x - widths[0]).abs() < 1.0), "{key}: {widths:?}");
    }
}

#[test]
fn menus_grey_out_what_the_selection_does_not_allow() {
    let mut w = Window::new(vec2(1700.0, 1100.0));
    let id = first_shape(&w);
    w.app.session.selection = vec![id];
    let on = |w: &Window, id: &str| widgets::enabled(&w.app, id);
    for id in
        ["arrange.align", "arrange.distribute", "arrange.group", "arrange.ungroup", "arrange.addToGroup", "arrange.removeFromGroup", "edit.pasteLink"]
    {
        assert!(!on(&w, id), "{id}");
    }
    for id in ["arrange.autoAlign", "arrange.autoSpace", "arrange.toGroup", "arrange.rotateDiagram"] {
        assert!(on(&w, id), "{id}");
    }
    w.app.session.selection.clear();
    assert!(on(&w, "arrange.autoSpace") && !on(&w, "arrange.toGroup"));
    w.app.run("select.all", json!({})).unwrap();
    assert!(on(&w, "arrange.align") && on(&w, "arrange.distribute") && on(&w, "arrange.group"));
}

/// A click takes the whole group, another one the shape inside it, and dragging moves it all.
#[test]
fn clicks_on_a_group() {
    let mut w = Window::new(vec2(1500.0, 950.0));
    w.app.run("file.new", json!({"template": "blank"})).unwrap();
    let add = |w: &mut Window, x: f64| {
        let v = w.app.run("shape.add", json!({"master": "basic.rectangle", "x": x, "y": 4.0, "width": 1.0, "height": 1.0})).unwrap();
        ShapeId(v["id"].as_u64().unwrap())
    };
    let (a, b) = (add(&mut w, 3.0), add(&mut w, 6.0));
    let g = ShapeId(w.app.run("arrange.group", json!({"ids": [a.0, b.0]})).unwrap()["id"].as_u64().unwrap());
    w.app.run("select.none", json!({})).unwrap();
    w.frames(3);
    let at = |w: &Window, x: f64| w.app.canvas.to_screen(visiocraft_engine::doc::kurbo::Point::new(x, 4.0));
    let p = at(&w, 3.0);
    w.click(p);
    assert_eq!(w.app.session.selection, vec![g]);
    w.time += 2.0;
    w.click(p);
    assert_eq!(w.app.session.selection, vec![a]);
    w.time += 2.0;
    let q = at(&w, 6.0);
    w.click(q);
    assert_eq!(w.app.session.selection, vec![b], "beside it, the other shape of the group");
    w.app.run("select.none", json!({})).unwrap();
    w.time += 2.0;
    let before = w.app.session.num(g, "PinX");
    drag(&mut w, &[p, p + vec2(40.0, 0.0), p + vec2(90.0, 0.0)]);
    assert_eq!(w.app.session.selection, vec![g]);
    assert!(w.app.session.num(g, "PinX") > before + 0.3, "the group moved");
}

fn drag(w: &mut Window, path: &[Pos2]) {
    let ev = |pos, pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
    w.frame(vec![Event::PointerMoved(path[0])]);
    w.frame(vec![ev(path[0], true)]);
    for p in &path[1..] {
        w.frame(vec![Event::PointerMoved(*p)]);
    }
    w.frame(vec![ev(path[path.len() - 1], false)]);
    w.frames(2);
}

#[test]
fn the_lasso_selects_by_hand() {
    let mut w = Window::new(vec2(1500.0, 950.0));
    w.app.run("file.new", json!({"template": "blank"})).unwrap();
    let mut ids = Vec::new();
    for x in [3.0, 6.0] {
        let v = w.app.run("shape.add", json!({"master": "basic.rectangle", "x": x, "y": 4.0, "width": 1.0, "height": 1.0})).unwrap();
        ids.push(ShapeId(v["id"].as_u64().unwrap()));
    }
    w.app.run("select.none", json!({})).unwrap();
    w.app.ui.prefs.mini_toolbar = false;
    w.open_home("menu:Select");
    w.choose("Selección de lazo");
    assert!(w.app.canvas.lasso);
    w.frames(3);
    let path = [(2.0, 3.0), (4.2, 3.0), (4.2, 5.2), (2.0, 5.2), (2.0, 3.2)]
        .map(|(x, y)| w.app.canvas.to_screen(visiocraft_engine::doc::kurbo::Point::new(x, y)));
    drag(&mut w, &path);
    assert_eq!(w.app.session.selection, vec![ids[0]]);
}

/// With more pages than fit, the list of pages and the button to add one stay in view, and the
/// tab of the page in view is always in sight.
#[test]
fn with_many_pages_the_list_and_the_button_stay_in_view() {
    let find =
        |name: &str| drawn(&PAGE_TABS).into_iter().chain(drawn(&ROWS)).find(|r| r.0 == name).map(|r| r.1).unwrap_or_else(|| panic!("no {name}"));
    for width in [640.0, 1440.0] {
        let mut w = Window::new(vec2(width, 900.0));
        w.frames(3);
        let few = find("all pages");
        for i in 0..30 {
            w.app.run("page.add", json!({"name": format!("Página larga {i}")})).unwrap();
        }
        let ids: Vec<u32> = w.app.session.doc.pages.iter().map(|p| p.id).collect();
        for id in [ids[0], ids[15], ids[30]] {
            w.app.run("page.select", json!({"id": id})).unwrap();
            w.frames(40);
            let (all, add, tab) = (find("all pages"), find("add page"), find(&format!("tab {id}")));
            assert!(all.min.x >= 0.0 && all.max.x <= add.min.x && add.max.x < width * 0.9, "{width}: {all:?} {add:?}");
            assert!(tab.min.x >= 0.0 && tab.max.x <= all.min.x, "{width}, page {id}: {tab:?} is not in sight, before {all:?}");
        }
        assert!(few.min.x <= find("all pages").min.x, "with few pages the list follows the tabs");
        // They work there: the list goes to another page and the button adds one.
        w.click(find("all pages").center());
        w.click(find("Página larga 0").center());
        assert_eq!(w.app.session.page, ids[1]);
        w.frames(40);
        w.click(find("add page").center());
        assert_eq!(w.app.session.doc.pages.len(), 32);
        w.frames(40);
        let tab = find(&format!("tab {}", w.app.session.page));
        assert!(tab.max.x <= find("all pages").min.x, "the new page is in sight: {tab:?}");
    }
}
