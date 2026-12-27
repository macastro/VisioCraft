//! More windows on the same drawing (View › Window): each one has its own page, place, zoom and
//! selection, and what is drawn in one shows in the others.

use egui::{ViewportBuilder, ViewportCommand as Cmd, ViewportId, pos2, vec2};
use visiocraft_engine::doc::ShapeId;

use crate::i18n::l;
use crate::{Canvas, VisioApp, canvas, panes, titlebar};

/// At most this many besides the main one.
const MOST: usize = 8;

/// One more window.
pub struct Extra {
    id: u64,
    canvas: Canvas,
    page: u32,
    selection: Vec<ShapeId>,
    focus: bool,
}

/// How the windows are placed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Tile,
    Cascade,
}

/// "Dibujo1:2 - VisioCraft"; 0 is the main window.
pub fn title(app: &VisioApp, index: usize) -> String {
    let name = titlebar::document_name(app);
    if app.windows.is_empty() { format!("{name} - VisioCraft") } else { format!("{name}:{} - VisioCraft", index + 1) }
}

pub fn open(app: &mut VisioApp) -> Result<(), String> {
    if app.windows.len() >= MOST {
        return Err(l("There are too many windows; close one first.", "Hay demasiadas ventanas; cierre una antes.").into());
    }
    app.next_window += 1;
    app.windows.push(Extra { id: app.next_window, canvas: Canvas::default(), page: app.session.page, selection: Vec::new(), focus: true });
    Ok(())
}

fn viewport(id: u64) -> ViewportId {
    ViewportId::from_hash_of(("visiocraft-window", id))
}

/// Brings a window to the front.
pub fn focus(app: &mut VisioApp, index: usize) -> Result<(), String> {
    if index == 0 {
        app.focus_main = true;
        return Ok(());
    }
    let w = app.windows.get_mut(index - 1).ok_or_else(|| l("That window is closed.", "Esa ventana está cerrada.").to_string())?;
    w.focus = true;
    Ok(())
}

/// Rows and columns for `n` windows.
fn grid(n: usize) -> (usize, usize) {
    let cols = (1..=n.max(1)).find(|c| c * c >= n).unwrap_or(1);
    (n.div_ceil(cols), cols)
}

fn arrange(app: &VisioApp, ctx: &egui::Context, place: Place) {
    let all: Vec<ViewportId> = std::iter::once(ViewportId::ROOT).chain(app.windows.iter().map(|w| viewport(w.id))).collect();
    let screen = ctx.input(|i| i.viewport().monitor_size).filter(|s| s.x > 200.0 && s.y > 200.0).unwrap_or(vec2(1440.0, 900.0));
    // The system's bar keeps its place.
    let (w, h) = (screen.x, screen.y - 48.0);
    let (rows, cols) = grid(all.len());
    for (i, id) in all.into_iter().enumerate() {
        let (at, size) = match place {
            Place::Tile => {
                let size = vec2(w / cols as f32, h / rows as f32);
                (pos2((i % cols) as f32 * size.x, (i / cols) as f32 * size.y), size)
            }
            Place::Cascade => (pos2(30.0 + 36.0 * i as f32, 20.0 + 36.0 * i as f32), vec2(w * 0.66, h * 0.72)),
        };
        // The system's frame of the other windows takes some of the place.
        let inner = if id == ViewportId::ROOT { size } else { vec2(size.x - 16.0, size.y - 40.0) };
        ctx.send_viewport_cmd_to(id, Cmd::Maximized(false));
        ctx.send_viewport_cmd_to(id, Cmd::OuterPosition(at));
        ctx.send_viewport_cmd_to(id, Cmd::InnerSize(inner));
    }
}

/// Draws the other windows and does what was asked of them.
pub fn show(app: &mut VisioApp, ctx: &egui::Context) {
    // The page grew or shrank on the left or below: what is in view stays where it is.
    let (sx, sy) = std::mem::take(&mut app.session.page_shift);
    if sx != 0.0 || sy != 0.0 {
        let page = app.session.page;
        let others = app.windows.iter_mut().filter(|w| w.page == page).map(|w| &mut w.canvas);
        for c in std::iter::once(&mut app.canvas).chain(others) {
            c.origin.x += sx;
            c.origin.y += sy;
        }
    }
    if let Some(p) = app.place_windows.take() {
        arrange(app, ctx, p);
    }
    if std::mem::take(&mut app.focus_main) {
        ctx.send_viewport_cmd_to(ViewportId::ROOT, Cmd::Focus);
    }
    let mut i = 0;
    while i < app.windows.len() {
        let name = title(app, i + 1);
        let mut w = app.windows.remove(i);
        if app.session.doc.page(w.page).is_none() {
            w.page = app.session.page;
        }
        w.selection.retain(|id| app.session.shape(*id).is_some() || app.session.page != w.page);
        let id = viewport(w.id);
        if std::mem::take(&mut w.focus) {
            ctx.send_viewport_cmd_to(id, Cmd::Focus);
        }
        swap(app, &mut w);
        let build = ViewportBuilder::default().with_title(name).with_inner_size([900.0, 620.0]).with_min_inner_size([360.0, 260.0]);
        let open = ctx.show_viewport_immediate(id, build, |ui, _| {
            panes::page_tabs(app, ui);
            let t = crate::theme::Tokens::get(ui.ctx());
            egui::CentralPanel::default().frame(egui::Frame::NONE.fill(t.canvas)).show(ui, |ui| canvas::show(app, ui));
            !ui.ctx().input(|i| i.viewport().close_requested())
        });
        swap(app, &mut w);
        if open {
            app.windows.insert(i, w);
            i += 1;
        }
    }
}

fn swap(app: &mut VisioApp, w: &mut Extra) {
    std::mem::swap(&mut app.canvas, &mut w.canvas);
    std::mem::swap(&mut app.session.page, &mut w.page);
    std::mem::swap(&mut app.session.selection, &mut w.selection);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_tile_in_a_full_grid() {
        for n in 1..=9 {
            let (r, c) = grid(n);
            assert!(r * c >= n && (r - 1) * c < n, "{n}: {r} × {c}");
        }
    }

    #[test]
    fn each_window_keeps_its_own_page_and_selection() {
        let mut app = VisioApp::default();
        let first = app.session.page;
        let id = app.run("shape.add", serde_json::json!({"master": "flow.process"})).unwrap();
        open(&mut app).unwrap();
        app.run("page.add", serde_json::json!({})).unwrap();
        let ctx = egui::Context::default();
        for _ in 0..3 {
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| app.draw(ui));
            out.textures_delta.clear();
        }
        assert_ne!(app.session.page, first, "the main window stays on the new page");
        let w = &app.windows[0];
        assert_eq!(w.page, first);
        assert!(w.selection.is_empty() && id.get("id").is_some());
        for _ in 0..20 {
            let _ = open(&mut app);
        }
        assert_eq!(app.windows.len(), MOST);
    }
}
