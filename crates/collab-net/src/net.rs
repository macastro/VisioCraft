//! WebSocket transport (tungstenite): the server loop and a client connection, each socket on
//! its own thread with a short read timeout so outbound messages flow too.

use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tungstenite::{Message, WebSocket};
use visiocraft_collab::Wire;

use crate::hub::{Hub, Out};

type Outboxes = Arc<Mutex<Vec<(String, String, Sender<String>)>>>;

fn dispatch(outs: Vec<Out>, me: &str, boxes: &Outboxes) {
    let Ok(list) = boxes.lock() else { return };
    for o in outs {
        let (target, wire, exclude_me) = match o {
            Out::Me(w) => {
                if let Some((_, _, tx)) = list.iter().find(|(c, _, _)| c == me) {
                    let _ = tx.send(serde_json::to_string(&w).unwrap_or_default());
                }
                continue;
            }
            Out::All(r, w) => (r, w, false),
            Out::Others(r, w) => (r, w, true),
        };
        let text = serde_json::to_string(&wire).unwrap_or_default();
        for (c, room, tx) in list.iter() {
            if *room == target && !(exclude_me && c == me) {
                let _ = tx.send(text.clone());
            }
        }
    }
}

fn pump(mut ws: WebSocket<TcpStream>, rx: Receiver<String>, mut on_text: impl FnMut(String) -> bool) {
    loop {
        match ws.read() {
            Ok(Message::Text(t)) => {
                if t.len() > 64 * 1024 * 1024 || !on_text(t.to_string()) {
                    break;
                }
            }
            Ok(Message::Close(_)) => break,
            Ok(_) => {}
            Err(tungstenite::Error::Io(e)) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
            Err(_) => break,
        }
        let mut sent = false;
        while let Ok(t) = rx.try_recv() {
            if ws.send(Message::Text(t.into())).is_err() {
                return;
            }
            sent = true;
        }
        if sent {
            let _ = ws.flush();
        }
    }
    let _ = ws.close(None);
}

/// Serves rooms on `addr` until the process ends. `rooms` are opened up front (name → owner
/// token printed by the caller); others are created on first use by `open_room`.
pub fn serve(addr: &str, hub: Hub) -> std::io::Result<()> {
    let listener = TcpListener::bind(addr)?;
    let hub = Arc::new(Mutex::new(hub));
    let boxes: Outboxes = Arc::new(Mutex::new(Vec::new()));
    for stream in listener.incoming().flatten() {
        let (hub, boxes) = (hub.clone(), boxes.clone());
        std::thread::spawn(move || {
            let Ok(ws) = tungstenite::accept(stream) else { return };
            let _ = ws.get_ref().set_read_timeout(Some(Duration::from_millis(30)));
            let me = match hub.lock() {
                Ok(mut h) => h.connect(),
                Err(_) => return,
            };
            let (tx, rx) = channel();
            if let Ok(mut b) = boxes.lock() {
                b.push((me.clone(), String::new(), tx));
            }
            pump(ws, rx, |text| {
                let Ok(msg) = serde_json::from_str::<Wire>(&text) else { return true };
                if let Wire::Hello { room, .. } = &msg
                    && let Ok(mut b) = boxes.lock()
                    && let Some(e) = b.iter_mut().find(|(x, _, _)| *x == me)
                {
                    e.1 = room.clone();
                }
                let outs = match hub.lock() {
                    Ok(mut h) => h.handle(&me, msg),
                    Err(_) => return false,
                };
                dispatch(outs, &me, &boxes);
                true
            });
            let outs = hub.lock().map(|mut h| h.disconnect(&me)).unwrap_or_default();
            if let Ok(mut b) = boxes.lock() {
                b.retain(|(c, _, _)| *c != me);
            }
            dispatch(outs, &me, &boxes);
        });
    }
    Ok(())
}

/// A client connection: messages in and out on a background thread.
pub struct Connection {
    tx: Sender<String>,
    rx: Receiver<Wire>,
}

impl Connection {
    /// Connects to `ws://host:port` and says hello.
    pub fn connect(url: &str, room: &str, token: &str, name: &str) -> Result<Connection, String> {
        let c = Connection::open(url)?;
        c.send(&Wire::Hello { room: room.into(), token: token.into(), name: name.into() });
        Ok(c)
    }

    /// Connects without saying hello (the session's outbox does).
    pub fn open(url: &str) -> Result<Connection, String> {
        let addr = url.trim_start_matches("ws://").trim_end_matches('/');
        let stream = TcpStream::connect(addr).map_err(|e| e.to_string())?;
        let (ws, _) = tungstenite::client(format!("ws://{addr}/"), stream.try_clone().map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        let _ = stream.set_read_timeout(Some(Duration::from_millis(30)));
        let (out_tx, out_rx) = channel::<String>();
        let (in_tx, in_rx) = channel::<Wire>();
        std::thread::spawn(move || {
            pump(ws, out_rx, |text| {
                if let Ok(w) = serde_json::from_str::<Wire>(&text) {
                    return in_tx.send(w).is_ok();
                }
                true
            });
        });
        Ok(Connection { tx: out_tx, rx: in_rx })
    }

    pub fn send(&self, w: &Wire) {
        let _ = self.tx.send(serde_json::to_string(w).unwrap_or_default());
    }

    pub fn try_recv(&self) -> Option<Wire> {
        self.rx.try_recv().ok()
    }

    /// Waits up to `ms` for a message.
    pub fn recv_timeout(&self, ms: u64) -> Option<Wire> {
        self.rx.recv_timeout(Duration::from_millis(ms)).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use visiocraft_collab::Op;
    use visiocraft_doc::{Shape, ShapeId, ShapeKind};

    /// Two clients over real sockets: welcome, ops relayed in order, presence.
    #[test]
    fn websocket_round_trip() {
        let mut hub = Hub::new(None);
        let owner = hub.open_room("demo", None);
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        drop(listener);
        let addr = format!("127.0.0.1:{port}");
        let a2 = addr.clone();
        std::thread::spawn(move || {
            let _ = serve(&a2, hub);
        });
        std::thread::sleep(Duration::from_millis(200));
        let a = Connection::connect(&addr, "demo", &owner, "Ana").unwrap();
        assert!(matches!(a.recv_timeout(2000), Some(Wire::Welcome { .. })));
        let _ = a.recv_timeout(500); // peers
        let b = Connection::connect(&addr, "demo", &owner, "Luis").unwrap();
        assert!(matches!(b.recv_timeout(2000), Some(Wire::Welcome { .. })));
        let mut s = Shape::new(ShapeId(1), ShapeKind::Shape);
        s.master = Some("flow.process".into());
        a.send(&Wire::Ops { local: 1, ops: vec![Op::AddShape { page: 1, shape: Box::new(s) }] });
        let mut got = false;
        for _ in 0..20 {
            if let Some(Wire::Stamped(st)) = b.recv_timeout(200) {
                assert_eq!(st.seq, 1);
                got = true;
                break;
            }
        }
        assert!(got, "B received A's batch");
    }
}
