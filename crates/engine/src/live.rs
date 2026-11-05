//! Live collaboration state of a session, without network: commands queue [`Wire`] messages
//! in an outbox and the app's transport (`visiocraft-collab-net`) delivers them and feeds the
//! replies back through [`Session::collab_receive`].

use visiocraft_collab::{Client, Presence, Revision, Role, Wire, diff_ops};
use visiocraft_doc::Document;

use crate::Session;

/// A live session: where it is connected, who is there, what is waiting to be sent.
#[derive(Debug, Clone)]
pub struct Live {
    pub url: String,
    pub room: String,
    pub token: String,
    pub name: String,
    /// The server's id for this client (after the welcome).
    pub me: String,
    pub role: Option<Role>,
    pub client: Client,
    /// How much of the journal was already sent.
    pub sent: usize,
    pub peers: Vec<Presence>,
    /// The collaborator being followed.
    pub follow: Option<String>,
    /// The followed collaborator's visible area, for the UI to scroll to.
    pub follow_view: Option<[f64; 4]>,
    pub outbox: Vec<Wire>,
    pub revisions: Vec<Revision>,
    pub invite: Option<(String, Role)>,
    pub status: String,
    /// Upload this session's drawing into the room after the welcome (hosting).
    pub share: bool,
    /// The app should host a server on this port (`collab.start`).
    pub host: Option<u16>,
    /// The transport is connected.
    pub connected: bool,
    /// Next shape id in this collaborator's own lane (so concurrent additions never collide).
    pub lane: u64,
}

/// Ids per collaborator lane; lanes 1..=120 keep ids within 32 bits (VSDX).
pub const LANE: u64 = 1 << 24;

/// The id lane of a server-assigned client id (`c17` → 18).
fn lane_of(client: &str) -> u64 {
    client.trim_start_matches('c').parse::<u64>().map(|n| n % 120 + 1).unwrap_or(1)
}

fn lane_start(doc: &Document, lane: u64) -> u64 {
    let (lo, hi) = (lane * LANE, (lane + 1) * LANE);
    let max = doc.pages.iter().flat_map(|p| p.shapes.keys()).map(|k| k.0).filter(|k| (lo..hi).contains(k)).max();
    max.map(|m| m + 1).unwrap_or(lo + 1)
}

impl Live {
    pub fn new(url: &str, room: &str, token: &str, name: &str) -> Live {
        Live {
            url: url.to_string(),
            room: room.to_string(),
            token: token.to_string(),
            name: name.to_string(),
            me: String::new(),
            role: None,
            client: Client::new("", Document::default()),
            sent: 0,
            peers: Vec::new(),
            follow: None,
            follow_view: None,
            outbox: vec![Wire::Hello { room: room.to_string(), token: token.to_string(), name: name.to_string() }],
            revisions: Vec::new(),
            invite: None,
            status: "connecting".into(),
            share: false,
            host: None,
            connected: false,
            lane: 0,
        }
    }

    /// Whether this collaborator may edit.
    pub fn can_edit(&self) -> bool {
        matches!(self.role, Some(Role::Owner | Role::Editor))
    }
}

impl Session {
    /// Queues the local edits made since the last call and returns everything to send.
    pub fn collab_flush(&mut self) -> Vec<Wire> {
        self.queue_local();
        self.live.as_mut().map(|l| std::mem::take(&mut l.outbox)).unwrap_or_default()
    }

    /// Moves the journal's new operations into the client's pending batches.
    fn queue_local(&mut self) {
        let journal_len = self.journal.len();
        let Some(live) = self.live.as_mut() else { return };
        if live.lane / LANE == self.doc.next_id / LANE {
            live.lane = live.lane.max(self.doc.next_id);
        }
        if live.role.is_some() && live.sent < journal_len {
            let ops: Vec<_> = self.journal.get(live.sent..).map(|s| s.to_vec()).unwrap_or_default();
            live.sent = journal_len;
            if !ops.is_empty() && live.can_edit() {
                let local = live.client.edit(ops.clone());
                live.outbox.push(Wire::Ops { local, ops });
            }
        }
    }

    /// Handles a message from the room.
    pub fn collab_receive(&mut self, msg: Wire) {
        self.queue_local();
        let Some(live) = self.live.as_mut() else { return };
        match msg {
            Wire::Welcome { client, role, seq, doc } => {
                live.me = client.clone();
                live.role = Some(role);
                live.status = format!("connected as {}", role_name(role));
                let mine = std::mem::take(&mut self.doc);
                let mut c = Client::new(&client, *doc);
                c.seq = seq;
                live.client = c;
                let share = std::mem::take(&mut live.share);
                if share && live.can_edit() {
                    // Upload this drawing: the difference between the room and ours.
                    let ops = diff_ops(&live.client.doc, &mine);
                    if !ops.is_empty() {
                        let local = live.client.edit(ops.clone());
                        live.outbox.push(Wire::Ops { local, ops });
                    }
                }
                live.lane = lane_start(&live.client.doc, lane_of(&client));
                self.doc = live.client.doc.clone();
                self.journal.clear();
                live.sent = 0;
                self.after_remote(true);
            }
            Wire::Stamped(st) => {
                // Restores come back stamped with our id but no pending batch: apply them too.
                let foreign = st.client != live.me || !live.client.pending.iter().any(|(l, _)| *l == st.local);
                live.client.receive(std::slice::from_ref(&st));
                if foreign {
                    self.doc = live.client.doc.clone();
                    self.after_remote(false);
                }
            }
            Wire::Peers { peers } => live.peers = peers.into_iter().filter(|p| p.client != live.me).collect(),
            Wire::Presence(p) => {
                if live.follow.as_deref() == Some(p.client.as_str()) {
                    live.follow_view = p.view;
                    if self.doc.page(p.page).is_some() {
                        self.page = p.page;
                    }
                }
                match live.peers.iter_mut().find(|q| q.client == p.client) {
                    Some(q) => *q = p,
                    None => live.peers.push(p),
                }
            }
            Wire::Revisions { revisions } => live.revisions = revisions,
            Wire::InviteLink { token, role } => live.invite = Some((token, role)),
            Wire::Refused { reason } => live.status = format!("refused: {reason}"),
            _ => {}
        }
    }

    /// After the document changed under us: drop stale selection, recalc, forget undo that
    /// no longer applies cleanly.
    fn after_remote(&mut self, reset_undo: bool) {
        if self.doc.page(self.page).is_none() {
            self.page = self.doc.pages.first().map(|p| p.id).unwrap_or(1);
        }
        let page = self.page;
        let exists = |id| self.doc.page(page).is_some_and(|p| p.shape(id).is_some());
        let keep: Vec<_> = self.selection.iter().copied().filter(|id| exists(*id)).collect();
        self.selection = keep;
        let ids: Vec<u32> = self.doc.pages.iter().map(|p| p.id).collect();
        for id in ids {
            self.recalc.invalidate(id);
            self.recalc.full(&mut self.doc, id);
        }
        self.graph = None;
        if let Some(l) = &self.live {
            self.doc.next_id = l.lane;
        }
        if reset_undo {
            self.undo.clear();
            self.redo.clear();
        }
    }

    /// Queues this collaborator's presence (pointer, page, selection, visible area).
    pub fn collab_presence(&mut self, cursor: Option<(f64, f64)>, view: Option<[f64; 4]>) {
        let (page, selection) = (self.page, self.selection.clone());
        if let Some(live) = self.live.as_mut().filter(|l| l.role.is_some()) {
            let cursor = cursor.filter(|(x, y)| x.is_finite() && y.is_finite());
            let view = view.filter(|v| v.iter().all(|x| x.is_finite()));
            live.outbox.push(Wire::Presence(Presence { page, cursor, selection, view, ..Presence::default() }));
        }
    }
}

pub fn role_name(r: Role) -> &'static str {
    match r {
        Role::Owner => "owner",
        Role::Editor => "editor",
        Role::Commenter => "commenter",
        Role::Viewer => "viewer",
    }
}

pub fn parse_role(s: &str) -> Option<Role> {
    match s {
        "owner" | "propietario" => Some(Role::Owner),
        "editor" | "edit" => Some(Role::Editor),
        "commenter" | "comment" | "comentarista" => Some(Role::Commenter),
        "viewer" | "view" | "lector" => Some(Role::Viewer),
        _ => None,
    }
}
