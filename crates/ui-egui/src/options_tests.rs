//! File › Options with a pointer and a keyboard: every page, and what each option does.

use egui::{Event, Key, Modifiers, Pos2, Rect, vec2};
use serde_json::json;

use crate::asks::Ask;
use crate::options::{PAGES, Page, open};
use crate::options_lists::{export_bars, import_bars};
use crate::prefs::Prefs;
use crate::settings::{GROUPS, OWN_TABS};
use crate::sweep_tests::{Window, drawn};
use crate::widgets::{GROUPS_SEEN, ROWS};
use crate::{Dialog, Pending};

/// Tall enough for the longest page, so that nothing is hidden by the scroll.
fn tall() -> Window {
    let mut w = Window::new(vec2(1440.0, 2600.0));
    w.frames(3);
    w
}

fn at(name: &str) -> Pos2 {
    row(name).unwrap_or_else(|| panic!("{name} is not in {:?}", drawn(&ROWS).iter().map(|r| r.0.clone()).collect::<Vec<_>>())).left_center()
        + vec2(9.0, 0.0)
}

fn row(name: &str) -> Option<Rect> {
    drawn(&ROWS).into_iter().rfind(|r| r.0 == name).map(|r| r.1)
}

fn press(w: &mut Window, name: &str) {
    w.frames(2);
    w.click(at(name));
    w.frames(2);
}

fn page(w: &mut Window, p: Page) {
    open(&mut w.app, p);
    w.frames(3);
}

#[test]
fn every_page_fits_and_escape_closes_it() {
    for size in [vec2(760.0, 480.0), vec2(1440.0, 900.0)] {
        for (language, theme) in [("es", "light"), ("en", "dark")] {
            let mut w = Window::new(size);
            w.app.custom_frame = true;
            w.app.run("ui.language", json!({"language": language})).unwrap();
            w.app.ui.dark = theme == "dark";
            for (p, code, ..) in PAGES {
                assert_eq!(Page::parse(code), Some(p));
                page(&mut w, p);
                assert_eq!(w.app.ui.dialog, Some(Dialog::Options));
                let rows = drawn(&ROWS);
                assert!(rows.len() > PAGES.len() + 2, "{code} is empty");
                for (name, r) in rows {
                    assert!(r.min.x >= 0.0 && r.max.x <= size.x, "{code} at {size:?} in {language}: «{name}» goes out: {r:?}");
                }
                w.key(Key::Escape, Modifiers::NONE);
                assert!(w.app.ui.dialog.is_none() && w.app.ui.options.is_none(), "{code}");
            }
        }
    }
    crate::i18n::set_language("es");
    crate::icons::UNDRAWN.with(|u| assert!(u.borrow().is_empty(), "icons without a drawing: {:?}", u.borrow()));
}

#[test]
fn file_options_opens_the_window_and_every_box_works() {
    let mut w = tall();
    w.app.run("ui.backstage", json!({"page": "options"})).unwrap();
    w.frames(2);
    assert_eq!((w.app.ui.dialog, w.app.ui.backstage), (Some(Dialog::Options), false));
    let mut boxes = 0;
    for p in [Page::General, Page::Proofing, Page::Save, Page::Accessibility, Page::Advanced] {
        page(&mut w, p);
        let navigation: Vec<String> = PAGES.iter().map(|p| p.4.to_string()).collect();
        let other = ["Aceptar", "Cancelar", "Vaciar la lista", "Restaurar las opciones predeterminadas", "Eliminar los borradores almacenados"];
        let rows: Vec<String> = drawn(&ROWS).into_iter().map(|r| r.0).filter(|n| !navigation.contains(n) && !other.contains(&n.as_str())).collect();
        for name in rows {
            // Buttons and lists end in … or :, and are tried below.
            let inactive = name.ends_with('…') || name.ends_with(':') && name != "Guardar en esta carpeta del PC de forma predeterminada:";
            let stays = name.contains("Registro de Windows") || name == "Dejar que VisioCraft decida" || name.starts_with("Todas las palabras");
            if inactive || stays || row(&name).is_none() {
                continue;
            }
            let before = w.app.ui.options.as_ref().unwrap().prefs.clone();
            press(&mut w, &name);
            assert_ne!(before, w.app.ui.options.as_ref().unwrap().prefs, "{p:?}: «{name}» does nothing");
            boxes += 1;
        }
    }
    assert!(boxes > 45, "{boxes}");
    // Cancel leaves everything as it was.
    let before = w.app.ui.prefs.clone();
    press(&mut w, "Cancelar");
    assert_eq!((w.app.ui.dialog, &before), (None, &w.app.ui.prefs));
}

#[test]
fn accepting_puts_the_changes_into_effect() {
    let mut w = tall();
    page(&mut w, Page::Advanced);
    press(&mut w, "Habilitar cuadrícula dinámica");
    press(&mut w, "Habilitar eventos de automatización");
    press(&mut w, "Ejecutar en modo para programadores");
    let d = w.app.ui.options.as_mut().unwrap();
    d.prefs.settings.undo_limit = 2;
    d.prefs.settings.display = vec!["en".into(), "es".into(), "system".into()];
    press(&mut w, "Aceptar");
    assert!(w.app.ui.dialog.is_none());
    assert_eq!((crate::i18n::language(), w.app.ui.prefs.language.as_str()), ("en", "en"));
    crate::i18n::set_language("es");
    assert!(!w.app.session.view.dynamic_grid && !w.app.session.automation);
    assert!(!w.app.ui.prefs.settings.ribbon.shows("Developer"));
    assert!(w.app.run("ui.macroRun", json!({"name": "x"})).unwrap_err().contains("desactivadas"));
    for _ in 0..4 {
        w.app.run("shape.add", json!({"master": "flow.process"})).unwrap();
    }
    assert_eq!(w.app.session.undo_depth(), 2);
    // They come back as they were left.
    let text = serde_json::to_string(&w.app.ui.prefs).unwrap();
    let again = serde_json::from_str::<Prefs>(&text).unwrap().sanitized();
    assert_eq!(again, w.app.ui.prefs);
    // Alt and the underlined letter; Enter accepts.
    page(&mut w, Page::General);
    let before = w.app.ui.options.as_ref().unwrap().prefs.mini_toolbar;
    w.key(Key::M, Modifiers::ALT);
    assert_ne!(w.app.ui.options.as_ref().unwrap().prefs.mini_toolbar, before);
    w.key(Key::Enter, Modifiers::NONE);
    assert!(w.app.ui.dialog.is_none() && w.app.ui.prefs.mini_toolbar != before);
}

#[test]
fn small_windows_of_the_options() {
    let mut w = tall();
    page(&mut w, Page::Language);
    let (a, b) = (row("1. Español <preferido>").unwrap(), row("2. Inglés").expect("the second language is under the first"));
    assert!(a.max.y <= b.min.y + 1.0 && a.min.x == b.min.x);
    page(&mut w, Page::Proofing);
    for name in ["Opciones de Autocorrección…", "Diccionarios personalizados…"] {
        press(&mut w, name);
        assert!(w.app.ui.options.as_ref().unwrap().sub.is_some(), "{name}");
        w.key(Key::Escape, Modifiers::NONE);
        assert!(w.app.ui.options.as_ref().is_some_and(|d| d.sub.is_none()), "Escape closes only the small one");
    }
    press(&mut w, "Opciones de Autocorrección…");
    press(&mut w, "Poner en mayúscula la primera letra del texto");
    press(&mut w, "Cerrar");
    page(&mut w, Page::Advanced);
    press(&mut w, "Ubicación de archivos…");
    press(&mut w, "Cerrar");
    page(&mut w, Page::General);
    press(&mut w, "Aceptar y abrir los ajustes del asistente…");
    assert!(w.app.ui.dialog.is_none() && w.app.ui.prefs.settings.fix_first_letter);
    assert_eq!(w.app.ui.pane, Some(crate::Pane::Assistant));
}

#[test]
fn the_groups_of_the_tree_are_those_of_the_ribbon() {
    let mut w = Window::new(vec2(3000.0, 900.0));
    GROUPS_SEEN.with(|g| g.borrow_mut().clear());
    for tab in OWN_TABS {
        w.app.run("ui.tab", json!({"tab": tab})).unwrap();
        w.frames(2);
    }
    let mut seen: Vec<(String, String)> = Vec::new();
    for g in GROUPS_SEEN.with(|g| g.borrow().clone()) {
        if !seen.contains(&g) {
            seen.push(g);
        }
    }
    let list: Vec<(String, String)> = GROUPS.iter().flat_map(|(t, gs)| gs.iter().map(|g| (t.to_string(), g.to_string()))).collect();
    assert_eq!(seen, list);
}

#[test]
fn a_ribbon_of_ones_own() {
    let mut w = tall();
    page(&mut w, Page::Ribbon);
    press(&mut w, "Nueva pestaña");
    press(&mut w, "Duplicar");
    press(&mut w, "Agregar >>");
    w.frames(1);
    let r = w.app.ui.options.as_ref().unwrap().prefs.settings.ribbon.clone();
    assert_eq!(r.groups.len(), 1);
    assert_eq!((r.groups[0].tab.as_str(), r.groups[0].commands.clone()), ("user-1", vec!["shape.duplicate".to_string()]));
    press(&mut w, "<< Quitar");
    assert!(w.app.ui.options.as_ref().unwrap().prefs.settings.ribbon.groups[0].commands.is_empty());
    press(&mut w, "<< Quitar");
    assert!(w.app.ui.options.as_ref().unwrap().prefs.settings.ribbon.groups.is_empty());
}

#[test]
fn hidden_groups_new_tabs_and_their_buttons() {
    let mut w = tall();
    page(&mut w, Page::Ribbon);
    let d = w.app.ui.options.as_mut().unwrap();
    let r = &mut d.prefs.settings.ribbon;
    let id = r.fresh();
    r.tabs.insert(0, crate::settings::TabPref { id: id.clone(), name: "Taller".into(), on: true });
    r.groups.push(crate::settings::GroupPref {
        tab: id.clone(),
        name: "Mío".into(),
        commands: vec!["shape.duplicate".into(), "ui.tool {\"tool\":\"text\"}".into()],
    });
    r.hidden.push("Home/Font".into());
    r.names.insert("Home/Editing".into(), "Buscar y cambiar".into());
    r.show("View", false);
    let text = export_bars(&d.prefs);
    press(&mut w, "Aceptar");
    GROUPS_SEEN.with(|g| g.borrow_mut().clear());
    w.app.run("ui.tab", json!({"tab": id})).unwrap();
    w.app.run("select.all", json!({})).unwrap();
    w.frames(3);
    let before = w.app.session.page().unwrap().shapes.len();
    let ribbon = w.app.ui.prefs.settings.ribbon.clone();
    assert_eq!((ribbon.name(&id), ribbon.shows("View")), ("Taller".to_string(), false));
    w.click(Pos2::new(40.0, 95.0));
    assert!(w.app.session.page().unwrap().shapes.len() > before, "the button of the new group duplicates");
    // The file goes to another computer.
    let mut other = Prefs::default();
    import_bars(&mut other, &text).unwrap();
    assert_eq!(other.settings.ribbon, ribbon);
    for bad in ["", "{}", "[1]", "{\"visiocraftBars\":1}", "{\"visiocraftBars\":1,\"ribbon\":3,\"qat\":[]}"] {
        let before = other.clone();
        assert!(import_bars(&mut other, bad).is_err() && other == before, "{bad}");
    }
}

#[test]
fn the_quick_access_toolbar() {
    let mut w = tall();
    w.app.custom_frame = true;
    page(&mut w, Page::QuickAccess);
    press(&mut w, "Eliminar");
    press(&mut w, "Agregar >>");
    press(&mut w, "Mostrar la barra por debajo de la cinta de opciones");
    press(&mut w, "Aceptar");
    assert!(w.app.ui.prefs.qat.contains(&"shape.delete".to_string()), "{:?}", w.app.ui.prefs.qat);
    assert!(w.app.ui.prefs.settings.qat_below);
    let canvas = w.app.canvas_rect().min.y;
    w.app.ui.prefs.settings.qat_below = false;
    w.frames(3);
    assert!(w.app.canvas_rect().min.y < canvas, "below the ribbon it takes a line");
    // Of one drawing only.
    w.app.session.path = Some("C:/dibujos/uno.vcraft".into());
    page(&mut w, Page::QuickAccess);
    w.app.ui.options.as_mut().unwrap().here = true;
    press(&mut w, "Agrupar");
    press(&mut w, "Agregar >>");
    press(&mut w, "Aceptar");
    assert_eq!(w.app.ui.prefs.settings.qat_files["C:/dibujos/uno.vcraft"], ["arrange.group"]);
    assert!(!w.app.ui.prefs.qat.contains(&"arrange.group".to_string()));
}

fn center(w: &Window, id: u64) -> Pos2 {
    let page = w.app.session.page().unwrap();
    let s = page.shape(visiocraft_engine::doc::ShapeId(id)).unwrap();
    w.app.canvas.to_screen(visiocraft_engine::doc::shape_bounds(&w.app.session.doc, page, s).center())
}

fn drag(w: &mut Window, from: Pos2, to: Pos2) {
    let button = |pos, pressed| Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
    w.frame(vec![Event::PointerMoved(from)]);
    w.frame(vec![button(from, true)]);
    for i in 1..=5 {
        w.frame(vec![Event::PointerMoved(from + (to - from) * (i as f32 / 5.0))]);
    }
    w.frame(vec![button(to, false)]);
    w.frames(3);
}

/// A blank page with two shapes joined by a connector: their ids and the connector's.
fn joined() -> (Window, u64, u64, u64) {
    let mut w = Window::new(vec2(1400.0, 900.0));
    w.app.run("file.new", json!({"template": "blank"})).unwrap();
    let mut add = |x: f64, y: f64| w.app.run("shape.add", json!({"master": "flow.process", "x": x, "y": y})).unwrap()["id"].as_u64().unwrap();
    let (a, b) = (add(2.0, 5.0), add(8.0, 5.0));
    let c = w.app.run("connector.add", json!({"from": a, "to": b})).unwrap()["id"].as_u64().unwrap();
    w.app.session.selection.clear();
    w.frames(4);
    (w, a, b, c)
}

#[test]
fn connectors_split_and_go_with_their_shapes() {
    for on in [true, false] {
        let (mut w, a, b, c) = joined();
        w.app.ui.prefs.settings.split_connectors = on;
        let new = w.app.run("shape.add", json!({"master": "flow.process", "x": 5.0, "y": 2.0})).unwrap()["id"].as_u64().unwrap();
        w.app.session.selection.clear();
        w.frames(3);
        let depth = w.app.session.undo_depth();
        let (from, to) = (center(&w, new), center(&w, c));
        drag(&mut w, from, to);
        let lines = w.app.session.page().unwrap().shapes.values().filter(|s| s.kind.is_one_d()).count();
        assert_eq!(lines, if on { 2 } else { 1 });
        assert_eq!(w.app.session.undo_depth(), depth + 1, "one change");
        w.app.ui.prefs.settings.delete_connectors = on;
        w.app.run("shape.delete", json!({"ids": [a, new]})).unwrap();
        let left = w.app.session.page().unwrap().shapes.len();
        assert_eq!(left, if on { 1 } else { 2 }, "the shape {b} and, if they stay, the connector");
    }
}

#[test]
fn how_the_canvas_selects_zooms_and_writes() {
    let (mut w, a, _, _) = joined();
    // Half inside the rectangle.
    let p = center(&w, a);
    for on in [false, true] {
        w.app.ui.prefs.settings.select_partial = on;
        w.app.session.selection.clear();
        drag(&mut w, p + vec2(-150.0, -150.0), p + vec2(0.0, 150.0));
        assert_eq!(w.app.session.selection.len(), usize::from(on));
    }
    // The wheel, away from the small toolbar of the selection.
    w.app.session.selection.clear();
    w.frames(3);
    let wheel = |w: &mut Window| {
        let scale = w.app.canvas.scale;
        w.frame(vec![Event::PointerMoved(p)]);
        w.frame(vec![Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta: vec2(0.0, 2.0),
            modifiers: Modifiers::NONE,
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
        }]);
        w.frames(12);
        w.app.canvas.scale / scale
    };
    assert_eq!(wheel(&mut w), 1.0);
    w.app.ui.prefs.settings.wheel_zoom = true;
    assert!(wheel(&mut w) > 1.01);
    // Writing: Enter ends it, with the corrections.
    w.app.ui.prefs.settings.enter_commits = true;
    w.app.run("select.set", json!({"ids": [a]})).unwrap();
    w.app.canvas.want_focus = true;
    w.frames(3);
    w.key(Key::F2, Modifiers::NONE);
    w.frames(2);
    assert!(w.app.canvas.editing.is_some());
    w.frame(vec![Event::Text("REvisar (c)".into())]);
    w.key(Key::Enter, Modifiers::NONE);
    w.frames(2);
    assert!(w.app.canvas.editing.is_none());
    let text = w.app.session.shape(visiocraft_engine::doc::ShapeId(a)).map(|s| w.app.session.doc.text(s).to_string());
    assert_eq!(text.as_deref(), Some("Revisar ©"));
}

#[test]
fn a_repeated_word_is_deleted_from_the_pane() {
    let (mut w, a, _, _) = joined();
    w.app.run("shape.setText", json!({"id": a, "text": "Pedir al al proveedor"})).unwrap();
    w.app.run("review.spelling", json!({})).unwrap();
    let issue = json!({"id": a, "word": "al", "kind": "repeated"});
    crate::panes::replace_word(&mut w.app, &issue, "al", "");
    let text = w.app.session.shape(visiocraft_engine::doc::ShapeId(a)).map(|s| w.app.session.doc.text(s).to_string());
    assert_eq!(text.as_deref(), Some("Pedir al proveedor"));
}

#[test]
fn a_small_text_is_edited_from_nearer() {
    let (mut w, a, _, _) = joined();
    w.app.run("ui.zoom", json!({"to": 0.25})).unwrap();
    w.frames(3);
    let scale = w.app.canvas.scale;
    w.app.run("select.set", json!({"ids": [a]})).unwrap();
    w.app.canvas.want_focus = true;
    w.frames(3);
    w.key(Key::F2, Modifiers::NONE);
    w.frames(3);
    assert!(w.app.canvas.scale > scale * 1.5, "{} {scale}", w.app.canvas.scale);
    w.key(Key::Escape, Modifiers::NONE);
    w.frames(3);
    assert!((w.app.canvas.scale - scale).abs() < 1e-9, "and goes back");
}

#[test]
fn what_the_ribbon_points_at_is_tried_on_the_drawing_only() {
    let (mut w, a, _, _) = joined();
    w.app.run("select.set", json!({"ids": [a]})).unwrap();
    w.frames(2);
    let before = w.app.session.journal.len();
    let tried = w.app.canvas.scene_look();
    w.app.ui.preview = Some(("format.fill".into(), json!({"color": "#ff0000"})));
    crate::canvas::refresh_for_tests(&mut w.app);
    assert_ne!(w.app.canvas.scene_look(), tried, "it is seen");
    assert_eq!(w.app.session.journal.len(), before, "and nothing changes");
    w.frames(2);
    assert_eq!(w.app.canvas.scene_look(), tried, "it goes away with the pointer");
}

#[test]
fn questions_before_opening_and_saving() {
    let dir = std::env::temp_dir().join(format!("vc-asks-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let csv = dir.join("pasos.mmd");
    // «Revisión» in windows-1252: not UTF-8, so its encoding is not known.
    std::fs::write(&csv, b"flowchart TD\n  A[Revisi\xf3n] --> B[Fin]\n").unwrap();
    let path = csv.to_string_lossy().to_string();
    let mut w = Window::new(vec2(1400.0, 900.0));
    let ctx = w.ctx.clone();
    w.app.ui.prefs.settings.text_mode = "ask".into();
    w.app.ui.prefs.settings.warn_open = true;
    w.app.request(Pending::Open(path.clone()), &ctx);
    assert!(matches!(&w.app.ask, Some(Ask::Open { foreign: true, language: Some(_), .. })));
    w.frames(3);
    w.key(Key::Escape, Modifiers::NONE);
    assert!(w.app.ask.is_none(), "Escape cancels it");
    w.app.ui.prefs.settings.text_mode = "use".into();
    w.app.ui.prefs.settings.warn_open = false;
    w.app.request(Pending::Open(path), &ctx);
    let page = w.app.session.page().unwrap();
    assert!(page.shapes.values().any(|s| w.app.session.doc.text(s).contains("Revisión")), "read in the language of the options");
    // Another program's format.
    w.app.ui.prefs.settings.warn_save = true;
    let out = dir.join("salida.vsdx").to_string_lossy().to_string();
    assert!(!w.app.save_checked("file.save", json!({"path": out})));
    assert!(matches!(w.app.ask, Some(Ask::Save { .. })) && !std::path::Path::new(&out).exists());
    w.app.ask = None;
    w.app.ui.prefs.settings.ask_properties = true;
    let out = dir.join("Mi plano.vcraft").to_string_lossy().to_string();
    assert!(w.app.save_checked("file.save", json!({"path": out})));
    assert!(matches!(&w.app.ask, Some(Ask::Properties { title, .. }) if title == "Mi plano"));
    w.frames(3);
    w.app.ask = None;
    w.app.ui.prefs.settings.ask_units = true;
    w.app.request(Pending::New("blank".into()), &ctx);
    assert_eq!(w.app.ask, Some(Ask::Units));
    w.frames(3);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn drafts_are_offered_and_opened_with_their_changes() {
    let dir = std::env::temp_dir().join(format!("vc-offer-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut w = Window::new(vec2(1400.0, 900.0));
    w.app.ui.prefs.settings.drafts_folder = dir.to_string_lossy().to_string();
    w.app.draft = Some(crate::recovery::Draft::begin(&dir).unwrap());
    crate::recovery::keep(&mut w.app);
    let shapes = w.app.session.doc.shape_count();
    drop(w.app.draft.take());
    let list = crate::recovery::left(&dir, 14);
    assert_eq!(list.len(), 1);
    let mut w = Window::new(vec2(1400.0, 900.0));
    w.app.ask = Some(Ask::Recover(list.clone()));
    w.frames(3);
    assert!(w.app.ask.is_some());
    w.app.recover(&list[0]);
    assert_eq!((w.app.session.doc.shape_count(), w.app.session.dirty, w.app.session.path.clone()), (shapes, true, None));
    assert!(!list[0].path.exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn sheets_actions_search_and_panels() {
    let (mut w, a, b, _) = joined();
    w.app.ui.prefs.settings.one_sheet = false;
    for id in [a, b] {
        w.app.run("select.set", json!({"ids": [id]})).unwrap();
        w.app.run("ui.pane", json!({"pane": "sheet"})).unwrap();
    }
    w.frames(3);
    assert_eq!(w.app.ui.sheets, [a, b]);
    w.app.run("shape.delete", json!({"ids": [a]})).unwrap();
    w.frames(2);
    assert_eq!(w.app.ui.sheets, [b], "the window of a shape that is gone closes");
    w.app.ui.sheets.clear();
    w.app.ui.prefs.settings.one_sheet = true;
    w.app.run("ui.pane", json!({"pane": "sheet"})).unwrap();
    w.frames(3);
    assert_eq!(w.app.ui.pane, Some(crate::Pane::Sheet));
    // Everything else that changes what is drawn, on and off.
    w.app.ui.shapes_panel = true;
    w.app.ui.stencil_search = "proceso datos".into();
    for on in [true, false] {
        let s = &mut w.app.ui.prefs.settings;
        (s.search_any, s.more_handles, s.action_tags, s.map_columns, s.no_tips, s.transitions) = (on, on, on, on, on, on);
        (s.label_chars, s.label_lines) = if on { (24, 4) } else { (6, 1) };
        s.angle_unit = if on { "rad" } else { "deg" }.into();
        w.app.run("ui.dataToFlowchart", json!({})).unwrap();
        w.app.ui.data_text = "Paso;Texto\n1;Uno".into();
        w.frame(vec![Event::PointerMoved(center(&w, b))]);
        w.frames(4);
        let delay = w.ctx.global_style().interaction.tooltip_delay;
        assert_eq!(delay > 1000.0, on);
    }
    w.app.ui.prefs.settings.show_search = false;
    w.frames(2);
    assert!(w.app.ui.stencil_search.is_empty(), "no search is left without its box");
}
