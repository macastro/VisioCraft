//! `visiocraft-server --port 7991 [--data DIR] [--room NAME [--doc FILE]]...`
//!
//! Hosts collaboration rooms over WebSocket. For each room it prints the owner token and an
//! editor invite; rooms are saved as `.vcraft` in `--data` (with their invite tokens).
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

use std::path::PathBuf;

use visiocraft_collab_net::{Hub, Role, serve};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut port = 7991u16;
    let mut data = None;
    let mut rooms: Vec<(String, Option<String>)> = Vec::new();
    let mut i = 0;
    while let Some(a) = args.get(i) {
        let v = args.get(i + 1).cloned();
        match a.as_str() {
            "--port" => port = v.and_then(|v| v.parse().ok()).unwrap_or(port),
            "--data" => data = v.map(PathBuf::from),
            "--room" => rooms.push((v.unwrap_or_else(|| "dibujo".into()), None)),
            "--doc" => {
                if let Some(last) = rooms.last_mut() {
                    last.1 = v;
                }
            }
            "-h" | "--help" => {
                println!("visiocraft-server --port 7991 [--data DIR] [--room NAME [--doc FILE]]...");
                return;
            }
            other => {
                eprintln!("unknown argument {other}");
                std::process::exit(2);
            }
        }
        i += 2;
    }
    if rooms.is_empty() {
        rooms.push(("dibujo".into(), None));
    }
    if let Some(d) = &data {
        let _ = std::fs::create_dir_all(d);
    }
    let mut hub = Hub::new(data);
    for (room, doc) in rooms {
        let doc = doc.and_then(|p| {
            let bytes = std::fs::read(&p).map_err(|e| eprintln!("{p}: {e}")).ok()?;
            visiocraft_formats::read(&p, &bytes).map_err(|e| eprintln!("{p}: {e}")).ok()
        });
        let owner = hub.open_room(&room, doc);
        let editor = hub.grant(&room, Role::Editor).unwrap_or_default();
        println!("room {room}: owner token {owner}");
        println!("room {room}: editor invite {editor}");
    }
    println!("listening on ws://0.0.0.0:{port}");
    if let Err(e) = serve(&format!("0.0.0.0:{port}"), hub) {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
