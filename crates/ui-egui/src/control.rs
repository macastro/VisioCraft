//! The control channel (native only): JSON lines on `127.0.0.1:<port>`, each carrying the
//! window's key, so scripts and agents can drive the running app.
//!
//! `{"id":1,"key":"…","method":"engine.execute","params":{"command":"shape.add","params":{…}}}`
//! Methods: `engine.execute`, `ui.execute` (`ui.*` commands), `ui.state`, `ui.screenshot` (the
//! whole window, rendered headlessly to a PNG), `page.png` (the page alone), `ui.input` (pointer
//! and keyboard for this window only: `{"steps":[[{"move":[x,y]}],[{"down":0}],[{"up":0}],
//! [{"text":"Hi"}],[{"key":"Enter","mods":"ctrl"}],[{"wait":300}]]}`, one step per frame, in
//! points; the answer comes when all have been handled). Keys never travel
//! anywhere else; the assistant's API keys are never accepted here.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::mpsc::{Receiver, Sender, channel};

use serde_json::{Value, json};

use crate::VisioApp;

type Request = (Value, Sender<Value>);

/// Pointer and keyboard steps waiting for their frame, and who to tell when they are done.
#[derive(Default)]
pub struct Input {
    steps: std::collections::VecDeque<Value>,
    until: Option<std::time::Instant>,
    reply: Option<(Value, Sender<Value>)>,
}

const MAX_STEPS: usize = 20_000;

impl Input {
    pub fn new(steps: Vec<Value>) -> Input {
        Input { steps: steps.into_iter().take(MAX_STEPS).collect(), until: None, reply: None }
    }
}

fn modifiers(names: &str) -> egui::Modifiers {
    let has = |n: &str| names.split('+').any(|x| x.eq_ignore_ascii_case(n));
    egui::Modifiers { alt: has("alt"), ctrl: has("ctrl"), shift: has("shift"), mac_cmd: false, command: has("ctrl") }
}

/// The egui events of one step (`at`: where the pointer is).
fn events(step: &Value, at: &mut egui::Pos2, held: &mut egui::Modifiers) -> Vec<egui::Event> {
    let mut out = Vec::new();
    for e in step.as_array().map(Vec::as_slice).unwrap_or_default() {
        let mods = modifiers(e.get("mods").and_then(Value::as_str).unwrap_or(""));
        *held = mods;
        if let Some(p) = e.get("move").and_then(Value::as_array) {
            let n = |i: usize| p.get(i).and_then(Value::as_f64).unwrap_or(0.0).clamp(-1e4, 1e5) as f32;
            *at = egui::pos2(n(0), n(1));
            out.push(egui::Event::PointerMoved(*at));
        }
        for (name, pressed) in [("down", true), ("up", false)] {
            if let Some(b) = e.get(name).and_then(Value::as_u64) {
                let button = if b == 2 { egui::PointerButton::Secondary } else { egui::PointerButton::Primary };
                out.push(egui::Event::PointerButton { pos: *at, button, pressed, modifiers: mods });
            }
        }
        if let Some(t) = e.get("text").and_then(Value::as_str) {
            out.push(egui::Event::Text(t.chars().take(10_000).collect()));
        }
        match e.get("key").and_then(Value::as_str) {
            Some("Copy") => out.push(egui::Event::Copy),
            Some("Cut") => out.push(egui::Event::Cut),
            Some(k) => {
                if let Some(key) = egui::Key::from_name(k) {
                    for pressed in [true, false] {
                        out.push(egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: mods });
                    }
                }
            }
            None => {}
        }
    }
    out
}

/// Hands the next step to this frame (called before each frame of the window).
pub fn feed(app: &mut VisioApp, raw: &mut egui::RawInput) {
    let Some(inp) = app.input.as_mut() else { return };
    if inp.until.is_some_and(|t| std::time::Instant::now() < t) {
        return;
    }
    inp.until = None;
    let Some(step) = inp.steps.pop_front() else { return };
    if let Some(ms) = step.pointer("/0/wait").and_then(Value::as_u64) {
        inp.until = Some(std::time::Instant::now() + std::time::Duration::from_millis(ms.min(5_000)));
    }
    // The person's own pointer would get in the way of the scripted one.
    raw.events.retain(|e| {
        !matches!(e, egui::Event::PointerMoved(_) | egui::Event::PointerButton { .. } | egui::Event::PointerGone | egui::Event::MouseMoved(_))
    });
    let mut mods = egui::Modifiers::NONE;
    let new = events(&step, &mut app.input_at, &mut mods);
    raw.events.push(egui::Event::ModifiersChanged(mods));
    raw.events.extend(new);
    raw.focused = true;
}

pub struct Server {
    rx: Receiver<Request>,
    pub key: String,
    pub port: u16,
}

/// Where the key for a port is written.
pub fn key_path(port: u16) -> std::path::PathBuf {
    visiocraft_ai::keys::profile_dir().join(format!("control-key.local-{port}"))
}

fn new_key() -> String {
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};
    let mut out = String::new();
    for _ in 0..4 {
        let mut h = RandomState::new().build_hasher();
        h.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0));
        out.push_str(&format!("{:016x}", h.finish()));
    }
    out
}

/// Starts listening; the key is written (owner-only on Unix) next to the user's settings.
pub fn start(port: u16) -> std::io::Result<Server> {
    let listener = TcpListener::bind(("127.0.0.1", port))?;
    let key = new_key();
    let path = key_path(port);
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    std::fs::write(&path, &key)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
    }
    let (tx, rx) = channel::<Request>();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let tx = tx.clone();
            std::thread::spawn(move || {
                let Ok(read) = stream.try_clone() else { return };
                let mut write = stream;
                for line in BufReader::new(read).lines().map_while(Result::ok) {
                    let msg: Value = serde_json::from_str(&line).unwrap_or_else(|e| json!({"error": e.to_string()}));
                    let (rtx, rrx) = channel();
                    if tx.send((msg, rtx)).is_err() {
                        return;
                    }
                    let resp = rrx.recv().unwrap_or_else(|_| json!({"error": "closed"}));
                    if writeln!(write, "{resp}").is_err() {
                        return;
                    }
                }
            });
        }
    });
    Ok(Server { rx, key, port })
}

fn handle(app: &mut VisioApp, msg: &Value, key: &str) -> Value {
    let id = msg.get("id").cloned().unwrap_or(Value::Null);
    if msg.get("key").and_then(Value::as_str) != Some(key) {
        return json!({"id": id, "error": "bad key"});
    }
    let method = msg.get("method").and_then(Value::as_str).unwrap_or("");
    let params = msg.get("params").cloned().unwrap_or(Value::Null);
    let cmd = params.get("command").and_then(Value::as_str).unwrap_or("").to_string();
    let cparams = params.get("params").cloned().unwrap_or(Value::Null);
    let result = match method {
        "engine.execute" if cmd.starts_with("ai.") && cparams.to_string().to_lowercase().contains("key") => {
            Err("API keys are never accepted over the control channel".to_string())
        }
        "engine.execute" | "ui.execute" => app.run(&cmd, cparams),
        "ui.state" => app.run("ui.state", json!({})),
        "ui.screenshot" => {
            let path = params.get("path").and_then(Value::as_str).unwrap_or("/tmp/visiocraft-shot.png").to_string();
            let w = params.get("width").and_then(Value::as_u64).unwrap_or(1440) as u32;
            let h = params.get("height").and_then(Value::as_u64).unwrap_or(900) as u32;
            crate::headless::screenshot(app, w, h)
                .and_then(|png| std::fs::write(&path, png).map_err(|e| e.to_string()))
                .map(|_| json!({"path": path}))
        }
        "page.png" => {
            let path = params.get("path").and_then(Value::as_str).unwrap_or("/tmp/visiocraft-page.png").to_string();
            app.run("file.export", json!({"path": path}))
        }
        other => Err(format!("unknown method {other}")),
    };
    match result {
        Ok(v) => json!({"id": id, "result": v}),
        Err(e) => json!({"id": id, "error": e}),
    }
}

/// Handles pending requests (called every frame).
pub fn poll(app: &mut VisioApp, ctx: &egui::Context) {
    let Some(server) = app.control.take() else { return };
    // Scripted input first: what comes next in the channel waits for it.
    if let Some(mut inp) = app.input.take() {
        if inp.steps.is_empty() && inp.until.is_none() {
            if let Some((id, reply)) = inp.reply.take() {
                let _ = reply.send(json!({"id": id, "result": {"ok": true}}));
            }
        } else {
            app.input = Some(inp);
            app.control = Some(server);
            ctx.request_repaint();
            return;
        }
    }
    let mut handled = 0;
    while let Ok((msg, reply)) = server.rx.try_recv() {
        if msg.get("method").and_then(Value::as_str) == Some("ui.input") && msg.get("key").and_then(Value::as_str) == Some(&server.key) {
            let steps = msg.pointer("/params/steps").and_then(Value::as_array).cloned().unwrap_or_default();
            let id = msg.get("id").cloned().unwrap_or(Value::Null);
            app.input = Some(Input { reply: Some((id, reply)), ..Input::new(steps) });
            ctx.request_repaint();
            break;
        }
        let resp = handle(app, &msg, &server.key);
        let _ = reply.send(resp);
        handled += 1;
        if handled > 50 {
            break;
        }
    }
    app.control = Some(server);
    ctx.request_repaint_after(std::time::Duration::from_millis(100));
}
