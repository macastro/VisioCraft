//! Rooms and their rules, without network.

use std::collections::HashMap;
use std::path::PathBuf;

use visiocraft_collab::{Presence, Revision, Role, Server, Wire, diff_ops, replay};
use visiocraft_doc::Document;

/// Where a message goes.
#[derive(Debug, Clone, PartialEq)]
pub enum Out {
    /// To the client that sent the request.
    Me(Wire),
    /// To every client in the room (including the sender).
    All(String, Wire),
    /// To every client in the room except the sender.
    Others(String, Wire),
}

struct Room {
    server: Server,
    base: Document,
    tokens: HashMap<String, Role>,
    presence: HashMap<String, Presence>,
    times: Vec<f64>,
}

struct Member {
    room: String,
    role: Role,
}

/// The rooms of a server.
#[derive(Default)]
pub struct Hub {
    rooms: HashMap<String, Room>,
    members: HashMap<String, Member>,
    data_dir: Option<PathBuf>,
    next_client: u64,
    clock: f64,
}

const COLORS: [&str; 8] = ["#2F6FD0", "#B03A2E", "#2E7D32", "#8E44AD", "#E07B1F", "#0E7C86", "#C2185B", "#5D4037"];

fn token(seed: u64) -> String {
    // Unguessable enough for invite links on a self-hosted server: mixes a counter with the
    // address of a fresh allocation and the time.
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0) as u64;
    let a = Box::new(seed);
    let p = &*a as *const u64 as u64;
    let mut x = t ^ p.rotate_left(17) ^ seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let mut out = String::new();
    for _ in 0..4 {
        x ^= x >> 33;
        x = x.wrapping_mul(0xff51_afd7_ed55_8ccd);
        x ^= x >> 33;
        out.push_str(&format!("{x:016x}"));
    }
    out
}

impl Hub {
    pub fn new(data_dir: Option<PathBuf>) -> Hub {
        Hub { data_dir, ..Hub::default() }
    }

    /// Creates a room (or loads it from disk) with an owner token; returns the token.
    pub fn open_room(&mut self, room: &str, doc: Option<Document>) -> String {
        let owner = token(self.rooms.len() as u64 + 1);
        let doc = doc.or_else(|| self.load(room)).unwrap_or_default();
        let mut tokens = self.load_tokens(room);
        tokens.insert(owner.clone(), Role::Owner);
        self.rooms
            .insert(room.to_string(), Room { server: Server::new(doc.clone()), base: doc, tokens, presence: HashMap::new(), times: Vec::new() });
        self.save_tokens(room);
        owner
    }

    fn tokens_path(&self, room: &str) -> Option<PathBuf> {
        self.path(room).map(|p| p.with_extension("tokens.json"))
    }

    fn load_tokens(&self, room: &str) -> HashMap<String, Role> {
        self.tokens_path(room)
            .and_then(|p| std::fs::read(p).ok())
            .and_then(|b| serde_json::from_slice::<HashMap<String, Role>>(&b).ok())
            .map(|mut m| {
                m.retain(|k, _| k.len() <= 128);
                m
            })
            .unwrap_or_default()
    }

    fn save_tokens(&self, room: &str) {
        if let (Some(p), Some(r)) = (self.tokens_path(room), self.rooms.get(room))
            && let Ok(b) = serde_json::to_vec_pretty(&r.tokens)
        {
            let _ = std::fs::write(p, b);
        }
    }

    /// Adds a token with a role to a room.
    pub fn grant(&mut self, room: &str, role: Role) -> Option<String> {
        let t = token(self.next_client.wrapping_add(7919));
        self.rooms.get_mut(room)?.tokens.insert(t.clone(), role);
        self.save_tokens(room);
        Some(t)
    }

    fn path(&self, room: &str) -> Option<PathBuf> {
        let safe: String = room.chars().filter(|c| c.is_alphanumeric() || *c == '-' || *c == '_').take(64).collect();
        self.data_dir.as_ref().filter(|_| !safe.is_empty()).map(|d| d.join(format!("{safe}.vcraft")))
    }

    fn load(&self, room: &str) -> Option<Document> {
        let bytes = std::fs::read(self.path(room)?).ok()?;
        visiocraft_formats::vcraft::read(&bytes).ok()
    }

    /// Saves a room to disk.
    pub fn save(&self, room: &str) {
        if let (Some(p), Some(r)) = (self.path(room), self.rooms.get(room))
            && let Ok(b) = visiocraft_formats::vcraft::write(&r.server.doc)
        {
            let tmp = p.with_extension("vcraft.tmp");
            if std::fs::write(&tmp, b).is_ok() {
                let _ = std::fs::rename(&tmp, &p);
            }
        }
    }

    /// The document of a room.
    pub fn doc(&self, room: &str) -> Option<&Document> {
        self.rooms.get(room).map(|r| &r.server.doc)
    }

    /// A new client id.
    pub fn connect(&mut self) -> String {
        self.next_client += 1;
        format!("c{}", self.next_client)
    }

    /// A client left.
    pub fn disconnect(&mut self, client: &str) -> Vec<Out> {
        let Some(m) = self.members.remove(client) else { return vec![] };
        let Some(r) = self.rooms.get_mut(&m.room) else { return vec![] };
        r.presence.remove(client);
        let peers = r.presence.values().cloned().collect();
        vec![Out::All(m.room, Wire::Peers { peers })]
    }

    /// Handles a message from a client.
    pub fn handle(&mut self, client: &str, msg: Wire) -> Vec<Out> {
        self.clock += 1.0;
        let refuse = |r: &str| vec![Out::Me(Wire::Refused { reason: r.to_string() })];
        if let Wire::Hello { room, token, name } = msg {
            let Some(r) = self.rooms.get_mut(&room) else { return refuse("no such room") };
            let Some(role) = r.tokens.get(&token).copied() else { return refuse("invalid invite") };
            let n = r.presence.len();
            let me = Presence {
                client: client.to_string(),
                name: name.chars().take(40).collect(),
                color: COLORS[n % COLORS.len()].to_string(),
                page: 1,
                ..Presence::default()
            };
            r.presence.insert(client.to_string(), me);
            let welcome = Wire::Welcome { client: client.to_string(), role, seq: r.server.log.len() as u64, doc: Box::new(r.server.doc.clone()) };
            let peers = r.presence.values().cloned().collect();
            self.members.insert(client.to_string(), Member { room: room.clone(), role });
            return vec![Out::Me(welcome), Out::All(room, Wire::Peers { peers })];
        }
        let Some(m) = self.members.get(client) else { return refuse("say hello first") };
        let (room, role) = (m.room.clone(), m.role);
        let Some(r) = self.rooms.get_mut(&room) else { return refuse("room closed") };
        match msg {
            Wire::Ops { local, ops } => {
                if !role.allows(&ops) {
                    return refuse("your role can't edit this drawing");
                }
                if ops.len() > 100_000 {
                    return refuse("batch too large");
                }
                let st = r.server.submit(client, local, ops);
                r.times.push(self.clock);
                let save = st.seq % 20 == 0;
                let out = vec![Out::All(room.clone(), Wire::Stamped(st))];
                if save {
                    self.save(&room);
                }
                out
            }
            Wire::Presence(mut p) => {
                p.client = client.to_string();
                if let Some(old) = r.presence.get(client) {
                    p.color = old.color.clone();
                    p.name = old.name.clone();
                }
                r.presence.insert(client.to_string(), p.clone());
                vec![Out::Others(room, Wire::Presence(p))]
            }
            Wire::Invite { role: want } => {
                if role != Role::Owner {
                    return refuse("only owners can invite");
                }
                let t = token(self.clock as u64);
                r.tokens.insert(t.clone(), want);
                self.save_tokens(&room);
                vec![Out::Me(Wire::InviteLink { token: t, role: want })]
            }
            Wire::History => {
                let revisions = r
                    .server
                    .log
                    .iter()
                    .zip(r.times.iter().chain(std::iter::repeat(&0.0)))
                    .map(|(s, t)| Revision { seq: s.seq, client: s.client.clone(), ops: s.ops.len(), time: *t })
                    .collect();
                vec![Out::Me(Wire::Revisions { revisions })]
            }
            Wire::Restore { seq } => {
                if !matches!(role, Role::Owner | Role::Editor) {
                    return refuse("your role can't restore");
                }
                let mut target = r.base.clone();
                for st in r.server.log.iter().take_while(|s| s.seq <= seq) {
                    let _ = replay(&mut target, &st.ops);
                }
                let ops = diff_ops(&r.server.doc, &target);
                let st = r.server.submit(client, 0, ops);
                r.times.push(self.clock);
                vec![Out::All(room, Wire::Stamped(st))]
            }
            Wire::Snapshot => {
                vec![Out::Me(Wire::Welcome { client: client.to_string(), role, seq: r.server.log.len() as u64, doc: Box::new(r.server.doc.clone()) })]
            }
            _ => refuse("unexpected message"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use visiocraft_collab::{Client, Op};
    use visiocraft_doc::{Cell, Shape, ShapeId, ShapeKind};

    fn shape(id: u64) -> Shape {
        let mut s = Shape::new(ShapeId(id), ShapeKind::Shape);
        s.master = Some("flow.process".into());
        s
    }

    #[test]
    fn roles_presence_history_restore() {
        let mut hub = Hub::new(None);
        let owner = hub.open_room("sala", None);
        let a = hub.connect();
        let b = hub.connect();
        assert!(matches!(
            hub.handle(&a, Wire::Hello { room: "sala".into(), token: "nope".into(), name: "x".into() })[0],
            Out::Me(Wire::Refused { .. })
        ));
        let out = hub.handle(&a, Wire::Hello { room: "sala".into(), token: owner.clone(), name: "Ana".into() });
        assert!(matches!(&out[0], Out::Me(Wire::Welcome { role: Role::Owner, .. })));
        // An invite for a viewer.
        let Out::Me(Wire::InviteLink { token, .. }) = hub.handle(&a, Wire::Invite { role: Role::Viewer }).remove(0) else { panic!() };
        hub.handle(&b, Wire::Hello { room: "sala".into(), token, name: "Luis".into() });
        // Viewers can't edit.
        let r = hub.handle(&b, Wire::Ops { local: 1, ops: vec![Op::AddShape { page: 1, shape: Box::new(shape(1)) }] });
        assert!(matches!(r[0], Out::Me(Wire::Refused { .. })));
        // The owner edits twice; both are stamped for everyone.
        let r = hub.handle(&a, Wire::Ops { local: 1, ops: vec![Op::AddShape { page: 1, shape: Box::new(shape(1)) }] });
        assert!(matches!(&r[0], Out::All(_, Wire::Stamped(s)) if s.seq == 1));
        hub.handle(&a, Wire::Ops { local: 2, ops: vec![Op::SetCell { page: 1, id: ShapeId(1), name: "PinX".into(), cell: Some(Cell::value(5.0)) }] });
        // Presence goes to the others.
        let r = hub.handle(&a, Wire::Presence(Presence { cursor: Some((1.0, 2.0)), ..Presence::default() }));
        assert!(matches!(&r[0], Out::Others(_, Wire::Presence(p)) if p.name == "Ana" && p.cursor == Some((1.0, 2.0))));
        // History and restore to revision 1.
        let Out::Me(Wire::Revisions { revisions }) = hub.handle(&a, Wire::History).remove(0) else { panic!() };
        assert_eq!(revisions.len(), 2);
        hub.handle(&a, Wire::Restore { seq: 1 });
        let doc = hub.doc("sala").unwrap();
        assert!(doc.pages[0].shape(ShapeId(1)).unwrap().cells.get("PinX").is_none(), "back to revision 1");
        assert_eq!(hub.disconnect(&b).len(), 1);
    }

    /// Two editors through the hub converge.
    #[test]
    fn editors_converge_through_the_hub() {
        let mut hub = Hub::new(None);
        let owner = hub.open_room("r", None);
        let (a, b) = (hub.connect(), hub.connect());
        hub.handle(&a, Wire::Hello { room: "r".into(), token: owner.clone(), name: "A".into() });
        let ed = hub.grant("r", Role::Editor).unwrap();
        hub.handle(&b, Wire::Hello { room: "r".into(), token: ed, name: "B".into() });
        let mut ca = Client::new(&a, Document::default());
        let mut cb = Client::new(&b, Document::default());
        let mut log = Vec::new();
        for i in 1..=6u64 {
            let (c, who) = if i % 2 == 0 { (&mut ca, &a) } else { (&mut cb, &b) };
            let l = c.edit(vec![
                Op::AddShape { page: 1, shape: Box::new(shape(i)) },
                Op::SetCell { page: 1, id: ShapeId(1), name: "PinX".into(), cell: Some(Cell::value(i as f64)) },
            ]);
            let ops = c.pending.last().map(|p| p.1.clone()).unwrap_or_default();
            for o in hub.handle(who, Wire::Ops { local: l, ops }) {
                if let Out::All(_, Wire::Stamped(s)) = o {
                    log.push(s);
                }
            }
        }
        ca.receive(&log);
        cb.receive(&log);
        let server = hub.doc("r").unwrap();
        assert_eq!(ca.doc.pages, server.pages);
        assert_eq!(cb.doc.pages, server.pages);
    }
}
#[cfg(test)]
mod serde_check {
    use super::*;
    #[test]
    fn welcome_round_trips() {
        // With a shape: a room that already has a drawing could not be joined.
        let mut doc = Document::default();
        let shape = visiocraft_doc::Shape::new(visiocraft_doc::ShapeId(7), visiocraft_doc::ShapeKind::Shape);
        doc.pages[0].shapes.insert(visiocraft_doc::ShapeId(7), shape);
        let w = Wire::Welcome { client: "c".into(), role: Role::Owner, seq: 0, doc: Box::new(doc) };
        let t = serde_json::to_string(&w).unwrap();
        let back: Result<Wire, _> = serde_json::from_str(&t);
        assert!(back.is_ok(), "{back:?} {}", &t[..t.len().min(300)]);
        let h = serde_json::to_string(&Wire::Hello { room: "a".into(), token: "b".into(), name: "c".into() }).unwrap();
        assert!(serde_json::from_str::<Wire>(&h).is_ok(), "{h}");
    }
}
