//! The control channel (native only): JSON lines on `127.0.0.1:<port>`, each carrying the
//! window's key, so scripts and agents can drive the running app.
//!
//! `{"id":1,"key":"…","method":"engine.execute","params":{"command":"shape.add","params":{…}}}`
//! Methods: `engine.execute`, `ui.execute` (`ui.*` commands), `ui.state`, `ui.screenshot` (the
//! whole window, rendered headlessly to a PNG), `page.png` (the page alone). Keys never travel
//! anywhere else; the assistant's API keys are never accepted here.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::mpsc::{Receiver, Sender, channel};

use serde_json::{Value, json};

use crate::VisioApp;

type Request = (Value, Sender<Value>);

pub struct Server {
    rx: Receiver<Request>,
    pub key: String,
    pub port: u16,
}

/// Where the key for a port is written.
pub fn key_path(port: u16) -> std::path::PathBuf {
    let base = std::env::var_os("VISIOCRAFT_PROFILE_DIR")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config").join("visiocraft")))
        .unwrap_or_else(std::env::temp_dir);
    base.join(format!("control-key.local-{port}"))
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
    let mut handled = 0;
    while let Ok((msg, reply)) = server.rx.try_recv() {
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
