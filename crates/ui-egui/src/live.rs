//! Live collaboration in the window: the transport (native only), remote cursors and
//! selections, following a collaborator, and the "Live" pane.

use egui::{Color32, Ui};
use serde_json::json;
use visiocraft_engine::doc::kurbo::Point;

use crate::VisioApp;
use crate::i18n::tl;
use crate::ribbon::color32;

/// Form fields and the connection.
pub struct State {
    pub url: String,
    pub room: String,
    pub token: String,
    pub name: String,
    pub port: String,
    #[cfg(not(target_arch = "wasm32"))]
    conn: Option<visiocraft_collab_net::Connection>,
    last_presence: f64,
    last_cursor: Option<Point>,
}

impl Default for State {
    fn default() -> Self {
        State {
            url: "ws://127.0.0.1:7991".into(),
            room: "dibujo".into(),
            token: String::new(),
            name: String::new(),
            port: "7991".into(),
            #[cfg(not(target_arch = "wasm32"))]
            conn: None,
            last_presence: -1.0,
            last_cursor: None,
        }
    }
}

/// Once per frame: host if asked, connect, exchange messages, send presence.
pub fn poll(app: &mut VisioApp, ctx: &egui::Context) {
    #[cfg(not(target_arch = "wasm32"))]
    transport(app);
    let Some(live) = app.session.live.as_ref() else { return };
    // Follow: scroll to the followed collaborator's visible area.
    if let Some([x0, _y0, _x1, y1]) = live.follow_view
        && x0.is_finite()
        && y1.is_finite()
    {
        app.canvas.origin = Point::new(x0, y1);
    }
    let now = ctx.input(|i| i.time);
    let cursor = app.canvas.cursor;
    if now - app.live.last_presence > 0.08 && cursor != app.live.last_cursor {
        app.live.last_presence = now;
        app.live.last_cursor = cursor;
        let r = app.canvas.rect();
        let a = app.canvas.to_page(r.left_top());
        let b = app.canvas.to_page(r.right_bottom());
        app.session.collab_presence(cursor.map(|p| (p.x, p.y)), Some([a.x.min(b.x), a.y.min(b.y), a.x.max(b.x), a.y.max(b.y)]));
    }
    ctx.request_repaint_after(std::time::Duration::from_millis(60));
}

#[cfg(not(target_arch = "wasm32"))]
fn transport(app: &mut VisioApp) {
    use visiocraft_collab_net::{Connection, Hub, serve};
    let Some(live) = app.session.live.as_mut() else {
        app.live.conn = None;
        return;
    };
    if let Some(port) = live.host.take() {
        let mut hub = Hub::new(None);
        live.token = hub.open_room(&live.room, None);
        let addr = format!("0.0.0.0:{port}");
        std::thread::spawn(move || {
            let _ = serve(&addr, hub);
        });
        std::thread::sleep(std::time::Duration::from_millis(100));
        live.outbox.push(visiocraft_collab_net::Wire::Hello { room: live.room.clone(), token: live.token.clone(), name: live.name.clone() });
        app.live.token = live.token.clone();
        app.live.conn = None;
    }
    if app.live.conn.is_none() && !live.status.starts_with("error") {
        match Connection::open(&live.url) {
            Ok(c) => {
                live.connected = true;
                app.live.conn = Some(c);
            }
            Err(e) => {
                live.status = format!("error: {e}");
                return;
            }
        }
    }
    let Some(conn) = app.live.conn.as_ref() else { return };
    let mut n = 0;
    while let Some(w) = conn.try_recv() {
        app.session.collab_receive(w);
        n += 1;
        if n > 500 {
            break;
        }
    }
    for w in app.session.collab_flush() {
        conn.send(&w);
    }
}

/// Remote cursors and selections, as canvas overlays.
pub fn overlays(app: &VisioApp) -> Vec<(Vec<Point>, Color32, String)> {
    let Some(live) = app.session.live.as_ref() else { return Vec::new() };
    let k = 14.0 / app.canvas.scale.max(1e-6);
    let mut out = Vec::new();
    for p in live.peers.iter().filter(|p| p.page == app.session.page) {
        let col = color32(&p.color);
        if let Some((x, y)) = p.cursor {
            let pts = vec![Point::new(x, y), Point::new(x + 0.35 * k, y - k), Point::new(x + 0.75 * k, y - 0.6 * k)];
            out.push((pts, col, p.name.clone()));
        }
        if let Some(page) = app.session.page() {
            for id in &p.selection {
                if let Some(s) = page.shape(*id) {
                    let b = visiocraft_engine::doc::shape_bounds(&app.session.doc, page, s);
                    out.push((
                        vec![Point::new(b.x0, b.y0), Point::new(b.x1, b.y0), Point::new(b.x1, b.y1), Point::new(b.x0, b.y1)],
                        col,
                        String::new(),
                    ));
                }
            }
        }
    }
    out
}

/// The "Live" pane: share, join, people, invites and version history.
pub fn pane(app: &mut VisioApp, ui: &mut Ui) {
    ui.heading(tl("Live Session"));
    let status = app.session.run("collab.status", &json!({})).unwrap_or_default();
    if status["live"] != json!(true) {
        ui.label(tl("Share this drawing"));
        ui.horizontal(|ui| {
            ui.label(tl("Port"));
            ui.text_edit_singleline(&mut app.live.port);
        });
        if ui.button(tl("Share Live")).clicked() {
            let port: u16 = app.live.port.trim().parse().unwrap_or(7991);
            let _ = app.run("collab.start", json!({"port": port, "room": app.live.room}));
        }
        ui.separator();
        ui.label(tl("Join a session"));
        for (label, v) in [("Server", &mut app.live.url), ("Room", &mut app.live.room), ("Invite", &mut app.live.token), ("Name", &mut app.live.name)]
        {
            ui.horizontal(|ui| {
                ui.label(tl(label));
                ui.text_edit_singleline(v);
            });
        }
        if ui.button(tl("Join")).clicked() {
            if app.ui.prefs.settings.always_own_name && !app.ui.prefs.user_name.trim().is_empty() {
                app.live.name = app.ui.prefs.user_name.trim().to_string();
            }
            let name = if app.live.name.trim().is_empty() { None } else { Some(app.live.name.clone()) };
            if let Err(e) = app.run("collab.join", json!({"url": app.live.url, "room": app.live.room, "token": app.live.token.trim(), "name": name}))
            {
                app.ui.status = e;
            }
        }
        return;
    }
    ui.label(format!("{} · {}", status["room"].as_str().unwrap_or(""), status["status"].as_str().unwrap_or("")));
    if !app.live.token.is_empty() {
        ui.horizontal(|ui| {
            ui.label(tl("Owner token"));
            ui.code(&app.live.token);
        });
    }
    if ui.button(tl("Leave")).clicked() {
        let _ = app.run("collab.leave", json!({}));
        return;
    }
    ui.separator();
    ui.label(egui::RichText::new(tl("People")).strong());
    let following = status["follow"].as_str().map(str::to_string);
    for p in status["peers"].as_array().cloned().unwrap_or_default() {
        let id = p["id"].as_str().unwrap_or("").to_string();
        ui.horizontal(|ui| {
            ui.colored_label(color32(p["color"].as_str().unwrap_or("#888888")), "●");
            ui.label(p["name"].as_str().unwrap_or(""));
            let on = following.as_deref() == Some(id.as_str());
            if ui.selectable_label(on, tl("Follow")).clicked() {
                let _ = app.run("collab.follow", if on { json!({}) } else { json!({"who": id}) });
            }
        });
    }
    ui.separator();
    ui.label(egui::RichText::new(tl("Invite")).strong());
    ui.horizontal(|ui| {
        for role in ["editor", "commenter", "viewer"] {
            if ui.button(tl(role)).clicked() {
                let _ = app.run("collab.invite", json!({"role": role}));
            }
        }
    });
    if let Some((t, r)) = app.session.live.as_ref().and_then(|l| l.invite.clone()) {
        ui.label(format!("{} ({:?})", tl("Invite token"), r));
        ui.code(t);
    }
    ui.separator();
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(tl("Version History")).strong());
        if ui.small_button("⟳").clicked() {
            let _ = app.run("history.list", json!({}));
        }
    });
    let revs = app.session.live.as_ref().map(|l| l.revisions.clone()).unwrap_or_default();
    egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
        for r in revs.iter().rev().take(200) {
            ui.horizontal(|ui| {
                ui.label(format!("#{} · {} · {} ops", r.seq, r.client, r.ops));
                if ui.small_button(tl("Restore")).clicked() {
                    let _ = app.run("history.restore", json!({"seq": r.seq}));
                }
            });
        }
    });
}
